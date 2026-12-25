// SPDX-License-Identifier: MIT
//! The word loop: a delta-sigma modulator that decides one word of bits at a time.
//!
//! It keeps a running Fourier sum of the error (input less output) at three or four frequencies in the audio band, bit by bit, and picks every word so that all the sums stay small. A sum that never grows
//! means no lasting error at that frequency, which is the quiet band. Because the sums take in every bit at its own time, the shape of a pulse is corrected along with its height.
//! The derivation is in docs/dsp/dsd-words-notes.md.
// SOURCE: own | docs/dsp/dsd-words-notes.md "Running Fourier sums"
// SOURCE: public | the aim, to correct the shape of pulses inside the noise-shaping loop, is P. G. Craven's: US patent 5,784,017 (priority 1991, granted 1998-07-21, expired), description around figs 7 to 11, https://patents.google.com/patent/US5784017A, docs/research/dsp/13-frontier-optimal-reconstruction/frontier-quantisation.md section 5. He feeds back the first moments of each pulse; our sums hold the exact effect instead

use crate::dither::Dither;
use crate::Spec;
use crate::shape::{Bank, Loop, Shape, MODES};
use crate::words::Words;
use dsp_api::{Kept, Modulator};

/// Highest input level that is passed on. Louder input is clipped here and counted.
// SOURCE: public | Scarlet Book part 2, annex D.3.1, via docs/research/dsp/07-delta-sigma-dsd/dsd-format-and-processing.md: any 28 bits may hold 4 to 24 ones, thus 20/28 of full scale, +3.1 dBFS
// SOURCE: own | docs/dsp/dsd-words-notes.md "Overload": every loop holds this level without a drop; at 1.5 `seven-double-deep` does not
pub const CEILING: f64 = 40.0 / 28.0;

/// Input 1.0 is 0 dBFS and becomes half of the largest level a stream of bits can hold.
// SOURCE: common | the usual reference level of DSD, 50 % modulation; here as in dsp-dsd-compensated
const FULL_SCALE: f64 = 0.5;

/// What the loop does when it is driven too hard: it steps down a ladder of calmer loops, and climbs back when it can.
#[derive(Clone, Copy, Debug)]
pub struct Ladder {
    /// Number of loops, the normal one included.
    pub rungs: usize,
    /// Factor on the frequencies of the poles from rung to rung.
    pub ratio: f64,
    /// Time on a rung before the next try to climb, in periods of the lowest pole frequency.
    pub stay: f64,
    /// How far beyond its outermost levels the quantiser may be driven before the loop steps down.
    pub margin: f64,
    /// From this rung on, a word may leave out its edges.
    pub free: usize,
}

/// The sums are dropped if the wanted level still leaves this range on the calmest rung. With input inside `CEILING` this was never seen.
// SOURCE: public | docs/research/dsp/07-delta-sigma-dsd/one-bit-stability-and-nonidealities.md section 4 (reset of the state on overload; its table finds thresholds of 2 to 5 good), after A. J. Magrath, PhD thesis, King's College London, 1996, section 2.5.1
const RESET_LEVEL: f64 = 5.0;

/// One rung: the weights that read the wanted level from the sums.
#[derive(Clone, Copy)]
struct Reader {
    read: (Bank, Bank),
    direct: f64,
}

/// One channel. `W` says how levels are written as bits.
pub struct WordLoop<W: Words> {
    turn: (Bank, Bank),
    enter: Vec<(Bank, Bank)>,
    /// What each possible word takes out of the sums.
    leave: Vec<(Bank, Bank)>,
    rungs: Vec<Reader>,
    /// Words to stay on a rung before stepping back up.
    stay: u32,
    trip: f64,
    free: usize,
    dither_width: f64,
    quiet_extra: f64,
    quiet: f64,
    previous: f64,
    seed: u64,
    fresh: W,

    sums: (Bank, Bank),
    words: W,
    dither: Dither,
    rung: usize,
    staying: u32,
    clipping: bool,
    overloads: u64,
    calmed: u64,
}

impl<W: Words> WordLoop<W> {
    /// Channels need different seeds.
    pub fn new(spec: &Spec, bit_rate: f64, words: W, seed: u64) -> Self {
        let (shape, ladder) = (spec.shape_at(bit_rate), &spec.ladder);
        let loops: Vec<Loop> = (0..ladder.rungs as i32)
            .map(|k| Shape { calm: shape.calm * ladder.ratio.powi(k), ..shape }.design(bit_rate, W::BITS))
            .collect();
        // The rungs differ in their poles only. `turn` and `enter` depend on the zeros, which they share.
        let Loop { turn, enter, .. } = loops[0].clone();
        let leave = (0..1usize << W::BITS)
            .map(|word| {
                let mut sum = (Bank::default(), Bank::default());
                for (n, enter) in enter.iter().enumerate() {
                    let level = if word >> (W::BITS - 1 - n) & 1 == 1 { 1.0 } else { -1.0 };
                    add(&mut sum, level, enter);
                }
                sum
            })
            .collect();
        let step = 2.0 / W::BITS as f64;
        let lowest = shape.bends.iter().fold(f64::MAX, |low, bend| low.min(bend.0)) * shape.scale;
        let stay = (ladder.stay * bit_rate / W::BITS as f64 / lowest).ceil() as u32;
        WordLoop {
            turn,
            enter,
            leave,
            rungs: loops.iter().map(|l| Reader { read: l.read, direct: l.direct }).collect(),
            stay,
            trip: 1.0 + step / 2.0 + ladder.margin,
            free: ladder.free,
            dither_width: spec.dither * step,
            // SOURCE: own | docs/dsp/dsd-words-notes.md "Quiet two-bit words". One step at rest on the two shapes with persistent lines.
            quiet_extra: if matches!(spec.name, "seven-double" | "seven-steady") && spec.dither > 0.0 {
                (1.0 - spec.dither).max(0.0) * step
            } else { 0.0 },
            quiet: 1.0,
            previous: 0.0,
            seed,
            fresh: words.clone(),
            sums: Default::default(),
            words,
            dither: Dither::new(seed),
            rung: 0,
            staying: 0,
            clipping: false,
            overloads: 0,
            calmed: 0,
        }
    }

    /// Words decided on a calmer rung since the last reset. Not an error: the noise floor was higher for that long.
    pub fn calmed(&self) -> u64 {
        self.calmed
    }

    /// Input that is too loud or not a number. One stretch of it counts once.
    #[cold]
    fn tame(&mut self, input: &mut [f64; 8]) {
        self.overloads += !self.clipping as u64;
        self.clipping = true;
        for x in input {
            *x = if x.is_nan() { 0.0 } else { x.clamp(-CEILING, CEILING) };
        }
    }

    #[inline(always)]
    fn word(&mut self, input: &[f64], width: f64) -> usize {
        // Turn the sums on by one word and take in the input, each bit at its own time.
        let mut sums = (Bank::default(), Bank::default());
        for m in 0..MODES {
            sums.0[m] = self.sums.0[m] * self.turn.0[m] - self.sums.1[m] * self.turn.1[m];
            sums.1[m] = self.sums.0[m] * self.turn.1[m] + self.sums.1[m] * self.turn.0[m];
        }
        let mut mean = 0.0;
        for (x, enter) in input.iter().zip(&self.enter) {
            add(&mut sums, *x, enter);
            mean += x;
        }
        mean /= W::BITS as f64;

        let mut want = level(&self.rungs[self.rung], &sums, mean);
        if self.rung > 0 {
            self.calmed += 1;
            self.staying -= 1;
            if self.staying == 0 {
                self.rung -= 1;
                self.staying = self.stay;
            }
        }
        // written this way round so that a NaN does not get through
        if !(want.abs() <= self.trip) {
            want = self.calm(&mut sums, mean);
        }

        // SOURCE: public | S. P. Lipshitz, R. A. Wannamaker, J. Vanderkooy, "Quantization and Dither: A Theoretical Survey", JAES 40(5), 1992: uniform dither one step wide makes the mean error zero
        let word = self.words.choose(want + width * self.dither.uniform(), self.rung >= self.free);
        let leave = &self.leave[word];
        for m in 0..MODES {
            self.sums.0[m] = sums.0[m] - leave.0[m];
            self.sums.1[m] = sums.1[m] - leave.1[m];
        }
        word
    }

    /// Overload: step to calmer rungs until the wanted level is in reach. The sums are the same for every rung, so nothing is lost and nothing clicks.
    // SOURCE: own | docs/dsp/dsd-words-notes.md "Overload". Moving the poles by level is known: Yu 1992, as reported by A. J. Magrath, PhD thesis, King's College London, 1996, section 2.5.1. Sums that do not depend on the poles, so that nothing jumps, are our addition
    #[cold]
    fn calm(&mut self, sums: &mut (Bank, Bank), mean: f64) -> f64 {
        while self.rung + 1 < self.rungs.len() {
            self.rung += 1;
            self.staying = self.stay;
            let want = level(&self.rungs[self.rung], sums, mean);
            if want.abs() <= self.trip {
                return want;
            }
        }
        let want = level(&self.rungs[self.rung], sums, mean);
        if want.abs() <= RESET_LEVEL {
            return want;
        }
        self.overloads += 1;
        *sums = Default::default();
        mean
    }

    #[inline(always)]
    fn run(&mut self, input: &[f64], output: &mut [u8]) {
        for (x, out) in input.chunks_exact(8).zip(output) {
            // SOURCE: own | docs/dsp/dsd-words-notes.md "Small inputs". Ignore magnitudes below 2^-256 before floating-point arithmetic.
            const TINY: u64 = (1023 - 256) << 52;
            let mut x: [f64; 8] = std::array::from_fn(|n| if x[n].abs().to_bits() < TINY { 0.0 } else { x[n] });
            // written this way round so that a NaN counts as too loud
            if x.iter().fold(0, |bad, v| bad + !(v.abs() <= CEILING) as u32) > 0 {
                self.tame(&mut x);
            } else {
                self.clipping = false;
            }
            let x = x.map(|v| v * FULL_SCALE);
            // SOURCE: own | docs/dsp/dsd-words-notes.md "Quiet two-bit words". One decision per byte, independent of caller blocks.
            let mut width = self.dither_width;
            if W::BITS == 2 && self.quiet_extra > 0.0 {
                let peak = x.iter().fold(0.0_f64, |p, v| p.max(v.abs()));
                // SOURCE: own | docs/dsp/dsd-words-notes.md "Quiet two-bit words". Half a turn of drift over the rise time.
                let slow = (x[7] - self.previous).abs() < 1.0 / (1 << 24) as f64;
                self.previous = x[7];
                self.quiet = if slow && peak < 1.0 / 256.0 { (self.quiet + 1.0 / 2048.0).min(1.0) } else { 0.0 };
                width += self.quiet * self.quiet_extra;
            }
            let mut byte = 0;
            for word in x.chunks_exact(W::BITS) {
                byte = byte << W::BITS | self.word(word, width);
            }
            *out = byte as u8;
        }
    }

    /// The same code, compiled for processors with 256-bit vectors. Rust does not fuse products and sums on its own, so the output is the same to the bit.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    fn run_avx2(&mut self, input: &[f64], output: &mut [u8]) {
        self.run(input, output)
    }
}

#[inline(always)]
fn add(sums: &mut (Bank, Bank), x: f64, enter: &(Bank, Bank)) {
    for m in 0..MODES {
        sums.0[m] += x * enter.0[m];
        sums.1[m] += x * enter.1[m];
    }
}

/// The level the next word should have.
// SOURCE: own | docs/dsp/dsd-words-notes.md "From sums to a level"
#[inline(always)]
fn level(reader: &Reader, sums: &(Bank, Bank), mean: f64) -> f64 {
    let mut parts = Bank::default();
    for m in 0..MODES {
        parts[m] = sums.0[m] * reader.read.0[m] + sums.1[m] * reader.read.1[m];
    }
    mean * reader.direct + ((parts[0] + parts[1]) + (parts[2] + parts[3]))
}

/// All that changes in a [`WordLoop`] while it runs.
#[derive(Clone)]
struct Moment<W> {
    sums: (Bank, Bank),
    words: W,
    dither: Dither,
    rung: usize,
    staying: u32,
    clipping: bool,
    levels: (f64, f64),
    counts: (u64, u64),
}

impl<W: Words + 'static> Modulator for WordLoop<W> {
    fn process(&mut self, input: &[f64], output: &mut [u8]) {
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("avx2") {
            // SAFETY: the processor has just been asked.
            return unsafe { self.run_avx2(input, output) };
        }
        self.run(input, output)
    }

    fn reset(&mut self) {
        self.sums = Default::default();
        self.words = self.fresh.clone();
        self.dither = Dither::new(self.seed);
        self.rung = 0;
        self.staying = 0;
        self.clipping = false;
        self.quiet = 1.0;
        self.previous = 0.0;
        self.overloads = 0;
        self.calmed = 0;
    }

    /// Stretches of input that had to be clipped or were not numbers, plus drops of the sums.
    fn overloads(&self) -> u64 {
        self.overloads
    }

    fn save(&self, place: &mut Kept) -> bool {
        let now = Moment {
            sums: self.sums,
            words: self.words.clone(),
            dither: self.dither.clone(),
            rung: self.rung,
            staying: self.staying,
            clipping: self.clipping,
            levels: (self.quiet, self.previous),
            counts: (self.overloads, self.calmed),
        };
        place.put(&now, |kept, now| *kept = now.clone())
    }

    fn restore(&mut self, kept: &Kept) -> bool {
        let Some(kept) = kept.get::<Moment<W>>() else { return false };
        (self.sums, self.words, self.dither) = (kept.sums, kept.words.clone(), kept.dither.clone());
        (self.rung, self.staying, self.clipping) = (kept.rung, kept.staying, kept.clipping);
        ((self.quiet, self.previous), (self.overloads, self.calmed)) = (kept.levels, kept.counts);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::by_name;
    use crate::words::{Edge, Pulse};

    /// `process` picks the code for the processor at hand. It must not matter which.
    #[test]
    fn plain_and_vector_code_give_the_same_bits() {
        let spec = by_name("seven-pulse").unwrap();
        let input: Vec<f64> = (0..1 << 18).map(|k| 1.42 * (k as f64 * 1e-3).sin()).collect();
        let (mut a, mut b) = (vec![0; input.len() / 8], vec![0; input.len() / 8]);
        WordLoop::new(spec, spec.rate, Pulse::default(), 1).run(&input, &mut a);
        WordLoop::new(spec, spec.rate, Pulse::default(), 1).process(&input, &mut b);
        assert!(a == b);
    }

    /// The last resort, reached here by breaking the sums on purpose.
    #[test]
    fn broken_sums_are_dropped_and_forgotten() {
        for bad in [1e30, f64::NAN, f64::INFINITY] {
            let mut m = WordLoop::new(by_name("seven-edge").unwrap(), 45_158_400.0, Edge::default(), 1);
            m.sums.0[1] = bad;
            let mut out = [0; 1 << 13];
            m.process(&[0.5; 1 << 16], &mut out);
            assert_eq!(m.overloads(), 1, "{bad}");
            let mean = out[4096..].iter().map(|b| b.count_ones()).sum::<u32>() as f64 / 16_384.0 - 1.0;
            assert!((mean - 0.25).abs() < 1e-3, "{bad}: {mean}");
        }
    }
}
