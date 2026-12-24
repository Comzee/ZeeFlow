// SPDX-License-Identifier: MIT
//! Choosing a plan by measuring this machine.
//!
//! [`Speed::measure`] times the three things a convolver does: transforms, multiplications of spectra, and plain
//! sums. [`Speed::cost`] adds them up for any plan, and [`choose`] takes the cheapest plan within the limits.

use dsp_api::Fir;
use crate::direct::dot;
use crate::engine::{time_delivery, time_products};
use crate::num::{Cx, Real};
use crate::plan::{branch_taps, Overlap, Plan};
use crate::transform::Transform;
use std::time::Instant;

/// Time per item, in seconds, against size.
// SOURCE: own | docs/dsp/convolver-notes.md "Measuring and choosing"
type Curve = Vec<(usize, f64)>;

/// The time at `size`, on a straight line between its neighbours over the logarithm of the size.
fn at(curve: &Curve, size: usize) -> f64 {
    let after = curve.partition_point(|p| p.0 < size);
    if after == 0 || after == curve.len() {
        return curve[after.min(curve.len() - 1)].1;
    }
    let ((small, s), (large, t)) = (curve[after - 1], curve[after]);
    let part = (size as f64 / small as f64).ln() / (large as f64 / small as f64).ln();
    s + part * (t - s)
}

/// The shortest of several runs of `f`, in seconds. Other work on the machine only ever adds time.
pub(crate) fn time(mut f: impl FnMut()) -> f64 {
    // SOURCE: own | docs/dsp/convolver-notes.md "Measuring and choosing"
    // One run, all runs together, and all runs of something slow last at least this long.
    const RUN: f64 = 0.0005;
    const LEAST: f64 = 0.02;
    const MOST: f64 = 0.1;
    let (mut repeats, mut best, mut runs, mut total) = (1, f64::MAX, 0, 0.0);
    while (runs < 4 || total < LEAST) && total < MOST {
        let start = Instant::now();
        (0..repeats).for_each(|_| f());
        let t = start.elapsed().as_secs_f64();
        if t < RUN {
            repeats *= 2;
            continue;
        }
        best = best.min(t / repeats as f64);
        (runs, total) = (runs + 1, total + t);
    }
    best
}

/// How fast this machine is in one precision.
#[derive(Clone, Debug)]
pub struct Speed {
    /// One transform, forward or inverse, against its length.
    transform: Curve,
    /// One product of four bins when everything is near.
    product: f64,
    /// Starting and storing one sum of such products.
    sum: f64,
    /// Fetching the spectrum of four bins from a store of so many bytes, beyond what `product` includes.
    fetch: Curve,
    /// One tap of a plain sum, against the bytes of all taps.
    tap: Curve,
    /// Bringing one sample to its place, on the way in or out.
    delivery: f64,
}

/// What a plan may cost.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Longest wait for a block to fill, in input samples.
    pub wait: usize,
    /// Most memory for the spectra of the filter, in bytes.
    pub bytes: usize,
}

impl Speed {
    /// Takes about a second with `longest` = 2^22, the longest transform to be considered.
    pub fn measure<T: Real>(longest: usize) -> Self {
        let sizes = |from: u32, to: u32| (from..=to).map(|i| 1usize << i);
        let transform = sizes(5, longest.max(32).ilog2())
            .map(|len| {
                let t = Transform::<T>::new(len);
                let mut d = vec![Cx::default(); len / 8];
                (len, time(|| { t.forward(&mut d); t.inverse(&mut d) }) / 2.0)
            })
            .collect();
        let products: Curve = sizes(14, 26).step_by(2).map(|bytes| (bytes, time_products::<T>(bytes))).collect();
        let product = products.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        // The smallest store holds one partition: there every product is a sum of its own.
        let sum = products[0].1 - product;
        // Each timed product fetches one filter value and a quarter of an input value.
        let fetch = products.iter().map(|&(bytes, t)| (bytes, (t - product).max(0.0) / 1.25)).collect();
        let tap = sizes(9, 25)
            .step_by(4)
            .map(|bytes| {
                let n = bytes / std::mem::size_of::<T>();
                let (a, b) = (vec![T::from_f64(1e-3); n], vec![T::from_f64(1.0); n.min(4096)]);
                let mut sum = T::default();
                let t = time(|| a.chunks_exact(b.len()).for_each(|a| sum = sum + dot(a, &b)));
                std::hint::black_box(sum);
                (bytes, t / n as f64)
            })
            .collect();
        Speed { transform, product, sum, fetch, tap, delivery: time_delivery::<T>() }
    }

    /// Seconds per output sample, on one thread; fails for transforms longer than those measured. An estimate, mostly
    /// within a factor of two: the tables in docs/dsp/convolver-notes.md have it beside the measurement.
    // SOURCE: public | cost model of partitioned convolution (transforms + products per block): Torger and Farina 2001; with branches and measured times: docs/dsp/convolver-notes.md "Measuring and choosing"
    pub fn cost<T: Real>(&self, fir: &Fir, plan: &Plan) -> Result<f64, String> {
        let (up, down) = (fir.up as f64, fir.down as f64);
        let stages = plan.stages(branch_taps(fir))?;
        if stages.is_empty() {
            let taps = fir.taps.len();
            return Ok(taps as f64 / up * at(&self.tap, taps * std::mem::size_of::<T>()) + self.delivery);
        }
        let bytes = plan_bytes::<T>(fir, plan)?;
        let longest = self.transform.last().map_or(0, |t| t.0);
        if stages.iter().any(|s| s.transform > longest) {
            return Err(format!("plan {plan}: transforms beyond {longest} were not measured"));
        }
        let blocks = if let Plan::Even { blocks, .. } = plan { *blocks as f64 } else { 1.0 };
        // Spectra of the filter and of the input share the caches; the input's take `1 / up` of the room.
        let fetch = at(&self.fetch, bytes.saturating_add(bytes / fir.up as usize));
        let per_frame: f64 = stages
            .iter()
            .map(|s| {
                let (cells, partitions) = ((s.transform / 8) as f64, s.partitions as f64);
                let products = up * down * partitions * cells;
                // The filter is fetched once for all blocks of a cycle; the input once for a group of output
                // phases, and blocks that follow each other use nearly the same of it.
                let shared = 1.0 / blocks + (partitions + blocks - 1.0) / (partitions * blocks) / up.min(4.0);
                // Every input phase is read, and with several partitions its spectrum is filed: fetched and written.
                let moves = down * cells * if s.partitions > 1 { 3.0 } else { 1.0 };
                let transforms = (up + down) * at(&self.transform, s.transform);
                (transforms + products * (self.product + shared * fetch) + up * cells * self.sum + moves * fetch) / s.block as f64
            })
            .sum();
        let passes = stages.iter().map(|s| if plan.overlap() == Overlap::Add { s.transform as f64 / s.block as f64 } else { 1.0 }).sum::<f64>();
        Ok(per_frame / up + self.delivery * (passes + down / up))
    }
}

/// Bytes of the filter's spectra under a plan.
pub fn plan_bytes<T: Real>(fir: &Fir, plan: &Plan) -> Result<usize, String> {
    let stages = plan.stages(branch_taps(fir))?;
    // SOURCE: own | convolver-notes.md "Dimensions". Count all phases and partitions without wrapping.
    let branches = fir.up as u128 * fir.down as u128;
    let mut bytes = 0u128;
    for s in stages {
        bytes += branches * s.partitions as u128 * s.transform as u128 * std::mem::size_of::<T>() as u128;
        if bytes > usize::MAX as u128 { return Err("spectrum dimensions overflow".into()); }
    }
    Ok(bytes as usize)
}

/// Every sensible plan within the limits.
// SOURCE: own | docs/dsp/convolver-notes.md "Measuring and choosing"
pub fn candidates<T: Real>(fir: &Fir, limits: &Limits) -> Vec<Plan> {
    let taps = branch_taps(fir);
    if taps == 0 { return Vec::new(); }
    let wait = limits.wait / fir.down as usize;
    let mut plans = vec![Plan::Direct];
    let overlap = Overlap::Save;
    for transform in (6..=24).map(|i| 1usize << i) {
        // Equal halves; a quarter or an eighth new, for fewer products at the same wait; and one partition with
        // all the room it leaves.
        let rest = (transform + 1).saturating_sub(taps) / 4 * 4;
        for block in [transform / 2, transform / 4, transform / 8, rest] {
            for blocks in [1, 2, 4, 8, 16] {
                plans.push(Plan::Even { overlap, transform, block, blocks });
            }
        }
    }
    for block in (4..=16).map(|i| 1 << i) {
        plans.extend([2, 4, 8, 16].map(|growth| Plan::Graded { overlap, block, growth }));
    }
    plans.retain(|p| p.wait() <= wait && plan_bytes::<T>(fir, p).is_ok_and(|b| b <= limits.bytes));
    plans
}

/// The cheapest plan within the limits; of plans that cost nearly the same, the one that waits least.
///
/// The answer depends on the machine and a little on the moment, so keep it (`Plan` prints and parses) if the
/// output must have the same bits next time.
pub fn choose<T: Real>(fir: &Fir, limits: &Limits, speed: &Speed) -> Plan {
    let priced: Vec<(f64, Plan)> = candidates::<T>(fir, limits).into_iter().filter_map(|p| Some((speed.cost::<T>(fir, &p).ok()?, p))).collect();
    let best = priced.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    // SOURCE: own | docs/dsp/convolver-notes.md "Measuring and choosing"
    priced.iter().filter(|p| p.0 <= 1.1 * best).min_by_key(|p| p.1.wait()).map_or(Plan::Direct, |p| p.1)
}
