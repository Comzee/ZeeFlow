// SPDX-License-Identifier: MIT
//! Every way a load fails, each with its own kind.
mod common;
use common::*;
use engine_loader::{Budget, Cancel, Config, LoadError, UriError, load_track};
use std::net::TcpListener;
use std::time::{Duration, Instant};

const P: &str = "/t/1.flac";

fn small() -> Flac {
    flac::encode(&Spec::new(44_100, 16, 2, 20_000))
}

/// A server with `reply` on `/t/1.flac` and the config that allows it.
fn with(reply: Reply) -> (Server, Config) {
    let server = Server::start();
    server.route(P, reply);
    let cfg = config(&[&server.origin()]);
    (server, cfg)
}

fn serve_body(body: &[u8]) -> (Server, Config) {
    with(Reply::Ok(arc(body)))
}

/// The load must fail with `want`. The two ways to be wrong print differently: a track that
/// loaded, and another error.
fn expect(server: &Server, cfg: &Config, want: LoadError) {
    match load(cfg, &server.url(P)) {
        Err(got) if got == want => {}
        Err(got) => panic!("WRONG KIND: wanted {want:?}, got {got:?}"),
        Ok(t) => panic!("UNEXPECTED SUCCESS: wanted {want:?}, but a track of {} frames loaded", t.frames()),
    }
}

/// `cfg.check(uri)` must refuse with `want`.
fn refuse(cfg: &Config, uri: &str, want: UriError) {
    match cfg.check(uri) {
        Err(got) if got == want => {}
        Err(got) => panic!("WRONG KIND: {uri} wanted {want:?}, got {got:?}"),
        Ok(_) => panic!("UNEXPECTED ACCEPT: {uri} was allowed (wanted {want:?})"),
    }
}

// ---- the origin allow-list ---------------------------------------------------------------------------------------

#[test]
fn allow_list_refuses_userinfo_and_port_tricks() {
    // Known tricks, as text: the allowed origin is a prefix of each, and each goes elsewhere.
    let cfg = Config::new(&["http://192.168.1.20:8878"]).unwrap();
    assert!(cfg.check("http://192.168.1.20:8878/t/1.flac").is_ok());
    refuse(&cfg, "http://192.168.1.20:8878@evil/", UriError::UserInfo);
    refuse(&cfg, "http://192.168.1.20:8878@192.168.1.99:8878/t/1.flac", UriError::UserInfo);
    refuse(&cfg, "http://192.168.1.20:88780/t/1.flac", UriError::BadHost);
    refuse(&cfg, "http://192.168.1.20:8878.evil.example/t/1.flac", UriError::BadHost);
    refuse(&cfg, "http://192.168.1.20:8878:80/t/1.flac", UriError::BadHost);
    refuse(&cfg, "http://192.168.1.21:8878/t/1.flac", UriError::NotAllowed);
    refuse(&cfg, "http://192.168.1.20/t/1.flac", UriError::NotAllowed);
    // a port that is a text prefix of the other
    let cfg = Config::new(&["http://127.0.0.1:80"]).unwrap();
    refuse(&cfg, "http://127.0.0.1:8080/t/1.flac", UriError::NotAllowed);
    assert_eq!(cfg.check("http://127.0.0.1/t/1.flac").unwrap().origin.port, 80, "no port means 80");
}

#[test]
fn a_refused_origin_opens_no_socket() {
    let allowed = Server::start();
    let evil = Server::start();
    evil.ok(P, &small().bytes);
    allowed.ok(P, &small().bytes);
    let cfg = config(&[&allowed.origin()]);
    let a = allowed.origin().trim_start_matches("http://").to_string();
    let e = evil.origin().trim_start_matches("http://").to_string();
    let uris = [
        evil.url(P),
        format!("http://{a}@{e}{P}"),
        format!("http://{a}.{e}{P}"),
        format!("http://{a}:{e}{P}"),
        format!("http://{e}@{a}{P}"),
        format!("https://{a}{P}"),
        format!("http://{a}{P}#x"),
        format!("http://{a}/\r\nHost: {e}"),
        "http://localhost/t/1.flac".to_string(),
        String::new(),
    ];
    let results: Vec<_> = uris.iter().map(|u| load(&cfg, u).map(|t| t.frames())).collect();
    assert_eq!(evil.connections(), 0, "REFUSED URI REACHED THE OTHER SERVER");
    assert_eq!(allowed.connections(), 0, "REFUSED URI OPENED A SOCKET");
    for (uri, r) in uris.iter().zip(&results) {
        assert_eq!(r, &Err(LoadError::OriginRefused), "WRONG KIND: {uri:?}");
    }
    // and the allowed one works, so the zero above is not a server that never answers
    load(&cfg, &allowed.url(P)).unwrap();
    assert_eq!(allowed.connections(), 1);
}

#[test]
fn a_redirect_is_never_followed() {
    let evil = Server::start();
    evil.ok(P, &small().bytes);
    for code in [301u16, 302, 303, 307, 308] {
        let (server, cfg) = with(Reply::Redirect(code, evil.url(P)));
        expect(&server, &cfg, LoadError::Redirect(code));
    }
    // even to a URI on the allowed origin itself
    let (server, cfg) = with(Reply::Status(200));
    server.route(P, Reply::Redirect(302, server.url("/t/2.flac")));
    expect(&server, &cfg, LoadError::Redirect(302));
    assert_eq!(server.hits("/t/2.flac"), 0);
    assert_eq!(evil.connections(), 0, "the Location was followed");
}

// ---- the response ---------------------------------------------------------------------------------------------------

#[test]
fn statuses_other_than_200_are_errors() {
    for code in [404u16, 403, 416, 500, 503, 206, 204] {
        let (server, cfg) = with(Reply::Status(code));
        expect(&server, &cfg, LoadError::Status(code));
    }
    // a path the server has no route for is its 404
    let (server, cfg) = with(Reply::Status(200));
    assert_eq!(load(&cfg, &server.url("/t/404.flac")).unwrap_err(), LoadError::Status(404));
}

#[test]
fn a_connection_that_is_refused_is_its_own_kind() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", l.local_addr().unwrap());
    drop(l);
    let cfg = config(&[&origin]);
    assert_eq!(load(&cfg, &format!("{origin}{P}")).unwrap_err(), LoadError::Connect);
}

#[test]
fn bodies_that_are_not_the_declared_length() {
    let flac = small();
    // shorter: the server declares more than it sends and closes
    let (server, cfg) = with(Reply::Short { body: arc(&flac.bytes), declared: flac.bytes.len() + 1000 });
    expect(&server, &cfg, LoadError::ShortBody);
    // cut in half
    let half = &flac.bytes[..flac.bytes.len() / 2];
    let (server, cfg) = with(Reply::Short { body: arc(half), declared: flac.bytes.len() });
    expect(&server, &cfg, LoadError::ShortBody);
    // no body at all
    let (server, cfg) = with(Reply::Short { body: arc(b""), declared: 100 });
    expect(&server, &cfg, LoadError::ShortBody);
    // longer
    let (server, cfg) = with(Reply::Long { body: arc(&flac.bytes), extra: 10 });
    expect(&server, &cfg, LoadError::LongBody);
    // chunked and no length
    let (server, cfg) = with(Reply::Chunked(arc(&flac.bytes)));
    expect(&server, &cfg, LoadError::TransferEncoding);
    let (server, cfg) = with(Reply::NoLength(arc(&flac.bytes)));
    expect(&server, &cfg, LoadError::NoContentLength);
}

#[test]
fn a_short_body_is_an_error() {
    // The truncated body, whole, with a `Content-Length` that says more: the loader must not take what came.
    let flac = small();
    let cut = flac.frame_starts[3];
    let (server, cfg) = with(Reply::Short { body: arc(&flac.bytes[..cut]), declared: flac.bytes.len() });
    match load(&cfg, &server.url(P)) {
        Err(LoadError::ShortBody) => {}
        Ok(t) => panic!("UNEXPECTED SUCCESS: a body cut at a frame boundary, shorter than its Content-Length, loaded {} frames", t.frames()),
        Err(other) => panic!("WRONG KIND: a body cut at a frame boundary, shorter than its Content-Length, gave {other:?}"),
    }
}

#[test]
fn malformed_responses() {
    let flac = small();
    let (server, cfg) = with(Reply::Raw(arc(b"hello\r\n\r\n")));
    expect(&server, &cfg, LoadError::BadResponse);
    let (server, cfg) = with(Reply::Raw(arc(b"HTTP/1.1 200 OK\r\nContent-Length: 3")));
    expect(&server, &cfg, LoadError::BadResponse); // closed inside the header
    let (server, cfg) = with(Reply::Raw(arc(b"")));
    expect(&server, &cfg, LoadError::BadResponse);
    let mut huge = b"HTTP/1.1 200 OK\r\nX: ".to_vec();
    huge.extend(std::iter::repeat_n(b'a', 20_000));
    let (server, cfg) = with(Reply::Raw(arc(&huge)));
    expect(&server, &cfg, LoadError::HeaderTooLarge);
    let (server, cfg) = with(Reply::Raw(arc(b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 3\r\n\r\nabc")));
    expect(&server, &cfg, LoadError::BadResponse);
    let mut two = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 6\r\n\r\n".to_vec();
    two.extend_from_slice(&flac.bytes);
    let (server, cfg) = with(Reply::Raw(arc(&two)));
    expect(&server, &cfg, LoadError::BadResponse);
}

// ---- size and RAM ---------------------------------------------------------------------------------------------------

#[test]
fn the_size_caps_and_the_ram_budget() {
    let flac = small();
    let pcm = 20_000u64 * 2 * 2;
    let ws = engine_loader::decode::workspace_bytes(4096, 2);
    let body = flac.bytes.len() as u64;
    // body cap: refused from the header, before a byte of body is read
    let (server, mut cfg) = serve_body(&flac.bytes);
    cfg.max_body_bytes = body - 1;
    expect(&server, &cfg, LoadError::TooLarge);
    cfg.max_body_bytes = body;
    load(&cfg, &server.url(P)).unwrap();
    // PCM cap: from STREAMINFO, before the samples are allocated
    cfg.max_pcm_bytes = pcm - 1;
    expect(&server, &cfg, LoadError::TooLarge);
    cfg.max_pcm_bytes = pcm;
    load(&cfg, &server.url(P)).unwrap();
    // budget: the body alone does not fit; the body fits but not the samples and the block buffer beside it; exactly all fit
    cfg.ram_budget_bytes = body - 1;
    expect(&server, &cfg, LoadError::OverBudget);
    cfg.ram_budget_bytes = body + pcm + ws - 1;
    expect(&server, &cfg, LoadError::OverBudget);
    cfg.ram_budget_bytes = body + pcm + ws;
    let budget = Budget::new(cfg.ram_budget_bytes);
    let t = load_track(&cfg, &server.url(P), &Cancel::new(), &budget).unwrap();
    // the body and the block buffer are gone, the track holds its samples: that is all the budget still counts
    assert_eq!(budget.used(), pcm);
    drop(t);
    assert_eq!(budget.used(), 0, "a dropped track gives its RAM back");
    // a failed load gives back everything it took
    let (server, cfg2) = with(Reply::Ok(arc(&flac.bytes[..flac.bytes.len() - 100])));
    let budget = Budget::new(1 << 30);
    let r = load_track(&cfg2, &server.url(P), &Cancel::new(), &budget);
    assert!(r.is_err());
    assert_eq!(budget.used(), 0);
}

// ---- the FLAC -------------------------------------------------------------------------------------------------------

#[test]
fn not_flac() {
    for body in [&b"<html>not found</html>"[..], b"", b"fLaC", b"fLaC\x80\x00\x00\x22", &[0u8; 5000][..], &[0xFFu8; 100][..]] {
        let (server, cfg) = serve_body(body);
        expect(&server, &cfg, LoadError::NotFlac);
    }
}

#[test]
fn truncated_streams() {
    let flac = small();
    // cut at a frame boundary, with a Content-Length that matches: the frames are fine, the count is short
    let (server, cfg) = serve_body(&flac.bytes[..flac.frame_starts[2]]);
    expect(&server, &cfg, LoadError::SampleCount);
    // cut inside a frame
    let (server, cfg) = serve_body(&flac.bytes[..flac.frame_starts[2] + 40]);
    expect(&server, &cfg, LoadError::Corrupt);
    // a stream with a frame too many for STREAMINFO's count
    let mut spec = flac.spec;
    spec.frames = 20_000;
    let longer = flac::encode_with(&spec, Lies { total: Some(12_000), ..Lies::default() });
    let (server, cfg) = serve_body(&longer.bytes);
    expect(&server, &cfg, LoadError::SampleCount);
    // and one that holds fewer than STREAMINFO says
    let shorter = flac::encode_with(&spec, Lies { total: Some(30_000), ..Lies::default() });
    let (server, cfg) = serve_body(&shorter.bytes);
    expect(&server, &cfg, LoadError::SampleCount);
}

#[test]
fn a_damaged_frame_is_corrupt() {
    let flac = small();
    let end = flac.frame_starts[2];
    let positions = [
        flac.frame_starts[1] + 4,  // the frame number: header CRC-8
        flac.frame_starts[1] + 2,  // the sample rate code
        end - 1,                   // the frame's own CRC-16
        end - 2,
        end - 3,
        end - 10,                  // inside the residual
        end - 40,
        flac.frame_starts[1] + 200,
    ];
    let server = Server::start();
    let cfg = config(&[&server.origin()]);
    for pos in positions {
        let mut bytes = flac.bytes.clone();
        bytes[pos] ^= 0x10;
        server.ok(P, &bytes);
        assert_eq!(load(&cfg, &server.url(P)).unwrap_err(), LoadError::Corrupt, "byte {pos} of the second frame damaged");
    }
    // the undamaged file loads, so the cases above are the damage and not the server
    server.ok(P, &flac.bytes);
    load(&cfg, &server.url(P)).unwrap();
}

#[test]
fn md5_mismatch_is_an_error() {
    let flac = small();
    let mut wrong = flac::audio_md5(&flac.samples, 16);
    wrong[7] ^= 1;
    let bad = flac::encode_with(&flac.spec, Lies { md5: Some(wrong), ..Lies::default() });
    let (server, cfg) = serve_body(&bad.bytes);
    expect(&server, &cfg, LoadError::Md5Mismatch);
    // the same samples with the right MD5 load
    let (server, cfg) = serve_body(&flac.bytes);
    load(&cfg, &server.url(P)).unwrap();
}

#[test]
fn md5_is_over_the_samples_not_the_file() {
    // one sample different, every CRC valid (the encoder writes them over the changed sample), the MD5 of the original
    let spec = Spec::new(48_000, 24, 2, 6000);
    let good = flac::encode(&spec);
    let mut samples = good.samples.clone();
    samples[1234] ^= 0x100;
    let tampered = flac::encode_samples(&spec, samples, Lies { md5: Some(flac::audio_md5(&good.samples, 24)), ..Lies::default() });
    let (server, cfg) = serve_body(&tampered.bytes);
    expect(&server, &cfg, LoadError::Md5Mismatch);
}

#[test]
fn missing_md5_and_missing_length() {
    let flac = small();
    let none = flac::encode_with(&flac.spec, Lies { md5: Some([0; 16]), ..Lies::default() });
    let (server, mut cfg) = serve_body(&none.bytes);
    expect(&server, &cfg, LoadError::Md5Missing);
    cfg.require_md5 = false;
    let t = load(&cfg, &server.url(P)).unwrap();
    assert!(read_all(&t) == flac.samples);
    // an MD5 that is there is checked even when it is not required
    let mut wrong = flac::audio_md5(&flac.samples, 16);
    wrong[0] ^= 0xFF;
    let bad = flac::encode_with(&flac.spec, Lies { md5: Some(wrong), ..Lies::default() });
    server.ok(P, &bad.bytes);
    expect(&server, &cfg, LoadError::Md5Mismatch);
    // no total sample count (a stream written to a pipe)
    let unknown = flac::encode_with(&flac.spec, Lies { total: Some(0), ..Lies::default() });
    server.ok(P, &unknown.bytes);
    expect(&server, &cfg, LoadError::NoTotalSamples);
}

#[test]
fn formats_outside_the_supported_set() {
    // 16 and 24 bit only: 8, 12 and 20 bit are refused with their own kind, never converted
    for (rate, bits, channels, want) in [
        (44_100, 8, 2, LoadError::UnsupportedBitDepth),
        (44_100, 20, 2, LoadError::UnsupportedBitDepth),
        (44_100, 12, 2, LoadError::UnsupportedBitDepth),
        (8_000, 16, 2, LoadError::UnsupportedRate(8_000)),
        (22_050, 16, 2, LoadError::UnsupportedRate(22_050)),
        (32_000, 16, 2, LoadError::UnsupportedRate(32_000)),
        // Above 192 kHz, with the rate the refusal carries (so an error can name it).
        (352_800, 24, 2, LoadError::UnsupportedRate(352_800)),
        (384_000, 24, 2, LoadError::UnsupportedRate(384_000)),
        (44_100, 16, 3, LoadError::UnsupportedChannels),
        (96_000, 24, 6, LoadError::UnsupportedChannels),
    ] {
        let flac = flac::encode(&Spec::new(rate, bits, channels, 5000));
        let (server, cfg) = serve_body(&flac.bytes);
        assert_eq!(load(&cfg, &server.url(P)).unwrap_err(), want, "{rate} Hz {bits} bit {channels} ch");
    }
}

// ---- deadlines and cancel -------------------------------------------------------------------------------------------

fn timed(cfg: &Config, uri: &str) -> (LoadError, Duration) {
    let started = Instant::now();
    let err = load(cfg, uri).unwrap_err();
    (err, started.elapsed())
}

#[test]
fn a_silent_server_hits_the_header_deadline() {
    for reply in [Reply::Silent, Reply::HalfHeader, Reply::After { body: arc(&small().bytes), gate: Gate::new() }] {
        let (server, cfg) = with(reply);
        let (err, took) = timed(&cfg, &server.url(P));
        assert_eq!(err, LoadError::HeaderTimeout);
        assert!(took >= cfg.header_timeout && took < cfg.header_timeout + Duration::from_secs(2), "{took:?}");
    }
}

#[test]
fn a_stalled_body_hits_the_body_deadline() {
    let flac = small();
    let (server, cfg) = with(Reply::Stall { body: arc(&flac.bytes), send: 1000, gate: Gate::new() });
    let (err, took) = timed(&cfg, &server.url(P));
    assert_eq!(err, LoadError::BodyTimeout);
    assert!(took >= cfg.body_timeout && took < cfg.body_timeout + Duration::from_secs(2), "{took:?}");
    // the same stall released in time completes: the deadline is a limit, not a delay
    let gate = Gate::new();
    let mut cfg = cfg;
    cfg.body_timeout = Duration::from_secs(20);
    server.route(P, Reply::Stall { body: arc(&flac.bytes), send: 1000, gate: gate.clone() });
    let g = gate.clone();
    let opener = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        g.open();
    });
    let t = load(&cfg, &server.url(P)).unwrap();
    opener.join().unwrap();
    assert!(read_all(&t) == flac.samples);
}

#[test]
fn cancel_returns_promptly_from_every_wait() {
    let flac = small();
    for (reply, what) in [
        (Reply::Silent, "the header wait"),
        (Reply::Stall { body: arc(&flac.bytes), send: 500, gate: Gate::new() }, "the body"),
    ] {
        let server = Server::start();
        server.route(P, reply);
        let mut cfg = config(&[&server.origin()]);
        // deadlines far away: only the cancel can end this in time
        cfg.header_timeout = Duration::from_secs(60);
        cfg.body_timeout = Duration::from_secs(60);
        let cancel = Cancel::new();
        let url = server.url(P);
        let handle = {
            let (cfg, cancel) = (cfg.clone(), cancel.clone());
            std::thread::spawn(move || load_track(&cfg, &url, &cancel, &Budget::new(1 << 30)).map(|_| ()))
        };
        server.wait_hits(P, 1);
        let started = Instant::now();
        cancel.cancel();
        let r = handle.join().unwrap();
        assert_eq!(r, Err(LoadError::Cancelled), "{what}");
        assert!(started.elapsed() < Duration::from_secs(1), "{what}: cancel took {:?}", started.elapsed());
    }
}

// ---- the end of the body and the end of the stream ------------------------------------------------------------------

#[test]
fn a_server_that_keeps_the_connection_open_after_the_body_hits_the_body_deadline() {
    // `Connection: close` was sent: a server that is done closes. One that stays open is not taken as done (it could be about
    // to send the surplus bytes of a body longer than it declared).
    let flac = small();
    let (server, cfg) = with(Reply::NoClose { body: arc(&flac.bytes), gate: Gate::new() });
    let (err, took) = timed(&cfg, &server.url(P));
    assert_eq!(err, LoadError::BodyTimeout);
    assert!(took >= cfg.body_timeout && took < cfg.body_timeout + Duration::from_secs(2), "{took:?}");
}

#[test]
fn a_surplus_byte_that_arrives_late_is_a_long_body() {
    let flac = small();
    let gate = Gate::new();
    let (server, mut cfg) = with(Reply::LongLate { body: arc(&flac.bytes), gate: gate.clone() });
    cfg.body_timeout = Duration::from_secs(20);
    let opener = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        gate.open();
    });
    expect(&server, &cfg, LoadError::LongBody);
    opener.join().unwrap();
}

#[test]
fn a_cancel_while_waiting_for_the_end_of_the_body_returns_promptly() {
    let flac = small();
    let server = Server::start();
    server.route(P, Reply::NoClose { body: arc(&flac.bytes), gate: Gate::new() });
    let mut cfg = config(&[&server.origin()]);
    cfg.body_timeout = Duration::from_secs(60);
    let cancel = Cancel::new();
    let url = server.url(P);
    let handle = {
        let (cfg, cancel) = (cfg.clone(), cancel.clone());
        std::thread::spawn(move || load_track(&cfg, &url, &cancel, &Budget::new(1 << 30)).map(|_| ()))
    };
    server.wait_hits(P, 1);
    std::thread::sleep(Duration::from_millis(100)); // the body is in; the worker is at the last read
    let started = Instant::now();
    cancel.cancel();
    assert_eq!(handle.join().unwrap(), Err(LoadError::Cancelled));
    assert!(started.elapsed() < Duration::from_millis(500), "{:?}", started.elapsed());
}

#[test]
fn nothing_may_follow_the_last_frame() {
    let flac = small();
    let last = *flac.frame_starts.last().unwrap();
    let mut cases: Vec<(&str, Vec<u8>, LoadError)> = Vec::new();
    let with_tail = |tail: &[u8]| {
        let mut b = flac.bytes.clone();
        b.extend_from_slice(tail);
        b
    };
    // the first byte of another frame header (a reader that stops at a clean end would call this the end of the stream)
    cases.push(("one byte of a frame header", with_tail(&[0xFF]), LoadError::Corrupt));
    cases.push(("a sync code", with_tail(&[0xFF, 0xF8]), LoadError::Corrupt));
    cases.push(("a cut-off header", with_tail(&flac.bytes[last..last + 3]), LoadError::Corrupt));
    cases.push(("zero padding", with_tail(&[0, 0, 0, 0]), LoadError::Corrupt));
    cases.push(("text", with_tail(b"ID3"), LoadError::Corrupt));
    // a whole frame again: a number that is not the next
    cases.push(("the last frame repeated (its number is not the next one)", with_tail(&flac.bytes[last..]), LoadError::Corrupt));
    for (what, bytes, want) in cases {
        let (server, cfg) = serve_body(&bytes);
        match load(&cfg, &server.url(P)) {
            Err(got) if got == want => {}
            Err(got) => panic!("WRONG KIND: {what}: wanted {want:?}, got {got:?}"),
            Ok(t) => panic!("UNEXPECTED SUCCESS: {what}: a track of {} frames loaded", t.frames()),
        }
    }
}

#[test]
fn a_frame_that_names_another_format_than_streaminfo_is_corrupt() {
    // the frames say 48 kHz, STREAMINFO says 44.1 kHz: the samples are valid and the MD5 is right, the rate is not the file's
    let mut spec = Spec::new(44_100, 16, 2, 9000);
    spec.style.frame_rate = Some(48_000);
    let (server, cfg) = serve_body(&flac::encode(&spec).bytes);
    expect(&server, &cfg, LoadError::Corrupt);
    let mut spec = Spec::new(44_100, 16, 2, 9000);
    spec.style.frame_bps = Some(24);
    let (server, cfg) = serve_body(&flac::encode(&spec).bytes);
    expect(&server, &cfg, LoadError::Corrupt);
    // naming the same format is fine
    let mut spec = Spec::new(44_100, 16, 2, 9000);
    spec.style.frame_rate = Some(44_100);
    spec.style.frame_bps = Some(16);
    let (server, cfg) = serve_body(&flac::encode(&spec).bytes);
    load(&cfg, &server.url(P)).unwrap();
}

#[test]
fn the_decode_is_cancellable_at_every_poll_point() {
    use engine_loader::{decode, http};
    // 20,000 frames in 4096-frame blocks: five frames
    let flac = small();
    let (server, cfg) = serve_body(&flac.bytes);
    let target = cfg.check(&server.url(P)).unwrap();
    let run = |cancel: &Cancel| {
        let budget = Budget::new(cfg.ram_budget_bytes);
        let body = http::fetch(&cfg, &target, &Cancel::new(), &budget).unwrap();
        let r = decode::decode(&cfg, &server.url(P), body, cancel, &budget).map(|t| t.frames());
        assert_eq!(budget.used(), 0, "nothing stays reserved after the track is dropped or the decode failed");
        r
    };
    let counting = Cancel::new();
    assert_eq!(run(&counting), Ok(20_000));
    let polls = counting.polls();
    assert_eq!(polls, 5 + 1, "one poll per frame and one after the last, before the track is returned");
    for n in 0..polls {
        assert_eq!(run(&Cancel::trip_after(n)), Err(LoadError::Cancelled), "a cancel at poll {n} was not honoured");
    }
    assert_eq!(run(&Cancel::trip_after(polls)), Ok(20_000));
}

#[test]
fn the_frame_numbers_must_follow_the_timeline() {
    // the second frame says it starts at sample 0 again (variable blocks) / is frame 0 again (fixed blocks): the CRCs are right,
    // the samples and the MD5 too, the stream's timeline is not
    for variable in [true, false] {
        let mut spec = Spec::new(44_100, 16, 2, 20_000);
        spec.block = 1000;
        spec.style = flac::Style { variable, number_lie: true, ..Default::default() };
        let (server, cfg) = serve_body(&flac::encode(&spec).bytes);
        match load(&cfg, &server.url(P)) {
            Err(LoadError::Corrupt) => {}
            Ok(t) => panic!("UNEXPECTED SUCCESS: a {} stream whose frames all say 0 loaded {} frames", if variable { "variable" } else { "fixed" }, t.frames()),
            Err(other) => panic!("WRONG KIND: {other:?}"),
        }
    }
    // the honest streams of both kinds load (tests/formats.rs has them in every form)
    for variable in [true, false] {
        let mut spec = Spec::new(44_100, 16, 2, 20_000);
        spec.block = 1000;
        spec.style = flac::Style { variable, ..Default::default() };
        let (server, cfg) = serve_body(&flac::encode(&spec).bytes);
        load(&cfg, &server.url(P)).unwrap();
    }
}

#[test]
fn exactly_one_streaminfo() {
    let flac = small();
    // a second STREAMINFO (a copy of the first) right after it
    let mut bytes = flac.bytes[..4].to_vec();
    bytes.push(0x00); // the first is no longer the last block
    bytes.extend_from_slice(&flac.bytes[5..42]);
    bytes.extend_from_slice(&flac.bytes[4..42]); // the copy: header (last block) + 34 bytes
    bytes.extend_from_slice(&flac.bytes[42..]);
    let (server, cfg) = serve_body(&bytes);
    match load(&cfg, &server.url(P)) {
        Err(LoadError::Corrupt) => {}
        Ok(t) => panic!("UNEXPECTED SUCCESS: a file with two STREAMINFO blocks loaded {} frames", t.frames()),
        Err(other) => panic!("WRONG KIND: {other:?}"),
    }
}
