// SPDX-License-Identifier: MIT
//! The running code against the defining sum, and the promises about streams.

mod common;
use common::*;
use dsp_api::{FirDesign, Resampler};
use dsp_convolver::plan::{Options, Plan, PlanError, Run, Timing};
use dsp_convolver::route::{convert as route, reversed, Stages};
use common::standin::WindowedSinc;

/// up, down, taps, centre
const CASES: [(u32, u32, usize, usize); 15] = [
    (1, 1, 64, 31),
    (2, 1, 16, 8),
    (8, 1, 300, 150),
    (16, 1, 5000, 2500),
    (12, 1, 700, 0),
    (160, 147, 16, 3),
    (160, 147, 20_001, 10_000),
    (147, 160, 20_001, 10_007),
    (2560, 147, 50_000, 25_000),
    (147, 1280, 30_000, 14_999),
    (1, 64, 4097, 2048),
    (3, 8, 1000, 500),
    (320, 294, 9_999, 5_001), // not in lowest terms
    (5, 3, 17, 16),
    (3, 5000, 16, 3), // skips more inputs than it keeps
];

#[test]
fn every_way_of_running_matches_the_defining_sum() {
    let x = Noise(1).take(3000);
    for (up, down, len, centre) in CASES {
        let fir = random_fir(up, down, len, centre);
        let expected: Vec<f64> = (0..(x.len() * up as usize).div_ceil(down as usize))
            .map(|m| exact(&fir, &x, m as i64 * down as i64 + centre as i64))
            .collect();
        for run_as in [Run::Direct, Run::Transform, Run::Auto] {
            let error = relative(&run(&[&fir], &options(run_as), &x), &expected);
            assert!(error < -290.0, "{up}/{down}, {len} taps, {run_as:?}: {error:.1} dB");
        }
    }
}

#[test]
fn the_whole_response_has_its_tail() {
    let x = Noise(2).take(500);
    for (up, down, len, centre) in CASES {
        let fir = random_fir(up, down, len, centre);
        let expected: Vec<f64> =
            (0..((x.len() - 1) * up as usize + len).div_ceil(down as usize)).map(|m| exact(&fir, &x, m as i64 * down as i64)).collect();
        for run_as in [Run::Direct, Run::Transform] {
            let mut got = run(&[&fir], &whole(run_as), &x);
            if len < up as usize {
                assert!(got.split_off(expected.len()).iter().all(|y| *y == 0.0));
            }
            assert!(relative(&got, &expected) < -290.0, "{up}/{down} {len} {run_as:?}");
        }
    }
}

#[test]
fn block_sizes_do_not_change_a_bit() {
    let x = Noise(3).take(20_000);
    for (up, down, len, centre) in CASES {
        let fir = random_fir(up, down, len, centre);
        for run_as in [Run::Direct, Run::Transform] {
            let plan = Plan::new(&[&fir], &options(run_as)).unwrap();
            let whole = convert(&mut plan.channel(), &x, &[x.len()]);
            assert_eq!(whole, convert(&mut plan.channel(), &x, &[1, 7, 1024, 0, 333, 2]));
        }
    }
}

#[test]
fn a_used_channel_is_as_good_as_new() {
    let (x, other) = (Noise(4).take(5000), Noise(5).take(3210));
    for (up, down, len, centre) in CASES {
        let fir = random_fir(up, down, len, centre);
        for run_as in [Run::Direct, Run::Transform] {
            let plan = Plan::new(&[&fir], &options(run_as)).unwrap();
            let fresh = convert(&mut plan.channel(), &x, &[1000]);
            let mut used = plan.channel();
            convert(&mut used, &other, &[100]); // flushed
            assert_eq!(fresh, convert(&mut used, &x, &[1000]));
            used.process(&other, &mut Vec::new());
            used.reset(); // abandoned in the middle
            assert_eq!(fresh, convert(&mut used, &x, &[1000]));
        }
    }
}

#[test]
fn garbage_in_the_input_passes_and_leaves_nothing_behind() {
    let clean = Noise(6).take(60_000);
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, -1e300, f64::MIN_POSITIVE / 8.0];
    let (mut dirty, mut silenced) = (clean.clone(), clean);
    for (i, b) in bad.iter().cycle().take(600).enumerate() {
        dirty[9000 + 3 * i] = *b;
        silenced[9000 + 3 * i] = 0.0;
    }
    for (up, down, len, centre) in CASES {
        let fir = random_fir(up, down, len, centre);
        for run_as in [Run::Direct, Run::Transform] {
            // bit for bit what the same stream gives with zeros in place of the garbage
            assert_eq!(run(&[&fir], &options(run_as), &dirty), run(&[&fir], &options(run_as), &silenced));
        }
    }
}

#[test]
fn hot_signals_are_not_clipped() {
    let fir = random_fir(16, 1, 5000, 2500);
    let x = Noise(7).take(2000);
    let loud: Vec<f64> = x.iter().map(|v| v * 65536.0).collect(); // +96 dBFS
    for run_as in [Run::Direct, Run::Transform] {
        let scaled: Vec<f64> = run(&[&fir], &options(run_as), &x).iter().map(|v| v * 65536.0).collect();
        assert_eq!(run(&[&fir], &options(run_as), &loud), scaled);
    }
}

#[test]
fn tracks_in_a_row_are_seamless_and_their_starts_are_known() {
    let filter = WindowedSinc { periods: 64.0, cut: 0.9, beta: 10.0 };
    let plan = route(&filter, 44_100, 96_000, Stages::One, &Options::default()).unwrap();
    let album = Noise(8).take(30_001);
    let (a, b) = album.split_at(12_345);
    let mut channel = plan.channel();
    let mut out = Vec::new();
    channel.process(a, &mut out);
    channel.process(b, &mut out);
    channel.flush(&mut out);
    assert_eq!(out, convert(&mut plan.channel(), &album, &[4096]));
    // a click on the first sample of the second track peaks where `total_output` says it begins
    let mut click = vec![0.0; 30_001];
    click[12_345] = 1.0;
    let out = convert(&mut plan.channel(), &click, &[4096]);
    let top = (0..out.len()).max_by(|&i, &j| out[i].abs().total_cmp(&out[j].abs())).unwrap() as f64;
    assert!((top - plan.total_output(12_345) as f64).abs() <= 1.0);
}

#[test]
fn going_down_stops_what_would_alias() {
    let filter = WindowedSinc { periods: 128.0, cut: 0.92, beta: 18.0 };
    for (from, to) in [(96_000u32, 44_100u32), (192_000, 48_000), (2_822_400, 44_100), (48_000, 44_100)] {
        let tone = |hz: f64| -> Vec<f64> {
            (0..(from as usize / 4).min(200_000)).map(|n| (std::f64::consts::TAU * hz * n as f64 / from as f64).sin()).collect()
        };
        // the design for this direction, and the upsampling design turned round
        for fir in [filter.design(from, to).unwrap(), reversed(&filter.design(to, from).unwrap())] {
            let middle = |x: &[f64]| {
                let y = run(&[&fir], &Options::default(), x);
                db(peak(y[y.len() / 3..2 * y.len() / 3].iter().copied()))
            };
            assert!(middle(&tone(1000.0)).abs() < 0.01);
            let above = 0.5 * to as f64 * 1.05;
            assert!(middle(&tone(above)) < -150.0, "{from} to {to}: {:.1} dB", middle(&tone(above)));
        }
    }
}

#[test]
fn a_reversed_filter_is_the_design_for_the_other_direction() {
    let filter = WindowedSinc { periods: 40.0, cut: 0.9, beta: 12.0 };
    let (down, turned) = (filter.design(96_000, 44_100).unwrap(), reversed(&filter.design(44_100, 96_000).unwrap()));
    assert_eq!((down.up, down.down, down.centre), (turned.up, turned.down, turned.centre));
    assert!(difference(&down.taps, &turned.taps) < -290.0);
}

#[test]
fn half_a_tap_of_delay_is_reported() {
    let mut fir = random_fir(4, 1, 32, 15);
    fir.centre = 15.5;
    assert_eq!(Plan::new(&[&fir], &Options::default()).unwrap().channel().delay().abs(), 0.5);
    let raw = Options { timing: Timing::Whole, ..Options::default() };
    assert_eq!(Plan::new(&[&fir], &raw).unwrap().channel().delay(), 15.5);
}

#[test]
fn bad_filters_are_refused_when_planning() {
    let good = random_fir(2, 1, 16, 8);
    let refuse = |fir| Plan::new(&[&fir], &Options::default()).err();
    assert_eq!(refuse(dsp_api::Fir { taps: vec![], ..good.clone() }), Some(PlanError::Empty));
    assert_eq!(refuse(dsp_api::Fir { down: 0, ..good.clone() }), Some(PlanError::Empty));
    assert_eq!(refuse(dsp_api::Fir { centre: 99.0, ..good.clone() }), Some(PlanError::BadTaps));
    assert_eq!(refuse(dsp_api::Fir { taps: vec![1.0, f64::NAN], centre: 0.0, ..good.clone() }), Some(PlanError::BadTaps));
    assert_eq!(Plan::new(&[], &Options::default()).err(), Some(PlanError::Empty));
}

#[test]
fn nothing_in_gives_nothing_out() {
    let mut channel = Plan::new(&[&random_fir(16, 1, 5000, 2500)], &Options::default()).unwrap().channel();
    assert_eq!(convert(&mut channel, &[], &[1]).len(), 0);
}

#[test]
fn a_filter_shorter_than_the_ratio_can_be_flushed() {
    let fir = random_fir(16, 1, 3, 1);
    for timing in [Timing::Whole, Timing::Aligned] {
        let mut channel = Plan::new(&[&fir], &Options { timing, ..Options::default() }).unwrap().channel();
        channel.process(&[1.0; 5], &mut Vec::new());
        let mut tail = Vec::new(); // a fresh buffer: all that is owed has been given already
        channel.flush(&mut tail);
        assert!(tail.len() <= 16);
    }
}

#[test]
fn in_place_filtering_is_the_same_sum_later() {
    let x = Noise(9).take(9000);
    for (len, centre) in [(64, 31), (5000, 0), (40_001, 20_000)] {
        let fir = random_fir(1, 1, len, centre);
        for max_block in [None, Some(256)] {
            let mut p = dsp_convolver::processes(&fir, 2, &Options { max_block, ..Options::default() }).unwrap().remove(1);
            let wait = p.delay() - centre;
            let expected: Vec<f64> = (0..x.len()).map(|m| exact(&fir, &x, m as i64)).collect();
            let mut stream = x.clone();
            stream.resize(x.len() + wait, 0.0);
            let mut again = stream.clone();
            let mut sizes = [1, 700, 3, 5000, 64].into_iter().cycle();
            let mut rest = &mut stream[..];
            while !rest.is_empty() {
                let (now, later) = rest.split_at_mut(sizes.next().unwrap().min(rest.len()));
                p.process(now);
                rest = later;
            }
            assert!(stream[..wait].iter().all(|y| *y == 0.0));
            assert!(relative(&stream[wait..], &expected) < -290.0, "{len} taps, {max_block:?}");
            p.reset();
            p.process(&mut again);
            assert_eq!(again, stream);
        }
    }
    assert!(dsp_convolver::processes(&random_fir(2, 1, 64, 31), 1, &Options::default()).is_none());
}

/// What the player counts on: `delay()` rounds to no sample at all, whatever the centre, and n inputs give n times the ratio.
#[test]
fn nothing_is_left_to_take_off() {
    let x = Noise(9).take(1234);
    for (up, down) in [(1, 1), (2, 1), (16, 1), (160, 147)] {
        for (len, centre) in [(64, 31.5), (301, 150.0), (4000, 1999.5), (4000, 0.4), (4000, 3998.7)] {
            let fir = dsp_api::Fir { centre, ..random_fir(up, down, len, 0) };
            let mut channel = dsp_convolver::resamplers(&fir, 1).unwrap().remove(0);
            assert!(channel.delay().round() <= 0.0, "{up}/{down}, centre {centre}: {}", channel.delay());
            let mut y = Vec::new();
            channel.process(&x, &mut y);
            channel.flush(&mut y);
            assert_eq!(y.len(), (x.len() * up as usize).div_ceil(down as usize));
        }
    }
}

// SOURCE: own | resampling-notes.md "One output clock". A one-sample stream exposes rounding at stage boundaries.
#[test]
fn early_outputs_wait_for_their_time_even_for_minimum_phase() {
    let make = |up, down, taps| dsp_api::Fir { name: "hold", up, down, taps, centre: 0.0, phase: dsp_api::Phase::Minimum };
    for factor in [2, 3, 19] {
        let down = make(1, factor, vec![1.0]);
        let up = make(factor, 1, vec![1.0; factor as usize]);
        for run in [Run::Direct, Run::Transform] {
            let plan = Plan::new(&[&down, &up], &options(run)).unwrap();
            let mut c = plan.channel();
            for n in [1, 2, 19, 3001] {
                let mut y = Vec::new();
                for i in 0..n {
                    c.process(&[i as f64], &mut y);
                    assert!(y.len() <= i+1);
                }
                c.flush(&mut y);
                assert_eq!(y.len(), n);
                for (i, v) in y.iter().enumerate() {
                    assert!((v - (i - i % factor as usize) as f64).abs() < 1e-9);
                }
            }
        }
    }
}

// SOURCE: own | resampling-notes.md "Plan limits". No block may exceed a caller's wait.
#[test]
fn plans_respect_tiny_waits_and_reject_bad_dimensions() {
    use dsp_convolver::{cost::Method, route::{light_factor, TWO_STAGE}};
    assert_eq!(light_factor(0, 0, TWO_STAGE), 1);
    let f = random_fir(3, 5, 1000, 499);
    let opts = Options { max_block: Some(1), ..options(Run::Transform) };
    assert!(matches!(Plan::new(&[&f], &opts).unwrap().methods(), [Method::Rows]));
    for bad in [dsp_api::Fir { up: u32::MAX, ..f.clone() }, dsp_api::Fir { taps: vec![f64::MAX; 1000], ..f }] {
        assert!(Plan::new(&[&bad], &opts).is_err());
    }
}
