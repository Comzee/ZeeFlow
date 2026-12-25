// SPDX-License-Identifier: MIT
//! Reads what was measured, and doubts it: a recording that is cut short, noisy, empty, exchanged or not like the others is left
//! out with a reason instead of being averaged in.

use crate::spectrum::{BINS, band, bass, hz, without_tail};
use crate::sweep;
use crate::target::{N, db, grid};
use crate::{Error, Options, Result, Timing, err};
use dsp_tone::correction::Measured;
use dsp_tone::wav;
use num_complex::Complex64 as C;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One loudspeaker at one place.
pub struct Side {
    pub spectrum: Vec<C>,
    pub trusted: [bool; N],
    /// Level of the direct sound in half octaves from 1 to 8 kHz, as far as the file goes.
    pub direct: Vec<f64>,
}
pub struct Spot {
    pub name: String,
    /// The first sound of the right loudspeaker is that of the left one upside down.
    pub opposed: bool,
    pub sides: [Side; 2],
}
pub struct Reading {
    pub spots: Vec<Spot>,
    /// Places that do not count, and why.
    pub left_out: Vec<(String, String)>,
    pub notes: Vec<String>,
    /// Left and right have one clock, so their sum is known.
    pub together: bool,
}

/// Fewer places cannot show what is the same everywhere.
pub const FEWEST: usize = 3;
const MOST: usize = 24;
const LARGEST_FILE: u64 = 400 << 20;

/// A response as it came from a file or a sweep.
struct Raw {
    x: Vec<f64>,
    rate: u32,
    arrival: usize,
}
/// What is known of the moment from which the two responses of a place count their time.
#[derive(Clone, Copy, PartialEq)]
enum Clock {
    /// One recording of the test file with both chirps.
    Step,
    /// One without the last chirp.
    Lost,
    /// Two files.
    Files,
}
struct Pair {
    name: String,
    sides: [Raw; 2],
    clock: Clock,
}

/// Do left and right count their time from the same moment at every place? Impulse responses often begin at their own peak.
fn in_step(pairs: &[Pair], reference: bool) -> bool {
    let files: Vec<&Pair> = pairs.iter().filter(|p| p.clock == Clock::Files).collect();
    let apart = |p: &Pair| (p.sides[0].arrival as f64 - p.sides[1].arrival as f64) / p.sides[0].rate as f64;
    let all_alike = files.iter().all(|p| p.sides[0].arrival.abs_diff(p.sides[1].arrival) <= 1);
    pairs.iter().all(|p| p.clock != Clock::Lost && apart(p).abs() < 0.015) && (files.is_empty() || !reference && !all_alike)
}

fn read_wav(path: &Path) -> std::result::Result<(Vec<f64>, u32), String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > LARGEST_FILE {
        return Err(format!("the file has {} MB; {} are possible", size >> 20, LARGEST_FILE >> 20));
    }
    let short = |e: dsp_tone::Error| e.0.rsplit(": ").next().unwrap_or("unreadable").to_string();
    let w = wav::read(path, 0).map_err(short)?;
    let top = w.samples.iter().fold(0.0, |a: f64, x| a.max(x.abs()));
    if top == 0.0 {
        return Err("it is silent".into());
    }
    if top > dsp_tone::SAMPLE_LIMIT {
        return Err("it holds samples far above full scale".into());
    }
    Ok((w.samples, w.rate))
}

/// The first sound: the first sample that reaches a third of the highest.
fn arrival(x: &[f64]) -> usize {
    let top = x.iter().fold(0.0, |a: f64, x| a.max(x.abs()));
    x.iter().position(|v| v.abs() >= 0.3 * top).unwrap_or(0)
}

fn impulse(path: &Path, reference: Option<&(Vec<f64>, u32)>) -> std::result::Result<Raw, String> {
    let (mut x, rate) = read_wav(path)?;
    if !(1_000..=768_000).contains(&rate) {
        return Err(format!("a sampling rate of {rate} Hz"));
    }
    if let Some((played, r)) = reference {
        if *r != rate {
            return Err(format!("{rate} Hz, but reference.wav has {r} Hz"));
        }
        x.truncate(120 * rate as usize);
        x = sweep::response(&x, &played[..played.len().min(120 * rate as usize)], rate);
    }
    let rms = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
    let top = x.iter().fold(0.0, |a: f64, v| a.max(v.abs()));
    // SOURCE: own | a tone has a peak of 1.4 times its mean level, noise 4 to 5 times; a second of a room 10 to 100 times
    if x.len() > rate as usize / 2 && top < 7.0 * rms {
        return Err("this is no impulse response but a recording; put the sweep that was played beside it as reference.wav".into());
    }
    let arrival = arrival(&x);
    if x.len() < arrival + 2 * rate as usize / 5 {
        return Err("less than 0.4 s follow the first sound: too short for the bass".into());
    }
    Ok(Raw { x, rate, arrival })
}

/// Number and kind of a file: `left-3.wav`, `R_3.wav`, `place-3.wav`.
fn named(stem: &str) -> Option<(char, u32)> {
    let s = stem.to_ascii_lowercase();
    let at = s.find(|c: char| c.is_ascii_digit())?;
    let (word, number) = s.split_at(at);
    let kind = match word.trim_end_matches(['-', '_', ' ', '.']) {
        "left" | "l" => 'l',
        "right" | "r" => 'r',
        "place" => 'p',
        _ => return None,
    };
    number.parse().ok().map(|n| (kind, n))
}

/// Whether the first 2 ms of the right loudspeaker resemble those of the left turned upside down: the best match of the two, up to
/// 1 ms apart, has a negative sign and is clearly better than any with a positive one. A file that holds only bass cannot tell, and
/// then the answer is no.
// SOURCE: own | docs/dsp/room-notes.md "Wrong measurements"
fn opposed([l, r]: &[Raw; 2]) -> bool {
    let (long, shift) = ((0.002 * l.rate as f64) as isize, (0.001 * l.rate as f64) as isize);
    let at = |s: &Raw, i: isize| s.arrival.checked_add_signed(i).and_then(|i| s.x.get(i)).copied().unwrap_or(0.0);
    let (up, down) = (-shift..=shift)
        .map(|d| (-shift..long).map(|i| at(l, i) * at(r, i + d)).sum::<f64>())
        .fold((0.0, 0.0), |(up, down): (f64, f64), x| (up.max(x), down.max(-x)));
    down > 1.5 * up
}

/// Level of the direct sound in half octaves: from the first sound on 3 ms in full, gone by 6 ms, before most reflections of a room.
// SOURCE: own | docs/dsp/room-notes.md "Above the bass"
fn direct(r: &Raw) -> Vec<f64> {
    let fs = r.rate as f64;
    let first = r.arrival.saturating_sub((0.0005 * fs) as usize);
    let piece: Vec<f64> = (0..(0.0065 * fs) as usize)
        .map(|i| {
            let t = i as f64 / fs - 0.0035;
            r.x.get(first + i).copied().unwrap_or(0.0) * (0.5 + 0.5 * (std::f64::consts::PI * (t / 0.003).clamp(0.0, 1.0)).cos())
        })
        .collect();
    (0..DIRECT)
        .map(direct_hz)
        .take_while(|f| f * 1.3 < 0.45 * fs)
        .map(|f| {
            let points = 24;
            let power: f64 = (0..points)
                .map(|i| {
                    let w = std::f64::consts::TAU * f * 2f64.powf((i as f64 + 0.5) / points as f64 - 0.5) / fs;
                    piece.iter().enumerate().map(|(n, x)| C::from_polar(*x, -w * n as f64)).sum::<C>().norm_sqr()
                })
                .sum();
            power / points as f64
        })
        .collect()
}
pub const DIRECT: usize = 7;
pub fn direct_hz(i: usize) -> f64 {
    1000.0 * 2f64.powf(i as f64 / 2.0)
}

fn side(r: &Raw, origin: f64, microphone: Option<&[f64]>) -> Side {
    let mut spectrum = bass(&r.x, r.rate, origin);
    let (_, noise) = without_tail(&mut spectrum);
    if let Some(m) = microphone {
        spectrum.iter_mut().zip(m).for_each(|(c, g)| *c *= *g);
    }
    let gain = |k: usize| microphone.map_or(1.0, |m| m[k] * m[k]);
    // Ten decibels above the noise in a third of an octave, or the level there is not known well enough to act on.
    let trusted = std::array::from_fn(|k| {
        let (a, b) = band(grid(k), 1.0 / 3.0);
        (a..b).map(|i| spectrum[i].norm_sqr()).sum::<f64>() > 10.0 * (a..b).map(|i| noise[i] * gain(i)).sum::<f64>()
    });
    Side { spectrum, trusted, direct: direct(r) }
}

/// Factors that undo the microphone, for each bin.
fn microphone(path: &Path) -> Result<Vec<f64>> {
    let m = Measured::read(path).map_err(|e| Error(format!("the microphone's file {}", e.0)))?;
    let at = |f: f64| {
        let i = m.hz.partition_point(|x| *x < f);
        if i == 0 { m.db[0] } else if i == m.hz.len() { m.db[i - 1] } else {
            let x = (f / m.hz[i - 1]).ln() / (m.hz[i] / m.hz[i - 1]).ln();
            m.db[i - 1] + (m.db[i] - m.db[i - 1]) * x
        }
    };
    // Only the shape counts: some files give a sensitivity as well, which would be a level.
    let middle = at(400.0);
    let worst = (0..=40).map(|i| (at(20.0 * 2f64.powf(i as f64 / 10.0)) - middle).abs()).fold(0.0, f64::max);
    if worst > 20.0 {
        return err(format!("the microphone's file says {worst:.0} dB of error between 20 and 320 Hz: that is no measurement microphone, or another file"));
    }
    Ok((0..BINS).map(|k| 10f64.powf((middle - at(hz(k).max(5.0))) / 20.0)).collect())
}

pub fn read(folder: &Path, o: &Options) -> Result<Reading> {
    let list = std::fs::read_dir(folder).or_else(|e| err(format!("{}: {e}", folder.display())))?;
    let mut files: BTreeMap<u32, BTreeMap<char, PathBuf>> = BTreeMap::new();
    let mut notes = Vec::new();
    let mut names: Vec<PathBuf> = list.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav"))).collect();
    names.sort();
    for path in names {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        match named(&stem) {
            Some((kind, n)) => {
                if files.entry(n).or_default().insert(kind, path).is_some() {
                    return err(format!("two files for the same loudspeaker at place {n}"));
                }
            }
            None if matches!(stem.as_str(), "sweep" | "reference") => {}
            None => notes.push(format!("{stem}.wav was not read: its name is not left-1, right-1 or place-1 (with any number)")),
        }
    }
    if files.len() > MOST {
        return err(format!("{} places; {MOST} are possible", files.len()));
    }
    let reference = folder.join("reference.wav");
    let reference = if reference.exists() { Some(read_wav(&reference).map_err(|e| Error(format!("reference.wav: {e}")))?) } else { None };
    let mic = o.microphone.as_deref().map(microphone).transpose()?;

    let mut left_out = Vec::new();
    let mut pairs: Vec<Pair> = Vec::new();
    for (n, of) in files {
        let name = format!("place {n}");
        let made = if let Some(path) = of.get(&'p') {
            read_wav(path).and_then(|(x, rate)| Ok((sweep::take(&x, rate)?, rate))).and_then(|(t, rate)| {
                let clock = if t.drift.is_some() { Clock::Step } else { Clock::Lost };
                match t.sides {
                    [Some(l), Some(r)] => {
                        Ok(([l, r].map(|x| { let arrival = arrival(&x); Raw { x, rate, arrival } }), clock))
                    }
                    _ => Err("the recording ends before both sweeps are through".to_string()),
                }
            })
        } else {
            let one = |kind: char, word: &str| of.get(&kind).ok_or(format!("the {word} loudspeaker is missing")).and_then(|p| impulse(p, reference.as_ref()).map_err(|e| format!("{word}: {e}")));
            one('l', "left").and_then(|l| Ok(([l, one('r', "right")?], Clock::Files)))
        };
        match made {
            Ok((p, _)) if p[0].rate != p[1].rate => left_out.push((name, "left and right have different sampling rates".into())),
            Ok((sides, clock)) => pairs.push(Pair { name, sides, clock }),
            Err(e) => left_out.push((name, e)),
        }
    }
    // What a place is like does not depend on the clocks, so the odd ones go first: only places that are kept decide the timing.
    let spot = |p: &Pair, together: bool| {
        let at = p.sides.each_ref().map(|r| r.arrival as f64 / r.rate as f64);
        let zero = |s: usize| (if together { at[0].min(at[1]) } else { at[s] } - 0.005) * p.sides[s].rate as f64;
        Spot { name: p.name.clone(), opposed: opposed(&p.sides), sides: [0, 1].map(|s| side(&p.sides[s], zero(s), mic.as_deref())) }
    };
    let mut spots: Vec<Spot> = pairs.iter().map(|p| spot(p, false)).collect();
    odd_ones(&mut spots, &mut left_out);
    pairs.retain(|p| spots.iter().any(|s| s.name == p.name));
    if o.timing == Timing::Auto {
        // One recording that was stopped too early must not cost the others what is known of both loudspeakers together.
        let (cut, whole): (Vec<&Pair>, Vec<&Pair>) = pairs.iter().partition(|p| p.clock == Clock::Lost);
        if whole.len() >= FEWEST {
            left_out.extend(cut.iter().map(|p| (p.name.clone(), "the recording ends before the last chirp, so left and right cannot be put in step".to_string())));
            pairs.retain(|p| p.clock != Clock::Lost);
        } else if !cut.is_empty() {
            let names: Vec<&str> = cut.iter().map(|p| p.name.as_str()).collect();
            notes.push(format!("{}: the recording ends before the last chirp, so left and right cannot be put in step; too few places are left without it, so no place is corrected for both together", names.join(", ")));
        }
    }
    let together = match o.timing {
        Timing::Same => true,
        Timing::Unknown => false,
        Timing::Auto => in_step(&pairs, reference.is_some()),
    };
    spots = pairs.iter().map(|p| spot(p, together)).collect();
    alone(&mut spots, &mut notes);
    let turned = spots.iter().filter(|s| s.opposed).count();
    if 2 * turned > spots.len() {
        notes.push(format!("WARNING: the loudspeakers seem to have opposite polarity, at {turned} of {} places: one is wired the wrong way round, plus to minus. Bass that is in both then cancels. Check both cables at both ends; if you change one, measure again, since this correction is for the loudspeakers as they were", spots.len()));
    }
    if spots.len() < FEWEST {
        let why: String = left_out.iter().map(|(n, w)| format!("\n  {n}: {w}")).collect();
        return err(format!("{} usable places; at least {FEWEST} are needed to tell the room from the place. Nothing was made.{why}", spots.len()));
    }
    Ok(Reading { spots, left_out, notes, together })
}

fn levels(s: &Side) -> [f64; 11] {
    std::array::from_fn(|t| {
        let (a, b) = band(31.5 * 2f64.powf(t as f64 / 3.0), 1.0 / 3.0);
        db(s.spectrum[a..b].iter().map(|c| c.norm_sqr()).sum::<f64>() / (b - a) as f64)
    })
}
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 { 0.0 } else { 0.5 * (v[(n - 1) / 2] + v[n / 2]) }
}

/// Places round one seat resemble each other in the bass. What does not is left out.
// SOURCE: own | docs/dsp/room-notes.md "Wrong measurements": limits read off design/doubts.py (168 right places, 672 spoiled ones)
fn odd_ones(spots: &mut Vec<Spot>, left_out: &mut Vec<(String, String)>) {
    loop {
        let n = spots.len();
        if n < FEWEST {
            return;
        }
        let of: Vec<[[f64; 11]; 2]> = spots.iter().map(|s| s.sides.each_ref().map(levels)).collect();
        let others = |p: usize, s: usize, t: usize| median((0..n).filter(|q| *q != p).map(|q| of[q][s][t]).collect());
        let far = |p: usize, turned: bool| {
            let sum: f64 = (0..2).flat_map(|s| (0..11).map(move |t| (s, t))).map(|(s, t)| (of[p][if turned { 1 - s } else { s }][t] - others(p, s, t)).powi(2)).sum();
            (sum / 22.0).sqrt()
        };
        let d: Vec<f64> = (0..n).map(|p| far(p, false)).collect();
        let Some(p) = (0..n).max_by(|a, b| d[*a].total_cmp(&d[*b])) else { return };
        // Of three places an odd one drags the distances of the two others with it: there it counts how far those lie apart.
        let usual = if n == 3 {
            let (a, b) = (&of[(p + 1) % 3], &of[(p + 2) % 3]);
            ((0..2).flat_map(|s| (0..11).map(move |t| (a[s][t] - b[s][t]).powi(2))).sum::<f64>() / 22.0).sqrt()
        } else {
            median(d.clone())
        };
        let why = if d[p] > 3.5 && far(p, true) < 0.6 * d[p] && (n > 3 || d[p] > 2.0 * usual) {
            "left and right look exchanged here".to_string()
        } else if d[p] > (2.5 * usual).max(7.0) {
            format!("its bass differs by {:.0} dB from that of all other places: another level, a noise, or too far from the seat", d[p])
        } else {
            return;
        };
        left_out.push((spots.remove(p).name, why));
    }
}
/// What one place alone shows much louder than all others is not believed.
fn alone(spots: &mut [Spot], notes: &mut Vec<String>) {
    let names: Vec<String> = spots.iter().map(|s| s.name.clone()).collect();
    for s in 0..2 {
        let on: Vec<Vec<f64>> = spots.iter().map(|p| (0..N).map(|k| { let (a, b) = band(grid(k), 1.0 / 3.0); db(p.sides[s].spectrum[a..b].iter().map(|c| c.norm_sqr()).sum::<f64>() / (b - a) as f64) }).collect()).collect();
        for (p, name) in names.iter().enumerate() {
            let alone: Vec<usize> = (0..N).filter(|k| (0..names.len()).filter(|q| *q != p).all(|q| on[p][*k] > on[q][*k] + 8.0)).collect();
            alone.iter().for_each(|k| spots[p].sides[s].trusted[*k] = false);
            if let (Some(a), Some(b)) = (alone.first(), alone.last()) {
                notes.push(format!("{name}, {}: 8 dB louder than anywhere else around {:.0} to {:.0} Hz; not believed there", ["left", "right"][s], grid(*a), grid(*b)));
            }
        }
    }
}
