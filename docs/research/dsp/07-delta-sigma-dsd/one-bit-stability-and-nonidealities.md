# Stability, overload, idle tones, dither and noise modulation of 1-bit modulators

**Summary.** There is no exact stability theory for 1-bit loops above second order, but there is a good predictor:
Risbo's Gaussian criterion (`stability-prediction.md`), which needs only the NTF. Computed here for
Butterworth-pole, optimal-zero NTFs at DSD64, undithered and on short runs: the maximum stable sine amplitude is about
0.77 at `max|NTF| = 1.3`, 0.50 to 0.76 at 1.5 (falling with order), 0.14 to 0.62 at 1.7, and **zero for order ≥ 4 at 2.0**
(0.004 for order 3). That is a property of this NTF family: CLANS loops with `max|NTF|` 2.0 reach 0.6. Overload must be handled: a state **reset** on `|v| > 2 to 5` recovers within the
burst with the least in-band damage; **clamping** the quantiser input recovers only with a tight clamp and can
lock into a saturated limit cycle otherwise; an **input limiter** at the MSA avoids the problem at the cost of
clipping. Undithered loops show idle tones about 13 dB above the local noise at small DC inputs and 6 dB of
noise modulation; in-loop RPDF dither of ±0.15 removes both in this loop for 6.5 dB more idle noise and about 0.1 of stable amplitude;
dither that fades with level keeps the amplitude.

## Contents
1. What "stable" means and the rules of thumb
2. Theory: what exists (Hein-Zakhor, Risbo, Schreier's invariant sets, Nagahara-Yamamoto, Janssen)
3. Maximum stable amplitude against order and max|NTF| (computed here)
4. Overload: limiters, resets, clipping, order reduction, adaptive NTFs (computed here)
5. Idle tones and limit cycles (LV01 reproduced; computed here)
6. Dither inside the loop and noise modulation (computed here)
7. The format's own limits (Scarlet Book)
8. What this means for our modulator

The [engineering page on noise shaping](../../engineering/noise-shaping.md) already covers the multibit no-overload condition (`u_max = nlev + 1 - ‖h‖₁`) and Lee's rule as
the toolbox states it; this doc extends to the 1-bit case.

---

## 1. What "stable" means, and the rules of thumb

A 1-bit loop is "unstable" when its states grow without bound (or into a large saturated oscillation) and the
output stops tracking the input; the toolbox judges it by the quantiser input exceeding a threshold (`ymax`,
default `nlev + 5`) [DST, scaleABCD]. We use |v| > 100 (a diverging loop passes that within a few hundred
samples; a healthy one stays below about 3).

- **Lee's rule** (W. L. Lee, MIT thesis 1987, via [Sch-slides "The Lee criterion"]): `‖NTF‖∞ ≤ 2`. Schreier:
  not necessary (MOD2 is stable with `‖NTF‖∞ = 4`), not sufficient ("lots of counter-examples"), "but
  `H∞ ≤ 1.5` often works". The toolbox default is 1.5 [DST synthesizeNTF].
- **Order reduction intuition**: MOD3 with a binary quantiser is unstable at zero input [Sch-slides].
- **The `‖h‖₁` criterion** (guaranteed for multibit, `u_max = nlev + 1 - ‖h‖₁`) gives nothing for 1-bit:
  `nlev = 2` and `‖h‖₁ ≥ 1` always [Sch-slides "Inductive proof"]; with CLANS, `‖h‖₁ - 1` is the design variable
  for multibit loops [DST clans].

## 2. Theory: what exists

- **Quasi-linear (describing-function) models**: replace the quantiser by a signal-dependent gain (Ardalan and
  Paulos 1987, via [M96 §2.2.2, ch. 3]); stability then follows from the root locus of the linearised loop as the
  gain varies. Magrath's thesis develops PDF-based and time-average gain estimates and a "stability
  approximation" from NTF power gain [M96 ch. 3]. Janssen finds a constant effective gain 0.735 predicts the
  critically stable corner of his loops to within a few kHz [J10 §12.3.2]. Limits: the gain is itself a function
  of signal and loop; conclusions are only as good as the assumed gain [J10 §12.3].
- **Hein and Zakhor** (*Sigma Delta Modulators: Nonlinear Decoding Algorithms and Stability Analysis*, Kluwer
  1993; IEEE TSP 1993): introduced **K-stability**: a modulator is K-stable for a class of inputs when its states
  stay bounded by K, K to be normalised because scaling the loop filter's input does not change a 1-bit loop's
  behaviour (via [vE99 §5.1]); the paper itself is paywalled.
- **What "unstable" means in practice** (van Engelen's TU/e thesis, 1999 [vE99 §5.1], read in part): a loop with a
  stable loop filter is always bounded (BIBS) and settles into limit cycles; the useful distinction is between
  small **idle patterns** (the input still steers the quantiser) and **large-signal limit cycles** near the loop
  filter's tuning frequency, where the input no longer disturbs the cycle and performance collapses; which one the
  loop falls into depends on the initial state. This is exactly what our loose quantiser-input clamp produced (§4).
  The thesis analyses stability with describing functions and a root-locus search over the quantiser gain
  [vE99 ch. 5, app. B].
- **Chaotic loops** (Risbo; Campbell's Waterloo thesis, 2007, supervised by Lipshitz [Camp07, abstract and
  contents read]): placing loop-filter poles outside the unit circle makes the modulator chaotic (bounded by the
  nonlinear feedback), which breaks tones at an SNR cost [vE99 §4.3]; Campbell proves chaos (Devaney's definition)
  for a multi-bit, non-overloading model when all NTF zeros lie outside the circle of radius two, and gives
  conditions for a uniform steady-state error (variance ∆²/6 with RPDF dither). His results are for the multi-bit,
  no-overload case, not for 1-bit.
- **Risbo** (PhD thesis, DTU 1994/95, "Sigma-delta modulators: stability analysis and optimization"): local
  stability analysis, limit-cycle identification, symbolic dynamics, quasi-linear modelling and loop-filter
  optimisation; his vector quantiser stabilises by stepping back and inverting decisions [Risbo94 ch. 9; Risbo93];
  his tone-free design uses chaotic (unstable-pole) loops ("On the design of tone-free ΣΔ modulators", IEEE TCAS-II
  42(1), 1995 [Risbo95]): a dithered 6th-order loop kept about 9 dB more SNR than a chaotic one of the same total order and stable range, while its tone near fs/2 was 11 dB stronger; both cost 20 to 30 dB against no treatment
  [Risbo94 §8.2, App. A.5-A.6]. The thesis was read again in full where it bears on us; chapter 6 gives the only usable MSA prediction we found, worked out and tested in
  `stability-prediction.md`.
- **Invariant sets**: Schreier, Goodson and Zhang compute convex positively invariant sets, i.e. regions of state
  space the loop provably never leaves for a given input bound [DST findPIS]. Practical only for low order.
- **Nagahara and Yamamoto** (IEEE TSP 60(6), 2012) [NY12, abstract and intro read]: min-max design of an FIR NTF
  (minimise max|NTF| over the band, solved as an LMI by the generalised KYP lemma), plus a stability condition
  for the nonlinear loop with general quantisers expressed as an H∞-norm condition, also an LMI. Their abstract
  claims the min-max design minimises the worst-case reconstruction error. (Category (a) for the theorem,
  untested here for 1-bit DSD.)
- **Look-ahead as stabiliser** (Janssen): a loop that is linear-unstable can be run by a look-ahead quantiser,
  which then produces the noise shaping of the critically stable loop [J10 §12.3]. See
  `look-ahead-and-trellis-modulators.md`.

Status (corrected 2026-12-22): an earlier version said no published result gives the maximum stable input of a high-order
1-bit loop. Risbo's does, approximately: `A_Gauss(MSA) = A_min` [Risbo94 §6.6], within 0.1 for most of 50 loops. What is
missing is a prediction of the time to failure and of dithered loops (extending his model to dither fails, `stability-prediction.md` §4), so simulation and a margin are still needed.

## 3. Maximum stable amplitude (computed here, `scripts/exp2_msa.py`)

DSD64, Butterworth-pole NTFs tuned to `max|NTF| = H∞`, Legendre-optimal zeros in 0..20 kHz. MSA = largest 1 kHz
sine amplitude (bisection, 0.005 resolution) running `2^19` samples with |v| < 100. A = 1 is 100 % modulation,
0.5 the SACD 0 dB level, 0.714 the format's +3.1 dB peak limit. **These figures are undithered and from 0.19 s runs.** A slow DC ramp
gives 0.55 instead of 0.58 (5th, 1.5) and 0.47 instead of 0.52 (7th, 1.5); constant ±0.15 dither lowers them by about 0.1 more.

| order | H∞ 1.3 | H∞ 1.5 | H∞ 1.7 | H∞ 2.0 | corner at H∞ 1.5 (kHz) | ‖h‖₁ at 1.5 | SNR at A=0.5, H∞ 1.5 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2 | 0.999 | 0.999 | 0.999 | 0.999 | 256 | 2.67 | 72.1 |
| 3 | 0.88 | 0.76 | 0.62 | 0.004 | 181 | 3.28 | 91.5 |
| 4 | 0.81 | 0.64 | 0.44 | 0 | 139 | 3.81 | 107.4 |
| 5 | 0.77 | 0.58 | 0.34 | 0 | 112 | 4.26 | 121.1 |
| 6 | 0.77 | 0.55 | 0.27 | 0 | 94 | 4.66 | 132.6 |
| 7 | 0.77 | 0.52 | 0.20 | 0 | 81 | 4.99 | 143.1 |
| 8 | 0.76 | 0.52 | 0.15 | 0 | 71 | 5.28 | (0.496) |
| 9 | 0.76 | 0.50 | 0.14 | 0 | 63 | 5.51 | 160.2 |

DC inputs give nearly the same limits (within 0.03, except 9th order at H∞ 1.7: 0.06). The same NTF shape at DSD256
has the same MSA (0.570 against 0.578 for 5th order at H∞ 1.5): the 1-bit loop sees only the NTF.

Readings:
1. Within this NTF family the MSA depends mostly on `H∞`, and on order as well once `H∞` exceeds 1.5 (0.62 to 0.14 from order 3 to 9 at 1.7).
   Across families the deciding number is `A_min`, not `H∞` (`stability-prediction.md` §3). At 1.5 every order ≥ 5 sits at 0.50 to 0.58:
   **barely the SACD 0 dB level**, well below the +3.1 dB limit (0.714). A modulator that must accept full SACD
   level needs `H∞ ≈ 1.3` (MSA 0.76) at a cost of 7 to 22 dB SNR, or a stabiliser, or look-ahead (MSA 0.89 with
   64 paths for a 5th-order 1.43 loop).
2. At `H∞ = 2` this family diverges even at zero input, because its `A_min` (3.4 to 3.6) is above Risbo's zero-input limit of 2.75.
   Lee's bound is not a guarantee; nor is it a prohibition.
3. Janssen's corners (100 kHz, `H∞` 1.43, MSA 0.67 for his SDM2 [J10 §11.3.2; our 0.668]) are this same trade-off.

## 4. Overload: what to do when the input exceeds the MSA

Options in the literature:
- **Input limiting**: keep the input below the MSA. HQPlayer's manual: "Maximum modulation depth is monitored and
  when necessary limited to 50% to retain best possible output fidelity", and it recommends -3 dB of volume
  headroom with PCM-to-SDM conversion [HQP5man §2.15]. Its designer: "two different kind of limiters. One on the
  input side and another one at output side (to enforce DSD spec compliance)" (Roon forum 2025-02-15 [Roon-JL]).
- **State reset** on detected overload, and **state clipping** (integrator limiting): prevent "self-sustaining
  saturation limit cycles"; both lose state information, so in-band noise rises during the event [M96 §2.5.1].
- **Order reduction**: on overload, drop the higher-order sections and run as a second-order loop until recovered
  (Naus 1991, Thurston 1994, via [M96 §2.5.1]).
- **Adaptive NTF**: switch among NTFs by input level (Yu 1992, six amplitude regions, via [M96 §2.5.1]); Magrath's
  adaptive weighted bit-flipping [M96 ch. 5].
- **Step-back / vector quantiser**: re-encode after detected instability (Risbo [Risbo94 ch. 9], also in [M96 §2.5.2]; Hawksford's
  "step-back in time" [Haw04 §5, read]: at the onset of instability go back some samples, invert that output bit, draw new dither and run on). How often it steps back tracks how close the loop is to failure, so the count
  is a useful warning. With it a loop of 4 integrators and 13 parametric filters at DSD64 stayed under the error of 32-bit PCM up to about 30 kHz with three sines of 0.1, close to instability; DSD128 is recommended instead.
- **Look-ahead** (separate doc).

**Computed here** (`scripts/exp4_overload_tones.py`): 7th order, `H∞ = 1.5` (MSA 0.52), DSD64; a 1 kHz sine at
0.45 with a 3 ms burst at 0.80. In-band error = output minus input through a 20 kHz 8th-order low-pass.

| stabiliser | outcome | events | in-band error before / during / 1-11 ms after (dB re 1) |
| --- | --- | --- | --- |
| none | diverges 0.4 ms into the burst, never recovers | | -117.9 / -5.1 / — |
| input clipper at 0.5 | stable | | -117.9 / -15.7 (the clipping itself) / -118.1 |
| reset when \|v\| > 2 | recovers | 112 resets | -117.9 / **-35.2** / -118.0 |
| reset when \|v\| > 3 | recovers | 101 | -117.9 / -37.0 / -117.9 |
| reset when \|v\| > 5 | recovers | 76 | -117.9 / -29.8 / -118.0 |
| clamp v at ±2 | recovers | 935 clamps | -117.9 / -20.6 / -117.9 |
| clamp v at ±3 | **locks up**: saturated oscillation | 93 286 | -117.9 / -6.8 / -11.3 |
| clamp v at ±5 | locks up | 102 685 | -117.9 / -5.6 / -10.9 |

Readings: (1) a reset is the most benign stabiliser for a short overload, better even than clipping the input,
because the loop keeps tracking the 0.8 signal between resets; (2) clamping the quantiser input is not a
stabiliser unless the clamp is tight (±2): a loose clamp produces exactly the saturation limit cycle Magrath
describes [M96 §2.5.1]; (3) in all recovering cases the loop is back to its normal noise floor within 1 ms.
Limits: one loop, one burst shape, DSD64; resets are audible as clicks if frequent (not tested; only the
in-band error power is measured).

## 5. Idle tones and limit cycles

An undithered loop with a constant or slowly varying input settles into periodic or quasi-periodic orbits; their
spectral lines ("idle tones", "birdies") can fall in band and can be frequency-modulated by the signal [LV01 §2;
M96 §2.4]. Lipshitz and Vanderkooy's 7th-order "Lip7ZP" shaper, undithered with zero input, falls into a
328-sample limit cycle (8.605 kHz fundamental) after about 16 000 samples; 0.0013 Δ p-p of RPDF dither (60.7 dB
below full TPDF) is enough to break it [LV01 §2].

Our reproduction of Lip7ZP from LV01's printed coefficients (`scripts/exp3_lv01.py`): the NTF zeros are where they
say (DC, 4, 12, 20 kHz, just inside the unit circle; max|NTF| 1.40). Undithered with zero input it does fall into
a limit cycle, there a **40-sample** one from sample 5560. **Settled 2026-12-22: their 328-sample cycle reproduces** once the filter is built as they built it, from the printed second-order
sections (`scripts/exam13_aes.cpp` (e)). It starts at sample 14,232 for all 24 orders of the sections (part 1 of their series says "some 14,000" [VL01a §9]). Our older script had recomputed the filter's roots, and those tiny
differences led to the other orbit. From 400 random small initial states 77 ended in the 328-sample cycle, 1 in the 40-sample one, 2 in one of 32, and 320 in none within 200,000 samples.

**Where the tone sits** [VL01a §6-7; LV02a §1]. With a constant input `u` (levels ±1) the idle tone is at exactly `(1 − |u|)·fs/2`, for any order, as long as the noise transfer function has a zero at DC; the authors prove it for first order only. It is a single line, not a
band. Its second harmonic folds down to `|u|·fs`, and that is the line heard in band: 282 Hz at DSD64 and 1.13 kHz at DSD256 for a DC of 1e-4. In our 7th-order loops the strongest in-band line was at `|u|·fs` within 0.1 % in all six cases tried (exam13 (b)). A three-level loop has
its idle tone itself, not only a harmonic, at `|u|·fs`, so in the audio band. A sine input sweeps the tone up and down, and the folded harmonic becomes distortion.
**Subharmonics** [VL02 §3]: undithered loops can also lock to a repeat of 2, 4, 8 or 16 signal periods, at exact input levels only; a very small dither stops it.
**How much dither breaks a cycle:** more than the smallest value the quantiser input takes in that cycle [VL01a §5, §9]. This is the general form of the threshold in `stability-prediction.md` §4. Reefman and Janssen add that in a limit cycle every integrator but the
last must hold one exact value, so dither put into an **earlier integrator** breaks cycles far more efficiently than dither at the quantiser [RJ04 §3.3.2]. They give no figure, and we have not tried it.

**Computed here** (`exp4_overload_tones.py` (b)): 7th order, `H∞ = 1.5`; DC input; tonality = the largest in-band
line divided by the local (513-bin median) noise level; pure noise reads +11 to +13 dB.

| in-loop RPDF dither (p-p) | DC 0 | 1e-4 | 1e-3 | 0.01 | 0.1 | idle in-band noise |
| --- | --- | --- | --- | --- | --- | --- |
| none | +12 | **+26** | **+24** | +14 | +12 | -158.0 dB |
| 0.1 | +12 | +21 | +18 | +12 | +13 | -156.2 |
| 0.3 | +12 | +13 | +12 | +13 | +12 | -151.5 |
| 0.6 | +11 | +12 | +12 | +12 | +11 | -148.8 |

So tones appear for small DC offsets (exactly the situation of a quiet passage with a little DC), not for zero
input in this loop; ±0.15 of RPDF dither removes them.

## 6. Dither inside the loop, and noise modulation

Full TPDF dither (±1 LSB, i.e. ±2 for a ±1 quantiser) makes the error signal-independent but forces the quantiser
into overload: LV01's Lip7ZP needs up to ±4 levels (a 3-bit quantiser); our run uses levels ±1, ±3, ±5 within
`2^17` samples (`exp3_lv01.py`; longer runs reach further). The largest RPDF dither that keeps LV01's 1-bit
quantiser out of overload is 0.17 Δ p-p in their test; in our shorter runs 0.30 to 0.39 Δ (the tolerable amount
falls as the run gets longer, since overload is a rare extreme). Partial dither "prevents limit cycles, reduces
noise modulation, and somewhat reduces audio-band nonlinearities", but cannot linearise fully [LV01 §2]. Norsworthy
(ISCAS 1992; US patent 5,144,308) used digitally generated dither against idle-channel tones, noting that dither
power determines tone suppression and costs noise floor [patent abstracts as indexed; the paper itself is [still to read](../still-to-read.md)].

**More dither by controlling the overload** (Angus 2004 [Ang04, read in full]; levels ±1, one 5th-order DSD64 loop). A two-level quantiser overloads only when its input passes 2, not 1. With any of four protections against that (a limiter on the error among them),
0 dB SACD was reached with rectangular dither of ±0.33 at a limit of 8, but only −41 dBFS SACD at a limit of 2; limits of 4 to 8 are good, more gains nothing. Angus's own addition: when signal plus dither would overload the quantiser, flip the sign of that one dither
sample. That raises the −41 to −6 dBFS, or at a limit of 8 the dither from ±0.32 to ±0.36. Near silence (DC at −56.7 dBFS) idle lines went at ±0.4 rectangular, and already at ±0.3 with **two-level dither**; at −20 dBFS ±0.2 was enough. Overload was judged
0.10 of amplitude (1.4 dB) earlier from the spectrum than from the DC curve: an overload is a click about 50 dB below the signal. These figures need limiters inside the loop; ours have none.

Magrath models one-bit dither as random **bit-flipping** and proposes deterministic and weighted bit-flipping as
cheaper linearisers [M96 ch. 4, 5].

**Dunn and Sandler (JAES 44(4), 1996) [DS96, read: abstract, §4 Table 3, conclusions]** measured the price of
linearising by dither with loops re-optimised for the dither (Butterworth poles, Schreier's optimal zeros, cutoff
searched for maximum SNR at the dithered MSA). "Linearised" = no idle tones in DC-sweep spectra and under 1 dB of
noise modulation (about 1 dB is audible when the floor is above threshold, after Dunn's thesis). Minimum RPDF peak
amplitude and SNR penalty: order 2: 0.4, 4.5 dB; order 3: 0.28, 4.4 dB; order 4: 0.25, 5.3 dB; order 5: 0.2,
4.2 dB; similar for orders 6-7 and roughly independent of OSR; RPDF marginally cheaper than TPDF, single-bit (±a)
dither as good as RPDF at high order; chaos (zeros pushed outside the circle, r > 1.05) needed 66 dB of SNR to do
the same for a 4th-order loop, "far less efficient than dither". Our ±0.15 RPDF result (6.5 dB on an un-reoptimised
loop) sits in the same place. LV01's objection to such results is the criterion: power spectra and DC sweeps, not
synchronous averages, which reveal residual distortion (`one-bit-debate.md`).

**Reefman and Janssen 2003 [RJ03 §4.2.2, §6.1.1]** give the Philips numbers for the same trade on a 3rd-order
loop: RPDF half-width 0.8 linearises at 12 dB SNR cost and stable DC input 0.84 → 0.55; half-width 0.5 is partial.
Their alternative, **sigma-delta pre-correction (SDPC)**, has no stability cost: model the SDM as
`ΣΔ(u) = u + α2·u² + α3·u³ + …`, form `s(u) = u − (ΣΔ(u) − u)` from a first SDM's low-passed output, feed that to
a second, identical SDM; the 2nd harmonic cancels and the 3rd drops to `−2α2²u³`. Measured on their 3rd-order
loop: distortion about 20 dB lower for 3 dB more noise (the first loop's in-band noise is passed on); on slightly
dithered high-order loops "any possible non-ideality occurs at levels below -220 dB". It costs one extra
modulator plus a decimating filter. **Corrected 2026-12-22:** we had judged that it does not touch idle tones. The original paper shows that it does: a DC tone fell from −145 to −165 dB [RJ02, fig. 10], and with a phase-correction
filter the harmonics fall 35 dB instead of 20 in a loop that shifts the signal's phase; our loops do not (`hqplayer-modulators.md` §4).

**Two sources of distortion, and what dither does to each** (Lipshitz and Vanderkooy, parts 1 to 3, read in full). (1) The sweeping idle tone's folded harmonics: strong without dither, and they do not fall with the signal. (2) The quantiser's average curve, which saturates: third
harmonic, falling with the cube of the signal; a cubic model predicts its level and phase [LV02a §4, §6]. Dither removes the first much faster than the second: at −20 dBFS, 0.2 Δ of rectangular dither lowers the 2nd harmonic by 32 dB and the 3rd by 12 dB [VL02 §5].
At full scale **a more aggressive filter lowers the third harmonic more than dither does**: 5th order at 5.5 kHz gives −118.3 dB with a 97 kHz corner and no dither, −111.1 dB with 70 kHz and 0.25 Δ of dither, −108.4 dB with 70 kHz and none [VL01a §5]; we get −118.4, −112.0 and −108.8
(exam13 (c)). But the idle tone was 10 dB weaker in the dithered loop. So corner frequency and dither do different jobs, and a design needs both. Zeros outside the unit circle ("chaos") are worse than dither at equal internal noise [LV02a §5], as Dunn and Sandler found.

**Two-level or rectangular dither?** Tested because Angus found two-level dither to work at a lower peak (exam13 (d), our DSD256 loops, fading rule). At a peak equal to the threshold both clear the lines (12 to 13 dB over the median). Below it, two-level dither gets nearer but not reliably so
(23 to 26 dB at 0.5 to 0.75 times with a 140 kHz corner, 12 to 17 dB at 200 kHz). At equal peak it carries three times the power: 3 dB more noise, and 0.04 to 0.08 less stable range if held constant. So we keep rectangular dither.

**Noise modulation** = in-band noise changing with the signal. LV01: about 10 dB between idle and a full-scale
22.05 kHz tone, undithered; about 2 dB with 0.17 Δ RPDF [LV01 §2, figs 13-14]. Our reproduction of the same test
on Lip7ZP: 8.0 dB undithered, 0.4 dB with ±0.17 RPDF (`exp3_lv01.py`). On our 7th-order loop
(`exp4_overload_tones.py` (c), in-band noise against 1 kHz level):

| level (dB re A=1) | -120 | -100 | -80 | -60 | -40 | -20 | -10 | -6 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| undithered | -157.9 | -158.1 | -157.6 | -153.8 | -153.5 | -152.3 | -152.0 | -151.9 |
| RPDF 0.3 p-p | -151.2 | -151.6 | -151.3 | -151.3 | -150.9 | -150.8 | -150.9 | unstable |

Undithered: 6 dB of noise modulation, with a step between -80 and -60 dB. Dithered: under 1 dB, at the cost of the
idle floor (−6.5 dB) and of stability at -6 dB (the dither eats MSA). Janssen's SA-CD pruned tree removes noise
modulation through its cost function instead, without a dither penalty in stability [J10 §11.3.3].

The designer of HQPlayer states that its "ASDM7EC-ul/light/fast/super modulators are fully dithered, all errors are way below
-300 dB", and that AHM7EC8B is "also fully dithered" (Roon forum, 2025-12-08 [Roon-JL]). The first four are 1-bit loops, for which full
dither in LV01's strict sense is impossible. So "errors" can only mean distortion, not noise: a third-party atlas
puts the idle in-band noise of these modulators far above that (`software-modulators-and-measurements.md` §4) (our reading).

**Loop memory.** A loop whose NTF has a zero exactly at DC keeps the sum of everything it has played, modulo one output step, through digital silence.
Computed (`scripts/exam10_memory.cpp`): undithered 7th-order loops, given one tiny input sample and then silence, change their
noise floor by 18 to 27 dB and show lines up to 46 dB over the median (pure noise: 12). With ±0.15 RPDF the change is 0.5 to 2 dB and no line stands out. An idle test from a cleared state misses this.

## 7. The format's own limits (Scarlet Book, Part 2, Annex D [SB2])

- 0 dB SACD = a sine with peak 50 % of the theoretical maximum DSD level (D.2).
- DSD Modulation Level = `(28 - 2N)/28` over any 28 consecutive bits with N ones; maximum allowed 20/28, which is
  +3.10 dB SACD; "Peak signal levels above +3.10 dB Super Audio CD are not allowed" (D.3.1). Equivalently: in every
  window of 28 bits, between 4 and 24 ones.
- Long-term average modulation level (L-Level, a 258 ms peak-hold then a 64 ms low-pass) at most +1.51 dB SACD
  (D.3.2).
- Levels are measured after a 50 kHz, 30 dB/octave Butterworth low-pass (D.1).

These are format rules for discs, not for DACs, but a modulator feeding DSD DACs that were designed around SACD
should respect them: our 7th-order `H∞ = 1.5` loop's MSA (0.52) is below 20/28 = 0.714 anyway; a look-ahead
modulator that reaches 0.89 must then enforce 20/28 explicitly (the "output side limiter … to enforce DSD spec
compliance" in the HQPlayer statement above).

## 8. What this means for our modulator

1. Pick the NTF by predicted MSA (`A_min`), not by SNR: for headroom to the +3.1 dB SACD limit with a plain Butterworth loop, `H∞` ≤ 1.2 with dither;
   at DSD256 the SNR cost is irrelevant (theory doc §4), so **low `H∞` is nearly free at high rates**.
2. Keep an input limiter at the measured MSA minus a margin, and a state reset on |v| > 2 to 3 as the last line;
   never a loose quantiser-input clamp.
3. Dither inside the loop with a width that fades to zero at half level (±0.15 RPDF at idle): constant dither costs 0.1 of MSA, fading dither none
   (`stability-prediction.md` §4). ±0.15 clears idle tones for corners of 140 kHz or less at DSD256, not at 200 kHz (lines 9 dB over the noise remain).
   Measure tones with small DC offsets, not only at zero input.
4. Measure noise modulation (in-band noise against level). Constant dither gives 1-2 dB, fading dither 3-5 dB, both at −195 dB or lower at DSD256+,
   where it is far below any DAC's floor; the 1 dB target only matters at DSD64.
5. Enforce the 28-bit window rule at the output if the DAC is SACD-derived.
