# Ranked research agenda: what could beat HQPlayer, Chord's M-Scaler and PGGB, and what cannot

**Summary.**
1. Fifteen candidates judged: the frontier methods this topic researched and the proposals of topics 01-08. Each
   has a prior-art result from fresh searching and a test that decides it.
2. **Real advances (conditional):** a published, measured per-recording band-edge detector and policy (P3), and
   the first controlled blind test of reconstruction choices (P4, an advance in knowledge, not in technique).
   Model-based alias separation (P7) works on clean synthetic tones, breaks in several realistic cases, and has not been tested by ear. The ladder-aware
   shaper (P2) is known and was tested on a real 16-bit ladder in 2017: 12 dB gained at 99 Hz, 3 dB at 999 Hz (Eielsen and Fleming). On a DAC like the Gustard R26 it could give at most about 23 dB, near full scale only (topic 08), so P2 starts with a measurement, not a build.
3. **Known, worth doing because they are cheap:** the library survey that gates everything else (P1), the
   right-sized filter and the DAC-aware droop correction (P5), convex NTF design for reduced word lengths (P6).
4. **No gain, with the reason in §3:** sampled-data H∞ (YY) as a reconstruction filter; adaptive linear (Wiener)
   treatment of the alias band; neural super-resolution of lossless files; MPC/look-ahead for multi-bit PCM; learned
   modulators; FRI/sparse recovery of music.
5. Nothing here beats the incumbents on the 0-20 kHz output of a 44.1 kHz file: every competent long filter is already
   exact there. All remaining room is in 20-22.05 kHz policy, in the DAC-facing quantiser, and in evidence.

## Contents
1. The result table (all candidates)
2. The ranked projects P1-P8
3. What gains nothing, and why
4. What "an advance over HQPlayer / M-Scaler / PGGB" means here

---

## 1. The result table

Classes: **real** = no prior art found for the specific form and a measurable gain is plausible; **known** =
prior art exists (it may still be worth doing); **no gain** = proved or computed not to pay.

| # | candidate | origin | prior art found (fresh searches) | result | where |
|---|---|---|---|---|---|
| 1 | sampled-data H∞ reconstruction (YY filter) | frontier | Yamamoto-Nagahara 1995-2017; Meinsma-Mirkin 2010 (H∞ = L2 without causality limit, free hold); Sanyo chips | **no gain** for faithful playback: with a real ADC in the model it is within 1.2 dB of the filter we have; the published examples have (almost) no ADC filter in the model, so on a CD file they roll off the treble (−3.7 to −5.9 dB at 20 kHz) | `sampled-data-hinf-and-wiener.md` §3-5 |
| 2 | linear Wiener over 20-22.05 kHz, fixed or adaptive (topic 01 Idea 1) | topic 01 | Wiener 1949 | **no gain on stationary content beyond** 10·log10(1 + α) per cell over droop-corrected pass-through, if true and folded content are uncorrelated. Not bounded for transients under about 2 ms (known timing) or steady lines | same §6 |
| 3 | harmonic / line-tracking alias separation, mirrored-FM cue | this topic | non-harmonic alias suppression for nonlinear effects; tracking beyond Nyquist in Doppler radar and ultrasound (Giovannelli et al.); two-rate alias removal (US 5,815,101); blind single-file ADC case not found | **works on clean synthetic tones; fragile** (see §3b there); not tested by ear | `model-based-reconstruction.md` §3 |
| 4 | alias unfolding above Nyquist | this topic | sub-Nyquist estimation in spectral analysis | **known in principle**; what it restores lies at 22-23 kHz, above most hearing | same §4 |
| 5 | neural SR / BWE of lossless files | frontier | Kuleshov 2017 … AudioLBM 2025 | **no gain in fidelity**: invents content, detectably synthetic | `learned-reconstruction-and-super-resolution.md` |
| 6 | neural restoration of lossy sources | frontier | Apollo 2024; YY/Sanyo; SBR | **known**; a separate optional feature | same §3 |
| 7 | right-sized 12,207-tap filter matching a million-tap one below 21 kHz (C1) | topic 02 | PGGB 2026: length "no longer changed" the sound after removing 20-22 kHz (topic 09) | **known in spirit; do it** (1/86 the cost) | topic 02 C1; `optimal-lti-designs-nobody-ships.md` §3 |
| 8 | per-recording band-edge fingerprinting and filter choice | topic 04 | resampling forensics; HQPlayer aclean, PGGB Dynamic Filtering, AuraEngine (rules unpublished) | **real but modest** if a published, measured detector and policy | `adaptive-and-time-varying-reconstruction.md` §5 |
| 9 | transient-adaptive phase switching | topics 04, 09 | Meitner IDAT 1993; AuraEngine | **known**; the artefact is computed: 1-2 notches in 15-21 kHz per fade | same §4 |
| 10 | optimal NTF instead of a fixed shaper | topic 06 | Nagahara-Yamamoto min-max ΔΣ 2012; convex NTF design | **known method**; matters only at reduced word lengths | `frontier-quantisation.md`; topic 06 D1 |
| 11 | ladder-aware shaper with the ladder's measured levels | topics 06, 08 | inside converters: Larson 1988, Cataltepe et al. 1989, Arias/Kiss 2005, Fornasari 2003; **host-side on a real 16-bit ladder with its own measured levels: Eielsen and Fleming 2017** (+12 dB at 99 Hz, +3 dB at 999 Hz); with MPC on an emulated INL: Adhikari et al. 2024 (SINAD 41.5 → 67.0 dB, a 16-bit DAC used as 8-bit); their 2025 follow-up is simulation; an R-2R maker's FPGA auto-calibration claim (forum, unverified) | **known, tested on a real ladder with a small gain at 1 kHz**; at most about 23 dB near full scale on the R26 (topic 08); measure first | `frontier-quantisation.md` §3-4 |
| 12 | moment-shaped placement of multi-level words as one-bit patterns | topic 07 | Craven 1991/1993 (moment matching in the shaping loop, US 5,784,017); Adams master/slave; ISI-shaping DEM | **known family**; a variation at most | `frontier-quantisation.md` §5 |
| 13 | MPC / look-ahead / vector requantisation for PCM | frontier | Goodwin et al. 2003 (audio); Yoneya US 10,892,774 (a Sony headphone, maker's claim); Quevedo-Goodwin 2005; Zamir-Kochman-Erez 2008 | **no useful gain at 24 bits**: ≤ 1.53 dB (derived); 0-0.3 dB at horizons 2-3, 0.7-0.9 dB with a deep search. Published 2.6-9 dB at 3-5 bits is overload near full scale (reproduced) | same §2-3 |
| 14 | controlled test of long against short filters | topic 05 | only informal internet tests (topic 05 sources) | **real advance in evidence** | §2 P4 |
| 15 | DAC-aware design (inverse hold and analog stage) | topics 08, 13 | sampled-data DAC theory | **known; small; do it** | `optimal-lti-designs-nobody-ships.md` §2 |

Also judged and set aside: learned filter design (convex optimum already reached), learned ΔΣ modulators (none for
audio found; design solved by H∞/SDP), FRI and sparse recovery (music does not fit; noise-fragile), consistent
dequantisation (undithered masters only), declipping (changes the master).

## 2. The ranked projects

Ranked by expected value to the chain per unit of work. (P2 keeps its label, but after topic 08's examination it ranks behind P5: only its measurement step is worth doing now.) Each needs nothing but files and CPU unless stated.

### P1. Library survey: is there anything in 20-22.05 kHz to act on? (gates P3 and P7)
- **Hypothesis.** In most 44.1 kHz tracks the 20-22.05 kHz band is empty to the dither floor, or holds only
  noise-like content. Sustained tonal lines there are rare.
- **Method.** Topic 04's Experiment A (long-term spectrum at 10 Hz resolution per track, 19-22.05 kHz), plus a line
  detector: tonal peaks more than 20 dB above the local floor and above −110 dBFS, counted per minute, with their
  frequency-modulation correlation to lower partials (the mirrored-FM cue, `model-based-reconstruction.md` §3).
- **Data/compute.** The local library; minutes per hundred tracks.
- **Advance?** Not by itself. It decides whether P3 and P7 are worth building, and it is the evidence
  HQPlayer's aclean and PGGB's Dynamic Filtering never published.

### P2. Host-side ladder-aware noise shaper (topics 06 E5 + D3, 08): known, small gain at 1 kHz on the one real ladder tested
- **Hypothesis.** A discrete R-2R ladder's errors are static enough at 1 kHz, and stable enough over a listening session, that a
  shaper fed with measured levels removes them from the band (computed: −49.5 → −110.8 dB in band on an 8-bit model
  with 0.3 % weights; topic 08: from −88 to −108 dB down to −127 to −133 dB with weights known to 1 ppm).
- **Expected size on the R26.** About 23 dB at full scale, 5 dB at −20 dBFS, nothing at −60, and zero if the full-scale error is the output stage's
  (topic 08; why this differs from the 8-bit model: `frontier-quantisation.md` §3b).
- **Math.** Horizon-1 MPC with the real alphabet (`frontier-quantisation.md` §3); look-ahead adds nothing.
- **Experiment.** First separate ladder error from output-stage error (topic 08 E1); stop if it is the output stage. Then measure the ladder's major-carry steps, and the same step at several positions (superposition), through its analog output with a loopback ADC, repeat over
  hours and temperatures, then run the shaper against the fitted model and measure harmonics of a 997 Hz tone at −1, −20 and −60 dBFS.
  How to measure it is topic 14.
- **Prior art.** Eielsen and Fleming (2017) ran exactly this loop on a real 16-bit ladder DAC with a full table of its own levels: SINAD 93.9 → 105.8 dBc at 99 Hz, 93.7 → 97.0 at 999 Hz; dynamic error is
  not in the table. Adhikari, van der Rots, Leth, Eielsen (IFAC 2024) showed it with a per-code table for a 16-bit DAC cut to 8 bits, whose INL was *emulated*
  with the spare bits (`frontier-quantisation.md` §4). Our version needs a compact model (a per-code table is
  impossible at 20-24 bits; one weight per bit made −60 dBFS signals 15-21 dB worse on that group's published levels, topic 06), loopback measurement through the audio output, and 705.6 kHz.
- **Advance over the incumbents.** The makers of HQPlayer, M-Scaler and PGGB have not published a shaper that uses the individual DAC's
  measured levels. Topic 06 found that the R-2R "linearity correction" claimed for HQPlayer's shapers is, in a static ladder model, avoidance
  (shorter words with LNS15), not correction.

### P3. A published, measured band-edge detector and policy (conditional on P1)
- **Hypothesis.** Classes of 44.1 kHz files (half-band ADC, SRC brick wall, lossy history, minimum-phase decimator)
  are detectable from the file. For each class one treatment of 20-22.05 kHz (keep, roll off, cut, apodize)
  minimises the error against the master.
- **Math.** Switching among filters that agree below about 20.8 kHz adds no in-band error
  (`adaptive-and-time-varying-reconstruction.md` §2-3).
- **Experiment.** The reference-master pipeline (`evaluation-methodology.md`) with every reduction path, scored per
  class; then the detector's confusion matrix on real files.
- **Advance.** A public, measured version of what three products ship as secret rules.

### P4. The first controlled blind test of reconstruction choices (topic 05)
- **Hypothesis.** At matched level, with the analog stage's ultrasonic intermodulation controlled, long (million-tap)
  against right-sized (C1) against apodizing filters are indistinguishable on music for trained listeners.
- **Method.** Topic 05's protocol; stimuli chosen by P1 to have real content near 20 kHz; C1 nulled against the long filter
  first, so the test isolates only the 21-22.05 kHz difference.
- **Advance.** Evidence that no vendor or forum has (topic 05: no controlled test found; a fresh search found only
  the informal internet tests topic 05 already holds).

### P5. Right-sized filter and DAC-aware droop correction (topic 02 C1; topic 08 D(f))
- Known; cheap; null-test C1 against a million-tap filter on the library, and fold the measured hold-and-analog response into the
  first stage. Advance: the same output as the incumbents' longest filters at 1/86 of the cost and latency.

### P6. Convex NTF design for reduced word lengths (topic 06 D1)
- Known method (min-max/H∞ NTF design; topics 06, 07). It matters only where the word length is cut to a ladder's
  linear range (16-20 bits). Add the image residual as a fixed term of the ultrasonic budget
  (`optimal-lti-designs-nobody-ships.md` §5). Advance: an NTF fitted to the specific DAC's floor instead of a fixed
  shaper.

### P7. Model-based alias separation on real masters (conditional on P1 finding lines)
- **Hypothesis.** On real recordings with sustained partials at 20-24 kHz, a combined separator (fitted partial
  laws + mirrored-FM line tracking + leave-it default) lowers the 20-22.05 kHz error against the master below what any
  linear filter can reach.
- **Experiment.** Masters reduced by a modelled half-band ADC; separator run offline; error against master by band;
  the 0-20 kHz null must be nil.
- **First step.** The robustness cases of `model-based-reconstruction.md` §3b that fail today (weak partials near the noise floor, close lines, glides) must pass on synthetic
  material before real masters are worth the time.
- **Advance.** Possibly new signal processing (no prior art found for blind ADC alias separation from one file, nor for the opposite motion
  of aliases used as a classifier, though the motion itself is textbook knowledge). Its
  audible value is expected to be nil (content at 20-22 kHz, 13-16 dB below already weak true content), so it is a
  publishable curiosity rather than a product feature.

### P8. Moment-shaped one-bit placement (topic 07), only if DSD output is pursued
- Start from Craven's patent US 5,784,017 (read; `frontier-quantisation.md` §5), which matches moments inside the loop, and the ISI-shaping DEM papers. Then measure topic 07's current
  computed figures (`../07-delta-sigma-dsd/word-placement.md`) against a standard high-order one-bit modulator on the
  same analog model. Advance: at most an engineering variation.

## 3. What gains nothing, and why

| idea | why | what would change that |
|---|---|---|
| YY / sampled-data H∞ reconstruction | with a free hold and no delay limit it is the Wiener filter, and with a fixed hold it differs by nothing useful from 4 samples of delay on; with the ADC in the model that is a long low-pass | nothing for lossless files; it remains a valid lossy-restoration tool |
| adaptive linear Wiener transition | per-cell identity: 10·log10(1 + α) for uncorrelated, stationary content | signal models for lines (P7); event-timed estimators for transients (computed upper bound only) |
| neural SR of lossless 44.1 kHz | nothing missing below 20 kHz; output above is invented and detectable | none for fidelity |
| MPC / vector requantisation for 24-bit PCM | ≤ 1.53 dB space-filling ceiling; 0.7-0.9 dB with a deep search; ≥ 20 dB below DAC floors | none |
| learned noise shapers / modulators | design is convex or H∞-solved; no audio result found | a non-convex objective nobody has stated |
| FRI / sparse recovery of music | music is not sparse at the precision that matters; noise-fragile | none |

## 4. What "an advance over HQPlayer / M-Scaler / PGGB" means here

A long filter already reconstructs 0-20 kHz exactly to well below audibility (topics 02, 05). An advance must
therefore be one of:
1. **A measurably better analog result from a specific DAC** (P2, P6, P5's D(f)): the incumbents shape for a generic
   DAC.
2. **A better-founded treatment of 20-22.05 kHz** (P3, P7): the incumbents' adaptive rules are unpublished and
   unmeasured.
3. **The same result at a fraction of the cost and latency** (P5).
4. **Evidence** (P1, P4): the field's claims about length, phase and apodizing rest on vendor statements and
   informal tests.
None of the frontier reconstruction methods (H∞, Bayesian, learned) adds a fifth way.
