// SPDX-License-Identifier: MIT
use dsp_api::{Kind, Registry, Setup};

#[test]
fn the_limiter_can_be_chosen_by_name() {
    let mut registry = Registry::default();
    dsp_overs::register(&mut registry);
    assert_eq!(registry.names(Kind::Process), ["limiter-ultrasonic"]);
    // Whoever wants the plain one gets it: this one is a choice, not the default.
    assert!(!registry.about(Kind::Process, "limiter-ultrasonic").unwrap().recommended);
    for rate_hz in [44_100, 88_200, 768_000, 98_304_000] {
        let mut p = registry.linked_process("limiter-ultrasonic").unwrap()(&Setup { rate_hz, bits: 24, channels: 2 }).unwrap();
        let delay = p.delay();
        assert!((0.010..0.020).contains(&(delay as f64 / rate_hz as f64)), "{delay} at {rate_hz}");
        // Steady and far too loud: nothing but a lower level helps, and the right channel goes with the left.
        let (mut l, mut r) = (vec![2.0; delay + rate_hz as usize / 180], vec![0.5; delay + rate_hz as usize / 180]);
        p.process(&mut [&mut l, &mut r]);
        assert!(l[..delay].iter().chain(&r[..delay]).all(|x| *x == 0.0));
        // Where the grid is finer than the samples, such an edge overshoots between them, by 9 %. That is taken off too, and has pulses for
        // the first 3 ms.
        let settled = delay + if rate_hz == 88_200 { 265 } else { 0 };
        assert!(l[delay..].iter().all(|x| x.abs() <= 1.0) && l[settled..].iter().all(|x| *x >= if rate_hz == 88_200 { 0.9 } else { 0.99 }), "{rate_hz} Hz");
        assert!(r[settled..].iter().zip(&l[settled..]).all(|(r, l)| (r - 0.25 * l).abs() < 1e-9), "{rate_hz} Hz");
    }
}
