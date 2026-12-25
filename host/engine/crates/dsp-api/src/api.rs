// SPDX-License-Identifier: MIT
//! Shared types of the engine. Any filter + any transform length + any quantiser or modulator.

/// Phase of a filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase { Linear, Intermediate, Minimum }

/// A finished FIR design for the conversion source rate * up / down.
/// `taps` runs at source rate * up. Full-scale DC in gives full-scale DC out: the taps sum to `up`.
#[derive(Clone, Debug)]
pub struct Fir { pub name: &'static str, pub up: u32, pub down: u32, pub taps: Vec<f64>, pub centre: f64, pub phase: Phase }

/// Something that designs FIRs for a rate pair. Returns None when it does not offer that pair.
pub trait FirDesign { fn name(&self) -> &'static str; fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir>; }

/// One channel of a rate converter, FIR or not. Output is appended; how much comes out per call may vary, the total may not.
pub trait Resampler: Send {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>);   // must not allocate if `output` has room for `max_output(input.len())`
    fn flush(&mut self, output: &mut Vec<f64>);                    // the tail, at the end of the music
    fn reset(&mut self);
    fn max_output(&self, input_len: usize) -> usize;
    fn delay(&self) -> f64;                                        // in output samples
}

/// One channel of any same-rate process: volume, equaliser, limiter, clean-up filter. `delay`: how late the music comes out. `holds`: for how
/// long a sample can still come out, which is longer where a part sends one channel, or an echo, later on purpose. A volume guard waits for that.
pub trait Process: Send { fn process(&mut self, block: &mut [f64]); fn reset(&mut self); fn delay(&self) -> usize { 0 } fn holds(&self) -> usize { self.delay() } }

/// A same-rate process that must see all channels at once, like a limiter with one gain for both. `process` gets one block per
/// channel, all of one length, in the same order every time. It runs behind every [`Process`], on one thread.
pub trait LinkedProcess: Send { fn process(&mut self, channels: &mut [&mut [f64]]); fn reset(&mut self); fn delay(&self) -> usize { 0 } fn holds(&self) -> usize { self.delay() } }

/// Where the volume stands. All in dB, 0 being full scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The gain asked for. Minus infinity is silence.
    pub volume_db: f64,
    /// The volume at which music sounds as it was made to. `None`: nothing follows the volume but the gain.
    pub reference_db: Option<f64>,
    /// No sample leaves louder than full scale does at this volume, whatever the signal, or at `volume_db` when that is higher.
    pub ceiling_db: f64,
}

/// How loud samples can be: the highest gain of the volume among them, and the highest that full scale became with all that is added to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loudest {
    pub gain: f64,
    pub most: f64,
}

impl Loudest {
    pub fn or(self, other: Loudest) -> Loudest {
        Loudest { gain: self.gain.max(other.gain), most: self.most.max(other.most) }
    }
}

/// One channel of a volume that changes more than the gain. It stands in the place of the plain gain, so that whatever follows the
/// volume moves with it, sample by sample, and there is nothing to keep in step.
///
/// With x at +-1.0 at most, every sample out is at most the gain of `volume_db`, or of `ceiling_db` if that is higher; on the way between two
/// levels, at most the larger of what the two allow. At and above the reference what comes out is x times the gain and nothing else.
pub trait VolumeStage: Send {
    /// Goes there smoothly, from the next sample on.
    fn set(&mut self, level: Level);
    /// Is there with the next sample: at a start, or where silence plays.
    fn jump(&mut self, level: Level);
    /// Says how loud the block can be, whatever the music, if that never passes +-1.0. On the way between several levels the loudest sample can
    /// be neither the first nor the last.
    fn process(&mut self, block: &mut [f64]) -> Loudest;
    /// Forgets the music. The level stays, and is reached at once.
    fn reset(&mut self);
    /// The same for the next sample.
    fn now(&self) -> Loudest;
    /// At least the loudest of all samples to come, unless another level is set.
    fn coming(&self) -> Loudest;
    /// At rest, and nothing is added: the output is the input times the gain.
    fn is_plain(&self) -> bool;
    /// Seconds after which what is still added of music that has ended cannot be heard.
    fn tail_s(&self) -> f64 { 0.0 }
}

/// One channel of a word-length reducer. Writes whole numbers of `bits` bits, left-justified in i32.
pub trait Quantiser: Send {
    fn process(&mut self, input: &[f64], output: &mut [i32]);
    fn reset(&mut self);
    fn bits(&self) -> u32;
    /// Samples of digital silence after which its words rest at zero, counted from now. A stream that ends sooner would end with a small step. 0 for
    /// all that add nothing to the music but noise.
    fn settle(&self) -> usize { 0 }
    /// It adds a constant to the music, which comes and goes slowly.
    fn lifts(&self) -> bool { false }
}

/// One channel of a DSD modulator. `input` is at the DSD rate; its length is a multiple of 8. `delay`: so many bits come out before
/// the one that belongs to the first sample, a multiple of 32. One that tries several streams of bits needs that to decide.
pub trait Modulator: Send {
    fn process(&mut self, input: &[f64], output: &mut [u8]);
    fn reset(&mut self);
    fn overloads(&self) -> u64;
    fn delay(&self) -> usize { 0 }
    /// Puts a copy of its whole state into `place`, to go back there with [`Modulator::restore`]: from then on the same input gives the same bits again. The
    /// first copy in a place may allocate, later ones must not. `false`: it cannot do that, and a host goes without.
    fn save(&self, _place: &mut Kept) -> bool { false }
    /// `false`, and nothing has changed: this is no state of its kind.
    fn restore(&mut self, _kept: &Kept) -> bool { false }
}

/// A place for one state of a [`Modulator`], empty at first.
#[derive(Default)]
pub struct Kept(Option<Box<dyn std::any::Any + Send>>);

impl Kept {
    /// The state in it, if it is one of this type.
    pub fn get<T: 'static>(&self) -> Option<&T> { self.0.as_ref()?.downcast_ref() }
    /// Puts `state` in: with `copy` over the one that is there, or as a new one.
    pub fn put<T: Clone + Send + 'static>(&mut self, state: &T, copy: impl FnOnce(&mut T, &T)) -> bool {
        match self.0.as_mut().and_then(|k| k.downcast_mut::<T>()) {
            Some(kept) => copy(kept, state),
            None => self.0 = Some(Box::new(state.clone())),
        }
        true
    }
}
