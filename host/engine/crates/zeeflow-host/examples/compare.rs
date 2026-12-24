// SPDX-License-Identifier: MIT
//! Every filter the player lists, side by side with the same columns: the figures of docs/sound-settings.md. Nothing is taken from a
//! design; each filter is run as the player core runs it, a click and some music go in, and what comes out is measured.
//!   ZF_SENDER_ALLOW_FAKE=1 cargo run --release -p zeeflow-host --example compare -- [source Hz] [output Hz] [names, or parts of names]
use dsp_api::{Kind, Resampler};
use dsp_basic::fft::RealFft;
use engine_core::speed::{Job, Stage, measure};
use zeeflow_host::{parts, place::thread_time};

fn db(x: f64) -> f64 {
    20.0 * x.abs().max(1e-15).log10()
}

/// Everything that comes out for `input`, which goes in as blocks of 40 ms, and the most music in seconds that was in and not yet out.
fn run(filter: &mut dyn Resampler, input: &[f64], source: u32, output: u32) -> (Vec<f64>, f64) {
    let (mut out, mut fed, mut waits) = (Vec::new(), 0, 0.0f64);
    for block in input.chunks(source as usize / 25) {
        filter.process(block, &mut out);
        fed += block.len();
        waits = waits.max(fed as f64 / source as f64 - out.len() as f64 / output as f64);
    }
    filter.flush(&mut out);
    (out, waits)
}

/// Loud, dense music pushed into a limiter: noise that falls 3 dB per octave, 12 dB too loud, clipped at full scale.
fn loud(samples: usize) -> Vec<f64> {
    let (mut state, mut b) = (1u64, [0.0f64; 3]);
    let x: Vec<f64> = (0..samples)
        .map(|_| {
            // SOURCE: common | xorshift64; three first-order sections that make noise about 1/f (P. Kellet's filter)
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let white = state as f64 / u64::MAX as f64 * 2.0 - 1.0;
            b[0] = 0.99765 * b[0] + white * 0.0990460;
            b[1] = 0.96300 * b[1] + white * 0.2965164;
            b[2] = 0.57000 * b[2] + white * 1.0526913;
            b[0] + b[1] + b[2] + white * 0.1848
        })
        .collect();
    let rms = (x.iter().map(|v| v * v).sum::<f64>() / samples as f64).sqrt();
    x.iter().map(|v| (v / rms).clamp(-1.0, 1.0)).collect()
}

/// Ringing above `level` dB of the peak, in samples before and after the main lobe.
fn ringing(h: &[f64], peak: usize, level: f64) -> (usize, usize) {
    let outside = |i: &usize| h[*i] * h[peak] <= 0.0;
    let start = (0..peak).rev().find(outside).map_or(0, |i| i + 1);
    let end = (peak..h.len()).find(outside).map_or(h.len(), |i| i - 1);
    let least = h[peak].abs() * 10f64.powf(level / 20.0);
    let first = h.iter().position(|v| v.abs() >= least).unwrap_or(peak);
    let last = h.iter().rposition(|v| v.abs() >= least).unwrap_or(peak);
    (start.saturating_sub(first), last.saturating_sub(end))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rate = |i: usize, or: u32| args.get(i).map_or(or, |a| a.parse().expect("a rate in Hz"));
    let (source, output) = (rate(0, 44_100), rate(1, 705_600));
    assert!(output % source == 0, "whole multiples only");
    let up = (output / source) as usize;
    let registry = parts();
    // Six seconds or less, as much on each side of the click; the longest filters reach 0.75 s.
    let size = 1usize << (6.0 * output as f64).log2().floor() as u32;
    let mut click = vec![0.0; size / up];
    click[size / up / 2] = 1.0;
    let (fft, music) = (RealFft::new(size), loud(1 << 17));
    println!("{source} -> {output} Hz. kHz at -0.1, -3, -100 dB | dB at 20 kHz, at {:.2} kHz, strongest image of any tone up to 20 kHz |", source as f64 / 2e3);
    println!("ms of ringing before and after a click, above -60 and -100 dB | 10 kHz and 20 kHz behind the bass, us | step over, %; loud music's peak, dB |");
    println!("ms of music held back, blocks of 40 ms | ms to make | % of one core for both channels\n");
    for name in registry.names(Kind::Filter) {
        let about = registry.about(Kind::Filter, &name).expect("described");
        let hires = source > 48_000;
        if args.len() > 2 && !args[2..].iter().any(|a| name.contains(a.as_str())) || !(if hires { about.for_hires } else { about.for_1x }) {
            continue;
        }
        let began = std::time::Instant::now();
        let Some(mut filter) = registry.filter(&name).unwrap()(source, output, 1).map(|mut f| f.remove(0)) else {
            println!("{name:26} not at this rate");
            continue;
        };
        let made = began.elapsed().as_secs_f64() * 1e3;
        let (mut h, waits) = run(&mut *filter, &click, source, output);
        if waits * source as f64 > 0.9 * click.len() as f64 {
            println!("{name:26} holds back more music than the {:.0} s measured here", size as f64 / output as f64);
            continue;
        }
        filter.reset();
        let (loud_out, _) = run(&mut *filter, &music, source, output);
        // The whole click, with what comes before it: the filter's delay taken off.
        h.drain(..(filter.delay().round() as usize).min(h.len()));
        h.resize(size, 0.0);

        let (mut re, mut im) = (vec![0.0; fft.bins()], vec![0.0; fft.bins()]);
        fft.forward(&h, &mut re, &mut im);
        let level: Vec<f64> = re.iter().zip(&im).map(|(a, b)| db(a.hypot(*b) / up as f64)).collect();
        let hz = |bin: usize| bin as f64 * output as f64 / size as f64;
        let bin = |hz: f64| ((hz / output as f64 * size as f64).round() as usize).min(level.len() - 1);
        let edge = |least: f64| level.iter().rposition(|v| *v > least).map_or(0.0, hz) / 1e3;
        let image = (1..=up / 2).flat_map(|k| bin(k as f64 * source as f64 - 20e3)..=bin(k as f64 * source as f64 + 20e3)).map(|b| level[b]).fold(-300.0, f64::max);
        // Lateness against the bass, from the phase: the click sits in the middle of the block.
        let turns = |f: f64| {
            let (b, step) = (bin(f), std::f64::consts::TAU);
            let angle = |b: usize| im[b].atan2(re[b]) + step * b as f64 * (size / 2) as f64 / size as f64;
            let d = angle(b + 1) - angle(b);
            -(d - step * (d / step).round()) / step * size as f64 / output as f64 * 1e6
        };
        let peak = (0..size).max_by(|a, b| h[*a].abs().total_cmp(&h[*b].abs())).unwrap();
        let ms = |n: usize| n as f64 / output as f64 * 1e3;
        let rings = [-60.0, -100.0].map(|l| ringing(&h, peak, l));
        let mut step = 0.0f64;
        for phase in 0..up {
            h[phase..].iter().step_by(up).fold(0.0, |sum, v| {
                step = step.max(sum + v);
                sum + v
            });
        }
        let stage = if hires { Stage::FilterHires } else { Stage::Filter1x };
        // At 88.2 kHz for the higher rates, as in the player; the cost for a sample is the same in both families.
        let job = Job { stage, name: name.clone(), rate: output / if output % 11_025 == 0 { 44_100 } else { 48_000 } };
        // The best of ten: other programs on the computer can only make it slower.
        let ns = (0..10).filter_map(|_| measure(&registry, &job, thread_time)).fold(f32::INFINITY, f32::min);
        println!(
            "{name:24}{} {:6.2} {:6.2} {:6.2} | {:6.2} {:6.1} {:6.1} | {:5.2} {:6.2}  {:5.2} {:6.2} | {:4.0} {:5.0} | {:4.1} {:4.1} | {:6.0} | {made:5.0} | {:5.2}",
            if about.is_recommended(hires) { "*" } else { " " }, edge(-0.1), edge(-3.0), edge(-100.0), level[bin(20e3)], level[bin(source as f64 / 2.0)], image,
            ms(rings[0].0), ms(rings[1].0), ms(rings[0].1), ms(rings[1].1), turns(10e3) - turns(100.0), turns(20e3) - turns(100.0),
            (step - 1.0) * 100.0, db(loud_out.iter().fold(0.0f64, |a, v| a.max(v.abs()))),
            waits * 1e3, ns as f64 * 1e-7 * output as f64 * 2.0,
        );
    }
}
