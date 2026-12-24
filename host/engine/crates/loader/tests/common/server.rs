// SPDX-License-Identifier: MIT
//! A fake stream listener on 127.0.0.1 (never the live one): routes to scripted behaviours, a log of what was asked.
//! Every connection gets its own thread; a thread ends when its peer closes or the server is dropped.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// A gate a scripted reply waits on until the test opens it (or the server is dropped): never on a clock, so a reply held
/// at it stays held however slow the machine is.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    pub fn new() -> Gate {
        Gate::default()
    }
    pub fn open(&self) {
        *self.0.0.lock().unwrap() = true;
        self.0.1.notify_all();
    }
    fn wait(&self) {
        let mut open = self.0.0.lock().unwrap();
        while !*open {
            open = self.0.1.wait(open).unwrap();
        }
    }
}

#[derive(Clone)]
pub enum Reply {
    /// 200 with the body and its `Content-Length`, then close.
    Ok(Arc<Vec<u8>>),
    /// An empty answer with this status.
    Status(u16),
    Redirect(u16, String),
    /// These bytes exactly, then close.
    Raw(Arc<Vec<u8>>),
    /// Declares `declared` bytes, sends the body (shorter), closes.
    Short { body: Arc<Vec<u8>>, declared: usize },
    /// Declares the body's length, sends it and `extra` more bytes, closes.
    Long { body: Arc<Vec<u8>>, extra: usize },
    /// Chunked transfer encoding.
    Chunked(Arc<Vec<u8>>),
    /// 200 and no `Content-Length` (the body ends at close).
    NoLength(Arc<Vec<u8>>),
    /// Reads the request and never answers.
    Silent,
    /// A partial header, then nothing.
    HalfHeader,
    /// Answers 200 with the full `Content-Length`, sends `send` bytes, waits for `gate`, then sends the rest.
    Stall { body: Arc<Vec<u8>>, send: usize, gate: Gate },
    /// As `Stall`, but after `gate` the connection closes: the transfer breaks off with the rest unsent.
    Cut { body: Arc<Vec<u8>>, send: usize, gate: Gate },
    /// Waits for `gate` before answering with the body.
    After { body: Arc<Vec<u8>>, gate: Gate },
    /// The whole body with its `Content-Length`, then the connection stays open until `gate` (a server that ignores
    /// `Connection: close`).
    NoClose { body: Arc<Vec<u8>>, gate: Gate },
    /// The whole body, then after `gate` one more byte (a surplus that arrives late).
    LongLate { body: Arc<Vec<u8>>, gate: Gate },
}

#[derive(Debug, Clone)]
pub struct Request {
    pub path: String,
    pub head: String,
}

pub struct Server {
    addr: SocketAddr,
    routes: Arc<Mutex<HashMap<String, Reply>>>,
    requests: Arc<Mutex<Vec<Request>>>,
    connections: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    gates: Arc<Mutex<Vec<Gate>>>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    pub fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let routes: Arc<Mutex<HashMap<String, Reply>>> = Arc::default();
        let requests: Arc<Mutex<Vec<Request>>> = Arc::default();
        let connections = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let gates: Arc<Mutex<Vec<Gate>>> = Arc::default();
        let thread = {
            let (routes, requests, connections, stop) = (routes.clone(), requests.clone(), connections.clone(), stop.clone());
            std::thread::spawn(move || {
                for conn in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(conn) = conn else { continue };
                    connections.fetch_add(1, Ordering::SeqCst);
                    let (routes, requests) = (routes.clone(), requests.clone());
                    std::thread::spawn(move || serve(conn, routes, requests));
                }
            })
        };
        Server { addr, routes, requests, connections, stop, gates, thread: Some(thread) }
    }

    /// `http://127.0.0.1:<port>`, the origin string for the loader's allow-list.
    pub fn origin(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }

    pub fn route(&self, path: &str, reply: Reply) {
        match &reply {
            Reply::Stall { gate, .. } | Reply::Cut { gate, .. } | Reply::After { gate, .. } | Reply::NoClose { gate, .. } | Reply::LongLate { gate, .. } => self.gates.lock().unwrap().push(gate.clone()),
            _ => {}
        }
        self.routes.lock().unwrap().insert(path.to_string(), reply);
    }

    pub fn ok(&self, path: &str, body: &[u8]) {
        self.route(path, Reply::Ok(Arc::new(body.to_vec())));
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    pub fn hits(&self, path: &str) -> usize {
        self.requests().iter().filter(|r| r.path == path).count()
    }

    /// Connections accepted, whether or not they sent a request.
    pub fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    /// Waits until `path` was asked for `n` times: it ends on the request, the cap (minutes) only stops a hung run.
    pub fn wait_hits(&self, path: &str, n: usize) {
        let t0 = std::time::Instant::now();
        while t0.elapsed() < Duration::from_secs(300) {
            if self.hits(path) >= n {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{path} was asked for {} times, wanted {n}", self.hits(path));
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for g in self.gates.lock().unwrap().iter() {
            g.open();
        }
        let _ = TcpStream::connect(self.addr);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn serve(mut conn: TcpStream, routes: Arc<Mutex<HashMap<String, Reply>>>, requests: Arc<Mutex<Vec<Request>>>) {
    // The request: up to the blank line.
    let mut head = Vec::new();
    let mut chunk = [0u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        match conn.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => head.extend_from_slice(&chunk[..n]),
        }
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let path = head.split(' ').nth(1).unwrap_or("").to_string();
    requests.lock().unwrap().push(Request { path: path.clone(), head });
    let reply = routes.lock().unwrap().get(&path).cloned().unwrap_or(Reply::Status(404));
    let _ = (|| -> std::io::Result<()> {
        match reply {
            Reply::Ok(body) => {
                write!(conn, "HTTP/1.0 200 OK\r\nServer: fake\r\nContent-Type: audio/flac\r\nContent-Length: {}\r\n\r\n", body.len())?;
                conn.write_all(&body)?;
            }
            Reply::Status(code) => write!(conn, "HTTP/1.0 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?,
            Reply::Redirect(code, to) => write!(conn, "HTTP/1.0 {code} Moved\r\nLocation: {to}\r\nContent-Length: 0\r\n\r\n")?,
            Reply::Raw(bytes) => conn.write_all(&bytes)?,
            Reply::Short { body, declared } => {
                write!(conn, "HTTP/1.0 200 OK\r\nContent-Length: {declared}\r\n\r\n")?;
                conn.write_all(&body)?;
            }
            Reply::Long { body, extra } => {
                write!(conn, "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", body.len())?;
                conn.write_all(&body)?;
                conn.write_all(&vec![b'x'; extra])?;
            }
            Reply::Chunked(body) => {
                write!(conn, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n", body.len())?;
                conn.write_all(&body)?;
                conn.write_all(b"\r\n0\r\n\r\n")?;
            }
            Reply::NoLength(body) => {
                conn.write_all(b"HTTP/1.0 200 OK\r\n\r\n")?;
                conn.write_all(&body)?;
            }
            Reply::Silent => {
                // Hold the socket until the client gives up.
                while conn.read(&mut chunk).map(|n| n > 0).unwrap_or(false) {}
            }
            Reply::HalfHeader => {
                conn.write_all(b"HTTP/1.0 200 OK\r\nContent-Le")?;
                while conn.read(&mut chunk).map(|n| n > 0).unwrap_or(false) {}
            }
            Reply::Stall { body, send, gate } => {
                write!(conn, "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", body.len())?;
                conn.write_all(&body[..send.min(body.len())])?;
                conn.flush()?;
                gate.wait();
                conn.write_all(&body[send.min(body.len())..])?;
            }
            Reply::Cut { body, send, gate } => {
                write!(conn, "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", body.len())?;
                conn.write_all(&body[..send.min(body.len())])?;
                conn.flush()?;
                gate.wait();
            }
            Reply::NoClose { body, gate } => {
                write!(conn, "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", body.len())?;
                conn.write_all(&body)?;
                conn.flush()?;
                gate.wait();
            }
            Reply::LongLate { body, gate } => {
                write!(conn, "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", body.len())?;
                conn.write_all(&body)?;
                conn.flush()?;
                gate.wait();
                conn.write_all(b"x")?;
            }
            Reply::After { body, gate } => {
                gate.wait();
                write!(conn, "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", body.len())?;
                conn.write_all(&body)?;
            }
        }
        conn.flush()
    })();
}
