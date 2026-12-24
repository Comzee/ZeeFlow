// SPDX-License-Identifier: MIT
use dsp_api::{Registry, Resampler, registry::Convolver};
use dsp_interpolate::{ClockFollower, FreeRatio, FREE_RATIOS};
use std::f64::consts::{TAU, PI};
use std::sync::Arc;

fn registry() -> Registry {
    let mut r = Registry::new();
    dsp_interpolate::register(&mut r, &(Arc::new(dsp_convolver::resamplers) as Convolver));
    r
}

fn run(c: &mut dyn Resampler, x: &[f64], piece: usize) -> Vec<f64> {
    let mut y = Vec::new();
    for a in x.chunks(piece) {
        let n = y.len();
        c.process(a, &mut y);
        assert!(y.len() - n <= c.max_output(a.len()));
    }
    c.flush(&mut y);
    y
}

// SOURCE: own | interpolate-notes.md "Periodic interpolation". Test independent closed-form evaluation at both edges of every block.
#[test]
fn trigonometric_series_has_the_right_position_and_gain() {
    let b = 4096;
    for (name, hop) in [("periodic-16k", b), ("periodic-light", 2*b)] {
        for r in [2, 16, 32] {
            let mut c = registry().filter(name).unwrap()(44100, 44100*r as u32, 1).unwrap().pop().unwrap();
            let mut x = vec![0.; b*8+7];
            let pos = 3*b+313;
            x[pos] = 0.5;
            let y = run(&mut *c, &x, 71);
            assert_eq!(y.len(), x.len()*r);
            assert_eq!(y, run(&mut *c, &x, 1));
            let n = (4*b) as f64;
            let weight = |centre: i64| {
                let d = (centre - pos as i64).unsigned_abs() as f64 / b as f64;
                (PI/2.0 * (d-1.0).clamp(0.,1.)).cos().powi(2)
            };
            for j in (0..y.len()).step_by(67).chain([pos*r, pos*r+1, b*r-1, b*r, 3*b*r, 5*b*r-1]) {
                let start = (j / r / hop * hop) as i64;
                let w = if hop == b { (weight(start)+weight(start+b as i64))/2.0 } else { weight(start+b as i64) };
                if w < 1e-20 { assert!(y[j].abs()<1e-12); continue; }
                let t = j as f64 / r as f64 - pos as f64;
                let h = if t == 0.0 { 1.0 + 1.0/n } else { ((PI*t).sin()/(PI*t/n).tan() + (PI*t).cos()) / n };
                assert!((y[j]-0.5*w*h).abs()<1e-10, "{name} x{r} {j}: {} vs {}",y[j],0.5*w*h);
            }
        }
    }
}

/// At 16,384 times the rate its blocks are 1,024 source samples long, so the whole answer to a click can be compared.
#[test]
fn the_16_million_one_follows_the_same_series_and_has_its_own_register() {
    assert!(registry().filter("periodic-16m").is_err(), "it has nothing up to 768 kHz, so it is not in the common list");
    let mut own = Registry::new();
    dsp_interpolate::register_high_rate(&mut own);
    let make = own.filter("periodic-16m").unwrap();
    assert!(make(44100, 44100 * 32, 1).is_none());
    let (b, r) = (256usize, 1usize << 14);
    let mut c = make(1000, 1000 * r as u32, 1).unwrap().pop().unwrap();
    let mut x = vec![0.; 6 * b];
    let pos = 3 * b + 13;
    x[pos] = 0.5;
    let y = run(&mut *c, &x, 1024);
    assert_eq!(y.len(), x.len() * r);
    let n = (4 * b) as f64;
    let weight = |centre: i64| {
        let d = (centre - pos as i64).unsigned_abs() as f64 / b as f64;
        (PI / 2.0 * (d - 1.0).clamp(0., 1.)).cos().powi(2)
    };
    for j in (0..y.len()).step_by(4099).chain([pos * r, pos * r + 1, 3 * b * r - 1, 3 * b * r, 4 * b * r]) {
        let start = (j / r / b * b) as i64;
        let w = (weight(start) + weight(start + b as i64)) / 2.0;
        let t = j as f64 / r as f64 - pos as f64;
        let h = if t == 0.0 { 1.0 + 1.0 / n } else { ((PI * t).sin() / (PI * t / n).tan() + (PI * t).cos()) / n };
        assert!((y[j] - 0.5 * w * h).abs() < 1e-9, "{j}: {} vs {}", y[j], 0.5 * w * h);
    }
}

// SOURCE: own | interpolate-notes.md "A shorter edge". Limits from the measured transition and images.
#[test]
fn short_tracks_the_published_band_edge() {
    for r in [8,16] {
        let mut f = FreeRatio::short(44100,44100*r).unwrap();
        let mut x = vec![0.; 512];
        x[256]=1.;
        let y = run(&mut f,&x,1);
        let gain = |hz:f64| {
            let centre = 256*r as usize + f.delay() as usize;
            let a = y.iter().enumerate().map(|(i,y)| y*(TAU*(i as f64-centre as f64)*hz/(44100*r) as f64).cos()).sum::<f64>();
            20.*(a.abs()/r as f64).log10()
        };
        assert!((gain(21120.)+0.1).abs()<0.001);
        assert!((gain(21816.)+3.).abs()<0.01);
        assert!((gain(23569.)+100.).abs()<1.);
        assert!(gain(24100.) < -130.);
        // SOURCE: own | design/band.py, design/outer.py. Check the images beyond the first one too.
        if r == 8 {
            assert!(gain(1.4905 * 44100.) < -151.);
            assert!((gain(1.548 * 44100.) + 153.6).abs() < 1.);
        } else {
            assert!((gain(7.522 * 44100.) + 125.1).abs() < 1.);
        }
    }
}

// SOURCE: own | interpolate-notes.md "Clock faults". +5% puts the test tone past the output limit.
#[test]
fn guard_against_clock_crossing_and_missing_telemetry() {
    let mut clock = ClockFollower::new(20.);
    for v in [0.,-1.,f64::NAN,f64::INFINITY] {
        assert_eq!(clock.update(1.,v),0.);
        assert!(ClockFollower::new(v).update(0.,0.25).is_finite());
    }
    assert!(clock.update(0.01,0.02)>0.);
    let x:Vec<_>=(0..6000).map(|i|(TAU*0.49*i as f64).sin()).collect();
    for o in [44100,44101,45100] {
        let mut f=FreeRatio::new(FREE_RATIOS[1],44100,o).unwrap();
        f.set_drift(0.05,0);
        let y=run(&mut f,&x,79);
        assert!(y[1500..4500].iter().all(|v| v.abs()<1e-9));
    }
}

// SOURCE: own | interpolate-notes.md "Close and large ratios". Small prime difference defeats the fixed bridge.
#[test]
fn a_one_hz_change_has_exact_length_and_timing() {
    for (s,o) in [(44100,44101), (u32::MAX-1,u32::MAX)] {
        let mut f=registry().filter("sinh-sinc-8k").unwrap()(s,o,1).unwrap().pop().unwrap();
        let mut x=vec![0.; 45_011];
        x[5000]=1.;
        let y=run(&mut *f,&x,1);
        assert_eq!(y.len(),(x.len()*o as usize).div_ceil(s as usize));
        assert_eq!(y,run(&mut *f,&x,5000));
        let t=5000.*(s as f64/o as f64-1.);
        assert!((y[5000]-dsp_interpolate::kernel::sinc(t)).abs()<1e-7);
    }
}

// SOURCE: own | interpolate-notes.md "Close and large ratios". A 1024-way division gives a nonintegral intermediate rate.
#[test]
fn deep_decimation_keeps_the_fractional_clock() {
    let mut f = FreeRatio::new(FREE_RATIOS[0], 16_383, 1).unwrap();
    let mut x = vec![0.; 3 * 16_383];
    x[16_383] = 1.;
    let y = run(&mut f, &x, 197);
    let i = f.delay() as usize + 1;
    assert!((y[i] * 16_383. - 1.).abs() < 1e-8);
    assert!(y[i - 1].abs().max(y[i + 1].abs()) < 1e-10);
    assert!(!FreeRatio::offers(32_769, 2));
}
