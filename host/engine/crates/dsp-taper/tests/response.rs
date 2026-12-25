// SPDX-License-Identifier: MIT
use dsp_api::{FirDesign, Phase, Registry};
use dsp_fir_tools::{exact::sum, measure::{gain, spectrum}};
use dsp_taper::Taper;

#[test]
fn scan_edges_passband_stopband_and_sides_of_the_click() {
    for (source, output, before, after) in [
        (44_100, 705_600, 2.04, 2.07), (48_000, 768_000, 1.13, 1.13),
        (88_200, 705_600, 0.25, 0.25), (96_000, 768_000, 0.23, 0.23),
        (176_400, 705_600, 0.085, 0.085), (192_000, 768_000, 0.08, 0.08),
        (44_100, 88_200, 2.04, 2.07), (96_000, 192_000, 0.23, 0.23),
    ] {
        let design = if source <= 48_000 { Taper::Cd } else { Taper::Hires };
        let fir = design.design(source, output).unwrap();
        assert_eq!(fir.phase, Phase::Intermediate);
        let n = (8 * fir.taps.len()).next_power_of_two().max(65536);
        let response = spectrum(&fir, n);
        for (i, &db) in response.iter().enumerate() {
            let f = i as f64 * output as f64 / n as f64;
            assert!(db <= 0.001, "{source} {f}: {db}");
            if f <= 20_000. {
                assert!(db.abs() < 1e-8, "{source} {f}: {db}");
            }
            if f >= source as f64 / 2. {
                assert!(db < -240., "{source} {f}: {db}");
            }
        }
        // Additional direct sums, including grid endpoints and bass.
        let level = |hz| gain(&fir, hz, output as f64);
        for f in [0., 3.7, 29., 109.4, 281.35, 997., 15_811.51, 19_999.83, 20_000.] {
            assert!((level(f)-1.).abs() < 1e-10);
        }
        for f in [source as f64/2., source as f64-20_000., output as f64/2.] {
            assert!(level(f) < 1e-12);
        }
        let peak = fir.taps[fir.centre as usize];
        for (i, v) in fir.taps.iter().enumerate() {
            let ms = 1000.*(i as f64-fir.centre)/output as f64;
            if ms < -before || ms > after {
                assert!(v.abs() < 1e-5*peak, "{source} at {ms} ms, {v}");
            }
        }
    }
}

#[test]
fn registered_convolution_agrees_with_the_definition_at_both_ends() {
    let mut r = Registry::new();
    dsp_taper::register(&mut r);
    for (source, up, design) in [(44_100, 16, Taper::Cd), (96_000, 8, Taper::Hires)] {
        let fir = design.design(source, source*up).unwrap();
        let mut c = r.filter(design.name()).unwrap()(source, source*up, 1).unwrap().remove(0);
        let x: Vec<_> = (0..5001).map(|i| (1.4543*i as f64).cos()).collect();
        let mut y = vec![];
        c.process(&x, &mut y);
        c.flush(&mut y);
        for m in (0..y.len()).step_by(337).chain([y.len()-1]) {
            let t = m + fir.centre as usize;
            let terms = x.iter().enumerate().filter_map(|(i, &v)| {
                fir.taps.get(t.checked_sub(i*up as usize)?).map(|&h| h*v)
            });
            assert!((y[m]-sum(terms)).abs() < 1e-13);
        }
    }
}

#[test]
fn tones_keep_phase_and_gain_through_the_bridge() {
    use std::f64::consts::TAU;
    let mut r = Registry::new();
    dsp_taper::register(&mut r);
    for (source, output) in [(44_100, 768_000), (48_000, 705_600), (88_200, 768_000),
                              (192_000, 705_600), (192_000, 44_100)] {
        let name = if source <= 48_000 { "taper-20" } else { "taper-hires" };
        let mut c = r.filter(name).unwrap()(source, output, 1).unwrap().remove(0);
        let sample = |i: u32, rate: u32| {
            [113u64, 9871, 19_963, 20_000].into_iter()
                .map(|f| 0.25*(TAU*((i as u64*f) % rate as u64) as f64/rate as f64).cos()).sum::<f64>()
        };
        let x: Vec<_> = (0..source/5).map(|i| sample(i, source)).collect();
        let mut y = Vec::new();
        for block in x.chunks(277) {
            c.process(block, &mut y);
        }
        c.flush(&mut y);
        for i in output/16..output/8 {
            let error = y[i as usize]-sample(i, output);
            assert!(error.abs() < 5e-11, "{source} -> {output} at {i}: {error:e}");
        }
    }
}
