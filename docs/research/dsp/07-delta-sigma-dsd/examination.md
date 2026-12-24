# Examination of topic 07 (delta-sigma modulation and DSD)

Second reading, 2026-12-21/22. Findings in sections 1 and 2, repairs in 3, what stays open in 4.

## 1. Claims found wrong, unsupported or over-stated (reading the docs against the scripts)

| # | claim (where) | what is wrong | state |
| --- | --- | --- | --- |
| E1 | "fully TPDF-dithered" multi-level stage 1, ±1 LSB (exp8, exp10, exp12; README 9, chain 3; own-modulator-path idea 1; hqplayer-modulators §6) | the scripts pass `dith = 0.25*2/K` with a quantiser step of `2/K`: the dither is TPDF of ±1/4 LSB, not ±1 LSB. Every "fully dithered" number is from a quarter-dithered loop | fixed: `word-placement.md` §4-6, note in hqplayer §6 |
| E2 | "MSA near 1" for that stage 1 (own-modulator-path idea 1) | the same section reports it unstable at +3 dB SACD (0.707) | fixed, claim withdrawn |
| E3 | baseline design: MSA 0.76 at DSD256 with ±0.15 RPDF in the loop (own-modulator-path §2, README chain 1) | the MSA was measured undithered, 1 kHz, on 2^19 samples; dither lowers it and longer runs lower it | fixed: new baseline, own-modulator-path §2 |
| E4 | "at H∞ 2.0 the MSA is zero for every order ≥ 3"; "stability is set by H∞, hardly by order" (README 3, stability §3) | true only of the one NTF family tested; the folder's own SoX table has CLANS loops with H∞ 2.01-2.07 and MSA 0.59-0.60, and its own MSA table falls 0.62 → 0.14 with order at H∞ 1.7 | fixed: stability §3, `stability-prediction.md` |
| E5 | white jitter: "in-band error falls 3 dB per halving of jitter" (dsd-dacs summary) | error power goes as σ²: 6 dB per halving, as the same doc's table shows | fixed |
| E6 | "Total noise power is fixed by the Gerzon-Craven theorem" (structures §6 reading 2) | the constant total power is a property of a ±1 stream, not that theorem (which fixes the log-average of the spectrum) | fixed |
| E7 | double-precision floor: -310 dB (README), -320 dB (theory), -300 dB (software doc) | three figures for one fact, partly SNR against noise level | fixed: one figure, noise −310 to −320 dB in 20 kHz |
| E9 | sources.md lists the key Harpe03 twice with different "read" states | duplicate key | merged |
| E10 | "The THD result does not reproduce" (look-ahead §4, README open list) | measurement fault, not physics: `measure()` sums ±16 FFT bins of noise per harmonic, so −123 dB was its own noise floor. Read coherently (exam3), H3 falls 35 dB from 1 to 32 paths, as Janssen reports (29 dB THD) | fixed: `look-ahead-implementation.md` §5 |
| E11 | Laako's "fully dithered, all errors way below −300 dB" read as a statement about multi-level stages (stability §6, debate §4, hqplayer-modulators §2) | the post names ASDM7EC-ul/light/fast/super, which are 1-bit modulators by their description, and AHM7EC8B | fixed in three docs |
| E12 | "no published result gives the maximum stable input of an order-5 to order-9 loop in closed form" (stability §2 status) | Risbo 1994 §6.6: `A_Gauss(MSA) = A_min`; it reproduces the topic's own MSA table to about 0.1 from the NTF alone | fixed: `stability-prediction.md` |
| E13 | "DSD256 gives 227 dB (7th)" at 0 dB SACD (README 2) | theory §4 marks the row as read at a lower level; at 0.5 the loop escapes on a run of 2^21 samples (exam8) | fixed |
| E15 | chain advice "develop DSD output" without a DAC caveat | topic 08 reports 68 dB for the R26's DSD Direct and advises against it | fixed: README ranking, dsd-dacs §1 |
| E16 | FIR DAC jitter error "much smaller" (dsd-dacs §2) | no figure; computed: 32 dB for 32 taps | fixed |
| E17 | MASH stages "unconditionally stable" (structures §2) | too strong for 2nd-order 1-bit stages | fixed |

## 2. Measurements behind the repairs

E3 measured (exam2): DSD256, 7th order, corner 200 kHz, RPDF ±0.15, 1 kHz sine: at 0.714 (+3.1 dB SACD) the loop
escapes on average after 11 ms; at 0.64 after 10 s; no escape in 213 s at 0.60. Undithered it survives 27 s at 0.74.

exam4 (DSD256): with constant RPDF ±0.15 the 200 kHz loop still shows lines +21..23 dB over the local noise at DC 1e-4/1e-3, and at
0.714 "reset at |v| > 2.5" gives 468 resets/s and 59 dB SNR: the recommended baseline fails its own §1 requirements. Level-adaptive
dither (width ∝ 1 − |u|/0.5) keeps the undithered MSA; 7th order at 120-140 kHz with ±0.3 adaptive has no lines.
exam5: with a real ±1 LSB TPDF, the topic's 7th H∞ 2.0-2.5 stage 1 is unstable at +3 dB SACD (DSD1024, H∞ 2.5: already at 0 dB).
exam5 (words, real ±1 LSB TPDF, DSD1024, stage 1 7th H∞ 1.5): 9 levels with 1st+2nd moment loops: words −203.4, 1-bit −188 dB (15 dB
short). 5 levels in palindromic words (odd moments vanish) with a 4th-order 2nd-moment loop: words −197.5, 1-bit −197.5 dB, noise
modulation 0.6 dB from 1e-5 to 0.5. Unstable at +3 dB SACD. The palindromic + second-moment combination replaces idea 1's greedy scheme.

**Older scripts re-run or checked independently.** Re-run and matching the docs: `val1_janssen`, `val1b_corner_scan`, `exp1b_gain`, `exp3_lv01`. Checked with separate C++ code instead: exp1 (SNR within 0.5 dB, gain 1.70-1.75), exp2 and exp4 (MSA, resets, clamp lock-up, idle tones), exp5 (exam3), exp6 (ultrasonic bands within 0.7 dB), exp7 (all 30 SoX filters: `H∞` equal; short-ramp MSA
within about 0.04 where compared), exp8/exp10/exp12 (superseded by exam5 and exam9). **Not re-run**: `exp5b_cost`, `exp9_transition_density` (its 0.64 transitions per bit confirmed in exam8), `exp11_high_order` (its missing cells probably come from the
corner search described in software doc §4).

## 3. What changed

- New pages: `stability-prediction.md`, `look-ahead-implementation.md`, `word-placement.md`. The baseline design in `own-modulator-path.md` §2 is replaced.
- Settled: Janssen's distortion gain (reproduces); whether moment shaping is known
  (yes: selected symmetric words are Hawksford's, 1988; moment analysis and error feedback are in Craven's 1991 patents; see P19 in section 7).

## 4. Not settled

1. (Closed: Hawksford's 1988 paper is read and does anticipate the claim, section 7, P19.)
2. (Closed.)
3. No simulation used music, the real upsampler or the limiter, and nothing was measured on a DAC. The new baseline is a design to test, not a change to make.
4. The baseline still fails under full-level random steps at DSD256; whether a clipped, upsampled signal comes close enough to matter is untested.
5. Time to failure has no usable theory for our loops (Risbo's formula covers only special chaotic ones); the holds cover at most 95 s per signal.
6. (Closed: the 328-sample limit cycle reproduces, section 7.)
7. Dither placed in an earlier integrator, which Reefman and Janssen prefer for breaking limit cycles, is not tried.
8. (Closed: Craven-style feedback on fixed palindromes is simulated and equals the run-time choice, section 7, P20. Not done: long holds of it.)

## 5. Two later findings (2026-12-22)

(1) Palindromic words are in Craven's US 6,232,899, so the novelty claim is narrowed again; patent text checked here (later: Hawksford had them in 1988, section 7, P19). (2) Loop memory is real in our loops:
`exam10_memory.cpp` shows 18 to 27 dB of change without dither and 0.5 to 2 dB with the baseline's dither. The idle tests in exam4 and exam6 all began from a cleared state and could not have shown it.

## 6. After reading Risbo's thesis properly (2026-12-22)

The docs already rested on the thesis itself, not on second-hand accounts, but on parts of it. It is now read as listed in `sources.md`. Checks: `scripts/exam11_risbo.cpp`, output in `scripts/out/`.

| # | subject | result |
| --- | --- | --- |
| R1 | the criterion as we state it | confirmed (eqs 6.9, 6.15, 6.20). Added: he calls it hard to justify and only approximate, because real quantiser inputs are not Gaussian; we measure the same |
| R2 | our code against his numbers | `A_min`, `S_min`, `F_max` of four designs within 0.02; MSA within 0.01 at 1e-8, 0.04 at 1e-9; working points `K`, `A` of two filters equal to about three digits |
| R3 | the 7th-order predictions | unchanged: no formula changed. Our 140 kHz loop 0.86 predicted, 0.85 with its dither |
| R4 | `max\|NTF\| ≤ 1.8` as his third limit | **wrong**, his limit is on `F_max`, the peak of `\|1 − NTF_K\|`. Fixed. `A_min ≤ 1.4` was also credited to him; it is ours |
| R5 | "unreliable goes with a high `S_min`" | incomplete: `F_max` counts too. Fixed |
| R6 | section numbers | one-norm bound is §7.3, not 7.4; "neither necessary nor sufficient" is §7.3, not 6.6; the remark on order is §6.7. Fixed |
| R7 | "level-fading dither costs nothing" | true only if the loop survives the full dither in silence. Qualified |
| R8 | "the criterion says nothing about dither" | he gives the direction and a one-norm bound with dither. Our extension of the criterion understates the loss, also on his own example. Dithered loops need simulation |
| R9 | how much dither is enough | new: his threshold `\|H(−1)\|`, tested on four loops, holds for rectangular dither within our test |
| R10 | step-back "gives no distortion benefit" | unsupported, replaced by his example |
| R11 | jitter and rise/fall statements taken via Magrath | confirmed at the source, his figures added; his 7 ps equals our formula's 6.9 ps |

## 7. After reading the AES papers of 2001-2006 (2026-12-22)

Read status of each paper is in `sources.md`. Checks: `scripts/exam12_kato.cpp` to `scripts/exam16_hawksford.cpp`, outputs in `scripts/out/`.

| # | subject | result |
| --- | --- | --- |
| P1 | novelty of word placement | narrowed again: symmetric moves from many levels to two are Hawksford's (2001, 2004). Choosing among patterns of equal count, steered by a second-moment loop, is still not found (then; see P19) |
| P3 | pre-correction's origin | confirmed at the first source (May 2002), and described there *more* fully than in the 2003 overview: phase correction (35 dB instead of 20) and cascading |
| P4 | "pre-correction does not correct idle tones" (our judgement) | **wrong**: −145 to −165 dB in the 2002 paper. Fixed |
| P5 | level-fading dither | Norsworthy, 1995, by Angus's account. Credited |
| P6 | "a loop must survive the full dither in silence" | stands for loops without protection; Angus runs far more dither with limiters in the loop. Qualified |
| P7 | two-level dither | tested: no gain over rectangular in our loops. Design unchanged |
| P8 | look-ahead figures | ours agree with Harpe, Janssen and Angus. Cost "2 to 3 orders of magnitude" was too high for few paths: 10 to 600 times. Fixed |
| P9 | where look-ahead's noise gain ends | Kato says a peak gain of 2, Janssen about 2.9; our tree flattens near 3 |
| P10 | our 40-sample limit cycle | **our fault**: the old script rebuilt the filter from recomputed roots. Built as printed it gives their 328 samples, from sample 14,232 |
| P11 | stability criterion | six more published designs, within 0.04 |
| P12 | the debate page | said LV "narrowed the argument"; they did not. Fixed. "Properly dithered" in the Philips paper has a weaker meaning than in LV01; now stated |
| P14 | look-ahead priority | McGrath's patent (priority 1998) has exhaustive block look-ahead before Kato, and covers m-bit outputs. Kato keeps the trellis. "Few-level look-ahead is not in the literature" was wrong. Fixed |
| P15 | Hannigan 2018 against our criterion | same rule (cited to Risbo), same numbers: predicted 0.69 / 0.69, stable 0.78 / 0.78. The "2 dB low" remark comes from testing with a 50 Hz sine (half the band edge); a slow DC ramp ends within 0.03 of the prediction. One printed filter needs more digits than the thesis gives. `scripts/exam14_hannigan.cpp` |
| P16 | Harpe's report, latency chapter | the latency parts had not been read. Small inputs need more history, so our "L = 1024 is ample up to M = 16" was too general: now 1024 / 2048 / 4096 for M = 4 / 16 / 32. `scripts/exam15_history.cpp` |
| P17 | Harpe's "11 %" for M = 2 | we had read it as 11 % of full scale; the figure shows 0.65 to 0.72, so it is relative. Fixed |
| P18 | forum thread on 1-bit processing | no measurements. Gave Sony's correction-path method and a second-hand Philips listening result, both added to `dsd-format-and-processing.md` as category (d), and AES numbers for two gaps |
| P19 | Hawksford 1988, the last word-placement source | **our novelty line falls**: a multi-level shaper with a fixed table of symmetric words, selected among equal-count patterns for matching in-band response. Left as "not found": making that choice at run time by a loop on the second moment. The five tables are rebuilt and rank as in the paper; absolute figures differ. `scripts/exam16_hawksford.cpp` |
| P20 | is the run-time choice worth anything? | no. Craven's route, a fixed table with the known error fed back, gives −188.2 dBc against −188.5 |
| P21 | Angus 2001; Casey and Angus 1993 | Angus's dither argument is now first-hand; its evidence is limited (first-order loop, by eye). Casey and Angus: a filter section in 1-bit form, see `dsd-format-and-processing.md` §5 |

## 8. What this means for topic 06

**New from the AES papers:**
- **Topic 06:** Lipshitz and Vanderkooy confirm, with coherent averaging, that zeros outside the unit circle ("chaos") are worse than dither at equal internal noise [LV02a §5]. They also give the noise penalty: moving a zero from radius 1/r to r raises the whole noise curve by a factor r.
  Reefman and Janssen note that the Gerzon-Craven theorem does not hold in its published form for 1-bit loops [RJ04 §3.2.1]; for topic 06's multi-level shapers it stands.
- **Dither** that shrinks with the signal was proposed by Norsworthy in 1995 (preprint 4103, not read; Angus's account). Angus warns that it may cause audible noise modulation.

**From Risbo's thesis:**
- The thesis is about 1-bit loops. On multi-level quantisers it has only remarks: the usual `Δ²/12` noise [§6.4] and CLANS, which designs multi-bit shapers under a one-norm limit [§7.6]. Nothing in it changes topic 06's bound `1.5‖h‖₁`; his §7.3 uses the same argument with a 1-bit quantiser.
- His improvement, minimising the norm over the gain `K`, must **not** be carried over. It rests on a sign quantiser ignoring the scale of its input; a multi-level quantiser has a fixed step, so `K = 1` and `‖h‖₁` stands as topic 06 uses it.
- High-order loops lose stability abruptly and irreversibly, through a falling quantiser gain, and only a reset brings them back [§6.5]. A clipping multi-level quantiser also has a falling gain, so topic 06's high-order shapers can be expected to behave the same way after a clipped word (our inference).
