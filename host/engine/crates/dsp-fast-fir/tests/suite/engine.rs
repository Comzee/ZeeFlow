// SPDX-License-Identifier: MIT
//! As a part of the engine: lined up with the input, exact lengths, and the same samples as the shared convolver's promise.

use crate::common::{noise, random_fir};
use crate::stand_in::sinc;
use dsp_api::Fir;
use dsp_fast_fir::{Settings, convolver, options, processes};

const PLANS: [&str; 5] = ["direct", "save:256:128:1", "save:256:64:3", "add:128:64:2", "graded-save:16:4"];

fn run(fir: &Fir, settings: Settings, x: &[f64], piece: usize) -> Vec<f64> {
    let mut c = convolver(settings)(fir, 1).expect("a sound filter and plan").remove(0);
    let mut y = Vec::new();
    for x in x.chunks(piece) {
        let (before, most) = (y.len(), c.max_output(x.len()));
        c.process(x, &mut y);
        assert!(y.len() - before <= most);
    }
    c.flush(&mut y);
    y
}

/// Output `m` must be the sum around input time `m down / up`, for any ratio and any centre.
#[test]
fn output_belongs_to_its_input_time() {
    let x = noise(700, 3);
    for (up, down, taps) in [(1, 1, 301), (4, 1, 1000), (1, 3, 200), (16, 1, 7), (160, 147, 9000), (147, 160, 9001), (3, 5, 64)] {
        for centre in [0, taps / 2, taps - 1] {
            let fir = Fir { centre: centre as f64, ..random_fir(up as u32, down as u32, taps) };
            for plan in PLANS {
                for exact in [false, true] {
                    let settings = Settings { plan: Some(plan.parse().unwrap()), exact, ..Settings::default() };
                    let y = run(&fir, settings, &x, 91);
                    assert_eq!(y.len(), (x.len() * up).div_ceil(down), "{up}/{down} {plan}");
                    for m in (0..y.len()).step_by(37).chain([y.len() - 1]) {
                        let at = m * down + centre;
                        let want: f64 = x.iter().enumerate().filter_map(|(k, x)| Some(x * fir.taps.get(at.checked_sub(k * up)?)?)).sum();
                        assert!((y[m] - want).abs() < 1e-12, "{up}/{down} {taps} taps, centre {centre}, {plan}: {} for {want} at {m}", y[m]);
                    }
                }
            }
        }
    }
}

#[test]
fn a_measured_choice_keeps_to_its_wait() {
    let fir = sinc(4, 1, 20_000);
    let mut c = convolver(Settings { wait: 512, ..Settings::default() })(&fir, 2).unwrap();
    assert_eq!(c.len(), 2);
    let mut y = Vec::new();
    c[1].process(&[0.5; 5000 + 512], &mut y);
    assert!(y.len() >= 4 * 5000 - fir.centre as usize);
    c[1].reset();
    y.clear();
    c[1].flush(&mut y);
    assert!(y.is_empty());
}

#[test]
fn a_process_reports_its_whole_delay() {
    let fir = Fir { centre: 100.0, ..random_fir(1, 1, 201) };
    let settings = Settings { plan: Some("graded-save:16:2".parse().unwrap()), ..Settings::default() };
    let mut p = processes(&fir, 1, &settings).unwrap().remove(0);
    let mut x = vec![0.0; 600];
    x[7] = 1.0;
    p.process(&mut x);
    let start = 7 + p.delay() - 100;
    assert!(x.iter().enumerate().all(|(i, &y)| (y - i.checked_sub(start).and_then(|i| fir.taps.get(i)).unwrap_or(&0.0)).abs() < 1e-14));
    assert!(processes(&random_fir(2, 1, 9), 1, &settings).is_none(), "changes the rate");
}

#[test]
fn refuses_bad_filters_and_plans() {
    let good = random_fir(2, 1, 100);
    let with = |plan: &str| convolver(Settings { plan: Some(plan.parse().unwrap()), ..Settings::default() });
    assert!(with("save:100:50:1")(&good, 1).is_none(), "not a power of two");
    for bad in [Fir { taps: vec![], ..good.clone() }, Fir { up: 0, ..good.clone() }, Fir { down: 0, ..good.clone() }, Fir { taps: vec![f64::NAN; 9], ..good.clone() }, Fir { centre: 100.0, ..good.clone() }, Fir { centre: f64::NAN, ..good.clone() }] {
        assert!(with("direct")(&bad, 1).is_none());
    }
}

#[test]
fn the_named_options_run_a_filter() {
    let fir = random_fir(4, 1, 3000);
    let x = noise(4000, 5);
    let [short, exact] = options().map(|(name, settings, _)| (name, run(&fir, settings, &x, 500)));
    assert_eq!((short.0, exact.0, short.1.len()), ("short-wait", "exact", 16_000));
    assert!(short.1.iter().zip(&exact.1).all(|(a, b)| (a - b).abs() < 1e-12));
}

// SOURCE: own | convolver-notes.md "Dimensions". Exercise invalid plans without asking the allocator.
#[test]
fn huge_dimensions_and_bad_delays_are_refused() {
    use dsp_fast_fir::{plan::Plan, stream::FastFir};
    let f = random_fir(3, 2, 50);
    for plan in ["save:64:32:18446744073709551615", "graded-save:16:4611686018427387904"] {
        if let Ok(p) = plan.parse::<Plan>() { assert!(FastFir::<f64>::new(&f, p, 1).is_err()); }
    }
    for bad in [Fir { centre: f64::MAX, ..f.clone() }, Fir { up: u32::MAX, ..f }] {
        assert!(FastFir::<f64>::new(&bad, Plan::Direct, 1).is_err());
    }
}

// SOURCE: own | convolver-notes.md "Aligned tails". Compare the unreduced definition with the reduced bank.
#[test]
fn common_factors_keep_the_correct_tap_residue() {
    let x = noise(123, 13);
    for centre in [1.0, 2.5, 5.0, 93.0] {
        let f = Fir { centre, ..random_fir(12, 18, 101) };
        for plan in ["direct", "add:64:32:3", "graded-save:16:4"] {
            let y = run(&f, Settings { plan: Some(plan.parse().unwrap()), ..Settings::default() }, &x, 1);
            assert_eq!(y.len(), (x.len()*12).div_ceil(18));
            for (j, v) in y.iter().enumerate() {
                let t = j*18 + centre.round() as usize;
                let want = x.iter().enumerate().filter_map(|(i,x)| Some(x*f.taps.get(t.checked_sub(i*12)?)?)).sum::<f64>();
                assert!((v-want).abs()<1e-12, "{plan} {centre} {j}");
            }
        }
    }
}
