# A concrete path to our own DSD modulator

**Summary.** A good plain 1-bit modulator is a solved engineering problem: 7th-order error feedback in second-order sections,
Butterworth poles with a corner set by rate (140-160 kHz at DSD256, 200 kHz at DSD512 and DSD1024), Legendre zeros, dither that
**fades to zero at half level**, an input limiter and a reset as last resort. Simulated, that gives 190 to 222 dB in band with a stable amplitude of 0.82 to 0.96
and no failure in 2^30-sample holds of tones and DC at the SACD peak. The earlier recipe here (200 kHz corner, constant dither) failed within milliseconds at that level and is withdrawn. Two extensions
are worth a prototype only if a DAC measurement shows a need: running the loop twice to cancel its distortion (Philips' pre-correction), and
dithered 5-level words written as palindromes, which reach −197.5 dB at DSD1024. All of this is software simulation, not a chain result.

## Contents
1. Requirements
2. The baseline design (recipe)
3. Validation: what to simulate and measure, with pass criteria
4. Ideas beyond the baseline
5. Cost and implementation notes
6. Open questions

---

## 1. Requirements (from the other docs; judgement where marked)

| requirement | value | why |
| --- | --- | --- |
| output rates | DSD256, DSD512, DSD1024 (DSD64/128 for compatibility only) | DAC behaviour (`dsd-dacs.md` §3); our chain |
| input mapping | full-scale PCM = 50 % modulation (0 dB SACD) | format reference, same as HQPlayer and SoX |
| headroom | stable to 0.714 (+3.1 dB SACD) with margin: slow-ramp MSA ≥ 0.80 **with dither on** | Scarlet Book peak; inter-sample overs |
| in-band floor | ≤ -180 dB re full-scale PCM at DSD256 (judgement: 60 dB below any DAC) | `software-modulators-and-measurements.md` §4 |
| ultrasonic | 40-100 kHz ≤ -20 dB SACD at every rate; at DSD256+ clean (-160 dB/Hz) to ≥ 50 kHz | SB2 D.4; HQPlayer's "flat noise floor bandwidth" |
| linearity | no idle tones > +3 dB over local floor at DC 1e-5 … 1e-2; noise modulation < 1 dB, or below -180 dB re full scale throughout | `one-bit-stability-and-nonidealities.md` §5-6 |
| overload | input limiter; state reset on \|v\| > 2.5; recover within 1 ms | stability doc §4 |
| format rule | 28-bit window: 4 to 24 ones | SB2 D.3.1 |
| cost | ≤ 2 cores for DSD1024 stereo, real time | our player machine |

## 2. The baseline design (replaced 2026-12-22)

1. **Structure**: error feedback with STF = 1, NTF realised as monic second-order sections (transposed DF-II),
   double precision. Working references: `scripts/sdmcore.c` (`sdm_run`) and `EF` in `scripts/examcore.hpp`, written independently.
2. **NTF per rate**: 7th order, Butterworth poles, Legendre zeros in 20 kHz. Computed with the dither of point 3 (`scripts/exam6_baseline2.cpp`):

   | rate, corner | H∞ | MSA predicted / slow ramp | SNR at 0 dB SACD | noise 20-50 / 50-100 / 100-200 kHz (dB SACD) | clean (-160 dB/Hz) to | escapes at 0.714: tones, DC / 1 kHz square / random steps |
   | --- | --- | --- | --- | --- | --- | --- |
   | **DSD256, 140 kHz** | 1.19 | 0.86 / 0.85 | 189.7 dB | −105 / −57 / −29 | 42 kHz | 0 / 1 / 324 821 |
   | DSD256, 160 kHz | 1.22 | 0.83 / 0.82 | 197.1 | −112 / −65 / −28 | 46 kHz | 0 / 50 / 17 864 |
   | **DSD512, 200 kHz** | 1.13 | 0.91 / 0.90 | 216.7 | −132 / −85 / −37 | 63 kHz | 0 / 0 / 0 |
   | DSD512, 280 kHz | 1.19 | 0.86 / 0.85 | 234.9 | −149 / −102 / −57 | 84 kHz | 0 / 0 / 307 129 |
   | **DSD1024, 200 kHz** | 1.07 | 0.97 / 0.96 | 222.1 | −138 / −91 / −42 | 70 kHz | 0 / 0 / 0 (also at 0.76) |
   | DSD1024, 400 kHz | 1.13 | 0.91 / 0.90 | 261.0 | −177 / −130 / −84 | 130 kHz | 0 / 0 / 0 (fails random steps at 0.76) |

   Escapes are counted over 2^30 samples (95, 48 and 24 s) with no limiter and no reset. "Random steps" jump between ±0.714 every 5.7 µs: no band-limited
   music does that, but a hard clipper after the upsampler comes near it.
3. **Dither**: RPDF inside the loop, peak-to-peak width `0.3·max(0, 1 − |u|/0.5)`. It leaves no idle tone above the noise at DSD256 with a 140 kHz corner and at DSD1024 with 200 kHz, for DC
   from 0 to 0.01; at DSD256/160 kHz and DSD512/200 kHz a line about 8 dB over the noise remains at a DC of 1e-4 (at about −220 dB and lower: irrelevant in practice; width 0.6 cleared it at DSD256).
   The peak, 0.15, sits at the tone threshold `|H(−1)|` of the 140 kHz loop (0.16; 0.22 at 200 kHz, `stability-prediction.md` §4), so scale it with the corner.
   It costs no stable range in these loops. Its price is 3 to 6 dB of noise change with level, 100 dB below any DAC. Dither that depends on the signal is Norsworthy's idea (1995) [Nors95, secondary].
   **It also cures the loop's memory.** Undithered, one leftover input sample changes the noise in silence by 18 to 27 dB and adds tones; with this dither by 0.5 to 2 dB and none
   (`scripts/exam10_memory.cpp`; stability doc §6). So the dither must be at full width in silence.
4. **Limiter**: at 0.71 (+3 dB SACD), **before the last interpolation filter**, so that its corners are band-limited (judgement). Reset all loop states when |v| > 2.5; count
   resets and report them. Let the limiter recover its gain. Never take a lock in the reset that the caller holds.
   A reset must be rare: 468 per second, which the old recipe produced at the SACD peak, leaves 59 dB of SNR.
   A 3 ms burst to 0.95 with clipping at 0.714 causes no reset, and the noise afterwards is normal.
5. **28-bit rule**: at 0 dB SACD no window breaks it; at +3 dB SACD about 0.15 % of windows do at DSD256 (25 ones where 24 are allowed), 596 windows in 67 million at DSD1024. Forcing the other bit
   handles it; the rule was written for DSD64 discs, and we know of no DAC that needs it at DSD256+ (unverified).

## 3. Validation (software, on the bitstream; then on the real chain)

All in software first (`scripts/sdmlib.py` `measure`/`spectrum`; topic 14 owns the measurement standard):
1. SNR, THD at 1 kHz for levels -120 … +3 dB SACD; two-tone 19+20 kHz IMD at +3 dB SACD.
2. MSA by slow ramp and long holds, dither on (`stability-prediction.md` §7); overload bursts at 0.8-0.9 (recovery time, resets).
3. Idle tones at DC 0, 1e-5 … 1e-2 (local-median metric, `exp4`); noise modulation curve (`exp4` (c)).
4. Ultrasonic bands per rate; 28-bit rule violations = 0.
5. Against SoX-DSD sdm-N/clans-N and, if bitstreams can be captured on the real chain, HQPlayer's (topic 09).
Then on the real flow (player → engine → sender → receiver): bit-exact capture of the
stream at the receiver compared with the software output, then DAC measurements by topic 14's plan.

## 4. Ideas beyond the baseline

### Idea 1: a properly dithered multi-level loop written as 1-bit words
- **What**: a 5-level loop at fs/8 with true ±1 LSB TPDF; each level sent as a fixed 8-bit palindrome, and the word's known second-moment error fed back into the loop (4 or 5 taps). Choosing among palindromes at run time gives the same result with more work.
  Theory, prior art, corrections and all figures: `word-placement.md`.
- **Evidence** (`scripts/exam5_words.cpp` for the run-time choice; `exam16_hawksford.cpp` for the fixed table, −188.2 against −188.5 dBc at DSD1024): −197.5 dB at DSD1024, equal to the words' own floor, noise modulation 0.6 dB; −152.6 dB at DSD512; −107 dB at DSD256, so it is a DSD1024 method.
  The older greedy scheme (124.5 and 179.2 dB) used a quarter of the stated dither and is superseded.
- **Limits**: unstable at +3 dB SACD with 5 levels; 30 dB more noise than the plain loop. The gain is linear dithering, which matters only if 1-bit residues do.
- **DAC asymmetry**: neither this nor the plain loop resists unequal rise and fall times. Holding each word's edge count constant does: 128 against 97 dB SNR and −125 against −80 dB THD in our
  model at DSD1024, with full dither (`exam9_checks.cpp`). If a DAC measurement shows this error, this is the variant to build.
- **Prior art**: the whole method. Symmetric words selected for a fixed table behind a multi-level shaper (Hawksford, 1988); moment matching and feedback of the remaining error (Craven, 1991); vector mismatch shaping (Schreier-Zhang; Coleman-Scholnik). Symmetric moves that turn a multi-level stream into two levels are
  also Hawksford's (2001, 2004). Only the run-time choice was not found in print, and it gains nothing.

### Idea 1b: run the loop twice (Philips' pre-correction)
- **What**: a second identical loop is fed the delayed input minus the first loop's in-band error [RJ02; RJ03 §6.1.1]. Distortion falls 20 dB and idle tones with it, noise rises 3 dB. The 2002 paper's phase filter (35 dB) is not needed
  in our loop, whose signal transfer function is 1 at unit quantiser gain and `1 + (K − 1)·NTF_K` otherwise. The low-pass between the runs then sets the limit: a droop of `1 − H` leaves that share of the error.
- **Cost**: two loops and one FIR at the DSD rate. **Trap**: anything that differs between the runs, such as level-switched coefficients, can break it near full scale
  (judgement); our level-fading dither would need the same test.
- **Filter the error, not the output**: Philips' order (subtract, then filter) avoids the small treble rise that filtering the whole first output gives where the filter droops.
- **Need**: our plain loop's third harmonic is already at −196 to −246 dB, so there is no audible or measurable case for it at DSD256+ (judgement).

### Idea 2: a stability-optimal NTF for DSD256+
- **What**: choose poles and zeros to maximise the MSA subject to an in-band floor (e.g. -200 dB) and an
  ultrasonic mask, instead of fixing `H∞`. Tools: the Nagahara-Yamamoto min-max FIR design (an LMI via the KYP
  lemma, MATLAB code published) for a flat wide band [NY12], the Callegari-Bizzarri SDP that weights the noise by
  the real output filter under a Lee bound (2-6 dB gains on binary loops) [CB13], and simulation-in-the-loop optimisation of the IIR
  poles (MSA by bisection is cheap: 2^17 samples, about 10 ms in C).
- **Objective to use**: minimise in-band noise under Risbo's three limits, tightened for our range: `S_min` ≤ 3.5 and `F_max` ≤ 1.8 are his; `A_min` ≤ 1.4 is ours (his 2.4 gives an MSA of only about 0.4) [Risbo94 §7.6; `stability-prediction.md` §5]; `A_min` costs microseconds, so no simulation in the loop is needed.
- **Test**: beat the DSD256 baseline (MSA 0.85 at −197 dB) at the same ultrasonic mask. Cost: an SDP solver
  (cvxpy) plus a few hours of optimisation runs.

### Idea 3: a worst-case linearity search for 1-bit modulators
- **What**: search input signals (tones near 20 kHz at +3 dB SACD, two-tones, low-level tones over DC, slow
  sweeps) for the largest in-band error that is correlated with the signal, using synchronous averaging (LV01's
  method) to expose residues below the random floor.
- **Why**: it settles numerically the contested part of the one-bit debate (`one-bit-debate.md` §5) for our
  design, at DSD256+, and gives the release test for ideas 1 and 2. Cost: CPU time only.

## 5. Cost and implementation notes

- Plain loop: 11 ns per sample per channel scalar on an i9-12900K core (`exp5b`); DSD1024 stereo = 0.99
  CPU-s per second; DSD256 = 0.25. Channels are independent, so two cores give headroom.
- Pruned-tree look-ahead costs 0.19-6.3 µs per sample (M = 4-64): only affordable at DSD64/128 or offline
  (`look-ahead-and-trellis-modulators.md` §5); at DSD256+ a low-`H∞` NTF gives the stability look-ahead would buy.
- Random generator: xorshift-class per channel, seeded per play (HQPlayer's designer says the same source never gives the
  same bitstream twice [AS-1191]).

## 6. Open questions

1. All figures here use tones and DC. Music, with the real upsampler and limiter in front, is untested.
2. Which DAC should get DSD at all. Topic 08 found 68 dB SINAD reported for the Gustard R26's DSD Direct mode and advises against DSD output for it until re-measured.
3. Is any of this audible? Below about -140 dB re full scale, nothing in `../05-psychoacoustics-audibility/`
   suggests so; the case for going further is engineering margin and the absence of artefacts. No listening test was made.
