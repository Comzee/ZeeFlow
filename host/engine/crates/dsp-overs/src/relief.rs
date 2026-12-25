// SPDX-License-Identifier: MIT
//! One channel's look-ahead, and the pulses that keep it within its limit.
//!
//! The task is a convex one with one answer: the least energy of `c`, made of pulses only, so that no sample of `x + c` passes the limit. Its dual has
//! one unknown per place where `x + c` touches the limit, a push that is never negative. `find` looks for the peaks that are over, `settle` solves
//! for the pushes of all of them together and changes the waveform once; the two take turns until nothing is over.
// SOURCE: public | the method (dual of a quadratic program, one unknown at a time): C. Hildreth, "A quadratic programming procedure", Naval Research
// Logistics Quarterly 4, 1957; exchanging the points as in Remez' algorithm is textbook. The task and the pulse: own, docs/dsp/overs.md

/// More places than this at a time are too many: the level goes down instead.
const MOST_POINTS: usize = 256;
/// A peak that is over by less counts as within the limit. The smooth gain takes this off, 0.004 dB at most; cut off, it could be heard: a plateau of
/// loud bass has it for milliseconds, and nothing at 5 kHz that would mask the edges.
const HAIR: f64 = 5e-4;
/// The pushes aim so far under the limit, so that the last round leaves nothing over. But never below full scale itself: a clipped master stands there
/// for milliseconds on end, and no pulse above hearing can lower a plateau.
// SOURCE: own | docs/dsp/overs-notes.md "Never aim below full scale"
const AIM: f64 = 0.9985;
/// A push may settle to so much of the limit.
const FINE: f64 = 1e-3;
/// Sweeps over the points in one round, and how far each step goes past its goal, which is faster where the points stand close.
const SWEEPS: usize = 30;
const STRETCH: f64 = 1.5;
/// Two points further apart than this share of a pulse's reach do not see each other while the pushes are worked out; the waveform has the whole pulse.
const NEAR: f64 = 0.5;

/// The pulse as the solver needs it.
pub struct Pulse {
    half: Vec<f64>,
    whole: Vec<f64>,
    /// Energy of a sum of pulses = this times sum of push x (what the sum takes off there).
    energy: f64,
}

impl Pulse {
    pub fn new(half: Vec<f64>) -> Pulse {
        let whole: Vec<f64> = half.iter().skip(1).rev().chain(&half).copied().collect();
        let energy = whole.iter().map(|k| k * k).sum();
        Pulse { half, whole, energy }
    }
    /// So many samples to either side of the middle.
    pub fn reach(&self) -> usize { self.half.len() - 1 }
}

#[derive(Clone, Copy)]
struct Point {
    at: usize,
    /// +1 or -1: the side on which it touches.
    side: f64,
    push: f64,
    /// The push that is in the waveform already, and what it was when the newest step came in.
    applied: f64,
    before: f64,
}

/// What the solver has spent, in units of about a nanosecond, and what it has: it stops in the middle of a round when that is gone.
pub struct Work { pub spent: f64, pub has: f64 }

impl Work {
    fn is_gone(&self) -> bool { self.spent > self.has }
}

pub struct Channel {
    step: usize,
    ceiling: f64,
    /// Samples ahead that are known.
    known: usize,
    reach: usize,
    /// The music, and the music with its pulses. Behind `known` there are only the tails of pulses.
    x: Vec<f64>,
    y: Vec<f64>,
    start: usize,
    /// From here on, counted from `start`, no pulse has touched `y`.
    touched: usize,
    points: Vec<Point>,
    left: Vec<f64>,
    /// For each point: the first of its neighbours, one behind the last, and where its row begins, once it has one.
    rows: Vec<(usize, usize, usize)>,
    matrix: Vec<f64>,
    pub crowded: bool,
}

/// Steps of room in the buffers, so that they are moved back only now and then.
const ROOM: usize = 24;

impl Channel {
    pub fn new(step: usize, steps: usize, reach: usize, ceiling: f64) -> Channel {
        let known = step * steps;
        Channel {
            step, ceiling, known, reach, x: vec![0.0; known + ROOM * step], y: vec![0.0; known + ROOM * step + reach], start: 0, touched: 0,
            points: Vec::with_capacity(2 * MOST_POINTS), left: vec![0.0; MOST_POINTS], rows: Vec::with_capacity(MOST_POINTS),
            matrix: if reach > 0 { Vec::with_capacity(MOST_POINTS * MOST_POINTS) } else { Vec::new() }, crowded: false,
        }
    }

    /// The oldest step leaves and a new one comes in. Returns the new one's peak.
    pub fn take(&mut self, input: &[f64]) -> f64 {
        let step = self.step;
        if self.start + self.known + step > self.x.len() {
            self.x.copy_within(self.start.., 0);
            let tail = self.known + self.reach;
            self.y.copy_within(self.start..self.start + tail, 0);
            self.y[tail..].fill(0.0);
            self.start = 0;
        }
        self.start += step;
        self.touched = self.touched.saturating_sub(step);
        for p in &mut self.points { p.at = p.at.wrapping_sub(step); }
        // A pulse that would reach back into what has left stays as it is.
        let reach = self.reach;
        self.points.retain(|p| p.at >= reach && p.at < usize::MAX / 2);
        let first = self.start + self.known - step;
        self.x[first..first + step].copy_from_slice(input);
        let new = &mut self.y[first..first + step];
        let old = self.touched.saturating_sub(self.known - step).min(step);
        new[..old].iter_mut().zip(input).for_each(|(y, x)| *y += x);
        new[old..].copy_from_slice(&input[old..]);
        largest(input)
    }

    /// The largest mean of the music with these weights, of the means that end in the newest step. Only where the music is near its limit.
    pub fn mean_peak(&self, weights: &[f64], limit: f64) -> f64 {
        let n = weights.len();
        let x = &self.x[self.start..self.start + self.known];
        (self.known.saturating_sub(self.step + n)..=self.known.saturating_sub(n)).step_by((n / 16).max(1))
            .filter(|&at| at + n <= self.known && x[at + n / 2].abs() > 0.98 * limit)
            .map(|at| x[at..at + n].iter().zip(weights).map(|(x, w)| x * w).sum::<f64>().abs())
            .fold(0.0, f64::max)
    }

    /// The oldest step as it is now; it can not change any more.
    pub fn oldest(&self) -> &[f64] { &self.y[self.start..self.start + self.step] }

    /// The largest push. They run away where the pulses are asked for what they can not do.
    pub fn push(&self) -> f64 { self.points.iter().fold(0.0, |a, p| a.max(p.push)) }

    pub fn is_idle(&self) -> bool { self.points.is_empty() }

    /// Adds the peaks that are over their step's limit to the points. `true`: there are some.
    /// The newest `later` samples wait: of these it is not known yet how much only a lower level can do.
    pub fn find(&mut self, limits: &[f64], later: usize, work: &mut Work) -> bool {
        const PIECE: usize = 32;
        let y = &self.y[self.start..self.start + self.known];
        let (old, mut some, mut next) = (self.points.len(), false, 0);
        self.crowded = false;
        let mut at = self.reach.max(1);
        let end = self.known - 1 - later.min(self.known - 1);
        while at < end {
            let limit = limits[at / self.step] * (1.0 + HAIR);
            let stop = (at + PIECE).min(end).min((at / self.step + 1) * self.step);
            if largest(&y[at..stop]) > limit {
                for i in at..stop {
                    let top = y[i].abs();
                    if top > limit && top >= y[i - 1].abs() && top >= y[i + 1].abs() {
                        some = true;
                        while next < old && self.points[next].at < i { next += 1; }
                        if next < old && self.points[next].at == i { continue }
                        if self.points.len() == MOST_POINTS { self.crowded = true; continue }
                        self.points.push(Point { at: i, side: 1f64.copysign(y[i]), push: 0.0, applied: 0.0, before: 0.0 });
                    }
                }
            }
            at = stop;
        }
        if self.points.len() > old { self.points.sort_unstable_by_key(|p| p.at); }
        work.spent += self.known as f64 * 0.2;
        some
    }

    /// By how much the waveform is over what each step may have at most, as a ratio: its limit, or the peak that the music has there anyway.
    pub fn over(&self, limits: &[f64], peaks: &[f64], work: &mut Work) -> f64 {
        work.spent += self.known as f64 * 0.2;
        let steps = self.y[self.start..self.start + self.known].chunks_exact(self.step);
        steps.zip(limits.iter().zip(peaks)).fold(0.0, |m, (y, (limit, peak))| m.max(largest(y) / limit.max(*peak)))
    }

    /// Solves for the pushes of all points together, and puts the pulses into the waveform.
    pub fn settle(&mut self, limits: &[f64], pulse: &Pulse, work: &mut Work) {
        let (n, reach) = (self.points.len(), self.reach);
        if n == 0 { return }
        let y = &self.y[self.start..];
        self.rows.clear();
        self.matrix.clear();
        let near = ((reach as f64 * NEAR) as usize).min(reach);
        let (mut first, mut behind) = (0, 0);
        for (i, p) in self.points.iter().enumerate() {
            while p.at - self.points[first].at > near { first += 1; }
            while behind < n && self.points[behind].at <= p.at + near { behind += 1; }
            self.rows.push((first, behind, usize::MAX));
            self.left[i] = p.side * y[p.at] - (AIM * limits[p.at / self.step]).max(self.ceiling);
        }
        let fine = FINE * limits[0];
        work.spent += n as f64 * 3.0;
        let mut sweeps = 0;
        while sweeps < SWEEPS && !work.is_gone() {
            sweeps += 1;
            let (mut changed, made) = (0, self.matrix.len());
            let mut still = false;
            for i in 0..n {
                let p = self.points[i];
                let push = (p.push + STRETCH * self.left[i]).max(0.0);
                let more = push - p.push;
                // A point that stands well costs nothing: its row is not even made.
                if more.abs() < fine && push > 0.0 || more == 0.0 { continue }
                still = true;
                self.points[i].push = push;
                let (first, behind, mut row) = self.rows[i];
                if row == usize::MAX {
                    row = self.matrix.len();
                    self.matrix.extend(self.points[first..behind].iter().map(|q| p.side * q.side * pulse.half[p.at.abs_diff(q.at)]));
                    self.rows[i].2 = row;
                }
                changed += behind - first;
                let row = &self.matrix[row..row + behind - first];
                self.left[first..behind].iter_mut().zip(row).for_each(|(l, g)| *l -= g * more);
            }
            work.spent += n as f64 + (self.matrix.len() - made) as f64 * 2.0 + changed as f64 * 0.4;
            if !still { break }
        }
        self.apply(pulse, work);
    }

    /// The step is done: this is what `undo` goes back to.
    pub fn keep(&mut self) {
        self.points.retain(|p| p.push > 0.0);
        for p in &mut self.points { p.before = p.push; }
    }

    /// Takes back what was done since the newest step came in. The pulses of before were within every bound, and those that are on their way out
    /// already need the others: to drop them all would leave some without the ones that balance them.
    pub fn undo(&mut self, pulse: &Pulse, work: &mut Work) {
        for p in &mut self.points { p.push = p.before; }
        self.apply(pulse, work);
    }

    /// Takes back every pulse that can still change.
    pub fn clear(&mut self, pulse: &Pulse, work: &mut Work) {
        for p in &mut self.points { (p.push, p.before) = (0.0, 0.0); }
        self.apply(pulse, work);
    }

    /// Brings the waveform up to date with the pushes.
    fn apply(&mut self, pulse: &Pulse, work: &mut Work) {
        let (y, reach, mut pulses) = (&mut self.y[self.start..], self.reach, 0);
        for p in &mut self.points {
            let more = p.side * (p.push - p.applied);
            if more == 0.0 { continue }
            p.applied = p.push;
            pulses += 1;
            self.touched = self.touched.max(p.at + reach + 1);
            y[p.at - reach..=p.at + reach].iter_mut().zip(&pulse.whole).for_each(|(y, k)| *y -= more * k);
        }
        work.spent += pulses as f64 * pulse.whole.len() as f64 * 0.4;
        self.points.retain(|p| p.push > 0.0 || p.before > 0.0);
    }

    /// Mean square of the pulses over what is known, for a limit of 1.
    pub fn ultrasound(&self, pulse: &Pulse, limit: f64) -> f64 {
        let (x, y) = (&self.x[self.start..], &self.y[self.start..]);
        pulse.energy * self.points.iter().map(|p| (p.push / limit) * (p.side * (x[p.at] - y[p.at]) / limit)).sum::<f64>().max(0.0) / self.known as f64
    }

    pub fn reset(&mut self) {
        self.x.fill(0.0);
        self.y.fill(0.0);
        self.points.clear();
        (self.start, self.touched, self.crowded) = (0, 0, false);
    }
}

/// Largest magnitude, 0 for an empty slice. Eight lanes, because the compiler may not reorder floating-point work by itself.
#[inline]
pub fn largest(x: &[f64]) -> f64 {
    let max = |a: f64, b: f64| if a > b { a } else { b };
    let (eight, rest) = x.as_chunks::<8>();
    let mut tops = [0.0; 8];
    for c in eight { for i in 0..8 { tops[i] = max(tops[i], c[i].abs()); } }
    tops.iter().chain(rest).fold(0.0, |a, b| max(a, b.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pulse::PULSE;

    /// The same task by the slowest and simplest way there is: one unknown for every sample and side, one at a time, the full pulse every time, until
    /// nothing moves. Its only liberty: it leaves the samples in peace that never come near the limit.
    fn exactly(x: &[f64], half: &[f64], limit: f64) -> Vec<f64> {
        let reach = half.len() - 1;
        let (mut y, mut push) = (x.to_vec(), vec![0.0f64; x.len()]);
        for _ in 0..20_000 {
            let mut most = 0.0f64;
            for i in reach..x.len() - reach {
                if y[i].abs() < 0.9 * limit && push[i] == 0.0 { continue }
                let side = 1f64.copysign(x[i]);
                let more = (push[i] + side * y[i] - limit).max(0.0) - push[i];
                if more == 0.0 { continue }
                push[i] += more;
                most = most.max(more.abs());
                for (k, h) in half.iter().enumerate() {
                    y[i + k] -= side * more * h;
                    if k > 0 { y[i - k] -= side * more * h; }
                }
            }
            if most < 1e-9 { break }
        }
        y
    }

    #[test]
    fn it_finds_the_one_answer() {
        for (rate, top, ceiling) in [(352_800.0, 88_200.0, 1.0), (352_800.0, 352_800.0, 1.0), (705_600.0, 705_600.0, 0.5)] {
            let shape = PULSE.below_half(top).unwrap().half(rate);
            let pulse = Pulse::new(shape.clone());
            let (reach, step, steps) = (pulse.reach(), (rate / 2000.0) as usize, 8);
            let n = step * steps;
            // Four tones that meet at +2 dB for a moment and are soft at both ends, where the two ways may not look for the same peaks.
            let middle = (n / 2) as f64;
            let x: Vec<f64> = (0..n).map(|i| {
                let t = (i as f64 - middle) / rate;
                ceiling * (-(t * 1500.0).powi(2)).exp() * [2000.0, 5000.0, 9000.0, 13_000.0].iter().map(|hz| 0.315 * (std::f64::consts::TAU * hz * t).cos()).sum::<f64>()
            }).collect();
            assert!(largest(&x) > 1.2 * ceiling);
            let mut c = Channel::new(step, steps, reach, ceiling);
            for x in x.chunks_exact(step) { c.take(x); }
            // With the 0.02 dB of room that the limiter gives after a few rounds, so that the pushes have something to aim for.
            let limit = 1.0023 * ceiling;
            let limits = vec![limit; steps];
            let mut work = Work { spent: 0.0, has: 1e12 };
            let rounds = (0..24).take_while(|_| { let some = c.find(&limits, 0, &mut work); if some { c.settle(&limits, &pulse, &mut work); } some }).count();
            assert!(rounds < 24);
            let mine = &c.y[c.start..c.start + n];
            let best = exactly(&x, &shape, (AIM * limit).max(ceiling));
            let energy = |y: &[f64]| y.iter().zip(&x).map(|(y, x)| (y - x).powi(2)).sum::<f64>();
            let tops = [largest(&mine[reach..n - reach]) / limit, largest(&best[reach..n - reach]) / (AIM * limit).max(ceiling)];
            assert!(tops[0] <= 1.0 + HAIR && tops[1] <= 1.0 + 2e-4, "{rate} Hz: {tops:?}");
            // The hair makes it cheaper than the exact answer, coarse steps make it dearer.
            let ratio = energy(mine) / energy(&best);
            assert!((0.97..1.03).contains(&ratio), "{rate} Hz: {ratio} times the least energy");
            // The least energy is the bottom of a bowl: an answer with 3 % more is, squared and summed, at most those 3 % away. What is summed over the
            // samples of a band-limited difference bounds each one of them, by the energy of the pulse (Cauchy and Schwarz).
            let apart = mine.iter().zip(&best).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
            let most = (0.03 * energy(&best) / pulse.energy).sqrt();
            // That is the bound of theory. Measured are 0.014 to 0.060 of the ceiling; more than 0.07 would mean that something has changed.
            assert!(apart < most.min(0.07 * ceiling), "{rate} Hz: up to {apart} apart, {most} allowed");
            // And the way back is the way there.
            c.undo(&pulse, &mut work);
            assert!(c.y[c.start..c.start + n].iter().zip(&x).all(|(y, x)| (y - x).abs() < 1e-12));
        }
    }
}
