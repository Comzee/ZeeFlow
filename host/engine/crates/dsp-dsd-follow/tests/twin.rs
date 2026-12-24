// SPDX-License-Identifier: MIT
//! The option whose two loops take turns.
use dsp_api::Modulator;
use dsp_dsd_follow::{Follow, TWIN, Twin, tables};
use dsp_dsd_meter::{Meter, signals::{silence, tone}};

const DSD256: u32 = 11_289_600;

/// 997 Hz at +0.8 dBFS.
fn music(n: usize) -> Vec<f64> { (0..n).map(|k| 1.1 * (std::f64::consts::TAU * 997.0 / DSD256 as f64 * k as f64).sin()).collect() }
fn bit(bytes: &[u8], k: usize) -> bool { bytes[k / 8] >> (7 - k % 8) & 1 == 1 }

/// Even and odd bits are those of two loops that got every second sample, `delay` later; whatever the block sizes, and again after a reset.
#[test]
fn two_loops_take_turns() {
    let (t, input) = (tables(TWIN, DSD256).unwrap(), music(1 << 14));
    let mut twin = Twin::new(t.clone(), 5);
    let mut whole = vec![0; input.len() / 8];
    twin.process(&input, &mut whole);
    for (half, seed) in [(0, 5), (1, !5)] {
        let own: Vec<f64> = input.iter().skip(half).step_by(2).copied().collect();
        let mut bits = vec![0; own.len() / 8];
        Follow::new(t.clone(), seed).process(&own, &mut bits);
        assert!((0..own.len() - twin.delay() / 2).all(|k| bit(&whole, 2 * k + half + twin.delay()) == bit(&bits, k)));
    }
    twin.process(&input[..24], &mut [0; 3]); // stops in the middle of a frame
    twin.reset();
    let (mut parts, mut at, mut size) = (vec![0; whole.len()], 0, 8);
    while at < input.len() { let end = (at + size).min(input.len()); twin.process(&input[at..end], &mut parts[at / 8..end / 8]); at = end; size = size * 5 % 1024 / 8 * 8 + 8; }
    assert!(whole == parts);
}

/// The figures of the page, with 2 dB of room, and half a change per bit in silence.
#[test]
fn quiet_with_few_changes() {
    // SOURCE: own | docs/dsp/dsd-follow.md, tables
    for (multiple, idle, loud) in [(1, -165.2, -157.8), (2, -170.2, -163.6)] {
        let (t, m) = (tables(TWIN, multiple * DSD256).unwrap(), Meter::new(multiple * DSD256));
        let make = || Box::new(Twin::new(t.clone(), 1)) as Box<dyn Modulator>;
        let (a, b) = (m.run(&make, &silence(), 32), m.run(&make, &tone(997.0, -1.0), 32));
        let changes = a.edges();
        let (a, b) = (m.error(&a).audio(&[]), m.error(&b).audio(&[997.0]));
        assert!(a < idle + 2.0 && b < loud + 2.0 && (changes - 0.5).abs() < 0.01, "x {multiple}: {a:.1} {b:.1}, {changes:.3} changes");
    }
}
