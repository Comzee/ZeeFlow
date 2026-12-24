# Examination of topic 14 (measurement and experiments)

A second check of the topic, 2026-12-21. Every document, script and stored output was read; every script was re-run; the plan was held against the examinations of topics 01 to 10 and 13 and the text of 11, 12 and 15.
Nothing was played. "The engine" below is the host program as it was on that day; what the host can play today is in [`experiment-plan.md`](experiment-plan.md) §3.

**Status: complete.** §7 lists what could not be settled.

**Contents:** 1 Wrong, unsupported or over-stated · 2 Thin or missing · 3 Numbers re-run · 4 The bit-weight fit under stress · 5 Literature found by fresh searching · 6 What changed · 7 Not settled · 8 Still to read · 9 Added 2026-12-22

## 1. Wrong, unsupported or over-stated

| # | Where | Claim | Finding | Repair |
|---|---|---|---|---|
| 1 | instruments, standards §1, README 2 | the R26's "117 dB(A)" is 115 dB unweighted: 8.9 µV, 63 nV/√Hz | wrong. L7's graph gives the unweighted figure itself: 116.1 and 116.7 dB; A-weighted 116.0 and 116.8. The 2 dB conversion was not needed and went the wrong way | 116.4 dB, 7.6 µV, 54 nV/√Hz, as an upper bound (row 2) |
| 2 | same | that figure is the DAC's noise | not shown. A-weighting lowers white noise by 2.05 dB; here it changes nothing (0.0 dB on average). Two explanations fit: the residue at −60 dBFS is mostly distortion around 2-5 kHz, or the analyser's own default filter, CCIR-2k, was on in both readings (its manual says it is the default and adds to others [apx-manual]; then A-weighting changes only 0.3 dB). True noise lies between −116.4 and about −121 dBFS | both cases carried through all tables |
| 4 | README 1 and 4, instruments summary | the 24-bit shaper's noise against the DAC's own density | the first figure rested on row 1 | corrected; the conclusion (invisible) stands |
| 5 | README 2, instruments §3 | a Cosmos-class ADC adds 0.6 dB | 0.8 dB in the high case, 1.9 dB in the low case | corrected |
| 6 | README 1, null §1, instruments §1, plan F2 | good filters differ below 20 kHz by "−140 dBFS or less" | no source and no derivation. It depends on the shallower filter and the band | F2's threshold is now −240 dB |
| 7 | plan §2, make_signals | raw 705.6k WAV files are played "unchanged" | impossible twice over: the loader takes 16- or 24-bit FLAC up to 192 kHz | files replaced; plan §3 |
| 8 | plan A2 | 16- and 20-bit words and TPDF , "not established" | established: they do not exist. No setting reaches the word length; no flat TPDF quantiser is in the engine | plan §3, with the smallest change |
| 9 | plan A1 | lowering C19's `max_rate_hz` "gives the middle rates" | it accepts 384000 and 768000 only | A1 now compares 352.8k and 705.6k |
| 10 | plan D1 and its rank | such captures already exist | no: the receiver counts frames only | a named tap point; the procedure is kept for debugging |
| 11 | plan F1 | circular wrap-around in our convolver is an open question | closed by reading: it cannot occur with the lengths used | F1 reduced to a rounding check, rank 1 to 3 |
| 12 | plan F1 | double-precision error "near −290 dBFS" | topic 10, examined: about −310 dBFS rms | corrected |
| 13 | null §1 | "about −280 dBFS or lower: double-precision rounding" | same | corrected |
| 14 | plan A5 | hardware "gained 12 dB at 99 Hz and 3 dB at 999 Hz, with an artificial error" | mixes two papers. The 2017 hardware result was a real 16-bit ladder's own error; the artificial error was in the 2024 paper | corrected |
| 15 | ladder §4, plan A5 | one capture of 0.37 s settles the structure; a wrong one leaves "15 dB or more" | true for the errors simulated, 9 to 17 dB larger than the R26's. At the R26's size a wrong structure can leave as little as 1 to 3 dB. See §4 | rewritten |
| 16 | ladder §4 | "judge the weights on a second file" is enough | not if the second file is of the same kind. A six-bit segmented fit to a sign-magnitude DAC passes a second noise file within 1.1 dB and leaves a loud tone's distortion where it was | judge on a loud tone as well |
| 17 | ladder §4, plan A5 | "if none does, the error is analog or dynamic, and no table can help" | half wrong. A smooth output-stage curve is analog and static, and a table corrects it. Only a dynamic error is out of reach | corrected; both cases simulated |
| 18 | plan A5 | pass mark: residual "at least 10 dB down" | a true six-bit structure at the R26's size gives 7 to 11 dB in one capture, because noise is reached first | pass mark is now the spread between repeated captures |
| 19 | ladder §3, script | a carry test resolves "−173 dB" | per step. Solved to weights, errors double at each carry upward: the script's own largest error is 0.4 ppm, −128 dB | both figures stated |
| 20 | standards §5 | the R26's rise at −110 to −120 dBFS is "what noise bias looks like" | topic 08's second check fitted both: a coherent error of about 5.6 LSB at the zero crossing fits better (misfit 0.05 against 0.16 dB) | corrected |
| 21 | listening §4, README 10 | after a sequential test, the ordinary 95 % limit can be quoted | wrong. After a stop for "not heard" when the true rate is 0.75, that limit misses the truth in 60 % of those stops | anytime-valid limit added |
| 22 | listening §3, README 10 | peeking gives "20 %" false alarms | only for up to 100 trials: 9 % for 16, 25 % for 200 | cap stated |
| 24 | plan A2 | a "7th-order elliptic" shaper as the alternative | topic 06, examined, now recommends order 4 to 5, and leaving the 24-bit shaper alone | A2 ranked last |
| 25 | plan F3, L2 | headroom and limiter tests rank 6 and 11 | the speakers start at −16 dB; the worst library true peak is +4.8 dB. Neither can matter above about −5 dB of volume, and a per-track gain is not planned | dropped |
| 26 | README, plan | 04, 06 and 10 "not examined"; HQPlayer probes possible later | they are examined; the plan does without a running HQPlayer | corrected |
| 27 | instruments §2 | the Cosmos's THD+N of −125 dB taken as the ADC's linearity | the chip's data sheet says −117 dB, and describes a compensation that cancels 2nd and 3rd harmonics [es9822pro]. The better figure is a tuned one and holds near one level | warning added; plan A0 checks it |
| 28 | make_signals | the noise file's peak is safe | sample peak only. Full-band noise overshoots after upsampling and would trip the limiter | true peak printed; levels lowered |

## 2. Thin or missing

- **Which questions truly need an analog capture**, and the cheapest instrument for each. Added: plan §2 and §5. Three of the five need only a 192 kHz interface at about $225, not the 499 euro ADC.
- **What the host can play.** Added: plan §3.
- **D1 and F2 as runnable procedures**, with commands, files, thresholds and a planted failure. Added.
- **L1 without an engine change.** The first version needed a hidden switch in the engine with delay matching. Pre-rendered 176.4k files through the unchanged chain avoid it. Added.
- **NOS noise under treble.** In L7's 20 kHz graph the R26's broadband floor sits 20 to 24 dB higher in NOS than in OS mode. A capture of a treble-heavy signal at low rate therefore has far more noise than −116 dBFS. Added to the ladder document; the fit was tested at −95 dBFS.
- **The ADC filter's stopband**, needed to know whether images fold. Found.
- **Error control for a chain of ordered listening tests.** Added.

## 3. Numbers re-run

All seven scripts were run again in a scratch copy. Six reproduced their stored output exactly, and `make_signals.py` (which wants a folder argument) its own self-check. The arithmetic was right throughout: what failed was inputs (the R26's noise, the shaper's band) and scope.

| Prediction | Was | Is | Assumes |
|---|---|---|---|
| instrument's contribution | 0.6 dB | 0.8 to 1.9 dB | Cosmos DM stereo, grade B, 5.3 V range |
| C19 line visible after | under a second | 0.03 s, even through a $225 interface | line at −119.2 dBc |
| bit-weight fit from 0.37 s | works, one clock | works with two clocks, see §4 | static error, codes known |

## 4. The bit-weight fit under stress

`scripts/bit_regression_robust.py`. Errors scaled so that a full-scale tone measures −95 dB, the R26's figure. Two crystals 37 ppm apart with 1 ns of wander, unknown start, unknown output filter, noise −115 dBFS. Clock, start and filter are estimated from the capture.
"Tone" is a full-scale 997 Hz tone's THD if the error found were taken out; −95 means nothing was gained.

| Condition (sign-magnitude ladder, 0.37 s) | Residual | On a second file | Tone |
|---|---|---|---|
| base case | −115.0 | −115.0 | −134 |
| 200 ppm offset | −115.0 | −115.0 | −134 |
| wander 10 ns / 100 ns | −115.0 / −109.8 | −113.9 / −100.6 | −134 / −132 |
| noise −105 / −95 dBFS | −105.1 / −95.1 | −105.0 / −94.6 | −123 / −112 |
| 32-tone multitone as the signal | −115.0 | −114.8 | −141 |
| codes from another dither seed | −115.0 | −115.0 | −134 |
| codes one sample late | −114.0 | −114.0 | −133 |
| signal peak only −20 dBFS | −115.1 | −115.1 | **−94** |

**Holds:** a second clock, misalignment, noise 20 dB above the base case, and codes known only up to the dither. The exact render seed is therefore not needed.

**Fails or misleads:**
1. *Wrong structure.* Noise riding on a loud 37 Hz tone, which visits every level, separates structures better than plain noise, but not on residual alone. Six-bit segments fitted to a sign-magnitude ladder: residual −113.8, 1.1 dB from perfect, tone only −102.
2. *Quiet signals.* Bits that never move cannot be weighed: a −20 dBFS file fits perfectly and corrects nothing.
3. *A smooth output-stage curve* (−95 dB, no ladder error) is explained by a polynomial to the noise, tone −129. The ladder model leaves −109.5. The two can be told apart, and both are static and correctable.
4. *A dynamic error* (charge at each switched bit) is explained by nothing: residual −93.6 to −94.0 against −93.5 before the fit. This is the case that ends the project, and it is unmistakable.
5. *Bits that interact* defeat one weight per bit (−99.3) and are caught by the 63-level model of the top six bits (−114.9, tone −113). That model stands for any static function of the top six bits, so "does it reach the noise?" is the test for *static*.

Limits of the test: one random draw per case, simple error shapes, one channel's effective ladder.

## 5. Literature found by fresh searching

| Found | Bears on |
|---|---|
| APx500 user's manual, Dynamic Range (AES17) chapter [apx-manual] | row 2: default CCIR-2k weighting, applied on top of others |
| B. Hofer (Audio Precision), slides for the Dutch AES section, 2003 [hofer2003] | weighting offsets for white noise; agree with ours to 0.3 dB |
| ES9822PRO data sheet 0.3 [es9822pro] | row 27, folding at 768 kHz |
| Chaganti, Chen, Zhuang, Chen 2018 (uSMILE-ROME), through a 2019 review [balestrieri2019] | prior art for A5: a DAC's errors identified as a segmented model from few samples, with the digitiser's own error removed; stated to suit binary-weighted and R-2R DACs. The first version left the question of prior art open |
| Howard, Ramdas, McAuliffe, Sekhon 2021 [howard2021]; Ramdas and others 2023 [ramdas2023] | row 21 |
| Dmitrienko and Tamhane, gatekeeping procedures [dmitrienko2010] | ordered tests each at 5 % keep the overall error at 5 % |

## 6. What changed

- **`experiment-plan.md`** rewritten: eleven experiments to nine, two lists, new sections on what needs an analog capture and on engine modes, runnable F2, D1, F1 and L1.
- **`measuring-the-ladder.md`** §1-4 and §7 corrected; the robustness results and a new decision table.
- **`instruments-and-floors.md`** §1-3 and §5 recomputed; cheaper interfaces added; the chip's compensation and stopband.
- **`listening-statistics.md`** §3-5: exact error rates, anytime-valid limits, lapses, chains, pre-rendered files.
- **`null-and-bit-exact.md`**, **`standards-and-metrics.md`**, **`fft-measurement-practice.md`**: the figures above.
- **`README.md`**, **`sources.md`** brought into line.
- **Scripts:** new `bit_regression_robust.py`, `listening_sequential.py`; corrected `adc_limits.py`, `null_depth.py`, `make_signals.py`; `all.py` lists the new ones.

## 7. Not settled

1. The R26's true noise level, between −116.4 and about −121 dBFS. L7's settings panel for that graph does not name the filters in force.
2. Whether the R26's distortion is static, and in which part. Only A5 says.
3. Everything about the R26 at 352.8k and 705.6k. Nothing published covers it.
4. Whether words passed unchanged reach the R26 unchanged. The setting was read from the source, not tried on this DAC.
5. AES17-2020, IEC 61606-3 and IEEE 1658 themselves. Known through a draft, a manual and a review.
6. Whether A5's fit has been published for an audio DAC heard from outside. The industrial method is close; no audio case was found in a short search.

## 8. Still to read

Found since: the ES9822PRO data sheet, Boley and Lester 2009 in full (§9), and the weighting rule of the dynamic-range test, in the analyser's manual. The rest is in [still to read](../still-to-read.md).

## 9. Added 2026-12-22: Boley and Lester 2009

Read in full after we obtained it, and recomputed in `scripts/abx_sdt_check.py`.

- **Agrees:** the d' of its worked example with topic 05's first ABX formula (1.765 against 1.763); 60 of 100 has a chance of 2.8 %; "not heard" never proves "no difference". None of this topic's numbers changed.
- **Wrong in the paper:** every "at least" entry of its Table 2 is one too low (false alarms 5.5 to 13 %, with the "at most" row 7 to 18 %); the variance of d' uses z² for the squared density.
- **Missing here, now added:** a fresh fair coin for every trial and a log of order and answer. `listening-statistics.md` §2, `experiment-plan.md` L1.

**Prior art for the bit-weight fit, from topic 08 (same day).** Taking bit weights from a running signal was published in 2007 and 2009 [gagnon2009]. `measuring-the-ladder.md` §4 now credits it and claims only the external capture with known codes and the comparison of
structures. His chip also supports judging a fit on a loud tone.

**A1 and A5 after topic 08's new evidence (2026-12-22).** The R26's −55 dB at 20 kHz is dynamic. A1's claim and its success case ("the two rates agree within 3 dB") rested on a static, folding error and were wrong as a test: a single tone improves by arithmetic alone. A1 now reads the
19+20 kHz products and has three outcomes; it keeps its place at the head of the analog five. A5 is limited to the frequency-flat part, fits a 2 kHz file and reads the quarter points (`scripts/low_band_fit.py`). Added: the muting trap, and a pad check for interfaces without ranges.
