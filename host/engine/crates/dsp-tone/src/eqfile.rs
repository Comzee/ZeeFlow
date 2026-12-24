// SPDX-License-Identifier: MIT
//! Reads equaliser settings from text: the filter list that Room EQ Wizard exports and AutoEq publishes.

use crate::section::{Kind, Section, Width, BUTTERWORTH_Q};
use crate::{err, Result};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EqFile {
    pub preamp_db: f64,
    pub sections: Vec<Section>,
    /// Things the reader should know, such as a guessed width.
    pub notes: Vec<String>,
}

pub fn read(path: &Path) -> Result<EqFile> {
    let bytes = std::fs::read(path).or_else(|e| err(format!("{}: {e}", path.display())))?;
    parse(&String::from_utf8_lossy(&bytes)).or_else(|e| err(format!("{}: {e}", path.display())))
}

/// Lines that are neither a filter nor a pre-amplifier gain are headers and comments, and are skipped.
// SOURCE: public | line format: J. Mulcahy, "REW help: File menu" (sample of the filter settings file),
// https://www.roomeqwizard.com/help/help_en-GB/html/file.html
// SOURCE: public | filter names and which fields they carry: J. Thedering, "Equalizer APO, Configuration reference",
// https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/,
//
// SOURCE: public | "Preamp:" line and LSC/PK/HSC: J. Pasanen, AutoEq
pub fn parse(text: &str) -> Result<EqFile> {
    let mut out = EqFile::default();
    for (n, line) in text.lines().enumerate() {
        let Some((head, body)) = line.split_once(':') else { continue };
        let head = head.trim().to_ascii_lowercase();
        let words: Vec<&str> = body.split_whitespace().collect();
        let at = |e: crate::Error| crate::Error(format!("line {}: {e}", n + 1));
        if head == "preamp" {
            let gain = words.first().map_or(err("a gain is missing"), |w| number(w)).map_err(at)?;
            out.preamp_db += gain;
        } else if head == "equaliser" && !matches!(body.trim(), "Generic" | "Extended") {
            out.notes.push(format!("made for the equaliser \"{}\", whose Q may be defined in another way", body.trim()));
        } else if head.split_whitespace().next() == Some("filter") && words.first().is_some_and(|w| w.eq_ignore_ascii_case("on")) {
            if let Some(section) = filter(&words[1..], &mut out.notes).map_err(at)? {
                out.sections.push(section);
            }
        }
    }
    if out.sections.is_empty() && out.preamp_db == 0.0 {
        return err("no line of the form \"Filter 1: ON PK Fc 1000 Hz Gain -3.0 dB Q 1.41\" was found");
    }
    Ok(out)
}

fn filter(words: &[&str], notes: &mut Vec<String>) -> Result<Option<Section>> {
    let start = words.iter().position(|w| w.eq_ignore_ascii_case("fc")).unwrap_or(words.len());
    let (name, fields) = words.split_at(start);
    if name.first().is_none_or(|w| w.eq_ignore_ascii_case("none")) {
        return Ok(None);
    }
    let value = |label: &str| fields.iter().position(|w| w.eq_ignore_ascii_case(label)).and_then(|i| fields.get(i + 1)).map(|w| number(w)).transpose();
    let hz = value("Fc")?;
    let gain = value("Gain")?;
    let mut width = value("Q")?.map(Width::Q);
    if let Some(octaves) = value("Oct")? {
        width = Some(Width::Octaves(octaves));
    } else if let Some(sixtieths) = value("BW/60")? {
        width = Some(Width::Octaves(sixtieths / 60.0));
    }
    let kind = match name[0].to_ascii_uppercase().as_str() {
        "PK" | "PEQ" | "PA" | "MODAL" => Kind::Peak,
        "LP" | "LPQ" => Kind::LowPass,
        "HP" | "HPQ" => Kind::HighPass,
        "LP1" => Kind::LowPass1,
        "HP1" => Kind::HighPass1,
        "BP" => Kind::BandPass,
        "NO" => Kind::Notch,
        "AP" => Kind::AllPass,
        "LS" | "LSC" | "LSQ" => Kind::LowShelf,
        "HS" | "HSC" | "HSQ" => Kind::HighShelf,
        other => return err(format!("unknown filter type {other}")),
    };
    let shelf = matches!(kind, Kind::LowShelf | Kind::HighShelf);
    if let Some(slope) = name.get(1) {
        // "LSC 10.8 dB": a slope in dB per octave, with the centre frequency.
        if !shelf || !name[0].to_ascii_uppercase().ends_with('C') {
            return err(format!("\"{}\" belongs to a hardware equaliser and is not defined in public; export for the type \"Generic\"", name.join(" ")));
        }
        // SOURCE: own | two poles fall by 12 dB per octave, the steepest shelf S = 1; docs/dsp/tone-notes.md "Filter files"
        width = width.or(Some(Width::Slope(number(slope)? / 12.0)));
    }
    let Some(hz) = hz else { return err("the frequency (Fc) is missing") };
    if gain.is_none() && (shelf || kind == Kind::Peak) {
        return err("the gain is missing");
    }
    let width = match (width, kind) {
        (Some(w), _) => w,
        (None, Kind::Peak | Kind::AllPass) => return err("the width (Q) is missing"),
        (None, Kind::Notch) => {
            // SOURCE: own | a guess, reported to the user; docs/dsp/tone-notes.md "Filter files"
            notes.push(format!("the notch at {hz} Hz gives no Q; 30 is used"));
            Width::Q(30.0)
        }
        (None, Kind::LowPass | Kind::HighPass | Kind::LowPass1 | Kind::HighPass1) => Width::Q(BUTTERWORTH_Q),
        (None, _) => {
            notes.push(format!("the {} at {hz} Hz gives no Q; 0.707 is used", name[0]));
            Width::Q(BUTTERWORTH_Q)
        }
    };
    Section::new(kind, hz, width, gain.unwrap_or(0.0)).map(Some)
}

/// A number, perhaps with its unit attached ("129.1Hz"), perhaps with a decimal comma.
fn number(word: &str) -> Result<f64> {
    let digits = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let commas = digits.matches(',').count();
    let plain = match digits.rsplit_once(',') {
        None => digits.to_string(),
        Some((_, after)) if commas == 1 && !digits.contains('.') && after.len() != 3 => digits.replace(',', "."),
        Some(_) if digits.contains('.') => digits.replace(',', ""),
        Some(_) => return err(format!("\"{word}\" could mean thousands or decimals; write it with a point")),
    };
    plain.parse::<f64>().ok().filter(|v| v.is_finite()).map_or(err(format!("\"{word}\" is not a number")), Ok)
}
