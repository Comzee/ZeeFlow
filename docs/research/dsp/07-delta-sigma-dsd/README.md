# 07 · Delta-sigma modulation and DSD

A DSD stream is the output of a 1-bit delta-sigma modulator: a quantiser with two levels inside a feedback loop
that pushes its huge error out of the audio band. The noise transfer function (NTF) decides where the noise goes.
Its peak gain `H∞` decides how large a signal the loop can take before it goes unstable. The sample rate decides
how much room there is between 20 kHz and the noise. At DSD64 every design is a tight trade between in-band noise,
headroom and the 40-100 kHz noise the SACD standard limits. From DSD256 up the in-band noise can sit 200 dB or more
below full scale. The remaining questions are stability, linearity (a 1-bit quantiser cannot be fully dithered)
and what the DAC does with the noise above 100 kHz. This folder covers the theory with worked numbers, the
stability and linearity problems, look-ahead modulators, the 1-bit debate, DSD as a format, what DACs do with
DSD, and the open and commercial modulators, HQPlayer's included. It ends with a concrete design for our own
modulator. Small simulations (`scripts/`) back every number marked "computed here"; they are software analysis of bitstreams, not
measurements of a playback chain. **Examined 2026-12-22**: what was wrong and what changed is in [examination.md](examination.md).

## The ten things to know

1. **The quantiser's gain is the linear model's missing parameter.** Plain linear theory is 6-7 dB too
   pessimistic for 1-bit loops. With the measured effective gain (k ≈ 1.7-1.9) it predicts in-band noise to
   1-2 dB → `theory-linear-model-and-sqnr.md` §2.
2. **Worked SNR (computed, `H∞` 1.5, 1 kHz at 0 dB SACD, short runs):** DSD64 order 5 gives 121 dB, order 7 143 dB. DSD256 gives
   187 dB (5th). The 227 dB of a 7th-order loop at DSD256 was read at a lower level; at 0 dB SACD that loop fails on a longer run → theory §4.
3. **The stable range can be predicted from the NTF.** Risbo's criterion (1994) needs one number, the loop's smallest noise power gain `A_min`, and lands within
   0.1 of simulation for most of 50 loops. It is an observed rule, not a proven one, and it fails for dithered loops. `H∞` is only a proxy: one filter family has no stable input at `H∞` 2.0, another reaches 0.6 → `stability-prediction.md`.
4. **A stable range measured on a short, undithered run is flattering.** Slow ramps lower it by up to 0.2 and constant dither by 0.1 more. Near the limit the time to failure
   drops from minutes to milliseconds within 0.1 of amplitude → `stability-prediction.md` §4.
5. **Dither that fades to zero at half level is the better in-loop dither** (signal-dependent dither: Norsworthy, 1995). It removes idle tones as constant dither does, and costs no stable range as long as the loop
   survives the full dither in silence. The peak needed is about `1 − 1/|NTF(−1)|`, after Risbo → `stability-prediction.md` §4. Undithered loops
   show lines 12-40 dB above the noise at small DC offsets → `own-modulator-path.md` §2, `one-bit-stability-and-nonidealities.md` §5-6.
6. **From DSD256 up, choose the NTF corner, not the order.** 7th order with a corner of 140 kHz at DSD256 gives 190 dB and a stable amplitude of 0.85; 200 kHz at DSD1024 gives 222 dB and
   0.96. The SACD peak is 0.714 → `own-modulator-path.md` §2. At DSD64, 7th order with `H∞` 1.5 breaks the Scarlet Book's 40-100 kHz limit → `structures-and-ntf-design.md` §6.
7. **Look-ahead buys stability and lower distortion, not SNR.** With 32 paths the stable range rises from 0.70 to 0.88 and the third harmonic falls 35 dB, as Janssen
   published. It costs 10 to 100 times a plain loop up to 16 paths → `look-ahead-implementation.md`.
8. **A 1-bit quantiser cannot be fully dithered,** so it is never exactly linear (Lipshitz and Vanderkooy). The practical answer is that the residue
   can be put 150-300 dB down → `one-bit-debate.md` §5-6.
9. **A modulator's distortion can be cancelled by running it twice** (Philips' sigma-delta pre-correction, 2002): subtract the first run's in-band error, pay 3 dB of noise. It corrects the modulator,
   not the DAC → `hqplayer-modulators.md` §4.
10. **Multi-level words can be written as 1-bit groups without loss.** Properly dithered 5-level words as palindromes, with their second-moment error fed back, reach −197.5 dB at DSD1024, the
    words' own floor. All of it is published: the table of selected symmetric words by Hawksford (1988), the feedback by Craven (1991). It is 30 dB noisier than a plain loop → `word-placement.md`.

## Settled / contested / open

**Settled**
- In-band noise laws and the gain-corrected linear model, to 1-2 dB; checked by two independent codes.
- Lee's `H∞ < 2` is neither sufficient nor necessary; `A_min` predicts better (Risbo's table reproduced).
- A 1-bit quantiser cannot be fully dithered without overload (nobody disputes the overload). Philips' "properly dithered" (2001) meant no visible artefact up to 100 kHz, not exact linearity (debate §2).
- An idle tone sits at `(1 − |u|)·fs/2` and is heard at `|u|·fs`; published stable ranges, distortion figures and the 328-sample limit cycle all reproduce here (stability §5-6).
- Look-ahead improves stability and distortion (Janssen; both reproduced).
- Writing multi-level words as 1-bit groups is not new (Hawksford 1988, Craven 1991). Picking the pattern at run time by its second moment was not found in print, and gains nothing over a fixed table with feedback.
- An undithered loop remembers earlier input through silence, and dither at silence cures it (computed here, stability §6).

**Contested**
- Whether 1-bit's residual nonlinearity matters at the levels now reachable (debate §2-5).
- Whether DSD64's ultrasonic noise causes audible distortion in real amplifiers (plausible, unmeasured in what we read).
- Whether higher DSD rates are better: they are on some DACs and worse on others (`dsd-dacs.md` §3-4).

**Open**
- Whether real DSD DACs have a rise/fall error large enough for edge-count shaping to matter. In a model it is worth 31 dB (`word-placement.md` §7).
- Prediction of the time to failure, and of dithered loops. Risbo's thesis has a formula for the first only in special chaotic loops; extending his criterion to dither understates the loss (`stability-prediction.md` §4, §8).
- Behaviour with music, the real upsampler and the limiter in front.

## What this means for our chain (ranked)

These come from simulation. None is a reason to change the running chain before a test on the real flow.

1. **Decide per DAC whether DSD is wanted at all.** Topic 08 reports 68 dB SINAD for the Gustard R26's DSD Direct mode and advises against DSD output to it until
   re-measured. No modulator can repair that.
2. **If DSD is wanted, build the plain baseline** (`own-modulator-path.md` §2): 7th-order error feedback, corner 140 kHz (DSD256) or 200 kHz (DSD512/1024), level-fading ±0.15 RPDF,
   limiter at 0.71 before the last interpolation filter, reset as last resort. About one core for DSD1024 stereo.
3. **Test it with long holds and slow ramps, dither on,** on the bitstream first, then on the DAC (`stability-prediction.md` §7, `software-modulators-and-measurements.md` §5).
4. **Skip look-ahead at DSD256+,** and hold the two-run and word-placement ideas until a DAC measurement shows a need.
5. **Keep DSD sources in PCM for processing.** Decimate with a long linear-phase filter, process, then re-modulate (format doc §5, §7).

## Deep documents

| document | what it covers |
| --- | --- |
| [theory-linear-model-and-sqnr.md](theory-linear-model-and-sqnr.md) | loop, STF/NTF, quantiser gain, SQNR laws, optimal zeros, worked numbers DSD64-DSD1024 orders 2-9, information ceiling, where the model fails |
| [structures-and-ntf-design.md](structures-and-ntf-design.md) | CIFB/CIFF/CRFB/CRFF, error feedback, MASH, zeros, Butterworth / inverse Chebyshev / CLANS / min-max NTFs, design families with ultrasonic noise, recipes per rate |
| [stability-prediction.md](stability-prediction.md) | Risbo's criterion with formulas, 50 loops predicted and simulated, ramp rate, dither and signal sensitivity, test procedure |
| [one-bit-stability-and-nonidealities.md](one-bit-stability-and-nonidealities.md) | stability theory and rules, MSA tables, overload and stabilisers, idle tones, in-loop dither, noise modulation, Scarlet Book limits |
| [look-ahead-and-trellis-modulators.md](look-ahead-and-trellis-modulators.md) | Kato trellis, efficient trellis, pruned tree, SA-CD tree, Angus, step-back; reproduction and cost |
| [look-ahead-implementation.md](look-ahead-implementation.md) | the pruned tree step by step, history length, fast selection, coherent distortion results, the cost function |
| [word-placement.md](word-placement.md) | multi-level words as 1-bit groups: error series, palindromes, moment loops, prior art, corrected results |
| [one-bit-debate.md](one-bit-debate.md) | LV01 and its numbers, the answers and follow-ups, practitioners, what our simulations settle |
| [dsd-format-and-processing.md](dsd-format-and-processing.md) | SACD facts, DST, DSD→PCM filters, volume/mixing/rate conversion in DSD, ultrasonic noise per rate |
| [dsd-dacs.md](dsd-dacs.md) | the four DAC families, ISI, jitter (computed), element counts, why rates matter, measured DAC results |
| [hqplayer-modulators.md](hqplayer-modulators.md) | published line-up and history, public statements, what the names say, Philips' pre-correction, serialisation experiments |
| [software-modulators-and-measurements.md](software-modulators-and-measurements.md) | SoX-DSD read and measured, python-deltasigma, third-party measurements, how to measure |
| [own-modulator-path.md](own-modulator-path.md) | requirements, the replaced baseline recipe, validation, ideas beyond it, cost |
| [examination.md](examination.md) | what a second check found, what was repaired, open points |
| [sources.md](sources.md) · [still to read](../still-to-read.md) | every citation key; what is still to read |

## Scripts (`scripts/`, run with `python3 <script>`; `sdmcore.c` is compiled on first use)

| script | what it computes |
| --- | --- |
| `sdmcore.c`, `sdmlib.py` | C error-feedback loop (stop/reset/clamp modes, dither), pruned-tree look-ahead; NTF design, spectra, SNR/THD |
| `val1_janssen.py`, `val1b_corner_scan.py` | validation against Janssen's SDM1/SDM2; corner scan |
| `exp1_sqnr_table.py`, `exp1b_gain.py` | SNR table DSD64-1024 × orders 2-9; quantiser gain and the k-model; toolbox cross-check |
| `exp2_msa.py` | MSA vs order and `H∞` |
| `exp3_lv01.py` | LV01's Lip7ZP reproduction |
| `exp4_overload_tones.py` | stabilisers under overload, idle tones, noise modulation |
| `exp5_lookahead.py`, `exp5b_cost.py` | pruned-tree look-ahead: SNR, THD, MSA vs paths; cost per sample |
| `exp6_designs_ultrasonic.py` | design families and ultrasonic noise per rate |
| `exp7_sox_filters.py` | SoX-DSD filters turned into NTFs and measured (give it the path of SoX-DSD's `sdm.c`) |
| `exp8_pseudo_multibit.py`, `exp10_pattern_shaping.py` | multi-level words written out as bits: fixed, DWA, slot-usage mismatch shaping, moment-shaped placement |
| `exp12_isi_shaping.py` | a DAC's rise/fall asymmetry (ISI) against plain, moment-shaped and transition-shaped streams |
| `exp11_high_order.py` | orders 7-25 at DSD256-2048: linear-model SQNR and rough MSA (checks a vendor's 133-bit claim) |
| `exp9_transition_density.py` | transition density and the white-jitter estimate |
| `examcore.hpp`, `exam1`-`exam16` (C++; build line in each file) | independent second code: stability criterion, escape times, look-ahead, dither laws, words, new baseline, FIR-DAC jitter, cross-check of the older scripts, Risbo's worked examples and dither rule, Kato's noise ceiling, checks against the 2001-2004 AES papers and Hannigan's thesis, look-ahead history at small inputs, Hawksford's 1988 word tables |
| `out/` | outputs of the C++ programs and of some Python scripts |

Pointers: PCM noise shaping and dither → `../06-dither-noise-shaping/`; DAC hardware → `../08-dac-architecture/`;
HQPlayer catalogue and atlas → `../09-hqplayer-and-commercial-upsamplers/`; measurement standard → `../14-measurement-and-experiments/`;
already-written basics (Gerzon-Craven, Lee rule, DoP) → the engineering pages on [noise shaping](../../engineering/noise-shaping.md) and [USB audio](../../engineering/usb-audio-class-2.md).
