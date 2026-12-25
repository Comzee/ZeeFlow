// SPDX-License-Identifier: MIT
//! What the engine says about the loudest that can still leave, against the words that do leave. The music is a constant, so each word
//! shows the gain it was made with.

mod support;

use engine_control::engine::*;
use std::time::Duration;
use support::*;

/// One word of the music at 0 dB.
const FULL_WORD: i32 = 1 << 29;

fn constant(b: &Bench, name: &str, frames: usize) {
    let made = flac::encode_samples(&flac::Spec::new(44_100, 24, 2, frames), vec![FULL_WORD >> 8; 2 * frames], flac::Lies::default());
    b.server.ok(&path(name), &made.bytes);
}

fn volume(b: &mut Bench, db: f64) {
    b.engine.set_volume(outputs()[0].limits.level(db).unwrap()).unwrap();
}

/// The gain of the loudest of these words, in dB.
fn loudest(words: &[i32]) -> f32 {
    let peak = words.iter().map(|w| w.unsigned_abs()).max().unwrap_or(0);
    (20.0 * (peak as f64 / FULL_WORD as f64).log10()) as f32
}

#[test]
fn a_louder_moment_on_its_way_out_is_told_until_it_has_left() {
    for (up_ms, settled) in [(120, true), (120, false), (50, true), (0, true), (0, false)] {
        let mut b = Bench::on(PLAIN);
        constant(&b, "a", 3 * 44_100);
        volume(&mut b, -40.0);
        b.play(&["a"]);
        b.advance(0.5);
        volume(&mut b, 0.0);
        b.engine.sender().fake().advance(up_ms * 1_000_000).unwrap();
        if settled {
            b.settle();
        }
        volume(&mut b, -40.0);
        let mut waited = 0;
        while b.engine.loudest_db() > -40.0 {
            assert!(waited < 700, "it never comes down");
            b.engine.sender().fake().advance(5_000_000).unwrap();
            b.settle();
            waited += 5;
        }
        let from = b.sent(1).len();
        b.play_out();
        let all = b.sent(1);
        assert!(loudest(&all[from..]) < -39.99, "raised for {up_ms} ms, {settled}: {} dB left after that", loudest(&all[from..]));
        if up_ms == 120 && settled {
            assert_eq!(loudest(&all), 0.0, "the raise was heard");
        }
    }
}

/// A process behind the volume still has what was made louder, long after the volume has come down.
#[test]
fn a_louder_moment_inside_a_process_is_told_until_it_has_left() {
    for (process, up_ms) in ["holds-200ms", "late-200ms", "limiter-crest"].into_iter().flat_map(|p| [20, 120, 300].map(|ms| (p, ms))) {
        let mut list = outputs();
        list[0].processes = vec![process.into()];
        let mut b = Bench::new(list);
        b.activate(PLAIN);
        constant(&b, "a", 3 * 44_100);
        volume(&mut b, -40.0);
        b.play(&["a"]);
        b.advance(0.5);
        volume(&mut b, 0.0);
        b.settle();
        b.engine.sender().fake().advance(up_ms * 1_000_000).unwrap();
        b.settle();
        volume(&mut b, -40.0);
        let (mut from, mut waited) = (b.sent(1).len(), 0);
        while b.engine.loudest_db() > -40.0 {
            assert!(waited < 1000, "it never comes down");
            let told = b.engine.loudest_db();
            b.engine.sender().fake().advance(5_000_000).unwrap();
            let all = b.sent(1);
            assert!(loudest(&all[from..]) <= told + 0.001, "raised for {up_ms} ms: {} dB left, and {told} dB was told", loudest(&all[from..]));
            from = all.len();
            b.settle();
            waited += 5;
        }
        b.play_out();
        let all = b.sent(1);
        assert!(loudest(&all[from..]) < -39.99, "raised for {up_ms} ms: {} dB left after that", loudest(&all[from..]));
        assert!(up_ms < 120 || loudest(&all) == 0.0, "the raise was heard");
    }
}

/// The target asks for 100 ms at a time, which is more than one block: the loudest of them counts, not the last.
#[test]
fn a_louder_block_counts_while_the_words_behind_it_go_out_with_it() {
    let mut b = Bench::on(PLAIN);
    constant(&b, "a", 3 * 44_100);
    volume(&mut b, -40.0);
    b.play(&["a"]);
    b.advance(0.5);
    volume(&mut b, 0.0);
    b.advance(0.1);
    volume(&mut b, -40.0);
    let mut from = b.sent(1).len();
    for _ in 0..200 {
        b.engine.sender().fake().advance(5_000_000).unwrap();
        let (all, told) = (b.sent(1), b.engine.loudest_db());
        let left = loudest(&all[from..]);
        assert!(left <= told + 0.001, "{left} dB in what was taken last, and {told} dB was told");
        from = all.len();
        b.settle();
    }
    assert_eq!(b.engine.loudest_db(), -40.0);
}

#[test]
fn a_play_that_is_over_is_not_loud_any_more() {
    let mut b = Bench::on(PLAIN);
    constant(&b, "a", 44_100 / 5);
    b.play(&["a"]);
    b.play_out();
    volume(&mut b, -40.0);
    assert_eq!(b.engine.loudest_db(), -40.0);
}

/// Tracks of 5 ms, every second one with a trim of its own, give blocks as short: levels change at any point of a ramp. With loudness on the
/// volume is another one, whose moves overlap; here all levels are over the one from which it adds something.
#[test]
fn nothing_leaves_louder_than_was_told() {
    nothing_louder("none");
    nothing_louder("from-60");
}

fn nothing_louder(loudness: &str) {
    let mut b = Bench::with_parts(outputs(), 400, dsp_loudness::register);
    b.activate(PLAIN);
    b.engine.set_dsp(PLAIN, &[(DspKind::Loudness, id(loudness))], Apply::Now).unwrap();
    constant(&b, "a", 220);
    let items: Vec<Item> = (0..240).map(|i| Item { item_id: id(&format!("a{i}")), trim_db: [0.0, -0.01][i % 2], ..b.item("a") }).collect();
    let first = Start { item_id: items[0].item_id, position_s: 0.0, play: true };
    volume(&mut b, -40.0);
    b.engine.set_queue(&items, Some(first)).unwrap();
    b.settle();
    let mut random = 7u64;
    let mut below = |n: u64| {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (random >> 33) % n
    };
    let (mut told, mut from) = (0.0f32, 0);
    let mut steps = Vec::new();
    while b.status().state != State::Stopped {
        if below(3) > 0 {
            let db = -(below(41) as f32);
            volume(&mut b, db as f64);
            told = told.max(db);
        }
        std::thread::sleep(Duration::from_micros(below(300)));
        told = told.min(b.engine.loudest_db());
        b.engine.sender().fake().advance(5_000_000).unwrap();
        let to = b.engine.sender().fake().block_count(1).unwrap().1 as usize / 4;
        steps.push((from..to, told));
        from = to;
    }
    let all = b.sent(1);
    for (words, told) in steps {
        let left = loudest(&all[words.clone()]);
        assert!(left <= told + 0.001, "{loudness}: {left} dB in the words {words:?}, and {told} dB was the most");
    }
}

#[test]
fn a_level_set_while_the_filter_is_made_holds_from_the_first_sample() {
    for after_ms in [20, 40, 60] {
        let mut list = outputs();
        list[0].filter = "between-slow".into();
        let mut b = Bench::new(list);
        b.activate(PLAIN);
        constant(&b, "a", 44_100);
        let items = b.items(&["a"]);
        b.engine.set_queue(&items, Some(start("a"))).unwrap();
        std::thread::sleep(Duration::from_millis(after_ms));
        volume(&mut b, -40.0);
        // A filter that was made sooner than that has let louder music into the ring, and then it says so.
        let told = b.engine.loudest_db();
        b.settle();
        b.play_out();
        let left = loudest(&b.sent(1));
        assert!(left <= told + 0.001, "{after_ms} ms: {left} dB left, and {told} dB was the most");
    }
}

/// The volume stands ahead of the limiter: peaks that grow and grow do not hold a lower level up.
#[test]
fn a_lower_level_comes_within_its_ramp_whatever_the_limiter_does() {
    for limiter in ["limiter", "limiter-patient", "limiter-steady", "limiter-keep"] {
        let mut list = outputs();
        (list[0].filter, list[0].max_rate_hz, list[0].processes) = ("kaiser".into(), 352_800, vec![limiter.into()]);
        let mut b = Bench::new(list);
        b.activate(PLAIN);
        // A square wave: behind the filter it is higher than full scale, a little more each time.
        let frames = 3 * 44_100;
        let top = |i: usize| (8_388_607.0 * (0.9 + 0.1 * i as f64 / frames as f64)) as i32;
        let x = (0..2 * frames).map(|i| if i / 2 % 100 < 50 { top(i / 2) } else { -top(i / 2) }).collect();
        b.server.ok(&path("a"), &flac::encode_samples(&flac::Spec::new(44_100, 24, 2, frames), x, flac::Lies::default()).bytes);
        b.play(&["a"]);
        b.advance(1.0);
        volume(&mut b, -40.0);
        b.play_out();
        let all = b.sent(1);
        // Runs of 1 ms, longer than half a wave: the last at the old level, and the first at the new one.
        let peaks: Vec<f64> = all.chunks(2 * 800).map(|c| c.iter().map(|w| w.unsigned_abs()).max().unwrap() as f64 / 2f64.powi(31)).collect();
        let old = peaks.iter().rposition(|p| *p > 0.75).unwrap();
        let new = peaks.iter().rposition(|p| *p > 0.02).unwrap() + 1;
        assert!((peaks[..old].iter().fold(0.0, |a: f64, p| a.max(*p)) - 1.0).abs() < 0.01, "{limiter} has work to do");
        assert!((new - old) as f64 * 800.0 / 352.8 < 26.0, "{limiter}: {} runs", new - old);
    }
}
