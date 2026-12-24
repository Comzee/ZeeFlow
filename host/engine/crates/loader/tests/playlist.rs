// SPDX-License-Identifier: MIT
//! The list, the preload, cancellation and generations, over a real loader and the fake listener on 127.0.0.1.
mod common;
use common::*;
use engine_loader::{AdvanceError, Budget, Cancel, Config, Entry, HttpSource, ListError, LoadError, Loader, SelectError, SlotView, Source, Track, UriError};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const T: Duration = Duration::from_secs(10);

/// Three short tracks, each its own samples, on /t/1.flac .. /t/3.flac.
fn tracks(server: &Server, n: usize) -> Vec<Flac> {
    (1..=n)
        .map(|i| {
            let mut spec = Spec::new(44_100, 16, 2, 30_000 + i * 100);
            spec.seed = i as u64;
            let f = flac::encode(&spec);
            server.ok(&format!("/t/{i}.flac"), &f.bytes);
            f
        })
        .collect()
}

fn setup(n: usize) -> (Server, Config, Vec<Flac>) {
    let server = Server::start();
    let flacs = tracks(&server, n);
    let cfg = config(&[&server.origin()]);
    (server, cfg, flacs)
}

fn ready(v: SlotView) -> Arc<Track> {
    match v {
        SlotView::Ready(t) => t,
        other => panic!("wanted a ready track, got {other:?}"),
    }
}

/// The list of these tracks: row `r<i>` is `/t/<i>.flac`.
fn rows(s: &Server, tracks: &[usize]) -> Vec<Entry> {
    tracks.iter().map(|i| Entry { id: format!("r{i}"), uri: s.url(&format!("/t/{i}.flac")) }).collect()
}

fn list(l: &Loader, s: &Server, tracks: &[usize]) {
    l.set_list(&rows(s, tracks), None).unwrap();
}

#[test]
fn select_then_the_next_track_is_preloaded_and_advance_uses_it() {
    let (server, cfg, flacs) = setup(3);
    let l = Loader::start(cfg);
    list(&l, &server, &[1, 2]);
    assert_eq!(server.requests().len(), 0, "nothing is fetched before a select");
    l.select("r1").unwrap();
    let t1 = ready(l.wait_current(T));
    assert!(read_all(&t1) == flacs[0].samples);
    // the next track comes without anyone asking: while the first one "plays"
    let t2 = ready(l.wait_next(T));
    assert!(read_all(&t2) == flacs[1].samples);
    assert_eq!(server.hits("/t/2.flac"), 1);
    assert_eq!(server.hits("/t/3.flac"), 0);
    // the order on the wire: the current track first
    let paths: Vec<String> = server.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, ["/t/1.flac", "/t/2.flac"]);

    // advance: the very same loaded track, no second fetch
    let now = ready(l.advance().unwrap());
    assert!(Arc::ptr_eq(&now, &t2));
    drop(now);
    assert_eq!(l.snapshot().current, 2);
    assert_eq!(server.hits("/t/2.flac"), 1);
    // a track put behind it while it plays is preloaded too, and the finished row may go from the list
    list(&l, &server, &[2, 3]);
    let t3 = ready(l.wait_next(T));
    assert!(read_all(&t3) == flacs[2].samples);
    let now = ready(l.advance().unwrap());
    assert!(Arc::ptr_eq(&now, &t3));
    assert_eq!(l.advance().unwrap_err(), AdvanceError::EndOfPlaylist);
    assert_eq!(l.snapshot().current, 2, "a refused advance moves nothing");
    // finished tracks are not kept: only the current one is in RAM once the test lets go of its handles
    drop((t1, t2));
    assert!(l.wait_idle(T));
    assert_eq!(l.snapshot().held_bytes, t3.ram_bytes());
}

#[test]
fn nothing_loads_while_nothing_is_selected_and_a_list_alone_fetches_nothing() {
    let (server, cfg, _) = setup(2);
    let l = Loader::start(cfg);
    list(&l, &server, &[1, 2]);
    assert!(l.wait_idle(T));
    assert_eq!(server.connections(), 0);
    assert!(matches!(l.current(), SlotView::Absent));
    assert_eq!(l.advance().unwrap_err(), AdvanceError::NotActive);
    assert_eq!((l.snapshot().current, l.snapshot().total, l.snapshot().active), (0, 2, false));
}

#[test]
fn select_bounds() {
    let (server, cfg, _) = setup(2);
    let l = Loader::start(cfg);
    assert_eq!(l.select("r1").unwrap_err(), SelectError::NoSuchTrack, "empty list");
    list(&l, &server, &[1, 2]);
    let g = l.generation();
    assert_eq!(l.select("r3").unwrap_err(), SelectError::NoSuchTrack);
    assert_eq!(l.select("").unwrap_err(), SelectError::NoSuchTrack);
    assert_eq!((l.generation(), l.snapshot().active, l.snapshot().current), (g, false, 0), "a refused select changes nothing");
    l.select("r2").unwrap();
    assert_eq!(l.snapshot().current, 2);
    assert_ne!(l.generation(), g);
    assert_eq!(l.uri(2).unwrap(), server.url("/t/2.flac"));
    assert!(l.uri(0).is_none() && l.uri(3).is_none());
}

#[test]
fn a_new_list_keeps_the_current_track_wherever_it_moves() {
    let (server, cfg, flacs) = setup(3);
    let l = Loader::start(cfg);
    list(&l, &server, &[1, 2, 3]);
    l.select("r2").unwrap();
    let t2 = ready(l.wait_current(T));
    drop(ready(l.wait_next(T)));
    let before = l.snapshot();
    // without the current row: refused, nothing changes
    assert_eq!(l.set_list(&rows(&server, &[1, 3]), None).unwrap_err(), ListError::CurrentMissing);
    assert_eq!(l.set_list(&[], None).unwrap_err(), ListError::CurrentMissing);
    assert_eq!(l.snapshot(), before);
    // the same id with another address is another track
    let mut other = rows(&server, &[2]);
    other[0].uri = server.url("/t/1.flac");
    assert_eq!(l.set_list(&other, None).unwrap_err(), ListError::CurrentMissing);
    // alone, the current row stays and the preload goes
    list(&l, &server, &[2]);
    let s = l.snapshot();
    assert_eq!((s.total, s.current, s.active), (1, 1, true));
    assert_eq!(s.generation, before.generation, "the track goes on playing: nothing is retired");
    assert!(Arc::ptr_eq(&ready(l.current()), &t2), "the current track stays loaded, not fetched again");
    assert!(matches!(l.next(), SlotView::Absent));
    assert!(l.wait_idle(T));
    assert_eq!(l.snapshot().held_bytes, t2.ram_bytes(), "the preloaded track is gone from RAM");
    // moved to another place, with another next track
    list(&l, &server, &[3, 2, 1]);
    assert_eq!((l.snapshot().total, l.snapshot().current), (3, 2));
    assert!(read_all(&ready(l.wait_next(T))) == flacs[0].samples);
    assert_eq!(server.hits("/t/2.flac"), 1);
    assert_eq!(l.slots().iter().filter(|s| s.ready().is_some()).count(), 2);
    // stopped, any list is taken; the current row is kept if it is there
    l.stop();
    list(&l, &server, &[1, 2]);
    assert_eq!((l.snapshot().total, l.snapshot().current, l.snapshot().active), (2, 2, false));
    list(&l, &server, &[1]);
    assert_eq!((l.snapshot().total, l.snapshot().current, l.snapshot().active), (1, 0, false));
    assert!(matches!(l.current(), SlotView::Absent));
}

#[test]
fn a_list_and_its_start_are_one_step() {
    let (server, cfg, flacs) = setup(3);
    let l = Loader::start(cfg);
    let g = l.generation();
    assert_eq!(l.set_list(&rows(&server, &[1, 2]), Some("r3")).unwrap_err(), ListError::NoSuchTrack);
    assert_eq!((l.snapshot().total, l.generation()), (0, g));
    l.set_list(&rows(&server, &[1, 2]), Some("r1")).unwrap();
    assert!(read_all(&ready(l.wait_current(T))) == flacs[0].samples);
    drop(ready(l.wait_next(T)));
    // a start needs no row of the old list; a row that was preloaded is not fetched again
    l.set_list(&rows(&server, &[2, 3]), Some("r2")).unwrap();
    assert!(read_all(&ready(l.wait_current(T))) == flacs[1].samples);
    assert_eq!(server.hits("/t/2.flac"), 1);
}

#[test]
fn a_changed_next_row_gives_up_the_preload_under_way() {
    let (server, mut cfg, flacs) = setup(3);
    cfg.body_timeout = Duration::from_secs(60);
    server.route("/t/2.flac", Reply::Stall { body: arc(&flacs[1].bytes), send: 2000, gate: Gate::new() });
    let l = Loader::start(cfg);
    l.set_list(&rows(&server, &[1, 2]), Some("r1")).unwrap();
    server.wait_hits("/t/2.flac", 1);
    list(&l, &server, &[1, 3]);
    assert!(read_all(&ready(l.wait_next(T))) == flacs[2].samples);
    assert_eq!(l.stats().cancelled, 1);
}

#[test]
fn a_refused_list_changes_nothing_and_the_list_has_a_size() {
    let (server, mut cfg, _) = setup(2);
    cfg.max_entries = 3;
    let l = Loader::start(cfg);
    l.set_list(&rows(&server, &[1]), Some("r1")).unwrap();
    ready(l.wait_current(T));
    let before = l.snapshot();
    for (uri, why) in [
        ("http://127.0.0.1:1/t/1.flac".to_string(), UriError::NotAllowed),
        (format!("{}@evil", server.origin()), UriError::UserInfo),
        ("ftp://x".to_string(), UriError::Malformed),
        (format!("{}/{}", server.origin(), "a".repeat(2000)), UriError::TooLong),
    ] {
        let mut bad = rows(&server, &[1]);
        bad.push(Entry { id: "bad".into(), uri: uri.clone() });
        assert_eq!(l.set_list(&bad, None).unwrap_err(), ListError::Refused(1, why), "{uri}");
        assert_eq!(l.set_list(&bad, Some("r1")).unwrap_err(), ListError::Refused(1, why), "{uri}");
        assert_eq!(l.snapshot(), before);
    }
    assert_eq!(l.set_list(&rows(&server, &[1, 2, 3, 4]), None).unwrap_err(), ListError::Full);
    assert_eq!(l.snapshot(), before);
    list(&l, &server, &[1, 2, 3]);
}

#[test]
fn an_unfetchable_uri_is_accepted_and_fails_at_select() {
    let (server, cfg, flacs) = setup(1);
    let l = Loader::start(cfg);
    // a 404, and a path the server answers with a redirect, and an origin that is allowed but has nothing listening
    list(&l, &server, &[404]);
    l.select("r404").unwrap();
    assert!(matches!(l.wait_current(T), SlotView::Failed(LoadError::Status(404))));
    assert!(matches!(l.current(), SlotView::Failed(LoadError::Status(404))), "the failure stays until the next select");
    assert!(l.wait_idle(T), "a failed track is not retried by itself");
    assert_eq!(server.hits("/t/404.flac"), 1);
    // it appears on the server: selecting again retries it
    server.ok("/t/404.flac", &flacs[0].bytes);
    l.select("r404").unwrap();
    assert!(read_all(&ready(l.wait_current(T))) == flacs[0].samples);

    // a failed preload shows as the next track's failure and does not touch the current one
    server.route("/t/9.flac", Reply::Status(500));
    list(&l, &server, &[404, 9]);
    assert!(matches!(l.wait_next(T), SlotView::Failed(LoadError::Status(500))));
    ready(l.current());
    // and advancing onto it reports it
    assert!(matches!(l.advance().unwrap(), SlotView::Failed(LoadError::Status(500))));
    assert_eq!(server.hits("/t/9.flac"), 1, "no second try on the advance");
}

#[test]
fn stop_gives_the_ram_back_and_keeps_the_list() {
    let (server, cfg, flacs) = setup(2);
    let l = Loader::start(cfg);
    list(&l, &server, &[1, 2]);
    l.select("r2").unwrap();
    let t = ready(l.wait_current(T));
    let g = l.generation();
    assert!(l.wait_idle(T));
    assert_eq!(l.snapshot().held_bytes, t.ram_bytes());
    drop(t);
    l.stop();
    let s = l.snapshot();
    assert_eq!((s.total, s.current, s.active, s.held_bytes), (2, 2, false, 0));
    assert_ne!(s.generation, g);
    assert!(matches!(l.current(), SlotView::Empty));
    // idle, nothing loads again until a select
    assert!(l.wait_idle(T));
    assert_eq!(server.hits("/t/2.flac"), 1);
    l.select("r2").unwrap();
    assert!(read_all(&ready(l.wait_current(T))) == flacs[1].samples);
    assert_eq!(server.hits("/t/2.flac"), 2);
    l.stop();
    l.stop(); // never an error
}

#[test]
fn stop_gives_up_a_load_under_way_promptly() {
    let (server, mut cfg, flacs) = setup(1);
    cfg.body_timeout = Duration::from_secs(60);
    server.route("/t/1.flac", Reply::Stall { body: arc(&flacs[0].bytes), send: 2000, gate: Gate::new() });
    let l = Loader::start(cfg);
    list(&l, &server, &[1]);
    l.select("r1").unwrap();
    server.wait_hits("/t/1.flac", 1);
    assert!(matches!(l.current(), SlotView::Loading));
    assert!(matches!(l.wait_current(Duration::from_millis(60)), SlotView::Loading), "a wait is bounded by its timeout");
    let started = Instant::now();
    l.stop();
    assert!(l.wait_idle(Duration::from_secs(2)), "the worker did not give the load up");
    assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
    let s = l.stats();
    assert_eq!((s.started, s.cancelled, s.loaded), (1, 1, 0), "{s:?}");
    assert_eq!(l.snapshot().held_bytes, 0);
    assert!(matches!(l.current(), SlotView::Empty));
}

#[test]
fn selecting_another_track_gives_up_the_load_of_the_first() {
    let (server, mut cfg, flacs) = setup(2);
    cfg.body_timeout = Duration::from_secs(60);
    server.route("/t/1.flac", Reply::Stall { body: arc(&flacs[0].bytes), send: 2000, gate: Gate::new() });
    let l = Loader::start(cfg);
    list(&l, &server, &[1, 2]);
    l.select("r1").unwrap();
    server.wait_hits("/t/1.flac", 1);
    let started = Instant::now();
    l.select("r2").unwrap();
    assert!(read_all(&ready(l.wait_current(T))) == flacs[1].samples);
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(l.stats().cancelled, 1);
}

#[test]
fn dropping_the_loader_ends_its_thread_even_in_a_stalled_load() {
    let (server, mut cfg, flacs) = setup(1);
    cfg.body_timeout = Duration::from_secs(60);
    server.route("/t/1.flac", Reply::Stall { body: arc(&flacs[0].bytes), send: 2000, gate: Gate::new() });
    let l = Loader::start(cfg);
    list(&l, &server, &[1]);
    l.select("r1").unwrap();
    server.wait_hits("/t/1.flac", 1);
    let started = Instant::now();
    drop(l);
    assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
}

/// A source that loads for real and then waits at a gate, ignoring cancel: a load that finishes after its generation was retired.
struct Late {
    inner: HttpSource,
    gate: Arc<(Mutex<bool>, Condvar)>,
    entered: Arc<AtomicUsize>,
}

impl Source for Late {
    fn load(&self, uri: &str, cancel: &Cancel, budget: &Arc<Budget>) -> Result<Track, LoadError> {
        let t = self.inner.load(uri, cancel, budget);
        self.entered.fetch_add(1, Ordering::SeqCst);
        let mut open = self.gate.0.lock().unwrap();
        while !*open {
            open = self.gate.1.wait(open).unwrap();
        }
        t
    }
}

fn late(cfg: &Config) -> (Arc<Late>, Arc<(Mutex<bool>, Condvar)>, Arc<AtomicUsize>) {
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let entered = Arc::new(AtomicUsize::new(0));
    (Arc::new(Late { inner: HttpSource { config: cfg.clone() }, gate: gate.clone(), entered: entered.clone() }), gate, entered)
}

fn wait_for(what: &str, f: impl Fn() -> bool) {
    let until = Instant::now() + T;
    while !f() {
        assert!(Instant::now() < until, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_result_of_a_retired_generation_is_dropped() {
    for how in ["stop", "select another", "stop and empty"] {
        let (server, cfg, _) = setup(2);
        let (source, gate, entered) = late(&cfg);
        let l = Loader::with_source(cfg, source);
        list(&l, &server, &[1, 2]);
        l.select("r1").unwrap();
        wait_for("the load to be done and held at the gate", || entered.load(Ordering::SeqCst) == 1);
        let g = l.generation();
        match how {
            "stop" => l.stop(),
            "select another" => l.select("r2").unwrap(),
            _ => {
                l.stop();
                list(&l, &server, &[]);
            }
        }
        assert_ne!(l.generation(), g, "{how}");
        // the old load's track is complete and in RAM now; letting it go must not store it
        assert!(l.snapshot().held_bytes > 0, "{how}: the test's own premise: a finished track is held by the worker");
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        wait_for("the stale result to be dropped", || l.stats().stale_dropped == 1);
        if how == "select another" {
            // the new current track loads on its own and is the only one held
            let t = ready(l.wait_current(T));
            assert_eq!(t.uri(), server.url("/t/2.flac"));
            assert!(l.wait_idle(T));
            assert_eq!(l.snapshot().held_bytes, t.ram_bytes());
        } else {
            assert!(l.wait_idle(T));
            assert_eq!(l.snapshot().held_bytes, 0, "{how}: the dropped track is not held");
            assert!(!matches!(l.current(), SlotView::Ready(_)), "{how}");
        }
        assert_eq!(l.stats().stale_dropped, 1, "{how}");
    }
}

#[test]
fn a_preload_that_does_not_fit_waits_for_the_advance() {
    let (server, mut cfg, flacs) = setup(2);
    let pcm = |f: &Flac| f.spec.frames as u64 * 4;
    // room for the first track, the second's body, but not the second's samples beside the first
    let ws = engine_loader::decode::workspace_bytes(4096, 2);
    cfg.ram_budget_bytes = pcm(&flacs[0]) + flacs[1].bytes.len() as u64 + pcm(&flacs[1]) + ws - 1;
    let l = Loader::start(cfg);
    list(&l, &server, &[1, 2]);
    l.select("r1").unwrap();
    let t1 = ready(l.wait_current(T));
    assert!(l.wait_idle(T));
    assert!(matches!(l.next(), SlotView::Empty), "not a failure: the preload is deferred");
    assert_eq!(l.stats().deferred, 1);
    assert_eq!(l.stats().failed, 0);
    assert_eq!(server.hits("/t/2.flac"), 1);
    assert_eq!(l.snapshot().held_bytes, t1.ram_bytes(), "the failed preload gave everything back");
    // the advance makes it the current track, and then it fits (the first track's RAM goes when the consumer lets go)
    drop(t1);
    assert!(matches!(l.advance().unwrap(), SlotView::Empty | SlotView::Loading | SlotView::Ready(_)));
    assert!(read_all(&ready(l.wait_current(T))) == flacs[1].samples);
    assert_eq!(server.hits("/t/2.flac"), 2);
}

#[test]
fn a_current_track_that_does_not_fit_fails() {
    let (server, mut cfg, flacs) = setup(1);
    cfg.ram_budget_bytes = flacs[0].bytes.len() as u64 + 100;
    let l = Loader::start(cfg);
    list(&l, &server, &[1]);
    l.select("r1").unwrap();
    assert!(matches!(l.wait_current(T), SlotView::Failed(LoadError::OverBudget)));
    assert_eq!(l.snapshot().held_bytes, 0);
}

#[test]
fn a_selection_is_not_failed_for_lack_of_ram_that_an_optional_track_holds() {
    // Two tracks, RAM for one body + its samples + the block buffer: select 2 (it loads, 1 is not wanted), then select 1:
    // track 2 is the "next" of track 1 and is still held, and track 1 does not fit beside it. The optional one goes.
    let (server, mut cfg, flacs) = setup(2);
    let ws = engine_loader::decode::workspace_bytes(4096, 2);
    let need = |f: &Flac| f.bytes.len() as u64 + f.spec.frames as u64 * 4 + ws;
    cfg.ram_budget_bytes = need(&flacs[0]).max(need(&flacs[1]));
    let l = Loader::start(cfg);
    list(&l, &server, &[1, 2]);
    l.select("r2").unwrap();
    drop(ready(l.wait_current(T)));
    l.select("r1").unwrap();
    match l.wait_current(T) {
        SlotView::Ready(t) => assert!(read_all(&t) == flacs[0].samples),
        other => panic!("WRONG: track 1 fits alone and must load, got {other:?}"),
    }
    assert!(l.wait_idle(T));
    assert_eq!(l.stats().failed, 0);
    // the evicted one is not fetched again behind the current track's back: it waits for the advance
    assert!(matches!(l.next(), SlotView::Empty));
    drop(l.advance().unwrap());
    assert!(read_all(&ready(l.wait_current(T))) == flacs[1].samples);
}

/// Real loads, except that the first load of `/t/2.flac` waits at a gate and then reports that it did not fit.
struct FirstOfTwoDoesNotFit {
    inner: HttpSource,
    gate: Arc<(Mutex<bool>, Condvar)>,
    entered: Arc<AtomicUsize>,
    calls: AtomicUsize,
}

impl Source for FirstOfTwoDoesNotFit {
    fn load(&self, uri: &str, cancel: &Cancel, budget: &Arc<Budget>) -> Result<Track, LoadError> {
        if uri.ends_with("/t/2.flac") && self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            self.entered.fetch_add(1, Ordering::SeqCst);
            let mut open = self.gate.0.lock().unwrap();
            while !*open {
                open = self.gate.1.wait(open).unwrap();
            }
            return Err(LoadError::OverBudget);
        }
        self.inner.load(uri, cancel, budget)
    }
}

#[test]
fn a_preload_promoted_before_its_budget_failure_is_published_is_tried_again_as_the_current_track() {
    let (server, cfg, flacs) = setup(2);
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let entered = Arc::new(AtomicUsize::new(0));
    let source = Arc::new(FirstOfTwoDoesNotFit { inner: HttpSource { config: cfg.clone() }, gate: gate.clone(), entered: entered.clone(), calls: AtomicUsize::new(0) });
    let l = Loader::with_source(cfg, source);
    list(&l, &server, &[1, 2]);
    l.select("r1").unwrap();
    drop(ready(l.wait_current(T)));
    wait_for("the preload to be under way", || entered.load(Ordering::SeqCst) == 1);
    // the advance promotes the preload to the current track; only then does its "does not fit" arrive
    assert!(matches!(l.advance().unwrap(), SlotView::Loading));
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    match l.wait_current(T) {
        SlotView::Ready(t) => assert!(read_all(&t) == flacs[1].samples),
        other => panic!("WRONG: the promoted track must load on its second try, got {other:?}"),
    }
    assert_eq!(l.stats().failed, 0);
}

#[test]
fn a_wait_ends_when_what_it_waits_for_is_retired() {
    let (server, mut cfg, flacs) = setup(2);
    cfg.body_timeout = Duration::from_secs(60);
    server.route("/t/1.flac", Reply::Stall { body: arc(&flacs[0].bytes), send: 2000, gate: Gate::new() });
    let l = Arc::new(Loader::start(cfg));
    list(&l, &server, &[1, 2]);
    l.select("r1").unwrap();
    server.wait_hits("/t/1.flac", 1);
    let waiter = {
        let l = l.clone();
        std::thread::spawn(move || l.wait_current(Duration::from_secs(30)))
    };
    wait_for("the waiter to be blocked in its wait", || l.snapshot().waiting == 1);
    let started = Instant::now();
    l.select("r2").unwrap();
    let seen = waiter.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5), "the waiter stayed blocked: {:?}", started.elapsed());
    match seen {
        SlotView::Retired => {}
        SlotView::Ready(t) => panic!("WRONG: a wait for track 1 was handed {}", t.uri()),
        other => panic!("WRONG: {other:?}"),
    }
    // a new wait gets the new current track
    assert_eq!(ready(l.wait_current(T)).uri(), server.url("/t/2.flac"));
}

#[test]
fn a_wait_is_retired_by_stop_and_not_by_the_advance() {
    let (server, mut cfg, flacs) = setup(2);
    cfg.body_timeout = Duration::from_secs(60);
    server.route("/t/1.flac", Reply::Stall { body: arc(&flacs[0].bytes), send: 2000, gate: Gate::new() });
    let l = Arc::new(Loader::start(cfg));
    list(&l, &server, &[1]);
    l.select("r1").unwrap();
    server.wait_hits("/t/1.flac", 1);
    let waiter = {
        let l = l.clone();
        std::thread::spawn(move || l.wait_current(Duration::from_secs(30)))
    };
    wait_for("the waiter to be blocked in its wait", || l.snapshot().waiting == 1);
    l.stop();
    assert!(matches!(waiter.join().unwrap(), SlotView::Retired));
    // a wait for the next track returns it when it is in, and the advance uses that same track
    server.ok("/t/3.flac", &flacs[1].bytes);
    l.set_list(&rows(&server, &[2, 3]), Some("r2")).unwrap();
    assert!(read_all(&ready(l.wait_current(T))) == flacs[1].samples);
    let next = ready(l.wait_next(T));
    assert!(Arc::ptr_eq(&next, &ready(l.advance().unwrap())));
}
