// SPDX-License-Identifier: MIT
//! Commands at every possible moment. A clock runs while a client does anything it may do, in random order and without
//! waiting for anything. Whatever happened, the engine must still answer, its status must make sense, and the next play must
//! be perfect.

mod support;

use engine_control::engine::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use support::*;

struct Random(u64);
impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

struct Over<'a>(&'a AtomicBool);
impl Drop for Over<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[test]
fn any_command_at_any_moment() {
    let mut b = Bench::on(PLAIN);
    let names = ["a", "b", "c", "d", "short", "other", "gone"];
    for n in &names[..4] {
        b.track(n, 1.2, 44_100, 16, 2);
    }
    b.track("short", 0.02, 44_100, 16, 2);
    b.track("other", 0.8, 48_000, 24, 2);
    b.server.route(&path("gone"), Reply::Status(404));
    let sender = b.engine.sender().clone();
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            // About ten times real time: tracks end, streams change and rings run low all the while.
            while !done.load(Ordering::Relaxed) {
                sender.fake().advance(10_000_000).unwrap();
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        // Also when a step fails: the clock's thread would hold the test for ever.
        let _over = Over(&done);
        let mut r = Random(42);
        let mut before = b.status();
        for step in 0..6_000 {
            let some = |r: &mut Random| names[r.below(7) as usize];
            let queue: Vec<Item> = {
                let mut list: Vec<&str> = Vec::new();
                for _ in 0..=r.below(4) {
                    let n = some(&mut r);
                    if !list.contains(&n) {
                        list.push(n);
                    }
                }
                b.items(&list)
            };
            match r.below(40) {
                0 | 1 => {
                    let item_id = queue[r.below(queue.len() as u64) as usize].item_id;
                    b.engine.set_queue(&queue, Some(Start { item_id, position_s: r.below(12) as f64 / 10.0, play: r.below(4) > 0 })).unwrap();
                }
                2..=5 => match b.engine.set_queue(&queue, None) {
                    Ok(()) | Err(EngineError::CurrentMissing | EngineError::TooLate) => {}
                    Err(e) => panic!("step {step}: {e:?}"),
                },
                6..=8 => drop(b.engine.pause()),
                9..=12 => drop(b.engine.resume()),
                13..=16 => {
                    if let Some(c) = b.status().current {
                        let _ = b.engine.seek(c, r.below(13) as f64 / 10.0);
                    }
                }
                17 if r.below(4) == 0 => b.engine.stop(),
                18 if r.below(6) == 0 => b.activate(if r.below(2) == 0 { PLAIN } else { FULL }),
                19 | 20 => drop(b.engine.set_volume(outputs()[1].limits.level(-3.0 - r.below(50) as f64).unwrap())),
                21 | 22 => {
                    let filter = ["kaiser", "kaiser-long", "between", "none"][r.below(4) as usize];
                    let rule = ["own-family", "as-needed", "all-48k"][r.below(3) as usize];
                    let when = if r.below(3) > 0 { Apply::Now } else { Apply::NextTrack };
                    let choose = [(DspKind::Filter1x, id(filter)), (DspKind::FilterHires, id(filter)), (DspKind::Shaper, id("tpdf")), (DspKind::Rate, id(rule))];
                    match b.engine.set_dsp(Output(r.below(2) as u8), &choose, when) {
                        Ok(()) => {}
                        // It goes up by whole numbers only: not for music of 96 kHz on an output that ends there, nor from 44.1 to 96.
                        Err(EngineError::OptionRefused(_)) if filter.starts_with("kaiser") => {}
                        Err(e) => panic!("step {step}: {e:?}"),
                    }
                }
                _ => std::thread::sleep(Duration::from_micros(r.below(3000))),
            }
            let s = b.status();
            assert!(s.play_serial >= before.play_serial, "step {step}: the play serial went back: {before:?} then {s:?}");
            assert!(s.state == State::Stopped || s.current.is_some(), "step {step}: {s:?}");
            assert!((0.0..=1.2 + 1e-9).contains(&s.position_s), "step {step}: {s:?}");
            before = s;
        }
    });

    b.engine.stop();
    b.activate(PLAIN);
    b.engine.set_dsp(PLAIN, &[(DspKind::Filter1x, id("none")), (DspKind::FilterHires, id("none")), (DspKind::Shaper, id("none"))], Apply::Now).unwrap();
    let opened = b.calls().iter().filter(|c| c.starts_with("open")).count() as u32;
    b.play(&["a", "b"]);
    b.play_out();
    let mut want = on_the_wire(&b.make("a", 1.2, 44_100, 16, 2).samples, 16, 2);
    want.extend(on_the_wire(&b.make("b", 1.2, 44_100, 16, 2).samples, 16, 2));
    assert_same(&b.sent(opened + 1), &want);
}

/// A stream ends while others ask how loud it is: the last track counts as played all the same.
#[test]
fn the_end_is_seen_whoever_asks_at_that_moment() {
    let mut b = Bench::on(PLAIN);
    b.track("a", 0.3, 44_100, 16, 2);
    b.track("b", 0.3, 44_100, 16, 2);
    for _ in 0..40 {
        let before = b.status().play_serial;
        b.play(&["a", "b"]);
        let (engine, done) = (&b.engine, AtomicBool::new(false));
        std::thread::scope(|scope| {
            let _over = Over(&done);
            for _ in 0..3 {
                scope.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        std::hint::black_box(engine.loudest_db());
                    }
                });
            }
            // All of the rest in one step: nobody has looked since the first track.
            engine.sender().fake().advance(2_000_000_000).unwrap();
            assert!(engine.settle(PATIENCE));
        });
        b.play_out();
        let s = b.status();
        assert_eq!((s.state, s.play_serial, s.current, s.last_error), (State::Stopped, before + 2, Some(id("b")), None));
    }
}
