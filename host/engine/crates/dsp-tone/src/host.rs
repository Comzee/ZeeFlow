// SPDX-License-Identifier: MIT
//! A setup as a part of the host's chain: one process per channel, or one for all when it mixes them.

use crate::ears::{Ears, guard};
use crate::matrix::Matrix;
use crate::output::OutputStage;
use crate::section::{Curve, Shape};
use crate::setup::{MOST_CHANNELS, Pipe, Setup, Stage};
use crate::stage::StageSpec;
use crate::{Error, Result, err};
use dsp_api::{About, Cost, Kind, LinkedProcess, Process, Registry};
use dsp_level::limiter::LinkedLimiter;
use std::path::Path;
use std::sync::Arc;

/// One channel of a setup that treats its channels apart: the pipe, then level, distance and correction.
pub struct ChannelStage {
    matrix: Matrix,
    output: OutputStage,
}

impl Process for ChannelStage {
    fn process(&mut self, block: &mut [f64]) {
        self.matrix.process_in_place(&mut [&mut *block]);
        self.output.process(&mut [block]);
    }
    fn reset(&mut self) {
        self.matrix.reset();
        self.output.reset();
    }
    fn delay(&self) -> usize {
        self.matrix.delay() + self.output.delay()
    }
    fn holds(&self) -> usize {
        self.matrix.holds() + self.output.holds()
    }
}

/// All channels of a setup that mixes them: the matrix with its cross-feed, then level, distance and correction. A setup for a
/// headphone has its stage and correction between the two, and a limiter behind everything.
pub struct AllChannels {
    matrix: Matrix,
    ears: Option<(Ears, LinkedLimiter)>,
    output: OutputStage,
}

/// On the way to a headphone a sample above this is damage and counts as silence: +24 dBFS. The limiter would hold it at full scale, which in
/// the middle of quiet music is a loud click, and would turn the music down for it.
// SOURCE: own | far above the few dB by which decoded music goes over; docs/dsp/stage-notes.md "Never loud"
pub(crate) const MOST_SAMPLE: f64 = 16.0;

impl AllChannels {
    /// Stage and headphone correction on, or the plain sound, equally loud and equally late, by a fade of 10 ms.
    pub fn set_headphones(&mut self, on: bool) {
        if let Some((ears, _)) = &mut self.ears {
            ears.set(on);
        }
    }

    /// The part for the headphone, if the setup has one.
    pub fn ears(&self) -> Option<&Ears> {
        self.ears.as_ref().map(|e| &e.0)
    }

    /// The limiter behind it, for its counters.
    pub fn guard(&self) -> Option<&LinkedLimiter> {
        self.ears.as_ref().map(|e| &e.1)
    }
}

impl LinkedProcess for AllChannels {
    fn process(&mut self, channels: &mut [&mut [f64]]) {
        if self.ears.is_some() {
            channels.iter_mut().flat_map(|c| c.iter_mut()).for_each(|x| *x = if x.abs() <= MOST_SAMPLE { *x } else { 0.0 });
        }
        self.matrix.process_in_place(channels);
        if let Some((ears, _)) = &mut self.ears {
            ears.process(channels);
        }
        self.output.process(channels);
        if let Some((_, guard)) = &mut self.ears {
            guard.process(channels);
        }
    }
    fn reset(&mut self) {
        self.matrix.reset();
        self.output.reset();
        if let Some((ears, guard)) = &mut self.ears {
            ears.reset();
            guard.reset();
        }
    }
    fn delay(&self) -> usize {
        self.matrix.delay() + self.output.delay() + self.ears.as_ref().map_or(0, |(ears, guard)| ears.delay() + guard.delay())
    }
    fn holds(&self) -> usize {
        self.matrix.holds() + self.output.holds() + self.ears.as_ref().map_or(0, |(ears, guard)| ears.delay() + guard.delay())
    }
}

fn leads_to(setup: &Setup, output: usize) -> bool {
    setup.pipes.iter().any(|p| p.to.iter().any(|(ch, _)| *ch == output))
}

/// How many channels a setup is made for: as many as it names, and at least two if no pipe says where they go.
fn channels_named(setup: &Setup) -> usize {
    let pipes = setup.pipes.iter().flat_map(|p| p.from.iter().chain(&p.to)).map(|(ch, _)| *ch);
    let rest = setup.crossfeed.iter().flat_map(|(l, r, _)| [*l, *r]).chain(setup.levels.iter().map(|(ch, _)| *ch)).chain(setup.correct.iter().flat_map(|c| c.outputs.clone()));
    let rest = rest.chain(setup.stage.iter().flat_map(|(l, r, _)| [*l, *r])).chain(setup.headphone.iter().flat_map(|h| h.outputs.clone()));
    let named = pipes.chain(rest).map(|ch| ch + 1).max().unwrap_or(0);
    if setup.pipes.is_empty() { named.max(2) } else { named }
}

/// The rate and the number of channels the listener is told the level for, and that level. Every stream is checked again at its own.
// SOURCE: own | docs/dsp/tone-notes.md "Registration"
fn preview(setup: &Setup) -> Result<(u32, usize, f64)> {
    let channels = channels_named(setup);
    let sections = || setup.pipes.iter().flat_map(|p| &p.stages).filter_map(|s| if let Stage::Eq(s) = s { Some(s.shape) } else { None });
    let fixed = sections().find_map(|s| if let Shape::Raw { rate, .. } = s { rate } else { None });
    let mut rates: Vec<u32> = fixed.map_or_else(|| setup.correct.iter().filter_map(|c| c.rate).collect(), |r| vec![r]);
    if rates.is_empty() {
        // The bilinear curve needs its frequencies below half the rate.
        let highest = sections().map(|s| if let Shape::Standard { hz, .. } = s { hz } else { 0.0 }).fold(0.0, f64::max);
        let mut rate = 44_100;
        while setup.curve == Curve::Bilinear && rate as f64 <= 2.0 * highest && rate < 100_000_000 {
            rate = (2 * rate).min(100_000_000);
        }
        rates.push(rate);
    }
    let mut made = rates.into_iter().map(|rate| all_channels(setup, rate, channels).map(|(_, trim_db)| (rate, channels, trim_db)));
    let first = made.next().unwrap_or(err("no rate to try"));
    first.or_else(|e| made.find_map(Result::ok).ok_or(e))
}

/// Whether the setup has a part that works on both ears.
fn for_headphone(setup: &Setup) -> bool {
    setup.stage.is_some() || !setup.headphone.is_empty()
}

/// Whether any output gets something from an input of another number.
fn mixes(setup: &Setup) -> bool {
    let apart = |p: &Pipe| p.from.iter().chain(&p.to).all(|(ch, _)| *ch == p.from[0].0);
    !setup.crossfeed.is_empty() || for_headphone(setup) || !setup.pipes.iter().all(apart)
}

/// The setup for `channels` channels at one rate, and what it takes off the level in dB (0 or less). A setup without a pipe
/// passes every channel straight on, to its `level` and `correct` lines. An output above the first two may stay silent if its
/// input is used elsewhere, as in a mixdown to stereo. A setup that follows the volume is refused: the host
/// tells a process nothing about the volume, and a boost that stays when the volume rises is dangerous.
pub fn all_channels(setup: &Setup, rate: u32, channels: usize) -> Result<(AllChannels, f64)> {
    if !(1..=MOST_CHANNELS).contains(&channels) {
        return err(format!("{channels} channels; 1 to {MOST_CHANNELS} are possible"));
    }
    if !setup.loudness.is_empty() {
        return err("this setup follows the volume, which is not known here");
    }
    let mut setup = setup.clone();
    if setup.pipes.is_empty() {
        setup.pipes = (0..channels).map(Pipe::plain).collect();
    }
    // A mixdown leaves the outputs above the first two silent on purpose: then the input of the same number goes somewhere else.
    let used = |ch: usize| setup.pipes.iter().any(|p| p.from.iter().any(|(c, _)| *c == ch));
    if let Some(ch) = (0..channels).find(|ch| !leads_to(&setup, *ch) && (*ch < 2 || !used(*ch))) {
        return err(format!("nothing leads to out{ch}, so it would be silent"));
    }
    let ears = Ears::new(&setup, rate, channels)?;
    (setup.stage, setup.headphone) = (None, Vec::new());
    let matrix = Matrix::new(&setup, rate, channels, channels, 0.0)?;
    let output = OutputStage::new(&setup, rate, channels)?;
    let trim_db = matrix.headroom().trim_db + output.trim_db() + ears.as_ref().map_or(0.0, |e| e.trim_db());
    Ok((AllChannels { matrix, ears: ears.map(|e| (e, guard(rate, channels))), output }, trim_db))
}

/// The same as one object per channel, for a setup that keeps its channels apart. Any other is refused.
pub fn channels(setup: &Setup, rate: u32, channels: usize) -> Result<(Vec<ChannelStage>, f64)> {
    let (all, trim_db) = all_channels(setup, rate, channels)?;
    if all.ears.is_some() {
        return err("this setup works on both ears together, and here each channel is worked on by itself");
    }
    Ok((all.matrix.split()?.into_iter().zip(all.output.split()).map(|(matrix, output)| ChannelStage { matrix, output }).collect(), trim_db))
}

fn add_linked(registry: &mut Registry, name: &str, setup: Setup, about: About) {
    registry.add_linked_process(name, Arc::new(move |s| Some(Box::new(all_channels(&setup, s.rate_hz, s.channels).ok()?.0) as Box<dyn LinkedProcess>)));
    registry.describe(Kind::Process, name, about);
}

/// The stages, as parts that need no file: `speakers-30`, `speakers-30-room`, `speakers-30-off` to compare them with, and those of [`crate::timed`].
pub fn register_stages(registry: &mut Registry) {
    let parts = [
        ("speakers-30", false, false, "For headphones: each ear hears both channels as from two loudspeakers in front of you. The voice in the middle stays bit for bit, instruments at the sides keep their tone within 3 dB. The price: above 500 Hz the time between the ears gets too short, and bass on one side only is up to 3 dB softer. Has its own limiter."),
        ("speakers-30-room", true, false, "speakers-30 with five soft reflections: the ears differ from moment to moment, as in a room. The price: the voice in the middle changes by up to 0.5 dB at one ear. Has its own limiter."),
        ("speakers-30-off", false, true, "The plain sound, as late as speakers-30 and as loud on usual music, to compare the two. A record with a whole band on one side plays about 2 dB softer than with speakers-30."),
    ];
    for (name, room, headphones_off, text) in parts {
        let setup = Setup { stage: Some((0, 1, StageSpec { room, ..StageSpec::default() })), headphones_off, ..Setup::default() };
        add_linked(registry, name, setup, About::new(name, text, Cost::Low));
    }
    crate::timed::register(registry);
}

/// Reads setup files and puts each into the registry as a process, under the name given with it. The text for the listener
/// tells how much level it takes. A setup that keeps the channels apart becomes a process per channel, which the host can spread
/// over two processor cores; one that mixes them (matrix, middle and side, cross-feed) becomes a linked process.
///
/// The file and all files it names (equalisers, impulse responses, measurements) are read here and once. Every stream is built
/// from that copy: a file that changes or vanishes later has no effect before the next start of the program, when the listener
/// is told the level again.
///
/// A setup for a headphone gets a twin, `<name>-off`: the plain sound, equally loud and equally late, to compare it with.
pub fn register(registry: &mut Registry, setups: &[(&str, &Path)]) -> Result<()> {
    for (name, path) in setups {
        let named = |e: Error| Error(format!("tone setup \"{name}\": {e}"));
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        if !(1..=64).contains(&name.len()) || !name.chars().all(plain) || registry.has(Kind::Process, name) {
            return err(format!("\"{name}\" cannot be the name of a tone setup: it is taken, or not 1 to 64 letters, digits, . _ or -"));
        }
        if let Some(line) = crate::setup::level_kept(path).map_err(named)? {
            line.register(registry, name, &path.file_name().unwrap_or_default().to_string_lossy()).map_err(named)?;
            continue;
        }
        let setup = Setup::read(path).and_then(Setup::with_files).map_err(named)?;
        let (rate, count, trim_db) = preview(&setup).map_err(named)?;
        let level = if trim_db < 0.0 { format!("takes {:.1} dB off so that nothing clips", -trim_db) } else { "keeps the level".into() };
        let linked = mixes(&setup);
        let order = if for_headphone(&setup) {
            " For a headphone; has its own limiter for both ears."
        } else if linked {
            " It mixes the channels: use a limiter for both channels behind it, such as limiter-patient."
        } else {
            ""
        };
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let mut more: String = match count {
            1 => " For 1 channel.".into(),
            2 => String::new(),
            _ => format!(" For {count} channels."),
        };
        let silent: Vec<String> = (0..count).filter(|ch| !setup.pipes.is_empty() && !leads_to(&setup, *ch)).map(|ch| format!("out{ch}")).collect();
        if !silent.is_empty() {
            more += &format!(" Silent: {}.", silent.join(", "));
        }
        if setup.testtone.is_some() {
            more += " Plays pink noise instead of the music, and the volume control does not turn it down.";
        }
        let about = About::new(name, &format!("Your own setup from {file}; {level} at {rate} Hz.{more}{order}"), Cost::Low);
        // Not with a test tone: a partner "to compare" would play noise that the volume control does not turn down.
        if for_headphone(&setup) && setup.testtone.is_none() {
            let twin = format!("{name}-off");
            if registry.has(Kind::Process, &twin) {
                return err(format!("the tone setup \"{name}\" is for a headphone and also makes \"{twin}\", but that name is taken"));
            }
            let about = About::new(&twin, &format!("{name} without its stage and headphone correction, equally loud, to compare the two."), Cost::Low);
            add_linked(registry, &twin, Setup { headphones_off: true, ..setup.clone() }, about);
        }
        if linked {
            add_linked(registry, name, setup, about);
        } else {
            registry.add_process(name, Arc::new(move |s| Some(channels(&setup, s.rate_hz, s.channels).ok()?.0.into_iter().map(|c| Box::new(c) as Box<dyn Process>).collect())));
            registry.describe(Kind::Process, name, about);
        }
    }
    Ok(())
}
