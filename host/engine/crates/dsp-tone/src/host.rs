// SPDX-License-Identifier: MIT
//! A setup as a part of the host's chain: one process per channel, or one for all when it mixes them.

use crate::matrix::Matrix;
use crate::output::OutputStage;
use crate::setup::{MOST_CHANNELS, Pipe, Setup};
use crate::{Error, Result, err};
use dsp_api::{About, Cost, Kind, LinkedProcess, Process, Registry};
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
}

/// All channels of a setup that mixes them: the matrix with its cross-feed, then level, distance and correction.
pub struct AllChannels {
    matrix: Matrix,
    output: OutputStage,
}

impl LinkedProcess for AllChannels {
    fn process(&mut self, channels: &mut [&mut [f64]]) {
        self.matrix.process_in_place(channels);
        self.output.process(channels);
    }
    fn reset(&mut self) {
        self.matrix.reset();
        self.output.reset();
    }
    fn delay(&self) -> usize {
        self.matrix.delay() + self.output.delay()
    }
}

/// Whether any output gets something from an input of another number.
fn mixes(setup: &Setup) -> bool {
    let apart = |p: &Pipe| p.from.iter().chain(&p.to).all(|(ch, _)| *ch == p.from[0].0);
    !setup.crossfeed.is_empty() || !setup.pipes.iter().all(apart)
}

/// The setup for `channels` channels at one rate, and what it takes off the level in dB (0 or less). A setup without a pipe
/// passes every channel straight on, to its `level` and `correct` lines. One that follows the volume is refused: the host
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
    if let Some(ch) = (0..channels).find(|ch| !setup.pipes.iter().any(|p| p.to.iter().any(|(c, _)| c == ch))) {
        return err(format!("nothing leads to out{ch}, so it would be silent"));
    }
    let matrix = Matrix::new(&setup, rate, channels, channels, 0.0)?;
    let output = OutputStage::new(&setup, rate, channels)?;
    let trim_db = matrix.headroom().trim_db + output.trim_db();
    Ok((AllChannels { matrix, output }, trim_db))
}

/// The same as one object per channel, for a setup that keeps its channels apart. Any other is refused.
pub fn channels(setup: &Setup, rate: u32, channels: usize) -> Result<(Vec<ChannelStage>, f64)> {
    let (all, trim_db) = all_channels(setup, rate, channels)?;
    Ok((all.matrix.split()?.into_iter().zip(all.output.split()).map(|(matrix, output)| ChannelStage { matrix, output }).collect(), trim_db))
}

/// Reads setup files and puts each into the registry as a process, under the name given with it. The text for the listener
/// tells how much level it takes. A setup that keeps the channels apart becomes a process per channel, which the host can spread
/// over two processor cores; one that mixes them (matrix, middle and side, cross-feed) becomes a linked process.
///
/// The file and all files it names (equalisers, impulse responses, measurements) are read here and once. Every stream is built
/// from that copy: a file that changes or vanishes later has no effect before the next start of the program, when the listener
/// is told the level again.
pub fn register(registry: &mut Registry, setups: &[(&str, &Path)]) -> Result<()> {
    for (name, path) in setups {
        let named = |e: Error| Error(format!("tone setup \"{name}\": {e}"));
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        if !(1..=64).contains(&name.len()) || !name.chars().all(plain) || registry.has(Kind::Process, name) {
            return err(format!("\"{name}\" cannot be the name of a tone setup: it is taken, or not 1 to 64 letters, digits, . _ or -"));
        }
        let setup = Setup::read(path).and_then(Setup::with_files).map_err(named)?;
        let (_, trim_db) = all_channels(&setup, 44_100, 2).map_err(named)?;
        let level = if trim_db < 0.0 { format!("takes {:.1} dB off so that nothing clips", -trim_db) } else { "keeps the level".into() };
        let linked = mixes(&setup);
        let order = if linked { " It mixes the channels: use a limiter for both channels behind it, such as limiter-patient." } else { "" };
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let about = About::new(name, &format!("Your own setup from {file}; {level}.{order}"), Cost::Low);
        if linked {
            registry.add_linked_process(name, Arc::new(move |s| Some(Box::new(all_channels(&setup, s.rate_hz, s.channels).ok()?.0) as Box<dyn LinkedProcess>)));
        } else {
            registry.add_process(name, Arc::new(move |s| Some(channels(&setup, s.rate_hz, s.channels).ok()?.0.into_iter().map(|c| Box::new(c) as Box<dyn Process>).collect())));
        }
        registry.describe(Kind::Process, name, about);
    }
    Ok(())
}
