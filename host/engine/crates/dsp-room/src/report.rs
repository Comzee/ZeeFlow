// SPDX-License-Identifier: MIT
//! What was done and what was left alone, in words and small tables.

use crate::design::Correction;
use crate::measure::{DIRECT, Reading};
use crate::target::{N, THIRDS, Target, db, gain_db, grid, third};
use crate::Options;
use std::fmt::Write;

const SIDES: [&str; 2] = ["left", "right"];

/// Stretches of the grid where `on` holds, as "40 to 52 Hz".
fn stretches(on: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for k in (0..N).filter(|k| on(*k)) {
        match out.last_mut() {
            Some((_, b)) if *b + 1 == k => *b = k,
            _ => out.push((k, k)),
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn write(r: &Reading, o: &Options, t: &Target, c: &Correction, refused: bool, before: &[Vec<[f64; THIRDS]>], slopes: &[f64], shelf: Option<f64>, boost_from: f64) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "Room correction from {} places: {}\n", r.spots.len(), r.spots.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "));
    if refused {
        s += "RESULT: nothing is corrected. At the places that a trial correction was not told about it would not have helped.\nThe setup passes the music on unchanged.\n\n";
    }
    for (n, why) in &r.left_out {
        let _ = writeln!(s, "LEFT OUT {n}: {why}");
    }
    for n in &r.notes {
        let _ = writeln!(s, "{}{n}", if n.starts_with("WARNING") { "" } else { "NOTE " });
    }
    if !r.left_out.is_empty() || !r.notes.is_empty() {
        s += "\n";
    }
    s += "How even the bass is: deviation from the wanted level, third octaves, dB.\nEach place was kept back once, and judged with a correction made from the others.\n\n";
    let _ = writeln!(s, "                               before   after");
    let mut row = |what: &str, a: f64, b: f64| {
        let _ = writeln!(s, "  {what:<28} {a:>6.1}  {b:>6.1}");
    };
    row("one loudspeaker", c.before.single, c.after.single);
    row("  at the worst place", c.before.single_worst, c.after.single_worst);
    if r.together {
        row("same music in both", c.before.both, c.after.both);
        row("  at the worst place", c.before.both_worst, c.after.both_worst);
    }
    let _ = writeln!(s, "\nLevel taken off so that no tone goes over full scale: {:.1} dB. Everything is that much quieter.\nPut \"limiter-patient\" behind the correction: loud drums and bass can still go 2 to 3 dB over full scale, as behind any cut in the bass.", 0.0 - c.trim_db);
    let _ = writeln!(s, "The most that is added anywhere: {:.1} dB.\n", 0.0 - c.trim_db);

    s += "Resonances: seconds until a tone that stops is 30 dB under the wanted level, mean of all places.\n\n   Hz     alone dies away   left before/after   right before/after\n          by 60 dB in\n";
    let mut worst: Vec<_> = c.resonances.iter().filter(|m| m.before[0].max(m.before[1]) > 0.3 || m.tied[0] || m.tied[1]).collect();
    worst.sort_by(|a, b| a.mode.hz.total_cmp(&b.mode.hz));
    for m in &worst {
        let time = |x: f64| if x < 0.1 { "< 0.1".to_string() } else { format!("{x:5.2}") };
        let side = |d: usize| format!("{} /{} s{}", time(m.before[d]), time(m.after[d]), if m.tied[d] { " *" } else { "  " });
        let _ = writeln!(s, "  {:>5.1}      {:.2} s           {}       {}", m.mode.hz, m.mode.t60(), side(0), side(1));
    }
    s += "\n  * has a band of its own, whose zero lies on the resonance: so it ends sooner at every place, not only here.\n\n";

    s += "Left alone:\n";
    let curve = |d: usize, f: f64| gain_db(c.bands.iter().filter(|b| b.side == d), f);
    for d in 0..2 {
        let dips: Vec<String> = (0..THIRDS)
            .filter(|i| third(*i) * 1.13 < o.high)
            .filter_map(|i| {
                let e: Vec<f64> = before[d].iter().map(|p| p[i]).collect();
                let (low, high) = (e.iter().copied().fold(f64::MAX, f64::min), e.iter().copied().fold(f64::MIN, f64::max));
                let why = if low > -4.0 || curve(d, third(i)) > 0.6 * -low {
                    return None;
                } else if third(i) < boost_from {
                    "too low to lift: the loudspeaker would have to move too far"
                } else if high > -1.0 {
                    "not at all places: two sounds cancel here and not there"
                } else if o.boost == 0.0 {
                    "cuts only was asked for"
                } else {
                    "a cancellation deeper than a filter may fill; it got what the limit allows"
                };
                Some(format!("    {:>4.0} Hz  {:+.0} to {:+.0} dB: {why}", third(i), low, high))
            })
            .collect();
        if !dips.is_empty() {
            let _ = writeln!(s, "  {}, too little level:\n{}", SIDES[d], dips.join("\n"));
        }
        let blind = stretches(|k| grid(k) < o.high && r.spots.iter().any(|p| !p.sides[d].trusted[k]));
        for (a, b) in blind {
            let _ = writeln!(s, "  {}, {:.0} to {:.0} Hz: too near the noise at some places to add anything", SIDES[d], grid(a), grid(b));
        }
    }
    let _ = writeln!(s, "  everything above {:.0} Hz{}: there the ear parts the direct sound from the reflections, a microphone does not", o.high, if shelf.is_some() { ", but for the shelf you asked for" } else { "" });
    let from = match o.low {
        Some(f) => format!("{f:.0} Hz, as you said"),
        None => format!("about {:.0} Hz, read from the curves, which often show too low a figure; the data sheet's value, as low=45, is better", c.low),
    };
    let _ = writeln!(s, "  the lowest notes: the loudspeakers end at {from}. What the room adds there up to the wanted level is kept, and nothing under {boost_from:.0} Hz is raised");
    if !r.together {
        s += "\nThe files of left and right do not share one clock, so what both do together is not known and was not used. The test file\n(--room-sweep), recorded in one go, gives it. If yours do have one clock: timing=same.\n";
    }

    if !slopes.is_empty() {
        let mean = slopes.iter().sum::<f64>() / slopes.len() as f64;
        let level = |d: usize| db(r.spots.iter().flat_map(|p| p.sides[d].direct.iter()).sum::<f64>() / (r.spots.len() * DIRECT) as f64);
        let _ = writeln!(s, "\nThe direct sound from 1 to 8 kHz, the first 3 to 6 ms:\n  slope {mean:+.1} dB per octave ({:+.1} to {:+.1} at the places); left is {:+.1} dB louder than right", slopes.iter().copied().fold(f64::MAX, f64::min), slopes.iter().copied().fold(f64::MIN, f64::max), level(0) - level(1));
        s += &match (shelf, o.tilt) {
            (Some(g), _) => format!("  one broad shelf of {g:+.1} dB works against the slope, as you asked{}\n", if g > 0.0 { "; the limit for boosts holds for it too" } else { "" }),
            (None, true) if refused => "  nothing was done about it, as nothing is corrected here\n".to_string(),
            (None, true) if mean < 0.0 && o.boost < 3.0 => "  nothing was done about it: the slope is too small, the places disagree, or the limit for boosts leaves no room for a shelf\n".to_string(),
            (None, true) => "  too small a slope, or the places disagree: nothing done\n".to_string(),
            (None, false) => "  nothing was done about it. tilt=yes would even out the slope with one broad shelf; look at the loudspeaker's own data first\n".to_string(),
        };
    }
    let _ = writeln!(s, "\nThe level all this is tied to: {:.1} dB, the mean from 300 to 480 Hz{}.", t.level, if shelf.is_some() { "" } else { ", which stays as it is" });
    s += "\nAfterwards measure again at the same places. A resonance that is still there means that the room has changed since.\n";
    s
}
