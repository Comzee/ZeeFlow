// SPDX-License-Identifier: MIT
//! How to stop a modulator without a click.
//!
//! A 1-bit stream is the music plus loud noise, and the noise stays above the music only as long as it runs on. Cut it off, and what is
//! missing from there on is heard as a click. At low frequencies its size is given by `s1`, the sum of all noise so far, counted from
//! its own mean; the next term is `s2`, the sum of `s1`, which counts for less, by the edge of hearing in radians per sample.
//!
//! Waiting for a byte at which `s1` is nought does not work in silence. There the noise is the bits, all +1 or -1, and eight of them
//! always add up to an even number: at the end of every byte `s1` is one and the same fraction plus an even number, and the fraction
//! was left behind by the music. So [`end`] first reads the fraction off the stream, then plays a slow swell (at most -76 dBFS at DSD64) whose sum
//! takes it away, and then ends at the byte where both sums are nought or nearly so.
// SOURCE: public | the problem, and waiting for a better moment: J. Reiss, M. Sandler, "Digital audio effects applied directly on a DSD bitstream", DAFx 2004, section 3.6
// SOURCE: public | the sum of the bits is even whatever is decided: docs/research/dsp/10-numerics-realtime-implementation/parallel-modulators.md section 4
// SOURCE: own | the swell, and the two sums as the measure: docs/dsp/chain-changes.md "The end of a DSD stream", examples/clicks.rs

use dsp_api::Modulator;

/// Silence in DSD. Of all bytes only this one and its inverse have as many ones as zeros and also balanced first and second
/// moments, so it can begin and end anywhere with the least disturbance.
pub const SILENCE_BYTE: u8 = 0x69;

/// Samples made in one go.
const PIECE: usize = 1024;
/// Bits a modulator may look ahead: what goes in comes out up to this much later.
const LOOK_AHEAD: usize = 2048;
const EDGE_HZ: f64 = 20_000.0;

/// Bytes [`end`] wants per channel: 12 ms, and twice the time a modulator may look ahead.
pub fn end_bytes(rate_hz: u32) -> usize {
    (rate_hz as usize * 12 / 1000 + 3 * LOOK_AHEAD) / 8
}

/// Ends the stream of a modulator into which music and then at least [`LOOK_AHEAD`] bits of silence have gone; all of the music is out.
/// Fills `output`, best [`end_bytes`] long: first bits of the modulator, then the silence pattern. Returns how many bytes are the
/// modulator's. Nothing is allocated. The modulator is then as new.
pub fn end(modulator: &mut dyn Modulator, rate_hz: u32, output: &mut [u8]) -> usize {
    let guard = LOOK_AHEAD / 8;
    // A sixth to read the fraction, two thirds for the swell, the look-ahead, a sixth to choose the byte.
    let free = output.len().saturating_sub(guard);
    let (read, swell) = (free / 6, free * 2 / 3);
    let choose = read + swell + guard;
    if read < 16 {
        // No room: cut here, as if there were no better way.
        output.fill(SILENCE_BYTE);
        modulator.reset();
        return 0;
    }
    run(modulator, &mut output[..read], |_| 0.0);
    let at_bytes = sums(&output[..read]).0;
    // The fraction, between -1 and 1. The input counts half: 0 dBFS is 50 % modulation.
    let fraction = -at_bytes - 2.0 * (-at_bytes / 2.0).round();
    let len = (swell * 8) as f64;
    let height = 2.0 * fraction / len;
    // sum over n of (1 - cos(2 pi (n + 1/2) / len)) = len
    run(modulator, &mut output[read..choose], |n| if n < swell * 8 { height * (1.0 - (std::f64::consts::TAU * (n as f64 + 0.5) / len).cos()) } else { 0.0 });
    run(modulator, &mut output[choose..], |_| 0.0);
    let best = choose + quietest(&output[choose..], rate_hz);
    output[best..].fill(SILENCE_BYTE);
    modulator.reset();
    best
}

fn run(modulator: &mut dyn Modulator, output: &mut [u8], input: impl Fn(usize) -> f64) {
    let mut x = [0.0; PIECE];
    for (k, piece) in output.chunks_mut(PIECE / 8).enumerate() {
        let x = &mut x[..piece.len() * 8];
        x.iter_mut().enumerate().for_each(|(i, x)| *x = input(k * PIECE + i));
        modulator.process(x, piece);
    }
}

/// Over a stretch in which the music is silent: the mean of `s1`, counted from the start of the stretch, and the mean of `s2` made
/// from `s1` less its mean, at the ends of bytes. The value at the start is nought, so `s1` there is minus the mean.
fn sums(bytes: &[u8]) -> (f64, f64) {
    let n = bytes.len().max(1) as f64;
    let mut total = 0.0;
    walk(bytes, 0.0, |_, _, all_s1| total += all_s1);
    let mean = total / (8.0 * n);
    let mut second = 0.0;
    walk(bytes, mean, |_, s2, _| second += s2);
    (mean, second / n)
}

/// Goes through the bits: for every byte `s1` and `s2` behind its last bit, and the sum of `s1` over its bits.
fn walk(bytes: &[u8], mean: f64, mut each: impl FnMut(f64, f64, f64)) {
    let (mut s1, mut s2) = (-mean, 0.0);
    for b in bytes {
        let before = s2;
        for i in (0..8).rev() {
            s1 += if b >> i & 1 == 1 { 1.0 } else { -1.0 };
            s2 += s1;
        }
        each(s1, s2, s2 - before);
    }
}

/// How many of these bytes to keep.
fn quietest(bytes: &[u8], rate_hz: u32) -> usize {
    let edge = std::f64::consts::TAU * EDGE_HZ / rate_hz as f64;
    let (mean, second) = sums(bytes);
    let (mut best, mut least, mut i) = (0, f64::INFINITY, 0);
    walk(bytes, mean, |s1, s2, _| {
        i += 1;
        let cost = s1 * s1 + (edge * (s2 - second)).powi(2);
        if cost < least {
            (best, least) = (i, cost);
        }
    });
    best
}
