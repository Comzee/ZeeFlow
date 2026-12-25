// SPDX-License-Identifier: MIT
//! The volume of one lane: the plain gain, or the stage that takes its place while the listener wants bass and treble to follow the volume.
//!
//! With the choice at `none` the stage is not even asked, and what comes out is what came out before there was one.

use dsp_api::{Level, Loudest, Process, VolumeStage};
use dsp_basic::gain::{self, Gain};

/// How loud a stretch of the stream can be, in dB: the highest gain of the volume, and the highest that full scale became with bass and treble.
/// Without those the two are the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loud {
    pub gain_db: f32,
    pub most_db: f32,
}

impl Loud {
    pub const SILENT: Loud = Loud::plain(f32::NEG_INFINITY);

    pub const fn plain(gain_db: f32) -> Loud {
        Loud { gain_db, most_db: gain_db }
    }
    pub fn or(self, other: Loud) -> Loud {
        Loud { gain_db: self.gain_db.max(other.gain_db), most_db: self.most_db.max(other.most_db) }
    }
}

pub(crate) struct Volume {
    plain: Gain,
    stage: Option<Box<dyn VolumeStage>>,
    /// The stage has the music, until it adds nothing any more and is not wanted.
    staged: bool,
    wanted: bool,
    /// Of the block made last.
    made: Loudest,
}

impl Volume {
    pub fn new(ramp: usize, stage: Option<Box<dyn VolumeStage>>, level: Level) -> Volume {
        let mut v = Volume { plain: Gain::new(1.0, ramp), stage, staged: false, wanted: false, made: Loudest::default() };
        v.set(level, true);
        v
    }

    /// `jump`: nothing plays, so be there at once.
    pub fn set(&mut self, level: Level, jump: bool) {
        let gain = gain::from_db(level.volume_db);
        self.wanted = level.reference_db.is_some();
        match &mut self.stage {
            Some(s) if self.staged || self.wanted => {
                if !self.staged {
                    // It goes on from the gain in force and adds nothing yet, so its filters may begin at rest.
                    s.jump(Level { volume_db: 20.0 * self.plain.now().log10(), reference_db: None, ..level });
                    s.reset();
                    self.staged = true;
                }
                if jump { s.jump(level) } else { s.set(level) }
                self.plain.jump(gain);
            }
            _ if jump => self.plain.jump(gain),
            _ => self.plain.set(gain),
        }
    }

    pub fn process(&mut self, block: &mut [f64]) {
        let before = self.now();
        self.made = before.or(match self.stage.as_mut().filter(|_| self.staged) {
            Some(s) => {
                let made = s.process(block);
                self.staged = self.wanted || !s.is_plain();
                made
            }
            None => {
                self.plain.process(block);
                self.now()
            }
        });
    }

    /// Behind silence: at the level, and no memory of the music.
    pub fn rest(&mut self) {
        self.plain.reset();
        if let Some(s) = &mut self.stage {
            s.reset();
        }
    }

    /// The stage has the music.
    pub fn is_staged(&self) -> bool {
        self.staged
    }
    fn stage(&self) -> Option<&dyn VolumeStage> {
        self.stage.as_deref().filter(|_| self.staged)
    }
    /// How loud the next sample can be.
    pub fn now(&self) -> Loudest {
        self.stage().map_or(Loudest { gain: self.plain.now(), most: self.plain.now() }, |s| s.now())
    }
    /// At least the loudest of all samples to come, unless another level is set.
    pub fn coming(&self) -> Loudest {
        let ends = self.plain.now().max(self.plain.target());
        self.stage().map_or(Loudest { gain: ends, most: ends }, |s| s.coming())
    }
    /// How loud the block made last can be.
    pub fn made(&self) -> Loudest {
        self.made
    }
    /// Samples pass unchanged.
    pub fn is_unity(&self) -> bool {
        self.stage().map_or(self.plain.is_unity(), |s| s.is_plain() && s.now().gain == 1.0)
    }
    /// How long it still adds something to silence.
    pub fn tail_s(&self) -> f64 {
        self.stage().filter(|s| !s.is_plain()).map_or(0.0, |s| s.tail_s())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the choice at `none` every sample is what the plain gain alone makes, through any moves of the volume and of the ceiling; and after the
    /// stage has had the music and given it back.
    #[test]
    fn without_a_reference_it_is_the_plain_gain() {
        let stage = || Some(Box::new(dsp_loudness::Stage::new(44_100)) as Box<dyn VolumeStage>);
        let level = |db: f64, reference_db| Level { volume_db: db, reference_db, ceiling_db: 0.0 };
        let (mut a, mut b) = (Volume::new(882, stage(), level(-20.0, None)), Gain::new(gain::from_db(-20.0), 882));
        let mut n = 1u32;
        let mut play = |a: &mut Volume, b: &mut Gain, same: bool| {
            for _ in 0..200 {
                n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let db = ((n >> 8) % 500) as f64 / -10.0;
                match n >> 28 {
                    0..=2 => (a.set(level(db, None), false), b.set(gain::from_db(db))).1,
                    3 => (a.set(level(db, None), true), b.jump(gain::from_db(db))).1,
                    4 => (a.rest(), b.reset()).1,
                    _ => {}
                }
                let x: Vec<f64> = (0..(n >> 5) % 700).map(|i| (i as f64 * 0.37).sin()).collect();
                let (mut p, mut q) = (x.clone(), x);
                a.process(&mut p);
                b.process(&mut q);
                let now = Loudest { gain: b.now(), most: b.now() };
                assert!(!same || p == q && a.now() == now && a.is_unity() == b.is_unity() && a.tail_s() == 0.0);
            }
        };
        play(&mut a, &mut b, true);
        (a.rest(), b.reset());
        a.set(level(-40.0, Some(0.0)), false);
        assert!(a.is_staged() && a.now().gain == b.now());
        a.process(&mut [0.5; 20_000]);
        assert!(a.tail_s() > 0.0 && a.now().most > 5.0 * a.now().gain);
        a.set(level(-6.0, None), false);
        a.process(&mut [0.5; 20_000]);
        assert!(!a.is_staged() && a.now().gain == gain::from_db(-6.0));
        b.jump(gain::from_db(-6.0));
        play(&mut a, &mut b, true);
    }

    /// The stage takes over from the gain, and gives back to it, without a step.
    #[test]
    fn no_step_when_it_is_switched() {
        let level = |db: f64, reference_db| Level { volume_db: db, reference_db, ceiling_db: 0.0 };
        let mut v = Volume::new(882, Some(Box::new(dsp_loudness::Stage::new(44_100))), level(-30.0, None));
        let mut out = Vec::new();
        let mut i = 0;
        for reference_db in [None, Some(0.0), None, Some(-10.0), Some(0.0), None, None] {
            v.set(level(-30.0, reference_db), false);
            let mut b: Vec<f64> = (0..11_025).map(|k| (std::f64::consts::TAU * 30.0 * (i + k) as f64 / 44_100.0).sin()).collect();
            i += b.len();
            v.process(&mut b);
            out.extend(b);
        }
        // A sine of 30 Hz at 7.1 times 0.0316 moves by 0.00096 from one sample to the next.
        let step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
        assert!(step < 0.0011, "{step}");
    }
}
