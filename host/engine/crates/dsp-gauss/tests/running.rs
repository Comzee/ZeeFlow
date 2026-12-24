// SPDX-License-Identifier: MIT
//! The running code: against a direct sum in twice the precision, and against rough treatment.

use dsp_api::{Fir, FirDesign, Resampler};
use dsp_gauss::{FILTERS, Follow, FollowMono, find, polyphase::{Clock, Polyphase}};

/// A repeatable noise source. SOURCE: common | xorshift64 (Marsaglia)
fn noise(n: usize, seed: u64) -> Vec<f64> {
    let mut s = seed | 1;
    (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1u64 << 52) as f64 - 1.0
        })
        .collect()
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-30).log10()
}

fn whole(r: &mut dyn Resampler, x: &[f64]) -> Vec<f64> {
    let mut y = Vec::new();
    r.process(x, &mut y);
    r.flush(&mut y);
    y
}

/// Output `m` of `fir`, summed with the rounding errors carried along.
// SOURCE: common | compensated dot product (Ogita, Rump & Oishi 2005)
fn direct(fir: &Fir, x: &[f64], m: usize) -> f64 {
    let (up, at) = (fir.up as usize, m * fir.down as usize);
    let (mut sum, mut lost) = (0.0f64, 0.0f64);
    for (k, x) in x.iter().enumerate().take(at / up + 1) {
        if let Some(h) = fir.taps.get(at - k * up) {
            let p = h * x;
            let s = sum + p;
            let b = s - sum;
            lost += (sum - (s - b)) + (p - b) + h.mul_add(*x, -p);
            sum = s;
        }
    }
    sum + lost
}

#[test]
fn output_matches_the_direct_sum() {
    let x = noise(3000, 5);
    for f in &FILTERS {
        for (a, b) in [(44_100, 176_400), (48_000, 48_000), (44_100, 48_000), (96_000, 44_100)] {
            if f.name.contains("xlong") && a != b { continue } // the same code with longer rows
            let Some(fir) = f.design(a, b) else { continue };
            let y = whole(&mut Polyphase::new(&fir), &x);
            let reach = (x.len() - 1) * fir.up as usize + fir.taps.len() - 1;
            assert_eq!(y.len(), reach / fir.down as usize + 1);
            let worst = (0..y.len()).step_by(7).map(|m| (y[m] - direct(&fir, &x, m)).abs()).fold(0.0, f64::max);
            assert!(db(worst) < -290.0, "{} {a} -> {b}: {:.1} dB", f.name, db(worst));
        }
    }
}

#[test]
fn two_stages_do_the_work_of_one() {
    let x = noise(6000, 9);
    for (name, a, b) in [
        ("bell-long", 44_100, 1_411_200),
        ("bell-xlong-low", 48_000, 1_536_000),
        ("bell-short", 44_100, 2_822_400),
        ("bell-gentle-minimum", 44_100, 768_000),
        ("bell-half", 48_000, 705_600),
        ("bell-medium", 768_000, 44_100),
    ] {
        let f = find(name).unwrap();
        let (one, two) = (f.design(a, b).unwrap(), f.stages(a, b).unwrap());
        let [first, second] = &two[..] else { panic!("{name}: one stage") };
        let delay = |f: &Fir| f.centre / f.down as f64;
        let shift = delay(first) * second.up as f64 / second.down as f64 + delay(second) - delay(&one);
        // Silence in front of one input makes the delays differ by a whole number of outputs.
        let after = |pad: usize| shift - pad as f64 * b as f64 / a as f64;
        let pad = (0..2560).find(|&pad| (after(pad) - after(pad).round()).abs() < 1e-7).unwrap_or_else(|| panic!("{name}: {shift}"));
        let shift = after(pad);
        let late: Vec<f64> = std::iter::repeat_n(0.0, pad).chain(x.iter().copied()).collect();
        let u = whole(&mut Polyphase::new(&one), &late);
        let v = whole(&mut Polyphase::new(second), &whole(&mut Polyphase::new(first), &x));
        let other = |m: usize| v.get(m.checked_add_signed(shift.round() as isize)?);
        let worst = (0..u.len()).filter_map(|m| Some((u[m] - other(m)?).abs())).fold(0.0, f64::max);
        assert!(db(worst) < -225.0, "{name}: {:.1} dB", db(worst));
    }
}

#[test]
fn block_sizes_do_not_matter() {
    let x = noise(40_000, 3);
    type Make = Box<dyn Fn() -> Box<dyn Resampler>>;
    let mut makers: Vec<(&str, Make)> = Vec::new();
    for (name, a, b) in [("bell-long", 44_100, 705_600), ("bell-gentle-blend", 88_200, 96_000), ("bell-medium", 192_000, 44_100)] {
        makers.push((name, Box::new(move || Box::new(Polyphase::new(&find(name).unwrap().design(a, b).unwrap())))));
    }
    for (a, b) in [(44_100, 176_400), (96_000, 768_000), (48_000, 48_000), (44_100, 768_000)] {
        makers.push(("follow", Box::new(move || Box::new(FollowMono(Follow::new(a, b, 1).unwrap())))));
    }
    for (name, make) in &makers {
        let mut r = make();
        let once = whole(&mut *r, &x);
        assert_eq!(once, whole(&mut *r, &x), "{name}: flush leaves something behind");
        r.process(&x[..777], &mut Vec::new());
        r.reset();
        let (mut parts, mut rest, mut k) = (Vec::new(), &x[..], 0);
        while !rest.is_empty() {
            let n = [1, 7, 0, 64, 1023, 1025, 4096, 333][k % 8].min(rest.len());
            let before = parts.len();
            r.process(&rest[..n], &mut parts);
            assert!(parts.len() - before <= r.max_output(n), "{name}: more than max_output");
            rest = &rest[n..];
            k += 1;
        }
        r.flush(&mut parts);
        assert!(once == parts, "{name}: blocks change the output");
    }
}

#[test]
fn bad_samples_pass_without_a_trace() {
    let mut x = noise(60_000, 11);
    let clean = x.clone();
    for (i, v) in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, -1e99, 5e-324].into_iter().enumerate() {
        x[3000 + 17 * i] = v;
    }
    let mut converters: Vec<Box<dyn Resampler>> = vec![
        Box::new(Polyphase::new(&find("bell-long").unwrap().design(44_100, 352_800).unwrap())),
        Box::new(FollowMono(Follow::new(44_100, 352_800, 1).unwrap())),
    ];
    for r in &mut converters {
        let (good, bad) = (whole(&mut **r, &clean), whole(&mut **r, &x));
        assert!(bad.iter().all(|y| y.is_finite()));
        assert!(good[45_000 * 8..] == bad[45_000 * 8..], "bad samples are remembered");
    }
}

#[test]
fn the_adaptive_filter_at_rest_is_its_fixed_design() {
    let mut x = vec![0.0; 2000];
    x[0] = 1.0;
    let fir = find("bell-clean").unwrap().design(44_100, 88_200).unwrap();
    let mut a = Follow::new(44_100, 88_200, 1).unwrap();
    let mut y = vec![Vec::new()];
    a.process(&[&x], &mut y);
    let shift = a.delay() as usize - fir.centre as usize;
    let worst = fir.taps.iter().enumerate().map(|(i, h)| (h - y[0][i + shift]).abs()).fold(0.0, f64::max);
    assert_eq!(worst, 0.0);
}

/// Noise falling by `slope` dB per Nyquist, from a sum of tones: enough lines for the listener's bands.
fn falling(n: usize, slope: f64, lines: usize, top: f64) -> Vec<f64> {
    let mut y = vec![0.0; n];
    for (k, phase) in noise(lines, 21).into_iter().enumerate() {
        let f = (k as f64 + 0.5) / lines as f64 * top;
        let a = 10f64.powf(slope * f / 20.0) / lines as f64;
        let (mut s, mut c) = (phase * 3.0).sin_cos();
        let (ds, dc) = (std::f64::consts::PI * f).sin_cos();
        for v in &mut y {
            *v += a * s;
            (s, c) = (s * dc + c * ds, c * dc - s * ds);
        }
    }
    y
}

fn settled(source: u32, channels: &[&[f64]]) -> f64 {
    let mut a = Follow::new(source, source, channels.len()).unwrap();
    a.process(channels, &mut vec![Vec::new(); channels.len()]);
    a.cut()
}

#[test]
fn the_cut_follows_the_recording() {
    let n = 400_000;
    let full = |slope| settled(44_100, &[&falling(n, slope, 1500, 1.0)]);
    let (flat, steep) = (full(0.0), full(-80.0));
    assert_eq!(flat, 0.88, "flat to Nyquist: folding is at its worst");
    assert!(steep > 0.895 && steep < 0.925, "steeper music, less folding: {steep}");
    // The last hertz are empty: nothing was folded, so nothing needs to go.
    assert_eq!(settled(44_100, &[&falling(n, -20.0, 1500, 0.985)]), 0.93);
    // A few steady notes over a faint hiss: the gap between the last note and Nyquist is no such sign.
    let notes: Vec<f64> = falling(n, 0.0, 60, 1.0).iter().zip(noise(n, 4)).map(|(m, h)| m + 1e-5 * h).collect();
    let cut = settled(44_100, &[&notes]);
    assert!(cut < 0.9, "{cut}");
    // Higher rates: noise that rises from 0.6 Nyquist on moves the cut down to it, silence and music alone do not.
    let music = falling(n, -90.0, 1500, 1.0);
    assert_eq!(settled(96_000, &[&music]), 0.72502);
    assert_eq!(settled(96_000, &[&vec![0.0; n]]), 0.72502);
    let hiss: Vec<f64> = music.iter().zip(falling(n, 60.0, 1500, 1.0)).map(|(m, h)| m + 3e-5 * h).collect();
    let cut = settled(96_000, &[&hiss]);
    assert!((0.53..0.725).contains(&cut), "{cut}");
}

#[test]
fn the_cut_is_not_fooled_by_a_tone_or_by_noise_at_the_top() {
    let n = 400_000;
    // A steady tone above 20 kHz is one line of the spectrum and no noise.
    let whistle = (0..n).map(|i| 1e-2 * (0.6 * std::f64::consts::PI * i as f64).sin());
    let music: Vec<f64> = falling(n, -90.0, 1500, 1.0).iter().zip(whistle).map(|(m, w)| m + w).collect();
    assert_eq!(settled(96_000, &[&music]), 0.72502);
    // Steep music with loud noise in the last eighth of a CD's band: no reason to open.
    let music = falling(n, -80.0, 1500, 1.0);
    let hiss = falling(n, 0.0, 1500, 1.0).into_iter().zip(falling(n, 0.0, 1312, 1312.0 / 1500.0)).map(|(all, low)| all * 1500.0 - low * 1312.0);
    let noisy: Vec<f64> = music.iter().zip(hiss).map(|(m, h)| m + 1e-6 * h).collect();
    assert_eq!(settled(44_100, &[&noisy]), 0.88);
    assert!(settled(44_100, &[&music]) > 0.89);
}

#[test]
fn odd_rates_and_channel_counts_are_no_trouble() {
    let x = noise(5000, 2);
    for (a, b, channels) in [(1, 1, 1), (3, 7, 1), (8000, 11025, 3), (64_000, 64_000, 0), (768_000, 768_000, 2), (48_000, 49_152_000, 1)] {
        let mut r = Follow::new(a, b, channels).unwrap_or_else(|| panic!("{a} -> {b}"));
        let input = vec![&x[..if b > 1_000_000 { 50 } else { 5000 }]; channels];
        let mut out = vec![Vec::new(); channels];
        r.process(&input, &mut out);
        r.process(&[], &mut out);
        r.flush(&mut out);
        assert!(out.iter().all(|y| !y.is_empty() && y.iter().all(|v| v.is_finite())), "{a} -> {b}");
        assert!(out.windows(2).all(|w| w[0] == w[1]));
    }
    for f in &FILTERS {
        for (a, b) in [(1, 1), (1, u32::MAX), (u32::MAX, 1), (u32::MAX, u32::MAX - 1), (44_100, 44_101)] {
            let _ = (f.design(a, b), f.stages(a, b)); // an answer, whatever it is, and no panic
        }
    }
}

#[test]
fn channels_share_one_cut() {
    let (a, b) = (falling(300_000, -20.0, 1500, 0.985), vec![0.0; 300_000]);
    let mut stereo = Follow::new(44_100, 44_100, 2).unwrap();
    let mut out = vec![Vec::new(), Vec::new()];
    stereo.process(&[&b, &a], &mut out);
    assert_eq!(stereo.cut(), 0.93);
    assert!(out[0].iter().all(|&y| y == 0.0) && out[1].iter().any(|&y| y != 0.0));
}

#[test]
fn a_block_of_nothing_but_broken_samples_is_silent() {
    // SOURCE: own | docs/dsp/gauss-notes.md "Extreme inputs": the range of dsp-convolver, so every option treats them alike
    let mut bad = [0.0; 64];
    bad[..6].copy_from_slice(&[f64::MAX, 1e99, -1.1e12, f64::NAN, 1e-101, f64::from_bits(1)]);
    for (a, b) in [(44_100, 48_000), (48_000, 705_600), (96_000, 12_288_000)] {
        assert!(whole(&mut FollowMono(Follow::new(a, b, 1).unwrap()), &bad).iter().all(|&y| y == 0.0), "{a} -> {b}");
    }
    assert!(whole(&mut Polyphase::new(&find("bell-short").unwrap().design(44_100, 88_200).unwrap()), &bad).iter().all(|&y| y == 0.0));
}

#[test]
fn the_tail_fits_the_room_kept_for_it() {
    // SOURCE: own | docs/dsp/gauss-notes.md "Ends and timing". Also filters with fewer taps than output phases.
    for (up, down) in [(1, 1), (1, 7), (7, 1), (16, 1), (3, 2), (2, 3), (160, 147), (147, 160)] {
        for taps in [1, 2, 3, 15, 16, 17, 33, 500] {
            for fed in 0..20 {
                let mut clock = Clock::new(up, down, taps);
                let mut y = Vec::new();
                clock.run(&vec![1.0; fed], &mut y, |_, _, _| 0.0);
                let (made, reach) = (y.len(), if fed == 0 { 0 } else { ((fed - 1) * up + taps - 1) / down + 1 });
                let mut tail = Vec::with_capacity(clock.most_owed());
                let room = tail.capacity();
                clock.finish(&mut tail, |_, _, _| 0.0);
                assert_eq!(tail.len(), reach.saturating_sub(made), "{up}/{down}, {taps} taps, {fed} samples");
                assert_eq!(tail.capacity(), room, "{up}/{down}, {taps} taps, {fed} samples: more room needed");
            }
        }
    }
}
