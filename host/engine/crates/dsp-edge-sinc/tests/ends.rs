// SPDX-License-Identifier: MIT
use dsp_api::{Registry, Resampler};
use dsp_convolver::{Options, Plan};
use dsp_edge_sinc::{ALL, register};
use std::sync::Arc;

fn run(c: &mut dyn Resampler, input: &[f64], block: usize) -> Vec<f64> {
    let mut y = vec![7.0];
    for x in input.chunks(block) {
        let start = y.len();
        c.process(&[], &mut y);
        c.process(x, &mut y);
        assert!(y.len() - start <= c.max_output(x.len()));
    }
    c.flush(&mut y);
    assert_eq!(y.remove(0), 7.0);
    y
}

#[test]
fn only_the_last_stage_can_trim_the_track() {
    // SOURCE: own | docs/dsp/edge-sinc-notes.md "Ends of a stream".
    // Independent reference: a single plan with both filters and one final skip.
    let mut registry = Registry::new();
    register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as _));
    let design = ALL[0];
    for (a, b) in [(44_100, 48_000), (48_000, 44_100), (44_100, 1_411_200), (96_000, 44_100)] {
        let stages = design.stages(a, b).unwrap();
        let plan = Plan::new(&stages.iter().collect::<Vec<_>>(), &Options::default()).unwrap();
        let mut c = registry.filter(design.name).unwrap()(a, b, 1).unwrap().remove(0);
        for n in [0, 1, 3, 5, 12, 13, 117, 4097] {
            let x: Vec<_> = (0..n).map(|i| if i == 0 || i == n - 1 { 1.0 } else { -0.1 }).collect();
            let expected = run(&mut plan.channel(), &x, 37);
            let actual = run(&mut *c, &x, 1);
            assert_eq!(actual.len(), (n * b as usize).div_ceil(a as usize));
            assert_eq!(expected.len(), actual.len());
            let worst = expected.iter().zip(&actual).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max);
            assert!(worst < 1e-12, "{a} to {b}, {n} inputs, {worst}");
            c.process(&[1.0], &mut vec![]);
            c.reset();
            assert_eq!(run(&mut *c, &x, 4097), actual);
        }
    }
}
