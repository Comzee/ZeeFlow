# 01: Sampling and reconstruction theory

**What this is and why it matters.** Sampling theory says when a list of numbers determines a continuous waveform,
how to rebuild the waveform, and what each departure from the ideal costs. An upsampling player is a machine that
evaluates, on a 16× finer grid, the one bandlimited waveform that a PCM file defines; everything it does well or badly
is a statement in this theory: how long its filter must be (a time-frequency limit), what lives in the band just below
the source Nyquist (the recording ADC's transition and alias), how errors in samples and clocks propagate, what
happens when anything later in the chain samples at a lower rate (bandpass folding), and what "timing" a sampled
signal can carry. This folder extends the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) (windowed-sinc design, which it does not repeat) with the
theory underneath it, re-derived where possible and computed at audio rates.

## The ten things to know

1. **A PCM file defines exactly one bandlimited waveform**, whatever was recorded (Kotel'nikov's converse, 1933); the
   upsampler's target is a definite set of numbers and its only errors are its filter's and its arithmetic's.
   → [classical-theorem.md](classical-theorem.md) §2, §7
2. **"A time-limited signal is never bandlimited" costs a few dozen dimensions per track**: a 3-minute track at 20 kHz
   has 7.2 M degrees of freedom and only 40-120 in the band/time-limiting transition at -100 to -300 dB (computed).
   → [classical-theorem.md](classical-theorem.md) §5-6
3. **The length of a linear-phase filter is fixed by transition width and depth to within a few percent, whatever the
   design method** (a minimum-phase one can be 20-25 % shorter for the same magnitude; derived here, measured by topic 04): the
   minimax limit δ ≈ e^{-πD/2}/(π√D), D = taps × transition/fs, is a theorem (Fuchs; Shen-Strang 1999;
   Eremenko-Yuditskii 2007, 2011), not a result of this project; Parks-McClellan lands on it within 0.5 dB, a Kaiser
   window with β = πD/2 is a factor 2 (6 dB) above it, i.e. 7 % more taps at 100 dB and 3 % at 200 dB (computed);
   topic 02's measured minimax law agrees within 1 dB for D = 4-18.
   → [time-frequency-limits.md](time-frequency-limits.md) §2-4
4. **A million taps buy a ~9 Hz transition at 200 dB and nothing else**; 4.5k taps already give 200 dB for a
   20-22.05 kHz transition. → [time-frequency-limits.md](time-frequency-limits.md) §4
5. **The band a long filter preserves is a signal/alias mixture**: behind a classic half-band ADC decimator, the
   20-22.05 kHz part of a 44.1k file holds alias 13-16 dB below the true content, behind the asymmetric filters of
   several current chips only 4.5-8 dB (computed, sources falling 0-24 dB/oct; topic 12 finds 9-19 dB over the wider
   19-22.05 kHz); quad-rate ADCs may alias 0.5-0.77 fs by specification. No fixed linear filter separates the two: Wiener
   gains 0.4-1.8 dB over pass-through (computed for five ADC filters; topic 13 proves the per-cell limit against 1/H, for
   uncorrelated, stationary content only: a 1 ms burst of known timing escapes it by up to 19 dB). → [oversampling-and-reconstruction.md](oversampling-and-reconstruction.md) §4,
   [sampling-without-bandlimiting.md](sampling-without-bandlimiting.md) §8
6. **Truncation error falls as e^{-πD/2} for windowed kernels** (13.6 dB per unit D), but only like 1/N for the plain
   sinc even with a guard band (computed: -90 dB with 32k taps; Helms-Thomas 1962: 4M/(π²N(1−r))); their 1962
   "self-truncating" kernel already converged exponentially, with a proven 37 % and a computed 74 % of the optimal
   rate. Aliasing error is bounded by
   (1/π)∫_out|F|, a constant Brown proved cannot be reduced (actual errors 41-60 % of it, computed); no bound by
   out-of-band *energy* exists for deterministic signals.
   → [error-bounds.md](error-bounds.md) §2-3
7. **White jitter costs -20log10(2π f σ); at 705.6k only 1/16 of it lands in band** (12.0 dB gain over 44.1k). At
   the DAC, white edge jitter acts on the steps: 705.6k multibit gains 9-11 dB over 44.1k for 20-10 kHz tones, and a
   1-bit DAC is 30-45 dB more sensitive, worse at higher DSD rates (derived, computed; agrees with topic 08 to 0.2 dB
   after the 44.1k column was corrected). → [error-bounds.md](error-bounds.md) §5, [converter-chain.md](converter-chain.md) §6
8. **Timing resolution is not the sample period**: the Cramér-Rao bound 1/(2π f_rms √SNR) is unchanged by sampling
   [lipshitz-vanderkooy2004 for the principle]; it assumes proper dither. 44.1k/16-bit times a full-scale transient to
   ~200 ps and 24-bit to ~1 ps (computed, and met by an estimator).
   Separating two events closer than ~2/W is a different, bandwidth-limited problem, unless the signal is *known* to be
   two clicks: then at 16 bits and −20 dBFS their spacing is known to 10 % down to 0.8 µs in principle and 1.4 µs
   for the usual algorithm, their separate levels only above ~4 µs (computed).
   → [beyond-bandlimited.md](beyond-bandlimited.md) §4-5, [finite-rate-of-innovation.md](finite-rate-of-innovation.md) §6-7
9. **Bandpass sampling is how ultrasonic energy comes back**: rates `2fH/n ≤ fs ≤ 2fL/(n-1)`; every decimation,
   subband split (an 88.2k file is two 44.1k bands) and downstream sampler folds zones, with ~10log10(n) noise
   penalty unless filtered. → [bandpass-sampling.md](bandpass-sampling.md) §1, §5-7
10. **Generalised sampling gives exact tools for non-ideal converters**: Unser-Aldroubi consistent correction (the
    inverse-sinc as a theorem), Papoulis' expansion for interleaved converters (rms noise gain 1/sin(πu/2) for instants
    u Nyquist intervals apart), and the limits of redundancy (1/R for random noise; 1/R² only for undithered
    quantisation, provably not for TPDF-dithered audio, where averaging is within 1.8 dB of the best estimator; one-bit
    ΣΔ reaches λ^{−k}, exponentially worse per bit than PCM near Nyquist, Daubechies-DeVore). Stable recovery needs
    Nyquist *density* (Landau 1967); uniqueness alone needs almost none. For signals that are not bandlimited, minimax
    and Wiener reconstruction are the same filter (Eldar-Michaeli 2009).
    → [generalised-sampling.md](generalised-sampling.md) §2, §6-7, [sampling-without-bandlimiting.md](sampling-without-bandlimiting.md)

*This topic was checked a second time: what was wrong, what was added and what stays unsettled is in
[examination.md](examination.md).*

## Settled / contested / open

**Settled:** the WKS theorem, converse and Parseval; 2WT + O(log) degrees of freedom; the truncation rates and the
e^{-πD/2} law; the minimax time-frequency limit for equal ripple (exponent and constant, any band edge); the L¹ aliasing bound; bandpass
zones and the 10 log n noise penalty (measured by Vaughan et al. 1991); Kadec 1/4, Landau density, Papoulis'
expansion, consistent, minimax and Wiener reconstruction from non-ideal samples; FRI recovery and its noise bounds; the timing CRB; Slepian's 1 − λ₀ ~ 4√(πc)e^{−2c} (checked to 3 % at c = 14).

**Contested:** whether to reproduce the 20-22.05 kHz signal/alias mixture (long Nyquist filters) or remove it
(sub-Nyquist, apodizing) — theory characterises the mixture, audibility is unresolved; guard-band formulas of
bandpass sampling (Kwan 2024 vs Vaughan et al. 1991); how much the white-jitter penalty of 1-bit outputs survives with
real, correlated clock phase noise; how stable modulo ("unlimited") sampling is without an energy prior (2026).

**Open:** what decimators/SRCs made real catalogues (so what the top band usually holds); an unequal-ripple
minimax law with its constant; a reconstruction criterion aimed at the acoustic signal rather than the file's function.

## What this means for our chain (ranked)

1. **Treat the transition band as the design variable**, not the tap count: choose length from (transition, depth)
   with the minimax/Kaiser law, Kaiser β = πD/2; stop spending effort on windows (3 % left at 200 dB).
2. **Offer the choice that theory cannot make**: a Nyquist filter that evaluates the file's function, and a
   sub-22k/apodizing one that removes the mixed band. In MSE against the acoustic signal the Nyquist filter is
   11-13 dB better over 19-22.05 kHz despite the alias for half-band ADCs, 4.6-8.5 dB for asymmetric ones, and a linear
   Wiener transition adds only 0.4-1.8 dB (computed, sampling-without-bandlimiting §8); the perceptual ranking is topic 05's.
3. **Every rate reduction is a folding event**: decimation, DSD→PCM, analysis taps and any downstream device must
   filter all zones, including our own shaped noise.
4. **Prefer multibit/few-level outputs where the DAC allows** for jitter robustness; quantify per output mode
   (Idea 5).
5. **Fold the consistent correction for the DAC's actual output pulse** into the FIR (inverse-sinc for a ZOH:
   +0.0115 dB at 20 kHz at 705.6k).
6. **Handle stream start/end** with a fade or bandlimited extrapolation instead of hard zero-padding (Idea 4).
7. **Peak checks on the 705.6/768k output need no further oversampling**: its sample peak is the true peak of our
   filter's function within 0.04 dB (BS.1770's own bound at 16×); a 4× BS.1770 meter can read 0.7 dB low.
8. **Reject "timing resolution" arguments for longer filters**; the file's timing information is already fully
   preserved by any passband-accurate filter.

## Deep docs

| File | What is in it | Who should read it |
|---|---|---|
| [classical-theorem.md](classical-theorem.md) | PW/Bernstein spaces, three proofs, converse, edge cases, history table, Slepian's resolution of time- vs band-limiting, computed degrees of freedom | anyone who needs to state or defend what the theorem guarantees |
| [error-bounds.md](error-bounds.md) | truncation (plain, guard band, windowed; computed table), aliasing bound derived, amplitude errors (random, Lebesgue), jitter laws (computed), Kadec conditioning | filter and DAC-path engineers; reviewers of accuracy claims |
| [time-frequency-limits.md](time-frequency-limits.md) | the minimax limit derived and its published theorems, Kaiser/DPSS/PM checks, taps per transition and depth at 705.6k, ringing as the same trade | whoever sets filter lengths and evaluates "million-tap" claims |
| [oversampling-and-reconstruction.md](oversampling-and-reconstruction.md) | upsampling as projection, Nyquist vs sub-Nyquist, what can and cannot be recovered, ADC transition and alias (computed), true peak, information in a 44.1k file | product decisions on filter options; anyone arguing about "the original waveform" |
| [bandpass-sampling.md](bandpass-sampling.md) | theorem derived, Kotel'nikov's 1933 quadrature version, zones (computed), noise/jitter/tolerance penalties, decimation and subband splitting, MQA principle, where ultrasonics fold | designers of decimation, DSD/PCM conversion, output formats |
| [generalised-sampling.md](generalised-sampling.md) | Papoulis GSE with conditioning derived, derivative and nonuniform sampling (computed bunching), splines, consistent/oblique projection, frames and redundancy | DAC correction, interleaved converters, research ideas |
| [converter-chain.md](converter-chain.md) | apertures, ZOH, the composite reconstruction kernel, consistent DAC correction, DAC jitter model multibit vs 1-bit (computed) | output-format and DAC-path decisions |
| [beyond-bandlimited.md](beyond-bandlimited.md) | FRI, compressive sampling, declipping as consistent inverse problem, modulo ("unlimited") sampling, timing CRB derived and computed and set against the published heuristics, super-resolution limits (SRF^{2k−1}) | anyone facing "timing" or "restoration" claims; repair features |
| [finite-rate-of-innovation.md](finite-rate-of-innovation.md) | FRI in full: definition and its trap, annihilating filter, noise algorithms and threshold, bounds, closed forms for two close clicks, a computed CD-file case | anyone claiming or testing "beyond Nyquist"; click repair, delay estimation |
| [sampling-without-bandlimiting.md](sampling-without-bandlimiting.md) | reconstruction of non-bandlimited signals from a non-ideal ADC: subspace, consistent, minimax, regret and Wiener filters, applied to six decimator models with sensitivity to the source | whoever decides what the 20-22.05 kHz band should contain |
| [examination.md](examination.md) | the second check: errors found and corrected, gaps filled, agreement with topic 13, what is unsettled | reviewers |
| [research-front.md](research-front.md) | settled/contested/open in detail; seven ideas with test plans (one computed and negative); questions for topics 04/05/07/08/12/13 | planning the next experiments |
| [sources.md](sources.md), [still to read](../still-to-read.md) | every source with read level and the tool that reached it; the originals not read yet, none needed for a number | checking any claim |
| `scripts/` (+ `scripts/out/`) | tbw_rate, minimax_bound_check, tf_limit_table, errors, alias_bound, adc_band_edge, wiener_transition, bandpass, dof_plunge, kadec_gram, timing_resolution, dac_jitter, slepian_lambda0; for the second check: exam_minimax, exam_truncation, exam_noise_gain, exam_dither_info, exam_adc_sensitivity, exam_fri | reproducing every "computed here" number (run with `python3`; outputs saved) |

Neighbours: filter design `../02-fir-design-long-filters/`; multirate structures `../03-multirate-structures-and-src-code/`;
phase and apodizing `../04-phase-time-domain-apodizing/`; audibility `../05-psychoacoustics-audibility/`; delta-sigma
`../07-delta-sigma-dsd/`; DAC hardware `../08-dac-architecture/`; ADC/decimation/MQA `../12-decimation-adc-src-quality-mqa/`;
optimal (H∞, sampled-data) reconstruction `../13-frontier-optimal-reconstruction/`.
