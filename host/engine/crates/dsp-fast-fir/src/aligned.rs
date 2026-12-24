// SPDX-License-Identifier: MIT
//! The convolver as the rest of the engine wants it: chosen by [`Settings`], the filter's delay taken off, lengths exact.

use crate::measure::{Limits, Speed, choose};
use crate::num::{Dd, Real};
use crate::plan::Plan;
use crate::stream::{Converter, FastFir};
use dsp_api::registry::Convolver;
use dsp_api::{About, Cost, Fir, Process, Resampler};
use std::sync::{Arc, OnceLock};

/// How a filter is to be run.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// The plan, or `None` to measure this machine once (about a second, when the first filter is made) and take the
    /// cheapest. A measured choice may differ from day to day, and with it the last bit of the output.
    pub plan: Option<Plan>,
    /// For a measured choice: the longest wait for a block to fill, in input samples.
    pub wait: usize,
    /// For a measured choice: the most memory for the spectra of the filter, in bytes.
    pub bytes: usize,
    /// Double-double: every output sample is the exact sum, correctly rounded, for about five times the load.
    pub exact: bool,
    /// Threads for each channel. More than 1 only for a single channel that is too much for one core.
    pub threads: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { plan: None, wait: 8192, bytes: 1 << 30, exact: false, threads: 1 }
    }
}

/// Two ways to run every filter, by name, for a setting of the host beside its everyday convolver. The load depends on the
/// filter, so no time is given: docs/dsp/convolver.md has them.
pub fn options() -> [(&'static str, Settings, About); 2] {
    [
        (
            "short-wait",
            // SOURCE: own | docs/dsp/convolver.md "The choices": 6 ms at 44.1 kHz
            Settings { wait: 256, ..Settings::default() },
            About::new("Short wait", "Long filters answer within 6 ms, for live sources and films. The same sound, two to five times the load.", Cost::Medium),
        ),
        (
            "exact",
            Settings { exact: true, ..Settings::default() },
            About::new("Exact sums", "Every sample is the true sum, rounded once, instead of one within -313 dB of it. Two to five times the load.", Cost::High),
        ),
    ]
}

/// The longest transform that is timed, and so the longest a measured choice can take. A plan of your own may go to 2^28.
// SOURCE: own | the measuring takes about a second up to here; longer transforms wait for more than half a minute at 44.1 kHz
const LONGEST: usize = 1 << 22;

fn prepare<T: Real>(fir: &Fir, settings: &Settings, speed: &OnceLock<Speed>) -> Option<FastFir<T>> {
    if fir.up == 0 || fir.down == 0 || fir.taps.is_empty() {
        return None;
    }
    let limits = Limits { wait: settings.wait, bytes: settings.bytes };
    let plan = settings.plan.unwrap_or_else(|| choose::<T>(fir, &limits, speed.get_or_init(|| Speed::measure::<T>(LONGEST))));
    FastFir::new(fir, plan, settings.threads).ok()
}

static DOUBLE: OnceLock<Speed> = OnceLock::new();
static EXACT: OnceLock<Speed> = OnceLock::new();

/// Runs filters by `settings`, one resampler per channel. `None` for a filter that is empty or has a tap that is not
/// finite, and for a plan that cannot run it ([`FastFir::new`] says why).
pub fn convolver(settings: Settings) -> Convolver {
    Arc::new(move |fir, channels| {
        if settings.exact { aligned::<Dd<f64>>(fir, channels, &settings, &EXACT) } else { aligned::<f64>(fir, channels, &settings, &DOUBLE) }
    })
}

/// One [`Process`] per channel for a filter at one rate. What a block collects is delay here, and is reported.
pub fn processes(fir: &Fir, channels: usize, settings: &Settings) -> Option<Vec<Box<dyn Process>>> {
    fn make<T: Real>(filter: FastFir<T>, channels: usize) -> Option<Vec<Box<dyn Process>>> {
        (0..channels).map(|_| filter.same_rate().ok().map(|p| Box::new(p) as Box<dyn Process>)).collect()
    }
    if settings.exact { make(prepare::<Dd<f64>>(fir, settings, &EXACT)?, channels) } else { make(prepare::<f64>(fir, settings, &DOUBLE)?, channels) }
}

fn aligned<T: Real>(fir: &Fir, channels: usize, settings: &Settings, speed: &OnceLock<Speed>) -> Option<Vec<Box<dyn Resampler>>> {
    if !(0.0..fir.taps.len() as f64).contains(&fir.centre) || fir.down == 0 {
        return None;
    }
    // Zeros in front of the taps bring the centre onto the output grid; then whole samples are left out.
    let (up, down) = (fir.up as u64, fir.down as u64);
    let lead = (-(fir.centre.round() as i64)).rem_euclid(down as i64) as usize;
    let mut fir = fir.clone();
    fir.taps.splice(0..0, std::iter::repeat_n(0.0, lead));
    fir.centre += lead as f64;
    let filter = prepare::<T>(&fir, settings, speed)?;
    let skip = fir.centre.round() as usize / down as usize;
    let one = || Aligned { late: fir.centre / down as f64 - skip as f64, inner: filter.converter(), up, down, skip, skipped: 0, taken: 0, given: 0 };
    Some((0..channels).map(|_| Box::new(one()) as Box<dyn Resampler>).collect())
}

/// One channel with the filter's delay taken off.
struct Aligned<T: Real> {
    inner: Converter<T>,
    up: u64,
    down: u64,
    /// Outputs before the one that belongs to the first input, and how many of them were dropped so far.
    skip: usize,
    skipped: usize,
    /// What is left of the delay, below one output sample.
    late: f64,
    taken: u64,
    given: u64,
}

impl<T: Real> Aligned<T> {
    fn drop_early(&mut self, output: &mut Vec<f64>, before: usize) {
        let n = (self.skip - self.skipped).min(output.len() - before);
        output.drain(before..before + n);
        self.skipped += n;
        self.given += (output.len() - before) as u64;
    }
}

impl<T: Real> Resampler for Aligned<T> {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let before = output.len();
        self.taken += input.len() as u64;
        self.inner.process(input, output);
        self.drop_early(output, before);
    }

    fn flush(&mut self, output: &mut Vec<f64>) {
        let before = output.len();
        let owed = ((self.taken * self.up).div_ceil(self.down) - self.given) as usize;
        self.inner.flush(output);
        self.drop_early(output, before);
        // The whole convolution can end after the music does, or before it if the filter is shorter than the ratio.
        output.resize(before + owed, 0.0);
        self.reset();
    }

    fn reset(&mut self) {
        self.inner.reset();
        (self.skipped, self.taken, self.given) = (0, 0, 0);
    }

    fn max_output(&self, input_len: usize) -> usize {
        self.inner.max_output(input_len)
    }

    fn delay(&self) -> f64 {
        self.late
    }
}
