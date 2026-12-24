// SPDX-License-Identifier: MIT
//! What `KneeLimiter` says about itself is what it does: `gain` for every sample, `target` once the music has passed.

use dsp_api::Process;
use dsp_level::knee::{Hold, KneeLimiter};

#[test]
fn gain_and_target_are_what_comes_out() {
    for rate in [44_100, 192_000, 768_000] {
        for hold in [Hold::Short, Hold::Long, Hold::Always] {
            let mut lim = KneeLimiter::new(rate, hold);
            let (delay, n) = (lim.delay(), rate as usize / 4);
            // A bass tone that swells from 0.5 to 1.4 and stops: over full scale, then silence.
            let input: Vec<f64> = (0..n)
                .map(|i| {
                    let t = i as f64 / rate as f64;
                    if t > 0.1 { 0. } else { (0.5 + 9. * t) * (std::f64::consts::TAU * 90. * t).sin() }
                })
                .collect();
            let mut lowest: f64 = 1.;
            for i in 0..n {
                let (said, mut x) = (lim.gain(), [input[i]]);
                lim.process(&mut x);
                let sent = if i < delay { 0. } else { input[i - delay] };
                assert!((x[0] - (sent * said).clamp(-1., 1.)).abs() < 1e-15, "{rate} {hold:?} sample {i}");
                lowest = lowest.min(said);
            }
            assert!(lowest < 0.8);
            if let Hold::Always = hold {
                assert!((lim.gain() - lim.target()).abs() < 1e-12, "{rate}: {} {}", lim.gain(), lim.target());
                assert!((lim.target() - lowest).abs() < 1e-12);
            }
            lim.reset();
            assert_eq!((lim.gain(), lim.target()), (1., 1.), "a reset gives the level back at once, in silence too");
        }
    }
}
