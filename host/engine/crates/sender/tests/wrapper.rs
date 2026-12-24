// SPDX-License-Identifier: MIT
//! The safe wrapper against the recording fake: every call, the pull callback's blocks, each refusal and loss, the threads. The fake runs a
//! manual clock, so every count is exact and nothing sleeps.
#![cfg(zf_fake)]

mod common;

use common::*;
use engine_sender::fake::FakeOptions;
use engine_sender::{Error, Event, EventKind, Format, IgnoreEvents, Listener, OutputOptions, Pull, Reason, Sender, Source, State, check_abi_version, ffi};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, ThreadId};
use std::time::Duration;

/// Bytes of one burst (100 ms) at 44.1 kHz.
const BURST: usize = 4410 * 8;

#[test]
fn the_library_is_the_fake_and_has_our_version() {
    assert!(engine_sender::LINKED_FAKE);
    assert_eq!(engine_sender::library_api_version(), ffi::ZF_SENDER_API_VERSION);
    assert_eq!(check_abi_version(ffi::ZF_SENDER_API_VERSION), Ok(()));
    assert_eq!(check_abi_version(1), Err(Error::AbiMismatch { library: 1 }), "a library of another version is refused");
}

#[test]
fn an_output_asks_for_real_time_unless_it_is_told_otherwise() {
    assert_eq!(OutputOptions::default(), OutputOptions { realtime: true, stream_cpu: None, event_cpu: None });
}

#[test]
fn the_whole_flow_with_its_pacing_and_its_bytes() {
    let sender = fake_sender();
    let fake = sender.fake();
    let (src, history, hints) = PatternSource::new();
    let log = EventLog::default();
    let mut out = sender.open_output(A, &PLAIN, src, log.clone()).unwrap();
    assert_eq!(out.status().unwrap().state, State::Open);
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    fake.advance(0).unwrap();
    let st = out.status().unwrap();
    assert_eq!((st.state, st.blocks, st.bytes, st.connects), (State::Started, 4, 4 * BURST as u64, 1), "the receiver fills its 400 ms queue");
    assert_eq!(st.queued_frames, 4 * 4_410, "nothing is heard yet");
    fake.advance(99 * MS).unwrap();
    assert_eq!(out.status().unwrap().queued_frames, 4 * 4_410 - 4_365, "between two requests the place that is heard moves on");
    assert_eq!(out.status().unwrap().blocks, 4, "a burst is asked for only when all of it fits the queue");
    fake.advance(MS).unwrap();
    let st = out.status().unwrap();
    assert_eq!((st.blocks, st.bytes / 8 - st.queued_frames), (5, 4_410), "100 ms are heard");
    fake.advance(SEC).unwrap();
    assert_eq!(out.status().unwrap().blocks, 15);
    assert!(hints.lock().unwrap().iter().all(|h| *h == BURST));
    out.stop().unwrap();
    let st = out.status().unwrap();
    assert_eq!((st.state, st.last_reason, st.disconnects, st.underruns), (State::Configured, Reason::LocalStop, 1, 0));
    let kinds: Vec<_> = log.events().iter().map(|e| (e.kind, e.reason, e.count)).collect();
    assert_eq!(kinds, [(EventKind::Connected, Reason::None, 1), (EventKind::Disconnected, Reason::LocalStop, 1)], "delivered before stop returned");
    let serial = out.serial();
    let history = history.lock().unwrap();
    assert_eq!(fake.block_count(serial), Ok((15, history.len() as u64)));
    assert_eq!(fake.stream_bytes(serial, 1 << 20).unwrap()[..], history[..], "every byte pull handed out, in order");
    out.close().unwrap();
    let calls: Vec<_> = fake.calls().into_iter().map(|c| (c.name, c.serial, c.result, c.rate_hz, c.endpoint)).collect();
    let want = [("open", 0), ("set_format", 44_100), ("start", 44_100), ("stop", 44_100), ("close", 44_100)];
    assert_eq!(calls, want.map(|(n, r)| (n.to_string(), 1, Ok(()), r, A.to_string())));
}

#[test]
fn the_rates_and_a_new_rate_needs_a_stop() {
    let sender = fake_sender();
    let fake = sender.fake();
    let (src, _, hints) = PatternSource::new();
    let mut out = sender.open_output(A, &PLAIN, src, IgnoreEvents).unwrap();
    assert_eq!(out.start(), Err(Error::State), "no start without a rate");
    for rate in [0, 32_000, 44_101, 1_411_200] {
        assert_eq!(out.set_format(Format::PcmS32, rate), Err(Error::Format), "{rate}");
    }
    for base in [44_100, 48_000] {
        for m in [1, 2, 4, 8, 16] {
            out.set_format(Format::PcmS32, base * m).unwrap();
        }
    }
    out.start().unwrap();
    fake.advance(0).unwrap();
    assert_eq!(hints.lock().unwrap().last(), Some(&(76_800 * 8)));
    assert_eq!(out.start(), Err(Error::State), "start twice");
    assert_eq!(out.set_format(Format::PcmS32, 44_100), Err(Error::State), "a new rate while started");
    out.stop().unwrap();
    out.stop().unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    fake.advance(0).unwrap();
    assert_eq!(hints.lock().unwrap().last(), Some(&BURST));
    assert_eq!(out.status().unwrap().connects, 2);
    out.close().unwrap();
}

#[test]
fn refusals_and_losses() {
    let sender = fake_sender();
    let fake = sender.fake();
    let log = EventLog::default();
    let mut out = sender.open_output(A, &PLAIN, silence(), log.clone()).unwrap();
    out.set_format(Format::PcmS32, 96_000).unwrap();
    fake.refuse_rate(96_000).unwrap();
    assert_eq!(out.start(), Err(Error::Format), "the receiver refuses the rate");
    fake.accept_rates().unwrap();
    fake.refuse_connects(1).unwrap();
    assert_eq!(out.start(), Err(Error::Connect));
    let st = out.status().unwrap();
    assert_eq!((st.state, st.connects, st.blocks), (State::Configured, 0, 0));
    assert!(log.events().is_empty(), "a start that failed leaves no event");
    for (i, reason) in [Reason::ReceiverLost, Reason::ReceiverClosed, Reason::SendError].into_iter().enumerate() {
        out.start().unwrap();
        fake.drop_connection(out.serial(), reason).unwrap();
        let st = out.status().unwrap();
        assert_eq!((st.state, st.last_reason, st.disconnects), (State::Lost, reason, i as u64 + 1));
        assert_eq!((out.start(), out.set_format(Format::PcmS32, 48_000)), (Err(Error::State), Err(Error::State)), "a lost stream is stopped first");
        assert_eq!(fake.drop_connection(out.serial(), reason), Err(Error::State), "there is no stream");
        out.stop().unwrap();
        assert_eq!(out.status().unwrap().state, State::Configured);
        assert_eq!(log.events().last().map(|e| (e.kind, e.reason)), Some((EventKind::Disconnected, reason)));
    }
    out.close().unwrap();
}

#[test]
fn opens_that_fail_leave_nothing_behind() {
    let sender = fake_sender();
    let open = |endpoint: &str| sender.open_output(endpoint, &PLAIN, silence(), IgnoreEvents);
    for bad in ["", "zeeflow:", "192.168.1.50:18900", "zeeflow:192.168.1.50", "zeeflow:192.168.1.50:0", "zeeflow:192.168.1.50:18900?pace=1", "zeeflow:192.168.1.50:18900\0"] {
        assert_eq!(open(bad).err(), Some(Error::Arg), "{bad:?}");
    }
    sender.fake().fail_opens(1).unwrap();
    assert_eq!(open(A).err(), Some(Error::NoMem));
    let first = open(A).unwrap();
    assert_eq!(open(A).err(), Some(Error::State), "one output per endpoint");
    let second = open(B).unwrap();
    assert_eq!((sender.fake().endpoint(first.serial()).unwrap(), sender.fake().endpoint(second.serial()).unwrap()), (A.to_string(), B.to_string()));
    first.close().unwrap();
    open(A).unwrap().close().unwrap();
    second.close().unwrap();
}

#[test]
fn the_source_ends_the_stream_and_a_bad_block_or_a_panic_does_too() {
    let sender = fake_sender();
    let run = |f: fn(u32, usize) -> Option<usize>| {
        let mut n = 0u32;
        let mut out = sender.open_output(A, &PLAIN, FnSource::new(move |hint| { n += 1; f(n, hint) }), IgnoreEvents).unwrap();
        out.set_format(Format::PcmS32, 44_100).unwrap();
        out.start().unwrap();
        sender.fake().advance(SEC).unwrap();
        let (st, panics) = (out.status().unwrap(), out.panics());
        assert_eq!(st.state, State::Lost);
        out.close().unwrap();
        (st.last_reason, st.blocks, panics)
    };
    assert_eq!(run(|n, hint| (n <= 7).then_some(hint)), (Reason::SourceEnd, 7, 0));
    assert_eq!(run(|_, _| Some(0)), (Reason::BadBlock, 0, 0), "no bytes");
    assert_eq!(run(|_, hint| Some(hint - 1)), (Reason::BadBlock, 0, 0), "not whole frames");
    assert_eq!(run(|_, _| panic!("the engine's pull panicked (this message is expected)")), (Reason::SourceEnd, 0, 1));
}

struct PanicListener;
impl Listener for PanicListener {
    fn event(&mut self, e: Event) {
        assert!(e.kind != EventKind::Connected, "the listener panicked (this message is expected)");
    }
}

#[test]
fn a_listener_that_panics_ends_the_stream_at_its_next_pull() {
    let sender = fake_sender();
    let mut out = sender.open_output(A, &PLAIN, silence(), PanicListener).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    until("the listener ran", || out.panics() == 1);
    sender.fake().advance(100 * MS).unwrap();
    let st = out.status().unwrap();
    assert_eq!((st.state, st.last_reason), (State::Lost, Reason::SourceEnd));
    out.close().unwrap();
}

/// A source whose first `late` pulls take 50 ms more than the audio they hand out lasts.
struct LateSource {
    sender: Sender,
    late: u32,
    buf: Vec<u8>,
}

impl Source for LateSource {
    fn pull(&mut self, hint: usize) -> Pull<'_> {
        if self.late > 0 {
            self.late -= 1;
            self.sender.fake().jump(150 * MS).unwrap();
        }
        self.buf.resize(hint, 0);
        Pull::Block(&self.buf)
    }
}

/// Holds the event thread at the first event until it is let go.
struct Stuck(Option<mpsc::Receiver<()>>, EventLog);
impl Listener for Stuck {
    fn event(&mut self, e: Event) {
        if let Some(rx) = self.0.take() {
            rx.recv().unwrap();
        }
        self.1.event(e);
    }
}

#[test]
fn late_pulls_are_underruns_and_wait_for_a_slow_listener_as_one_event() {
    let sender = fake_sender();
    let (go, held) = mpsc::channel();
    let log = EventLog::default();
    let mut out = sender.open_output(A, &PLAIN, LateSource { sender: sender.clone(), late: 500, buf: Vec::new() }, Stuck(Some(held), log.clone())).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    sender.fake().advance(0).unwrap();
    assert_eq!(out.status().unwrap().underruns, 500);
    go.send(()).unwrap();
    out.stop().unwrap();
    let events: Vec<_> = log.events().iter().map(|e| (e.kind, e.count)).collect();
    assert_eq!(events, [(EventKind::Connected, 1), (EventKind::Underrun, 500), (EventKind::Disconnected, 1)], "no state change lost, one underrun with the total");
    out.close().unwrap();
}

#[test]
fn pull_and_events_have_a_thread_of_their_own_each() {
    let sender = fake_sender();
    let pulls = Arc::new(Mutex::new(Vec::<ThreadId>::new()));
    let events = Arc::new(Mutex::new(Vec::<ThreadId>::new()));
    struct Ids(Arc<Mutex<Vec<ThreadId>>>);
    impl Listener for Ids {
        fn event(&mut self, _e: Event) {
            self.0.lock().unwrap().push(thread::current().id());
        }
    }
    let p = pulls.clone();
    let source = FnSource::new(move |hint| { p.lock().unwrap().push(thread::current().id()); Some(hint) });
    let mut out = sender.open_output(A, &PLAIN, source, Ids(events.clone())).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    sender.fake().advance(0).unwrap();
    out.stop().unwrap();
    let (me, pulls, events) = (thread::current().id(), pulls.lock().unwrap().clone(), events.lock().unwrap().clone());
    assert!(pulls.len() == 4 && pulls.iter().all(|t| *t == pulls[0] && *t != me));
    assert!(events.len() == 2 && events.iter().all(|t| *t == events[0] && *t != me && *t != pulls[0]));
    out.close().unwrap();
}

#[test]
fn control_calls_of_two_threads_are_serialized() {
    let sender = fake_sender();
    let stop = AtomicBool::new(false);
    let rounds = AtomicU64::new(0);
    let life = |endpoint: &str| {
        let mut out = sender.open_output(endpoint, &PLAIN, silence(), IgnoreEvents).unwrap();
        out.set_format(Format::PcmS32, 48_000).unwrap();
        out.start().unwrap();
        sender.fake().advance(10 * MS).unwrap();
        assert_eq!(out.status().unwrap().state, State::Started);
        out.stop().unwrap();
        out.close().unwrap();
    };
    thread::scope(|s| {
        s.spawn(|| while !stop.load(Ordering::Acquire) { life(B); rounds.fetch_add(1, Ordering::Release); });
        for _ in 0..100 {
            life(A);
        }
        until("the second thread made a few rounds", || rounds.load(Ordering::Acquire) >= 5);
        stop.store(true, Ordering::Release);
    });
    assert!(sender.fake().calls().iter().all(|c| c.result.is_ok()), "no call was refused for running beside another");
}

#[test]
fn a_status_read_from_another_thread_is_one_moments_counters() {
    let sender = fake_sender();
    let mut out = sender.open_output(A, &PLAIN, silence(), IgnoreEvents).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    let (done, reads) = (AtomicBool::new(false), AtomicU64::new(0));
    thread::scope(|s| {
        let reader = s.spawn(|| {
            while !done.load(Ordering::Acquire) {
                let st = out.status().unwrap();
                reads.fetch_add(1, Ordering::Relaxed);
                assert_eq!(st.bytes, st.blocks * BURST as u64, "a snapshot mixed counters of different moments");
            }
        });
        for _ in 0..3000 {
            sender.fake().advance(100 * MS).unwrap();
        }
        until("the reader read", || reads.load(Ordering::Relaxed) > 100);
        done.store(true, Ordering::Release);
        reader.join().unwrap();
    });
    out.close().unwrap();
}

#[test]
fn on_the_systems_clock_the_stream_runs_by_itself() {
    let sender = Sender::new_fake(&FakeOptions::default()).unwrap();
    let mut out = sender.open_output(A, &PLAIN, silence(), IgnoreEvents).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    assert_eq!(sender.fake().advance(0), Err(Error::State), "this clock is not the test's");
    thread::sleep(Duration::from_millis(250));
    let blocks = out.status().unwrap().blocks;
    assert!((5..=100).contains(&blocks), "{blocks} blocks: the queue filled, then a burst every 100 ms");
    out.close().unwrap();
}

#[test]
fn a_dsd_format_has_its_own_rates_and_silence_and_needs_a_stop() {
    let sender = fake_sender();
    let mut out = sender.open_output(A, &PLAIN, silence(), IgnoreEvents).unwrap();
    // DSD64 to DSD1024 natively, DSD64 to DSD256 as DoP
    for base in [44_100u32, 48_000] {
        for (step, native, dop) in [(32, false, false), (64, true, true), (256, true, true), (512, true, false), (1024, true, false), (2048, false, false)] {
            for (format, there) in [(Format::DsdU32, native), (Format::Dop, dop)] {
                let rate = format.frame_rate(base * step);
                assert_eq!(rate, there.then(|| base * step / if format == Format::Dop { 16 } else { 32 }), "{format:?} of DSD{step}");
                if let Some(rate) = rate {
                    out.set_format(format, rate).unwrap();
                }
            }
        }
    }
    assert_eq!(Format::PcmS32.frame_rate(2_822_400), None);
    assert_eq!(out.set_format(Format::DsdU32, 44_100), Err(Error::Format), "a PCM rate that no DSD rate has");
    assert_eq!(out.set_format(Format::Dop, 88_200), Err(Error::Format), "DSD64 as DoP is 176,400 frames/s");

    out.set_format(Format::DsdU32, 88_200).unwrap();
    out.start().unwrap();
    assert_eq!(out.set_format(Format::PcmS32, 88_200), Err(Error::State), "another format is another stream");
    out.stop().unwrap();
    out.set_format(Format::PcmS32, 88_200).unwrap();
    let starts: Vec<_> = sender.fake().calls().into_iter().filter(|c| c.name == "start").map(|c| (c.format, c.rate_hz)).collect();
    assert_eq!(starts, [(Format::DsdU32, 88_200)]);
}

#[test]
fn dsd_bits_are_packed_in_the_order_of_time_and_silence_is_not_zero() {
    let (left, right) = ([1u8, 2, 3, 4], [0xa1u8, 0xa2, 0xa3, 0xa4]);
    let mut native = [0xeeu8; 8];
    Format::DsdU32.pack_dsd(&left, &right, &mut native);
    assert_eq!(native, [1, 2, 3, 4, 0xa1, 0xa2, 0xa3, 0xa4]);
    let mut dop = [0xeeu8; 16];
    Format::Dop.pack_dsd(&left, &right, &mut dop);
    for (at, want) in [(1, 2), (2, 1), (5, 0xa2), (6, 0xa1), (9, 4), (10, 3), (13, 0xa4), (14, 0xa3)] {
        assert_eq!(dop[at], want, "byte {at}: the earlier DSD byte is the higher one");
    }
    let mut block = [0xeeu8; 20]; // two frames and a half
    Format::DsdU32.fill_silence(&mut block);
    assert_eq!((&block[..16], &block[16..]), (&[0x69u8; 16][..], &[0xeeu8; 4][..]), "whole frames only");
    Format::Dop.fill_silence(&mut block);
    assert_eq!((block[1], block[2], block[13], block[14]), (0x69, 0x69, 0x69, 0x69));
    Format::PcmS32.fill_silence(&mut block);
    assert_eq!(block[..16], [0u8; 16]);
    let wrong = std::panic::catch_unwind(|| Format::DsdU32.pack_dsd(&[0; 3], &[0; 4], &mut [0; 8]));
    assert!(wrong.is_err(), "lengths that do not belong together never reach the library");
}
