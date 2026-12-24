# The real converter chain as sampling theory: apertures, zero-order hold, DAC reconstruction, DAC jitter

**Summary.** A real ADC is a sampler with an analysis function (aperture, analogue prefilter, modulator, decimator),
and a real DAC is a synthesis device whose output pulse (usually a zero-order hold) and analogue filter form the
reconstruction kernel; Unser's consistent-sampling theory says the digital filter between them should be the inverse
of their cross-correlation on the band, which for a ZOH is the familiar inverse-sinc. ZOH droop is -3.92 dB at fs/2
and falls as fs² (-0.0115 dB at 20 kHz for a 705.6k DAC); sampling apertures of nanoseconds are irrelevant at audio
rates. Clock jitter at a DAC acts on the *steps* of the output: for a multibit stream at 705.6k with 10 ps of white
edge jitter the in-band SNR is about 130 dB for a full-scale 20 kHz tone, while a 1-bit stream with the same jitter
reaches only 97 dB at DSD64 and gets *worse* at higher DSD rates under this model (computed here). Upsampling's value
to the converter is that the digital filter does the reconstruction, so the pulse and analogue filter only need to be
benign.

## Contents
1. The chain in the analysis/synthesis framework
2. Sampling apertures at the ADC
3. The zero-order hold: droop and images
4. DAC reconstruction as a composite kernel; the consistent correction
5. The analogue filter after an upsampler
6. Jitter at the DAC: derivation, multibit vs 1-bit (computed)
7. What this means for our chain
8. Limits and pointers

---

## 1. The chain in the analysis/synthesis framework

```
s(t) --[analysis φ̃: aperture * prefilter * modulator * decimator]--> c[n] (file, fs)
c[n] --[digital: upsampler G, shaper/modulator]--> d[m] (fs_out = L·fs)
d[m] --[synthesis φ: output pulse p(t) at fs_out] --[analogue filter h_a]--> y(t)
```

Unser's framework [unser2000 §III-C; unser-aldroubi1994] treats both ends symmetrically: the measurements are inner
products with shifted analysis functions, the output lies in the span of shifted synthesis functions, and the digital
part should make the whole chain a projection (consistent: re-measuring y with the analysis device gives back c).
Sections 2-5 fill in the blocks; topic 08 owns DAC circuits (`../08-dac-architecture/`), topic 12 the ADC side.

## 2. Sampling apertures at the ADC

A track-and-hold that integrates the input over an aperture of length τ_a has analysis function `box(t/τ_a)/τ_a`, i.e.
a frequency response `sinc(f τ_a)` (in the normalised sinc of this folder). With τ_a = 1 ns, at 20 kHz:
`1 - (π f τ_a)²/6 = 1 - 6.6×10⁻¹⁰`, about -6×10⁻⁹ dB (computed by hand here). Apertures are irrelevant at audio rates;
what matters is the *time* of the aperture (jitter, §6) and, in delta-sigma ADCs, the switched-capacitor charge
transfer at 64-256 fs, whose effective analysis function is set by the modulator's loop and the decimator
(oversampling-and-reconstruction.md §4).

## 3. The zero-order hold

A DAC that holds each value for one period T_out has synthesis pulse `p(t) = box(t/T_out - 1/2)`, response
`P(f) = T_out · sinc(f/fs_out) · e^{-iπ f/fs_out}`: a pure delay of T_out/2 and a magnitude droop
`20 log10|sinc(f/fs_out)|`, -3.92 dB at fs_out/2, nulls at multiples of fs_out (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)). The
droop at 20 kHz is -3.17 dB at 44.1k and -0.0115 dB at 705.6k; it shrinks 4× in dB per doubling of rate because
`sinc(x) ≈ 1 - (πx)²/6` (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)). Images at `k·fs_out ± f` are weighted by the same sinc: the first image
of 20 kHz content at 705.6k sits at 685.6 kHz with ZOH gain -30.7 dB (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)). In B-spline language the
ZOH is the degree-0 spline (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md); [generalised-sampling.md](generalised-sampling.md) §5).

Topic 08 computed the same hold figures (0.0115 dB, −30.7 dB) and adds three points this topic does not cover: a
noise shaper's 200-350 kHz band is not an image and passes the hold almost untouched, so only an analogue filter
removes it; linear settling of the output stage is a filter (fold it into the target response), while slew limiting
is distortion that falls 6 dB per doubling of the rate; and a chip DAC's "filter bypass" still holds each sample at
the input rate before its own modulator, so for a chip DAC the hold in this section is the chip's internal one
[topic 08 README items 1, 3-4]. Topic 08's complex passband target `D(f) = 1/[sinc·H_a·H_τ]` is the consistent
correction of §4 with the analogue filter and settling included.

**Return-to-zero pulses** (`p` of width T_out/2, used in some current-steering designs): response `sinc(f/(2fs_out))`,
less droop and more image energy, and twice the edges per sample, which matters for jitter (§6). (Standard; not from a
read source.)

## 4. DAC reconstruction as a composite kernel; the consistent correction

The analogue output is `y(t) = Σ_m d[m] (p * h_a)(t - m T_out)`. With the upsampler G, the overall reconstruction of
the file c is the kernel `k(t) = Σ_j g[j] (p * h_a)(t - j T_out)` at the input rate: the digital filter, the pulse and
the analogue filter are one interpolator. The ideal is `k = sinc(t/T)`; its spectrum must be T on the passband and 0
at every image. The consistent-sampling correction for a point-sample source and synthesis pulse p is
`q(e^{iω}) = 1 / Σ_k P(ω + 2πk fs_out)` restricted to the band [unser2000 §III-C-D]; on the passband of an upsampled
signal (all content below fs_out/2 by a wide margin) the aliased terms are tiny and q reduces to `1/P(ω)`, the
inverse-sinc of the ZOH. At 705.6k this is a +0.0115 dB lift at 20 kHz folded into the FIR, which the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)
recommends. For a DAC chip that is not a plain ZOH (internal interpolation filter, RZ pulse, finite rise times, or a
semi-digital FIR reconstruction in 1-bit designs) the same formula applies with the *measured* pulse; the oblique
projection bound `‖f - f̃‖ ≤ ‖f - P_orth f‖/cos θ` says how far from optimal a mismatched correction leaves it.

## 5. The analogue filter after an upsampler

After 16× upsampling the analogue filter must pass 20 kHz flat and attenuate the first image band starting at
685.6 kHz: a ratio of about 34 (5.1 octaves). A 2nd-3rd-order filter at 60-100 kHz adds 60-90 dB on top of the ZOH's
-30.7 dB (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)). The time-frequency limit ([time-frequency-limits.md](time-frequency-limits.md)) here
works in the designer's favour: with a 5-octave transition the analogue filter's own ringing and phase are negligible
in the audio band. That is the sampling-theory statement of why oversampling DACs exist: move the sharp transition
into the digital domain, where length is cheap and the phase can be chosen exactly.

## 6. Jitter at the DAC

**Derivation (e).** An NRZ DAC whose m-th edge occurs at `mT_out + τ_m` outputs, relative to the ideal, an error pulse
at each edge of height `Δd_m = d[m] - d[m-1]` and width τ_m, i.e. (for |τ_m| ≪ T_out) an impulse of area `Δd_m τ_m`.
With τ_m independent of the signal and of each other (white edge jitter, rms σ), the error is an impulse train at rate
fs_out with two-sided power spectral density `fs_out · E[Δd²] · σ²`, flat, so the power in the audio band (two-sided
width 2B) is

```
P_jit = 2B · fs_out · E[Δd²] · σ²                                                             (DJ)
```

- **Multibit, smooth oversampled signal:** `Δd ≈ x'(t)/fs_out`, so `P_jit = (2B/fs_out) · E[x'²] · σ²`: the ADC jitter
  law ([error-bounds.md](error-bounds.md) eq. J2) times the in-band share. At a rate that is not oversampled the
  derivative overstates the step: exactly, a full-scale sine at f has `E[Δd²] = 1 − cos(2πf/fs_out)`. A 705.6k
  multibit DAC gains 11.3 dB over a 44.1k one for a 10 kHz tone and 8.9 dB for a 20 kHz tone (up to 12 dB for low
  frequencies) against white jitter.
- **1-bit stream (levels ±1), transition probability p:** `E[Δd²] = 4p`. The steps are full scale whatever the
  signal, so P_jit does not shrink with fs_out; it *grows* in proportion to the edge rate.

Computed here (`scripts/dac_jitter.py`, p = 0.5, 1-bit signal a -6 dB sine, multibit a full-scale sine at 10 or
20 kHz with the exact step power, B = 20 kHz; the 44.1k column was corrected later, see below):

| White edge jitter | PCM 44.1k, 10 / 20 kHz | PCM 705.6k, 10 / 20 kHz | DSD64 | DSD128 | DSD256 | DSD1024 |
|---|---|---|---|---|---|---|
| 100 ps | 105.2 / 101.6 dB | 116.5 / 110.5 dB | 77.4 dB | 74.4 dB | 71.4 dB | 65.4 dB |
| 10 ps | 125.2 / 121.6 | 136.5 / 130.5 | 97.4 | 94.4 | 91.4 | 85.4 |
| 1 ps | 145.2 / 141.6 | 156.5 / 150.5 | 117.4 | 114.4 | 111.4 | 105.4 |

**Reconciled with topic 08.** Topic 08 derived the same law independently ("white-jitter error ∝ fs·E[Δx²]",
multibit 3 dB better per doubling, one-bit 3 dB worse) and checked it by Monte Carlo; its 10 kHz, 100 ps figures,
−105 dB at 44.1k and −116.5 dB at 705.6k, and DSD64 −76 dB, DSD512 −67 dB [topic 08 README item 7], agree with the
table above to 0.2 dB for PCM and 1-1.5 dB for DSD (signal level and transition-rate assumptions). The first
version of this table used the derivative approximation at 44.1k and showed 98.4 dB for 20 kHz, 3.2 dB too pessimistic; the
comparison with topic 08 found it. Topic 08 adds what this model leaves out: close-in phase noise is rate independent.

Readings and caveats: (a) Under *white* edge jitter a 1-bit DAC is 30-45 dB more sensitive than a multibit DAC at the
same clock quality, and higher DSD rates make it worse, not better. (b) Real clock jitter is mostly low-offset phase
noise, correlated from edge to edge; then the in-band error is the stream's high-frequency (shaped-noise) spectrum
convolved with the phase-noise spectrum, and only phase noise at offsets near the shaped-noise band mixes down. The
white model is the pessimistic bound for good clocks and the realistic one for broadband jitter (inference). (c) A
noise-shaped *multibit* stream (our LNS15 output at 705.6k, or a few-level modulator) carries ultrasonic noise in its
steps too; E[Δd²] then includes the shaped noise, so its jitter sensitivity lies between the two rows (inference;
the shaped-noise power is topic 06's number). (d) This is why 1-bit converters use FIR (semi-digital) reconstruction,
which averages many delayed taps and reduces the step size seen by any one edge (topic 08).

## 7. What this means for our chain

1. Fold an exact inverse of the DAC's *actual* output pulse into the FIR passband (consistent correction); for a ZOH at
   705.6k it is +0.0115 dB at 20 kHz, for other pulses it should be measured.
2. Against white jitter, multibit at 705.6k is the most robust format the chain can emit; the 1-bit/DSD outputs need a
   clock 30-45 dB better for the same in-band jitter noise under this model. That is a quantitative argument for
   multibit or few-level outputs when the DAC allows them (the audible consequences are topic 05's).
3. Shaped noise is not free at the DAC: its ultrasonic energy raises jitter sensitivity and intermodulation risk
   ([bandpass-sampling.md](bandpass-sampling.md) §7).

## 8. Limits and pointers
- (DJ) is first order in σ·fs_out and assumes independent edge errors; correlated jitter needs the phase-noise
  convolution model (the [engineering page on clocking](../../engineering/clocking-models.md) has the sinusoidal-jitter spur formula).
- Optimal (H∞, sampled-data) design of the digital part for a given analogue chain is topic 13's
  (`../13-frontier-optimal-reconstruction/`).
