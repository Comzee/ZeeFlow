// SPDX-License-Identifier: MIT
use dsp_api::{Kind, LinkedProcess, Process, Registry, Setup};

#[test]
fn the_limiters_can_be_chosen_by_name() {
    let mut registry = Registry::default();
    dsp_level::register(&mut registry);
    let names = registry.names(Kind::Process);
    assert_eq!(names, ["limiter-crest", "limiter-keep", "limiter-patient", "limiter-patient-separate", "limiter-quick", "limiter-steady"]);
    let best: Vec<_> = names.iter().filter(|n| registry.about(Kind::Process, n).unwrap().recommended).collect();
    assert_eq!(best, ["limiter-patient"]);
    for name in names {
        for rate_hz in [44_100, 768_000, 98_304_000] {
            let setup = Setup { rate_hz, bits: 24, channels: 2 };
            // The left channel is far too loud, the right one is not.
            let crest = name == "limiter-crest";
            let len = rate_hz as usize / if crest { 6 } else { 180 } + 1000;
            let (mut l, mut r) = (vec![2.0; len], vec![0.5; len]);
            let linked = registry.linked_process(&name).map(|make| make(&setup).unwrap());
            let delay = if let Some(mut p) = linked {
                LinkedProcess::process(&mut *p, &mut [&mut l, &mut r]);
                p.delay()
            } else {
                let mut made = registry.process(&name).unwrap()(&setup).unwrap();
                assert_eq!(made.len(), 2);
                Process::process(&mut *made[0], &mut l);
                Process::process(&mut *made[1], &mut r);
                made[0].delay()
            };
            // At rates that no PCM has, the crest limiter's frames are shorter: its memory has a limit.
            let seconds = if !crest { 0.004..0.0055 } else if rate_hz > 768_000 { 0.003..0.005 } else { 0.159..0.163 };
            assert!(seconds.contains(&(delay as f64 / rate_hz as f64)), "{name}: {delay} at {rate_hz}");
            assert!(l[..delay].iter().chain(&r[..delay]).all(|x| *x == 0.0) && l[delay..].iter().all(|x| (0.999..=1.0).contains(x)));
            // One gain keeps the right channel a quarter of the left; apart, the right one stays as it was.
            let want = if registry.linked_process(&name).is_some() { 0.25 } else { 0.5 };
            assert!(r[delay..].iter().zip(&l[delay..]).all(|(r, l)| (r - if want == 0.25 { 0.25 * l } else { want }).abs() < 1e-12), "{name}");
        }
    }
}
