// SPDX-License-Identifier: MIT
//! The connect: one cancellable attempt on the calling thread (no thread of its own), its socket closed before it returns.
mod common;
use engine_loader::{Cancel, LoadError};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

// `sys` is private; the connect is reached through a load, which is what the product does.
use common::*;

/// Open descriptors of this process: a connect that was given up must have closed its socket before it returned (the
/// descriptor table is exact the moment the call returns, unlike procfs's task list after a thread's join).
fn fds() -> usize {
    std::fs::read_dir("/proc/self/fd").unwrap().count()
}

/// A listener that never accepts, with its accept queue full: the next connect's SYN is dropped and hangs. Returns the held
/// connections (they keep the queue full) and the address.
fn full_listener() -> (TcpListener, Vec<TcpStream>, SocketAddr) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let mut held = Vec::new();
    for _ in 0..20_000 {
        match TcpStream::connect_timeout(&addr, Duration::from_millis(40)) {
            Ok(s) => held.push(s),
            Err(_) => return (l, held, addr),
        }
    }
    panic!("the accept queue of {addr} did not fill in 20000 connections: this test cannot prove its point here");
}

#[test]
fn a_hanging_handshake_ends_at_the_deadline_or_a_cancel_and_leaves_no_socket() {
    let (_l, _held, addr) = full_listener();
    let mut cfg = config(&[&format!("http://{addr}")]);
    cfg.connect_timeout = Duration::from_millis(300);
    let uri = format!("http://{addr}/t/1.flac");
    let before = fds();

    // the deadline
    let started = Instant::now();
    assert_eq!(load(&cfg, &uri).unwrap_err(), LoadError::ConnectTimeout);
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(300) && took < Duration::from_secs(2), "{took:?}");

    // a cancel, many times: each returns promptly and none leaves anything running
    cfg.connect_timeout = Duration::from_secs(60);
    for _ in 0..5 {
        let cancel = Cancel::new();
        let c2 = cancel.clone();
        let (cfg, uri) = (cfg.clone(), uri.clone());
        let handle = std::thread::spawn(move || engine_loader::load_track(&cfg, &uri, &c2, &engine_loader::Budget::new(1 << 30)).map(|_| ()));
        std::thread::sleep(Duration::from_millis(60));
        let started = Instant::now();
        cancel.cancel();
        assert_eq!(handle.join().unwrap(), Err(LoadError::Cancelled));
        assert!(started.elapsed() < Duration::from_millis(500), "{:?}", started.elapsed());
    }
    assert_eq!(fds(), before, "a given-up connect left a socket open");

    // (in this one test, after the descriptors were counted: the fake server below opens some)
    connect_succeeds_and_refusal_is_its_own_kind();
}

fn connect_succeeds_and_refusal_is_its_own_kind() {
    let server = Server::start();
    server.ok("/t/1.flac", &flac::encode(&Spec::new(44_100, 16, 2, 3000)).bytes);
    load(&config(&[&server.origin()]), &server.url("/t/1.flac")).unwrap();
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", l.local_addr().unwrap());
    drop(l);
    assert_eq!(load(&config(&[&origin]), &format!("{origin}/t/1.flac")).unwrap_err(), LoadError::Connect);
}
