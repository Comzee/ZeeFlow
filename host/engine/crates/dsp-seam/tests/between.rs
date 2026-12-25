// SPDX-License-Identifier: MIT
//! The switch of a listening test. First what must never happen, then what must not be heard, then what must not be told.

use dsp_seam::Between;

const RATE: u32 = 48_000;
const TAU: f64 = std::f64::consts::TAU;

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// Words with only the upper `bits` in use.
fn noise(seed: u64, frames: usize, bits: u32, shift: u32) -> Vec<i32> {
    let mut d = Dice(seed);
    (0..2 * frames).map(|_| ((d.next() >> 32) as i32 >> shift) & !((1i64 << (32 - bits)) - 1) as i32).collect()
}

/// Runs over the versions in blocks of the lengths given by turns; `at` does something ahead of the block that begins at this frame.
fn run(b: &mut Between, versions: &[&[i32]], blocks: &[usize], mut at: impl FnMut(&mut Between, usize)) -> Vec<i32> {
    let frames = versions[0].len() / 2;
    let (mut out, mut from, mut i) = (vec![0; 2 * frames], 0, 0);
    while from < frames {
        at(b, from);
        let to = frames.min(from + blocks[i % blocks.len()]);
        i += 1;
        b.process(|v| &versions[v][2 * from..2 * to], &mut out[2 * from..2 * to]);
        from = to;
    }
    out
}

#[test]
fn nothing_comes_out_louder_than_the_louder_of_the_two() {
    for bits in [16, 24, 32] {
        let step = 1i64 << (32 - bits);
        // Loudest first: full scale both ways, then noise at full scale.
        let square: Vec<i32> = (0..40_000).map(|i| if i / 2 % 7 < 3 { i32::MIN } else { (i32::MAX as i64 & !(step - 1)) as i32 }).collect();
        for other in [noise(3, 20_000, bits, 0), square.iter().map(|x| !*x & !((step - 1) as i32)).collect(), vec![0; 40_000]] {
            for dips in [false, true] {
                for gain in [1.0, 0.999, 0.1, 1e300, f64::INFINITY, f64::NAN, -1.0] {
                    let mut b = Between::new(RATE, bits, dips);
                    let mut d = Dice(7);
                    let out = run(&mut b, &[&square, &other], &[13, 480, 1], |b, from| {
                        if from % 3 == 0 {
                            b.go((d.next() % 2) as usize);
                        }
                        if from > 5000 {
                            b.set_gain(gain);
                        }
                    });
                    for (i, x) in out.iter().enumerate() {
                        let most = (square[i] as i64).abs().max((other[i] as i64).abs()) + 2 * step;
                        assert!((*x as i64).abs() <= most, "{bits} bits, gain {gain}: {x} at {i}, at most {most}");
                        assert_eq!(*x as i64 & (step - 1), 0, "more than {bits} bits");
                    }
                    if gain.is_nan() || gain < 0.0 {
                        assert!(out[20_000..].iter().all(|x| *x == 0), "a gain that is none must be silence");
                    }
                }
            }
        }
    }
}

#[test]
fn it_does_not_matter_how_the_blocks_are_cut() {
    let (a, b) = (noise(1, 20_000, 24, 3), noise(2, 20_000, 24, 3));
    let made = |blocks: &[usize]| {
        let mut s = Between::new(RATE, 24, false);
        // Orders come between blocks: at the same frames here, or the sound would rightly differ.
        run(&mut s, &[&a, &b], blocks, |s, from| match from {
            4000 => s.go(1),
            4800 => s.go(0),
            5600 => s.go(1),
            8000 => s.set_gain(0.5),
            12000 => s.set_gain(1.0),
            _ => {}
        })
    };
    let whole = made(&[800]);
    assert_eq!(whole, made(&[1]));
    assert_eq!(whole, made(&[13, 87, 700]));
}

#[test]
fn outside_the_switch_the_words_are_the_chains_own() {
    for dips in [false, true] {
        let (a, b) = (noise(1, 9_600, 24, 2), noise(2, 9_600, 24, 2));
        let mut s = Between::new(RATE, 24, dips);
        let out = run(&mut s, &[&a, &b], &[480], |s, from| if from == 4800 { s.go(1) });
        let end = 4800 + s.frames();
        assert_eq!(out[..9600], a[..9600]);
        assert_eq!(out[2 * end..], b[2 * end..]);
        assert_ne!(out[9600..2 * end], a[9600..2 * end]);
    }
}

/// The two are the same: nothing at all happens, or, with a dip, always the same thing, wherever it goes.
#[test]
fn a_switch_that_changes_nothing_tells_nothing() {
    let a = noise(1, 9_600, 16, 2);
    let play = |dips: bool, to: usize| run(&mut Between::new(RATE, 16, dips), &[&a, &a], &[480], |s, from| if from == 4800 { s.go(to) });
    assert_eq!(play(false, 1), a);
    assert_eq!(play(false, 0), a);
    assert_ne!(play(true, 1), a);
    assert_eq!(play(true, 0), play(true, 1), "whether a dip goes anywhere must not be heard");
}

/// It takes as long to anywhere, and pressed again on the way it takes its turn.
#[test]
fn every_switch_takes_the_same_time() {
    let (a, b, c) = (vec![1 << 20; 19_200], vec![1 << 24; 19_200], vec![-(1 << 28); 19_200]);
    for dips in [false, true] {
        let mut s = Between::new(RATE, 24, dips);
        for to in [1, 2, 0, 2, 1] {
            s.go(to);
            let mut n = 0;
            while s.is_moving() {
                s.process(|v| &[&a, &b, &c][v][..2], &mut [0; 2]);
                n += 1;
            }
            assert_eq!(n, s.frames());
            assert_eq!(s.version(), to);
        }
        s.go(2);
        s.process(|v| &[&a, &b, &c][v][..20], &mut [0; 20]);
        s.go(0);
        s.go(1); // Only the last one counts.
        let out = run(&mut s, &[&a, &b, &c], &[100], |_, _| {});
        assert_eq!(out[2 * (2 * s.frames() - 10)..], b[2 * (2 * s.frames() - 10)..]);
    }
}

/// No click: what a switch in a loud low tone leaves above 2 kHz, against the tone. The two versions differ in level, by 0.5 dB, and in phase.
#[test]
fn a_switch_in_a_loud_tone_makes_no_click() {
    let tone = |gain: f64, phase: f64| -> Vec<i32> { (0..48_000).flat_map(|n| [((gain * (TAU * 50.0 * n as f64 / RATE as f64 + phase).sin() * 2f64.powi(31)).round() as i32); 2]).collect() };
    // Words of 32 bits: the differences below lift the noise at the top by 71 dB, and that of 24 bits would hide what is looked for.
    for (b, dips) in [(tone(0.5 * 10f64.powf(-0.025), 0.0), false), (tone(0.5, 0.3), false), (tone(0.5, 0.3), true)] {
        let mut s = Between::new(RATE, 32, dips);
        let out = run(&mut s, &[&tone(0.5, 0.0), &b], &[480], |s, from| if from == 24_000 { s.go(1) });
        // A high-pass by differences: four of them take 2 kHz down by 48 dB less than the tone.
        let window = 23_000..27_000;
        let mut x: Vec<f64> = out[2 * window.start..2 * window.end].iter().step_by(2).map(|x| *x as f64 / 2f64.powi(31)).collect();
        for _ in 0..4 {
            x = x.windows(2).map(|w| (w[1] - w[0]) / (2.0 * (std::f64::consts::PI * 2000.0 / RATE as f64).sin())).collect();
        }
        let worst = 20.0 * x.iter().fold(0.0f64, |m, x| m.max(x.abs())).log10();
        println!("dips {dips}: {worst:.1} dBFS above 2 kHz");
        assert!(worst < -100.0, "{worst:.1}");
    }
}

/// Asked for in silence, a version is there from the first sample that is heard, also while a switch to another one was still under way.
#[test]
fn nothing_of_the_version_before_comes_out_of_a_silence() {
    for dips in [false, true] {
        let (a, b) = (vec![1 << 20; 2 * RATE as usize], vec![-(1 << 20); 2 * RATE as usize]);
        let mut s = Between::new(RATE, 24, dips);
        let out = run(&mut s, &[&a, &b], &[RATE as usize / 25], |s, from| match from / (RATE as usize / 25) {
            2 => s.set_gain(0.0),
            4 => {
                s.go(1);
                s.set_gain(1.0);
            }
            _ => {}
        });
        let silent = 2 * 4 * RATE as usize / 25;
        assert!(out[silent..].iter().all(|x| *x <= 256) && out[out.len() - 1] == b[0]);
    }
}
