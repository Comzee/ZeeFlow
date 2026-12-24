# Evaluating "better reconstruction": a reference-master pipeline, and why perceptual metrics cannot judge it

**Summary.**
1. "Better" only has a meaning against a truth. The one available truth is a real high-rate master (176.4/192/352.8
   kHz) reduced to 44.1 kHz by a *known* path (a modelled ADC decimator, or a named SRC), then reconstructed by the
   candidate and compared with the master, band by band.
2. Every claim in this topic can be stated in that pipeline's units: error power in 0-20, 20-22.05, 22.05-24.1 kHz and
   above, the 0-20 kHz difference against a reference filter (a null), transient-local error, and run-to-run
   variance. The scripts here (`sd_wiener.py`, `sd_hinf.py`, `alias_separation.py`) are model-based versions of it.
3. Perceptual metrics cannot rank these filters. PEAQ (ITU-R BS.1387) and ViSQOL v3 work at 48 kHz on codec-grade
   impairments; their mappings were trained on coded audio [delgado2022-peaq; chinen2020-visqol]. Differences at −100
   dB, or content above 24 kHz, are outside what they model. Even state-of-the-art SR scores coexist with
   near-perfectly detectable synthetic output [silaev2026].
4. What remains for audibility is the blind listening protocol of topic 05, used only after the objective pipeline
   shows a difference worth testing. Measurements on a real chain are topic 14.
5. Cost: everything except listening runs offline on files, in minutes, inside the memory limits used here.

## Contents
1. The reference-master pipeline
2. Metrics, and the order to report them in
3. What perceptual and learned metrics can and cannot say
4. Test material
5. Checks that catch the usual mistakes

---

## 1. The reference-master pipeline

```
master (176.4 or 192 kHz, 24-bit; better 352.8 kHz)            ← "truth" for 0-24 kHz (and to the master's own ADC limit above)
   │  known reduction path R: modelled half-band ADC decimator │ modelled sharp ADC │ SoX VHQ │ r8brain │ ...
   ▼
44.1 kHz file (dithered to 16 or 24 bits)
   │  candidate reconstruction C: million-tap sinc │ C1 (12,207 taps) │ apodizing │ Wiener │ model-based │ learned SR
   ▼
705.6 kHz output  ──►  compare with the master resampled exactly to 705.6 kHz (long-filter, double precision)
```

Notes:
- **Integer ratios first.** 176.4 kHz masters reduce to 44.1 kHz by 4 and compare with a 705.6 kHz output by 4: no
  fractional resampling in the reference path. 192 kHz masters need one rational step in the reference path; do it
  with a filter at least 40 dB better than any candidate.
- **The master is not truth everywhere.** Its own ADC filtered it (topic 12). Above about 0.45 of its rate the
  "truth" is the master's ADC, so compare only up to there.
- **Alignment.** Delay is known exactly for linear-phase candidates; otherwise estimate it by cross-correlation on
  0-10 kHz with sub-sample refinement, and gain by least squares. Report the alignment applied.
- **Requantisation is part of the candidate.** Compare both before the final shaper (to judge the filter) and after
  it (to judge the chain).

## 2. Metrics, and the order to report them in

1. **The null below 20 kHz**: error power of C's output against a reference reconstruction (a million-tap sinc, or the
   ideal), 0-20 kHz. Below about −140 dBFS it is "the same filter" (topic 02 thing 6, topic 05 thing 7).
2. **Band errors against the master**: 0-20, 20-21, 21-22.05, 22.05-24.1 kHz, and above 24.1 kHz, split into signal
   error, alias and noise where the model allows it (the tables in `sampled-data-hinf-and-wiener.md` §4 are this metric
   on model spectra).
3. **Transient-local error**: the same band errors in ±5 ms windows around detected onsets, and the pre-onset error
   energy (what pre-ringing arguments are about).
4. **Ultrasonic budget**: total output power above 24 kHz (images plus shaped noise), which drives a NOS ladder's
   analog stage (topic 08).
5. **Determinism**: the bit-exact repeatability of the output across runs and machines (learned and adaptive methods
   can fail this).

## 3. What perceptual and learned metrics can and cannot say

| metric | built for | limit for this chain | source |
|---|---|---|---|
| PEAQ (ITU-R BS.1387) | perceptual codecs; 48 kHz input per the standard (secondary); ODG from model output variables via a trained network | disturbance-loudness model still competitive, cognitive model and MOV mapping need retraining; reports of failure on bandwidth extension and parametric coding | [delgado2022-peaq] (a/b) |
| ViSQOL v3 (ViSQOLAudio) | 48 kHz speech and audio, gammatone patches, NSIM mapped to MOS by SVR | trained on codec sets of 24 kbps and up; spurious "bandwidth bumps"; bands to 24 kHz only | [chinen2020-visqol] (b) |
| LSD, SI-SDR, mel distances | super-resolution papers | LSD ignores phase; SI-SDR penalises plausible but different highs; neither weights audibility | [yang2026-survey] §4 |
| embedding classifiers | real against SR audio | can detect synthetic content that metrics score as excellent; not an audibility measure | [silaev2026] |
| PEMO-Q | dequantisation and declipping papers | codec-grade impairments | [kovanda2025-phadq] |

Conclusion (f): for reconstruction filters whose differences lie at −100 dB or above 20 kHz, these metrics saturate
at "transparent" and cannot rank. Use them only for lossy-restoration features (`learned-reconstruction-and-
super-resolution.md` §3), where impairments are codec-grade.

## 4. Test material

- **Hi-res masters with real top-octave content**: orchestral percussion, harpsichord, brass and cymbals recorded
  at 176.4/192 kHz or DXD. Which commercial releases are true high-rate captures is itself a question (topic 12's
  fake hi-res detection).
- **The library survey** (topic 04 Experiment A): the long-term spectrum of each 44.1 kHz track at 19-22.05 kHz, plus
  a line detector (tonal peaks above −110 dBFS in 20-22.05 kHz per minute). This decides whether the model-based and
  adaptive ideas have anything to act on.
- **Synthetic ground truth** for mechanism tests only (as in `scripts/alias_separation.py`), never reported as a
  result about music.

## 5. Checks that catch the usual mistakes

These are the mistakes made and caught in this topic's own scripts:
- **Gain normalisation of polyphase filters** (a ×M scale left in `sd_wiener.py`'s first run gave a spurious
  +3.5 dBFS error).
- **Mislabelled norms** (a per-frequency H2 density labelled "H∞").
- **Conjugate frequency families mixed** in alias-family code (`sd_hinf.py`'s first run: a spurious 0 dB at 10 Hz).
- **Look-ahead that undoes the dither** (`mpc_ladder.py`'s first run: a 5 dB "gain" equal to dithered against
  undithered): always compare with the undithered baseline.
- **A model that assumes what it should estimate** (the harmonic model's f0 search assumed B = 0 and gave no gain on
  an inharmonic tone until B was fitted).
- **Approximate phase formulas** (a cross-fade comb first estimated as f·Δτ instead of the integral of Δτ: 4-10
  notches claimed, 1-2 computed).

Found in the second check of the topic ([`examination.md`](examination.md)):
- **A test that cannot show the effect** (look-ahead tried on an NTF with integer coefficients, where the gain is zero by construction).
- **An identity checked against itself**: agreement to 10⁻¹⁵ between a formula and the same algebra in code tests the code, not the claim.
- **A response error reported as lost accuracy**: a treble roll-off turned into dBFS of error and compared with a noise floor. Report response, noise and distortion separately.
- **A simulation that removes the difficulty**: partials that kept a constant ADC gain while their frequency moved along the filter's edge, and a "blind" tracker handed the nominal pitch.
- **A paper cited from its abstract and table**: "a DAC's INL" was an INL emulated by the authors. Read the experiment section.
