// SPDX-License-Identifier: MIT
//! The listeners and the threads.
//!
//! - **A fixed number of threads**, all made in [`Server::start`]: one per connection served at once, one per listener, one that
//!   watches for changes. A connection more than that is closed at once, unless one has been idle for `idle_timeout`: the one
//!   idle longest gives its place to the newcomer.
//! - **Everything has an end**: a request (from its first byte), every answer as a whole, a head and a body (sizes in [`crate::http`]).
//! - **Event streams take at most half of the threads**, so there is always one for a `stop`. When all are taken, the oldest stream ends:
//!   it may belong to a machine that was switched off, and a live client connects again.
//! - No thread here is an audio thread. The engine is locked only for the short calls of [`Engine`].

use crate::engine::{activate, Engine, Id, Output, State};
use crate::host::{Host, OutputConfig, Published};
use crate::http::{self, Head, HEAD_MAX};
use crate::json::string_or_null;
use crate::keep::Keep;
use crate::request::*;
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const PORT: u16 = 18800;

/// One address to listen on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listen {
    pub addr: SocketAddr,
    /// `Some`: commands that arrive here may only concern this output (403 `forbidden` otherwise), so that a firewall can give a
    /// player one output and not the others. Reading and `stop` are not limited.
    pub output: Option<Output>,
}

#[derive(Debug, Clone)]
pub struct Config {
    /// Shown to people.
    pub name: String,
    pub listen: Vec<Listen>,
    /// In the engine's order.
    pub outputs: Vec<OutputConfig>,
    /// The output activated at start.
    pub start: Output,
    /// Every request must carry it, if there is one. At least 22 characters: 128 random bits in base64.
    pub token: Option<String>,
    /// Names clients may use for this host beside its addresses and `localhost`.
    pub host_names: Vec<String>,
    /// Where the DSP choices are kept over a restart; its folder must exist. `None`: they are not kept.
    pub state_file: Option<PathBuf>,
    /// Connections served at once, over every listener: at least 4.
    pub max_clients: usize,
    /// How long a connection must have been idle before it can lose its place to a newcomer.
    pub idle_timeout: Duration,
    /// From the first byte of a request to its last.
    pub request_timeout: Duration,
    /// An answer the client has not taken whole within this time ends the connection.
    pub write_timeout: Duration,
    /// A session whose client has no event stream and sent nothing for this long may be taken.
    pub session_grace: Duration,
    /// The pause between comment lines on a silent event stream.
    pub keepalive: Duration,
}

impl Config {
    /// The defaults: this machine only, no token.
    pub fn new(name: &str, outputs: Vec<OutputConfig>) -> Config {
        Config {
            name: name.into(),
            listen: vec![Listen { addr: SocketAddr::from(([127, 0, 0, 1], PORT)), output: None }],
            outputs,
            start: Output(0),
            token: None,
            host_names: Vec::new(),
            state_file: None,
            max_clients: 16,
            idle_timeout: Duration::from_secs(30),
            request_timeout: Duration::from_secs(10),
            write_timeout: Duration::from_secs(5),
            session_grace: Duration::from_secs(30),
            keepalive: Duration::from_secs(15),
        }
    }

    fn check(&self) -> Result<(), &'static str> {
        let known = |o: Output| o.index() < self.outputs.len();
        if self.outputs.is_empty() || self.outputs.len() > 64 || !known(self.start) {
            return Err("the start output is not one of the outputs");
        }
        if self.outputs.iter().enumerate().any(|(i, o)| self.outputs[..i].iter().any(|p| p.id == o.id)) {
            return Err("two outputs have the same id");
        }
        if self.outputs.iter().any(|o| !(o.max_step_up_db > 0.0 && o.max_step_up_db.is_finite())) {
            return Err("max_step_up_db must be above 0");
        }
        if self.listen.is_empty() || self.listen.iter().any(|l| l.output.is_some_and(|o| !known(o))) {
            return Err("a listener is missing or names an output that is not there");
        }
        if self.token.as_ref().is_some_and(|t| t.len() < 22 || !t.bytes().all(|b| b.is_ascii_graphic())) {
            return Err("the token must have at least 22 plain characters");
        }
        if self.max_clients < 4 {
            return Err("max_clients must be at least 4");
        }
        Ok(())
    }
}

/// Stack of one client thread. Bodies and answers are on the heap.
const CLIENT_STACK: usize = 256 * 1024;
/// How often the engine is looked at for changes of its own (a track that ended, audio that began), while a stream is open.
const WATCH_EVERY: Duration = Duration::from_millis(100);

/// Who is connected, under one lock: a socket is queued, handed to a thread, registered and released in steps no other thread can
/// fall between.
struct Clients {
    waiting: VecDeque<(TcpStream, Option<Output>)>,
    /// Connections accepted and not yet finished.
    busy: usize,
    slots: Vec<Slot>,
}

#[derive(Default)]
struct Slot {
    /// A second handle on the served connection, to end it from outside.
    live: Option<TcpStream>,
    /// Since when it has had no request in hand; `None` for a free slot, a request under way or an event stream.
    idle_since: Option<Instant>,
    /// Since when it has been an event stream.
    stream_since: Option<Instant>,
    /// Its place was given to a newcomer: it is already out of `busy`.
    evicted: bool,
}

impl Slot {
    fn shut(&self) {
        if let Some(s) = &self.live {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

impl Clients {
    /// Ends the connection idle longest, if it has been idle for `idle`, and counts its place free.
    fn evict_idle(&mut self, idle: Duration, now: Instant) -> bool {
        let old = |s: &&mut Slot| s.idle_since.is_some_and(|t| now.saturating_duration_since(t) >= idle);
        let Some(slot) = self.slots.iter_mut().filter(old).min_by_key(|s| s.idle_since) else { return false };
        slot.shut();
        slot.idle_since = None;
        slot.evicted = true;
        self.busy -= 1;
        true
    }

    /// `slot` becomes an event stream; the oldest one ends if there would be more than `max`.
    fn open_stream(&mut self, slot: usize, max: usize, now: Instant) {
        if self.slots.iter().filter(|s| s.stream_since.is_some()).count() >= max {
            if let Some(oldest) = self.slots.iter_mut().filter(|s| s.stream_since.is_some()).min_by_key(|s| s.stream_since) {
                oldest.shut();
                oldest.stream_since = None;
            }
        }
        self.slots[slot].stream_since = Some(now);
    }
}

struct Shared<E> {
    engine: Arc<Mutex<E>>,
    /// Locked before `engine`, never after it.
    host: Mutex<Host>,
    /// A new status was published.
    changed: Condvar,
    /// The file of kept choices. Locked before `host`, and never while a command waits for `host`: a slow disk holds up nobody's stop.
    keep: Option<Mutex<Keep>>,
    /// The last write of it worked.
    kept: AtomicBool,
    config: Config,
    clients: Mutex<Clients>,
    wake: Condvar,
    stop: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic elsewhere must not take the control port down with it.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// 128 random bits as text.
fn random_id() -> io::Result<String> {
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

pub struct Server<E> {
    shared: Arc<Shared<E>>,
    addrs: Vec<SocketAddr>,
    threads: Vec<JoinHandle<()>>,
}

impl<E: Engine + 'static> Server<E> {
    /// Activates the start output at its start level, then listens. The engine must be stopped. When this fails, no thread and no
    /// listener is left.
    pub fn start(config: Config, engine: Arc<Mutex<E>>) -> io::Result<Server<E>> {
        config.check().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let listeners = config.listen.iter().map(|l| TcpListener::bind(l.addr)).collect::<io::Result<Vec<_>>>()?;
        let addrs = listeners.iter().map(TcpListener::local_addr).collect::<io::Result<Vec<_>>>()?;
        let keep = {
            let mut e = lock(&engine);
            if e.status().state != State::Stopped {
                return Err(io::Error::other("the engine is not stopped"));
            }
            let ids: Vec<Id> = config.outputs.iter().map(|o| o.id).collect();
            let keep = config.state_file.clone().map(|path| Keep::restore(path, &ids, &mut *e));
            activate(&mut *e, config.start, config.outputs[config.start.index()].limits.start()).map_err(|e| io::Error::other(e.text()))?;
            keep.map(Mutex::new)
        };
        let boot_id = format!("b-{}", &random_id()?[..12]);
        let shared = Arc::new(Shared {
            engine,
            host: Mutex::new(Host::new(config.name.clone(), boot_id, config.outputs.clone(), config.start, config.session_grace)),
            changed: Condvar::new(),
            clients: Mutex::new(Clients { waiting: VecDeque::with_capacity(config.max_clients), busy: 0, slots: (0..config.max_clients).map(|_| Slot::default()).collect() }),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            keep,
            kept: AtomicBool::new(false),
            config,
        });
        save_choices(&shared);
        let mut server = Server { shared: shared.clone(), addrs, threads: Vec::new() };
        let mut jobs: Vec<Box<dyn FnOnce() + Send>> = Vec::new();
        let s = shared.clone();
        jobs.push(Box::new(move || watch(&s)));
        for slot in 0..shared.config.max_clients {
            let s = shared.clone();
            jobs.push(Box::new(move || worker(&s, slot)));
        }
        for (listener, l) in listeners.into_iter().zip(shared.config.listen.clone()) {
            let s = shared.clone();
            jobs.push(Box::new(move || accept(&s, &listener, l.output)));
        }
        for job in jobs {
            match thread::Builder::new().name("control".into()).stack_size(CLIENT_STACK).spawn(job) {
                Ok(t) => server.threads.push(t),
                Err(e) => {
                    server.stop();
                    return Err(e);
                }
            }
        }
        Ok(server)
    }

    /// The bound addresses, in the order of `Config::listen`.
    pub fn addrs(&self) -> &[SocketAddr] {
        &self.addrs
    }

    /// Ends the connections, the listeners and the threads. The engine is left as it is.
    pub fn stop(mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        {
            // Under the lock, so a thread about to wait cannot miss it.
            let mut c = lock(&self.shared.clients);
            c.waiting.clear();
            c.slots.iter().for_each(Slot::shut);
        }
        self.shared.wake.notify_all();
        drop(lock(&self.shared.host));
        self.shared.changed.notify_all();
        for addr in &self.addrs {
            // Wakes an accept call; the listener sees `stop` and ends.
            let to = if addr.ip().is_unspecified() { SocketAddr::from(([127, 0, 0, 1], addr.port())) } else { *addr };
            let _ = TcpStream::connect_timeout(&to, Duration::from_secs(1));
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn accept<E>(shared: &Shared<E>, listener: &TcpListener, output: Option<Output>) {
    loop {
        let stream = listener.accept();
        if shared.stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok((stream, _)) = stream else {
            // Out of descriptors, most likely: do not spin.
            thread::sleep(Duration::from_millis(50));
            continue;
        };
        let mut c = lock(&shared.clients);
        if c.busy >= shared.config.max_clients && !c.evict_idle(shared.config.idle_timeout, Instant::now()) {
            continue; // closed here
        }
        c.busy += 1;
        c.waiting.push_back((stream, output));
        drop(c);
        shared.wake.notify_one();
    }
}

fn worker<E: Engine + 'static>(shared: &Shared<E>, slot: usize) {
    loop {
        let (stream, output) = {
            let mut c = lock(&shared.clients);
            loop {
                if shared.stop.load(Ordering::SeqCst) {
                    return;
                }
                if let Some((stream, output)) = c.waiting.pop_front() {
                    match stream.try_clone() {
                        Ok(second) => {
                            c.slots[slot] = Slot { live: Some(second), idle_since: Some(Instant::now()), ..Slot::default() };
                            break (stream, output);
                        }
                        Err(_) => {
                            c.busy -= 1;
                            continue;
                        }
                    }
                }
                c = shared.wake.wait(c).unwrap_or_else(|e| e.into_inner());
            }
        };
        serve(shared, slot, stream, output);
        let mut c = lock(&shared.clients);
        if !std::mem::take(&mut c.slots[slot]).evicted {
            c.busy -= 1;
        }
    }
}

/// Publishes what the engine does by itself, if anybody listens, and lets go of a listening test that nobody takes any more.
fn watch<E: Engine + 'static>(shared: &Shared<E>) {
    while !shared.stop.load(Ordering::SeqCst) {
        thread::sleep(WATCH_EVERY);
        {
            let mut host = lock(&shared.host);
            if host.has_test() {
                host.look_after(&mut *lock(&shared.engine), Instant::now());
            }
        }
        if lock(&shared.clients).slots.iter().any(|s| s.stream_since.is_some()) {
            publish(shared, &mut lock(&shared.host), false);
        }
    }
}

fn publish<E: Engine + 'static>(shared: &Shared<E>, host: &mut Host, positions: bool) -> Published {
    let before = host.published().seq;
    let p = host.publish(&*lock(&shared.engine), positions, Instant::now());
    if p.seq != before {
        shared.changed.notify_all();
    }
    p
}

/// Writes the DSP choices to their file, if they changed. A disk that fails is no reason to refuse a choice: `kept` says so.
fn save_choices<E: Engine + 'static>(shared: &Shared<E>) {
    if let Some(keep) = &shared.keep {
        let mut keep = lock(keep);
        let chosen = lock(&shared.host).dsp_choices(&*lock(&shared.engine));
        shared.kept.store(keep.save(&chosen).is_ok(), Ordering::SeqCst);
    }
}

/// Where an answer goes: a socket, or the tests' stand-in.
trait Sink {
    /// The longest the next `write` may block.
    fn set_timeout(&mut self, left: Duration) -> io::Result<()>;
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize>;
}

impl Sink for TcpStream {
    fn set_timeout(&mut self, left: Duration) -> io::Result<()> {
        self.set_write_timeout(Some(left))
    }
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Write::write(self, bytes)
    }
}

/// Writes `bytes` under one deadline for all of them, so that a client that takes them a few at a time cannot hold its thread longer than
/// one that takes none.
fn write_all<S: Sink>(sink: &mut S, mut bytes: &[u8], timeout: Duration, now: &mut dyn FnMut() -> Instant) -> io::Result<()> {
    let deadline = now() + timeout;
    while !bytes.is_empty() {
        let left = deadline.saturating_duration_since(now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        sink.set_timeout(left)?;
        match sink.write(bytes) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => bytes = &bytes[n..],
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// One connection, to its end.
fn serve<E: Engine + 'static>(shared: &Shared<E>, slot: usize, mut stream: TcpStream, tied: Option<Output>) {
    let _ = stream.set_nodelay(true);
    let mut buf: Vec<u8> = Vec::with_capacity(HEAD_MAX);
    loop {
        let (head, body) = match read_request(shared, slot, &mut stream, &mut buf) {
            Ok(Some(r)) => r,
            Ok(None) => return,
            Err(refusal) => {
                let _ = write_all(&mut stream, &problem(&refusal, None, true), shared.config.write_timeout, &mut Instant::now);
                return linger(&mut stream);
            }
        };
        let close = head.close;
        let bytes = match handle(shared, &head, &body, tied) {
            Ok(Reply::Json(json)) => http::answer(200, "application/json", &json, close),
            Ok(Reply::Events(session)) => return events(shared, slot, stream, session),
            Err((refusal, current)) => problem(&refusal, current.as_deref(), close),
        };
        drop(body);
        if write_all(&mut stream, &bytes, shared.config.write_timeout, &mut Instant::now).is_err() || close {
            return;
        }
        if buf.is_empty() {
            lock(&shared.clients).slots[slot].idle_since = Some(Instant::now());
        }
    }
}

/// Takes what the client still sends for a moment: closing on unread bytes would make its system throw our answer away.
fn linger(stream: &mut TcpStream) {
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let until = Instant::now() + Duration::from_secs(1);
    let mut sink = [0u8; 4096];
    while Instant::now() < until && matches!(stream.read(&mut sink), Ok(n) if n > 0) {}
}

/// The next request; what came after it stays in `buf`. `None`: the connection ended, or its place was given away.
fn read_request<E>(shared: &Shared<E>, slot: usize, stream: &mut TcpStream, buf: &mut Vec<u8>) -> Result<Option<(Head, Vec<u8>)>, Refusal> {
    let mut deadline: Option<Instant> = None;
    let mut head: Option<Head> = None;
    let mut chunk = [0u8; 4096];
    loop {
        if deadline.is_none() && !buf.is_empty() {
            deadline = Some(Instant::now() + shared.config.request_timeout);
        }
        if head.is_none() {
            head = http::parse_head(buf)?;
            if let Some(h) = &head {
                if h.expects_continue && buf.len() == h.len && write_all(stream, b"HTTP/1.1 100 Continue\r\n\r\n", shared.config.write_timeout, &mut Instant::now).is_err() {
                    return Ok(None);
                }
            }
        }
        if let Some(h) = head.take_if(|h| buf.len() >= h.len + h.content_length.unwrap_or(0)) {
            let end = h.len + h.content_length.unwrap_or(0);
            let body = buf[h.len..end].to_vec();
            buf.drain(..end);
            // A large body's memory goes back.
            buf.shrink_to(HEAD_MAX);
            return Ok(Some((h, body)));
        }
        // With nothing of a request here the connection is idle and may wait for ever; it may also lose its place, up to the moment it
        // claims it back below. Peeking leaves the bytes where they are until then.
        let left = deadline.map(|d| d.saturating_duration_since(Instant::now()));
        if left == Some(Duration::ZERO) || stream.set_read_timeout(left).is_err() {
            return Ok(None);
        }
        if deadline.is_none() {
            match stream.peek(&mut [0u8; 1]) {
                Ok(0) => return Ok(None),
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return Ok(None),
            }
            let mut c = lock(&shared.clients);
            if c.slots[slot].evicted {
                return Ok(None);
            }
            c.slots[slot].idle_since = None;
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Ok(None),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Ok(None),
        }
        if shared.stop.load(Ordering::SeqCst) {
            return Ok(None);
        }
    }
}

enum Reply {
    Json(Arc<str>),
    /// An event stream, with the session it named.
    Events(Option<String>),
}

/// A refusal and, for a 409, the status it was decided on.
type Refused = (Refusal, Option<Arc<str>>);

fn problem(r: &Refusal, current: Option<&str>, close: bool) -> Vec<u8> {
    let mut j = format!(
        "{{\"type\":\"about:blank\",\"title\":\"{}\",\"status\":{},\"code\":\"{}\",\"retryable\":{},\"detail\":{}",
        http::reason(r.status),
        r.status,
        r.code,
        r.retryable,
        string_or_null(Some(&r.detail))
    );
    if let Some(c) = current {
        j.push_str(",\"current\":");
        j.push_str(c);
    }
    j.push('}');
    http::answer(r.status, "application/problem+json", &j, close)
}

/// The value of the one query field allowed here.
fn query<'a>(head: &'a Head, name: &str) -> Result<Option<&'a str>, Refusal> {
    let mut found = None;
    for part in head.query.split('&').filter(|p| !p.is_empty()) {
        let (n, v) = part.split_once('=').unwrap_or((part, ""));
        if n != name || found.is_some() {
            return Err(Refusal::new(422, "unknown_field", "a query field that is not known here, or twice"));
        }
        found = Some(v);
    }
    Ok(found)
}

fn handle<E: Engine + 'static>(shared: &Shared<E>, head: &Head, body: &[u8], tied: Option<Output>) -> Result<Reply, Refused> {
    let refuse = |status, code, detail: &str| Err((Refusal::new(status, code, detail), None));
    let config = &shared.config;
    // A browser sends `Origin` with what a web page asks for: no web page may drive an amplifier.
    if head.origin || !head.host.as_deref().is_some_and(|h| http::host_allowed(h, &config.host_names)) {
        return refuse(403, "forbidden", "not from a web page, and only under this host's own name or address");
    }
    if let Some(token) = &config.token {
        if !head.bearer.as_deref().is_some_and(|b| http::same_secret(b, token)) {
            return refuse(401, "unauthorized", "the token is missing or wrong");
        }
    }
    let Some(path) = head.path.strip_prefix("/v1/") else { return refuse(404, "bad_request", "no such path") };
    let parts: Vec<&str> = path.split('/').collect();
    let methods: &[&str] = match parts.as_slice() {
        ["info" | "status" | "events"] => &["GET"],
        ["session" | "transport" | "stop"] => &["POST"],
        ["queue" | "active-output"] | ["outputs", _, "volume"] => &["PUT"],
        ["outputs", _, "guard"] => &["PUT", "DELETE"],
        ["outputs", _, "dsp"] => &["GET", "PUT"],
        ["listening-test"] => &["GET", "PUT", "POST"],
        _ => return refuse(404, "bad_request", "no such path"),
    };
    let method = head.method.as_str();
    if !methods.contains(&method) {
        return refuse(405, "bad_request", "not with this method");
    }
    let takes_body = method != "GET" && method != "DELETE" && parts != ["stop"];
    if takes_body && head.content_length.is_none() {
        return refuse(411, "bad_request", "send the body with a Content-Length");
    }
    if takes_body && !head.json {
        return refuse(415, "bad_request", "the body must be application/json");
    }
    let field = match parts.as_slice() {
        ["events"] => "session_id",
        ["outputs", _, "guard"] if method == "DELETE" => "generation",
        _ => "",
    };
    let field = query(head, field).map_err(|r| (r, None))?.map(str::to_string);
    if parts == ["events"] {
        return Ok(Reply::Events(field));
    }

    let mut hash = DefaultHasher::new();
    (method, &head.path, body).hash(&mut hash);
    let hash = hash.finish();
    let now = Instant::now();
    let mut host = lock(&shared.host);
    let result = {
        let mut engine = lock(&shared.engine);
        let engine: &mut dyn Engine = &mut *engine;
        command(&mut host, engine, method, &parts, field, body, hash, now, tied, shared.kept.load(Ordering::SeqCst))
    };
    match result {
        Ok(Some(json)) => {
            publish(shared, &mut host, true);
            Ok(Reply::Json(Arc::from(json)))
        }
        Ok(None) => {
            let json = publish(shared, &mut host, true).json;
            drop(host);
            if method == "PUT" && parts.last() == Some(&"dsp") {
                save_choices(shared);
            }
            Ok(Reply::Json(json))
        }
        Err(r) => {
            // A failed switch of the output has stopped the music: the streams must hear of it.
            let p = publish(shared, &mut host, true);
            let current = (r.status == 409).then_some(p.json);
            Err((r, current))
        }
    }
}

/// Carries out one request. `Ok(None)`: the answer is the status.
#[allow(clippy::too_many_arguments)]
fn command(host: &mut Host, engine: &mut dyn Engine, method: &str, parts: &[&str], field: Option<String>, body: &[u8], hash: u64, now: Instant, tied: Option<Output>, kept: bool) -> Result<Option<String>, Refusal> {
    let allowed = |o: Output| if tied.is_none_or(|t| t == o) { Ok(o) } else { Err(Refusal::new(403, "forbidden", "this listener serves another output")) };
    let named = |host: &Host, id: &str| {
        let id = Id::new(id).ok_or_else(|| Refusal::new(404, "no_such_output", "no such output"))?;
        host.find_output(&id).and_then(allowed)
    };
    match (method, parts) {
        ("GET", ["info"]) => return Ok(Some(host.info_json(engine))),
        ("GET", ["status"]) => {}
        ("POST", ["stop"]) => host.stop(engine),
        ("POST", ["session"]) => {
            let r = SessionRequest::parse(body)?;
            let id = random_id().map_err(|_| Refusal::new(503, "busy", "no random numbers").later())?;
            let id = host.take_session(r, format!("s-{id}"), now)?;
            return Ok(Some(host.session_json(&id)));
        }
        ("PUT", ["queue"]) => {
            let r = QueueRequest::parse(body)?;
            allowed(host.active())?;
            host.set_queue(engine, r, hash, now)?;
        }
        ("POST", ["transport"]) => {
            let r = TransportRequest::parse(body)?;
            allowed(host.active())?;
            host.transport(engine, r, hash, now)?;
        }
        ("PUT", ["active-output"]) => {
            let r = ActiveOutputRequest::parse(body)?;
            // Leaving another output would stop its music.
            allowed(host.active())?;
            allowed(host.find_output(&r.output_id)?)?;
            host.set_active(engine, r, hash, now)?;
        }
        ("PUT", ["outputs", id, "volume"]) => {
            let o = named(host, id)?;
            host.set_volume(engine, o, VolumeRequest::parse(body)?, hash, now)?;
        }
        // Reading is free, on a tied listener too.
        ("GET", ["outputs", id, "dsp"]) => {
            let id = Id::new(id).ok_or_else(|| Refusal::new(404, "no_such_output", "no such output"))?;
            return Ok(Some(host.dsp_json(engine, host.find_output(&id)?, kept)));
        }
        ("PUT", ["outputs", id, "dsp"]) => {
            let o = named(host, id)?;
            host.set_dsp(engine, o, DspRequest::parse(body)?, hash, now)?;
        }
        ("GET", ["listening-test"]) => return Ok(Some(host.listening_json(engine))),
        ("PUT", ["listening-test"]) => {
            allowed(host.active())?;
            host.prepare_listening(engine, ListeningRequest::parse(body)?, hash, now)?;
            return Ok(Some(host.listening_json(engine)));
        }
        ("POST", ["listening-test"]) => {
            allowed(host.active())?;
            host.listening_act(engine, ListeningAct::parse(body)?, hash, now)?;
            return Ok(Some(host.listening_json(engine)));
        }
        ("PUT", ["outputs", id, "guard"]) => {
            let o = named(host, id)?;
            host.set_guard(engine, o, GuardRequest::parse(body)?, hash, now)?;
        }
        _ => {
            let ["outputs", id, "guard"] = parts else { unreachable!("handle() checked the path") };
            let o = named(host, id)?;
            let n = field.and_then(|v| v.parse::<u64>().ok()).filter(|n| (1..=WHOLE_MAX).contains(n));
            host.end_guard(o, n.ok_or_else(|| Refusal::invalid("`generation` must be a whole number from 1"))?)?;
            host.tell_ceiling(engine, o);
        }
    }
    Ok(None)
}

/// An event stream, to its end: the client left, its place was given away, or the server stops.
fn events<E: Engine + 'static>(shared: &Shared<E>, slot: usize, mut stream: TcpStream, session: Option<String>) {
    let config = &shared.config;
    let timeout = config.write_timeout;
    let head = b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n";
    lock(&shared.clients).open_stream(slot, config.max_clients / 2, Instant::now());
    let counted = {
        let mut host = lock(&shared.host);
        let counted = host.stream_opened(session.as_deref());
        publish(shared, &mut host, true);
        counted
    };
    let mut seen = None;
    let mut wrote = Instant::now();
    let mut ok = write_all(&mut stream, head, timeout, &mut Instant::now).is_ok() && stream.set_read_timeout(Some(Duration::from_millis(1))).is_ok();
    while ok && !shared.stop.load(Ordering::SeqCst) {
        let event = {
            let mut host = lock(&shared.host);
            if seen == Some(host.published().seq) {
                host = shared.changed.wait_timeout(host, Duration::from_secs(1).min(config.keepalive)).unwrap_or_else(|e| e.into_inner()).0;
            }
            let p = host.published();
            (seen != Some(p.seq)).then(|| {
                seen = Some(p.seq);
                format!("event: status\nid: {}\ndata: {}\n\n", host.event_id(p.seq), p.json)
            })
        };
        // The client sends nothing on a stream: bytes are ignored, an end is the end.
        ok = !matches!(stream.peek(&mut [0u8; 1]), Ok(0)) && lock(&shared.clients).slots[slot].stream_since.is_some();
        let text = match event {
            Some(e) => e,
            None if wrote.elapsed() >= config.keepalive => ": keepalive\n\n".into(),
            None => continue,
        };
        ok = ok && write_all(&mut stream, text.as_bytes(), timeout, &mut Instant::now).is_ok();
        wrote = Instant::now();
    }
    if let (true, Some(id)) = (counted, session) {
        lock(&shared.host).stream_closed(&id, Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// A client that takes `take` bytes per write, each write lasting `each` on a clock that only this sink moves.
    struct Slow {
        clock: Rc<Cell<Instant>>,
        each: Duration,
        take: usize,
        taken: usize,
        allowed: Vec<Duration>,
    }

    impl Sink for Slow {
        fn set_timeout(&mut self, left: Duration) -> io::Result<()> {
            self.allowed.push(left);
            Ok(())
        }
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let allowed = *self.allowed.last().expect("a timeout is set before every write");
            if self.each > allowed {
                self.clock.set(self.clock.get() + allowed);
                return Err(io::ErrorKind::WouldBlock.into());
            }
            self.clock.set(self.clock.get() + self.each);
            let n = self.take.min(bytes.len());
            self.taken += n;
            Ok(n)
        }
    }

    /// A client that takes one byte a second gets five seconds in all, not five seconds per byte.
    #[test]
    fn an_answer_has_one_deadline_however_it_is_taken() {
        let start = Instant::now();
        let clock = Rc::new(Cell::new(start));
        let timeout = Duration::from_secs(5);
        let mut slow = Slow { clock: clock.clone(), each: Duration::from_secs(1), take: 1, taken: 0, allowed: Vec::new() };
        assert!(write_all(&mut slow, &[b'x'; 100], timeout, &mut || clock.get()).is_err(), "a 100 s answer went through a 5 s deadline");
        assert!(clock.get() - start <= timeout && slow.taken <= 5);
        // Each write was allowed only what was left.
        let want: Vec<Duration> = (1..=5).rev().map(Duration::from_secs).collect();
        assert_eq!(slow.allowed, want);
        clock.set(start);
        let mut quick = Slow { clock: clock.clone(), each: Duration::from_millis(10), take: 7, taken: 0, allowed: Vec::new() };
        write_all(&mut quick, &[b'x'; 100], timeout, &mut || clock.get()).expect("taken in time");
        assert_eq!(quick.taken, 100);
    }
}
