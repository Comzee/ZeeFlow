// SPDX-License-Identifier: MIT
use dsp_api::{Registry, Resampler};

fn filters() -> Registry {
    let mut r = Registry::new();
    dsp_taper::register(&mut r);
    r
}

fn run(channel: &mut dyn Resampler, samples: &[f64], block: usize) -> Vec<f64> {
    let mut y = Vec::new();
    for x in samples.chunks(block) {
        let room = channel.max_output(x.len());
        let before = y.len();
        y.reserve(room);
        channel.process(x, &mut y);
        assert!(y.len() <= before + room);
    }
    channel.flush(&mut y);
    y
}

#[test]
fn broken_samples_are_silence() {
    let r = filters();
    for (name, source) in [("taper-20", 44_100), ("taper-hires", 88_200), ("taper-hires", 192_000)] {
        let rate = 705_600;
        let mut pair = r.filter(name).unwrap()(source, rate, 2).unwrap();
        let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 1e9, -1e9];
        let silence = bad.repeat(3000);
        let mut x = [1., 1., -1., -1.].repeat(7000);
        x.extend_from_slice(&silence);
        let y = run(&mut *pair[0], &x, 47);
        let right = run(&mut *pair[1], &bad.repeat(x.len()/7), 4096);
        assert!(right.iter().all(|&v| v == 0.));
        assert!(y.iter().all(|v| v.abs() < 3.));
        assert!(y.iter().any(|v| v.abs() > 1.1));
        assert!(y[y.len()-1024..].iter().all(|v| v.abs() < 1e-13));

        pair[0].process(&x[..8000], &mut Vec::new());
        pair[0].reset();
        assert!(run(&mut *pair[0], &silence, 13).iter().all(|&v| v == 0.));
    }
}

#[test]
fn arbitrary_blocks_tracks_and_reset_are_sample_identical() {
    let r = filters();
    for (source, output) in [
        (44_100, 705_600), (48_000, 768_000), (44_100, 768_000), (48_000, 705_600),
        (44_100, 48_000), (88_200, 768_000), (96_000, 705_600), (176_400, 352_800),
        (192_000, 768_000), (192_000, 44_100), (96_000, 96_000)
    ] {
        let name = if source <= 48_000 { "taper-20" } else { "taper-hires" };
        let mut pair = r.filter(name).unwrap()(source, output, 2).unwrap();
        assert_eq!(pair[0].delay(), 0.);
        for n in [0, 1, 103, 8221] {
            let mut input: Vec<_> = (0..n).map(|i| (i as f64 * 0.37).cos()).collect();
            // Gapless join. An empty call or a pause in feeding changes nothing.
            if n > 200 {
                input[n/2..].fill(-0.5);
            }
            let whole = run(&mut *pair[0], &input, n+1);
            assert_eq!(whole.len(), (n * output as usize).div_ceil(source as usize));
            assert_eq!(run(&mut *pair[1], &input, 137), whole);
            pair[0].process(&input, &mut Vec::new());
            pair[0].reset();
            pair[0].process(&[], &mut Vec::new());
            assert_eq!(run(&mut *pair[0], &input, 1), whole);
        }
    }
}

#[test]
fn bad_setups_are_refused() {
    let r = filters();
    for name in ["taper-20", "taper-hires"] {
        let make = r.filter(name).unwrap();
        let source = if name == "taper-20" { 44_100 } else { 96_000 };
        for bad in [0, 1, u32::MAX] {
            assert!(make(source, bad, 1).is_none());
            assert!(make(bad, 705_600, 1).is_none());
        }
        assert!(make(source, 705_600, 0).is_none());
        assert!(make(source, 705_600, usize::MAX).is_none());
    }
}
