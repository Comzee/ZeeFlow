// SPDX-License-Identifier: MIT
//! The modulator itself: a loop filter per path, a search over output bits, and the compensation of the quantiser's average curve.
//!
//! Every path holds the state the loop would have had, had it sent that path's bits. For each input sample both bits are tried on every path; the cost of a bit
//! is the square of the weighted error it leaves, `(y - q)^2` with `q` the quantiser input; the cheapest `M` paths live on. With one path this is the ordinary sign loop.
//! SOURCE: public | E. Janssen, "Look-ahead sigma-delta modulation and its application to Super Audio CD", PhD thesis, TU Eindhoven 2010, ch. 9 (pruned tree), https://doi.org/10.6100/IR691188 ; docs/research/dsp/07-delta-sigma-dsd/look-ahead-and-trellis-modulators.md section 2
//! SOURCE: own | docs/dsp/dsd-compensated-notes.md "Search": the whole weighted error instead of the loop filter's output alone

use crate::design::Loop;
use crate::lanes::{Job, Lanes, unpack};
use dsp_api::{Kept, Modulator};

/// Output bit `k` belongs to input sample `k - delay(paths)`; the first bits are a silent pattern. To get the end of the music, feed that much silence after it.
pub const fn delay(paths: usize) -> usize {
    if paths == 1 { 0 } else { 2 * BLOCK }
}

/// Everything fixed at design time. Shared by all channels of a stream.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    pub filter: Loop,
    /// Coefficients of `u, u^3, u^5, u^7` in the compensation, see [`Tuning::compensation`].
    pub curve: [f64; 4],
    /// Peak of the rectangular dither at silence, and how it changes with the square of the input.
    pub dither: f64,
    pub dither_slope: f64,
    /// Largest input passed on, in bits of +-1; beyond it the input is clipped.
    pub range: f64,
    /// Loop-filter output at which the loop counts as lost and starts again.
    pub lost: f64,
}

impl Tuning {
    /// What the loop's quantiser needs added so that its *average* output follows the input exactly: an odd polynomial in the input.
    /// SOURCE: own | docs/dsp/dsd-compensated.md "The compensation" (derivation) and the notes page (terms in the input's slope brought nothing). The mechanism, a saturating average curve of
    /// the quantiser, is described by S. Lipshitz, J. Vanderkooy, "Towards a better understanding of 1-bit sigma-delta modulators, part 2", AES 111th Convention 2001, paper 5477, section 6
    #[inline(always)]
    fn compensation(&self, u: f64) -> f64 {
        let (c, v) = (&self.curve, u * u);
        u * (c[0] + v * (c[1] + v * (c[2] + v * c[3])))
    }
}

/// Bits are decided in blocks of this many samples; a bit leaves one to two blocks after its sample came in.
/// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Search": at 1024 no path had to be put out in 2000 blocks at any width; at 512 it still happened to eight paths
const BLOCK: usize = 1024;
/// Cost that puts a path out of the race. SOURCE: public | Janssen 2010 (above), section 9.2: a constant so large that such a path always loses
const OUT: f64 = 1e9;
/// Two paths are twins if every filter state, weighted as in the filter output, differs by less than this. Looked for every [`TWINS_EVERY`] bits.
/// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Search", twins
const TWIN: f64 = 0.003;
const TWINS_EVERY: usize = 64;
/// Two silent bytes: the 16-bit Thue-Morse word, whose sum and first three moments are zero, so that it starts and stops without a click.
/// SOURCE: common | Prouhet-Tarry-Escott property of the Thue-Morse sequence
const SILENCE: [u8; 2] = [0b0110_1001, 0b1001_0110];

/// What every path carries. Copied out of [`Search`] for the length of a call, so that the compiler can keep it in registers.
#[derive(Clone, Copy)]
struct Paths<L: Lanes, const N: usize> {
    /// Loop-filter states.
    x: [L; N],
    /// Loop-filter output for the coming sample.
    w: L,
    /// Summed squares of the weighted error, relative to the cheapest path.
    cost: L,
    /// Lane in which the path stood at the end of the last block.
    origin: L,
}

impl<L: Lanes, const N: usize> Paths<L, N> {
    /// Empty loop, one living path.
    #[inline(always)]
    fn restart(&mut self) {
        self.x = [L::splat(0.0); N];
        self.w = L::splat(0.0);
        self.cost = L::from_fn(|i| if i == L::M - 1 { 0.0 } else { OUT * (L::M - i) as f64 });
    }

    /// Puts out the dearer of two paths that reached practically the same state by different bits: from here on they would only repeat each other.
    /// SOURCE: public | the aim, paths that differ: P. Harpe, D. Reefman, E. Janssen, "Efficient trellis-type sigma delta modulator", AES 114, 2003, preprint 5845 (there by their newest bits); docs/research/dsp/07-delta-sigma-dsd/look-ahead-and-trellis-modulators.md section 2
    /// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Search", twins: by the filter states
    #[inline(always)]
    fn part_twins(&mut self, weights: &[L; N]) {
        for j in 1..L::M {
            for i in 0..j {
                if self.x.iter().zip(weights).rev().all(|(x, c)| ((x.get(i) - x.get(j)) * c.get(0)).abs() < TWIN) {
                    let dearer = if self.cost.get(j) > self.cost.get(i) { j } else { i };
                    self.cost = L::from_fn(|l| self.cost.get(l) + if l == dearer { OUT } else { 0.0 });
                }
            }
        }
    }

    /// One sample: `u` drives the loop filter, `push` (input, compensation and dither) the quantiser. Returns the history word.
    #[inline(always)]
    fn step(&mut self, weights: &[L; N], gains: &[L; N], u: f64, push: f64) -> u32 {
        // both bits on every path: errors 1 - |q| and 1 + |q|
        let q = self.w.add(L::splat(push));
        let (size, one) = (q.abs(), L::splat(1.0));
        let (e, f) = (one.sub(size), one.add(size));
        let (cost, pick) = L::keep_best(self.cost.add(e.mul(e)), self.cost.add(f.mul(f)));
        self.cost = cost;
        let y = L::bits(q, pick);
        // loop filter with the input alone; the bit only enters the first integrator
        let x = &self.x;
        let mut n = [x[0].add(L::splat(u)); N];
        let mut feed = x[0];
        for i in (1..N).step_by(2) {
            n[i] = x[i].add(feed).sub(gains[i].mul(x[i + 1]));
            n[i + 1] = x[i + 1].add(n[i]);
            feed = x[i + 1];
        }
        let mut w = weights[N - 1].mul(n[N - 1]);
        for i in (0..N - 1).step_by(2).rev() { w = w.add(weights[i].mul(n[i]).add(weights[i + 1].mul(n[i + 1]))); }
        for i in 0..N { self.x[i] = n[i].take(pick); }
        self.x[0] = self.x[0].sub(one.times_bit(y));
        self.w = w.take(pick).sub(weights[0].times_bit(y));
        if L::M > 1 { self.origin = self.origin.take(pick); }
        L::pack(pick, y)
    }
}

#[derive(Clone)]
pub struct Search<L: Lanes, const N: usize> {
    t: Tuning,
    seed: u64,
    paths: Paths<L, N>,
    rng: u64,
    clipped: bool,
    overloads: u64,
    /// Parents and bits of the running and the finished block.
    history: Box<[[u32; BLOCK]; 2]>,
    /// Decided bytes, sent out one block after they were decided.
    ready: Box<[u8; BLOCK / 8]>,
    filled: usize,
}

impl<L: Lanes, const N: usize> Search<L, N> {
    pub fn new(t: Tuning, seed: u64) -> Self {
        assert!(t.filter.order == N && t.filter.weights[0] > 0.0);
        let zero = L::splat(0.0);
        let mut s = Search { t, seed, paths: Paths { x: [zero; N], w: zero, cost: zero, origin: zero }, rng: 0, clipped: false, overloads: 0,
            history: Box::new([[0; BLOCK]; 2]), ready: Box::new([0; BLOCK / 8]), filled: 0 };
        s.reset();
        s
    }

    /// Everything that moves while it runs, taken over from another one of the same tuning.
    fn go_to(&mut self, o: &Self) {
        (self.paths, self.rng, self.clipped, self.overloads, self.filled) = (o.paths, o.rng, o.clipped, o.overloads, o.filled);
        *self.history = *o.history;
        *self.ready = *o.ready;
    }

    /// Input made safe, in bits of +-1: NaN becomes silence, everything beyond the range is clipped.
    #[inline(always)]
    fn guard(&mut self, v: f64) -> f64 {
        let r = self.t.range;
        if v.abs() <= r { self.clipped = false; return v; }
        if !self.clipped { self.overloads += 1; self.clipped = true; }
        if v > r { r } else if v < -r { -r } else { 0.0 }
    }

    #[inline(always)]
    fn dither(&mut self, u: f64) -> f64 {
        // SOURCE: public | splitmix64: G. Steele, D. Lea, C. Flood, "Fast splittable pseudorandom number generators", OOPSLA 2014 (constants in the public domain)
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        const UNIT: f64 = 1.0 / (1u64 << 63) as f64;
        (z as i64) as f64 * UNIT * (self.t.dither + self.t.dither_slope * u * u)
    }

    /// The input made safe, and what goes to the quantiser with it.
    #[inline(always)]
    fn prepare(&mut self, sample: f64) -> (f64, f64) {
        // SOURCE: common | 0 dBFS is 50 % modulation (Scarlet Book; dsp-api)
        let u = self.guard(0.5 * sample);
        (u, u + self.t.compensation(u) + self.dither(u))
    }

    /// Settles the older of the two blocks: its bits are those of the path that is cheapest now. Paths that disagree with them are put out.
    #[inline(always)]
    fn decide(&mut self, paths: &mut Paths<L, N>) {
        let Paths { cost, origin, .. } = *paths;
        let mut lane = origin.get(L::M - 1) as usize;
        let best = cost.get(L::M - 1);
        paths.cost = L::from_fn(|i| cost.get(i) - best + if origin.get(i) as usize == lane { 0.0 } else { OUT });
        paths.origin = L::from_fn(|i| i as f64);
        for (byte, words) in self.ready.iter_mut().zip(self.history[0].chunks_exact(8)).rev() {
            let mut b = 0;
            for (i, word) in words.iter().enumerate().rev() {
                let (bit, parent) = unpack(*word, L::M, lane);
                b |= (bit as u8) << (7 - i);
                lane = parent;
            }
            *byte = b;
        }
        self.history.swap(0, 1);
    }

    #[inline(always)]
    fn run(&mut self, input: &[f64], output: &mut [u8]) {
        let weights: [L; N] = std::array::from_fn(|i| L::splat(self.t.filter.weights[i]));
        let gains: [L; N] = std::array::from_fn(|i| L::splat(if i % 2 == 1 { self.t.filter.gains[i / 2] } else { 0.0 }));
        let mut paths = self.paths;
        for (samples, out) in input.chunks_exact(8).zip(output) {
            if L::M == 1 {
                let mut b = 0;
                for s in samples { let (u, push) = self.prepare(*s); b = b << 1 | paths.step(&weights, &gains, u, push) as u8; }
                *out = b;
                paths.cost = L::splat(0.0);
            } else {
                *out = self.ready[self.filled / 8];
                for (i, s) in samples.iter().enumerate() {
                    let (u, push) = self.prepare(*s);
                    self.history[1][self.filled + i] = paths.step(&weights, &gains, u, push);
                }
                self.filled += 8;
                // fewer paths hold their gentler loops without this
                if L::M == 8 && self.filled % TWINS_EVERY == 0 { paths.part_twins(&weights); }
                if self.filled == BLOCK { self.filled = 0; self.decide(&mut paths); }
            }
            // looked at once per byte: a loop that falls over takes longer than that
            if !(paths.w.get(L::M - 1).abs() < self.t.lost) { self.overloads += 1; paths.restart(); }
        }
        self.paths = paths;
    }
}

/// One call of [`Modulator::process`], to be compiled for the lanes' instruction set.
struct Call<'a, L: Lanes, const N: usize>(&'a mut Search<L, N>, &'a [f64], &'a mut [u8]);
impl<L: Lanes, const N: usize> Job for Call<'_, L, N> {
    #[inline(always)]
    fn run(self) { self.0.run(self.1, self.2) }
}

impl<L: Lanes, const N: usize> Modulator for Search<L, N> {
    fn delay(&self) -> usize {
        delay(L::M)
    }
    fn process(&mut self, input: &[f64], output: &mut [u8]) {
        debug_assert!(input.len() % 8 == 0 && output.len() * 8 >= input.len(), "whole bytes, and room for them");
        // Safety: the types that need special instructions are only built after checking for them ([`modulator`])
        unsafe { L::enter(Call(self, input, output)) }
    }
    fn reset(&mut self) {
        self.paths.restart();
        self.paths.origin = L::from_fn(|i| i as f64);
        self.rng = self.seed;
        self.clipped = false;
        self.overloads = 0;
        self.filled = 0;
        // a finished block that never was: every lane its own parent, bits spelling silence
        for (i, h) in self.history.iter_mut().flat_map(|h| h.iter_mut()).enumerate() {
            let bit = SILENCE[i / 8 % 2] >> (7 - i % 8) & 1;
            *h = 0;
            for lane in 0..L::M { for j in 0..L::M.trailing_zeros() as usize { *h |= ((lane >> j & 1) as u32) << (j * L::M + lane); } }
            *h |= (if bit == 1 { (1u64 << L::M) - 1 } else { 0 } as u32) << (L::M.trailing_zeros() as usize * L::M);
        }
        for (i, b) in self.ready.iter_mut().enumerate() { *b = SILENCE[i % 2]; }
    }
    fn overloads(&self) -> u64 { self.overloads }
    fn save(&self, place: &mut Kept) -> bool { place.put(self, |kept, now| kept.go_to(now)) }
    fn restore(&mut self, kept: &Kept) -> bool { kept.get::<Self>().map(|kept| self.go_to(kept)).is_some() }
}

/// One channel. `seed` starts the dither: give every channel another one, and the same one to get the same bits again.
/// `paths` is 1, 2, 4 or 8, as in the [`Spec`](crate::Spec) that was tuned.
pub fn modulator(t: &Tuning, paths: usize, seed: u64) -> Box<dyn Modulator> {
    match t.filter.order {
        5 => of_order::<5>(t, paths, seed),
        _ => of_order::<7>(t, paths, seed),
    }
}

fn of_order<const N: usize>(t: &Tuning, paths: usize, seed: u64) -> Box<dyn Modulator> {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        use crate::lanes::{Eight, Four, Two};
        match paths {
            2 => return Box::new(Search::<Two, N>::new(t.clone(), seed)),
            4 => return Box::new(Search::<Four, N>::new(t.clone(), seed)),
            8 => return Box::new(Search::<Eight, N>::new(t.clone(), seed)),
            _ => {}
        }
    }
    portable::<N>(t.clone(), paths, seed)
}

/// The same without vector instructions: same bits, slower.
fn portable<const N: usize>(t: Tuning, paths: usize, seed: u64) -> Box<dyn Modulator> {
    match paths {
        1 => Box::new(Search::<[f64; 1], N>::new(t, seed)),
        2 => Box::new(Search::<[f64; 2], N>::new(t, seed)),
        4 => Box::new(Search::<[f64; 4], N>::new(t, seed)),
        8 => Box::new(Search::<[f64; 8], N>::new(t, seed)),
        _ => panic!("search width must be 1, 2, 4 or 8"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::zero_angles;

    /// Vector and plain arithmetic must agree to the last bit, also through clipping and loss of lock (this strength is too much for this range on purpose).
    #[test]
    fn vector_and_portable_kernels_give_the_same_bits() {
        let wave = |k: usize| 1.6 * (k as f64 * 7e-4).sin() * (k as f64 * 3.1e-5).cos() + if k % 40_000 < 300 { 1.2 } else { 0.0 };
        let input: Vec<f64> = (0..1 << 17).map(wave).collect();
        let mut losses = 0;
        for order in [5, 7] {
            let t = Tuning { filter: Loop::design(&zero_angles(order, 0.0058), 2.4, 0.5), curve: [-0.1, 0.3, -0.2, 0.1], dither: 0.1, dither_slope: -0.05, range: 0.95, lost: 3.0 };
            for paths in [2, 4, 8] {
                let (mut a, mut b) = (vec![0u8; input.len() / 8], vec![0u8; input.len() / 8]);
                let mut fast = modulator(&t, paths, 5);
                fast.process(&input, &mut a);
                let mut plain = if order == 5 { portable::<5>(t.clone(), paths, 5) } else { portable::<7>(t.clone(), paths, 5) };
                plain.process(&input, &mut b);
                assert!(a == b, "order {order}, {paths} paths");
                losses += fast.overloads();
            }
        }
        assert!(losses > 50, "the test must reach the overload path, saw {losses}");
    }
}
