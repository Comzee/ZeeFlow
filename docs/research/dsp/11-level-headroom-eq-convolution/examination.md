# Examination of topic 11: level, headroom, EQ and convolution

**Summary.** The library scan stands: its scanner is right to 0.005 dB on signals of exactly known peak, an independent program agrees within
0.07 dB, and every re-scanned track came back identical. Its percentages, however, rest on 79 albums and needed error bars. Four claims were wrong and
are corrected: the reason real filters exceed the peak bound, the safety of the 32-bit state-variable filter, a two-rate limiter called "exact", and the
idea of a minimum-L1 interpolator. The peak bound, given before as a numerical value, now has a proof. Two pieces of advice changed: a rare small over is
better clipped at the output rate than limited, and separate DAC channels do not spare a crossover its headroom.

Examined 2026-12-21. All new scripts are `scripts/exam_*.py` with their `.out` files.

## 1. What was found

### 1a. Wrong

| # | where | claim | finding |
|---|---|---|---|
| E1 | theory §3 | "A real filter also has to reject images … so its L1 norm is strictly larger"; the stopband costs 0.75-1.1 dB | false. The filter with a straight-line transition rejects all images and attains the bound (+7.87 dB at 20 kHz/44.1k). The excess is the price of finite length |
| E2 | README 9, IIR doc §3.4, §4 | "A state-variable or coupled form is safe in 32 bits" | true only for signals without loud high-Q bass. Over a sweep the published SVF falls to −67 dBFS, the coupled form to −97 (768k); the original test had no signal at the filter's frequency. Two rearranged forms hold −117 |
| E3 | limiting doc §4 against its own §8 | a two-rate limiter "is exact"; the same question listed as open | not exact: +0.0005 dB over at a 1 ms window, +0.024 at 0.25 ms |
| E4 | limiting doc §5 | the soft knee's spectrum decays as 1/f³ | the knee used is continuous to the second derivative: 1/f⁴ |
| E5 | crossfeed doc §4 | bands on separate DAC channels each "have their own peak", implying relief | the larger band alone is +2.25 dB over the full-range peak in the median |
| E6 | crossfeed doc §4 | six channels sum to +15.6 dB, the LFE "adds its own gain" | five channels and an LFE at +10 dB: +18.2 dB worst case |

### 1b. Over-stated or unsupported

| # | where | claim | finding |
|---|---|---|---|
| E7 | theory §2, README 1 | "+7.87 dB exact against a published +16.7 dB bound", "an exact answer the audio literature has not stated" | like for like (same class, same norm, same constraint), but it was an LP lower bound, not a proof. Now proved from above (+7.869) and below (+7.866). The logarithmic growth has been known since S. N. Bernstein (1948), and better bounds than the cosine since 2001-2003 (+10.3 and +13.1 dB). *Follow-up, 2026-12-22:* a 2016 paper bounds it by +7.92 dB, and at β = 1 − 1/T (T ≥ 3) its bound is our closed form; what remains ours is the signal that attains it, so that the bound is the exact value (§5) |
| E8 | README 2 | "exactly the headroom of the ideal waveform" | within a few hundredths of a dB |
| E9 | README 4, measured doc | 54 %, 14 %, 1 % without error bars; "the whole library" | tracks of an album are alike: 42-64 %, 4-24 %, 0-2.5 %. All FLAC files; 429 MP3 and WAV files were not scanned |
| E10 | README 5 | 0.44 dB, without the album figure | an album gain costs 1.37 dB |
| E11 | IIR doc, README 9 | "+6 dB at 30 Hz becomes +2.2 dB" | reproduced to four decimals, but it is one draw: 25-35 Hz gives −5.4 to +11.7 dB, 30 of 201 unstable |
| E12 | theory §6.3 | +0.3 / +2.1 dB (minimum phase), +2.3 dB (crossover) from 105 tracks | confirmed on 320 others: +0.30 / +2.37 and +2.57. The 99th percentiles rest on 1-3 tracks. The scan fault never touched these runs |
| E13 | limiting doc §3 | limiter against clip judged on clipped noise only | on 33 real masters the hard clip always has the smaller in-band error |

### 1c. Missing or thin

Published limiter designs and patents; how loudness is measured and at which rate; the TIDAL album study; blind evidence on room correction; what to correct and what to
leave; low-order alternatives to long FIRs; the primary text on regularised inversion; Dirac's own reasoning; the biquad-noise literature; recent decramping designs; prior art for
the ideas. All were added (§3).

## 2. What was re-run

| check | result |
|---|---|
| scanner on 240 signals of known peak, on block and chunk edges | −0.004 … +0.005 dB |
| 48 tracks re-scanned; SoX 16×; ffmpeg `ebur128` | identical; −0.07 … +0.02 dB; −0.59 … +0.07 dB |
| peak bound: LP against the closed form at ten points | equal to six decimals |
| the three LP scripts, `biquad_numerics`, `biquad_structures2`, `eq_design_checks`, `orfanidis_eq_check` | output identical |
| `limiting_clipping`, `library_scan_stats` | same numbers (a warning line and the order of rows differ) |
| `filter_headroom` | same numbers; its three-track part needs excerpts that were not kept, so that table was not re-run |
| `phase_peak_growth` | not re-run; replaced by the larger independent sample |

## 3. What was changed

- **Theory:** §2 and §3 rewritten (history, proof, closed form, brackets, the extremal filter); §6.3 extended; open questions closed.
- **Measured:** §1a added (validation, intervals).
- **IIR:** §3.4-3.6 added (sweep, a law for the lowest usable frequency, literature, new advice); §2.2 extended.
- **Limiting:** §3a and §4a added; two-rate limiter computed; policy changed.
- **Volume:** §4.0 and §4.2 added. **Convolution:** §1a, §1b added, regularisation from the authors' paper. **Crossfeed, chain order, ideas:** corrected as above; idea 6 withdrawn.
- **Sources:** 29 added.

No contradiction was found with topics 01, 03, 04, 06, 10 and 16 (level-1 pages and examinations read; topic 14 had no examination yet). Topic 04's result that never-overshooting kernels lose 6 dB from 11 kHz up is now cited in the ideas doc. The engineering notes §9.7 reports −0.01 dB for a
two-rate limiter in its own case, which agrees with E3.

## 4. What could not be settled

1. **Audibility** of a limiter's dip against a clip at the output rate, at real levels. The numbers favour the clip; no listening test exists.
2. K(β) in closed form between the points 1 − 1/T (bracketed to 0.043 dB at the audio rates, no practical use), and whether anyone has printed the equality at 1 − 1/T; the upper bound there is in print since 2016 (§5).
3. How the overs are distributed in music at large: this library is too small. The 107,000-track survey used a meter that reads slightly low.
4. Whether mixed-phase correction beats minimum phase to listeners: Fielder's paper has no listening test (§6) and Norcross's is paywalled.
5. The peak growth of a real room-correction filter: only crossovers and all-passes were computed.

## 5. Follow-up, 2026-12-22: Wunder's dissertation and the 2016 paper

G. Wunder's dissertation, open at TU Berlin, has the theorems and proofs wanted here, and arXiv:1602.08975 improves on them. Read: chapter 3 of the first, sections I-IV of the second.

| at 20 kHz / 44.1k (L = 1.1025) | bound |
|---|---|
| dissertation Theorem 6, 1/cos(π/2L) | +16.74 dB |
| dissertation Theorem 10, logarithmic form | +13.96 dB |
| dissertation Theorem 10, √((L+1)/(L−1)): the tightest of the three | +13.12 dB |
| 2016 paper eq. 9, √(L/(L−1)); known for polynomials since 2001 | +10.32 dB |
| 2016 paper Theorem 5, at L = 1.1: the tightest published bound found | +7.92 dB |
| the value itself (theory §2.2) | +7.866 to +7.869 dB |

- **Confirmed:** the definitions match ours (L = 1/β, C₁ = K, C₁ ≤ C₂), and at L = 2, 3, 4 our numbers equal Theorem 6's equality cases.
- **Corrected:** the topic compared its value with +16.7 and +10.3 dB only, and said no paper gave its closed form. The 2016 upper bound equals it at every whole T ≥ 3, which the paper
  does not say is sharp. Theory §2.1, §2.2 and §3 and README item 1 now say what was known and what was added.

## 6. Follow-up, 2026-12-22: Orfanidis and Fielder in the original

Both read in full. The Orfanidis is the 1996 AES preprint, not the 1997 journal version.

- **Wrong here, corrected:** "Orfanidis has no design at 15 kHz, Q 0.7" came from our choice of bandwidth level; with a level he suggests it exists (0.72 dB worst error at 44.1k). His program and our
  script give the same coefficients.
- **Confirmed:** none of it matters at 705.6k. The plain bell is off by at most 0.012 dB at 20 kHz for 6 dB of boost and 0.021 dB for 12 dB.
- **Corrected:** this topic called Fielder's paper controlled evidence on audibility. It is measurement judged by masking data, in one room, with no listening test.
- **Added** (`convolution-and-correction.md` §1c): why full inversion fails at the microphone itself, that a flat response curve hides it, and a table of how far a correction holds.

## 7. Follow-up, 2026-12-22: four gaps filled (dynamic EQ, graphic and linear-phase EQ, headphone correction, binaural and crosstalk)

Four new docs; the short sections they replace are now pointers. The headline claims were checked against the sources a second time.

**Wrong in the survey, corrected**
- The headphone section gave the 64 % majority class to the 283-listener study. It belongs to a later study of 130 listeners and 31 headphones; the 283 were mostly Harman employees, which was not said [olive-2022-at].
- "Pre-ringing lasts ~Q/f₀: for 50 Hz Q 4, ~25 ms". Q/f₀ is 80 ms; 25 ms is the decay's time constant, Q/(πf₀). A burst at the worst frequency is above −60 dB for 127 ms (6 dB cut) to 197 ms (6 dB boost) before the event.
- AutoEq's bass boost was given as "up to ~10 dB". The code's default cap is +6 dB.

**Wrong in the drafts, corrected in the second check**
- that Glasgal's paper contradicts itself on colouration: the ±5 dB there describes the untreated loudspeaker.
- that narrow treble fills always do harm: in RMS terms they help until the dip is about a third of an octave off. The case against them is the peaks they make (computed here, and in Møller 1995 on 40 people).
- that Majdak's separation figures were measured from loudspeakers: they are computed from measured ears, with the loudspeakers simulated.

**Recomputed and agreeing with print:** Choueiri's 36.5 dB, 30.5 dB and condition number 132.3; the accurate graphic EQ's "under 1 dB" with one iteration (0.64 dB octave, 0.97 third-octave at 705.6k).

**Limits of the new computations.** The crosstalk tables use two points in free air with no head, so they overstate the treble problem and say nothing on rooms. The click table is one bell and one tone. The headphone error model uses plausible,
not measured, spreads. The 48k octave row of the graphic EQ table leaves out the published treble adjustments, so it is not a test of that design.

**Unsettled:** audibility of linear-phase EQ below 300 Hz; preference for dynamic EQ, crosstalk cancellation or personalised tracked rendering with finished stereo music. No controlled test was found for any of them.
