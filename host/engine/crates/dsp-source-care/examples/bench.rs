// SPDX-License-Identifier: MIT
//! What the parts cost: ns per sample and channel, best of seven runs over two seconds of music-like noise.
use dsp_api::{Kind, Registry, Setup};
use dsp_source_care::{edge::EdgeCounter, loudness::Loudness, meter::*, register, register_source, scan::Scan, truepeak::TruePeak};
use std::sync::Arc;
use std::time::Instant;

fn best(x: &[f64], mut job: impl FnMut(&mut [f64])) -> f64 {
    let one = |job: &mut dyn FnMut(&mut [f64])| {
        let mut y = x.to_vec();
        let t = Instant::now();
        y.chunks_mut(4096).for_each(job);
        t.elapsed().as_secs_f64() / x.len() as f64 * 1e9
    };
    (0..7).map(|_| one(&mut job)).fold(f64::MAX, f64::min)
}

fn main() {
    let convolver: dsp_api::registry::Convolver = Arc::new(dsp_convolver::resamplers);
    let (mut after, mut source) = (Registry::new(), Registry::new());
    register(&mut after, &convolver);
    register_source(&mut source);
    let mut state = 1u64;
    let mut noise = || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; state as f64 / u64::MAX as f64 - 0.5 };
    for rate in [44_100u32, 192_000, 705_600] {
        let mut low = 0.0;
        let x: Vec<f64> = (0..2 * rate).map(|_| { low += 0.1 * (noise() - low); low }).collect();
        println!("\n{rate} Hz");
        for name in source.names(Kind::Process) {
            if let Some(mut p) = source.process(&name).unwrap()(&Setup { rate_hz: rate, bits: 24, channels: 1 }) {
                let ns = best(&x, |b| p[0].process(b));
                println!("{name:18} {ns:6.1} ns   {:6.1} ms late", p[0].delay() as f64 / rate as f64 * 1e3);
            }
        }
        // clipped by 6 dB: the declipper has work to do
        let top = x.iter().fold(0.0f64, |m, v| m.max(v.abs())) / 2.0;
        let cut: Vec<f64> = x.iter().map(|v| v.clamp(-top, top)).collect();
        let mut p = source.process("declip").unwrap()(&Setup { rate_hz: rate, bits: 24, channels: 1 }).unwrap();
        println!("{:18} {:6.1} ns", "declip, 6 dB over", best(&cut, |b| p[0].process(b)));
        let mut c = EdgeCounter::new(rate);
        println!("{:18} {:6.1} ns", "counter", best(&x, |b| c.push(b, |_| {})));
        let mut c = Loudness::new(rate, &[1.0]);
        println!("{:18} {:6.1} ns", "loudness", best(&x, |b| c.push(&[b])));
        let mut c = TruePeak::new();
        println!("{:18} {:6.1} ns", "true peak", best(&x, |b| c.push(b)));
        let mut c = LevelMeter::new(rate);
        println!("{:18} {:6.1} ns", "level meter", best(&x, |b| c.push(b)));
        let mut c = Spectrogram::new(rate, Word::Int(24));
        println!("{:18} {:6.1} ns", "spectrogram", best(&x, |b| c.push(b, |_| {})));
        let mut c = Scan::new(rate, 1);
        println!("{:18} {:6.1} ns", "whole scan", best(&x, |b| c.push(&[b])));
        for name in after.names(Kind::Filter) {
            if let Some(mut f) = after.filter(&name).unwrap()(44_100, rate, 1) {
                let mut out = Vec::new();
                let y = &x[..88_200];
                let ns = (0..7).map(|_| { let t = Instant::now(); let mut n = 0; for b in y.chunks(4096) { out.clear(); f[0].process(b, &mut out); n += out.len(); } t.elapsed().as_secs_f64() / n as f64 * 1e9 }).fold(f64::MAX, f64::min);
                println!("{name:18} {ns:6.1} ns   from 44.1 kHz");
            }
        }
    }
}
