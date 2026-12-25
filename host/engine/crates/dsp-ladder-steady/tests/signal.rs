// SPDX-License-Identifier: MIT
use dsp_api::{Quantiser, Registry, Setup};
use dsp_ladder_steady::Ladder;
use rustfft::{Fft, FftDirection, algorithm::Radix4, num_complex::Complex};
use std::f64::consts::TAU;

const N: usize = 1 << 17;
const K: usize = 185;

fn run(rate: u32, bits: u32, gap: f64, x: &[f64], seed: u64, channel: u32) -> Vec<f64> {
    let mut q = Ladder::new(rate, bits, gap, seed, channel).unwrap();
    let mut words = vec![0; x.len()];
    q.process(x, &mut words);
    words.into_iter().map(|w| (w >> (32 - bits)) as f64).collect()
}

/// Power per bin in steps squared relative to flat TPDF integrated over the full band.
fn spectrum(e: &[f64]) -> Vec<f64> {
    let fft = Radix4::new(N, FftDirection::Forward);
    let mut data: Vec<_> = e.iter().enumerate().map(|(i,&v)| {
        Complex::new(v * (1.0 - (TAU * i as f64 / N as f64).cos()), 0.0)
    }).collect();
    fft.process(&mut data);
    data[..N / 2].iter().map(|z| z.norm_sqr() * 8.0 / (N as f64).powi(2) / 1.5).collect()
}

fn db(p: f64) -> f64 {
    10.0 * p.log10()
}

#[test]
fn digital_noise_follows_the_design_on_silence_and_a_busy_signal() {
    // From design/shape.py, one independent margin for the narrower bands.
    for (rate,total,band) in [
        (44100,3.95,3.0), (48000,3.95,2.4), (88200,4.15,-8.1), (96000,4.15,-9.3),
        (176400,5.5,-25.4), (192000,5.5,-27.9), (352800,3.15,-33.0), (384000,3.15,-36.2),
        (705600,6.65,-67.8), (768000,6.65,-69.8),
    ] {
        let count = (N as u64 * 20000 / rate as u64) as usize;
        for amplitude in [0.0, 0.999] {
            let x: Vec<_> = (0..N).map(|i| amplitude * (i as f64 * 0.125678).cos()).collect();
            let y = run(rate,16,1.0,&x,17,1);
            let e: Vec<_> = y.iter().zip(&x).map(|(y,x)| y - 32768.0*x).collect();
            let p = spectrum(&e);
            let found = db(p[..count].iter().sum::<f64>() * 0.5 * N as f64 / count as f64);
            let all = db(4.0 * e.iter().map(|v| v*v).sum::<f64>()/N as f64);
            // Only the busy case assumes uniform fractions. Check the spectrum
            // relative to measured drive in both, and the level separately.
            assert!((found-band-(all-total)).abs() < 0.6, "{rate} {amplitude} in-band {found}");
            let idle = amplitude == 0.0;
            let expected = match (rate,idle) {
                (44100,true) => 3.45,
                (48000,true) => 3.7,
                _ => total,
            };
            assert!((all-expected).abs() < 0.25, "{rate} {amplitude} all {all}");
        }
    }
}

#[test]
fn no_idle_line_or_shared_stream_at_zero_or_a_small_dc() {
    for rate in [44100,96000,192000,352800,768000] {
        for gap in [1.0,1.25] {
            for level in [0.0, -0.5] {
                let x = vec![level/524288.0; N];
                let errors = [(0,0),(0,1),(1,0)].map(|(seed,c)| {
                    let mut y = run(rate,20,gap,&x,seed,c);
                    for v in &mut y {
                        *v += if *v < 0.0 { (1.0-gap)*0.5 } else { (gap-1.0)*0.5 };
                        *v -= level;
                    }
                    y
                });
                let p = spectrum(&errors[0]);
                // A coherent idle line stands above its immediate neighbours.
                for block in p[2..].chunks_exact(128) {
                    let top = block.iter().copied().fold(0.0,f64::max);
                    assert!(top < 0.2 * block.iter().sum::<f64>(), "{rate} {gap} {level}");
                }
                for other in &errors[1..] {
                    let dot = |a:&[f64],b:&[f64]| a.iter().zip(b).map(|(v,w)| v*w).sum::<f64>();
                    let r = dot(&errors[0],other) / (dot(&errors[0],&errors[0])*dot(other,other)).sqrt();
                    assert!(r.abs() < 0.02, "{rate} {gap} {level} correlation {r}");
                }
            }
        }
    }
}

#[test]
fn measured_gap_suppresses_major_carry_harmonics() {
    for bits in [16,18,20] {
        let scale = (1u32 << (bits-1)) as f64;
        for amp in [1e-3,1e-5] {
            let x: Vec<_> = (0..N).map(|i| amp * (TAU * (i*K % N) as f64 / N as f64).sin()).collect();
            for gap in [0.78,1.25] {
                let measure = |assumed| {
                    let mut y = run(705600,bits,assumed,&x,90,0);
                    for (v,x) in y.iter_mut().zip(&x) {
                        let correction = if *v < 0.0 { (1.0-gap)*0.5 } else { (gap-1.0)*0.5 };
                        *v = (*v - x*scale) + correction;
                    }
                    let power = spectrum(&y);
                    db((2..=9).map(|h| power[h*K]).sum())
                };
                let (before,after) = (measure(1.0),measure(gap));
                assert!(after < before - 30.0, "{bits} {amp} {gap} {before} {after}");
            }
        }
    }
}

#[test]
fn registry_uses_each_channels_own_calibration() {
    let mut r = Registry::new();
    dsp_ladder_steady::register(&mut r);
    dsp_ladder_steady::register_measured(&mut r,16,[0.93,1.28]).unwrap();
    for (name,gaps) in [("ladder-steady",[1.0;2]),(dsp_ladder_steady::MEASURED,[0.93,1.28])] {
        let make = r.quantiser(name).unwrap();
        let setup = Setup { rate_hz: 88200, bits: 16, channels: 2 };
        assert!(make(&Setup {rate_hz:32000,..setup}).is_none());
        assert!(make(&Setup {channels:usize::MAX,..setup}).is_none());
        let mut pair = make(&setup).unwrap();
        for i in 0..2 {
            let mut y = [0; 1024];
            pair[i].process(&[0.0;1024], &mut y);
            let expected = run(88200,16,gaps[i],&[0.0;1024],1,i as u32);
            assert_eq!(y.map(|w| (w >> 16) as f64).as_slice(),expected);
        }
    }
}

#[test]
fn only_with_a_measurement_and_only_for_its_words() {
    let mut r = Registry::new();
    dsp_ladder_steady::register(&mut r);
    for (bits, steps, why) in [
        (15, [1.0, 1.0], "16 to 20 bits, not 15"), (21, [1.0, 1.0], "not 21"), (18, [0.49, 1.0], "not 0.49"), (18, [1.0, 1.51], "not 1.51"),
        (18, [1.0, f64::NAN], "not NaN"), (18, [f64::INFINITY, 1.0], "not inf"),
    ] {
        let refused = dsp_ladder_steady::register_measured(&mut r, bits, steps).unwrap_err();
        assert!(refused.contains(why), "{refused}");
        assert!(r.quantiser(dsp_ladder_steady::MEASURED).is_err());
    }
    dsp_ladder_steady::register_measured(&mut r, 18, [0.8, 1.3]).unwrap();
    let make = r.quantiser(dsp_ladder_steady::MEASURED).unwrap();
    let setup = Setup { rate_hz: 96000, bits: 18, channels: 2 };
    assert!(make(&setup).is_some() && make(&Setup { bits: 20, ..setup }).is_none() && make(&Setup { channels: 3, ..setup }).is_none());
}

#[test]
fn clipped_crests_return_steps_only_on_the_same_crest() {
    // A 17-bit half-level run sees the same fractional inputs without clipping.
    let rate = 705600;
    let x: Vec<_> = (0..N).map(|i| (TAU * (i*K % N) as f64 / N as f64).cos()).collect();
    let half: Vec<_> = x.iter().map(|v| 0.5*v).collect();
    let raw = run(rate,17,1.0,&half,3,0);
    let y = run(rate,16,1.0,&x,3,0);
    let mut clipped = Vec::new();
    let mut restored = Vec::new();
    for ((&a,&b),&v) in raw.iter().zip(&y).zip(&x) {
        if v.abs() < 0.99 { assert_eq!(a,b); }
        clipped.push(a.clamp(-32768.0,32767.0)-v*32768.0);
        restored.push(b-v*32768.0);
    }
    let low = |e:&[f64]| spectrum(e)[..N*20000/rate as usize].iter().sum::<f64>();
    assert!(low(&restored) < 0.15*low(&clipped));
}
