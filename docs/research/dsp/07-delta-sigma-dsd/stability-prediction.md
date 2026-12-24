# Predicting and measuring the stable range of a 1-bit loop

**Summary.** The maximum stable amplitude (MSA) of a high-order 1-bit loop can be predicted from its NTF alone: Risbo's
Gaussian criterion (1994) needs one number, the smallest noise power gain `A_min` over the quantiser gain. It predicts
the slow-ramp MSA of 50 simulated loops to within 0.1, with a few exceptions near the cliff, and a 2018 thesis uses the same rule. It is an empirical rule: Risbo's own thesis (read in full for these chapters, 2026-12-22) says itself that it cannot be
justified by its derivation. It cannot be stretched to dithered loops (§4). `H∞` alone does not: loops with the same `H∞`
differ widely. A measured MSA is only as good as its test: a short sine flatters a loop, slow DC ramps lower it by up to 0.2,
constant dither lowers it by another 0.1, and near the limit the time to failure falls from minutes to milliseconds within 0.1 of amplitude.

## Contents
1. The Gaussian criterion, with formulas
2. Validation: Risbo's published table, reproduced
3. Prediction against simulation
4. What moves a measured MSA: run length, ramp rate, signal, dither
5. The one-norm bound and "reliability"
6. An independent check (dsd-upsample-rs)
7. How to state and test an MSA (procedure)
8. Limits

Scripts: `examcore.hpp`, `exam1_stability.cpp`, `exam2_baseline.cpp`, `exam4_dither_reset.cpp`, `exam6_baseline2.cpp`, `exam9_checks.cpp`, `exam11_risbo.cpp`, `exam13_aes.cpp`, `exam14_hannigan.cpp`; outputs in
`scripts/out/`. All are software simulations of the modulator alone (category (e)), not measurements of a playback chain.

---

## 1. The Gaussian criterion

Replace the 1-bit quantiser by a gain `K` plus uncorrelated noise `q`. The loop then has a noise transfer function that depends on
`K`: with loop filter `H`, `NTF_K(z) = 1/(1 + K·H(z))` [Risbo94 eq. 6.3]. The **noise amplification** is its power gain for white `q`

    A(K) = ||NTF_K||₂² = Σ h_K(n)²

A 1-bit output has power exactly 1. With a constant input `m` the output's AC power is `1 − m²`, and this must equal `σ_q²·A(K)`.
If the quantiser input is Gaussian, `σ_q²` follows from `m`, which fixes the `A` the loop has to run at [Risbo94 eqs 6.9, 6.15]:

    A_Gauss(m) = (1 − m²) / (1 − m² − (2/π)·exp(−2·[erf⁻¹(m)]²))

`A_Gauss(0) = 1/(1 − 2/π) = 2.75` and it falls towards 1 as `m → 1`. `A(K)` is a convex-looking curve with a minimum `A_min`: the loop
cannot run at less. Stable operation needs `A_Gauss(m) ≥ A_min`, so the prediction is

    A_Gauss(MSA) = A_min        and no stable input at all if A_min > 2.75.        [Risbo94 eq. 6.20]

Computing it takes one impulse response per trial `K` (scan 0.1 to 4 in 2 % steps) and one bisection: milliseconds
(`criteria()` in `examcore.hpp`). Risbo also corrects a common belief: the MSA does not have to fall with order. Any MSA is
available at any order by choosing an NTF with a low enough `A_min`; the price is in-band noise [Risbo94 §6.7, ex. 6.2].

**What he claims for it, and what he does not.** Assumptions: constant input, white `q` uncorrelated with the quantiser input, Gaussian quantiser input. The last one is false, and he says so: the inputs "of real
modulators are often very far from being Gaussian", which makes the criterion "difficult to justify" [§6.6]. His simulated loops ran at a higher `A` than the Gaussian curve allows, and failed before they reached the `A_min` point [ex. 6.3].
We find the same: at small input our 140 kHz loop at DSD256, undithered, runs at `K` 3.85, `A` 2.83 (Gaussian: 2.75), with a quantiser input of kurtosis 2.0 (Gaussian: 3; uniform: 1.8). So the match in the MSA is an observed regularity, not a consequence.
His words on accuracy: "fairly accurate for high-order modulators" [§6.6], somewhat pessimistic where the stable range is small [ex. 6.2], consistent for *fast* ramps [§7.4], "not sufficient and nor necessary" [§7.3], "only approximate" but
"generally fairly precise for reasonably well behaved systems" [ch. 10]. He gives no error figure. His own examples show the spread: three 4th-order loops of equal `A_min` 2.4 (predicted 0.38) failed at 0.44, 0.33 and 0.26 on a slow ramp [ex. 7.2].

## 2. Validation against Risbo's table 6.2

5th-order inverse-Chebyshev NTFs, stop band 1/64 of fs/2. Left of each pair: the thesis; right: our code.

| stop-band attenuation | A_min | MSA, Gaussian | MSA, simulated |
| --- | --- | --- | --- |
| 85.5 dB | 1.76 / 1.76 | 0.69 / 0.69 | 0.69 / 0.69 |
| 105.5 dB | 2.48 / 2.48 | 0.33 / 0.33 | 0.32 / 0.32 |
| 110 dB | 2.73 / 2.73 | 0.08 / 0.08 | 0.13 / 0.06 (0.24 to 0.005 by ramp rate) |

Four of his worked designs, rebuilt from their printed parameters (`scripts/exam11_risbo.cpp`; his / ours):

| loop | A_min | S_min | F_max (§5) | MSA, ramp 1e-8 |
| --- | --- | --- | --- | --- |
| 3rd, optimised (ex. 7.9) | 2.32 / 2.33 | 3.22 / 3.23 | 1.80 / 1.80 | 0.41 / 0.41 |
| 4th, optimised (ex. 7.8) | 2.40 / 2.40 | 3.50 / 3.51 | 1.80 / 1.80 | 0.42 / 0.43 |
| 5th, optimised (ex. 7.9) | 2.40 / 2.39 | 3.50 / 3.52 | 1.79 / 1.79 | 0.37 / 0.37 |
| 8th, inverse Chebyshev (ex. 7.10) | 2.40 / 2.39 | 4.73 / 4.74 | 1.66 / 1.65 | 0.40 / 0.41 at 1e-6; 0.21 / 0.25 at 1e-9 |

The working point agrees too: filter B at almost no input, `K` 1.512 and `A` 3.51 in the thesis, 1.513 and 3.51 here.

**A second published table** (Reefman and Janssen 2004 [RJ04 table 1, §2.2]; Butterworth NTFs at DSD64, undithered; `scripts/exam13_aes.cpp` (a)):

| design | their maximum input | predicted | our DC ramp 1e-6 / 1e-8 |
| --- | --- | --- | --- |
| 5th, 80 kHz | 0.77 | 0.73 | 0.75 / 0.73 |
| 5th, 90 kHz | 0.71 | 0.68 | 0.70 / 0.68 |
| 5th, 100 kHz | 0.66 | 0.63 | 0.67 / 0.63 |
| 5th, 110 kHz | 0.60 | 0.57 | 0.60 / 0.56 |
| 5th, 110 kHz, zeros at 10 and 19 kHz | 0.58 | 0.58 | 0.61 / 0.57 |
| 4th, 150 kHz | 0.57 | 0.54 | 0.59 / 0.56 |

The criterion is at most 0.04 low, and their figures match our fast ramp, so they probably come from short runs (inference).

**A modern cross-check** (Hannigan 2018 [Hann18], a design method built on convex optimisation; read in full; `scripts/exam14_hannigan.cpp`). Their "H2 criterion" *is* Risbo's, cited to him: Gaussian input, and the norm minimised over the
quantiser gain, which they call scale invariance [§3.1.4, 3.1.6]. Their one-norm criterion is §5's bound, minimised the same way. So this is a second user of the same rule, not independent evidence for it; the simulations are independent. Four designs at OSR 32, rebuilt from the printed loop filters (theirs / ours):

| design | A_min | predicted | their test: 50 Hz sine, ours 2^13 samples | our DC ramp 1e-8 |
| --- | --- | --- | --- | --- |
| 4th, H2 (§5.3) | not minimised: < 1.79 / 1.79; minimised 1.77 | 0.69 / 0.69 | 0.78 / 0.78 | 0.65 |
| 5th, `H∞` 1.5 (§5.1) | – / 2.10 as printed | – / 0.53 as printed, 0.59 within rounding | 0.71 / 0.63 as printed, 0.71 within rounding | 0.51 as printed |
| 5th, root locus (§5.2) | – / 1.29 | – / 0.90 | 1.0 / 1.0 | 0.95 |
| 3rd, one-norm (§5.4) | – / 1.07 | – / 0.98; guaranteed 0.68 / 0.68 | 1.0 / 1.0 | 1.0 |
| Toolbox, 5th, `H∞` 1.5 (their reference) | – / 1.98 | – / 0.59 | 0.76 / 0.71 | 0.59 |

The §5.1 filter as printed does not have its stated properties (`H∞` 1.66 instead of 1.5, in-band peak −52 dB instead of −64): three digits are too few so close to z = 1. Among coefficients that round to the same print there is one with exactly 1.50 and −64.0 dB, and it gives their 0.71.

Three things follow:
1. **"The prediction is about 2 dB low" [§5.7] is their test signal, not the criterion.** Their sine lies at half the band edge. It is mostly the signal, less the run length (which the thesis does not give): at `H∞` 1.5 our sine holds 0.71 for 2^13 samples and 0.68 for 2^20, while DC fails at 0.59. Over a family of 5th-order loops with peak gain 1.2 to 1.7 the same kind of sine stays stable 0.07 to 0.16 (about 1 to 3 dB) above the prediction, while a
   slow DC ramp ends within 0.03 of it (0.81 / 0.70 / 0.59 / 0.47 predicted at 1.3 to 1.6; 0.81 / 0.70 / 0.59 / 0.46 found).
2. **Always minimise over K before judging a loop.** The root-locus design has `H∞` 6.1 and `A` 6.6 as written, which looks hopeless, but only because its loop filter is scaled seven times too high. At `K` 0.137 `A` is 1.29, and it is stable almost to full scale. A sign quantiser does not see that scale.
3. **The lowest stable gain is not a predictor.** Designs §5.1 and §5.3 both have their poles inside the circle from `K` = 0.62 up, yet end at 0.51 and 0.65 on the slow ramp.

The thesis has nothing on ramp rate, run length, dither or `F_max`. It concludes that the H2 rule is the best general-purpose one, and that its optimised `H∞` design had about the same peak SQNR as the Toolbox's and a slightly smaller stable range [§5.1, 5.5]: no reason to replace our plain designs.

These are the checks of our simulator against published figures that the topic lacked for stability. (For SNR, `val1_janssen.py`
reruns Janssen's published coefficients: 93.6 and 108.3 dB.)

## 3. Prediction against simulation

Undithered. "Short" = 1 kHz sine, short run (SoX rows: ramp of 1e-6 per sample). "Slow DC" = DC rising by 1e-9 per sample (SoX rows: worst of DC and 1 kHz at 1e-8).
All 30 SoX-DSD filters are in `scripts/out/exam9_checks.out`.

| loop | H∞ | A_min | predicted | short sine | slow DC |
| --- | --- | --- | --- | --- | --- |
| DSD64 3rd, Butterworth | 1.5 | 1.79 | 0.68 | 0.78 | 0.75 |
| DSD64 5th | 1.3 | 1.57 | 0.78 | 0.79 | 0.77 |
| DSD64 7th | 1.3 | 1.59 | 0.77 | 0.77 | 0.75 |
| DSD64 9th | 1.3 | 1.59 | 0.77 | 0.78 | 0.75 |
| DSD64 5th | 1.5 | 2.04 | 0.56 | 0.58 | 0.55 |
| DSD64 7th | 1.5 | 2.09 | 0.54 | 0.53 | 0.47 |
| DSD64 9th | 1.5 | 2.10 | 0.53 | 0.53 | 0.47 |
| DSD64 5th | 1.7 | 2.54 | 0.28 | 0.33 | 0.26 |
| DSD64 7th | 1.7 | 2.64 | 0.20 | 0.27 | **0.07** |
| DSD64 any order ≥ 5 | 2.0 | 3.40-3.65 | **0** | 0 | 0 |
| Janssen SDM2-like | 1.43 | 1.87 | 0.64 | 0.66 | 0.62 |
| DSD256 5th, corner 200 kHz | 1.20 | 1.37 | 0.86 | 0.87 | 0.86 |
| DSD256 7th, corner 200 kHz | 1.28 | 1.59 | 0.77 | 0.77 | 0.75 |
| DSD1024 7th, corner 400 kHz | 1.13 | 1.26 | 0.91 | 0.91 | 0.90 |
| SoX-DSD clans-4, DSD64 | 2.01 | 2.23 | 0.47 | 0.62 | 0.56 |
| SoX-DSD clans-7, DSD64 | 2.07 | 2.19 | 0.49 | 0.62 | 0.59 |
| SoX-DSD sdm-8, DSD256 | 1.45 | 2.00 | 0.58 | 0.60 | 0.52 |
| SoX-DSD clans-6, DSD256 | 1.72 | 1.76 | 0.69 | 0.77 | 0.74 |

Readings:
1. For Butterworth-pole loops of order 5 and up the prediction is within 0.03 of the slow-DC figure at `H∞` ≤ 1.3, but **0.07 too high** for orders 7 and 9 at 1.5
   and 0.13 too high at the cliff (7th at 1.7). For 3rd order and CLANS loops it is 0.03 to 0.1 too low; for SoX's sdm-N loops up to 0.06 too high. A design rule with a 0.1 margin, not a guarantee.
2. **It explains the zero at `H∞` 2.0**: for this Butterworth family `A_min` is then above 2.75. It is not a law about `H∞`. SoX-DSD's CLANS
   loops have `H∞` 2.01-2.07 and a slow-ramp MSA of 0.56-0.59, because their poles give an `A_min` of 2.2.

## 4. What moves a measured MSA

**Ramp rate (time under load).** DSD64 7th, `H∞` 1.5, DC ramp at 1e-6 / 1e-7 / 1e-8 / 1e-9 per sample: 0.563 / 0.522 / 0.499 / 0.468.
Escape is a random event whose rate rises steeply with level, so a slower ramp finds a lower limit.

**Escape time (exam2)**, DSD256 7th, corner 200 kHz, constant RPDF ±0.15, 1 kHz sine:

| amplitude | 0.60 | 0.64 | 0.66 | 0.68 | 0.70 | 0.714 |
| --- | --- | --- | --- | --- | --- | --- |
| mean time to escape | none in 213 s | 10.2 s | 0.62 s | 44 ms | 11 ms | 11 ms |

Undithered, the same loop shows no escape in 27 s up to 0.74 and fails in 94 ms at 0.76. A run of 2^19 samples at DSD256 is 46 ms: it can
pass a loop that fails within a second.

**Dither.** Constant-width RPDF, same loop, slow ramp: MSA 0.758 / 0.728 / 0.685 / 0.646 / 0.567 / 0.380 at 0 / 0.1 / 0.2 / 0.3 / 0.5 / 1.0 peak to peak.
Dither whose width shrinks with the input, `d·max(0, 1 − |u|/0.5)` (the
idea is Norsworthy's, 1995, as Angus reports it [Nors95, secondary; Ang04]), costs nothing here: 0.756 at d = 0.3 and 0.751 at 0.6. **Condition (added 2026-12-22):** the loop must survive the full dither in silence. With triangular
dither of peak 0.32, gone at |u| = 0.5, the loss is at most 0.02 up to `A_min` 2.15, and the loop fails already near zero input at `A_min` 2.54 and 2.64 (`exam11_risbo.out`).
This holds for loops without protection; with limiters inside the loop Angus runs far more dither (`one-bit-stability-and-nonidealities.md` §6).

**The criterion does not predict dithered loops.** Risbo explains the direction: dither lowers the quantiser gain and pushes the loop towards the `A_min` point [Risbo94 §8.2]; he gives no formula. We solved his equations for a
dithered sign (our extension). It gives only a tenth to a half of the real loss: DSD64 7th at `H∞` 1.5 with constant triangular dither of peak 0.32, 0.49 predicted, 0.27 simulated (undithered 0.54 and 0.50). It also misses his own published case, a 6th-order loop with ±0.5
rectangular dither: 0.57 predicted, "approx. 0.35" in the thesis [App. A.5], 0.35 in our slow ramp. So dithered loops must be simulated.

**How much dither removes the idle lines.** The strong tone near fs/2 comes from the 1010 pattern, and in-band lines are its products. That pattern survives until the dither's peak exceeds `|H(−1)|`, which equals `1 − 1/|NTF(−1)|` at the scaling
`K = 1` [Risbo94 ex. 8.4]. He shows this for loop poles inside the unit circle. Ours are on it, so we tested the rule on four loops with fading dither at DC 1e-4 and 1e-3: rectangular dither with a peak of 1.0·`|H(−1)|` brings the largest in-band line down to
12-14 dB over the local median, where noise alone gives 11-14; at half that it is 31-45 dB. The fall is not monotone (15-20 dB came back at 1.25 in three loops). Triangular dither needs 1.25 to 1.5 times, and more in one loop. Two-level dither may need less peak than rectangular: Angus's lines went at ±0.3 against ±0.4 [Ang04], and Dunn and Sandler found single-bit dither as good at high order [DS96]. Not tested here.
The tone near fs/2 itself only falls to −4 to −14 dB. Values: 0.16 for our 140 kHz loop at DSD256, 0.22 at 200 kHz.

**Signal.** 19 kHz and 19+20 kHz tones are tolerated to higher peaks than DC or 1 kHz. Fast wideband steps are the hard case: ±0.714 random steps
held for 5.7 µs drive the DSD256 loops with 140-160 kHz corners over the edge thousands of times in 95 s, while DC, sines and two-tones never do (exam6). An
upsampled, band-limited input is far gentler than such steps, but a hard clipper after the upsampler creates them (§6, reading 3 of the other project).

## 5. The one-norm bound and "reliability"

A guarantee exists but is weak. With `S(K) = ||ntf_K||₁` and `S_min` its minimum, the loop is bounded for inputs up to
`||x̂||∞ ≤ 3 − S_min` [Risbo94 §7.3, eq. 7.11], where `x̂` is the input filtered by `F = 1 − NTF_K` (the same thing at audio frequencies). `S_min` is 2.5 to 5.6 for our loops, so it guarantees little or nothing (0.18 for our 140 kHz loop). Designing for the guarantee is expensive: Hannigan's loop with a guaranteed 0.68 reaches 59 dB of SQNR where the `H∞` design reaches 86 [Hann18 §5.1, 5.4].
With dither of peak `d` it becomes `(S(K) − 1)(1 + K·d) ≤ 2 − ||x̂||∞` [eq. 8.2], weaker still. Its use is as a second design
variable: Risbo calls a loop **unreliable** when its MSA depends strongly on the ramp rate [§3.8, §7.4], and finds this goes with a high `S_min` or a high `F_max`, the peak of `|1 − NTF_K|` over frequency at the `K` that gives `S_min` [eq. 7.13]. One of his unreliable loops had an ordinary
`S_min` of 3.31 but an `F_max` above 2, so `S_min` alone is not enough. His example: an 8th-order loop shows 0.4 at 1e-6
per sample but 0.21 at 1e-9; re-optimised under `A_min ≤ 2.4`, `S_min ≤ 3.5` and `F_max ≤ 1.8` it holds 0.41 at 1e-9 [Risbo94 ex. 7.10-7.11]. (Corrected: we had written `max|NTF|` for his `F_max`.) Our
table agrees: 5th at `H∞` 1.5 (`S_min` 3.2) loses 0.06 from fast to slow ramp, 7th (3.8) loses 0.10, 7th at 1.7 (4.5) loses 0.16.

| loop | A_min | S_min | F_max | inside all three of his limits |
| --- | --- | --- | --- | --- |
| our 7th, 140 kHz at DSD256 | 1.38 | 2.82 | 1.19 | yes |
| our 7th, 400 kHz at DSD1024 | 1.26 | 2.61 | 1.13 | yes |
| DSD64 7th, `H∞` 1.5 | 2.09 | **3.81** | 1.52 | no |

**Random-DC search** (his method, §5.2 and ex. 7.2, with 2,000 random constant inputs but runs of 10⁶ samples instead of 2,000). No failure for our 140 kHz loop with its dither (0 to 0.8). The loop outside
his limits, run undithered, did fail: DSD64 7th 12 times, from DC 0.478. The slow ramp had already put its limit there (0.47).

## 6. An independent check

The open-source `dsd-upsample-rs` project published its own stability study in 2026 (CRFB loops, maximally flat poles, zeros in 20 kHz, 15 s ramps at
DSD256) [dsd-upsample]. Different code and author; same NTF family:

| loop | their DC limit | ours, slow DC (DSD64) | Gaussian |
| --- | --- | --- | --- |
| 7th, H∞ 1.3 | 0.74 | 0.75 | 0.77 |
| 7th, H∞ 1.5 | 0.47 | 0.47 | 0.54 |

Their further findings, which we did not repeat: (1) with full-scale "legal" PCM signals 60 s long, orders 7 and 8 at DSD128 overload where order 6 at `H∞` 1.36 does
not; (2) their shipped default is therefore order 6, `H∞` 1.36, input limit 0.51, at every rate; (3) tones are not the hard case, limited wideband
content is; (4) switching between two NTF coefficient sets by level diverged or added noise.

## 7. How to state and test an MSA

1. Compute `A_min` and the predicted MSA; reject the NTF if the prediction is under target + 0.1.
2. Ramp DC and a 1 kHz sine at 1e-8 per sample or slower, dither on, at least 3 seeds; take the worst.
3. Search random constant inputs below the target as well (§5): a ramp crosses a narrow unstable window quickly, and Risbo found such windows even at small inputs in 3rd-order undithered loops [Risbo94 §5.2].
4. Hold the target level for 2^30 samples (95 s at DSD256) with DC, 1 kHz, 19+20 kHz, a square and random steps, no limiter, no reset; count escapes.
5. State signal, length or ramp rate, dither and threshold next to the figure. |v| > 10 and |v| > 100 gave the same MSA (0.758), so the threshold is not critical.
6. Set the limiter below the result, and place it before the last interpolation filter, so that its corners are smoothed (judgement).

## 8. Limits

The Gaussian criterion is neither necessary nor sufficient [Risbo94 §7.3]. It does not predict dithered loops (§4) and says nothing about time to failure or fast inputs. We tested it on
50 loops of four design families, with `S_min` 2.5 to 4.6 where computed. 
**Time to failure.** The thesis defines an escape rate for chaotic loops (poles outside the unit circle): survivors fall as `exp(−κk)` [§3.5]. It has a closed form, `κ = ln(Λ/2)` with `Λ` the product of the pole radii above 1, only where every
bit pattern is a limit cycle, which is an already unstable loop [§4.3-4.4]; he calls the method unsuited to practical design [ch. 10]. Loops with poles on the circle, like all of ours, have `Λ = 1` and no such formula. So time to failure is still measured, not computed.
