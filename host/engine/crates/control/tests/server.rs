// SPDX-License-Identifier: MIT
//! The sockets: who may come in, how many, for how long, and the event streams.
mod common;
use common::*;
use engine_control::engine::PlayErrorCode;
use engine_control::fake::Track;
use engine_control::server::{Listen, Server};
use std::io::{BufReader, Read, Write};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn the_token_is_asked_for_everywhere() {
    let mut c = config();
    c.token = Some(TOKEN.into());
    let rig = Rig::with(c);
    for (method, path) in [("GET", "/v1/info"), ("GET", "/v1/status"), ("GET", "/v1/events"), ("POST", "/v1/stop"), ("GET", "/nothing")] {
        refused(rig.call(method, path, ""), 401, "unauthorized");
        refused(call(rig.addr, method, path, "Authorization: Bearer 0123456789abcdef0123456789abcdeX\r\n", ""), 401, "unauthorized");
        refused(call(rig.addr, method, path, &format!("Authorization: Basic {TOKEN}\r\n"), ""), 401, "unauthorized");
    }
    ok(call(rig.addr, "GET", "/v1/status", &format!("Authorization: Bearer {TOKEN}\r\n"), ""));
}

#[test]
fn a_weak_configuration_does_not_start() {
    let engine = || Arc::new(Mutex::new(fake()));
    let starts = |change: &dyn Fn(&mut engine_control::server::Config)| {
        let mut c = config();
        change(&mut c);
        Server::start(c, engine()).map(Server::stop).is_ok()
    };
    assert!(starts(&|_| {}));
    assert!(!starts(&|c| c.token = Some("short".into())));
    assert!(!starts(&|c| c.start.0 = 2));
    assert!(!starts(&|c| c.outputs[1].id = c.outputs[0].id));
    assert!(!starts(&|c| c.outputs[1].max_step_up_db = 0.0));
    assert!(!starts(&|c| c.listen.clear()));
    assert!(!starts(&|c| c.max_clients = 3));
    // an output that does not come up: no control port
    let e = engine();
    e.lock().unwrap().fault = Some(engine_control::fake::Fault::EnableFails);
    assert!(Server::start(config(), e).is_err());
}

#[test]
fn web_pages_and_foreign_names_are_refused() {
    let rig = Rig::new();
    refused(call(rig.addr, "POST", "/v1/stop", "Origin: http://192.168.1.20\r\n", ""), 403, "forbidden");
    for head in ["GET /v1/status HTTP/1.1\r\nHost: evil.example\r\n\r\n", "GET /v1/status HTTP/1.1\r\n\r\n"] {
        let mut s = connect(rig.addr);
        s.write_all(head.as_bytes()).unwrap();
        refused(receive(&mut BufReader::new(s)).unwrap(), 403, "forbidden");
    }
}

#[test]
fn broken_http_has_an_answer() {
    let rig = Rig::new();
    refused(rig.call("GET", "/v2/status", ""), 404, "bad_request");
    refused(rig.call("GET", "/v1/outputs/speakers", ""), 404, "bad_request");
    refused(rig.call("DELETE", "/v1/queue", ""), 405, "bad_request");
    refused(rig.call("PUT", "/v1/queue", ""), 411, "bad_request");
    for (head, status) in [
        ("POST /v1/session HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n{}", 415),
        ("POST /v1/session HTTP/1.1\r\nHost: localhost\r\nContent-Length: 99999999\r\n\r\n{}", 413),
        ("POST /v1/session HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n", 411),
        ("nonsense\r\n\r\n", 400),
    ] {
        let mut s = connect(rig.addr);
        s.write_all(head.as_bytes()).unwrap();
        refused(receive(&mut BufReader::new(s)).unwrap(), status, "bad_request");
    }
}

#[test]
fn one_connection_many_requests() {
    let rig = Rig::new();
    let mut s = connect(rig.addr);
    let mut r = BufReader::new(s.try_clone().unwrap());
    for _ in 0..3 {
        send(&mut s, "GET", "/v1/status", "", "");
        ok(receive(&mut r).unwrap());
    }
    // two at once, the second in pieces, and a body that waits to be asked for
    send(&mut s, "GET", "/v1/info", "", "");
    s.write_all(b"GET /v1/sta").unwrap();
    ok(receive(&mut r).unwrap());
    std::thread::sleep(Duration::from_millis(30));
    s.write_all(b"tus HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    ok(receive(&mut r).unwrap());
    s.write_all(b"POST /v1/session HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nExpect: 100-continue\r\nContent-Length: 19\r\n\r\n").unwrap();
    let mut go = [0u8; 25];
    r.read_exact(&mut go).unwrap();
    assert_eq!(&go, b"HTTP/1.1 100 Continue\r\n\r\n");
    s.write_all(br#"{"client_name":"x"}"#).unwrap();
    ok(receive(&mut r).unwrap());
}

#[test]
fn a_listener_can_be_tied_to_one_output() {
    let mut c = config();
    let any = SocketAddr::from(([127, 0, 0, 1], 0));
    c.listen = vec![Listen { addr: any, output: None }, Listen { addr: any, output: Some(HEADPHONES) }];
    let rig = Rig::with(c);
    let (all, tied) = (rig.addrs[0], rig.addrs[1]);
    let client = Client::new(rig.session("x"));
    let put = |at, path: &str, body: String| call(at, "PUT", path, "", &body);
    refused(put(tied, "/v1/queue", client.queue(0, "a", "")), 403, "forbidden");
    refused(put(tied, "/v1/active-output", client.body(r#""output_id":"headphones""#)), 403, "forbidden");
    refused(put(tied, "/v1/outputs/speakers/volume", r#"{"level_db":-50}"#.into()), 403, "forbidden");
    ok(put(tied, "/v1/outputs/headphones/volume", r#"{"level_db":-50}"#.into()));
    ok(call(tied, "GET", "/v1/status", "", ""));
    ok(call(tied, "POST", "/v1/stop", "", ""));
    ok(put(all, "/v1/active-output", client.body(r#""output_id":"headphones""#)));
    ok(put(tied, "/v1/queue", client.queue(0, "a", "")));
    refused(put(tied, "/v1/active-output", client.body(r#""output_id":"speakers""#)), 403, "forbidden");
}

#[test]
fn the_event_stream_tells_everything_once() {
    let rig = Rig::new();
    let mut ev = Events::open(rig.addr, "");
    let first = ev.next().unwrap();
    assert_eq!(text(&first, "state"), "stopped");
    let c = Client::new(rig.session("x"));
    ok(rig.call("PUT", "/v1/queue", &c.queue(0, "ab", r#","start":{"item_id":"a","play":true}"#)));
    let s = ev.until(|v| text(v, "state") == "playing");
    assert!(num(&s, "seq") > num(&first, "seq"));
    // what the engine does by itself comes too, and row and serial change in the same event
    rig.engine().advance(99.0);
    rig.engine().advance(2.0);
    let s = ev.until(|v| num(v, "play_serial") == 2.0);
    assert_eq!(text(&s, "current_item_id"), "b");
    rig.engine().fail(PlayErrorCode::OutputLost);
    let s = ev.until(|v| text(v, "state") == "stopped");
    assert_eq!(text(&s, "last_error.code"), "output_lost", "never a stop without its reason");
}

#[test]
fn positions_come_once_a_second_and_silence_has_comments() {
    let mut c = config();
    c.keepalive = Duration::from_millis(300);
    let rig = Rig::with(c);
    rig.engine().track(&url("a"), Track::Plays(1000.0));
    let c = Client::new(rig.session("x"));
    ok(rig.call("PUT", "/v1/queue", &c.queue(0, "a", r#","start":{"item_id":"a","play":true}"#)));
    let mut ev = Events::open(rig.addr, "");
    ev.next().unwrap();
    let (mut events, mut comments, began) = (0, 0, Instant::now());
    let engine = rig.engine.clone();
    let clock = std::thread::spawn(move || (0..50).for_each(|_| {
        std::thread::sleep(Duration::from_millis(50));
        engine.lock().unwrap().advance(0.05);
    }));
    while began.elapsed() < Duration::from_millis(2500) {
        if ev.next().is_some() { events += 1 } else { comments += 1 }
    }
    clock.join().unwrap();
    assert!((1..=3).contains(&events), "{events} events in 2.5 s");
    assert!(comments >= 3, "{comments}");
}

#[test]
fn an_open_stream_keeps_the_session() {
    let mut c = config();
    c.session_grace = Duration::from_millis(200);
    let rig = Rig::with(c);
    let id = rig.session("living room");
    let ev = Events::open(rig.addr, &format!("?session_id={id}"));
    std::thread::sleep(Duration::from_millis(400));
    refused(rig.call("POST", "/v1/session", r#"{"client_name":"y"}"#), 409, "session_held");
    // the stream ends: after the grace the session may be taken without asking
    drop(ev);
    let until = Instant::now() + Duration::from_secs(5);
    while rig.call("POST", "/v1/session", r#"{"client_name":"y"}"#).0 != 200 {
        assert!(Instant::now() < until, "the session is held for ever");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn streams_leave_room_for_a_stop() {
    let mut c = config();
    c.max_clients = 6;
    let rig = Rig::with(c);
    let mut streams: Vec<Events> = Vec::new();
    for _ in 0..3 {
        streams.push(Events::open(rig.addr, ""));
        std::thread::sleep(Duration::from_millis(20));
    }
    // one more: the oldest ends, the others stay
    let mut newest = Events::open(rig.addr, "");
    assert!(streams.remove(0).ended());
    ok(rig.call("POST", "/v1/stop", ""));
    newest.next().unwrap();
    rig.session("x");
    newest.until(|v| text(v, "session.client_name") == "x");
    streams[0].until(|v| text(v, "session.client_name") == "x");
}

#[test]
fn a_full_house_gives_the_place_of_the_idle_one() {
    let mut c = config();
    c.max_clients = 4;
    c.idle_timeout = Duration::from_millis(300);
    let rig = Rig::with(c);
    let mut idle: Vec<_> = (0..4).map(|_| connect(rig.addr)).collect();
    for s in &mut idle {
        send(s, "GET", "/v1/status", "", "");
        ok(receive(&mut BufReader::new(s.try_clone().unwrap())).unwrap());
    }
    // nobody idle long enough: closed at once
    let mut s = connect(rig.addr);
    let _ = s.write_all(b"GET /v1/status HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(matches!(s.read(&mut [0u8; 1]), Ok(0) | Err(_)));
    std::thread::sleep(Duration::from_millis(400));
    ok(rig.call("GET", "/v1/status", ""));
    let mut ended = 0;
    for s in &mut idle {
        s.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        ended += matches!(s.read(&mut [0u8; 1]), Ok(0)) as u32;
    }
    assert_eq!(ended, 1, "one gave its place, the others stay");
}

#[test]
fn an_unfinished_request_has_an_end() {
    let mut c = config();
    c.request_timeout = Duration::from_millis(300);
    let rig = Rig::with(c);
    let mut s = connect(rig.addr);
    let began = Instant::now();
    s.write_all(b"GET /v1/status HT").unwrap();
    for _ in 0..3 {
        std::thread::sleep(Duration::from_millis(80));
        let _ = s.write_all(b"T");
    }
    assert!(matches!(s.read(&mut [0u8; 1]), Ok(0) | Err(_)));
    assert!(began.elapsed() < Duration::from_secs(2), "bytes that complete nothing do not keep a connection");
}

#[test]
fn stop_ends_every_thread_with_streams_and_idle_connections_open() {
    let mut rig = Rig::new();
    let _idle = connect(rig.addr);
    let mut ev = Events::open(rig.addr, "");
    let began = Instant::now();
    rig.server.take().unwrap().stop();
    assert!(began.elapsed() < Duration::from_secs(3), "{:?}", began.elapsed());
    assert!(ev.ended());
    assert_eq!(Arc::strong_count(&rig.engine), 1, "no thread holds the engine");
}
