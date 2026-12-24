// SPDX-License-Identifier: MIT
//! The progressive load (README "The progressive load"): a track is handed out as playable once its lead is decoded,
//! while the rest still arrives, and reads only its decoded frames; it ends as the same track, whole, or failed (and says
//! so itself); and the decode of a body that arrives in pieces is exactly the whole-body decode, samples and errors.
mod common;
use common::*;
use engine_loader::{Budget, Cancel, Entry, LoadError, Loader, SlotView, decode, load_track_progressive};
use std::sync::Arc;
use std::time::Duration;

const T: Duration = Duration::from_secs(30);

fn spec() -> Spec {
    // 10 s of 44.1 kHz / 16-bit stereo in 4096-frame blocks
    Spec::new(44_100, 16, 2, 441_000)
}

/// The samples of `t` it can give now, from the start (at least as many frames as were decoded when it was called; the
/// decoder may move on meanwhile).
fn read_available(t: &engine_loader::Track) -> Vec<i32> {
    let ch = t.format().channels as usize;
    let had = t.available();
    let mut out = vec![0i32; t.frames() as usize * ch];
    let n = t.read(0, &mut out);
    assert!(n as u64 >= had && n as u64 <= t.available());
    out.truncate(n * ch);
    out
}

#[test]
fn a_track_is_playable_while_its_body_still_arrives() {
    let flac = flac::encode(&spec());
    let server = Server::start();
    let gate = Gate::new();
    // about 4 s of the 10 s sent, the rest held
    let send = flac.bytes.len() * 4 / 10;
    server.route("/t/1.flac", Reply::Stall { body: arc(&flac.bytes), send, gate: gate.clone() });
    let mut cfg = config(&[&server.origin()]);
    cfg.body_timeout = T;
    cfg.lead = Duration::from_secs(2);
    let l = Loader::start(cfg);
    l.set_list(&[Entry { id: "r1".into(), uri: server.url("/t/1.flac") }], Some("r1")).unwrap();
    let t = match l.wait_current_playable(T) {
        SlotView::Streaming(t) => t,
        other => panic!("not playable while the body arrives: {other:?}"),
    };
    // STREAMINFO's length and format are known; the lead and more is decoded, not all of it
    assert_eq!((t.frames(), t.format().rate, t.source_bytes()), (441_000, 44_100, flac.bytes.len() as u64));
    assert!(t.available() >= 2 * 44_100 && t.available() < 441_000 && !t.is_complete() && t.failure().is_none(), "{t:?}");
    // a read gives the decoded frames, and they are the stream's; never a frame past them
    let have = read_available(&t);
    assert!(have == flac.samples[..have.len()]);
    let mut more = [0i32; 64];
    let at = t.available();
    let n = t.read(at, &mut more);
    assert!(at + n as u64 <= t.available(), "a read never reaches past the decoded frames");
    assert_eq!(t.read(t.frames(), &mut more), 0);
    // the other waits wait on through it: still loading
    assert!(matches!(l.wait_current(Duration::from_millis(200)), SlotView::Streaming(_)));
    assert!(matches!(l.current(), SlotView::Streaming(_)));
    // the bytes taken in are those sent, at most; once all are, the decoded frames stand still while the transfer is held
    let t0 = std::time::Instant::now();
    while t.progress().taken_bytes() < send as u64 {
        assert!(t0.elapsed() < Duration::from_secs(300), "the sent bytes were never taken in: {}", t.progress().taken_bytes());
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(t.progress().taken_bytes(), send as u64);
    let held = t.available();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(t.available(), held);
    gate.open();
    match l.wait_current(T) {
        SlotView::Ready(r) => assert!(Arc::ptr_eq(&r, &t), "the same track, not a second load"),
        other => panic!("{other:?}"),
    }
    assert!(t.is_complete() && t.available() == t.frames() && t.progress().taken_bytes() == flac.bytes.len() as u64);
    assert!(read_all(&t) == flac.samples);
    assert_eq!(server.hits("/t/1.flac"), 1);
}

#[test]
fn a_transfer_that_breaks_off_fails_the_track_it_handed_out() {
    let flac = flac::encode(&spec());
    let server = Server::start();
    let gate = Gate::new();
    server.route("/t/1.flac", Reply::Cut { body: arc(&flac.bytes), send: flac.bytes.len() / 2, gate: gate.clone() });
    let mut cfg = config(&[&server.origin()]);
    cfg.body_timeout = T;
    let l = Loader::start(cfg.clone());
    l.set_list(&[Entry { id: "r1".into(), uri: server.url("/t/1.flac") }], Some("r1")).unwrap();
    let t = l.wait_current_playable(T).playable().cloned().expect("playable");
    let had = t.available();
    gate.open();
    assert!(matches!(l.wait_current(T), SlotView::Failed(LoadError::ShortBody)));
    // the track says so itself, keeps what it decoded (each frame CRC-checked) and gets no more
    assert_eq!(t.failure(), Some(LoadError::ShortBody));
    assert!(t.available() >= had && t.available() < t.frames() && !t.is_complete());
    let have = read_available(&t);
    assert!(have == flac.samples[..have.len()]);
    // the RAM goes when the last handle does
    drop(l);
    drop(t);
    // and the plain load of the same: the same error, nothing handed out
    let budget = Budget::new(cfg.ram_budget_bytes);
    let server2 = Server::start();
    server2.route("/t/1.flac", Reply::Short { body: arc(&flac.bytes[..flac.bytes.len() / 2]), declared: flac.bytes.len() });
    let mut handed = 0;
    let mut cfg2 = config(&[&server2.origin()]);
    cfg2.body_timeout = T;
    let r = load_track_progressive(&cfg2, &server2.url("/t/1.flac"), &Cancel::new(), &budget, &mut |_| handed += 1);
    assert_eq!(r.err(), Some(LoadError::ShortBody));
    assert!(handed <= 1);
    assert_eq!(budget.used(), 0, "a failed load gives back everything it took");
}

#[test]
fn a_track_shorter_than_the_lead_is_handed_out_whole() {
    let flac = flac::encode(&Spec::new(48_000, 24, 2, 20_000));
    let server = Server::start();
    server.ok("/t/1.flac", &flac.bytes);
    let cfg = config(&[&server.origin()]);
    let mut seen = None;
    let t = load_track_progressive(&cfg, &server.url("/t/1.flac"), &Cancel::new(), &Budget::new(cfg.ram_budget_bytes), &mut |t| seen = Some(t.available())).unwrap();
    assert_eq!(seen, Some(20_000), "handed out when all of it was decoded");
    assert!(t.is_complete() && read_all(&t) == flac.samples);
}

/// Splits of a body: one byte at a time over the start, then pieces of every size from a few bytes to most of a frame.
fn splits(len: usize) -> Vec<Vec<usize>> {
    let mut out = vec![vec![1; 400], vec![7; len / 7 + 1], vec![1000; len / 1000 + 1], vec![42; 50]];
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for _ in 0..6 {
        let mut v = Vec::new();
        let mut sum = 0;
        while sum < len {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let p = 1 + (seed % 20_000) as usize;
            v.push(p);
            sum += p;
        }
        out.push(v);
    }
    out
}

#[test]
fn the_decode_of_a_body_in_pieces_is_the_whole_bodys() {
    let cfg = config(&["http://127.0.0.1:1"]);
    let budget = Budget::new(cfg.ram_budget_bytes);
    // every subframe and residual form, mono and stereo, 16 and 24 bit, big metadata before the frames
    let mut streams: Vec<Flac> = flac::style_variants().into_iter().map(|style| flac::encode(&Spec { style, ..Spec::new(44_100, 24, 2, 20_000) })).collect();
    let mut big = Spec::new(96_000, 16, 1, 30_000);
    big.style.vorbis = 300_000;
    streams.push(flac::encode(&big));
    for f in &streams {
        for pieces in splits(f.bytes.len()) {
            let t = decode::decode_in_pieces(&cfg, "u", &f.bytes, &pieces, &Cancel::new(), &budget).unwrap();
            assert!(read_all(&t) == f.samples, "{:?} in pieces {:?}...", f.spec.style, &pieces[..pieces.len().min(4)]);
        }
    }
    // the one 32 MiB frame: tried again as twice the bytes arrive, so it costs a few decodes of it, not one per piece
    let (bytes, samples) = flac::long_unary_stream();
    let t = decode::decode_in_pieces(&cfg, "u", &bytes, &vec![65_536; bytes.len() / 65_536 + 1], &Cancel::new(), &budget).unwrap();
    assert!(read_all(&t) == samples);
    drop(t);
    assert_eq!(budget.used(), 0);
}

#[test]
fn a_damaged_body_in_pieces_fails_as_the_whole_body_does() {
    let cfg = config(&["http://127.0.0.1:1"]);
    let budget = Budget::new(cfg.ram_budget_bytes);
    let f = flac::encode(&Spec::new(44_100, 16, 2, 30_000));
    let mut cases: Vec<Vec<u8>> = Vec::new();
    // a flipped bit inside a frame (its CRC fails), a cut inside the last frame, a byte after the last frame, a wrong MD5
    let mut flipped = f.bytes.clone();
    flipped[f.frame_starts[3] + 20] ^= 0x10;
    cases.push(flipped);
    cases.push(f.bytes[..f.bytes.len() - 5].to_vec());
    let mut long = f.bytes.clone();
    long.push(0);
    cases.push(long);
    cases.push(flac::encode_with(&f.spec, Lies { md5: Some([7; 16]), total: None }).bytes);
    cases.push(flac::encode_with(&f.spec, Lies { md5: None, total: Some(29_000) }).bytes);
    cases.push(f.bytes[..30].to_vec());
    for body in &cases {
        let whole = decode::decode_in_pieces(&cfg, "u", body, &[], &Cancel::new(), &budget).map(|t| t.frames());
        assert!(whole.is_err(), "the case is damaged");
        for pieces in splits(body.len()) {
            let r = decode::decode_in_pieces(&cfg, "u", body, &pieces, &Cancel::new(), &budget).map(|t| t.frames());
            assert_eq!(r, whole, "pieces {:?}...", &pieces[..pieces.len().min(4)]);
        }
    }
    assert_eq!(budget.used(), 0);
}

#[test]
fn every_frame_decodes_once_the_whole_body_is_in_not_when_the_connection_closes() {
    // A server may keep the connection open after the body (one that ignores `Connection: close`): the last frames are
    // decoded as their bytes arrive, so a track whose body is all in is playable to its end before its load is done.
    let cfg = config(&["http://127.0.0.1:1"]);
    let budget = Budget::new(cfg.ram_budget_bytes);
    let f = flac::encode(&Spec::new(44_100, 16, 2, 88_200));
    let len = f.bytes.len();
    let last = *f.frame_starts.last().unwrap();
    // a read that ends inside the last frame, or a few frames before the end, then one with the rest
    for cut in [len - 1, len - 100, last + 1, f.frame_starts[f.frame_starts.len() - 3] + 7] {
        let n = decode::decoded_before_end(&cfg, "u", &f.bytes, &[cut, len - cut], &Cancel::new(), &budget).unwrap();
        assert_eq!(n, 88_200, "the body read up to {cut} of {len} bytes, then the rest");
    }
    // and every split that brings the whole body
    for pieces in splits(len).into_iter().filter(|p| p.iter().sum::<usize>() >= len) {
        let n = decode::decoded_before_end(&cfg, "u", &f.bytes, &pieces, &Cancel::new(), &budget).unwrap();
        assert_eq!(n, 88_200, "pieces {:?}...", &pieces[..pieces.len().min(4)]);
    }
    assert_eq!(budget.used(), 0);
}

#[test]
fn the_end_of_the_stream_that_came_with_the_last_bytes_is_read_however_long_their_decode_took() {
    // The whole body and the end of the stream are sent at once; the decode of the last frames (done on the read that
    // completes the body) takes longer than the whole body deadline. The end is on the socket already: the body
    // loads, and a surplus byte sent with it is still a body longer than it declared. Nothing waits on a race: the bytes
    // have the whole deadline (15 s) to arrive, and the last callback outlasts it whatever the machine's load.
    let flac = flac::encode(&Spec::new(44_100, 16, 2, 20_000));
    let deadline = Duration::from_secs(15);
    let run = |reply: Reply| {
        let server = Server::start();
        server.route("/t/1.flac", reply);
        let mut cfg = config(&[&server.origin()]);
        cfg.body_timeout = deadline;
        let target = cfg.check(&server.url("/t/1.flac")).unwrap();
        let budget = Budget::new(cfg.ram_budget_bytes);
        let mut last = false;
        let r = engine_loader::http::fetch_progressive(&cfg, &target, &Cancel::new(), &budget, &mut |data, declared| {
            if data.len() as u64 == declared {
                last = true;
                std::thread::sleep(deadline + Duration::from_secs(1));
            }
            Ok(())
        });
        assert!(last, "the body was completed by a read, not with the header");
        r.map(|b| b.bytes.len())
    };
    // both at once: the test takes one deadline, not two
    let (whole, surplus) = std::thread::scope(|sc| {
        let a = sc.spawn(|| run(Reply::Ok(arc(&flac.bytes))));
        let b = sc.spawn(|| run(Reply::Long { body: arc(&flac.bytes), extra: 1 }));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(whole, Ok(flac.bytes.len()), "the body loads, not BodyTimeout");
    assert_eq!(surplus, Err(LoadError::LongBody));
}
