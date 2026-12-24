# 06: Quantisation, dither and noise shaping for multi-bit PCM output

**What this is and why it matters.** Every upsampler ends by turning a 64-bit floating-point signal into the integer
word the DAC accepts (24, 20 or 16 bits). That rounding is a deterministic, signal-dependent error; dither turns it into
a benign noise whose mean, power and spectrum do not follow the signal, and a noise shaper moves that noise out of the audio band, which at 8x/16x rates
(352.8-768 kHz) can be done almost for free. This stage decides the player's in-band noise floor, its low-level
linearity, its ultrasonic output, and, with R-2R DACs, which of the DAC's bits are ever used. This folder extends
the [engineering page on dither](../../engineering/dither.md) with the exact theory (derived and computed), HQPlayer's published dithers and shapers with
third-party measurements, the design limits at high rates, and
what a shaper can and cannot do for a real DAC.

## The nine things to know

1. **TPDF of 2 LSB peak-to-peak is the unique minimum-power dither that makes the error's mean and power independent
   of the signal**; it costs 4.77 dB over plain rounding. Gaussian dither is never better for the same linearity:
   one with σ = 1/3 LSB is 1.1 dB quieter than TPDF but leaves a 0.036 LSB mean-error
   residual and 2.8 dB of noise modulation (computed exactly). → [quantisation-and-dither-theory.md](quantisation-and-dither-theory.md) §4-5
2. **Inside any error-feedback shaper, iid TPDF is sufficient** for a total error that is uncorrelated with the signal and has constant power, with
   spectrum dither × |NTF|² (Wannamaker 1997, Cor. 5.3). High-pass dither made from RPDF differences is not: it
   modulates the noise by 0.4-0.7 dB in a one-tap loop (reproduced); high-pass TPDF is fine.
   → [dither-in-noise-shapers-and-multichannel.md](dither-in-noise-shapers-and-multichannel.md) §2-3
3. **Noise can only be moved, never removed** (Gerzon-Craven = Jensen's formula = Bode's sensitivity integral). At
   44.1k an unweighted shaper gains 0.1 dB in band per dB of out-of-band gain; a psychoacoustic one at most the
   spectral flatness of its weighting (−7 dB for ITU-R 468, −25 dB for the hearing threshold); at 705.6k, −48 dB in
   band needs only +2.9 dB out of band. → [noise-shaping-theory-and-limits.md](noise-shaping-theory-and-limits.md) §3-5
4. **Low orders do the job at 16x** (posed as optimisation problems and solved): an order-4 filter reaches −48 dB in band at 705.6k (−202 dBFS at
   24 bits) with 3.5 dB of total noise power; at 10 dB of total noise power, order 7 reaches −110 dB. Above order 5 the
   remaining saving is 0.3 dB. At 24 bits none of this is measurable in band.
   → [optimal-high-rate-shapers.md](optimal-high-rate-shapers.md)
5. **A shaper can be built so that it never overloads**: clamp the input first and keep headroom above the guaranteed peak error 1.5‖h‖₁.
   A loop whose word is clamped can wind up instead: a 10-sample over made binomial loops of order 5 and 8
   diverge in simulation. Reset the state on a clip. → [stability-overload-limit-cycles.md](stability-overload-limit-cycles.md) §1-3
6. **Without dither a shaper can limit-cycle** (a tone 57 dB above the median for the binomial order 15); with TPDF there are no
   idle tones and no noise modulation.
   → [stability-overload-limit-cycles.md](stability-overload-limit-cycles.md) §4-5
7. **At 24 bits no shaper is measurable in band**: flat TPDF at 705.6k is −154 dBFS, 20-40 dB below every DAC
   (best delta-sigma chips −127 to −132, PCM1704 −112); a shaper only adds ultrasonic power. At 20 bits flat TPDF
   (−130) sits at the analogue floor; at 16 bits shaping is what makes the format work.
   → [word-length-and-the-dac.md](word-length-and-the-dac.md) §1, §4
8. **The R-2R "linearity correction" claim is avoidance, not correction**: in a static ladder model, sending 20 shaped
   bits instead of 24 bits + TPDF to a ladder with poor bottom bits is 19 dB cleaner in N+D and 33 dB in harmonics (binomial shaper, order 8) at
   −120 dBFS (matching the developer's measured claim in kind); no ordinary shaper fixes mismatched upper bits. A
   shaper that feeds back the ladder's *measured* levels does, and it is not our idea: published since 1989-2001 and shown on a real 16-bit ladder
   DAC in 2017, where it gained 12 dB at 99 Hz but only 3 dB at 999 Hz. It is unproven on an audio ladder. Unmodelled error (glitch, drift, bit interaction) is not shaped
   at all, and one weight per bit was not enough for that DAC's published levels: it made low-level signals worse (computed in topic 08).
   Measured discrete R-2R DACs reach ~22 bits at 1x (Stereophile).
   → [known-level-shaper.md](known-level-shaper.md), [word-length-and-the-dac.md](word-length-and-the-dac.md) §2-3, [hqplayer-dithers-and-shapers.md](hqplayer-dithers-and-shapers.md) §1, §3
9. **HQPlayer's published recommendations depend on the rate**: NS5 is for 8x and 16x, NS9 especially for 4x with 16-bit DACs, LNS15 for 16x;
   Archimago's 2019 measurements show NS5 and NS9 low in the lower audio band and rising steeply above it.
   → [hqplayer-dithers-and-shapers.md](hqplayer-dithers-and-shapers.md) §1-2

## Settled / contested / open

**Settled:** the quantizing theorems and moment theory of NSD (Widrow, Sripad-Snyder, Lipshitz-Wannamaker-Vanderkooy,
Wannamaker); TPDF optimality; iid TPDF inside any shaper; Craven's integer-shaper equivalence; multichannel (N, n)
matrices; the Gerzon-Craven theorem and its weighted form; LS shapers = linear prediction; the multibit no-overload
bound 1.5‖h‖₁; that discrete dither on a 2^−32 grid is exact to −328 dBFS at 24 bits.

**Contested:** whether 20-bit + shaping measurably beats 24-bit TPDF on real R-2R DACs (developer: yes, by
his own plots: harmonics of a −120 dBFS tone fall at least 16 to 18 dB with 20-bit NS5, noise floor unchanged; Stereophile: the May is linear past 22 bits at 1x; our static model: yes only if the low bits are poor); whether shaped ultrasonic noise costs anything in
real output stages; which 44.1k psychoacoustic shaper is "best" (no public listening data separating SBM, UV22, POW-r,
MBIT+, the SoX/Wannamaker sets; → `../05-psychoacoustics-audibility/`).

**Open:** our DAC's floor, linear word length, bit-weight errors and ultrasonic tolerance; whether that error is static and stable
enough for a known-level shaper, and how much of its gain survives at 1 kHz; the optimal NTF for our DAC and its post-filter.
→ [open-questions-and-experiments.md](open-questions-and-experiments.md)

## What this means for our chain (ranked)

1. **Pick the word length from the DAC, then the shaper.** 24/32-bit delta-sigma DAC: flat TPDF, no shaper. R-2R DAC:
   its linear range (20 by vendor guidance, measured by experiment E1), with a shaper meeting an in-band target 10-15
   dB below the DAC's floor.
2. **Make overload impossible and recoverable**: clamp before the loop, headroom ⌈1.5‖h‖₁⌉ + 1 LSB at 16 bits and up, and reset the loop state on any clipped word, counting such events.
3. **iid TPDF in every loop, independent streams per channel** (jump-ahead or SplitMix64 seeds),
   period ≥ 2^64, plus a fixed-seed mode for bit-exact regression captures. No undithered shaper, no high-pass RPDF
   dither, no "shaped" dither whose taps are unchecked.
4. **Keep LNS15 as it is**, and add a low-gain IIR shaper of order 4 or 5
   ([`optimal-high-rate-shapers.md`](optimal-high-rate-shapers.md) §3);
   compare them on the real chain (E3).
5. **Measure before building more**: E1 (floor and word length, with the developer's −120 dB harmonic test), E2
   (20 + LNS15 vs 24 + TPDF), E4 (ultrasonic tolerance) settle every remaining choice.
6. **Do not build a known-level shaper until E1 and E5 show a static, stable ladder error at 1 kHz.** Topic 08 models the most it could win on our DAC as
   23 dB at full scale, 5 dB at −20 dBFS and nothing at −60, or zero if the error is in the output stage; published hardware kept 3 dB at 1 kHz. Test superposition before fitting weights.
7. **Psychoacoustic 44.1k shapers belong to a 16-bit 1x output.** An 8x/16x chain has room above the audio band and does not need them.

## Deep docs

| File | What is in it | Who should read it |
|---|---|---|
| [quantisation-and-dither-theory.md](quantisation-and-dither-theory.md) | QT I/II, Sripad-Snyder, Schuchman, NSD moment theorems derived, exact table of every common dither (Gaussian, half-size, discrete grid), whiteness, history, one correction to the engineering notes | anyone choosing or defending a dither |
| [noise-shaping-theory-and-limits.md](noise-shaping-theory-and-limits.md) | EF/ΔΣ/integrator-chain structures, Gerzon-Craven proof, bounds per rate, weighted ceiling, LS = linear prediction, 44.1k shaper table | shaper designers; reviewers of "N dB of improvement" claims |
| [high-rate-shaper-design.md](high-rate-shaper-design.md) | design families, a sweep of orders 1-15 under H∞ caps, analogue-output-aware designs, recipe | whoever builds or replaces the output shaper |
| [optimal-high-rate-shapers.md](optimal-high-rate-shapers.md) | three exact optimisation problems for 705.6k, bounds and solutions | anyone who asks which shaper is "the best" |
| [known-level-shaper.md](known-level-shaper.md) | the shaper that knows the ladder: prior art 1989-2025, hardware results, what breaks it, a test on a real converter's published levels, what is left for us | before building anything ladder-specific |
| [stability-overload-limit-cycles.md](stability-overload-limit-cycles.md) | the no-overload bound, simulated overs and recovery guards, idle tones with and without dither, noise modulation check, intersample peaks | the engineer wiring volume, limiter and shaper together |
| [dither-in-noise-shapers-and-multichannel.md](dither-in-noise-shapers-and-multichannel.md) | Wannamaker ch. 5: filtered dither, dither inside shapers, the HP-dither trap (reproduced), Craven's integer shapers, diamond dither and (N, n) matrices, PRNG practice | whoever writes the dither generator |
| [psychoacoustic-shapers.md](psychoacoustic-shapers.md) | LVW, Wannamaker, De Koning-Verhelst, SoX's sets scored, SBM/UV22/POW-r/MBIT+ as published | 16-bit 1x output; history and claims |
| [hqplayer-dithers-and-shapers.md](hqplayer-dithers-and-shapers.md) | manual text, the developer's posts and plots, Archimago's measurements, the R-2R claim | anyone comparing our output with HQPlayer's |
| [word-length-and-the-dac.md](word-length-and-the-dac.md) | floors at 24/20/18/16 bits vs DAC and resistor noise, measured and claimed word lengths (PCM1704, TDA1541A, Holo, Denafrips), the static R-2R ladder model, W and shaper per DAC class | output-profile decisions per DAC |
| [open-questions-and-experiments.md](open-questions-and-experiments.md) | eight open questions ranked, experiments E1-E5 on the real chain, design work D1-D3 | planning the next measurements |
| [sources.md](sources.md), [still to read](../still-to-read.md) | every source with read level; what is not read or measured yet, first of all high-rate shapers on a ladder DAC | checking any claim |
| [examination.md](examination.md) | a second check: what was wrong, what was changed, what stays open | reviewers |
| `scripts/` | `dither_moments_exact`, `ntf_design_sweep`, `lpc_optimal_shapers`, `weighted_shapers_44k`, `hpdither_check`, `optimal_ntf`, `shaper_recipe`, `lv04_test_case` (a published 8-bit shaper as a check of our tools) (`.py` + `.out`) | reproducing the "computed here" numbers of the designs (`python3 <script>`) |

Neighbours: audibility `../05-psychoacoustics-audibility/`; one-bit and DSD modulators `../07-delta-sigma-dsd/`; DAC
hardware `../08-dac-architecture/`; HQPlayer as a whole `../09-hqplayer-and-commercial-upsamplers/`; numerics
`../10-numerics-realtime-implementation/`; levels, headroom, intersample peaks `../11-level-headroom-eq-convolution/`.
