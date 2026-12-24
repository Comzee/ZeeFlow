// SPDX-License-Identifier: MIT
//! The loop filter: a chain of integrators whose resonances are the zeros of the noise transfer function (NTF), and
//! weights that place its poles. This file holds the plain one-sample form and the tables that let the running code
//! work on eight samples at a time.
//!
//! With `e = input − output` the chain is
//!
//! ```text
//! x0' = x0 + e                     one zero at DC
//! p'  = c·p − s·q + (state before) a pair of zeros at ±θ, c = cos θ, s = sin² θ
//! q'  = c·q + p
//! quantiser input  v = input + Σ w[i]·x[i]
//! ```
//!
//! The error of the output is the last state filtered by the chain's own zeros, whatever the weights were at any moment:
//! the weights may therefore change while music plays without a click in the audio band (docs/dsp/dsd-follow-notes.md, "The loop").

/// Number of samples handled together: one byte of DSD.
pub const BLOCK: usize = 8;
/// States are kept in arrays of eight; a loop of order five or seven leaves the rest at zero.
pub type Vec8 = [f64; 8];

/// Integrators and resonators, fixed for the life of a modulator.
#[derive(Clone, Debug)]
pub struct Chain { pub order: usize, c: Vec8, s: Vec8 }

impl Chain {
    /// `zeros`: angles of the zero pairs in radians per sample; one more zero sits at DC.
    // SOURCE: common | chain of integrators with resonators and feed-forward weights (CRFF; Norsworthy, Schreier and Temes, "Delta-Sigma Data Converters")
    // SOURCE: own | docs/dsp/dsd-follow-notes.md "The loop": the pair [[c, −s], [1, c]] has the characteristic polynomial z² − 2cz + 1, so its zeros lie exactly on the unit circle although both states are delayed
    pub fn new(zeros: &[f64]) -> Self {
        let (mut c, mut s) = ([0.0; 8], [0.0; 8]);
        c[0] = 1.0;
        for (pair, &angle) in zeros.iter().enumerate() {
            let i = 1 + 2 * pair;
            c[i] = cos_small(angle);
            c[i + 1] = c[i];
            s[i] = (1.0 - c[i]) * (1.0 + c[i]);
        }
        Chain { order: 1 + 2 * zeros.len(), c, s }
    }

    /// One sample: the states after the error `e`.
    pub fn advance(&self, x: &Vec8, e: f64) -> Vec8 {
        std::array::from_fn(|i| {
            let before = if i == 0 { e } else { x[i - 1] };
            let after = if i < 7 { x[i + 1] } else { 0.0 };
            self.c[i] * x[i] + (before - self.s[i] * after)
        })
    }

    /// Weights that give the loop the poles of `NTF = zeros / poles`.
    /// Works in `d = z − 1`, where the clustered roots stay well separated and no digits cancel.
    // SOURCE: common | NTF = 1 / (1 + L), hence L = poles/zeros − 1; coefficients matched from the highest power down
    pub fn weights(&self, poles: &Poles) -> Vec8 {
        // characteristic polynomial of pair k in d: d² + 2(1−c)d + 2(1−c)
        let pair = |k: usize| { let a = 2.0 * (1.0 - self.c[1 + 2 * k]); [1.0, a, a] };
        let pairs = self.order / 2;
        let after = |k: usize| (k..pairs).fold(vec![1.0], |p, j| multiply(&p, &pair(j)));
        let mut rest = poles.polynomial();
        for (r, z) in rest.iter_mut().zip(multiply(&[1.0, 0.0], &after(0))) { *r -= z; }
        let mut w = [0.0; 8];
        for i in 0..self.order {
            // numerator of the path from e to state i, over the common denominator
            let numerator = match i { 0 => after(0), _ if i % 2 == 1 => multiply(&[1.0, 1.0 - self.c[i]], &after(i / 2 + 1)), _ => after(i / 2) };
            w[i] = rest[i + 1];
            for (k, a) in numerator.iter().enumerate() { rest[i + 1 + k] -= w[i] * a; }
        }
        w
    }
}

/// Poles of the NTF: one real, the rest in conjugate pairs given by (real part, imaginary part). A pair (0, 0) is an unused one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Poles { pub real: f64, pub pairs: [(f64, f64); 3] }

impl Poles {
    /// The same picture of poles pulled towards z = 1, where the zeros are: frequencies and dampings times `c`, as if the filter had been designed for `c` times the bandwidth. 1 leaves them where they are.
    // SOURCE: common | scaling of the bandwidth in the plane of the bilinear transform, s = (1 − z)/(1 + z)
    pub fn calmed(&self, c: f64) -> Poles {
        // the transform is its own inverse
        let flip = |(re, im): (f64, f64)| { let size = (1.0 + re) * (1.0 + re) + im * im; ((1.0 - re * re - im * im) / size, -2.0 * im / size) };
        let calm = |p| { let s = flip(p); flip((c * s.0, c * s.1)) };
        Poles { real: calm((self.real, 0.0)).0, pairs: self.pairs.map(|p| if p == (0.0, 0.0) { p } else { calm(p) }) }
    }
    /// Monic polynomial in `d = z − 1`, highest power first.
    fn polynomial(&self) -> Vec<f64> {
        self.pairs.iter().filter(|p| **p != (0.0, 0.0)).fold(vec![1.0, 1.0 - self.real], |p, &(re, im)| {
            let a = 1.0 - re;
            multiply(&p, &[1.0, 2.0 * a, a * a + im * im])
        })
    }
}

/// What the running code needs for eight samples from one set of weights.
#[derive(Clone, Debug)]
pub struct Reach {
    /// `state[i][j]`: effect of state i on the quantiser input of sample j.
    pub state: [Vec8; 7],
    /// `error[i][j]`: effect of the error of sample i on the quantiser input of sample j; 0 unless j comes after i.
    pub error: [Vec8; BLOCK - 1],
    /// Effect of the outputs of the block before, through the states; sorted like [`Advance::output`].
    pub output: [[Vec8; 16]; 2],
}

/// What the running code needs to move the states on by eight samples; the same for all weights.
#[derive(Clone, Debug)]
pub struct Advance {
    /// `state[i]`: the states after eight samples from a one in state i.
    pub state: [Vec8; 7],
    /// `input[j]`: the states after the block from a one in the input of sample j.
    pub input: [Vec8; BLOCK],
    /// The same for the outputs ±1, summed for every pattern of four bits: first half, second half, first sample highest.
    pub output: [[Vec8; 16]; 2],
}

// SOURCE: common | block form of a linear state-space recursion; the tables are filled by running the one-sample form on unit inputs
impl Reach {
    pub fn new(chain: &Chain, advance: &Advance, w: &Vec8) -> Self {
        let look = |start: Vec8| { let mut x = start; std::array::from_fn(|_| { let v = dot(w, &x); x = chain.advance(&x, 0.0); v }) };
        let later: Vec8 = look(chain.advance(&[0.0; 8], 1.0));
        Reach {
            state: std::array::from_fn(|i| if i < chain.order { look(unit(i)) } else { [0.0; 8] }),
            error: std::array::from_fn(|i| std::array::from_fn(|j| if j > i { later[j - i - 1] } else { 0.0 })),
            output: advance.output.map(|half| half.map(look)),
        }
    }
}

impl Advance {
    pub fn new(chain: &Chain) -> Self {
        let run = |start: Vec8, samples: usize| (0..samples).fold(start, |x, _| chain.advance(&x, 0.0));
        let input: [Vec8; BLOCK] = std::array::from_fn(|j| run(chain.advance(&[0.0; 8], 1.0), BLOCK - 1 - j));
        let half = |first: usize| std::array::from_fn(|bits: usize| std::array::from_fn(|i| (0..4).map(|j| if bits >> (3 - j) & 1 == 1 { input[first + j][i] } else { -input[first + j][i] }).sum()));
        Advance { state: std::array::from_fn(|i| if i < chain.order { run(unit(i), BLOCK) } else { [0.0; 8] }), input, output: [half(0), half(4)] }
    }
}

impl Advance {
    /// Effect of a whole byte of outputs on the states after it.
    pub fn output_of(&self, byte: usize) -> Vec8 { std::array::from_fn(|i| self.output[0][byte >> 4][i] + self.output[1][byte & 15][i]) }
}

fn unit(i: usize) -> Vec8 { std::array::from_fn(|j| if i == j { 1.0 } else { 0.0 }) }
pub fn dot(a: &Vec8, b: &Vec8) -> f64 { a.iter().zip(b).map(|(a, b)| a * b).sum() }
fn multiply(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut r = vec![0.0; a.len() + b.len() - 1];
    for (i, a) in a.iter().enumerate() { for (j, b) in b.iter().enumerate() { r[i + j] += a * b; } }
    r
}
/// Cosine for |t| < 0.2 from its series, so that every machine gets the same bits.
// SOURCE: common | Taylor series of the cosine; the first term left out is below 1e-17
fn cos_small(t: f64) -> f64 { let q = t * t; 1.0 - q / 2.0 * (1.0 - q / 12.0 * (1.0 - q / 30.0 * (1.0 - q / 56.0 * (1.0 - q / 90.0)))) }
