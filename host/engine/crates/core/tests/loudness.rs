// SPDX-License-Identifier: MIT
//! Bass and treble that follow the volume, in the engine as the host runs it: whatever is asked of it, in any order, nothing that goes out is
//! louder than the ceiling allows, and with the choice at `none` every word is what it was before there was one.
mod support;

use engine_control::engine::*;
use engine_core::{Changes, OutputConfig};
use support::flac::{Lies, Spec, encode_samples};
use support::*;

/// A bench whose program has the loudness stage, or not.
fn bench(with: bool, limits: OutputLimits, change: impl FnOnce(&mut OutputConfig)) -> Bench {
    let mut list = outputs();
    (list[0].limits, list[0].max_rate_hz) = (limits, 768_000);
    change(&mut list[0]);
    let mut b = Bench::with_parts(list, 200, |r| {
        if with {
            dsp_loudness::register(r);
        }
    });
    activate(&mut b.engine, PLAIN, limits.start()).unwrap();
    b
}

fn limits(max: f32, start: f32) -> OutputLimits {
    OutputLimits::new(-60.0, max, start).unwrap()
}
fn volume(b: &mut Bench, max: f32, db: f32) {
    b.engine.set_volume(limits(max, max).level(db as f64).unwrap()).unwrap();
}
fn choose(b: &mut Bench, name: &str) -> Result<(), EngineError> {
    b.engine.set_dsp(PLAIN, &[(DspKind::Loudness, id(name))], Apply::Now)
}
fn chosen(b: &Bench) -> Option<String> {
    b.engine.dsp(PLAIN).chosen.iter().find(|c| c.0 == DspKind::Loudness).map(|c| c.1.as_str().into())
}

/// Serves `f(frame)` in both channels, 24 bits.
fn serve(b: &Bench, name: &str, rate: u32, seconds: f64, f: impl Fn(usize) -> f64) {
    let n = (rate as f64 * seconds) as usize;
    let x: Vec<i32> = (0..n).flat_map(|i| [(f(i).clamp(-1.0, 1.0) * 8_388_607.0) as i32; 2]).collect();
    b.server.ok(&path(name), &encode_samples(&Spec::new(rate, 24, 2, n), x, Lies::default()).bytes);
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }
}

fn peak(x: &[i32]) -> f64 {
    x.iter().map(|v| (*v as f64 / 2f64.powi(31)).abs()).fold(0.0, f64::max)
}
/// Level of a frequency in the left channel, full scale being 1.
fn at(x: &[i32], hz: f64, rate: u32) -> f64 {
    let (mut re, mut im, n) = (0.0, 0.0, x.len() / 2);
    for i in 0..n {
        let (s, c) = (std::f64::consts::TAU * hz * i as f64 / rate as f64).sin_cos();
        let v = x[2 * i] as f64 / 2f64.powi(31);
        (re, im) = (re + v * c, im + v * s);
    }
    re.hypot(im) * 2.0 / n as f64
}
fn sine(hz: f64, rate: u32) -> impl Fn(usize) -> f64 {
    move |i| (std::f64::consts::TAU * hz * i as f64 / rate as f64).sin()
}

/// Volume, loudness, seek, pause, tracks and rates by chance, with music at full scale all the time, and both ways to make a change: every word stays
/// under the ceiling.
#[test]
fn nothing_asked_of_the_engine_makes_it_louder_than_the_ceiling() {
    let max = -12.0f32;
    std::thread::scope(|scope| {
        for seed in 1..=8u64 {
            scope.spawn(move || {
                let mut b = bench(true, limits(max, -30.0), |o| o.quick_pause = seed % 2 == 0);
                b.engine.set_changes(PLAIN, if seed > 4 { Changes::InBuffer } else { Changes::BehindBuffer });
                // A square wave in the bass, one with a treble sign that turns with it, and full-scale noise at another rate.
                serve(&b, "a", 44_100, 5.0, |i| if i % 1470 < 735 { 1.0 } else { -1.0 });
                serve(&b, "b", 44_100, 3.0, |i| if (i / 700 + i / 3) % 2 == 0 { 1.0 } else { -1.0 });
                serve(&b, "c", 96_000, 4.0, |i| if (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 63 == 0 { 1.0 } else { -1.0 });
                b.play(&["a", "b", "c"]);
                let mut r = Rng(seed * 7919);
                for _ in 0..160 {
                    match r.below(10) {
                        0..=3 => {
                            let db = if r.below(3) == 0 { max } else { max - r.below(40) as f32 };
                            volume(&mut b, max, db);
                        }
                        4 => choose(&mut b, "here").unwrap(),
                        5 => choose(&mut b, "none").unwrap(),
                        6 => choose(&mut b, &format!("from-{}", r.below(40))).unwrap(),
                        7 => {
                            let now = b.status().current;
                            let _ = now.map(|c| b.engine.seek(c, r.below(3) as f64));
                        }
                        8 => {
                            let _ = b.engine.pause();
                        }
                        _ => {
                            let _ = b.engine.resume();
                        }
                    }
                    b.settle();
                    b.advance(0.05 * (1 + r.below(4)) as f64);
                    if b.status().state == State::Stopped {
                        b.engine.start(start(["a", "b", "c"][r.below(3) as usize])).unwrap();
                        b.settle();
                    }
                }
                let sent = b.sent(1);
                let (got, may) = (peak(&sent), 10f64.powf(max as f64 / 20.0));
                assert!(sent.len() > 400_000 && got <= may + 2f64.powi(-31), "seed {seed}: {} dB over", 20.0 * (got / may).log10());
                assert!(got > 0.7 * may, "the test never got near: {got}");
                assert_eq!(b.status().last_error, None);
            });
        }
    });
}

/// A play with the choice at `none`, in a program that has the stage and in one that has not: the same words. The volume is moved before the play
/// only: in which block a command is taken up varies from run to run, with or without the stage. Moves in between: src/level.rs.
#[test]
fn off_is_what_it_was() {
    let run = |with: bool| {
        let mut b = bench(with, limits(0.0, -20.0), |o| (o.filter, o.dither, o.processes, o.quick_pause) = ("kaiser".into(), "tpdf".into(), vec!["limiter".into()], true));
        b.track("a", 2.0, 44_100, 16, 2);
        b.track("b", 1.0, 44_100, 16, 2);
        volume(&mut b, 0.0, -7.3);
        b.play(&["a", "b"]);
        for ceiling in [-1.0, -7.0, 0.0] {
            assert!(b.engine.set_ceiling(PLAIN, ceiling), "a guard need not wait for what is not there");
            b.settle();
            b.advance(0.2);
        }
        b.play_out();
        (b.sent(1), chosen(&b), b.engine.dsp_options(PLAIN).iter().any(|k| k.0 == DspKind::Loudness))
    };
    let (new, old) = (run(true), run(false));
    assert_same(&new.0, &old.0);
    assert_eq!((new.1, new.2, old.1, old.2), (Some("none".into()), true, None, false));
}

/// The listener's way: turn it up, say that this is right, turn it down. Nothing happens at the word itself, and then the bass stays.
#[test]
fn this_volume_is_right() {
    let mut b = bench(true, limits(0.0, -30.0), |_| {});
    // 40 Hz and 1 kHz.
    serve(&b, "a", 48_000, 8.0, |i| 0.3 * sine(40.0, 48_000)(i) + 0.3 * sine(1000.0, 48_000)(i));
    b.play(&["a"]);
    volume(&mut b, 0.0, -10.5);
    b.settle();
    b.advance(1.0);
    let listen = |b: &Bench| {
        b.advance(0.5);
        let from = b.sent(1).len();
        b.advance(1.0);
        let x = &b.sent(1)[from..];
        [40.0, 1000.0].map(|hz| 20.0 * (at(x, hz, 48_000) / 0.3).log10())
    };
    let before = listen(&b);
    choose(&mut b, "here").unwrap();
    assert_eq!(chosen(&b).unwrap(), "from-10.5");
    assert!(!b.engine.dsp(PLAIN).pending);
    let same = listen(&b);
    assert!((0..2).all(|i| (before[i] - same[i]).abs() < 1e-3 && (same[i] + 10.5).abs() < 0.01), "{before:?} {same:?}");
    volume(&mut b, 0.0, -30.5);
    b.settle();
    let soft = listen(&b);
    // 20 dB down: the middle by 20, 40 Hz by 9.3 only.
    assert!((soft[1] + 30.5).abs() < 0.3 && (soft[0] + 30.5 - 10.8).abs() < 0.3, "{soft:?}");
    assert_eq!(b.engine.gain(), Gain { applied_db: -30.5, target_db: -30.5 });
    choose(&mut b, "none").unwrap();
    let off = listen(&b);
    assert!((off[0] + 30.5).abs() < 0.01 && (off[1] + 30.5).abs() < 0.01, "{off:?}");
    assert_eq!(streams_started(&b), 1);
}

/// With changes in the buffer bass and treble are at the new level when the change is over, as if the music had been played there all along; so also when
/// the choice itself comes or goes. The way there has no corner.
#[test]
fn in_the_buffer_bass_and_treble_go_along() {
    let run = |steps: &[(&str, f32)]| {
        let mut b = bench(true, limits(0.0, -30.0), |_| {});
        b.engine.set_changes(PLAIN, Changes::InBuffer);
        serve(&b, "a", 48_000, 6.0, |i| 0.3 * sine(40.0, 48_000)(i) + 0.03 * sine(1000.0, 48_000)(i));
        let mut at = Vec::new();
        for (i, (choice, db)) in steps.iter().enumerate() {
            at.push(if i == 0 { 0 } else { b.sent(1).len() });
            choose(&mut b, choice).unwrap();
            volume(&mut b, 0.0, *db);
            if i == 0 {
                b.play(&["a"]);
            }
            b.settle();
            b.advance(1.0);
        }
        (b.sent(1), at)
    };
    let steps = [("from-0", -10.0), ("from-0", -30.0), ("none", -30.0), ("from-0", -30.0), ("from-0", -20.0)];
    let (got, at) = run(&steps);
    let corner = |x: &[i32]| x.chunks_exact(2).map(|f| f[0] as f64).collect::<Vec<_>>().windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0.0, f64::max);
    let mut before = 0.0;
    for (i, step) in steps.iter().enumerate() {
        let (from, to) = (at[i], at.get(i + 1).copied().unwrap_or(got.len()));
        let alone = &run(&[*step; 5]).0;
        let near = 1e-5 * peak(&alone[from..to]) * 2f64.powi(31);
        let off = (from..to).rev().find(|k| (got[*k] as f64 - alone[*k] as f64).abs() > near).map_or(0, |k| k + 1 - from);
        // Until the target asks again, and 90 ms.
        assert!(i == 0 || off > 0 && off < 2 * 48 * 200, "{step:?}: {} ms", off / 96);
        let own = corner(&alone[from + 9600..to]);
        assert!(i == 0 || corner(&got[from - 4..to]) < 1.1 * own.max(before), "{step:?}: a corner");
        before = own;
    }
    assert_eq!(got.len(), at[4] + 2 * 48_000);
}

fn streams_started(b: &Bench) -> usize {
    b.opened_streams()
}

#[test]
fn what_can_be_chosen() {
    let mut b = bench(true, limits(0.0, -20.0), |_| {});
    let ids = |b: &Bench, o: Output| {
        let all = b.engine.dsp_options(o);
        let list = &all.iter().find(|k| k.0 == DspKind::Loudness).unwrap().1;
        list.iter().map(|o| (o.id.as_str().to_string(), o.refused.is_some())).collect::<Vec<_>>()
    };
    let list = |x: &[(&str, bool)]| x.iter().map(|(a, b)| (a.to_string(), *b)).collect::<Vec<_>>();
    assert_eq!(ids(&b, PLAIN), list(&[("none", false), ("here", false)]));
    // The other output has no volume to go by.
    assert_eq!(ids(&b, FULL), list(&[("none", false), ("here", true)]));
    assert!(matches!(b.engine.set_dsp(FULL, &[(DspKind::Loudness, id("here"))], Apply::Now), Err(EngineError::OptionRefused(_))));
    b.engine.set_dsp(FULL, &[(DspKind::Loudness, id("from-12"))], Apply::NextTrack).unwrap();
    assert_eq!(ids(&b, FULL), list(&[("none", false), ("here", true), ("from-12", false)]));
    for bad in ["from-", "from-inf", "from-NaN", "from--3", "from-121", "from-1e9", "loud", "from-x"] {
        assert_eq!(choose(&mut b, bad), Err(EngineError::NoSuchOption(DspKind::Loudness)), "{bad}");
    }
    assert_eq!(chosen(&b).unwrap(), "none");
    choose(&mut b, "from-14.25").unwrap();
    assert_eq!(chosen(&b).unwrap(), "from-14.25");
    // In a program without the stage there is nothing of the kind.
    let mut b = bench(false, limits(0.0, -20.0), |_| {});
    assert_eq!(choose(&mut b, "from-3"), Err(EngineError::NoSuchOption(DspKind::Loudness)));
}

/// A guard lowers the ceiling while soft music plays with much bass: `false` until the last louder sample is out, and from then on none. The same
/// with a process behind the volume that holds the music back.
#[test]
fn a_lower_ceiling_holds_when_the_engine_says_so() {
    lower_ceiling(vec![]);
    lower_ceiling(vec!["holds-200ms".into()]);
}

fn lower_ceiling(processes: Vec<String>) {
    let mut b = bench(true, limits(0.0, -30.0), |o| o.processes = processes);
    serve(&b, "a", 44_100, 8.0, |i| if i % 1470 < 735 { 1.0 } else { -1.0 });
    b.play(&["a"]);
    choose(&mut b, "from-0").unwrap();
    b.settle();
    b.advance(1.0);
    let loud = peak(&b.sent(1));
    let may = 10f64.powf(-28.0 / 20.0);
    assert!(loud > 1.5 * may);
    assert!(!b.engine.set_ceiling(PLAIN, -28.0));
    let mut waited = 0;
    while !b.engine.set_ceiling(PLAIN, -28.0) {
        b.tick();
        waited += 1;
        assert!(waited < 30);
    }
    let from = b.sent(1).len();
    b.advance(1.0);
    let after = peak(&b.sent(1)[from..]);
    assert!(waited > 2 && after <= may, "{waited} {after} {may}");
    // The guard has ended.
    assert!(b.engine.set_ceiling(PLAIN, 0.0));
    b.advance(1.0);
    assert!(peak(&b.sent(1)[from..]) > 1.5 * may);
}

/// A louder moment of the volume itself does not hide what bass and treble make of the soft one behind it.
#[test]
fn a_ceiling_does_not_hold_while_the_volume_itself_is_over_it() {
    let mut b = bench(true, limits(0.0, -40.0), |_| {});
    serve(&b, "a", 44_100, 4.0, |i| if i % 1470 < 735 { 1.0 } else { -1.0 });
    b.play(&["a"]);
    choose(&mut b, "from-0").unwrap();
    volume(&mut b, 0.0, 0.0);
    b.settle();
    b.advance(0.5);
    volume(&mut b, 0.0, -40.0);
    b.settle();
    b.engine.set_ceiling(PLAIN, -30.0);
    // The worker has heard of it now.
    b.settle();
    assert!(!b.engine.set_ceiling(PLAIN, -30.0) && b.engine.loudest_db() > -30.0);
}

/// A target that loads the whole play: what it has got counts until it plays it, and then the record of its memory does. Another loudness chosen
/// for now is that of the whole play.
#[test]
fn a_target_that_loads_the_play() {
    let mut b = bench(true, limits(0.0, -30.0), |o| o.preload = true);
    serve(&b, "a", 44_100, 6.0, |i| if i % 1470 < 735 { 1.0 } else { -1.0 });
    choose(&mut b, "from-0").unwrap();
    b.play(&["a"]);
    b.advance(1.0);
    assert_eq!(b.status().state, State::Loading);
    assert!(!b.engine.set_ceiling(PLAIN, -28.0));
    b.advance(2.0);
    // The host's own part is soft by now.
    let all = b.sent(1);
    let may = 10f64.powf(-28.0 / 20.0);
    assert!(peak(&all[all.len() - 10_000..]) <= may && peak(&all) > 1.5 * may);
    assert_eq!(b.status().state, State::Loading);
    assert!(!b.engine.set_ceiling(PLAIN, -28.0), "the target still has the louder part");
    b.engine.set_ceiling(PLAIN, 0.0);

    let before = b.sent(1).len();
    choose(&mut b, "none").unwrap();
    b.settle();
    while b.status().state == State::Loading {
        b.tick();
    }
    let x = b.sent(1);
    assert_eq!((x.len() - before, b.opened_streams()), (2 * 6 * 44_100, 2), "all of it once more");
    assert!((20.0 * peak(&x[before..]).log10() + 30.0).abs() < 0.001);
    let level_db = b.engine.plays_on(PLAIN).unwrap().level_db;
    assert!((level_db + 30.0).abs() < 0.001 && b.engine.set_ceiling(PLAIN, -28.0), "{level_db}");
}

/// Where the music stops, what the slow filter still holds rings out: nothing is cut off, in a pause of either sort and at the end.
#[test]
fn a_pause_and_the_end_are_no_clicks() {
    for quick in [false, true] {
        let mut b = bench(true, limits(0.0, -40.0), |o| o.quick_pause = quick);
        serve(&b, "a", 44_100, 2.0, sine(25.0, 44_100));
        b.play(&["a"]);
        choose(&mut b, "from-0").unwrap();
        b.settle();
        b.advance(1.013);
        b.engine.pause().unwrap();
        b.settle();
        b.advance(1.0);
        b.engine.resume().unwrap();
        b.settle();
        b.play_out();
        let x: Vec<f64> = b.sent(1).iter().step_by(2).map(|v| *v as f64 / 2f64.powi(31)).collect();
        assert!(x.iter().fold(0.0f64, |m, v| m.max(v.abs())) > 0.05, "the bass is not there");
        // A step of one sample to the next: a sine of 25 Hz makes 0.0004 at this level, the fade of 10 ms a little more.
        let step = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
        assert!(step < 0.0012, "quick {quick}: a step of {step}");
        b.assert_no_underrun();
    }
}

/// From one track into the next without a gap, and into one of another rate: loudness goes on, and the level does not jump up.
#[test]
fn tracks_joined_and_a_change_of_rate() {
    let mut b = bench(true, limits(0.0, -30.0), |o| (o.filter, o.filter_hires, o.max_rate_hz) = ("none".into(), "none".into(), 96_000));
    for (name, rate) in [("a", 44_100), ("b", 44_100), ("c", 96_000)] {
        serve(&b, name, rate, 1.5, |i| 0.5 * sine(40.0, rate)(i));
    }
    b.play(&["a", "b", "c"]);
    choose(&mut b, "from-10").unwrap();
    b.settle();
    b.play_out();
    assert_eq!((b.opened_streams(), b.status().last_error.clone()), (2, None));
    let x = b.sent(1);
    let gain = |from: usize, n: usize, rate: u32| 20.0 * (at(&x[2 * from..2 * (from + n)], 40.0, rate) / 0.5).log10() + 30.0;
    // Second track, and the last second of the third.
    let end = x.len() / 2;
    let (second, third) = (gain(44_100 * 3 / 2, 44_100, 44_100), gain(end - 96_000 * 13 / 10, 96_000, 96_000));
    assert!((second - 10.8).abs() < 0.2 && (third - 10.8).abs() < 0.2, "{second} {third}");
}

/// The way out as DSD, where volume and loudness work at the rate ahead of the modulator.
#[test]
fn dsd_out_has_it_too() {
    let mut b = bench(true, limits(-6.0, -30.0), |o| {
        (o.filter, o.filter_hires) = ("kaiser".into(), "kaiser".into());
        o.dsd = Some(engine_core::DsdOutput { wire: engine_sender::Format::DsdU32, highest: 64, both_families: true, modulator: "simple-2".into(), direct: false });
        o.format = Some("dsd64".into());
    });
    serve(&b, "a", 44_100, 3.0, |i| 0.5 * sine(40.0, 44_100)(i));
    b.play(&["a"]);
    choose(&mut b, "from-10").unwrap();
    b.settle();
    b.play_out();
    assert_eq!(b.status().last_error, None);
    // The left channel's bits, 32 at a time, against the tone over one second behind the first ramp, with a window that keeps the shaped noise out.
    let x = b.sent(1);
    let (first, n) = (2_822_400 / 32 * 3 / 2, 2_822_400 / 32);
    let (mut re, mut im) = (0.0, 0.0);
    for i in 0..n {
        let ones = 2.0 * x[2 * (first + i)].count_ones() as f64 - 32.0;
        let (s, c) = (std::f64::consts::TAU * 40.0 * i as f64 / n as f64).sin_cos();
        let w = 1.0 - (std::f64::consts::TAU * i as f64 / n as f64).cos();
        (re, im) = (re + ones * w * c, im + ones * w * s);
    }
    let bits = 32 * n;
    // 0 dBFS is half the bits' range.
    let got = 20.0 * (re.hypot(im) * 2.0 / bits as f64 / 0.5 / 0.5).log10() + 30.0;
    assert!((got - 10.8).abs() < 0.3, "{got}");
}
