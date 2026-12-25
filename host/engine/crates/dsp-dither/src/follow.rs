// SPDX-License-Identifier: MIT
//! Adaptive error feedback. See docs/dsp/mask-follow.md; the same in 50 digits: design/reference_follow.py.
//! Both filters are monic FIRs. Only the *input* determines their taps.
use crate::dither::{Dither, Tri, Xoshiro};
use crate::requantiser::{clip_crest, round};
use dsp_api::{About, Cost, Group, Kind, Quantiser, Registry};
use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

// Bound both setup memory and the number of generator jumps on a corrupt setup.
const MAX_CHANNELS: usize = 256;
const QUIET: usize = 32;
const MOVING: usize = 16;
const RATES: std::ops::RangeInclusive<u32> = 44_100..=192_000;

/// One channel of `mask-follow`. Same seeding and word alignment as [crate::quantiser].
/// From 44.1 to 192 kHz, 16 to 32 bits, channels 0 to 255. No latency. Separate from [crate::Mode]
/// because there is no single error filter or noise spectrum for this option.
pub fn mask_follow(rate_hz: u32, bits: u32, seed: u64, channel: u32) -> Option<Box<dyn Quantiser>> {
    if !RATES.contains(&rate_hz) || !(16..=32).contains(&bits) || channel as usize >= MAX_CHANNELS {
        return None;
    }
    let plan = Arc::new(Plan::new(rate_hz));
    Some(Voice::boxed(plan, bits, Xoshiro::new(seed, channel)))
}

pub(crate) fn register(registry: &mut Registry) {
    registry.add_quantiser("mask-follow", Arc::new(|s| {
        if !RATES.contains(&s.rate_hz) || !(16..=32).contains(&s.bits) || !(1..=MAX_CHANNELS).contains(&s.channels) {
            return None;
        }
        let plan = Arc::new(Plan::new(s.rate_hz));
        let mut random = Xoshiro::new(1, 0);
        Some((0..s.channels).map(|c| {
            if c != 0 {
                random.jump();
            }
            Voice::boxed(plan.clone(), s.bits, random)
        }).collect())
    }));
    let about = About::new(
        "Follow the masking",
        "For 16 to 20 good bits up to 192 kHz: moves some hiss under the music that hides it, and gains the most with the music that gains least. 2 dB more noise in all than hearing-16, nearly all at the top, and three times the computing.",
        Cost::High,
    ).group(Group::Shaper).measured_ns(22.).offers(|_, rate| RATES.contains(&rate));
    registry.describe(Kind::Quantiser, "mask-follow", about);
}

// SOURCE: public | ISO 389-7:2005 observations already used in design/choices.py,
// with that script's 20 kHz extension. Linear interpolation in Hz here.
fn threshold(hz: f64) -> f64 {
    const POINTS: [(f64, f64); 17] = [
        (20.,78.5), (50.,44.), (100.,26.5), (200.,14.4), (500.,4.4), (1000.,2.4),
        (2000.,-1.3), (3000.,-5.8), (4000.,-5.4), (6000.,4.3), (8000.,12.6),
        (10000.,13.9), (12500.,12.3), (14000.,18.4), (16000.,40.2), (18000.,73.2), (20000.,90.),
    ];
    10f64.powf(interpolate(hz, &POINTS) / 10.)
}

fn interpolate(hz: f64, points: &[(f64, f64)]) -> f64 {
    let i = points.partition_point(|&(f, _)| f < hz).clamp(1, points.len()-1);
    let (a, x) = points[i-1];
    let (b, y) = points[i];
    x + (y-x)*((hz-a)/(b-a)).clamp(0.,1.)
}

// SOURCE: public | Glasberg and Moore, ERB_N, see hearing-limits-and-ultrasound.md
fn erb(hz: f64) -> f64 {
    24.7 * (1. + 0.00437 * hz)
}

// SOURCE: common | Levinson-Durbin. Given the first N+1 cosine moments of
// a positive weight, return the N trailing taps of the optimal monic FIR.
fn predict<const N: usize>(r: &[f64]) -> [f64; N] {
    let mut a = [0.; N];
    let mut residual = r[0];
    for k in 0..N {
        let mut sum = r[k+1];
        for j in 0..k {
            sum += a[j]*r[k-j];
        }
        let reflection = -sum / residual;
        for j in 0..k.div_ceil(2) {
            let back = k-1-j;
            (a[j], a[back]) = (a[j]+reflection*a[back], a[back]+reflection*a[j]);
        }
        a[k] = reflection;
        residual *= 1. - reflection*reflection;
    }
    a
}

// SOURCE: own | docs/dsp/mask-follow.md. Minimise the weighted integral at +11 or +12 dB
// total power. Also enforce a hard rail margin at non-standard rates.
fn quiet(rate: f64) -> [f64; QUIET] {
    const POINTS: usize = 2048;
    let mut r = [0.; QUIET+1];
    for i in 0..POINTS {
        let angle = PI * (i as f64 + 0.5) / POINTS as f64;
        let hz = angle * rate / TAU;
        if hz > 20_000. {
            break;
        }
        // Extra protection at low frequencies where the analysis bins are
        // wider than the ear, and across the uncertain high-frequency knee.
        let guard = interpolate(hz, &[
            (1200., 0.62), (3200., 0.02), (5000., 0.02), (8000., 0.08), (11000., 0.06),
            (14000., 0.024), (15500., 0.017), (17000., 0.00205), (18000., 0.0001), (20000., 0.),
        ]);
        let weight = erb(hz)/400./threshold(hz) + guard + 0.12*((rate-48_000.)/96_000.).clamp(0., 1.);
        for (k, v) in r.iter_mut().enumerate() {
            *v += weight * (k as f64 * angle).cos() / POINTS as f64;
        }
    }
    let budget = 10f64.powf(if rate <= 48000. { 1.2 } else { 1.1 });
    let base = r[0];
    let (mut lo, mut hi) = (0., 1.);
    let mut best = [0.; QUIET];
    for _ in 0..60 {
        let price = (lo + hi)*0.5;
        r[0] = base + price;
        let a = predict(&r);
        if 1. + a.iter().map(|x| x*x).sum::<f64>() <= budget
            && 1. + a.iter().map(|x| x.abs()).sum::<f64>() <= 12. {
            hi = price;
            best = a;
        } else {
            lo = price;
        }
    }
    best
}

struct Band {
    first: usize,
    end: usize,
    scale: f64,
    confidence: f64,
    moments: [f64; MOVING+1],
}

struct Plan {
    taps: [f64; QUIET],
    restore: bool,
    fft: Arc<dyn RealToComplex<f64>>,
    window: Vec<f64>,
    ramp: Vec<f64>,
    bands: Vec<Band>,
}

impl Plan {
    fn new(rate_hz: u32) -> Self {
        let rate = rate_hz as f64;
        let n = if rate_hz <= 48_000 { 256 } else if rate_hz <= 96_000 { 512 } else { 1024 };
        let size = n as f64;
        // SOURCE: common | periodic Blackman analysis, raised cosine interpolation.
        let window: Vec<_> = (0..n).map(|i| {
            let a = TAU * i as f64 / size;
            0.42 - 0.5*a.cos() + 0.08*(2.*a).cos()
        }).collect();
        let ramp = (1..=n/2).map(|i| 0.5 - 0.5*(TAU*i as f64/size).cos()).collect();
        let norm = 4. / (size * window.iter().map(|x| x*x).sum::<f64>());
        let count = (14000.*size/rate) as usize;
        let bands = (1..=count).map(|k| {
            let hz = k as f64 * rate/size;
            let radius = ((erb(hz)*size/(2.*rate)) as usize).max(1);
            // SOURCE: own | normalised cost = 1 minus local credit below
            // 14 kHz and 80% of mean credit above 20 kHz. Integrate the
            // latter analytically and fold it into each column.
            let edge = TAU * 20000. / rate;
            let moments = std::array::from_fn(|j| {
                let a = j as f64;
                let upper = if j == 0 { 1.-edge/PI } else { -(a*edge).sin()/(a*PI) };
                -2./size * (TAU * a * k as f64/size).cos() - 0.8 * upper/count as f64
            });
            let confidence = (erb(hz) / 500.).min(1.).powi(2);
            Band { first: k-radius, end: k+radius+1, scale: norm*2e5/threshold(hz), confidence, moments }
        }).collect();
        Self { taps: quiet(rate), restore: rate_hz >= 176_400, fft: RealFftPlanner::new().plan_fft_forward(n), window, ramp, bands }
    }
}

struct Analysis {
    samples: Vec<f64>,
    input: Vec<f64>,
    bins: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    last: Vec<f64>,
}

impl Analysis {
    fn new(plan: &Plan) -> Self {
        Self {
            samples: plan.fft.make_input_vec(), input: plan.fft.make_input_vec(),
            bins: plan.fft.make_output_vec(), scratch: plan.fft.make_scratch_vec(),
            last: vec![0.; plan.bands.len()],
        }
    }

    fn target(&mut self, plan: &Plan) -> [f64; MOVING] {
        let hop = plan.ramp.len();
        for ((v, x), w) in self.input.iter_mut().zip(&self.samples).zip(&plan.window) {
            *v = x*w;
        }
        self.samples.copy_within(hop.., 0);
        plan.fft.process_with_scratch(&mut self.input, &mut self.bins, &mut self.scratch)
            .expect("buffers made by the plan");
        // Prefix sums of one-sided power, with half weight at DC.
        let mut sum = -0.5*self.bins[0].norm_sqr();
        for b in &mut self.bins {
            sum += b.norm_sqr();
            b.re = sum;
        }
        let mut r = [0.; MOVING+1];
        r[0] = 1.;
        for (band, last) in plan.bands.iter().zip(&mut self.last) {
            let before = if band.first == 0 { 0. } else { self.bins[band.first-1].re };
            let power = self.bins[band.end-1].re - before;
            // 105 dB SPL full-scale sine, 52 dB reserve. Require support in
            // two consecutive frames. A lone onset never needs an early bet.
            let ratio = (power*band.scale - 0.01).max(0.);
            let credit = 0.9*band.confidence*ratio/(1.+ratio);
            let confirmed = credit.min(*last);
            *last = credit;
            for (v, m) in r.iter_mut().zip(band.moments) {
                *v += confirmed*m;
            }
        }
        let mut taps = predict(&r);
        // Strictly minimum phase, even between targets. The extra gain is
        // at most 1.75 at ANY frequency, regardless of the masking estimate.
        let norm = taps.iter().map(|v| v.abs()).sum::<f64>();
        if norm > 0.75 {
            for v in &mut taps {
                *v *= 0.75/norm;
            }
        }
        taps
    }
}

struct Voice {
    plan: Arc<Plan>,
    analysis: Analysis,
    bits: u32,
    start: Xoshiro,
    random: Tri,
    pos: usize,
    carry: i8,
    from: [f64; MOVING],
    to: [f64; MOVING],
    errors: [f64; QUIET],
    shaped: [f64; MOVING],
}

// SOURCE: own | four independent sums allow packed multiplies without fast-math.
#[inline(always)]
fn dot<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    let mut s = [0.; 4];
    for i in 0..N {
        s[i%4] += a[i]*b[i];
    }
    (s[0]+s[2]) + (s[1]+s[3])
}

impl Voice {
    fn boxed(plan: Arc<Plan>, bits: u32, start: Xoshiro) -> Box<dyn Quantiser> {
        Box::new(Self {
            analysis: Analysis::new(&plan), plan, bits, start, random: Tri(start), pos: 0, carry: 0,
            from: [0.; MOVING], to: [0.; MOVING], errors: [0.; QUIET], shaped: [0.; MOVING],
        })
    }
}

impl Quantiser for Voice {
    fn bits(&self) -> u32 { self.bits }

    fn reset(&mut self) {
        self.random = Tri(self.start);
        self.carry = 0;
        self.errors.fill(0.);
        self.shaped.fill(0.);
        self.from.fill(0.);
        self.to.fill(0.);
        self.pos = 0;
        self.analysis.samples.fill(0.);
        self.analysis.last.fill(0.);
    }

    fn process(&mut self, input: &[f64], output: &mut [i32]) {
        let scale = (1u64 << (self.bits-1)) as f64;
        let hop = self.plan.ramp.len();
        for (&sample, out) in input.iter().zip(output) {
            // Mild overs saturate. Drop damaged floats, including both infinities.
            let x = if sample.abs() <= 2. { sample.clamp(-1., 1.) } else { 0. };
            self.analysis.samples[hop+self.pos] = x;
            let t = self.plan.ramp[self.pos];
            let moving = std::array::from_fn(|j| self.from[j] + t*(self.to[j]-self.from[j]));
            // SOURCE: public | same TPDF error-feedback identity as Requantiser.
            // Q first, then G(t), so the exact row at sample t is G(t)*Q.
            let past = dot(&self.errors, &self.plan.taps);
            let v = x*scale + (past + dot(&self.shaped, &moving));
            let word = round(v + self.random.next());
            let error = word-v;
            self.errors.copy_within(..QUIET-1, 1);
            self.shaped.copy_within(..MOVING-1, 1);
            self.errors[0] = error;
            self.shaped[0] = error+past;
            let clipped = clip_crest(word, x * scale, scale, self.plan.restore, &mut self.carry);
            *out = (clipped as i32) << (32 - self.bits);
            self.pos += 1;
            if self.pos == hop {
                self.pos = 0;
                self.from = self.to;
                self.to = self.analysis.target(&self.plan);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gain(taps: &[f64], hz: f64, rate: u32) -> f64 {
        let mut response = Complex::new(1., 0.);
        for (i, v) in taps.iter().enumerate() {
            response += Complex::from_polar(*v, -TAU * hz * (i+1) as f64 / rate as f64);
        }
        response.norm()
    }

    #[test]
    fn curve_tracks_frequency_and_returns_to_quiet() {
        for rate in [44100, 48000, 48001, 64000, 88200, 96000, 96001, 123457, 176400, 192000] {
            let plan = Plan::new(rate);
            assert!(plan.taps.iter().map(|v| v.abs()).sum::<f64>() <= 11.);
            assert!(gain(&plan.taps, 3500., rate) < 0.2);
            let mut analysis = Analysis::new(&plan);
            let hop = plan.ramp.len();
            let mut mask = |hz: f64| {
                let mut target = [0.; MOVING];
                for j in 0..5 {
                    for i in 0..hop {
                        let t = (i + j*hop) as f64 / rate as f64;
                        analysis.samples[hop+i] = 0.5 * (TAU * hz * t).sin();
                    }
                    target = analysis.target(&plan);
                    assert!(target.iter().map(|t| t.abs()).sum::<f64>() <= 0.7500001);
                }
                target
            };
            let low = mask(2300.);
            let high = mask(11000.);
            assert!(gain(&low, 2300., rate) > gain(&high, 2300., rate), "{rate}");
            assert!(gain(&high, 11000., rate) > gain(&low, 11000., rate), "{rate}");
            for _ in 0..2 {
                analysis.samples[hop..].fill(0.);
                analysis.target(&plan);
            }
            assert_eq!(analysis.target(&plan), [0.; MOVING]);
        }
    }
}
