// SPDX-License-Identifier: MIT
//! The modulators made after published noise curves, against the published figures at every rate they were published for.

use dsp_dsd_compensated::{CATALOGUE, Shape, by_name, delay, modulator};
use dsp_dsd_meter::{Meter, signals::*};

/// DSD rate; then dB from 20 Hz to 20 kHz in silence and under 997 Hz at -1 dBFS; then dB per Hz in silence at 100, 200 and 500 kHz.
type Row = (u32, f64, f64, [f64; 3]);
// SOURCE: public | Sautium HQPlayer atlas, dataset hqp-atlas v1, engine 6.2.3, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/ (docs/research/hqplayer-public/hqplayer-measurements.md):
// ASDM5EC and ASDM7EC with -ul, -light, -fast, -super, without and with "512+fs"; DSD5EC; DSD5; DSD5v2; ASDM7EC
const PUBLISHED: [(&str, &[Row]); 8] = [
    ("five-even", &[
        (5_644_800, -118.9, -118.8, [-92.9, -77.1, -63.5]),
        (11_289_600, -135.2, -135.2, [-125.2, -95.8, -76.0]),
        (22_579_200, -139.4, -139.3, [-155.4, -128.1, -93.0]),
        (24_576_000, -140.2, -140.3, [-156.8, -133.7, -95.5]),
    ]),
    ("five-even-deep", &[
        (11_289_600, -157.5, -157.5, [-119.7, -94.3, -75.9]),
        (22_579_200, -173.3, -173.3, [-154.2, -122.8, -91.8]),
        (24_576_000, -175.7, -175.6, [-158.7, -126.8, -94.2]),
    ]),
    ("five-calm", &[
        (5_644_800, -130.1, -125.6, [-103.0, -82.0, -64.8]),
        (11_289_600, -153.9, -149.2, [-139.5, -106.6, -80.2]),
        (22_579_200, -157.2, -152.7, [-173.6, -142.5, -101.0]),
        (24_576_000, -155.9, -153.5, [-174.6, -147.8, -104.6]),
    ]),
    ("five-hush", &[
        (5_644_800, -133.4, -128.6, [-105.3, -82.1, -64.8]),
        (11_289_600, -156.9, -152.2, [-141.9, -107.7, -80.2]),
        (22_579_200, -159.8, -155.7, [-176.5, -145.1, -101.5]),
        (24_576_000, -160.5, -156.6, [-177.4, -150.4, -105.2]),
    ]),
    // its curve at DSD128 holds a hump that comes and goes with the input; the noise under tones there is that of `five-hush`
    ("five-flat", &[
        (11_289_600, -136.6, -131.6, [-147.0, -108.2, -80.4]),
        (22_579_200, -144.3, -139.3, [-176.2, -149.9, -101.2]),
        (24_576_000, -145.3, -140.3, [-180.7, -157.2, -105.2]),
    ]),
    ("seven-even", &[
        (5_644_800, -149.2, -149.6, [-84.1, -73.3, -62.4]),
        (11_289_600, -156.0, -156.3, [-155.6, -87.1, -73.6]),
        (22_579_200, -161.1, -161.4, [-195.8, -158.8, -81.7]),
        (24_576_000, -162.0, -162.4, [-200.0, -165.2, -84.5]),
    ]),
    // the last tone figures are the floor of that measurement
    ("seven-even-deep", &[
        (11_289_600, -191.1, -188.1, [-133.8, -82.1, -73.5]),
        (22_579_200, -222.7, -191.5, [-189.7, -136.8, -79.4]),
        (24_576_000, -226.7, -191.9, [-199.0, -143.3, -81.0]),
    ]),
    ("seven-calm", &[
        (5_644_800, -157.1, -153.8, [-95.8, -75.0, -64.5]),
        (11_289_600, -163.7, -160.4, [-153.6, -100.2, -76.7]),
        (22_579_200, -169.0, -165.7, [-213.5, -156.7, -91.3]),
        (24_576_000, -169.9, -166.5, [-203.0, -168.7, -96.8]),
    ]),
];

#[test]
fn noise_follows_the_published_curves() {
    let placed = CATALOGUE.iter().filter(|s| matches!(s.shape, Shape::Placed { .. })).count();
    assert_eq!(placed, PUBLISHED.len(), "every one of them must be here");
    for (name, rows) in PUBLISHED {
        let s = by_name(name).unwrap();
        for &(hz, idle, busy, curve) in rows {
            let m = Meter::new(hz);
            let tuning = s.tune(hz).unwrap();
            let make = || modulator(&tuning, s.paths, 1);
            let silent = m.error(&m.run(&make, &silence(), delay(s.paths)));
            let loud = m.error(&m.run(&make, &tone(997.0, -1.0), delay(s.paths))).audio(&[]);
            let off = [silent.audio(&[]) - idle, loud - busy, silent.density(100e3) - curve[0], silent.density(200e3) - curve[1], silent.density(500e3) - curve[2]];
            println!("{name:16} {hz:9}: silence {:+.1}, -1 dBFS {:+.1}, 100/200/500 kHz {:+.1} {:+.1} {:+.1}", off[0], off[1], off[2], off[3], off[4]);
            // quieter is allowed where the published figure holds idle lines or the noise of a tone that these do not have
            assert!((-3.0..1.0).contains(&off[0]) && off[1] < 1.2, "{name} at {hz}: {off:?}");
            assert!(off[2..].iter().all(|d| d.abs() < 4.0), "{name} at {hz}: {off:?}");
        }
    }
}

/// The `even` ones: the same noise whatever is played.
#[test]
fn noise_does_not_move_with_the_music() {
    for (name, hz) in [("five-even", 2_822_400), ("five-even", 5_644_800), ("five-even-deep", 11_289_600), ("seven-even", 2_822_400), ("seven-even", 5_644_800), ("seven-even-deep", 11_289_600)] {
        let s = by_name(name).unwrap();
        let (m, tuning) = (Meter::new(hz), s.tune(hz).unwrap());
        let signals: [Signal; 6] = [&silence(), &dc(0.37), &tone(997.0, -60.0), &tone(997.0, -20.0), &tone(997.0, 1.5), &twin(19e3, 20e3, 0.0)];
        let noise = signals.map(|signal| m.error(&m.run(&|| modulator(&tuning, s.paths, 1), signal, delay(s.paths))).audio(&[]));
        let spread = noise.iter().fold(f64::MIN, |a, b| a.max(*b)) - noise.iter().fold(f64::MAX, |a, b| a.min(*b));
        println!("{name} {hz}: {noise:.1?}");
        assert!(spread < 1.5, "{name} at {hz}: {noise:.1?}");
    }
}
