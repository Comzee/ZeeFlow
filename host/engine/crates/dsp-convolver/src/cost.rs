// SPDX-License-Identifier: MIT
//! The chooser: estimates the time per output sample of every way to run a filter, takes the least.
//!
//! The estimate uses fixed numbers measured once, not a stopwatch at start, so that the same
//! conversion always runs the same way and gives the same bits.

use crate::direct::tile_size;
use crate::plan::{Options, Ratio, Run};
pub use crate::transform::Shape;

/// A way to run one stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    /// One dot product per output.
    Rows,
    /// Whole-number upsampling, 8 or 16 outputs side by side.
    Tiles,
    /// Overlap-save in the frequency domain.
    Blocks(Shape),
}

/// Nanoseconds on the machine named in docs/dsp/resampling.md "The choices". Only their proportions matter.
// SOURCE: own | design/cost_model.out (fitted by design/cost_model.py to examples/bench.rs)
mod ns {
    pub const ROW: f64 = 1.758;
    pub const MAC: f64 = 0.077;
    pub const MAC_FAR: f64 = 0.222;
    pub const TILE_MAC: f64 = 0.048;
    pub const FFT: f64 = 0.095;
    pub const FFT_FAR: f64 = 0.104;
    pub const BIN: f64 = 0.289;
    pub const BIN_FAR: f64 = 0.690;
    pub const COPY: f64 = 0.717;
}

/// Bytes that count as near the processor.
// SOURCE: own | same fit
const NEAR: f64 = 6.2e6;

/// 0 when the data fits near the processor, towards 1 as it outgrows it. Scales the `_FAR` extras.
fn far(bytes: f64) -> f64 {
    (1.0 - NEAR / bytes).max(0.0)
}

/// One real transform. It moves between three arrays: input, output and scratch.
fn fft(points: usize) -> f64 {
    let n = points as f64;
    n * n.log2() * (ns::FFT + ns::FFT_FAR * far(24.0 * n))
}

/// Expected nanoseconds per output sample.
pub fn estimate(method: Method, taps: usize, ratio: Ratio) -> f64 {
    let Ratio { up, down } = ratio;
    let width = taps.div_ceil(up) as f64;
    let extra = ns::MAC_FAR * far(8.0 * taps as f64);
    match method {
        Method::Rows => ns::ROW + width * (ns::MAC + extra),
        Method::Tiles => width * (ns::TILE_MAC + extra),
        Method::Blocks(shape) => {
            let (fft_in, fft_out) = (shape.fft_in(), shape.fft_in() / down * up);
            let bins = (fft_out / 2 * down * shape.parts) as f64;
            let block = fft(fft_in)
                + fft(fft_out)
                + bins * (ns::BIN + ns::BIN_FAR * far(16.0 * bins))
                + (fft_in + fft_out) as f64 * ns::COPY;
            block / (shape.hop / down * up) as f64
        }
    }
}

/// The filter's spectrum may hold this many numbers (32 MB), or four times the taps if that is more.
// SOURCE: own | docs/dsp/resampling.md "By transform"
const TABLE: usize = 1 << 22;

/// Block sizes worth trying: transforms of 2, 3 or 5 times a power of two, times `down`.
fn shapes(taps: usize, ratio: Ratio, max_block: Option<usize>) -> impl Iterator<Item = Shape> {
    let Ratio { up, down } = ratio;
    let need = taps.div_ceil(up).next_multiple_of(down);
    // a filter that spans this much delays the music by about half as much anyway
    // SOURCE: own | docs/dsp/resampling.md "By transform"
    let max_block = max_block.unwrap_or((need / 4).max(65_536));
    // SOURCE: own | resampling-notes.md "Plan limits". Divide the table limit before multiplying by the phase count.
    let sizes = (0..26).flat_map(|i| [4usize << i, 12 << i, 20 << i]).map(move |k| k * down);
    sizes
        .filter(move |fft_in| *fft_in <= TABLE.max(4 * taps) / up)
        .flat_map(move |fft_in| {
            let half = fft_in / 2;
            let cut = Shape { hop: half, span: half, parts: need.div_ceil(half) };
            let whole = (fft_in > need).then(|| Shape { hop: fft_in - need, span: need, parts: 1 });
            [Some(cut), whole]
        })
        .flatten()
        .filter(move |s| s.hop <= max_block && s.fft_in() * s.parts * up <= TABLE.max(4 * taps))
}

/// Methods this close to the fastest count as equally fast.
// SOURCE: own | design/cost_model.out: what this rule costs is in its last line
const TIE: f64 = 1.1;

/// The fastest way to run this filter that the options allow. Among equally fast ones the shortest
/// block wins: it sounds sooner, holds less memory and leaves more of the cache to other channels.
/// Falls back to `Rows`, which always works.
pub fn choose(taps: usize, ratio: Ratio, options: &Options) -> Method {
    let direct = [Some(Method::Rows), tile_size(ratio).map(|_| Method::Tiles)].into_iter().flatten().filter(|_| options.run != Run::Transform);
    let blocks = shapes(taps, ratio, options.max_block).map(Method::Blocks).filter(|_| options.run != Run::Direct);
    let timed: Vec<(Method, f64)> = direct.chain(blocks).map(|m| (m, estimate(m, taps, ratio))).collect();
    let fastest = timed.iter().map(|&(_, t)| t).fold(f64::MAX, f64::min);
    let wait = |m: Method| if let Method::Blocks(shape) = m { shape.hop } else { 1 };
    let close = timed.into_iter().filter(|&(_, t)| t <= fastest * TIE);
    close.min_by(|a, b| wait(a.0).cmp(&wait(b.0)).then(a.1.total_cmp(&b.1))).map_or(Method::Rows, |(m, _)| m)
}
