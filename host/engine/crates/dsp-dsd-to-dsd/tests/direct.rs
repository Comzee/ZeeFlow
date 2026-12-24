// SPDX-License-Identifier: MIT
//! The original bits, and the joins around them.
mod common;
use common::*;
use dsp_dsd_to_dsd::{BitDelay, DirectPath, SILENCE, delay::{Delay, SPEED_OF_SOUND}, direct::Playing};

fn path(hz: u32, name: &str) -> DirectPath {
    let (m, late) = modulator(name, hz, 77);
    DirectPath::new(hz, m, late).unwrap()
}

/// Plays a whole track in blocks and lets it end.
fn play(p: &mut DirectPath, track: &[u8], block: usize) -> Vec<u8> {
    let mut out = track.to_vec();
    let split = track.len() - p.notice();
    p.play();
    out[..split].chunks_mut(block).for_each(|b| p.process(b));
    assert_eq!(p.playing(), Playing::Original);
    p.stop_after(track.len() - split);
    out[split..].chunks_mut(block).for_each(|b| p.process(b));
    while !p.silent() {
        let mut one = [0xff];
        p.process(&mut one);
        out.push(one[0]);
    }
    assert_eq!(p.copy_overloads(), 0);
    out
}

#[test]
fn every_bit_between_the_joins_is_the_original() {
    for (hz, source, copy) in [(DSD64, "five-single", "seven-pair"), (DSD64, "seven-strong", "seven-roomy"), (DSD64, "seven-pair", "seven-follow"), (4 * DSD64, "seven-pair", "five-single"), (3_072_000, "seven-single", "seven-single")] {
        let track = recording(source, hz, hz as usize / 32, sine(1234.0, 0.9));
        let mut p = path(hz, copy);
        let late = p.latency();
        let out = play(&mut p, &track, 4096);
        let edge = (hz as f64 * 0.080 / 8.0) as usize;
        assert!(track[edge..track.len() - edge] == out[late + edge..][..track.len() - 2 * edge], "{hz} {source}");
        assert!(out[..16].iter().all(|b| *b == SILENCE));
        assert!(track[..100] != out[late..late + 100], "the first bytes must be faded in");
    }
}

/// Two loud tracks that have nothing to do with each other, one after the other, against the ideal: both with their fades and nothing else.
#[test]
fn joins_are_quiet() {
    let n = DSD64 as usize / 40;
    let tracks = [(700.0, 0.9, "five-single"), (2900.0, 0.85, "seven-pair")];
    for copy in ["seven-pair", "seven-single", "seven-follow"] {
        let mut p = path(DSD64, copy);
        let late = 8 * p.latency();
        let (mut out, mut starts) = (vec![], vec![]);
        for (hz, level, source) in tracks {
            starts.push(8 * out.len() + late);
            out.extend(play(&mut p, &recording(source, DSD64, n, sine(hz, level)), 1000));
        }
        let mut x = samples(&out);
        let fade = 0.005 * DSD64 as f64;
        let smooth = |t: f64| { let u = (t / fade).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) };
        for (start, (hz, level, _)) in starts.iter().zip(tracks) {
            for (i, y) in x[*start..].iter_mut().take(8 * n).enumerate() {
                *y -= HALF * sine(hz, level)(i as f64 / DSD64 as f64) * smooth(i as f64 + 1.0) * smooth((8 * n - i) as f64 - 1.0);
            }
        }
        let (worst, at) = loudest_heard(&x, DSD64);
        assert!(db(worst / HALF) < -72.0, "{copy}: {} dB at {}", db(worst / HALF), at);
    }
}

#[test]
fn pause_and_play_at_any_moment() {
    let track = recording("seven-pair", DSD64, 600_000, sine(440.0, 0.8));
    let mut p = path(DSD64, "seven-single");
    let (mut at, mut random) = (0, 21u64);
    for k in 0..60 {
        random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        if k % 2 == 0 { p.play() } else { p.pause() }
        let mut block = track[at..(at + (random >> 40) as usize % 20_000).min(track.len())].to_vec();
        at = (at + block.len()) % (track.len() - 20_000);
        p.process(&mut block);
    }
    p.pause();
    let mut block = track[..40_000].to_vec();
    p.process(&mut block);
    assert!(p.silent());
    assert!(block[39_000..].iter().all(|b| *b == SILENCE));
    // a pause straight after play: nothing of the music may escape
    p.play();
    p.pause();
    let mut block = track[..5000].to_vec();
    p.process(&mut block);
    assert!(block.iter().all(|b| *b == SILENCE));
}

#[test]
fn block_sizes_and_reset_change_nothing() {
    let track = recording("seven-pair", DSD64, 60_000, sine(3000.0, 0.9));
    let whole = play(&mut path(DSD64, "seven-pair"), &track, track.len());
    let mut p = path(DSD64, "seven-pair");
    play(&mut p, &track[..50_000], 777);
    p.reset();
    assert!(whole == play(&mut p, &track, 13));
}

#[test]
fn delay_moves_every_bit_and_nothing_else() {
    let track = recording("seven-single", DSD64, 4000, sine(1000.0, 0.9));
    let bit = |bytes: &[u8], i: usize| bytes[i / 8] >> (7 - i % 8) & 1;
    for late in [0, 1, 7, 8, 13, 1001] {
        let mut out = track.clone();
        let mut d = BitDelay::new(late);
        out.chunks_mut(97).for_each(|b| d.process(b));
        assert!((late..32_000).all(|i| bit(&out, i) == bit(&track, i - late)), "{late}");
        assert!((0..late).all(|i| bit(&out, i) == bit(&[SILENCE], (i + 8 - late % 8) % 8)), "{late}");
    }
    assert_eq!(Delay::Metres { distance: 1.0, velocity: SPEED_OF_SOUND }.samples(DSD64), 8206);
    assert_eq!(Delay::Seconds(0.001).samples(DSD64), 2822);
    assert_eq!(Delay::Seconds(f64::NAN).samples(DSD64), 0);
}
