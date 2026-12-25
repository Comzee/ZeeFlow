// SPDX-License-Identifier: MIT
//! The text that describes a whole setup. One line, one thing; `#` starts a comment. The full grammar with examples is
//! in `docs/dsp/tone-setups.md`.
//!
//! ```text
//! options fir=linear prering=5ms expand=yes
//! pipe  0.5*in0 + 0.5*in1  >  lshelf f=80 q=0.7 g=3  >  out0 + out1      # mid
//! pipe  0.5*in0 - 0.5*in1  >  wav "side.wav"  >  gain -2dB  >  out0 - out1  # side
//! crossfeed out0 out1 preset=2
//! stage out0 out1 room=yes
//! headphone out0 out1 "measured.txt" target="target.txt"
//! ```

use crate::correction::{Correction, CorrectionPhase, CorrectionSpec, Measured};
use crate::crossfeed::{self, CrossfeedSpec, PRESETS};
use crate::delay::SPEED_OF_SOUND;
use crate::headphone::{self, HeadphoneSpec};
use crate::ir::Ir;
use crate::loudness::LoudnessSpec;
use crate::phase::FirPhase;
use crate::section::{Curve, Kind, Section, Shape, Width, BUTTERWORTH_Q};
use crate::stage::StageSpec;
use crate::testtone::TestTone;
use crate::timed::{LevelKept, Stage as TimedStage};
use crate::{eqfile, err, from_db, read_text, unmarked, Error, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Channels and their factors.
pub type Mix = Vec<(usize, f64)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Gain(f64),
    Eq(Section),
    /// RIAA playback curve; the flag adds the 20 Hz subsonic pole.
    Riaa(bool),
    /// Equaliser text file; the flag keeps its sections minimum phase.
    EqFile(PathBuf, bool),
    Wav(PathBuf, usize),
    /// An impulse response that has been read.
    Response(Arc<Ir>),
    Samples(f64),
    Seconds(f64),
}

impl Stage {
    /// The stage with its file read: an equaliser file becomes its gain and its sections, a WAV file its samples. Any other
    /// stage stays as it is.
    pub fn read(&self) -> Result<Vec<Stage>> {
        Ok(match self {
            Stage::EqFile(path, keep) => {
                let file = eqfile::read(path)?;
                let sections = file.sections.into_iter().map(|s| Stage::Eq(Section { keep_phase: *keep, ..s }));
                std::iter::once(Stage::Gain(from_db(file.preamp_db))).chain(sections).collect()
            }
            Stage::Wav(path, channel) => vec![Stage::Response(Arc::new(Ir::from_wav(path, *channel)?))],
            other => vec![other.clone()],
        })
    }
}

/// Sum of inputs, through stages, to a sum of outputs.
#[derive(Clone, Debug, PartialEq)]
pub struct Pipe {
    pub from: Mix,
    pub stages: Vec<Stage>,
    pub to: Mix,
}

impl Pipe {
    /// One channel, straight through.
    pub(crate) fn plain(channel: usize) -> Pipe {
        Pipe { from: vec![(channel, 1.0)], stages: Vec::new(), to: vec![(channel, 1.0)] }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Level {
    pub gain_db: f64,
    pub metres: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Correct {
    pub outputs: Vec<usize>,
    pub measured: PathBuf,
    /// Applies at this output rate only, in Hz.
    // SOURCE: public | corrections are kept per output format: J. Laako, HQPlayer Desktop manual 6.3.0, 2026, section 7, p. 47,
    // https://signalyst.com/hqplayer-desktop/
    pub rate: Option<u32>,
    pub target: Option<PathBuf>,
    pub spec: CorrectionSpec,
    /// What the two files held, once [`Setup::with_files`] has read them.
    pub held: Option<(Measured, Option<Measured>)>,
}

impl Correct {
    pub fn load(&self) -> Result<Correction> {
        let (measured, target) = self.files()?;
        Correction::new(&measured, target.as_ref(), &self.spec)
    }
    fn files(&self) -> Result<(Measured, Option<Measured>)> {
        match &self.held {
            Some(held) => Ok(held.clone()),
            None => Ok((Measured::read(&self.measured)?, self.target.as_deref().map(Measured::read).transpose()?)),
        }
    }
}

/// The correction of a headphone from one or more measurements of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Headphone {
    pub outputs: Vec<usize>,
    pub measured: Vec<PathBuf>,
    pub target: Option<PathBuf>,
    pub spec: HeadphoneSpec,
    /// What the files held, once [`Setup::with_files`] has read them.
    pub held: Option<(Vec<Measured>, Option<Measured>)>,
}

impl Headphone {
    pub fn load(&self) -> Result<Correction> {
        let (measured, target) = self.files()?;
        headphone::estimate(&measured, target.as_ref(), &self.spec)
    }
    fn files(&self) -> Result<(Vec<Measured>, Option<Measured>)> {
        match &self.held {
            Some(held) => Ok(held.clone()),
            None => Ok((self.measured.iter().map(|m| Measured::read(m)).collect::<Result<_>>()?, self.target.as_deref().map(Measured::read).transpose()?)),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    /// Equalisers as FIR filters; `None` runs them as they are.
    pub fir: Option<FirPhase>,
    pub expand: bool,
    /// Impulse responses keep their band up to its very end: [`crate::ir::Ir::at_rate_sharp`].
    pub sharp: bool,
    /// Leave the level as written, even if tones go over full scale.
    pub no_trim: bool,
    /// Take off enough for every signal there can be, not only for steady tones.
    pub trim_peaks: bool,
    pub curve: Curve,
    pub pipes: Vec<Pipe>,
    pub crossfeed: Vec<(usize, usize, CrossfeedSpec)>,
    /// Left and right output, and what each ear gets of them.
    pub stage: Option<(usize, usize, StageSpec)>,
    pub headphone: Vec<Headphone>,
    /// Starts with stage and headphone correction off: the plain sound, equally loud.
    pub headphones_off: bool,
    pub loudness: Vec<(Vec<usize>, LoudnessSpec)>,
    pub correct: Vec<Correct>,
    pub levels: Vec<(usize, Level)>,
    /// Noise in place of the music.
    pub testtone: Option<TestTone>,
}

/// Most inputs, outputs or pipes.
// SOURCE: public | 128 pipelines and channels: HQPlayer Desktop manual 6.3.0, section 7
pub const MOST_CHANNELS: usize = 128;

impl Setup {
    /// Each loudness control may use all the room that the volume leaves, so two on one output would use it twice.
    // SOURCE: own | docs/dsp/tone-notes.md "Loudness"
    pub(crate) fn one_loudness_each(&self) -> Result<()> {
        let outs: Vec<usize> = self.loudness.iter().flat_map(|(outs, _)| outs.iter().copied()).collect();
        match outs.iter().enumerate().find(|(i, ch)| outs[..*i].contains(ch)) {
            Some((_, ch)) => err(format!("out{ch} has two loudness controls: together they would go over full scale, because each uses all the room the volume leaves; put the bands of both into one")),
            None => Ok(()),
        }
    }

    /// Left and right output of the headphone, if the setup has lines for one.
    // SOURCE: own | one headphone and both its sides, because "on" and "off" are made equally loud for a pair of ears
    pub fn ears(&self) -> Result<Option<[usize; 2]>> {
        let mut named: Vec<usize> = self.stage.iter().flat_map(|(l, r, _)| [*l, *r]).collect();
        let corrected: Vec<usize> = self.headphone.iter().flat_map(|h| h.outputs.iter().copied()).collect();
        if let Some((_, ch)) = corrected.iter().enumerate().find(|(i, ch)| corrected[..*i].contains(ch)) {
            return err(format!("out{ch} has two headphone corrections; files of the same headphone go into one line"));
        }
        for ch in corrected {
            if !named.contains(&ch) {
                named.push(ch);
            }
        }
        match named[..] {
            [] => Ok(None),
            [l, r] if l != r => Ok(Some([l, r])),
            _ => err("`stage` and `headphone` are for one headphone: they must name two outputs, left and right"),
        }
    }

    pub fn read(path: &Path) -> Result<Setup> {
        Setup::parse(&read_text(path)?, path.parent().unwrap_or(Path::new("."))).or_else(|e| err(format!("{}, {e}", path.display())))
    }

    /// The same setup with the contents of all its files inside. What is built from it never looks at the disk again, so its
    /// level cannot change behind the back of whoever was told what it takes off.
    pub fn with_files(mut self) -> Result<Setup> {
        for (i, p) in self.pipes.iter_mut().enumerate() {
            let read = p.stages.iter().map(Stage::read).collect::<Result<Vec<_>>>().or_else(|e| err(format!("pipe {}: {e}", i + 1)))?;
            p.stages = read.into_iter().flatten().collect();
        }
        for c in &mut self.correct {
            c.held = Some(c.files()?);
        }
        for h in &mut self.headphone {
            h.held = Some(h.files()?);
        }
        Ok(self)
    }

    /// File names in the text are relative to `folder`.
    pub fn parse(text: &str, folder: &Path) -> Result<Setup> {
        let mut setup = Setup::default();
        for (n, line) in unmarked(text).lines().enumerate() {
            tokens(line).and_then(|t| setup.line(&t, folder)).map_err(|e| Error(format!("line {}: {e}", n + 1)))?;
        }
        if setup.pipes.len() > MOST_CHANNELS {
            return err(format!("{} pipes; {MOST_CHANNELS} are possible", setup.pipes.len()));
        }
        setup.ears()?;
        Ok(setup)
    }

    fn line(&mut self, tokens: &[String], folder: &Path) -> Result<()> {
        let Some((word, rest)) = tokens.split_first() else { return Ok(()) };
        match word.as_str() {
            "options" => {
                let mut a = Args::new(rest);
                let given = a.value("prering", TIME)?;
                let limit = given.filter(|t| *t >= 0.0);
                // SOURCE: public | a negative time means no limit: HQPlayer Desktop manual 6.3.0, p. 46
                // Without a limit nothing is left for the wall to do.
                let strict = a.yes("strict")? && (limit.is_some() || given.is_none());
                match (a.text("fir").as_deref(), limit, strict) {
                    (None | Some("off"), None, false) => {}
                    (Some("minimum"), None, false) => self.fir = Some(FirPhase::Minimum),
                    (Some("linear"), limit, false) => self.fir = Some(FirPhase::Linear { limit }),
                    (Some("linear"), Some(limit), true) => self.fir = Some(FirPhase::Strict { limit }),
                    (Some("linear"), None, true) => return err("`strict` needs a limit: prering=5ms strict=yes"),
                    (Some("off" | "minimum") | None, _, _) => return err("`prering` and `strict` go with fir=linear"),
                    (Some(other), _, _) => return err(format!("fir={other}: off, minimum or linear are possible")),
                }
                self.expand |= a.yes("expand")?;
                match a.text("edge").as_deref() {
                    None => {}
                    Some("gentle") => self.sharp = false,
                    Some("sharp") => self.sharp = true,
                    Some(other) => return err(format!("edge={other}: gentle or sharp are possible")),
                }
                match a.text("trim").as_deref() {
                    None => {}
                    Some("auto") => (self.no_trim, self.trim_peaks) = (false, false),
                    Some("peaks") => (self.no_trim, self.trim_peaks) = (false, true),
                    Some("off") => (self.no_trim, self.trim_peaks) = (true, false),
                    Some(other) => return err(format!("trim={other}: auto, peaks or off are possible")),
                }
                match a.text("curve").as_deref() {
                    None => {}
                    Some("analog") => self.curve = Curve::Analog,
                    Some("exact") => self.curve = Curve::Exact,
                    Some("bilinear") => self.curve = Curve::Bilinear,
                    Some(other) => return err(format!("curve={other}: analog, exact or bilinear are possible")),
                }
                a.done()
            }
            "pipe" => {
                let parts: Vec<&[String]> = rest.split(|t| t == ">").collect();
                let [from, stages @ .., to] = parts.as_slice() else { return err("a pipe needs at least \"in0 > out0\"") };
                let stages = stages.iter().map(|s| stage(s, folder)).collect::<Result<_>>()?;
                self.pipes.push(Pipe { from: mix(from, "in")?, stages, to: mix(to, "out")? });
                Ok(())
            }
            "crossfeed" => {
                let mut a = Args::new(rest);
                let outs = a.outputs()?;
                let [l, r] = outs[..] else { return err("cross-feed needs two outputs, left and right") };
                let preset = a.value("preset", NONE)?.unwrap_or(1.0);
                let spec = *PRESETS.get((preset as usize).wrapping_sub(1)).ok_or(Error("the presets are 1, 2 and 3".into()))?;
                let kind = match a.text("middle").as_deref() {
                    None | Some("softer") => crossfeed::Kind::Bauer,
                    Some("kept") => crossfeed::Kind::MiddleKept,
                    Some(other) => return err(format!("middle={other}: softer or kept are possible")),
                };
                let spec = CrossfeedSpec { hz: a.value("f", HZ)?.unwrap_or(spec.hz), level_db: a.value("level", DB)?.unwrap_or(spec.level_db), kind };
                spec.peak_gain_db()?;
                self.crossfeed.push((l, r, spec));
                a.done()
            }
            "stage" => {
                let mut a = Args::new(rest);
                let outs = a.outputs()?;
                let [l, r] = outs[..] else { return err("a stage needs two outputs, left and right") };
                let spec = StageSpec { strength: a.value("strength", NONE)?.unwrap_or(1.0), room: a.yes("room")? };
                spec.check()?;
                if self.stage.replace((l, r, spec)).is_some() {
                    return err("there is a stage already");
                }
                a.done()
            }
            "headphone" => {
                let mut a = Args::new(rest);
                let (outputs, d) = (a.outputs()?, HeadphoneSpec::default());
                let rigs = a.value("rigs", NONE)?.unwrap_or(d.rigs as f64);
                if !(rigs.fract() == 0.0 && (1.0..=1000.0).contains(&rigs)) {
                    return err("rigs= is a whole number: how many different measuring heads the files come from");
                }
                let spec = HeadphoneSpec { rigs: rigs as usize, most_boost: a.value("boost", DB)?.unwrap_or(d.most_boost) };
                let target = a.text("target").map(|t| folder.join(t));
                let mut measured = vec![a.file(folder)?];
                while !a.plain.is_empty() {
                    measured.push(a.file(folder)?);
                }
                spec.check(measured.len())?;
                self.headphone.push(Headphone { outputs, measured, target, spec, held: None });
                a.done()
            }
            "headphone-level-kept" => err("this line is a whole setup: no other line beside it, and only the host runs it"),
            "loudness" => {
                let mut parts = rest.split(|t| t == ">");
                let mut a = Args::new(parts.next().unwrap_or(&[]));
                let mut spec = LoudnessSpec::default();
                let outs = a.outputs()?;
                spec.from_db = a.value("from", DB)?.unwrap_or(spec.from_db);
                spec.to_db = a.value("to", DB)?.unwrap_or(spec.to_db);
                a.done()?;
                let own: Vec<Section> = parts.map(|s| match stage(s, folder)? { Stage::Eq(s) => Ok(s), _ => err("loudness takes equaliser sections only") }).collect::<Result<_>>()?;
                if !own.is_empty() {
                    spec.sections = own;
                }
                spec.check()?;
                self.loudness.push((outs, spec));
                self.one_loudness_each()
            }
            "correct" => {
                let mut a = Args::new(rest);
                let (outputs, d) = (a.outputs()?, CorrectionSpec::default());
                let spec = CorrectionSpec {
                    band_hz: (a.value("lo", HZ)?.unwrap_or(d.band_hz.0), a.value("hi", HZ)?.unwrap_or(d.band_hz.1)),
                    most_boost: a.value("boost", DB)?.unwrap_or(d.most_boost),
                    most_cut: a.value("cut", DB)?.unwrap_or(d.most_cut),
                    smooth: a.value("smooth", NONE)?.unwrap_or(d.smooth),
                    strength: a.value("strength", NONE)?.unwrap_or(d.strength),
                    phase: match a.text("phase").as_deref() {
                        None | Some("minimum") => CorrectionPhase::Minimum,
                        Some("linear") => CorrectionPhase::Linear,
                        Some("measured") => CorrectionPhase::Measured,
                        Some(other) => return err(format!("phase={other}: minimum, linear or measured are possible")),
                    },
                    limit: a.value("prering", TIME)?.filter(|t| *t >= 0.0),
                };
                let target = a.text("target").map(|t| folder.join(t));
                let measured = a.file(folder)?;
                let rate = a.rate()?;
                self.correct.push(Correct { outputs, measured, rate, target, spec, held: None });
                a.done()
            }
            "level" => {
                let mut a = Args::new(rest);
                let outs = a.outputs()?;
                let level = Level { gain_db: a.value("gain", DB)?.unwrap_or(0.0), metres: a.value("distance", LENGTH)? };
                if level.metres.is_some_and(|m| !(0.0..=1000.0).contains(&m)) {
                    return err("a distance must be between 0 and 1000 m");
                }
                self.levels.extend(outs.into_iter().map(|o| (o, level.clone())));
                a.done()
            }
            "testtone" => {
                let mut a = Args::new(rest);
                let tone = TestTone { level_db: a.need("level", DB)?, each: a.value("each", TIME)? };
                tone.check()?;
                self.testtone = Some(tone);
                a.done()
            }
            other => err(format!("\"{other}\" is unknown; a line starts with options, pipe, crossfeed, stage, headphone, loudness, correct, level or testtone")),
        }
    }
}

type Units = &'static [(&'static str, f64)];
const NONE: Units = &[];
const HZ: Units = &[("kHz", 1000.0), ("Hz", 1.0)];
const DB: Units = &[("dB", 1.0)];
const TIME: Units = &[("ms", 1e-3), ("us", 1e-6), ("s", 1.0)];
const LENGTH: Units = &[("cm", 0.01), ("mm", 0.001), ("m", 1.0)];

fn quantity(text: &str, units: Units) -> Result<f64> {
    let (digits, factor) = units.iter().find_map(|(u, f)| text.strip_suffix(u).map(|t| (t, *f))).unwrap_or((text, 1.0));
    digits.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map_or(err(format!("\"{text}\" is not a number here")), |v| Ok(v * factor))
}

/// Words parted by spaces; quotes hold a word together and are removed; `#` ends the line.
fn tokens(line: &str) -> Result<Vec<String>> {
    let (mut all, mut word, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            '#' if !quoted => break,
            c if c.is_whitespace() && !quoted => {
                if any {
                    all.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => {
                word.push(c);
                any = true;
            }
        }
    }
    if quoted {
        return err("a quotation mark is not closed");
    }
    if any {
        all.push(word);
    }
    Ok(all)
}

/// `0.5*in0 - -6dB*in1`: terms parted by a plus or minus that stands alone.
fn mix(tokens: &[String], side: &str) -> Result<Mix> {
    let mut out: Mix = Vec::new();
    let (mut sign, mut open) = (1.0, true);
    for t in tokens {
        match (t.as_str(), open) {
            ("+", false) => (sign, open) = (1.0, true),
            ("-", _) => (sign, open) = (if open { -sign } else { -1.0 }, true),
            (term, true) => {
                let (factor, name) = term.rsplit_once('*').unwrap_or(match term.strip_prefix('-') {
                    Some(name) => ("-1", name),
                    None => ("1", term),
                });
                let factor = if factor.ends_with("dB") { from_db(quantity(factor, DB)?) } else { quantity(factor, NONE)? };
                out.push((channel(name, side)?, sign * factor));
                open = false;
            }
            _ => return err(format!("\"{t}\": put a + or - with spaces around it between channels")),
        }
    }
    if open {
        return err(format!("a channel such as {side}0 is missing"));
    }
    Ok(out)
}

fn channel(name: &str, side: &str) -> Result<usize> {
    let number = name.strip_prefix(side).and_then(|n| n.parse::<usize>().ok());
    number.filter(|n| *n < MOST_CHANNELS).map_or(err(format!("\"{name}\" is not a channel; they are {side}0 to {side}{}", MOST_CHANNELS - 1)), Ok)
}

/// `name=value` settings and plain words of one stage; everything must be used.
struct Args {
    plain: Vec<String>,
    pairs: Vec<(String, String)>,
}

impl Args {
    fn new(tokens: &[String]) -> Args {
        let mut a = Args { plain: Vec::new(), pairs: Vec::new() };
        for t in tokens {
            match t.split_once('=') {
                Some((k, v)) if k.chars().all(|c| c.is_ascii_alphanumeric()) => a.pairs.push((k.into(), v.into())),
                _ => a.plain.push(t.clone()),
            }
        }
        a
    }
    fn text(&mut self, key: &str) -> Option<String> {
        let i = self.pairs.iter().position(|(k, _)| k == key)?;
        Some(self.pairs.remove(i).1)
    }
    fn value(&mut self, key: &str, units: Units) -> Result<Option<f64>> {
        self.text(key).map(|v| quantity(&v, units).or_else(|e| err(format!("{key}: {e}")))).transpose()
    }
    fn need(&mut self, key: &str, units: Units) -> Result<f64> {
        self.value(key, units)?.map_or(err(format!("{key}= is missing")), Ok)
    }
    /// `rate=`: whole hertz, to be compared with the rate of a stream.
    fn rate(&mut self) -> Result<Option<u32>> {
        match self.value("rate", HZ)? {
            None => Ok(None),
            Some(r) if r.fract() == 0.0 && (1000.0..=100_000_000.0).contains(&r) => Ok(Some(r as u32)),
            Some(r) => err(format!("rate={r}: whole Hz from 1000 to 100000000 are possible")),
        }
    }
    fn yes(&mut self, key: &str) -> Result<bool> {
        match self.text(key).as_deref() {
            None | Some("no") => Ok(false),
            Some("yes") => Ok(true),
            Some(other) => err(format!("{key}={other}: yes or no are possible")),
        }
    }
    fn word(&mut self, what: &str) -> Result<String> {
        if self.plain.is_empty() { err(format!("{what} is missing")) } else { Ok(self.plain.remove(0)) }
    }
    fn file(&mut self, folder: &Path) -> Result<PathBuf> {
        Ok(folder.join(self.word("a file name")?))
    }
    fn outputs(&mut self) -> Result<Vec<usize>> {
        let mut outs = Vec::new();
        while self.plain.first().is_some_and(|w| channel(w, "out").is_ok()) {
            outs.push(channel(&self.plain.remove(0), "out")?);
        }
        if outs.is_empty() { err("an output such as out0 is missing") } else { Ok(outs) }
    }
    fn done(self) -> Result<()> {
        match self.pairs.first().map(|(k, _)| k).or(self.plain.first()) {
            Some(extra) => err(format!("\"{extra}\" does not belong here (or stands twice)")),
            None => Ok(()),
        }
    }
}

fn kind_name(kind: Kind) -> &'static str {
    KINDS.iter().find(|(_, k)| *k == kind).map_or("", |(n, _)| n)
}

/// The usual short names, as in the public feature list.
const KINDS: [(&str, Kind); 10] = [
    ("lp", Kind::LowPass),
    ("lp1", Kind::LowPass1),
    ("hp", Kind::HighPass),
    ("hp1", Kind::HighPass1),
    ("bp", Kind::BandPass),
    ("ap", Kind::AllPass),
    ("notch", Kind::Notch),
    ("peak", Kind::Peak),
    ("lshelf", Kind::LowShelf),
    ("hshelf", Kind::HighShelf),
];

fn stage(tokens: &[String], folder: &Path) -> Result<Stage> {
    let Some((name, rest)) = tokens.split_first() else { return err("there is nothing between two \">\"") };
    let mut a = Args::new(rest);
    let keep = |a: &mut Args| match a.text("phase").as_deref() {
        None | Some("linear") => Ok(false),
        Some("minimum") => Ok(true),
        Some(other) => err(format!("phase={other}: linear or minimum are possible")),
    };
    let done = if let Some((_, kind)) = KINDS.iter().find(|(n, _)| n == name) {
        let first_order = matches!(kind, Kind::LowPass1 | Kind::HighPass1);
        let gainful = matches!(kind, Kind::Peak | Kind::LowShelf | Kind::HighShelf);
        let hz = a.need("f", HZ)?;
        let gain = if gainful { a.need("g", DB)? } else { 0.0 };
        let (q, bw, s) = if first_order { (None, None, None) } else { (a.value("q", NONE)?, a.value("bw", NONE)?, a.value("s", NONE)?) };
        let shelf = matches!(kind, Kind::LowShelf | Kind::HighShelf);
        let pass = matches!(kind, Kind::LowPass | Kind::HighPass);
        let width = match (q, bw, s) {
            (Some(q), None, None) => Width::Q(q),
            (None, Some(bw), None) if !shelf => Width::Octaves(bw),
            (None, None, Some(s)) if shelf || pass => Width::Slope(s),
            (None, None, None) if first_order || shelf || pass => Width::Q(BUTTERWORTH_Q),
            (None, None, None) => return err(format!("{name} needs q= or bw=")),
            _ => return err(format!("{name}: give one of q=, {}", if shelf { "s= (slope)" } else if pass { "bw= (octaves), s= (slope)" } else { "bw= (octaves)" })),
        };
        let mut section = Section::new(*kind, hz, width, gain)?;
        section.keep_phase = keep(&mut a)?;
        Stage::Eq(section)
    } else {
        match name.as_str() {
            "biquad" => {
                let mut c = [0.0; 6];
                for (c, key) in c.iter_mut().zip(["b0", "b1", "b2", "a0", "a1", "a2"]) {
                    *c = a.need(key, NONE)?;
                }
                let rate = a.rate()?;
                let shape = Shape::Raw { b: [c[0], c[1], c[2]], a: [c[3], c[4], c[5]], rate };
                let section = Section { shape, keep_phase: keep(&mut a)? };
                section.design(rate.unwrap_or(1) as f64, Curve::Analog)?;
                Stage::Eq(section)
            }
            "gain" => {
                let g = a.word("the gain")?;
                Stage::Gain(if g.ends_with("dB") { from_db(quantity(&g, DB)?) } else { quantity(&g, NONE)? })
            }
            "eq" => {
                let keep = keep(&mut a)?;
                Stage::EqFile(a.file(folder)?, keep)
            }
            "wav" => {
                let ch = a.value("channel", NONE)?.unwrap_or(0.0);
                Stage::Wav(a.file(folder)?, ch as usize)
            }
            "delay" => {
                let d = a.word("the delay (2.5ms, 30cm, 12samples)")?;
                let speed = a.value("speed", NONE)?.unwrap_or(SPEED_OF_SOUND);
                let stage = if let Some(n) = d.strip_suffix("samples") {
                    Stage::Samples(quantity(n, NONE)?)
                } else if d.ends_with('s') {
                    Stage::Seconds(quantity(&d, TIME)?)
                } else if d.ends_with('m') && speed > 0.0 {
                    Stage::Seconds(quantity(&d, LENGTH)? / speed)
                } else {
                    return err("a delay needs a unit: samples, s, ms, us, m, cm or mm");
                };
                match stage {
                    Stage::Seconds(t) if !(0.0..=10.0).contains(&t) => return err("a delay must be between 0 and 10 s"),
                    Stage::Samples(n) if !(0.0..=1e7).contains(&n) => return err("a delay must be between 0 and 10 million samples"),
                    s => s,
                }
            }
            "riaa" => Stage::Riaa(a.yes("subsonic")?),
            other => return err(format!("unknown stage \"{other}\"")),
        }
    };
    a.done()?;
    Ok(done)
}

/// A section as it is written in a pipe.
impl std::fmt::Display for Section {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.shape {
            Shape::Standard { kind, hz, gain_db, width, .. } => {
                write!(f, "{} f={hz}", kind_name(kind))?;
                if !matches!(kind, Kind::LowPass1 | Kind::HighPass1) {
                    match width {
                        Width::Q(q) => write!(f, " q={q}")?,
                        Width::Octaves(bw) => write!(f, " bw={bw}")?,
                        Width::Slope(s) => write!(f, " s={s}")?,
                    }
                }
                if matches!(kind, Kind::Peak | Kind::LowShelf | Kind::HighShelf) {
                    write!(f, " g={gain_db}")?;
                }
            }
            Shape::Raw { b, a, rate } => {
                write!(f, "biquad b0={} b1={} b2={} a0={} a1={} a2={}", b[0], b[1], b[2], a[0], a[1], a[2])?;
                if let Some(r) = rate {
                    write!(f, " rate={r}")?;
                }
            }
            Shape::Analog { num, den, hz } => write!(f, "analog {num:?} / {den:?} at {hz} Hz")?,
        }
        if self.keep_phase { f.write_str(" phase=minimum") } else { Ok(()) }
    }
}

/// A setup that is one `headphone-level-kept` line; `None` for any other. It has its own gain and guard, so no `options` can take them away.
pub(crate) fn level_kept(path: &Path) -> Result<Option<LevelKept>> {
    let text = read_text(path)?;
    let mut lines = unmarked(&text).lines().map(tokens).filter(|t| !matches!(t, Ok(t) if t.is_empty()));
    let (Some(Ok(line)), None) = (lines.next(), lines.next()) else { return Ok(None) };
    if line[0] != "headphone-level-kept" {
        return Ok(None);
    }
    let (folder, mut a) = (path.parent().unwrap_or(Path::new(".")), Args::new(&line[1..]));
    let stage = match a.text("stage").as_deref() {
        None => TimedStage::Off,
        Some("timed") => TimedStage::Timed,
        Some("timed-room") => TimedStage::TimedRoom,
        Some(other) => return err(format!("stage={other}: timed or timed-room")),
    };
    let target = a.text("target").map(|t| folder.join(t));
    let mut measured = vec![a.file(folder)?];
    while !a.plain.is_empty() {
        measured.push(a.file(folder)?);
    }
    a.done()?;
    Ok(Some(LevelKept { measured, target, stage }))
}
