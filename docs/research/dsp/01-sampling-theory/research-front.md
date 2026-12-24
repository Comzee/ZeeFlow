# Research front, open questions, and ideas an upsampling player could test

**Summary.** The theory of uniform sampling is closed: the theorem, its error bounds and the time-frequency limit on
filter length are settled, and the window method is within a few percent of the minimax optimum. What is open is the
question the classical theory does not ask (the theory of non-ideal acquisition does,
[sampling-without-bandlimiting.md](sampling-without-bandlimiting.md)): what should a player reconstruct when the file is the output of a known
kind of ADC whose transition band holds a mixture of signal and alias? Seven concrete ideas follow, each with what it
would take to test it. One was computed here and is a negative result for stationary content: a fixed linear MSE-optimal (Wiener) transition band
gains only 0.4-1.8 dB over plain pass-through for five modelled ADC filters, while cutting the band costs 5-13 dB in MSE against the acoustic
signal. The most promising remaining ideas are a signal-adaptive transition that keeps long filters only where the
content needs them, a jitter-sensitivity budget per output format, and bandlimited extrapolation at stream edges.

## Contents
1. What is settled, contested and open (the detailed version of the README lists)
2. Ideas with test plans
3. Questions for neighbouring topics

---

## 1. Settled, contested, open

**Settled (a, established theory; with computed checks where marked):**
- WKS in PW, its converse, Parseval; uniform convergence; failure on C₀ ([classical-theorem.md](classical-theorem.md)).
- Degrees of freedom 2WT + O(log WT) (Landau-Pollak, Slepian; computed plunge).
- Truncation: 1/√N without guard band, 1/N with, e^{-πD/2} with a window (KPT 2023; computed).
- The minimax limit δ ≈ e^{-πD/2}/(π√D): exponent for any band edge by Fuchs and Shen-Strang (1999), constant by
  Eremenko-Yuditskii (2007, 2011); PM on it in the computed checks; topic 02's measured law within 1 dB at D = 4-18;
  the Kaiser window exactly a factor 2 above it asymptotically, 2-7 % in length
  ([time-frequency-limits.md](time-frequency-limits.md) §2.1).
- Optimal linear reconstruction from a non-ideal ADC: minimax, regret and Wiener are one formula (Eldar-Michaeli 2009;
  [sampling-without-bandlimiting.md](sampling-without-bandlimiting.md) §4-5).
- Aliasing bound (1/π)∫_out|F| (derived; Brown 1967 Theorem 1, sharp); bandpass zones (BP) (derived, computed);
  noise folding 10 log n (Vaughan et al. 1991, measured).
- Kadec 1/4, Landau density, Papoulis GSE; consistent sampling/oblique projections ([generalised-sampling.md](generalised-sampling.md)).
- Timing precision is SNR- and bandwidth-limited, never sample-period-limited (CRB; computed and Monte Carlo).

**Contested or under-specified:**
- Whether the 20-22.05 kHz band of 44.1k files should be reproduced faithfully (Nyquist, long filters) or removed
  (sub-Nyquist, apodizing): theory says it holds a signal/alias mixture whose proportions depend on the unknown
  ADC/SRC ([oversampling-and-reconstruction.md](oversampling-and-reconstruction.md) §4); audibility is topic 05's and
  unresolved in the literature read for the [engineering page on windowed sincs](../../engineering/windowed-sinc.md).
- Bandpass sampling guard-band formulas: the 1991 standard reference and two textbooks disagree with their own
  specifications [kwan2024]; practice should use tolerance-aware formulas.
- Jitter sensitivity of 1-bit vs multibit outputs: the white-edge model (computed: 30-45 dB in favour of multibit) is
  a bound; the realistic correlated-phase-noise answer depends on clocks and shaped-noise spectra.

**Open:**
- The distribution of ADC decimators and mastering SRC filters in real 44.1k catalogues (half-band ADC-direct vs SRC
  from a high-rate master), and hence what is typically in 20-22.05 kHz.
- An unequal-ripple version of the minimax limit with its constant (how much shorter than Kaiser a relaxed-passband design can
  be at 10⁴-10⁶ taps, with Dunn's echo cost included).
- Modulo ("unlimited") sampling: recoverable at 2πe oversampling with bounded noise (Bhandari et al.), unstable for
  equispaced samples without an energy prior (Romero-Shafkulovska 2026); an audio modulo ADC exists (EUSIPCO 2026).
  Not a playback question, but the cleanest statement that oversampling buys amplitude range
  ([beyond-bandlimited.md](beyond-bandlimited.md) §3).
- Whether any perceptual criterion makes a non-projection reconstruction (one that does not evaluate the file's PW
  function) preferable, and how to state it as an optimisation (topic 13 owns H∞ and sampled-data formulations).

## 2. Ideas with test plans (Idea 1 computed and negative; Ideas 2-7 in order of expected value)

### Idea 1 (computed: negative as a fixed linear filter): MSE-optimal reconstruction of the acoustic signal in the transition band
*Rationale (e).* For an ADC-direct file the samples in 20-22.05 kHz are `H(f)S(f) + H(fs - f)S(fs - f) + noise`
(true content attenuated, plus folded alias). If H (the decimator) and a smooth model of the source spectrum S are
known, the linear MSE-optimal estimate of the *acoustic* content at f is the Wiener gain
`W(f) = |H(f)|² S(f) / (|H(f)|² S(f) + |H(fs - f)|² S(fs - f) + N(f))`, applied after dividing by H(f). It interpolates
between the Nyquist filter (W = 1/H where alias is negligible) and the sub-Nyquist filter (W → 0 where alias
dominates), with a principled transition instead of a design guess. For a half-band H the two weights are
complementary around fs/2, so W ≈ 1/2 at 22.05 kHz for a flat S, falling above.
*First numbers (computed here, `scripts/wiener_transition.py`).* With the PCM1804-class decimator, independent
source components with flat, -12 or -24 dB/octave spectra and a white floor, the MSE against the acoustic target
(the source ideally low-passed at 22.05 kHz), integrated over 19-22.05 kHz and relative to the target's energy there:

| Source slope | pass-through (Nyquist filter) | 1/H corrected | cut above 20 kHz | Wiener |
|---|---|---|---|---|
| flat | -13.0 dB | -11.8 dB | -1.7 dB | -13.5 dB |
| -12 dB/oct | -14.3 | -13.3 | -2.2 | -14.9 |
| -24 dB/oct | -15.7 | -14.9 | -2.7 | -16.4 |

(Over 21-22.05 kHz alone: pass-through -8.4 to -9.2 dB, Wiener -8.8 to -9.9 dB, cut 0.0 dB; the noise floor at -60 or
-90 dB made no difference.) *Sensitivity check: 0.4-1.8 dB over five ADC filters and slopes of 0 to −96
dB/oct, with one 3.4 dB outlier; the 11-13 dB advantage of keeping the band falls to 4.6-8.5 dB for the asymmetric
filters of current chips ([sampling-without-bandlimiting.md](sampling-without-bandlimiting.md) §8). Both conclusions below stand.*
**The linear Wiener transition gains only 0.5-0.7 dB over plain pass-through here**: for a stationary source, alias and
true content at the same frequency are uncorrelated and no linear gain separates them, so the irreducible error is the alias itself.
Two conclusions: (1) as a fixed (time-invariant) linear filter, Idea 1 is not worth building; (2) in MSE terms against the acoustic signal,
*keeping* the transition band (Nyquist filter) is 11-13 dB better than cutting it, even though the band is part alias,
which is a quantitative point for the contested debate (a perceptual criterion may rank them differently; topic 05).
A real gain needs an estimator adapted to the signal, one that exploits structure a stationary spectrum does not describe:
lines (a harmonic series folded about 22.05 kHz becomes inharmonic) or the timing of short transients. It would be tested
on 176.4/192k recordings decimated by a modelled ADC; this is a research project with uncertain payoff.

*Examined further in topic 13* [topic 13 `sampled-data-hinf-and-wiener.md`
§3, §4, §6].

- **H∞ gives nothing else.** With unlimited delay *and* a free analogue output stage the Wiener filter is also the sampled-data
  H∞ optimum. This is a published result [meinsma-mirkin2010 eq. 10, via topic 13]. With a fixed hold the two can differ
  family by family; in the examples topic 13 computed, by at most 0.43 dB. With the ADC decimator in the model the
  optimum beats an ideal 22.05 kHz low-pass by 0.2-1.0 dB in mean square to 24.1 kHz.
- **The per-cell gain is exactly 10·log10(1 + α)** (α = alias-plus-noise to true content in a time-frequency cell), under three
  conditions: true and folded content are uncorrelated and other cells carry no information (a stationary source); the
  baseline is *droop-corrected* pass-through, 1/H; the criterion is mean square. Local knowledge of the *spectra* does not beat it.
  Against plain pass-through there is no such ceiling, because droop correction then counts as gain. For stationary
  Gaussian models no estimator of any kind does better.
- **Where the conditions fail, so does the ceiling.** Correlation 0.9 between true and folded content turns 0.2 dB into 8.8 dB
  at α = −13 dB. A noise burst of *known* position and length gains 19 dB over the droop-corrected baseline at 1 ms, 7.5 dB at
  2 ms and 2.8 dB at 5 ms, with a linear but time-varying estimator. These are upper bounds: whether the timing can be
  estimated from the file well enough is open.
- **Steady lines escape too**: true and folded partials sit at different frequencies, and a harmonic or line-tracking model
  separates them on single synthetic notes with vibrato. It gains 4-6 dB on some two-note cases and nothing on glides, dense
  lines or weak treble in a 16-bit file, where it leaves the file as it was [topic 13 `model-based-reconstruction.md` §3-3b].

### Idea 2: Signal-adaptive transition (long filter only when needed)
*Rationale.* A million taps buy only accuracy for content within ~10 Hz-2 kHz of fs/2 ([time-frequency-limits.md](time-frequency-limits.md)
§4); most music has little energy there, and the long filter's cost is latency and long low-level ringing. A
reconstruction that measures the content near fs/2 per block and cross-fades between a short (e.g. 20-22.05k, 4.5k
taps) and a long filter keeps the long filter's accuracy where it matters.
*Test.* Measure, over a corpus, the fraction of blocks with energy in 21-22.05 kHz above -100/-120 dBFS; then quantify
the cross-fade's own error (a time-varying filter makes its own sidebands: bound it by the difference of the two
filters times the fade's spectrum). Decide only if the error of switching is below the error it avoids.

### Idea 3: Consistent correction of catalogued ADC and SRC responses
*Rationale.* Unser-Aldroubi consistency ([generalised-sampling.md](generalised-sampling.md) §6) gives the exact
digital correction for a known analysis function in its passband (droop, ripple, phase of minimum-phase decimators).
*Test.* Catalogue the published filter specs of common ADC chips and mastering SRCs (topic 12 gathers them); check
whether their passband deviations (±0.005 dB ripple for the PCM1804 class) are large enough to matter; most will not,
which is itself a result. Fingerprinting the decimator from a file's top-octave spectrum is the harder half.

### Idea 4: Bandlimited extrapolation at stream start and end
*Rationale.* Zero-padding makes the file time-limited and the filter rings at the cut
([classical-theorem.md](classical-theorem.md) §5-7). Extrapolating a few ms backwards/forwards with a DPSS-based
bandlimited extrapolation (or simply a short fade) removes a discontinuity the source never had.
*Test.* Render the first 50 ms of tracks that start without silence with both methods; compare the ultrasonic and
pre-echo energy. Cheap; probably small gain; it removes a measurable artefact at no steady-state cost.

### Idea 5: Jitter-sensitivity budget of our own output formats
*Rationale.* (DJ) in [converter-chain.md](converter-chain.md) §6 shows the jitter error scales with E[Δd²] of the
output stream, which our shaper/modulator controls.
*Test.* Compute E[Δd²] and the in-band jitter-noise of LNS15 705.6k output, few-level modulators and DSD outputs from
real program material (a script, no hardware); include a correlated phase-noise model with a published oscillator
spectrum. This turns a qualitative "multibit is more jitter-robust" into numbers per output mode.

### Idea 6: Unequal-ripple minimax designs at large N
*Rationale.* (M) is equal-ripple; relaxing the passband (δp ≫ δs) shortens the filter (the [engineering page on very long filters](../../engineering/very-long-filters.md) estimated up to
30 %), at the cost of passband echoes.
*Test.* A robust Remez (Filip et al.'s barycentric implementation; the [engineering page on very long filters](../../engineering/very-long-filters.md)) at N = 5k-50k, mapping length
against (δp, δs) and computing the echo levels; compare with the time-frequency limit to see how much is left.

### Idea 7: Consistent reconstruction for undithered sources
*Rationale.* Thao-Vetterli's 1/R² applies to deterministic quantisation ([generalised-sampling.md](generalised-sampling.md)
§7); some old masters were truncated without dither.
*Test.* Detect truncation statistically (LSB histograms, absence of dither noise in silences); on synthetic undithered
16-bit signals, compare linear reconstruction with a projection-onto-convex-sets consistent estimate. Expected gain is
small at full band (R ≈ 1.1) and grows only for narrow-band passages; worth a short study before any build.

## 3. Questions for neighbouring topics
- Topic 05: is a signal/alias mixture at 20-22 kHz, or its removal, audible on real music?
- Topics 07/08: real phase-noise spectra of DAC clocks and the correlated-jitter version of (DJ).
- Topic 12: which decimators and SRCs made the catalogue; quad-rate ADC aliasing (0.5-0.77 fs) in real 176.4/192k files.
- Topic 13: an H∞ or perceptually weighted formulation of Idea 1, where the "signal" is the acoustic input, not the file.
