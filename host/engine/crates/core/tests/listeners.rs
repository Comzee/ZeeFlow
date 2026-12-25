// SPDX-License-Identifier: MIT
//! Simulated listeners take the whole test: the real engine on the fake sender, the host's own trial, and ears that hear only the words that
//! went out. Each has to get the right verdict as often as the page promises.
//!
//! Some sessions are played, sound by sound. They show that behind X there is exactly version A or exactly version B, whole, and nothing else to be had. So
//! what a listener can do in thousands of sessions follows from the levels of those two, and that is counted in a loop without sound.

mod support;

use engine_blind::{Coins, Limits, Phase, Plan, Session, Side, Task, Verdict};
use engine_control::engine::*;
use engine_control::request::{Act, Refusal};
use engine_control::trial::{Trial, button};
use std::time::{Duration, Instant};
use support::*;

const RATE: usize = 48_000;
/// Passage and silence.
const LOOP: usize = 2 * RATE + RATE / 4;

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Normal, of size 1.
    fn waver(&mut self) -> f64 {
        (0..12).map(|_| self.next()).sum::<f64>() - 6.0
    }
}
impl Coins for Dice {
    fn flip(&mut self) -> std::io::Result<bool> {
        Ok(self.next() < 0.5)
    }
}

fn refusal(e: EngineError) -> Refusal {
    Refusal::invalid(format!("{e:?}"))
}

/// An engine with a test prepared: A turns everything down by half, B does not and is made as loud, and softer by `volume_db` then.
fn prepared(volume_db: f32) -> (Bench, Trial) {
    let mut list = outputs();
    list[0].max_rate_hz = RATE as u32;
    list[0].bits = 24;
    list[0].dither = "tpdf".into();
    list[0].processes = vec!["half".into()];
    let level = list[0].limits.start();
    let mut b = Bench::new(list);
    activate(&mut b.engine, PLAIN, level).unwrap();
    b.track("a", 5.0, RATE as u32, 24, 2);
    b.play(&["a"]);
    let ask = Compare { choose: vec![], leave_out: vec!["half".into()], limiter: None, volume_db, passage: Some((1.0, 3.0)), length_s: 2.0, check: Some("level".into()), loud_spl: 95.0 };
    b.engine.listening_prepare(ask.clone()).unwrap();
    let began = Instant::now();
    while b.engine.listening().stage != ListeningStage::Ready {
        assert!(began.elapsed() < PATIENCE && !matches!(b.engine.listening().stage, ListeningStage::Failed(_)), "{:?}", b.engine.listening());
        std::thread::sleep(Duration::from_millis(5));
    }
    (b, Trial::new(ask, Instant::now()))
}

/// What is heard in one round of the loop, from any place in it: its sound, and the frames from the press to the first word of it.
fn hear(b: &mut Bench, trial: &mut Trial, coins: &mut Dice, name: &str) -> Vec<i32> {
    let act = if name == "begin" { Act::Begin(Task::Abx, 16) } else { Act::Listen(button(name).unwrap()) };
    trial.act(&mut b.engine, act, coins, Instant::now(), refusal).unwrap();
    // What the ring held, and the switch.
    b.advance(0.35);
    let from = b.sent(1).len();
    let sent = until(b, from + 2 * LOOP);
    sent[from..from + 2 * LOOP].to_vec()
}

/// All that went out, once it is so many words.
fn until(b: &Bench, words: usize) -> Vec<i32> {
    b.advance((words - b.sent(1).len()) as f64 / 2.0 / RATE as f64);
    while b.sent(1).len() < words {
        b.tick();
    }
    b.sent(1)
}

/// The loop turned so that it begins behind its silence.
fn turned(x: &[i32]) -> Vec<i32> {
    let frames: Vec<&[i32]> = x.chunks_exact(2).collect();
    let n = frames.len();
    let still = |i: usize| (0..RATE / 5).all(|k| frames[(i + k) % n].iter().all(|w| w.abs() < 1 << 12));
    let mut at = (0..n).find(|i| still(*i)).expect("the silence of the loop");
    while frames[at % n].iter().all(|w| w.abs() < 1 << 12) {
        at += 1;
    }
    (0..n - RATE / 3).flat_map(|k| frames[(at + k) % n].iter().copied()).collect()
}

fn level_db(x: &[i32]) -> f64 {
    10.0 * (x.iter().map(|w| (*w as f64 / 2f64.powi(31)).powi(2)).sum::<f64>() / x.len() as f64).log10()
}

/// Somebody who compares levels, and whose hearing wavers by `waver_db` each time.
fn says_b(a: f64, b: f64, x: f64, waver_db: f64, dice: &mut Dice) -> bool {
    let mut heard = |level: f64| level + waver_db * dice.waver();
    let (a, b, x) = (heard(a), heard(b), heard(x));
    (x - a).abs() > (x - b).abs()
}

/// Behind X is version A or version B to the bit, in every round, and which one is what the key says in the end. B is 0.2 dB softer.
#[test]
fn a_played_session_hides_nothing_but_the_two_versions() {
    let ((mut b, mut trial), mut coins, mut own) = (prepared(-0.2), Dice(11), Dice(12));
    hear(&mut b, &mut trial, &mut coins, "begin");
    trial.act(&mut b.engine, Act::SkipCheck, &mut coins, Instant::now(), refusal).unwrap();
    let mut kinds = Vec::new();
    let levels = loop {
        let (va, vb, vx) = (hear(&mut b, &mut trial, &mut coins, "a"), hear(&mut b, &mut trial, &mut coins, "b"), hear(&mut b, &mut trial, &mut coins, "x"));
        let (va, vb, vx) = (turned(&va), turned(&vb), turned(&vx));
        assert!(va != vb && (vx == va) != (vx == vb), "X must be one of the two, whole");
        kinds.push(vx == vb);
        let levels = (level_db(&va), level_db(&vb));
        let b_said = says_b(levels.0, levels.1, level_db(&vx), 0.05, &mut own);
        trial.act(&mut b.engine, Act::Answer(button(if b_said { "b" } else { "a" }).unwrap()), &mut coins, Instant::now(), refusal).unwrap();
        let j = Trial::json(Some(&trial), &b.engine);
        if j.contains("\"stage\":\"over\"") {
            let hidden: Vec<bool> = j.split("\"hidden\":\"").skip(1).map(|t| t.starts_with('b')).collect();
            assert_eq!(hidden, kinds);
            println!("B is {:.4} dB softer; {}", levels.0 - levels.1, j.split("\"result\":").nth(1).unwrap().split("\"key\"").next().unwrap());
            assert!(j.contains("\"verdict\":\"heard\""));
            break levels;
        }
        assert!(j.contains("\"result\":null"));
    };
    assert!((levels.0 - levels.1 - 0.2).abs() < 0.021, "{levels:?}");
    b.assert_no_underrun();
}

/// Rates over many sessions, against those the tables promise for a listener who is right that often.
fn rates(name: &str, rounds: usize, sessions: usize, seed: u64, mut round: impl FnMut(bool, &mut Dice) -> bool) -> (f64, f64) {
    let (mut coins, mut dice) = (Dice(seed), Dice(seed + 1));
    let mut heard = 0;
    for _ in 0..sessions {
        let mut s = Session::new(Plan { task: Task::Abx, rounds, steps: 0 }, &mut coins).unwrap();
        while s.phase() != Phase::Over {
            let x_is_b = s.select(button("x").unwrap()).unwrap() == Side::B;
            s.heard();
            s.answer(button(if round(x_is_b, &mut dice) { "b" } else { "a" }).unwrap(), 0.0).unwrap();
        }
        heard += (s.outcome().unwrap().verdict == Verdict::Heard) as usize;
    }
    // The share itself is measured apart: within a session it is bent by when the session stops.
    let share = { let mut n = 0; (0..200_000).for_each(|i| n += (round(i % 2 == 0, &mut dice) == (i % 2 == 0)) as usize); n as f64 / 200_000.0 };
    let (got, promised) = (heard as f64 / sessions as f64, Limits::of(rounds, false).unwrap().rates(share).heard);
    let sigma = (promised * (1.0 - promised) / sessions as f64).sqrt().max(1e-4);
    println!("{name:44} {rounds} rounds: right {:5.1} %, told \"heard\" {:6.2} %, promised {:6.2} %", 100.0 * share, 100.0 * got, 100.0 * promised);
    assert!((got - promised).abs() < 4.5 * sigma + 0.004, "{name}: {got} and not {promised}");
    (share, got)
}

/// The four of the item. The levels of the two versions are those of the words that went out.
#[test]
fn four_listeners_get_the_verdicts_that_were_promised() {
    let measured = |volume_db: f32| {
        let ((mut b, mut trial), mut coins) = (prepared(volume_db), Dice(5));
        hear(&mut b, &mut trial, &mut coins, "begin");
        trial.act(&mut b.engine, Act::SkipCheck, &mut coins, Instant::now(), refusal).unwrap();
        let mut level = |name: &str| level_db(&turned(&hear(&mut b, &mut trial, &mut coins, name)));
        (level("a"), level("b"))
    };
    let (softer, matched) = (measured(-0.2), measured(0.0));
    println!("B against A in the words that went out: {:+.4} dB where 0.2 less was asked for, {:+.4} dB matched", softer.1 - softer.0, matched.1 - matched.0);
    assert!((matched.0 - matched.1).abs() < 0.02);
    for (i, rounds) in [16, 25, 40, 60].into_iter().enumerate() {
        let seed = 1000 * (i as u64 + 1);
        // Hears nothing.
        assert!(rates("hears nothing", rounds, 20_000, seed, |_, d| d.next() < 0.5).1 < 0.055);
        // Right in 70 %.
        rates("right in 70 of 100 rounds", rounds, 20_000, seed + 10, |b, d| (d.next() < 0.7) == b);
        // Hears levels, wavering by 0.1 dB: 0.2 dB is twice that. B softer by 0.2 dB; and the same ears where the levels were matched.
        let (share, heard) = rates("hears 0.2 dB; B is 0.2 dB softer", rounds, 20_000, seed + 20, |b, d| says_b(softer.0, softer.1, if b { softer.1 } else { softer.0 }, 0.1, d));
        assert!(share > 0.7 && (rounds < 40 || heard > 0.75), "{share} {heard}");
        assert!(rates("hears 0.2 dB; the two are matched", rounds, 20_000, seed + 30, |b, d| says_b(matched.0, matched.1, if b { matched.1 } else { matched.0 }, 0.1, d)).1 < 0.06);
    }
}

/// The spy hears nothing, but counts frames from the press to the change, reads every status, and listens for a sound of the switch where the two
/// are the same. In a test of the same against the same nothing at all differs between the presses, so there is nothing to answer by.
#[test]
fn a_spy_finds_no_give_away() {
    let ((mut b, mut trial), mut coins) = (prepared(-0.2), Dice(21));
    hear(&mut b, &mut trial, &mut coins, "begin");
    trial.act(&mut b.engine, Act::SkipCheck, &mut coins, Instant::now(), refusal).unwrap();
    let mut table = Vec::new();
    for round in 0..5 {
        // A first, then X: the words out of A's course say when the switch came, and whether it goes anywhere is the one thing that is heard.
        let a = turned(&hear(&mut b, &mut trial, &mut coins, "a"));
        let before = b.sent(1).len();
        trial.act(&mut b.engine, Act::Listen(button("x").unwrap()), &mut coins, Instant::now(), refusal).unwrap();
        let says = format!("{:?} {:?} {}", Status { position_s: 0.0, ..b.status() }, b.engine.gain(), Trial::json(Some(&trial), &b.engine));
        let sent = until(&b, before + 2 * LOOP + RATE);
        // The same words one loop earlier: A all the way.
        let (now, past) = (&sent[before..before + LOOP], &sent[before - 2 * LOOP..before - LOOP]);
        let change = now.iter().zip(past).position(|(x, y)| x != y).map(|i| i / 2);
        let x = turned(&sent[sent.len() - 2 * LOOP..]);
        table.push((x == a, change, says.replace(&format!("\"round\":{}", round + 1), "")));
        trial.act(&mut b.engine, Act::Answer(button("a").unwrap()), &mut coins, Instant::now(), refusal).unwrap();
    }
    println!("{:?}", table.iter().map(|t| (t.0, t.1)).collect::<Vec<_>>());
    assert!(table.iter().any(|t| t.0) && table.iter().any(|t| !t.0), "both must come up, or this shows nothing");
    for (is_a, change, says) in &table {
        // No change at all when X is A: no switch is to be found in the words. Else always the same wait: 200 ms in the ring.
        assert_eq!(*is_a, change.is_none());
        assert!(change.is_none_or(|c| (RATE / 5..RATE / 5 + 100).contains(&c)), "{change:?}");
        assert_eq!(says, &table[0].2, "the host says something else");
    }
}
