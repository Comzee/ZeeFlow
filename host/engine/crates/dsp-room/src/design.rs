// SPDX-License-Identifier: MIT
//! From measurements to bands, with a check that does not flatter: each place in turn is kept back, a correction is made from the
//! others, and what it does is judged at the one that it was not told about.

use crate::measure::{DIRECT, Reading, Spot, direct_hz};
use crate::poles::{self, Mode};
use crate::solve::{Limits, solve};
use crate::spectrum::{BINS, RATE, SAMPLES, hz, to_time};
use crate::target::{Band, FALL_DB, N, Place, THIRDS, Target, Weights, db, gain_db, grid};
use crate::{Error, Options, Result, err, report};
use dsp_tone::correction::Measured;
use dsp_tone::setup::Setup;
use num_complex::Complex64 as C;
use std::path::Path;

/// Deviation from the wanted level in third octaves, rms, in dB.
#[derive(Clone, Copy, Debug, Default)]
pub struct Checked {
    /// One loudspeaker alone, mean over places and both sides, and the worst place.
    pub single: f64,
    pub single_worst: f64,
    /// The same music in both.
    pub both: f64,
    pub both_worst: f64,
}
pub(crate) fn checked(all: &[Vec<[f64; THIRDS]>], thirds: usize) -> Checked {
    let rms = |e: &[f64; THIRDS]| (e[..thirds].iter().map(|x| x * x).sum::<f64>() / thirds as f64).sqrt();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let top = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
    let per: Vec<Vec<f64>> = all.iter().map(|d| d.iter().map(rms).collect()).collect();
    Checked { single: 0.5 * (mean(&per[0]) + mean(&per[1])), single_worst: top(&per[0]).max(top(&per[1])), both: mean(&per[2]), both_worst: top(&per[2]) }
}

/// A resonance, and what became of it: seconds until a tone there that stops is 30 dB under the wanted level, the mean of all
/// places, before and after, left and right. `tied`: it has a band of its own.
#[derive(Clone, Debug)]
pub struct Resonance {
    pub mode: Mode,
    pub before: [f64; 2],
    pub after: [f64; 2],
    pub tied: [bool; 2],
}

pub struct Correction {
    /// The bands as they are written. None at all if leaving the room alone is better.
    pub bands: Vec<Band>,
    /// The setup for the host.
    pub tone: String,
    pub report: String,
    /// What the setup takes off the level so that no tone goes over full scale, 0 or less.
    pub trim_db: f64,
    /// At places kept back from the correction: without it, and with it.
    pub before: Checked,
    pub after: Checked,
    pub resonances: Vec<Resonance>,
    /// Where the loudspeakers end, in Hz.
    pub low: f64,
}

fn views(spots: &[&Spot]) -> Vec<Vec<C>> {
    [0, 1].iter().flat_map(|s| spots.iter().map(|p| p.sides[*s].spectrum.clone())).collect()
}
struct Aim {
    wanted: [f64; N],
    slack: [f64; N],
    boost_from: f64,
    together: bool,
}
fn target(spots: &[&Spot], aim: &Aim, o: &Options) -> Target {
    let all = views(spots);
    let modes = poles::find(&all.iter().map(Vec::as_slice).collect::<Vec<_>>(), 18.0, 160.0);
    let places: Vec<Place> = spots.iter().map(|p| Place { sides: [&p.sides[0].spectrum, &p.sides[1].spectrum], trusted: [p.sides[0].trusted, p.sides[1].trusted] }).collect();
    Target::new(&places, modes, &aim.wanted, &aim.slack, o.high, o.boost, aim.boost_from, aim.together, Weights::default())
}

/// The loudspeakers' lower end from the curves: the high-pass of second or fourth order that fits under the mean of all places.
/// The room lifts the lowest octave, so it tends to come out too low. Where the owner gives the frequency, only the kind is asked:
/// a closed box falls by 12 dB an octave, one with a port by 24.
// SOURCE: own | design/low_end.py: found / true frequency 0.73 in the median, 0.43 to 1.05 for 8 of 10 invented rooms
fn low_end(spots: &[&Spot], told: Option<f64>) -> (f64, u32, f64) {
    let centre = |i: usize| 14.0 * 2f64.powf(i as f64 / 6.0);
    let points = (0..28).take_while(|i| centre(*i) < 160.0).count();
    let sides = || spots.iter().flat_map(|s| &s.sides);
    let power = |s: &[C], f: f64, w: f64| crate::spectrum::band_power(s, f, w);
    let above = db(sides().map(|s| power(&s.spectrum, 379.0, 0.68)).sum::<f64>() / (2 * spots.len()) as f64);
    let e: Vec<f64> = (0..points).map(|i| sides().map(|s| db(power(&s.spectrum, centre(i), 1.0 / 3.0))).sum::<f64>() / (2 * spots.len()) as f64 - above).collect();
    let mut best = (f64::MAX, (told.unwrap_or(10.0), 2, 0.707));
    let tried: Vec<f64> = told.map_or_else(|| (0..40).map(|i| 10.0 * 2f64.powf(i as f64 / 12.0)).collect(), |f| vec![f]);
    for f0 in tried {
        for (order, q) in [(2, 0.6), (2, 0.75), (2, 0.9), (4, 0.707)] {
            let r: Vec<f64> = (0..points).map(|i| e[i] + roll_off(centre(i), f0, order, q)).collect();
            let mut sorted = r.clone();
            sorted.sort_by(f64::total_cmp);
            let middle = (0.5 * (sorted[(points - 1) / 2] + sorted[points / 2])).clamp(-2.0, 6.0);
            // Resonances stand above the curve and hollows below it: both count little once they are large.
            let cost = r.iter().map(|x| (x - middle).abs()).map(|x| if x < 4.0 { x * x } else { 8.0 * x - 16.0 }).sum::<f64>() + 2.0 * (f0 / 35.0).log2().powi(2);
            if cost < best.0 {
                best = (cost, (f0, order, q));
            }
        }
    }
    best.1
}
/// How far a loudspeaker's level has fallen at `f`, in dB above 0.
fn roll_off(f: f64, f0: f64, order: u32, q: f64) -> f64 {
    let x = (f0 / f).powi(2);
    if order == 2 { db(x * x + 1.0 + x * (1.0 / (q * q) - 2.0)) } else { db(1.0 + x.powi(4)) }
}

/// The wanted curve: the target, less what the loudspeakers have lost.
fn wanted(lost: &[f64; N], o: &Options) -> Result<[f64; N]> {
    let house = o.target.as_deref().map(Measured::read).transpose().map_err(|e| Error(format!("the target: {}", e.0)))?;
    let at = |f: f64| match &house {
        None => 0.0,
        Some(m) => {
            let i = m.hz.partition_point(|x| *x < f);
            if i == 0 { m.db[0] } else if i == m.hz.len() { m.db[i - 1] } else { m.db[i - 1] + (m.db[i] - m.db[i - 1]) * (f / m.hz[i - 1]).ln() / (m.hz[i] / m.hz[i - 1]).ln() }
        }
    };
    // Counted from the level just above the bass, to which the correction is tied.
    let middle = at(380.0);
    let curve: [f64; N] = std::array::from_fn(|k| at(grid(k)) - middle + o.bass / (1.0 + (grid(k) / 100.0).powi(2)) - lost[k]);
    match (0..N).find(|k| at(grid(*k)) - middle > 15.0) {
        Some(k) => err(format!("the target wants {:.0} dB more at {:.0} Hz than at 380 Hz; 15 are possible", at(grid(k)) - middle, grid(k))),
        None => Ok(curve),
    }
}

/// As the file will hold them: rounded, without those that do nothing, by frequency; and nowhere above the limit.
// SOURCE: own | the limit in the target is soft and stands on the grid; this one is hard and holds between its points
fn written(bands: Vec<Band>, boost: f64) -> Vec<Band> {
    let round = |x: f64, by: f64| (x * by).round() / by;
    let mut out: Vec<Band> = bands
        .into_iter()
        // A narrow cut of half a decibel on a resonance does nothing for it: the band's own pole then rings almost as long.
        .filter(|b| b.gain_db.abs() > if b.tied.is_some() { 1.0 } else { 0.3 })
        .map(|b| Band { ln_hz: round(b.hz(), 100.0).ln(), ln_q: round(b.q(), 1000.0).max(0.1).ln(), gain_db: round(b.gain_db, 100.0), ..b })
        .collect();
    for side in 0..2 {
        while most(&out, side) > boost + 0.02 {
            out.iter_mut().filter(|b| b.side == side && b.gain_db > 0.0).for_each(|b| b.gain_db = (b.gain_db * 90.0).floor() / 100.0);
        }
    }
    out.retain(|b| b.gain_db.abs() > 0.05);
    out.sort_by(|a, b| a.side.cmp(&b.side).then(a.ln_hz.total_cmp(&b.ln_hz)).then(a.gain_db.total_cmp(&b.gain_db)));
    out
}
/// The highest gain of one side in dB, looked for between 5 Hz and 20 kHz and at every band.
fn most(bands: &[Band], side: usize) -> f64 {
    let own: Vec<&Band> = bands.iter().filter(|b| b.side == side).collect();
    let grid = (0..12 * 60).map(|i| 5.0 * 2f64.powf(i as f64 / 60.0));
    grid.chain(own.iter().map(|b| b.hz())).map(|f| gain_db(own.iter().copied(), f)).fold(0.0, f64::max)
}

/// The slope of the direct sound from 1 to 8 kHz in dB per octave, at each place, the mean of both loudspeakers.
fn slopes(spots: &[&Spot]) -> Vec<f64> {
    spots
        .iter()
        .filter(|s| s.sides.iter().all(|x| x.direct.len() == DIRECT))
        .map(|s| {
            let y: Vec<f64> = (0..DIRECT).map(|i| 0.5 * (db(s.sides[0].direct[i]) + db(s.sides[1].direct[i]))).collect();
            let x: Vec<f64> = (0..DIRECT).map(|i| (direct_hz(i) / 1000.0).log2()).collect();
            let mx = x.iter().sum::<f64>() / DIRECT as f64;
            x.iter().zip(&y).map(|(x, y)| (x - mx) * y).sum::<f64>() / x.iter().map(|x| (x - mx).powi(2)).sum::<f64>()
        })
        .collect()
}
/// A gentle shelf against a slope that every place shows: gain in dB at 2.83 kHz with Q 0.4, or none.
// SOURCE: own | docs/dsp/room-notes.md "Above the bass": such a shelf of 1 dB turns the line from 1 to 8 kHz by 0.215 dB per octave
fn shelf(slopes: &[f64]) -> Option<f64> {
    let mean = slopes.iter().sum::<f64>() / slopes.len().max(1) as f64;
    let agree = slopes.len() >= crate::measure::FEWEST && slopes.iter().all(|s| s * mean > 0.0);
    let gain = (-mean / 0.215).clamp(-3.0, 3.0);
    (agree && gain.abs() >= 0.7).then_some((gain * 100.0).round() / 100.0)
}

pub fn design(reading: &Reading, o: &Options) -> Result<Correction> {
    let spots: Vec<&Spot> = reading.spots.iter().collect();
    let low = low_end(&spots, o.low);
    let slack = std::array::from_fn(|k| roll_off(grid(k), low.0, low.1, low.2).clamp(0.0, 40.0));
    let aim = Aim { wanted: wanted(&slack, o)?, slack, boost_from: (1.2 * low.0).max(40.0), together: reading.together };
    let limits = Limits { stop: o.high, boost: o.boost, tied: 6, free: o.bands };
    let thirds = (0..THIRDS).filter(|t| crate::target::third(*t) * 1.13 < o.high).count();

    let mut t = target(&spots, &aim, o);
    if !(t.level.is_finite() && t.level > -290.0) {
        return err("there is no sound between 300 and 480 Hz, to which the bass is compared");
    }
    let found = solve(&mut t, &limits, 0).0;
    let mut bands = written(found, o.boost);

    // Judged at the places that each correction was not told about.
    let nothing = t.deviations(&[], t.level);
    let mut kept_back: Vec<Vec<[f64; THIRDS]>> = vec![Vec::new(); 3];
    for p in 0..spots.len() {
        let rest: Vec<&Spot> = spots.iter().enumerate().filter(|(i, _)| *i != p).map(|(_, s)| *s).collect();
        let mut of_rest = target(&rest, &aim, o);
        let b = written(solve(&mut of_rest, &limits, 0).0, o.boost);
        let e = t.deviations(&b, t.level);
        (0..3).for_each(|d| kept_back[d].push(e[d][p]));
    }
    let (before, mut after) = (checked(&nothing, thirds), checked(&kept_back, thirds));
    // Not better, or much worse at the worst place: then the room is left alone. Each loudspeaker counts once, both together 1.4
    // times, as in the target.
    // SOURCE: own | docs/dsp/room-notes.md "When nothing is done": limits from design/refusals.py
    let all = |one: f64, two: f64| if reading.together { (2.0 * one + 1.4 * two) / 3.4 } else { one };
    let gain = all(before.single - after.single, before.both - after.both);
    let refused = !(gain > 0.25) || all(after.single_worst - before.single_worst, after.both_worst - before.both_worst) > 1.0;
    if refused {
        bands.clear();
        after = before;
    }
    let slopes = slopes(&spots);
    let mut shelf = if o.tilt && !refused { shelf(&slopes).filter(|g| *g < 0.0 || o.boost > 0.0) } else { None };
    // The trim is the highest gain of all that is written, bands and shelf: so the limit for boosts is held against it.
    let (tone, trim_db) = loop {
        let tone = write_tone(&bands, shelf);
        let setup = Setup::parse(&tone, Path::new(".")).map_err(|e| Error(e.0))?;
        let trim_db = dsp_tone::all_channels(&setup, 44_100, 2).map_err(|e| Error(e.0))?.1;
        match shelf {
            Some(g) if g > 0.0 && -trim_db > o.boost + 0.02 => shelf = Some((g * 90.0).floor() / 100.0).filter(|g| *g > 0.05),
            _ => break (tone, trim_db),
        }
    };
    let ringing = |bands: &[Band]| -> [Vec<f64>; 2] {
        [0, 1].map(|s| {
            let filter: Vec<C> = (0..BINS).map(|k| crate::target::gain(bands, s, C::new(0.0, hz(k).max(0.1)))).collect();
            let of: Vec<Vec<f64>> = spots.iter().map(|p| rings(&p.sides[s].spectrum, &filter, &t)).collect();
            (0..t.modes().len()).map(|i| of.iter().map(|p| p[i]).sum::<f64>() / of.len() as f64).collect()
        })
    };
    let (rings_before, rings_after) = (ringing(&[]), ringing(&bands));
    let resonances = (0..t.modes().len())
        .map(|i| {
            let mode = t.modes()[i].clone();
            let on = |s: usize| bands.iter().any(|b| b.side == s && b.tied.is_some() && (b.hz() / mode.hz - 1.0).abs() < 0.01);
            Resonance { before: [0, 1].map(|s| rings_before[s][i]), after: [0, 1].map(|s| rings_after[s][i]), tied: [0, 1].map(on), mode }
        })
        .collect();
    let mut c = Correction { bands, tone, report: String::new(), trim_db, before, after, resonances, low: low.0 };
    c.report = report::write(reading, o, &t, &c, refused, &nothing, &slopes, shelf, aim.boost_from);
    Ok(c)
}

/// Seconds until a tone at each resonance, once it stops, has sunk 30 dB under the wanted level at one place, whatever rings there:
/// this resonance, its neighbours or the filter itself. The tail of a tone that is switched off is the rest of the impulse response,
/// summed in step with the tone.
// SOURCE: common | the response to a sine that stops, by superposition
fn rings(place: &[C], filter: &[C], t: &Target) -> Vec<f64> {
    let x = to_time(&place.iter().zip(filter).map(|(a, b)| a * b).collect::<Vec<_>>());
    let most = SAMPLES * 3 / 4;
    (0..t.modes().len())
        .map(|i| {
            let limit = 10f64.powf((t.level_at(i) - FALL_DB) / 10.0);
            let turn = C::from_polar(1.0, -std::f64::consts::TAU * t.modes()[i].hz / RATE);
            let mut rest = C::default();
            // From the end back to the start, summed in step: `rest` is what is still to come, seen from sample n.
            (0..most).rev().find(|n| { rest = rest * turn + x[*n]; rest.norm_sqr() > limit }).map_or(0.0, |n| n as f64 / RATE)
        })
        .collect()
}

fn write_tone(bands: &[Band], shelf: Option<f64>) -> String {
    let mut s = String::from("# Room correction, made by the player from your measurements. The report beside it says what it does and why.\n# Put \"limiter-patient\" behind it: loud drums can go over full scale.\n");
    for side in 0..2 {
        s += &format!("pipe in{side}");
        for b in bands.iter().filter(|b| b.side == side) {
            s += &format!(" > peak f={:.2} q={:.3} g={:.2}", b.hz(), b.q(), b.gain_db);
        }
        if let Some(g) = shelf {
            s += &format!(" > hshelf f=2828 q=0.4 g={g:.2}");
        }
        s += &format!(" > out{side}\n");
    }
    s
}
