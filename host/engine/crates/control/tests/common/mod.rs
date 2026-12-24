// SPDX-License-Identifier: MIT
#![allow(dead_code)]
use engine_control::engine::{Id, Output, OutputLimits};
use engine_control::fake::{FakeEngine, Track};
use engine_control::host::OutputConfig;
use engine_control::json::{self, Value};
use engine_control::server::{Config, Listen, Server};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

pub const SPEAKERS: Output = Output(0);
pub const HEADPHONES: Output = Output(1);

pub fn outputs() -> Vec<OutputConfig> {
    let output = |id: &str, max: f32, start: f32| OutputConfig {
        id: Id::new(id).unwrap(),
        name: format!("The {id}"),
        limits: OutputLimits::new(-60.0, max, start).unwrap(),
        max_step_up_db: 6.0,
        max_rate_hz: (id == "headphones").then_some(192_000),
    };
    vec![output("speakers", 0.0, -16.0), output("headphones", -10.0, -30.0)]
}

/// Tracks a.flac to e.flac of 100 s, and bad.flac.
pub fn fake() -> FakeEngine {
    let mut e = FakeEngine::new(outputs().iter().map(|o| o.limits).collect());
    for t in ["a", "b", "c", "d", "e"] {
        e.track(&url(t), Track::Plays(100.0));
    }
    e
}

pub fn url(t: &str) -> String {
    format!("http://192.168.1.20:8878/t/{t}.flac")
}

/// A field deep inside: `get(&v, "outputs.0.level_db")`.
pub fn get<'a>(v: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(v, |v, p| match v {
        Value::Obj(f) => &f.iter().find(|(n, _)| n == p).unwrap_or_else(|| panic!("no {p} of {path} in {v:?}")).1,
        Value::Arr(a) => &a[p.parse::<usize>().unwrap()],
        _ => panic!("{path}: {v:?}"),
    })
}

pub fn text<'a>(v: &'a Value, path: &str) -> &'a str {
    match get(v, path) {
        Value::Str(s) => s,
        Value::Null => "null",
        other => panic!("{path} is {other:?}"),
    }
}

pub fn num(v: &Value, path: &str) -> f64 {
    match get(v, path) {
        Value::Num(n) => *n,
        other => panic!("{path} is {other:?}"),
    }
}

pub struct Rig {
    pub server: Option<Server<FakeEngine>>,
    pub engine: Arc<Mutex<FakeEngine>>,
    pub addr: SocketAddr,
    pub addrs: Vec<SocketAddr>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        if let Some(s) = self.server.take() {
            s.stop();
        }
    }
}

pub fn config() -> Config {
    let mut c = Config::new("test host", outputs());
    c.listen = vec![Listen { addr: SocketAddr::from(([127, 0, 0, 1], 0)), output: None }];
    c
}

impl Rig {
    pub fn new() -> Rig {
        Rig::with(config())
    }
    pub fn with(c: Config) -> Rig {
        let engine = Arc::new(Mutex::new(fake()));
        let server = Server::start(c, engine.clone()).unwrap();
        let addrs = server.addrs().to_vec();
        Rig { server: Some(server), engine, addr: addrs[0], addrs }
    }
    pub fn engine(&self) -> MutexGuard<'_, FakeEngine> {
        self.engine.lock().unwrap()
    }
    pub fn call(&self, method: &str, path: &str, body: &str) -> (u16, Value) {
        call(self.addr, method, path, "", body)
    }
    pub fn get(&self, path: &str) -> Value {
        let (status, v) = self.call("GET", path, "");
        assert_eq!(status, 200, "{path}: {v:?}");
        v
    }
    pub fn session(&self, name: &str) -> String {
        let (status, v) = self.call("POST", "/v1/session", &format!(r#"{{"client_name":"{name}","takeover":true}}"#));
        assert_eq!(status, 200);
        text(&v, "session_id").to_string()
    }
}

pub fn connect(addr: SocketAddr) -> TcpStream {
    let s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s
}

/// One request on its own connection.
pub fn call(addr: SocketAddr, method: &str, path: &str, headers: &str, body: &str) -> (u16, Value) {
    let mut s = connect(addr);
    send(&mut s, method, path, &format!("Connection: close\r\n{headers}"), body);
    receive(&mut BufReader::new(s)).expect("an answer")
}

pub fn send(s: &mut TcpStream, method: &str, path: &str, headers: &str, body: &str) {
    let content = if body.is_empty() { String::new() } else { format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len()) };
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{headers}{content}\r\n{body}").as_bytes()).unwrap();
}

/// The next answer: its status and its JSON. `None`: the connection ended.
pub fn receive(r: &mut BufReader<TcpStream>) -> Option<(u16, Value)> {
    let mut line = String::new();
    if r.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let status = line.split(' ').nth(1).unwrap().parse().unwrap();
    let mut len = 0;
    loop {
        line.clear();
        r.read_line(&mut line).unwrap();
        if line == "\r\n" {
            break;
        }
        if let Some(n) = line.strip_prefix("Content-Length: ") {
            len = n.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).unwrap();
    Some((status, json::parse(&body).unwrap()))
}

/// An open event stream, its HTTP head read.
pub struct Events(pub BufReader<TcpStream>);

impl Events {
    pub fn open(addr: SocketAddr, query: &str) -> Events {
        let mut s = connect(addr);
        send(&mut s, "GET", &format!("/v1/events{query}"), "", "");
        let mut r = BufReader::new(s);
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        assert!(line.starts_with("HTTP/1.1 200"), "{line}");
        while line != "\r\n" {
            line.clear();
            r.read_line(&mut line).unwrap();
        }
        Events(r)
    }
    /// The next event's data, or `None` for a comment line. Panics when the stream ended.
    pub fn next(&mut self) -> Option<Value> {
        let mut data = None;
        loop {
            let mut line = String::new();
            assert!(self.0.read_line(&mut line).unwrap() > 0, "the stream ended");
            match line.trim_end() {
                "" => return data,
                l => {
                    if let Some(d) = l.strip_prefix("data: ") {
                        data = Some(json::parse(d.as_bytes()).unwrap());
                    }
                }
            }
        }
    }
    /// Reads on until a status fits.
    pub fn until(&mut self, fits: impl Fn(&Value) -> bool) -> Value {
        loop {
            if let Some(v) = self.next().filter(|v| fits(v)) {
                return v;
            }
        }
    }
    pub fn ended(&mut self) -> bool {
        let mut line = String::new();
        loop {
            line.clear();
            match self.0.read_line(&mut line) {
                Ok(0) => return true,
                Ok(_) => {}
                Err(e) => return e.kind() == std::io::ErrorKind::ConnectionReset,
            }
        }
    }
}

/// Bodies with a fresh command id each.
pub struct Client {
    pub session: String,
    n: std::cell::Cell<u32>,
}

impl Client {
    pub fn new(session: String) -> Client {
        Client { session, n: Default::default() }
    }
    pub fn body(&self, rest: &str) -> String {
        self.n.set(self.n.get() + 1);
        format!(r#"{{"session_id":"{}","command_id":"command-{:04}",{rest}}}"#, self.session, self.n.get())
    }
    pub fn queue(&self, revision: u64, tracks: &str, more: &str) -> String {
        let items: Vec<String> = tracks.chars().map(|t| format!(r#"{{"item_id":"{t}","url":"{}"}}"#, url(&t.to_string()))).collect();
        self.body(&format!(r#""queue_revision":{revision},"items":[{}]{more}"#, items.join(",")))
    }
}

#[track_caller]
pub fn ok(r: (u16, Value)) -> Value {
    assert_eq!(r.0, 200, "{:?}", r.1);
    r.1
}

#[track_caller]
pub fn refused(r: (u16, Value), status: u16, code: &str) -> Value {
    assert_eq!((r.0, text(&r.1, "code")), (status, code), "{:?}", r.1);
    assert_eq!(num(&r.1, "status"), status as f64);
    if status == 409 {
        text(&r.1, "current.state");
    }
    r.1
}
