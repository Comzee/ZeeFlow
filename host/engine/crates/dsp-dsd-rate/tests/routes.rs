// SPDX-License-Identifier: MIT
//! The steps against their promises: from their taps, and running behind a filter.

use dsp_api::{Fir, FirDesign, Resampler};
use dsp_basic::kaiser::KAISER;
use dsp_convolver::{Options, Plan};
use dsp_dsd_rate::{Method, filter, intermediate_rate, options, steps};
use std::f64::consts::TAU;
use std::sync::Arc;

const SOURCES: [u32; 10] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000];
const METHODS: [Method; 2] = [Method::SpreadComb, Method::Polynomial];

fn dsd_rates() -> impl Iterator<Item = u32> {
    [2_822_400u32, 3_072_000].into_iter().flat_map(|base| (0..6).map(move |k| base << k))
}

fn db(x: f64) -> f64 {
    20.0 * x.abs().max(1e-30).log10()
}

#[test]
fn every_source_reaches_every_dsd_rate() {
    for source in SOURCES {
        let from = intermediate_rate(source).unwrap();
        assert!(from >= 705_600 && from >= 4 * source);
        for (method, dsd) in METHODS.into_iter().flat_map(|m| dsd_rates().map(move |d| (m, d))) {
            let chain = steps(method, source, from, dsd).unwrap_or_else(|| panic!("{source} -> {dsd}"));
            assert_eq!(chain.iter().fold(from as u64, |r, s| r * s.up as u64 / s.down as u64), dsd as u64);
        }
        // 16x of any source, the choice of a well-known player, works too
        assert!(steps(Method::SpreadComb, source, 16 * source, 90_316_800).is_some());
    }
}

#[test]
fn refuses_what_it_cannot_do() {
    for m in METHODS {
        assert!(steps(m, 44_100, 705_600, 11_000_000).is_none(), "not a DSD rate");
        assert!(steps(m, 192_000, 384_000, 12_288_000).is_none(), "only twice the source");
        assert!(steps(m, 44_100, 5_644_800, 2_822_400).is_none(), "downwards");
        assert!(steps(m, 44_100, 0, 2_822_400).is_none() && steps(m, 0, 705_600, 2_822_400).is_none());
        assert!(steps(m, 44_100, 705_601, 2_822_400).is_none(), "no simple ratio");
    }
    assert!(intermediate_rate(0).is_none() && intermediate_rate(u32::MAX).is_none());
}

/// Zero-phase gain at `k + f` input rates. The whole part of the phase is counted in whole numbers, so that rounding stays
/// far below the figures to be checked.
fn gain(fir: &Fir, k: usize, f: f64) -> f64 {
    let (taps, up) = (&fir.taps, fir.up);
    let turn = |n: usize| {
        let twice = 2 * n as i64 - (2.0 * fir.centre) as i64;
        let period = 2 * up as i64;
        (k as i64 * twice).rem_euclid(period) as f64 / period as f64 + f * twice as f64 / period as f64
    };
    (0..taps.len()).map(|n| taps[n] * (TAU * turn(n)).cos()).sum::<f64>() / up as f64
}

/// Images and flatness of every design, from the taps themselves.
#[test]
fn images_and_flatness() {
    for (method, source) in METHODS.into_iter().flat_map(|m| SOURCES.map(|s| (m, s))) {
        let from = intermediate_rate(source).unwrap();
        for dsd in dsd_rates().filter(|&d| d != from) {
            let chain = steps(method, source, from, dsd).unwrap();
            for i in 0..=4 {
                let hz = source as f64 / 2.0 * i as f64 / 4.0;
                let (mut whole, mut rate) = (1.0, from as f64);
                for s in &chain {
                    let f = hz / rate;
                    let music = gain(s, 0, f);
                    whole *= music;
                    for k in [1, 2, s.up as usize / 2].into_iter().filter(|&k| k > 0 && k <= s.up as usize / 2) {
                        for f in [-f, f] {
                            let image = db(gain(s, k, f) / music);
                            assert!(image < -295.0, "{method:?} {source} -> {dsd}: image {image:.1} dB at {k} x input rate, {hz} Hz");
                        }
                    }
                    rate *= s.up as f64 / s.down as f64;
                }
                assert!(db(whole).abs() < 1.1e-10, "{method:?} {source} -> {dsd}: {:e} dB at {hz} Hz", db(whole));
            }
        }
    }
}

/// The whole way behind a real filter: a tone comes out as the same tone, at the right place, to the last sample.
#[test]
fn a_tone_goes_the_whole_way() {
    let frames = 12_000usize;
    for method in METHODS {
        let make = filter(Arc::new(KAISER), method, Options::default());
        for (source, output, hz) in [(44_100u32, 11_289_600u32, 9_000.0), (44_100, 12_288_000, 15_000.0), (48_000, 2_822_400, 1_000.0), (192_000, 24_576_000, 40_000.0), (44_100, 176_400, 10_000.0)] {
            let mut up = make(source, output, 1).unwrap().remove(0);
            let x: Vec<f64> = (0..frames).map(|n| (TAU * (hz * n as f64 / source as f64).fract()).sin()).collect();
            // a filter with an even number of taps leaves half an output sample; it is reported
            let late = up.delay();
            assert!(late.abs() <= 0.5);
            let mut y = Vec::new();
            up.process(&x, &mut y);
            up.flush(&mut y);
            assert_eq!(y.len() as u64, (frames as u64 * output as u64).div_ceil(source as u64));
            let middle = y.len() / 3..2 * y.len() / 3;
            // what the chosen filter does to the level is its own business
            // SOURCE: own | docs/dsp/dsd-oversampling-notes.md "Choosing the rate"
            let chosen = KAISER.design(source, if output < 2_000_000 { output } else { dsp_dsd_rate::first_rate(source, output).unwrap() }).unwrap();
            let level = gain(&chosen, 0, hz / source as f64);
            let error = middle.map(|m| (y[m] - level * (TAU * (hz * (m as f64 - late) / output as f64).fract()).sin()).abs()).fold(0.0, f64::max);
            // the images this small filter leaves are the only thing there is
            assert!(db(error) < -110.0, "{method:?} {source} -> {output}: {:.1} dB", db(error));
        }
        assert!(make(48_000, 44_100, 1).is_none(), "the filter only goes up");
    }
}

/// Peaks grow only as a band-limited signal's true peaks do.
#[test]
fn hardly_any_overshoot() {
    let x: Vec<f64> = (0..4000).map(|n| (n as f64 * 0.19).sin().signum()).collect();
    for (method, source, most) in [(Method::SpreadComb, 44_100, 1.19), (Method::SpreadComb, 192_000, 1.32), (Method::Polynomial, 44_100, 1.35), (Method::Polynomial, 192_000, 1.45)] {
        let chain = steps(method, source, intermediate_rate(source).unwrap(), 22_579_200).unwrap();
        let mut channel = Plan::new(&chain.iter().collect::<Vec<_>>(), &Options::default()).unwrap().channel();
        let mut y = Vec::new();
        channel.process(&x, &mut y);
        let peak = y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        println!("{method:?} {source}: {peak:.3}");
        assert!(peak < most, "{method:?} {source}: {peak}");
    }
}

/// The comb's tables are part of its promise: the same bits on every machine. If a design change is meant, renew the numbers.
#[test]
fn tables_are_the_same_bits_everywhere() {
    // SOURCE: common | FNV-1a hash, 64 bits
    let hash = |(source, from, dsd)| {
        let chain = steps(Method::SpreadComb, source, from, dsd).unwrap();
        let bits = chain.iter().flat_map(|s| &s.taps).flat_map(|t| t.to_bits().to_le_bytes());
        bits.fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
    };
    let got = [(44_100, 705_600, 11_289_600), (48_000, 768_000, 2_822_400), (44_100, 705_600, 24_576_000), (192_000, 768_000, 5_644_800)].map(hash);
    assert_eq!(got, HASHES, "{got:#x?}");
}

const HASHES: [u64; 4] = [0xdc034c4e15e28607, 0xea55bb33913e304e, 0x8403a22ba6786f75, 0xb709de2eb3049ef3];

#[test]
fn the_options_are_all_methods_and_offer_what_they_make() {
    let all = options();
    assert_eq!(all.each_ref().map(|o| o.1), METHODS);
    assert_eq!(all.iter().filter(|o| o.2.recommended).count(), 1);
    for (name, method, about) in all {
        let offers = about.offers.unwrap();
        for (source, dsd) in SOURCES.into_iter().flat_map(|s| dsd_rates().chain([705_600]).map(move |d| (s, d))) {
            let made = steps(method, source, intermediate_rate(source).unwrap(), dsd).is_some();
            assert_eq!(offers(source, dsd), made, "{name}: {source} to {dsd}");
        }
    }
}

/// A 352.8 kHz source that the chain only takes to 705.6 kHz: clean to 88 kHz, and what the noise above leaves is known.
#[test]
fn double_rate_only() {
    let (from, dsd) = (705_600, 11_289_600);
    for (method, at_120k, at_176k) in [(Method::SpreadComb, -220.0, -145.0), (Method::Polynomial, -250.0, -140.0)] {
        assert!(steps(method, 352_800, from, dsd).is_none());
        let chain = steps(method, 352_800u32.min(from / 4), from, dsd).unwrap();
        for (hz, most) in [(20_000.0, -295.0), (88_000.0, -295.0), (120_000.0, at_120k), (176_000.0, at_176k)] {
            let f = hz / from as f64;
            let whole = |k: usize, f: f64| chain.iter().map(|s| gain(s, if s.up == 1 { 0 } else { k }, f)).product::<f64>();
            println!("{method:?} {hz}: kept {:.4} dB, image {:.0} dB", db(whole(0, f)), db(whole(1, -f)));
            assert!(db(whole(1, -f)) < most, "{method:?} {hz}");
        }
    }
}

// SOURCE: own | docs/dsp/dsd-oversampling-notes.md "Unusual ratios" and "Choosing the rate"
#[test]
fn large_prime_ratios_and_short_first_stages() {
    use dsp_dsd_rate::first_rate;
    assert_eq!(first_rate(192_000, 12_288_000), Some(3_072_000));
    assert_eq!(first_rate(192_000, 2_822_400), Some(1_536_000));
    assert_eq!(first_rate(768_000, 2_822_400), Some(3_072_000));
    assert_eq!(first_rate(u32::MAX, 2_822_400), None);
    assert_eq!(first_rate(0, 2_822_400), None);
    for method in METHODS {
        for source in [8_000, 44_099, 48_001, 191_999] {
            let target = 12_288_000;
            let from = first_rate(source, target).unwrap();
            let chain = steps(method, source, from, target).unwrap();
            let plan = Plan::new(&chain.iter().collect::<Vec<_>>(), &Options::default()).unwrap();
            let mut channel = plan.channel();
            let mut y = Vec::new();
            let f = 0.45 * source as f64;
            let x: Vec<_> = (0..4096).map(|i| (TAU * f * i as f64 / from as f64).sin()).collect();
            for s in &x { channel.process(std::slice::from_ref(s), &mut y); }
            channel.flush(&mut y);
            assert_eq!(y.len(), (x.len() * target as usize).div_ceil(from as usize));
            for i in y.len()/4..y.len()*3/4 {
                let ideal = (TAU * f * (i as f64 - channel.delay()) / target as f64).sin();
                assert!((y[i] - ideal).abs() < 3e-11, "{source} at {i}");
            }
        }
    }
}

// SOURCE: own | docs/dsp/dsd-oversampling-notes.md "Choosing the rate"
#[test]
fn high_rate_pcm_also_reaches_dsd64() {
    for source in [1_411_200, 1_536_000] {
        for method in METHODS {
            let make = filter(Arc::new(KAISER), method, Options::default());
            for dsd in dsd_rates() {
                let mut c = make(source, dsd, 1).unwrap().remove(0);
                let mut y = Vec::new();
                c.process(&[1.0; 2048], &mut y);
                c.flush(&mut y);
                assert_eq!(y.len() as u64, (2048 * dsd as u64).div_ceil(source as u64));
                assert!(y[y.len()/4..3*y.len()/4].iter().all(|x| (x-1.0).abs() < 1e-6));
            }
        }
    }
}

// SOURCE: own | docs/dsp/dsd-oversampling-notes.md "Choosing the rate"
#[test]
fn a_filter_with_a_lower_limit_can_still_be_used() {
    struct Limited;
    impl FirDesign for Limited {
        fn name(&self) -> &'static str { "limited" }
        fn design(&self, source: u32, target: u32) -> Option<Fir> {
            if target == 4 * source { KAISER.design(source, target) } else { None }
        }
    }
    for method in METHODS {
        let make = filter(Arc::new(Limited), method, Options::default());
        let mut up = make(192_000, 12_288_000, 1).unwrap().remove(0);
        let mut y = Vec::new();
        up.process(&[1.0; 1024], &mut y);
        up.flush(&mut y);
        assert_eq!(y.len(), 1024 * 64);
        assert!((y[y.len() / 2] - 1.0).abs() < 1e-6);
    }
}
