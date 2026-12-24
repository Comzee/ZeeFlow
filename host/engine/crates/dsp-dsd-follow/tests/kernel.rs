// SPDX-License-Identifier: MIT
//! The running code against plainer or more precise forms of the same loop.
use dsp_api::Modulator;
use dsp_dsd_follow::chain::{Advance, Chain, Reach, Vec8, dot};
use dsp_dsd_follow::{ALL, FULL_SCALE, Follow, INPUT_LIMIT, Shape, Tables, shape, tables};
use dsp_dsd_meter::Transform;
use std::sync::Arc;

const DSD256: u32 = 11_289_600;

/// 1.0 is 0 dBFS.
fn tone(level: f64, hz: f64, n: usize) -> Vec<f64> { (0..n).map(|k| level * (std::f64::consts::TAU * hz / DSD256 as f64 * k as f64).sin()).collect() }
fn run(m: &mut Follow, input: &[f64]) -> Vec<u8> { let mut out = vec![0; input.len() / 8]; m.process(input, &mut out); out }
fn make(name: &str, seed: u64) -> Follow { Follow::new(tables(name, DSD256).unwrap(), seed) }
/// Everything wrong in the audio band, dB against 0 dBFS.
fn error(bits: &[u8], input: &[f64]) -> f64 {
    let e: Vec<f64> = input.iter().enumerate().map(|(i, x)| (if bits[i / 8] >> (7 - i % 8) & 1 == 1 { 1.0 } else { -1.0 }) - FULL_SCALE * x).collect();
    Transform::new(&e[e.len() - (1 << 19)..], DSD256 as f64).powers().audio(&[])
}

#[test]
fn block_tables_equal_the_one_sample_loop() {
    for name in ALL {
        let shape = shape(name, DSD256).unwrap();
        let chain = Chain::new(shape.zeros);
        let (n, w, advance) = (chain.order, chain.weights(&shape.poles), Advance::new(&chain));
        let reach = Reach::new(&chain, &advance, &w);
        let start: Vec8 = std::array::from_fn(|i| if i < n { 0.3 / (i + 1) as f64 / w[i].abs() } else { 0.0 });
        let errors: Vec8 = std::array::from_fn(|j| (j as f64 * 1.7).sin());
        let mut x = start;
        for j in 0..8 {
            let block: f64 = (0..n).map(|i| reach.state[i][j] * start[i]).sum::<f64>() + (0..j).map(|i| reach.error[i][j] * errors[i]).sum::<f64>();
            assert!((block - dot(&w, &x)).abs() < 1e-12);
            x = chain.advance(&x, errors[j]);
        }
        for i in 0..n {
            let block: f64 = (0..n).map(|k| advance.state[k][i] * start[k]).sum::<f64>() + (0..8).map(|j| advance.input[j][i] * errors[j]).sum::<f64>();
            assert!((block - x[i]).abs() < 1e-12 * (1.0 + 1.0 / w[i].abs()), "{name} state {i}");
        }
    }
}

/// The impulse response of the finished loop is that of zeros / poles.
#[test]
fn weights_give_the_intended_noise_transfer_function() {
    for name in ALL {
        let shape = shape(name, DSD256).unwrap();
        for (p, _) in shape.loops() {
            let chain = Chain::new(shape.zeros);
            let w = chain.weights(&p);
            let quadratic = |re: f64, im: f64| [1.0, -2.0 * re, re * re + im * im];
            // a unit quantiser error through the loop, and through second-order sections made from the zeros and poles
            let mut sections: Vec<([f64; 3], [f64; 3], [f64; 2])> = vec![([1.0, -1.0, 0.0], [1.0, -p.real, 0.0], [0.0; 2])];
            sections.extend(shape.zeros.iter().zip(&p.pairs).map(|(z, p)| (quadratic(z.cos(), z.sin()), quadratic(p.0, p.1), [0.0; 2])));
            let mut x = [0.0; 8];
            for k in 0..200 {
                let e = if k == 0 { 1.0 } else { 0.0 };
                let loop_out = dot(&w, &x) + e;
                x = chain.advance(&x, -loop_out);
                let cascade = sections.iter_mut().fold(e, |u, (b, a, s)| { let y = b[0] * u + s[0]; s[0] = b[1] * u - a[1] * y + s[1]; s[1] = b[2] * u - a[2] * y; y });
                assert!((loop_out - cascade).abs() < 1e-9, "{name} sample {k}: {loop_out} {cascade}");
            }
        }
    }
}

/// A number held as the sum of two doubles, about 32 digits.
// SOURCE: common | Dekker's and Knuth's error-free sum and product (double-double arithmetic)
#[derive(Clone, Copy)]
struct Double(f64, f64);
impl Double {
    fn plus(self, b: Double) -> Double { let s = self.0 + b.0; let t = s - self.0; let e = (self.0 - (s - t)) + (b.0 - t) + self.1 + b.1; let r = s + e; Double(r, e - (r - s)) }
    fn times(self, b: Double) -> Double { let p = self.0 * b.0; let e = self.0.mul_add(b.0, -p) + self.0 * b.1 + self.1 * b.0; let r = p + e; Double(r, e - (r - p)) }
    fn of(a: f64) -> Double { Double(a, 0.0) }
}

/// The same loop without dither, one sample at a time in 32 digits, from the same start as the running code.
fn precise(shape: &Shape, input: &[f64]) -> Vec<u8> {
    let chain = Chain::new(shape.zeros);
    let (w, advance) = (chain.weights(&shape.poles), Advance::new(&chain));
    // the filter's coefficients, read off its answer to unit states
    let step: Vec<Vec8> = (0..8).map(|i| chain.advance(&std::array::from_fn(|j| (i == j) as u8 as f64), 0.0)).collect();
    let mut x: [Double; 8] = std::array::from_fn(|i| Double::of(advance.output_of(0b0110_1001)[i] - (0..2).map(|h| advance.output[h][[0b0110, 0b1001][h]][i]).sum::<f64>()));
    let mut out = vec![0u8; input.len() / 8];
    for (k, &x0) in input.iter().enumerate() {
        let u = FULL_SCALE * x0;
        let v = (0..8).fold(Double::of(u), |v, i| v.plus(Double::of(w[i]).times(x[i])));
        let y = if v.0 >= 0.0 { 1.0 } else { -1.0 };
        if y > 0.0 { out[k / 8] |= 128 >> (k % 8); }
        let e = Double::of(u).plus(Double::of(-y));
        x = std::array::from_fn(|i| {
            let mut s = if i == 0 { e } else { Double::of(0.0) };
            for j in i.saturating_sub(1)..(i + 2).min(8) { if step[j][i] != 0.0 { s = s.plus(Double::of(step[j][i]).times(x[j])); } }
            s
        });
    }
    out
}

/// Without dither and bend the same loop runs in 32 digits. Rounding decides one bit differently sooner or later, after which the two streams differ but must be equally good.
#[test]
fn double_precision_is_enough() {
    for name in ["five-follow", "seven-follow-deep"] {
        let mut shape = shape(name, DSD256).unwrap();
        shape.dither = [0.0; 2];
        shape.calm = &[1.0]; // one loop for all levels
        let input: Vec<f64> = tone(0.5, 997.0, 1 << 20).iter().map(|u| u + 2e-3).collect(); // no tie at the first decision
        let (fast, exact) = (run(&mut Follow::new(Arc::new(Tables::new(&shape, false)), 1), &input), precise(&shape, &input));
        let same = fast.iter().zip(&exact).take_while(|(a, b)| a == b).count();
        let (a, b) = (error(&fast, &input), error(&exact, &input));
        println!("{name}: first {same} bytes equal, noise {a:.1} dB, in 32 digits {b:.1} dB");
        assert!(same >= 25 && (a - b).abs() < 1.5, "{name}: {same} {a} {b}");
    }
}

#[test]
fn block_sizes_do_not_matter_and_reset_starts_over() {
    for name in ALL {
        let input = tone(1.1, 3001.0, 1 << 15);
        let mut m = make(name, 7);
        let whole = run(&mut m, &input);
        m.reset();
        let (mut parts, mut at, mut size) = (vec![], 0, 8);
        while at < input.len() { let end = (at + size).min(input.len()); parts.extend(run(&mut m, &input[at..end])); at = end; size = size * 5 % 1024 / 8 * 8 + 8; }
        assert!(whole == parts, "{name}");
        assert!(whole != run(&mut make(name, 8), &input), "another seed gives other noise");
    }
}

/// NaN, infinities and absurd levels pass through, are counted, and leave nothing behind.
#[test]
fn bad_input_does_no_lasting_harm() {
    let silence = vec![0.0; 1 << 20];
    for name in ALL {
        let start = |level: f64| run(&mut make(name, 3), &[level; 4096]);
        assert!(start(f64::NAN) == start(0.0) && start(f64::INFINITY) == start(INPUT_LIMIT / FULL_SCALE) && start(-1e300) == start(-INPUT_LIMIT / FULL_SCALE));
        let mut m = make(name, 3);
        let clean = error(&run(&mut m, &silence), &silence);
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -40.0, 1.0] { run(&mut m, &[bad; 4096]); }
        run(&mut m, &tone(1e6, 5e6, 8192));
        assert!(m.overloads() > 0);
        run(&mut m, &vec![0.0; 1 << 17]);
        let after = error(&run(&mut m, &silence), &silence);
        assert!(after < clean + 3.0, "{name}: {clean} {after}");
    }
}

/// The vector maximum can lose a clipped sample beside a NaN; whatever the lanes, the clip is counted and the NaN is silence.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Small inputs"
#[test]
fn nan_cannot_hide_a_clipped_sample() {
    let mut m = make("seven-follow", 2);
    for (i, j) in (0..8).flat_map(|i| (0..8).map(move |j| (i, j))).filter(|(i, j)| i != j) {
        let mut input = [f64::from_bits(1); 8];
        (input[i], input[j]) = (f64::INFINITY, f64::NAN);
        m.reset();
        let output = run(&mut m, &input);
        assert_eq!(m.overloads(), 1, "infinity at {i}, NaN at {j}");
        input = [0.0; 8];
        input[i] = INPUT_LIMIT / FULL_SCALE;
        m.reset();
        assert_eq!(output, run(&mut m, &input));
    }
    m.reset();
    run(&mut m, &[f64::NAN; 8]);
    assert_eq!(m.overloads(), 0);
}

/// Subnormal samples are silence, bit for bit, and take the time of silence: multiplied, they would take more than ten times as long.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Small inputs"
#[test]
fn tiny_inputs_are_silence_and_cost_no_more() {
    for name in ["five-follow", "seven-follow"] {
        let mut m = make(name, 2);
        let mut best = |x: f64| {
            let input = vec![x; 1 << 18];
            let runs = (0..9).map(|_| { m.reset(); let start = std::time::Instant::now(); let bits = run(&mut m, &input); (start.elapsed(), bits) });
            runs.min().unwrap()
        };
        let (silence, tiny) = (best(0.0), best(1e-310));
        assert!(silence.1 == tiny.1, "{name}");
        assert!(tiny.0 < 5 * silence.0, "{name}: {:?}, silence {:?}", tiny.0, silence.0);
    }
}
