// SPDX-License-Identifier: MIT
//! What a good correction is, as one number with its slope and its bend.
//!
//! The number adds squares of decibels: at every place, for the left loudspeaker alone, the right one alone and the same music in
//! both (which most bass is), the distance from the wanted level in third octaves and, with less weight, in twelfths; the time the
//! room's resonances still sound; and small terms that keep the filter modest. Places and drives have weights, so the worst place
//! can be given more.
//!
//! All level terms depend on the filters only through their complex logarithm at the 47 points of the grid. So slope and bend are
//! made there once, whatever the number of bands, and the bands project them.

use crate::poles::Mode;
use crate::spectrum::band;
use num_complex::Complex64 as C;
use std::f64::consts::{LN_10, PI};

/// Points of the grid: twelfths of an octave from 20 to 285 Hz.
pub const N: usize = 47;
pub fn grid(k: usize) -> f64 {
    20.0 * 2f64.powf(k as f64 / 12.0)
}
/// Third octaves from 20 to 250 Hz, each of four points.
pub const THIRDS: usize = 12;
pub fn third(t: usize) -> f64 {
    1000.0 * 2f64.powf((t as f64 - 17.0) / 3.0)
}
fn points(t: usize) -> std::ops::Range<usize> {
    let first = (0..N).find(|k| (grid(*k) / third(t)).log2() > -1.0 / 6.0 + 1e-9).unwrap_or(0);
    first..(0..N).rposition(|k| (grid(k) / third(t)).log2() < 1.0 / 6.0 - 1e-9).map_or(first, |k| k + 1)
}

const SIZE: usize = 4 * N;
const K10: f64 = 10.0 / LN_10;
const TO_DB: f64 = 20.0 / LN_10;
/// The gain in dB times this is the logarithm of the root of the gain.
pub const LN: f64 = LN_10 / 40.0;

/// Weights and limits. They were chosen on 10 invented rooms and checked on 18 others.
// SOURCE: own | docs/dsp/room-notes.md "The target and its weights"; design/robust.py makes the tables again
#[derive(Clone, Debug)]
pub struct Weights {
    pub drives: [f64; 3],
    pub fine: f64,
    /// Below the wanted level a twelfth of an octave counts a little less than above it: a peak is heard more easily than a dip.
    pub dip: f64,
    /// From this many dB under the wanted level on a dip no longer leads the way: no filter can fill it.
    pub deep: f64,
    pub ring: f64,
    pub own_ring: f64,
    pub anchor: f64,
    pub over: f64,
    pub few: f64,
    pub image: f64,
    pub worst: f64,
    /// Seconds a resonance at 63 Hz may sound until it is 30 dB under the wanted level.
    pub goal: f64,
}
impl Default for Weights {
    fn default() -> Weights {
        Weights { drives: [1.0, 1.0, 1.4], fine: 0.4, dip: 0.8, deep: 12.0, ring: 0.5, own_ring: 0.1, anchor: 3.0, over: 1.0, few: 0.03, image: 1.0, worst: 0.5, goal: 0.25 }
    }
}
/// Longer in the deep bass, where the ear is slower.
// SOURCE: own | slope after published thresholds for the decay of low modes, quoted from memory: docs/dsp/room-notes.md "What is heard"
pub fn goal(w: &Weights, f: f64) -> f64 {
    (w.goal * (63.0 / f).powf(0.8)).clamp(0.6 * w.goal, 1.8 * w.goal)
}
pub const FALL_DB: f64 = 30.0;

/// One band of the equaliser: the `peak` of a tone setup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// 0 is the left loudspeaker, 1 the right one.
    pub side: usize,
    pub ln_hz: f64,
    pub ln_q: f64,
    pub gain_db: f64,
    /// For a band that belongs to a resonance: the logarithm of the resonance's own Q. The band's zero stays on the pole of the
    /// room, so the old ringing is gone whatever the gain; the gain only says how fast the new pole dies away.
    pub tied: Option<f64>,
}
impl Band {
    pub fn hz(&self) -> f64 {
        self.ln_hz.exp()
    }
    pub fn q(&self) -> f64 {
        self.ln_q.exp()
    }
    /// The band's zero on the pole of `mode`, its own pole faster by `gain_db`.
    pub fn on(mode: &Mode, side: usize, gain_db: f64) -> Band {
        let w = 2.0 * PI * mode.hz;
        let size = w.hypot(mode.damping);
        let tied = (size / (2.0 * mode.damping)).ln();
        Band { side, ln_hz: (size / (2.0 * PI)).ln(), ln_q: tied + LN * gain_db, gain_db, tied: Some(tied) }
    }
    /// Logarithm of the complex gain at the complex frequency `s` (hertz; i f for a tone), and its slopes by ln f, ln Q and gain.
    // SOURCE: public | the peak of R. Bristow-Johnson's Audio EQ Cookbook, https://www.w3.org/TR/audio-eq-cookbook/
    pub fn log_gain(&self, s: C) -> (C, [C; 3]) {
        let a = (LN * self.gain_db).exp();
        let z = s / self.ln_hz.exp();
        let q = self.ln_q.exp();
        let (p, r) = (z * a / q, z / (a * q));
        // The last term keeps a zero right on a pole, which is what is wanted, a number.
        let num = z * z + p + 1.0 + C::new(0.0, 1e-7);
        let den = z * z + r + 1.0;
        ((num / den).ln(), [(z * z * 2.0 + r) / den - (z * z * 2.0 + p) / num, r / den - p / num, (p / num + r / den) * LN])
    }
}
/// Gain in dB of bands together, at `f` hertz.
pub fn gain_db<'a>(bands: impl IntoIterator<Item = &'a Band>, f: f64) -> f64 {
    bands.into_iter().map(|b| TO_DB * b.log_gain(C::new(0.0, f)).0.re).sum()
}
/// Complex gain of the bands of one side.
pub fn gain(bands: &[Band], side: usize, s: C) -> C {
    bands.iter().filter(|b| b.side == side).map(|b| b.log_gain(s).0).sum::<C>().exp()
}

/// The two loudspeakers at one place: bass spectra with a common time zero, and which points of the grid can be trusted.
pub struct Place<'a> {
    pub sides: [&'a [C]; 2],
    pub trusted: [[bool; N]; 2],
}

pub struct Target {
    pub weights: Weights,
    /// Powers of left and right, and the product that says how they add up, over the wanted power.
    power: Vec<([f64; N], [f64; N], [C; N])>,
    trusted: Vec<[[bool; N]; 2]>,
    pub place_weights: [Vec<f64>; 3],
    in_range: [bool; N],
    /// How far above the wanted curve a level is still right: below the loudspeakers' end the room lifts what is left, and that
    /// is bass for nothing.
    slack: [f64; N],
    /// The level that the bass is tied to: that just above it, which stays as it is. And for both loudspeakers together.
    pub level: f64,
    pub both: f64,
    /// The most the filter may add at each point.
    pub cap: [[f64; N]; 2],
    /// And how far down it may go, 0 or less.
    pub floor: [[f64; N]; 2],
    modes: Vec<Mode>,
    mode_level: Vec<f64>,
}

/// Mean power of a spectrum in a twelfth of an octave around each point.
fn on_grid(f: impl Fn(usize) -> C) -> [C; N] {
    std::array::from_fn(|k| {
        let (a, b) = band(grid(k), 1.0 / 12.0);
        (a..b).map(&f).sum::<C>() / (b - a) as f64
    })
}
pub fn db(power: f64) -> f64 {
    10.0 * power.max(1e-300).log10()
}

impl Target {
    /// `wanted`: the wanted curve in dB on the grid, `slack`: how much more is right as well. `stop`: nothing above is corrected. `boost`: the most in dB, never below
    /// `boost_from`. `together`: the times of left and right belong to each other, so that their sum is known.
    pub fn new(places: &[Place], modes: Vec<Mode>, wanted: &[f64; N], slack: &[f64; N], stop: f64, boost: f64, boost_from: f64, together: bool, weights: Weights) -> Target {
        let want = wanted.map(|d| 10f64.powf(d / 10.0));
        let power: Vec<_> = places
            .iter()
            .map(|p| {
                let l = on_grid(|k| p.sides[0][k].norm_sqr().into());
                let r = on_grid(|k| p.sides[1][k].norm_sqr().into());
                let x = on_grid(|k| p.sides[0][k] * p.sides[1][k].conj());
                (std::array::from_fn(|k| l[k].re / want[k]), std::array::from_fn(|k| r[k].re / want[k]), std::array::from_fn(|k| x[k] / want[k]))
            })
            .collect();
        let (from, to) = ((300.0 / crate::spectrum::STEP) as usize, (480.0 / crate::spectrum::STEP) as usize);
        let above = |f: &dyn Fn(&Place, usize) -> C| db(places.iter().map(|p| (from..to).map(|k| f(p, k).norm_sqr()).sum::<f64>()).sum::<f64>() / (places.len() * (to - from)) as f64);
        let single = [0, 1].map(|s| above(&|p, k| p.sides[s][k]));
        let level = 0.5 * (single[0] + single[1]);
        let both = if together { above(&|p, k| (p.sides[0][k] + p.sides[1][k]) * 0.5) - level } else { 0.0 };
        let trusted: Vec<_> = places.iter().map(|p| p.trusted).collect();
        // A boost only where every place is short of level, and only by what the best supplied one lacks.
        // SOURCE: own | docs/dsp/room-notes.md "Boosts"
        let cap = [0, 1].map(|s| {
            std::array::from_fn(|k| {
                if grid(k) < boost_from || grid(k) >= stop || !trusted.iter().all(|t| t[s][k]) {
                    return 0.0;
                }
                let near = |j: &usize| (*j as i64 - k as i64).abs() <= 2;
                let most = power.iter().map(|p| if s == 0 { &p.0 } else { &p.1 }).map(|p| db((0..N).filter(near).map(|j| p[j] * grid(j)).sum::<f64>() / (0..N).filter(near).map(grid).sum::<f64>()));
                (level - most.fold(f64::MIN, f64::max)).clamp(0.0, boost)
            })
        });
        // A cut only where some place is too loud, and no deeper than brings that place to the wanted level. Without this a cut
        // digs holes where left and right cancel each other: the sum gains, but the note is gone from one loudspeaker.
        // SOURCE: own | docs/dsp/room-notes.md "Holes"
        let floor = [0, 1].map(|s| {
            let excess: [f64; N] = std::array::from_fn(|k| {
                let of = power.iter().zip(&trusted).filter(|(_, t)| t[s][k]).map(|(p, _)| if s == 0 { p.0[k] } else { p.1[k] });
                of.map(|p| free(db(p) - level, slack[k])).fold(0.0, f64::max)
            });
            std::array::from_fn(|k| -excess[k.saturating_sub(1)..(k + 2).min(N)].iter().copied().fold(0.0, f64::max))
        });
        let mode_level = modes
            .iter()
            .map(|m| {
                let x = ((m.hz / 20.0).log2() * 12.0).clamp(0.0, (N - 1) as f64);
                let k = (x as usize).min(N - 2);
                let of = |k: usize| wanted[k] + slack[k];
                level + of(k) + (of(k + 1) - of(k)) * (x - k as f64)
            })
            .collect();
        let count = places.len();
        let mut weights = weights;
        if !together {
            weights.drives[2] = 0.0;
        }
        let size = weights.drives.iter().map(|d| d * d).sum::<f64>().sqrt();
        weights.drives.iter_mut().for_each(|d| *d /= size);
        let in_range = std::array::from_fn(|k| grid(k) < stop);
        Target { weights, power, trusted, place_weights: std::array::from_fn(|_| vec![1.0 / count as f64; count]), in_range, slack: *slack, level, both, cap, floor, modes, mode_level }
    }

    pub fn modes(&self) -> &[Mode] {
        &self.modes
    }
    /// The wanted level at resonance `i`, in dB.
    pub fn level_at(&self, i: usize) -> f64 {
        self.mode_level[i]
    }
    /// Seconds until resonance `i` has sunk 30 dB under the wanted level behind these bands, after a tone that began at the level
    /// the room gives it.
    // SOURCE: own | a filter G scales a resonance with the pole s by |G(s)|, at every place alike: docs/dsp/room-notes.md
    pub fn sounds_for(&self, i: usize, side: usize, bands: &[Band]) -> f64 {
        let m = &self.modes[i];
        let half = m.strength.len() / 2;
        let of = &m.strength[side * half..(side + 1) * half];
        let rms = (of.iter().map(|x| x * x).sum::<f64>() / half as f64).sqrt();
        let s = C::new(-m.damping / (2.0 * PI), m.hz);
        let filter: f64 = bands.iter().filter(|b| b.side == side).map(|b| TO_DB * b.log_gain(s).0.re).sum();
        ((20.0 * rms.max(1e-300).log10() + filter - self.mode_level[i] + FALL_DB) / (TO_DB * m.damping)).max(0.0)
    }

    /// Deviation in dB from the wanted level: [drive][place][third octave]; and rms of the terms that count per drive and place.
    pub fn deviations(&self, bands: &[Band], level: f64) -> Vec<Vec<[f64; THIRDS]>> {
        let gains = self.on_the_grid(bands);
        (0..3).map(|d| (0..self.power.len()).map(|p| {
            let sum = self.at_place(d, p, &gains).0;
            std::array::from_fn(|t| free(db(share(t, &sum)) - level - if d == 2 { self.both } else { 0.0 }, share(t, &self.slack)))
        }).collect()).collect()
    }
    fn on_the_grid(&self, bands: &[Band]) -> [[C; N]; 2] {
        [0, 1].map(|s| std::array::from_fn(|k| gain(bands, s, C::new(0.0, grid(k)))))
    }
    /// Power on the grid for a drive at a place, and its slopes by real and imaginary part of the logarithm of left and right.
    fn at_place(&self, drive: usize, place: usize, gains: &[[C; N]; 2]) -> ([f64; N], [[f64; N]; 4]) {
        let (a, b, x) = &self.power[place];
        let part = [[1.0, 0.0], [0.0, 1.0], [0.5, 0.5]][drive];
        let mut sum = [0.0; N];
        let mut slope = [[0.0; N]; 4];
        for k in 0..N {
            let (u, v) = (gains[0][k] * part[0], gains[1][k] * part[1]);
            let (ua, vb, c) = (u.norm_sqr() * a[k], v.norm_sqr() * b[k], u * v.conj() * x[k]);
            sum[k] = (ua + vb + 2.0 * c.re).max(1e-30);
            slope[0][k] = 2.0 * (ua + c.re);
            slope[1][k] = -2.0 * c.im;
            slope[2][k] = 2.0 * (vb + c.re);
            slope[3][k] = 2.0 * c.im;
        }
        (sum, slope)
    }

    /// The level terms: their sum, slope and bend by the logarithms on the grid and by the level.
    fn level_part(&self, gains: &[[C; N]; 2], level: f64, out: &mut Bend, per_place: &mut [Vec<f64>; 3]) -> f64 {
        let w = &self.weights;
        let used = self.in_range.iter().filter(|u| **u).count() as f64;
        let thirds: Vec<usize> = (0..THIRDS).filter(|t| points(*t).all(|k| self.in_range[k])).collect();
        let mut cost = 0.0;
        for d in 0..3 {
            per_place[d].clear();
            for p in 0..self.power.len() {
                let weight = self.place_weights[d][p].sqrt() * w.drives[d];
                let trusted = |k: usize| match d {
                    0 | 1 => self.trusted[p][d][k],
                    _ => self.trusted[p][0][k] && self.trusted[p][1][k],
                };
                let (sum, slope) = self.at_place(d, p, gains);
                let nominal = level + if d == 2 { self.both } else { 0.0 };
                let mut here = 0.0;
                for &t in thirds.iter().filter(|t| points(**t).all(trusted)) {
                    let q = share(t, &sum);
                    let e = free(db(q) - nominal, share(t, &self.slack));
                    if e == 0.0 {
                        continue;
                    }
                    let wt = weight * if e < -w.deep { 0.4 } else { 1.0 } / (thirds.len() as f64).sqrt();
                    let r = e * wt;
                    here += r * r;
                    let range = points(t);
                    let total: f64 = range.clone().map(grid).sum();
                    let first = range.start;
                    let mut j = [[0.0; 4]; 4];
                    for k in range.clone() {
                        (0..4).for_each(|s| j[s][k - first] = K10 * slope[s][k] * grid(k) / total / q * wt);
                    }
                    let n = range.len();
                    for s in 0..4 {
                        for a in 0..n {
                            out.g[s * N + first + a] += j[s][a] * r;
                            out.h_level[s * N + first + a] -= j[s][a] * wt;
                            for s2 in 0..4 {
                                (0..n).for_each(|b| out.h[(s * N + first + a) * SIZE + s2 * N + first + b] += j[s][a] * j[s2][b]);
                            }
                        }
                    }
                    out.g_level -= r * wt;
                    out.hh_level += wt * wt;
                }
                for k in (0..N).filter(|k| self.in_range[*k] && trusted(*k)) {
                    let e = free(db(sum[k]) - nominal, self.slack[k]);
                    if e == 0.0 {
                        continue;
                    }
                    let wf = weight * w.fine / used.sqrt() * if e > 0.0 { 1.0 } else if e > -w.deep { w.dip } else { 0.0 };
                    let r = e * wf;
                    here += r * r;
                    let j: [f64; 4] = std::array::from_fn(|s| K10 * slope[s][k] / sum[k] * wf);
                    for s in 0..4 {
                        out.g[s * N + k] += j[s] * r;
                        out.h_level[s * N + k] -= j[s] * wf;
                        (0..4).for_each(|s2| out.h[(s * N + k) * SIZE + s2 * N + k] += j[s] * j[s2]);
                    }
                    out.g_level -= r * wf;
                    out.hh_level += wf * wf;
                }
                cost += here;
                per_place[d].push(here.sqrt() / weight.max(1e-9));
            }
        }
        // The limits hold for the whole curve, not for single bands: overlapping ones would add up.
        for (s, of) in gains.iter().enumerate() {
            for k in 0..N {
                let gain = TO_DB * of[k].norm().ln();
                let e = ((gain - self.cap[s][k] + 0.1).max(0.0) + (gain - self.floor[s][k]).min(0.0)) * w.over;
                if e != 0.0 {
                    let i = 2 * s * N + k;
                    cost += e * e;
                    out.g[i] += e * TO_DB * w.over;
                    out.h[i * SIZE + i] += (TO_DB * w.over).powi(2);
                }
            }
        }
        // From about 150 Hz up the ear takes the direction from what reaches it first, and that is changed by whatever differs
        // between the two filters, in level or in phase. So they are drawn together there.
        // SOURCE: own | docs/dsp/room-notes.md "The image"
        for k in (0..N).filter(|k| grid(*k) > 100.0) {
            let wi = w.image * TO_DB / used.sqrt() * (grid(k) / 100.0).log2().min(1.0);
            let ratio = gains[0][k] / gains[1][k];
            for (part, e) in [ratio.norm().ln(), ratio.arg()].into_iter().enumerate() {
                let (l, r, e) = (part * N + k, (2 + part) * N + k, e * wi);
                cost += e * e;
                out.g[l] += e * wi;
                out.g[r] -= e * wi;
                out.h[l * SIZE + l] += wi * wi;
                out.h[r * SIZE + r] += wi * wi;
                out.h[l * SIZE + r] -= wi * wi;
                out.h[r * SIZE + l] -= wi * wi;
            }
        }
        cost
    }

    /// The number, and its slope and bend by three values for each band (ln f, ln Q, gain) and the level.
    pub fn evaluate(&self, bands: &[Band], level: f64, want: Option<&mut Slopes>, per_place: &mut [Vec<f64>; 3]) -> f64 {
        let w = &self.weights;
        let count = 3 * bands.len() + 1;
        let on: Vec<[(C, [C; 3]); N]> = bands.iter().map(|b| std::array::from_fn(|k| b.log_gain(C::new(0.0, grid(k))))).collect();
        let gains: [[C; N]; 2] = [0, 1].map(|s| std::array::from_fn(|k| bands.iter().zip(&on).filter(|(b, _)| b.side == s).map(|(_, o)| o[k].0).sum::<C>().exp()));
        let mut bend = Bend::new();
        let mut cost = self.level_part(&gains, level, &mut bend, per_place);
        let mut rows: Vec<(f64, Vec<(usize, f64)>)> = Vec::new();
        for (i, m) in self.modes.iter().enumerate() {
            let s = C::new(-m.damping / (2.0 * PI), m.hz);
            for side in 0..2 {
                let late = self.sounds_for(i, side, bands) - goal(w, m.hz);
                if late > 0.0 {
                    let k = w.ring / 6f64.sqrt() / 0.1;
                    let row = bands.iter().enumerate().filter(|(_, b)| b.side == side).flat_map(|(j, b)| {
                        let d = b.log_gain(s).1;
                        (0..3).map(move |x| (3 * j + x, d[x].re * k / m.damping))
                    });
                    rows.push((k * late, row.collect()));
                }
            }
        }
        for (j, b) in bands.iter().enumerate() {
            let (q, g) = (b.q(), b.gain_db);
            // The band's own pole has the quality Q times the root of its gain. It must come to rest quickly too.
            let lasts = FALL_DB / (TO_DB * PI) * q * (LN * g).exp() / b.hz();
            let late = lasts - goal(w, b.hz());
            if late > 0.0 {
                let k = w.own_ring / 0.1;
                rows.push((k * late, vec![(3 * j, -k * lasts), (3 * j + 1, k * lasts), (3 * j + 2, k * lasts * LN)]));
            }
            // A narrow boost rings and belongs to one place: its width is held down as soon as it lifts.
            // SOURCE: own | docs/dsp/room-notes.md "Boosts"
            let narrow = b.ln_q - NARROWEST_BOOST.ln();
            if narrow > 0.0 && g > 0.0 {
                rows.push((narrow * g, vec![(3 * j + 1, g), (3 * j + 2, narrow)]));
            }
            rows.push((w.few * (g * g + 0.01).powf(0.25), vec![(3 * j + 2, w.few * 0.5 * g * (g * g + 0.01).powf(-0.75))]));
        }
        rows.push((w.anchor * (level - self.level), vec![(count - 1, w.anchor)]));
        cost += rows.iter().map(|(r, _)| r * r).sum::<f64>();
        let Some(out) = want else { return cost };
        out.reset(count);
        // The bands project the grid's slope and bend. A row of the bend reaches three points to either side.
        let mut half = vec![0.0; SIZE * count];
        for t in 0..4 {
            for k in 0..N {
                let row = &bend.h[(t * N + k) * SIZE..][..SIZE];
                let near = k.saturating_sub(3)..(k + 4).min(N);
                for (j, b) in bands.iter().enumerate() {
                    let (re, im) = (&row[2 * b.side * N..], &row[(2 * b.side + 1) * N..]);
                    for x in 0..3 {
                        half[(t * N + k) * count + 3 * j + x] = near.clone().map(|i| re[i] * on[j][i].1[x].re + im[i] * on[j][i].1[x].im).sum();
                    }
                }
                half[(t * N + k) * count + count - 1] = bend.h_level[t * N + k];
            }
        }
        for (j, b) in bands.iter().enumerate() {
            for x in 0..3 {
                let i = 3 * j + x;
                for k in 0..N {
                    let (r, m) = (2 * b.side * N + k, (2 * b.side + 1) * N + k);
                    let d = on[j][k].1[x];
                    out.g[i] += bend.g[r] * d.re + bend.g[m] * d.im;
                    (0..count).for_each(|c| out.h[i * count + c] += half[r * count + c] * d.re + half[m * count + c] * d.im);
                }
                out.h[(count - 1) * count + i] = out.h[i * count + count - 1];
            }
        }
        out.g[count - 1] += bend.g_level;
        out.h[count * count - 1] += bend.hh_level;
        for (r, row) in &rows {
            for (i, a) in row {
                out.g[*i] += a * r;
                row.iter().for_each(|(j, b)| out.h[*i * count + j] += a * b);
            }
        }
        // A tied band has one freedom: with its gain its Q moves, its frequency stays.
        for (j, _) in bands.iter().enumerate().filter(|(_, b)| b.tied.is_some()) {
            let (f, q, g) = (3 * j, 3 * j + 1, 3 * j + 2);
            out.g[g] += LN * out.g[q];
            (0..count).for_each(|c| out.h[g * count + c] += LN * out.h[q * count + c]);
            (0..count).for_each(|c| out.h[c * count + g] += LN * out.h[c * count + q]);
            for i in [f, q] {
                out.g[i] = 0.0;
                (0..count).for_each(|c| (out.h[i * count + c], out.h[c * count + i]) = (0.0, 0.0));
            }
        }
        cost
    }

    /// The band of one side that would help most, on top of `bands`: frequency, Q and gain. Slope and bend of the number tell it
    /// for bands of every frequency and many widths that are still at 0 dB, without trying them.
    pub fn one_more(&self, bands: &[Band], level: f64, side: usize, boost: f64, liking: &mut impl FnMut() -> f64) -> Band {
        let mut bend = Bend::new();
        self.level_part(&self.on_the_grid(bands), level, &mut bend, &mut Default::default());
        let mut best = (f64::MIN, Band { side, ln_hz: grid(1).ln(), ln_q: 0.0, gain_db: 0.0, tied: None });
        let base = 2 * side * N;
        for (k, q) in (1..N).filter(|k| self.in_range[*k]).flat_map(|k| [0.7, 1.4, 3.0, 6.0, 12.0].map(|q: f64| (k, q))) {
            let b = Band { side, ln_hz: grid(k).ln(), ln_q: q.ln(), gain_db: 0.0, tied: None };
            let d: [C; N] = std::array::from_fn(|i| b.log_gain(C::new(0.0, grid(i))).1[2]);
            let at = |i: usize| if i < N { d[i].re } else { d[i - N].im };
            let slope: f64 = (0..2 * N).map(|i| at(i) * bend.g[base + i]).sum();
            let curve: f64 = (0..2 * N).map(|i| at(i) * [0, N].iter().flat_map(|o| ((i % N).saturating_sub(3)..(i % N + 4).min(N)).map(move |j| o + j)).map(|j| bend.h[(base + i) * SIZE + base + j] * at(j)).sum::<f64>()).sum::<f64>() + 1e-9;
            let g = (-slope / curve).clamp(-10.0, 0.7 * boost);
            let wins = -(2.0 * g * slope + g * g * curve) * liking();
            if wins > best.0 {
                best = (wins, Band { gain_db: 0.8 * g, ..b });
            }
        }
        best.1
    }
}
/// A boost may be this narrow and no narrower.
pub const NARROWEST_BOOST: f64 = 3.0;

fn share(t: usize, sum: &[f64; N]) -> f64 {
    let r = points(t);
    r.clone().map(|k| sum[k] * grid(k)).sum::<f64>() / r.map(grid).sum::<f64>()
}

/// A deviation, without what is right as well.
fn free(e: f64, slack: f64) -> f64 {
    if e > 0.0 { (e - slack).max(0.0) } else { e }
}

struct Bend {
    g: Vec<f64>,
    h: Vec<f64>,
    g_level: f64,
    h_level: Vec<f64>,
    hh_level: f64,
}
impl Bend {
    fn new() -> Bend {
        Bend { g: vec![0.0; SIZE], h: vec![0.0; SIZE * SIZE], g_level: 0.0, h_level: vec![0.0; SIZE], hh_level: 0.0 }
    }
}
#[derive(Default)]
pub struct Slopes {
    pub g: Vec<f64>,
    pub h: Vec<f64>,
}
impl Slopes {
    fn reset(&mut self, n: usize) {
        self.g.clear();
        self.g.resize(n, 0.0);
        self.h.clear();
        self.h.resize(n * n, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::{BINS, hz};
    use std::f64::consts::TAU;

    /// Two loudspeakers at three places in a room of a few resonances, straight from a formula.
    pub fn small_room() -> (Vec<[Vec<C>; 2]>, Vec<Mode>) {
        let modes = [(31.0, 6.0, 1.0), (47.0, 7.0, -0.8), (62.0, 9.0, 0.9), (110.0, 12.0, 0.7), (180.0, 16.0, 0.8), (260.0, 20.0, 0.6)];
        let places = (0..3)
            .map(|p| {
                [0, 1].map(|s| {
                    (0..BINS)
                        .map(|k| {
                            let w = TAU * hz(k);
                            let sum: C = modes
                                .iter()
                                .enumerate()
                                .map(|(i, (f, d, a))| {
                                    let share = a * (1.0 + 0.3 * ((i * 3 + p * 5 + s * 7) as f64).sin()) * if s == 1 && i % 2 == 1 { -1.0 } else { 1.0 };
                                    C::new(share * 4e4, 0.0) / C::new((TAU * f).powi(2) + d * d - w * w, 2.0 * w * d)
                                })
                                .sum();
                            sum + C::from_polar(0.6, -w * (0.004 + 0.0003 * p as f64))
                        })
                        .collect()
                })
            })
            .collect::<Vec<_>>();
        let all: Vec<&[C]> = [0, 1].iter().flat_map(|s| places.iter().map(move |p: &[Vec<C>; 2]| p[*s].as_slice())).collect();
        let found = crate::poles::find(&all, 18.0, 160.0);
        (places, found)
    }

    #[test]
    fn the_poles_of_a_known_room_are_found() {
        let (_, found) = small_room();
        for (f, d) in [(31.0, 6.0), (47.0, 7.0), (62.0, 9.0), (110.0, 12.0)] {
            let near = found.iter().map(|m| (m.hz - f).hypot((m.damping - d) / TAU)).fold(f64::MAX, f64::min);
            assert!(near < 0.05, "{f} Hz: the nearest is {near} Hz away; {found:?}");
        }
    }

    #[test]
    fn slopes_agree_with_small_steps() {
        let (places, modes) = small_room();
        let ps: Vec<Place> = places.iter().map(|p| Place { sides: [&p[0], &p[1]], trusted: [[true; N]; 2] }).collect();
        let t = Target::new(&ps, modes.clone(), &[0.0; N], &[0.0; N], 285.0, 3.0, 40.0, true, Weights::default());
        let mut bands: Vec<Band> = (0..8usize)
            .map(|i| Band { side: i % 2, ln_hz: (25.0 * 1.35f64.powi(i as i32)).ln(), ln_q: (1.0 + i as f64).ln(), gain_db: 3.0 - 1.7 * i as f64, tied: None })
            .collect();
        bands.push(Band::on(&modes[0], 0, -9.0));
        let level = t.level + 0.4;
        let mut m = Slopes::default();
        let mut per = Default::default();
        t.evaluate(&bands, level, Some(&mut m), &mut per);
        let value = |i: usize, h: f64| {
            let mut b = bands.clone();
            if i == 3 * b.len() {
                return t.evaluate(&b, level + h, None, &mut Default::default());
            }
            let x = &mut b[i / 3];
            match i % 3 {
                0 => x.ln_hz += h,
                1 => x.ln_q += h,
                _ => {
                    x.gain_db += h;
                    if let Some(q) = x.tied {
                        x.ln_q = q + LN * x.gain_db;
                    }
                }
            }
            t.evaluate(&b, level, None, &mut Default::default())
        };
        for i in 0..=3 * bands.len() {
            if i / 3 == 8 && i % 3 < 2 && i < 27 {
                assert_eq!(m.g[i], 0.0, "a tied band has only its gain");
                continue;
            }
            // The table holds half the slope of a sum of squares.
            let slope = (value(i, 1e-6) - value(i, -1e-6)) / 4e-6;
            assert!((slope - m.g[i]).abs() < 1e-6 * (1.0 + slope.abs()), "value {i}: {} and {slope}", m.g[i]);
        }
    }
}
