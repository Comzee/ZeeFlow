// SPDX-License-Identifier: MIT
//! What the two adaptive filters do with a source, run by the engine's convolver.

use dsp_api::{FirDesign, Resampler, registry::Convolver};
use dsp_convolver::{Options, Timing};
use dsp_fir_tools::wide::sin_pi;
use dsp_plateau::{ALL, Mode, Plateau, adaptive};
use std::sync::Arc;

const RATE: u32 = 44_100;

fn by_name(name: &str) -> Plateau {
    *ALL.iter().find(|d| d.name == name).unwrap()
}

fn convolver() -> Convolver {
    Arc::new(dsp_convolver::resamplers)
}

fn made(name: &str, output: u32, convolver: &Convolver) -> Box<dyn Resampler> {
    by_name(name).resamplers(RATE, output, convolver, 1).unwrap().remove(0)
}

fn run(r: &mut dyn Resampler, x: &[f64], block: usize) -> Vec<f64> {
    let mut y = Vec::new();
    for piece in x.chunks(block) {
        let (before, room) = (y.len(), r.max_output(piece.len()));
        r.process(piece, &mut y);
        assert!(y.len() - before <= room);
    }
    r.flush(&mut y);
    y
}

fn tones(parts: &[(f64, f64)], n: usize) -> Vec<f64> {
    (0..n).map(|i| parts.iter().map(|(hz, a)| a * sin_pi(2.0 * hz * i as f64 / RATE as f64)).sum()).collect()
}

/// Level in dB of one tone in the settled middle of y, against `a`.
fn level(y: &[f64], hz: f64, rate: u32, a: f64) -> f64 {
    let y = &y[y.len() / 3..y.len() * 9 / 10];
    let (mut re, mut im, mut total) = (0.0, 0.0, 0.0);
    for (i, v) in y.iter().enumerate() {
        let w = sin_pi(i as f64 / y.len() as f64).powi(6);
        let x = 2.0 * hz * i as f64 / rate as f64;
        re += w * v * sin_pi(0.5 - x);
        im += w * v * sin_pi(x);
        total += w;
    }
    20.0 * (2.0 * f64::hypot(re, im) / total / a + 1e-30).log10()
}

#[test]
fn a_single_sample_meets_the_clean_filter_exactly() {
    for name in ["tidy-plateau", "tidy-steep"] {
        let fir = by_name(name).design(RATE, 705_600).unwrap();
        let mut x = vec![0.0; 600];
        x[100] = 1.0;
        let fixed = run(&mut *dsp_convolver::resamplers(&fir, 1).unwrap().remove(0), &x, 600);
        assert_eq!(run(&mut *made(name, 705_600, &convolver()), &x, 600), fixed);
    }
}

#[test]
fn treble_that_ends_before_nyquist_is_kept_to_20_khz() {
    let x = tones(&[(1000.0, 0.3), (17_000.0, 0.003), (19_000.0, 0.002)], 30_000);
    for name in ["tidy-plateau", "tidy-steep"] {
        let y = run(&mut *made(name, 176_400, &convolver()), &x, 1000);
        let (kept, image) = (level(&y, 19_000.0, 176_400, 0.002), level(&y, 25_100.0, 176_400, 0.002));
        println!("{name}: 19 kHz {kept:.4} dB, its image {image:.0} dB");
        assert!(kept.abs() < 0.02 && image < -200.0);
    }
}

#[test]
fn a_tone_folded_to_21_6_khz_is_removed() {
    let x = tones(&[(1000.0, 0.3), (17_000.0, 0.003), (21_600.0, 0.002)], 30_000);
    for (name, less) in [("tidy-plateau", -115.0), ("tidy-steep", -170.0)] {
        let left = level(&run(&mut *made(name, 176_400, &convolver()), &x, 1000), 21_600.0, 176_400, 0.002);
        println!("{name}: {left:.0} dB");
        assert!(left < less);
    }
}

#[test]
fn only_the_top_of_the_band_ever_differs() {
    let parts = [(100.0, 0.2), (3000.0, 0.2), (12_000.0, 0.1), (15_500.0, 0.1)];
    let y = run(&mut *made("tidy-plateau", 88_200, &convolver()), &tones(&parts, 20_000), 20_000);
    for (hz, a) in parts {
        assert!(level(&y, hz, 88_200, a).abs() < 1e-6, "{hz}");
    }
}

/// A click over treble that keeps the filter open. In the half millisecond around the click the clean filter alone is at work,
/// whatever the blocks, and whether or not the convolver takes the delay off.
#[test]
fn a_click_is_met_by_the_clean_filter_whatever_the_blocks_and_the_timing() {
    let mut x = tones(&[(1000.0, 0.1), (17_000.0, 0.003), (18_900.0, 0.001)], 30_000);
    x[20_000] += 0.8;
    let left_in = dsp_convolver::convolver(Options { timing: Timing::Whole, ..Options::default() });
    for output in [88_200, 48_000, 44_100] {
        let fir = by_name("tidy-plateau").stages(RATE, output).unwrap().remove(0);
        let whole = run(&mut *made("tidy-plateau", output, &convolver()), &x, x.len());
        for block in [1, 77, 5000] {
            assert_eq!(run(&mut *made("tidy-plateau", output, &convolver()), &x, block), whole, "{output} {block}");
        }
        if output == 48_000 {
            continue; // two stages: no single filter to compare with
        }
        let clean = run(&mut *dsp_convolver::resamplers(&fir, 1).unwrap().remove(0), &x, x.len());
        let mut late = made("tidy-plateau", output, &left_in);
        let shift = late.delay() as usize;
        let late = run(&mut *late, &x, 1000);
        let at = |ms: f64| ((20_000.0 / RATE as f64 + ms / 1000.0) * output as f64) as usize;
        assert_eq!(whole[at(-0.5)..at(0.5)], clean[at(-0.5)..at(0.5)]);
        assert!((at(-300.0)..at(-10.0)).any(|m| (whole[m] - clean[m]).abs() > 1e-4)); // open before, and so not the same
        for m in at(-300.0)..at(200.0) {
            assert!((late[m + shift] - whole[m]).abs() < 1e-14, "{output} {m}");
        }
    }
}

/// All channels, block by block, one after the other or each on a thread of its own.
fn run_linked(channels: &mut [Box<dyn Resampler>], x: &[Vec<f64>], block: usize, threads: bool) -> Vec<Vec<f64>> {
    let mut y = vec![Vec::new(); x.len()];
    for at in (0..x[0].len()).step_by(block) {
        std::thread::scope(|scope| {
            for ((r, x), y) in channels.iter_mut().zip(x).zip(&mut y) {
                let mut work = move || {
                    let piece = &x[at..x.len().min(at + block)];
                    let (before, room) = (y.len(), r.max_output(piece.len()));
                    r.process(piece, y);
                    assert!(y.len() - before <= room);
                };
                if threads { drop(scope.spawn(work)) } else { work() }
            }
        });
        assert!(y.iter().all(|c| c.len() == y[0].len())); // the player counts one channel for all
    }
    channels.iter_mut().zip(&mut y).for_each(|(r, y)| r.flush(y));
    y
}

/// Left has treble worth keeping, right has clicks and a folded tone; the third channel is the sum of both. With one opening for
/// all, its output is the sum of the outputs at every moment. With an opening for each it would not be.
#[test]
fn all_channels_share_one_opening() {
    let left = tones(&[(1000.0, 0.1), (17_000.0, 0.003), (18_900.0, 0.002)], 40_000);
    let mut right = tones(&[(400.0, 0.1), (16_500.0, 0.004), (18_500.0, 0.001)], 40_000);
    let folded = tones(&[(21_600.0, 0.003)], 40_000);
    (25_000..40_000).for_each(|n| right[n] += folded[n]);
    (right[9000], right[17_000]) = (0.7, -0.5);
    let both: Vec<f64> = left.iter().zip(&right).map(|(l, r)| l + r).collect();
    let x = [left.clone(), right.clone(), both];
    let apart = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    for output in [88_200, 48_000] {
        let mut channels = by_name("tidy-plateau").resamplers(RATE, output, &convolver(), 3).unwrap();
        let y = run_linked(&mut channels, &x, 1764, false);
        let sum: Vec<f64> = y[0].iter().zip(&y[1]).map(|(l, r)| l + r).collect();
        assert!(apart(&sum, &y[2]) < 1e-14, "{output}");
        let alone = |x: &[f64]| run(&mut *made("tidy-plateau", output, &convolver()), x, 1764);
        let alone = [alone(&x[0]), alone(&x[1]), alone(&x[2])];
        let sum: Vec<f64> = alone[0].iter().zip(&alone[1]).map(|(l, r)| l + r).collect();
        println!("{output}: with an opening for each, the sum is off by {:.1e}", apart(&sum, &alone[2]));
        assert!(apart(&sum, &alone[2]) > 1e-4);
        assert_eq!(y[0].len(), alone[0].len());
        // Again on the same objects, in other blocks, on threads, and after a stop in the middle.
        for (block, threads) in [(1764, true), (333, true), (40_000, false), (1, false)] {
            assert!(run_linked(&mut channels, &x, block, threads) == y, "{output} {block} {threads}");
            channels.iter_mut().zip(&x).for_each(|(r, x)| r.process(&x[20_000..25_000], &mut Vec::new()));
            channels.iter_mut().for_each(|r| r.reset());
        }
    }
    // Equal channels hear the same as one on its own.
    let mut pair = by_name("tidy-plateau").resamplers(RATE, 88_200, &convolver(), 2).unwrap();
    let y = run_linked(&mut pair, &[left.clone(), left.clone()], 1764, true);
    assert!(y[0] == y[1] && y[0] == run(&mut *made("tidy-plateau", 88_200, &convolver()), &left, 1764));
}

#[test]
fn nonsense_in_the_source_does_not_stay() {
    let mut x = tones(&[(17_000.0, 0.01)], 12_000);
    let mut r = made("tidy-steep", 88_200, &convolver());
    let good = run(&mut *r, &x, 12_000);
    (x[2000], x[2001], x[2002]) = (f64::NAN, f64::INFINITY, 1e300);
    let bad = run(&mut *r, &x, 12_000);
    assert!(good[20_000..] == bad[20_000..] || good[20_000..].iter().zip(&bad[20_000..]).all(|(a, b)| (a - b).abs() < 1e-9));
}

#[test]
fn the_open_partner() {
    for d in ALL.iter().filter(|d| d.mode == Mode::Listens) {
        for (source, output) in [(44_100, 705_600), (88_200, 705_600)] {
            let shape = adaptive::open(d.shape(source));
            let open = Plateau { normal: shape, hires: shape, ..*d }.design(source, output).unwrap();
            let f = dsp_fir_tools::measure::figures(&open, source);
            let from = 1.08 * source as f64 / 2.0;
            let far = (0..3000).map(|k| from + k as f64 * 20.0).map(|hz| dsp_fir_tools::measure::gain(&open, hz, output as f64)).fold(0.0, f64::max);
            println!("{} open, {source}: cut {:.4}, -0.1 dB {:.0} Hz, -3 dB {:.0} Hz, {:.0} dB from 1.08 of Nyquist", d.name, shape.cut, f.edges[0], f.edges[1], 20.0 * far.log10());
            assert!(f.edges[0] > 19_800.0 && far < 1e-11);
        }
    }
}
