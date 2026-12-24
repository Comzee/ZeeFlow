# Noise shaping: structures, the Gerzon-Craven theorem, and what it allows at each rate

**Summary.** A noise shaper is a feedback loop around the requantiser whose only effect is to multiply the
(dither-made-white) error spectrum by |NTF|². For a monic, causal, stable NTF the log-magnitude integrates to
`Σ ln|outside zeros| ≥ 0` (Gerzon-Craven; the discrete Bode sensitivity integral; Jensen's formula), so noise can only
be moved. From that one identity follow exact ceilings: at 44.1 kHz an unweighted shaper can lower 0-20 kHz noise by at
most 0.1 dB per dB of out-of-band gain, a psychoacoustic shaper by at most the spectral flatness of its weighting (−7 dB
for ITU-R 468, −25 dB for the hearing threshold); at 705.6 kHz −48 dB in-band needs only +2.9 dB out of band. The
optimal weighted FIR shaper of each order is the linear-prediction error filter of the weighting (Kolmogorov-Szegő).

Contents
1. Structures: error feedback, delta-sigma form, integrator chains
2. The error spectrum of a dithered shaper
3. The Gerzon-Craven theorem: statement, proof, and the price of non-minimum-phase zeros
4. Consequence 1: unweighted in-band noise, the exact bound per rate
5. Consequence 2: weighted (psychoacoustic) shaping, the ceiling and the optimal finite-order filter
6. What this means for 44.1/48 kHz versus 8x/16x
7. Limits of the theory
8. Who found what: the optimum when the fed-back noise is counted, and the history

Prerequisites: the [engineering page on noise shaping](../../engineering/noise-shaping.md) (the error-feedback equations, the binomial family table); `quantisation-and-dither-theory.md`.

---

## 1. Structures

### 1.1 Error feedback (EF)
[[engineering page on noise shaping](../../engineering/noise-shaping.md); W97 §5.2; LV01 §1]. The quantiser's total error w (dither included) is filtered by a strictly causal H(z)
and subtracted from the input:

```
v[n] = x[n] − Σ_{k≥1} h_k w[n−k],   y[n] = Q(v[n] + d[n]),   w[n] = y[n] − v[n]
Y(z) = X(z) + NTF(z) W(z),          NTF(z) = 1 − H(z),   n_0 = 1   (monic)
```

H may be FIR (then NTF is FIR, "all zeros") or IIR. The signal transfer function is exactly 1: the shaper never
touches the signal, only the error.

### 1.2 Output-error feedback
A loop can also feed back the *output* error
`e = y − x` instead of w: `v[n] = x[n] − Σ_{k≥1} f_k e[n−k]`. Then `E = W − F E`, i.e. `NTF = 1/(1 + F(z))`: an
all-pole NTF. A one-tap example is `1/(1 + f z⁻¹)`. Any monic NTF = N/D can be built
either way; the choice matters only for numerics and overload behaviour.

### 1.3 The delta-sigma view
A requantising shaper *is* a digital delta-sigma modulator with STF = 1 and a multi-level quantiser. In ΔΣ language
the loop filter L(z) satisfies `NTF = 1/(1 + L)`, so `L = (1 − NTF)/NTF`; zeros of the NTF are poles of L (the
integrators/resonators), poles of the NTF are set by the feedback coefficients [DSToolbox; M96 Ch. 2]. A common form is
a chain of accumulators `s_k[n] = s_k[n−1] + c_{k−1}s_{k−1}[n−1]`,
`s_0 = −e`, output `y = Q(x + Σ s_k + d)` (a cascade-of-integrators feedback structure), with optional resonator
feedbacks that move NTF zeros off DC. Then NTF zeros = eigenvalues of the chain matrix A, NTF poles = eigenvalues of
`A − B·1ᵀ` (derived here).

Pointer: one-bit and few-level ΔΣ (where the quantiser always overloads and stability is empirical) are topic 07's
(`../07-delta-sigma-dsd/`). Everything here assumes a multi-bit quantiser that does not overload.

## 2. The error spectrum of a dithered shaper

With iid TPDF in the loop, Wannamaker's Theorem 5.3 / Corollary 5.3 [W97 p. 116-117] guarantees that the total error
is wide-sense stationary, has a mean and power that do not depend on the input, and has PSD `(Δ²/4)·(2/fs)·|NTF(e^{j2πf/fs})|²` for *any* feedback
filter, despite the fact that past dither re-enters the quantiser input through the loop. The
[engineering page on noise shaping](../../engineering/noise-shaping.md) checked it for third-order loops. Without dither a loop can limit-cycle (`stability-overload-limit-cycles.md` §4).

The corollary's conditions are restrictive for *coloured* dither (see `dither-in-noise-shapers-and-multichannel.md`);
for iid 2RPDF they always hold.

## 3. The Gerzon-Craven noise-shaping theorem

### 3.1 Statement
For a monic (n₀ = 1), causal, stable NTF:

```
(1/π) ∫_0^π ln|NTF(e^{jω})| dω  =  Σ_{zeros z_i with |z_i| > 1} ln|z_i|   ≥ 0
```

with equality iff the NTF is minimum phase (no zeros outside the unit circle; zeros *on* the circle are allowed)
[GC89 as restated in LV04 pp. 211-212 (journal) and M96 Thm 2.2 p. 48; Stuart; derivation below]. Lipshitz and Vanderkooy give it as equal areas above and below
the unshaped level, on a dB axis against linear frequency, for the optimum shaper, which is the minimum-phase one: a non-minimum-phase NTF of the same shape makes more noise.

### 3.2 Proof (Jensen's formula; own write-up of a standard argument)
Put `f(ζ) = NTF(1/ζ)`. Stability puts all poles of NTF inside |z| < 1, so f is analytic in |ζ| ≤ 1 (apart from the
circle itself if zeros lie on it, which are integrable log singularities), with `f(0) = NTF(∞) = n₀ = 1`. Jensen's
formula for f on the unit disc:

```
(1/2π) ∫_{−π}^{π} ln|f(e^{jθ})| dθ = ln|f(0)| + Σ_{zeros ζ_i of f in |ζ|<1} ln(1/|ζ_i|)
```

The zeros of f inside the disc are `ζ_i = 1/z_i` for the zeros z_i of the NTF *outside* the circle. With f(0) = 1 and
the symmetry of |NTF| for real coefficients, the statement follows. ∎ This is the discrete-time form of Bode's
sensitivity integral (the NTF is the sensitivity function of the loop); control theory knows it as the "waterbed
effect" (class a, established; the control-theory name and its discrete version are from memory: unverified citation,
no source read for the control literature).

### 3.3 Three immediate consequences
1. **Total noise always rises.** By Jensen's inequality on (3.1), `(1/π)∫|NTF|² ≥ exp((2/π)∫ln|NTF|) ≥ 1`: the power
   gain `Σ n_k²` is ≥ 1 (0 dB), with equality only for NTF = 1 [[engineering page on noise shaping](../../engineering/noise-shaping.md)].
2. **Area for area.** On a dB-versus-*linear*-frequency plot, the area below 0 dB equals the area above it (minimum
   phase) [M96 p. 48]. Every dB of in-band suppression must be paid for in out-of-band gain over a proportional
   bandwidth.
3. **Non-minimum-phase zeros are pure loss.** A zero at radius ρ > 1 costs `ln ρ` of log-area with no benefit:
   reflecting it inside the circle gives the same |NTF| shape scaled down by 1/ρ, i.e. less noise everywhere. Resonators
   built as `s_j += −g·s_{j+1}[n−1]` around forward-Euler accumulators have eigenvalues
   `1 ± j√(g c)` just outside the unit circle (derived here); a lossless (rotation) resonator would
   put them on it. Lipshitz and Vanderkooy published the same penalty, crediting Gerzon and Craven for the proof: moving a zero from radius 1/r to r
   raises the whole noise curve by the factor r. In 1-bit loops an undithered shaper with such zeros ("chaotic") did worse than a dithered minimum-phase one at equal
   internal noise, as Norsworthy had found before them. They call resonators with zeros on the line z = 1 non-optimal for that reason [LV02a §5].

## 4. Consequence: unweighted in-band noise, the exact bound per rate

Let the band be 0…B, `ω_B = 2πB/fs`, and suppose `|NTF| ≤ G` above B. Minimum phase gives
`∫_0^{ω_B} ln|NTF|² = −∫_{ω_B}^{π} ln|NTF|² ≥ −(π − ω_B) ln G²`, and Jensen turns the in-band mean of the log into a
bound on the in-band mean power. Equality needs |NTF|² constant in band and equal to G² out of band (an ideal,
infinite-order "two-level" shaper). In dB (derived here; computed in `scripts/ntf_design_sweep.py` Part 1):

```
S_min(G) = −((π − ω_B)/ω_B) · G_dB = −((fs/2 − B)/B) · G_dB        (in-band power re unshaped, dB)
G_min(S) = −S · B/(fs/2 − B)                                         (least out-of-band gain for in-band S)
```

| fs | (fs/2−B)/B | S_min at G = 6 dB | at 16 dB | G_min for S = −20 dB | for −48 dB | ideal power gain at −48 dB |
|---|---|---|---|---|---|---|
| 44.1k | 0.1025 | −0.6 | −1.6 | 195 dB | 468 dB | 458 dB |
| 48k | 0.200 | −1.2 | −3.2 | 100 | 240 | 232 |
| 88.2k | 1.205 | −7.2 | −19.3 | 16.6 | 39.8 | 37.2 |
| 96k | 1.400 | −8.4 | −22.4 | 14.3 | 34.3 | 31.9 |
| 176.4k | 3.410 | −20.5 | −54.6 | 5.87 | 14.1 | 13.0 |
| 192k | 3.800 | −22.8 | −60.8 | 5.26 | 12.6 | 11.6 |
| 352.8k | 7.820 | −46.9 | −125.1 | 2.56 | 6.14 | 5.62 |
| 384k | 8.600 | −51.6 | −137.6 | 2.33 | 5.58 | 5.10 |
| 705.6k | 16.64 | −99.8 | −266.2 | 1.20 | 2.88 | 2.63 |
| 768k | 18.20 | −109.2 | −291.2 | 1.10 | 2.64 | 2.41 |

Readings (class e, derived and computed here):
- **At 44.1/48 kHz an unweighted shaper gains almost nothing.** The 2.05 kHz above 20 kHz is too small to dump noise
  into: even a +20 dB out-of-band gain buys only 2 dB in band. This is why every 44.1 kHz shaper is *psychoacoustic*
  (it moves noise within the band, §5).
- **At 4x the trade is roughly 1:3.4, at 8x 1:8, at 16x 1:17.** At 705.6 kHz an ideal shaper reaches −48 dB in band
  with a flat +2.9 dB out-of-band gain and a total power gain of 2.6 dB (`high-rate-shaper-design.md` §3 shows how close finite orders
  get).
- The bound is for the *mean* in-band power. A shaper can do far better at low frequencies at the cost of the band
  edge; the bound still caps the average.

## 5. Weighted (psychoacoustic) shaping: the ceiling and the optimal filter

### 5.1 The ceiling
Minimise the weighted noise `∫_0^{ω_B} W(ω)|NTF|² dω` under the Gerzon-Craven constraint. By the same
Lagrangian/Jensen argument the optimum is `|NTF|² = λ/W` in band and G² out of band, and the weighted-noise gain over
an unshaped error is (derived here):

```
gain = [ geomean_band(W) / arithmean_band(W) ] · G^{−2(π−ω_B)/ω_B}
```

The first factor is the *spectral flatness* of the weighting: the more unequal the ear's sensitivity across the band,
the more a shaper can gain. This is Gerzon and Craven's 1989 result as it is usually summarised (the theorem is quoted
via [M96]; the 1989 preprint itself was not obtained: [still to read](../still-to-read.md)).

Computed here (`scripts/weighted_shapers_44k.py`, `.out`), 0-20 kHz band:

| Weighting | flatness (G = 0 dB) | 44.1k, G = 20 dB | 48k, G = 20 dB |
|---|---|---|---|
| ITU-R 468 | −7.3 dB | −9.4 | −11.3 |
| A-weighting | −1.4 dB | −3.4 | −5.4 |
| inverse hearing threshold (Terhardt approximation, capped at 90 dB SPL) | −24.8 dB | −26.9 | −28.8 |

The threshold-based figure is the relevant one for "how audible is the noise floor in a quiet room", the criterion of
Lipshitz-Vanderkooy-Wannamaker and Wannamaker [LVW91, W92: abstracts only], and the ceiling depends heavily on how the
weighting is treated above 16 kHz (the threshold rises steeply there; the cap is my choice, class f).

### 5.2 The optimal finite-order filter is a linear predictor
Minimising `(1/π)∫W|NTF|²` over FIR NTFs of order N with n₀ = 1 is exactly the normal equations of linear prediction
for a process whose PSD is W: `R n = J e₀` with `r_k = (1/π)∫W cos kω dω` (derived here; it is the method De Koning
and Verhelst published as "a simple least squares problem" [DKV01, DKV02: abstracts only]). Properties that follow from
prediction theory (class a):
- the solution is minimum phase (prediction-error filters of a positive-definite Toeplitz system are);
- the minimum J_N decreases with N to `exp((1/π)∫ln W)` (Kolmogorov-Szegő), which is **exactly the Gerzon-Craven
  ceiling of §5.1**: the two results are one theorem seen from two sides.

Computed here (`scripts/lpc_optimal_shapers.py` (b), 44.1 kHz, threshold weighting):

| Order N | LS-optimal weighted gain | its H∞ | best published set of similar order (same weighting) |
|---|---|---|---|
| 2 | −9.4 dB | 10.3 dB | – |
| 3 | −11.3 | 14.4 | – |
| 5 | −16.5 | 23.1 | Lipshitz 5-tap: −9.4 dB at 19.4 dB H∞ |
| 9 | −23.3 | 38.6 | F-weighted 9-tap: −11.4 at 27.0; improved-E 9: −12.3 at 31.8 |
| 12 | −27.0 | 49.0 | – |
| 20 | −30.8 | 66.2 | Shibata 20: −15.4 at 32.9; high-Shibata 20: −17.1 at 38.3 |

The published sets were designed for other weightings (Fielder's modified E, F-weighting, Shibata's own), so this is
not a ranking of them, only a check that the LS method reaches what the theory promises. Unconstrained LS designs grow
huge H∞ (the threshold weighting makes noise at 18-20 kHz nearly free); a practical design adds an out-of-band weight
or an explicit H∞ constraint (Nagahara-Yamamoto's LMI form [NY12], §5 of `high-rate-shaper-design.md`).

### 5.3 The 44.1 kHz shapers in one table
Computed here (`weighted_shapers_44k.out`; NTF = 1 − Σc_j z^{−j−1} from SoX's coefficient tables [SoX]):

| Shaper (44.1k) | power gain | H∞ (at) | 468-weighted | A-weighted | threshold-weighted | unweighted in-band |
|---|---|---|---|---|---|---|
| Lipshitz 5-tap | 12.2 dB | 19.4 dB (22.05k) | −3.4 | +4.2 | −9.4 | +9.9 |
| F-weighted 9-tap | 18.4 | 27.0 | −4.5 | +8.4 | −11.4 | +14.8 |
| modified-E 9-tap | 7.6 | 13.9 | −4.3 | +1.2 | −10.7 | +5.9 |
| improved-E 9-tap | 23.1 | 31.8 | −3.3 | +12.9 | −12.3 | +19.4 |
| Shibata 20-tap | 24.2 | 32.9 (19.4k) | −2.8 | +16.5 | −15.4 | +22.9 |
| high-Shibata 20-tap | 29.2 | 38.3 (20.0k) | +0.3 | +20.3 | −17.1 | +27.0 |
| Gesemann IIR 4 | 14.0 | 20.0 | −6.8 | +6.7 | −14.0 | +12.5 |

Reading: every psychoacoustic shaper *raises* the unweighted in-band noise (by up to 27 dB) and the total power (by up
to 29 dB) to lower the threshold-weighted noise by 9-17 dB. At 24 bits the floor is far below audibility with or without this trade; at 16 bits the floor can reach the threshold, and there the trade acts. A-weighting makes all of them look worse than flat: A is
the wrong yardstick for near-threshold noise.

## 6. 44.1/48 kHz versus 8x/16x

| | 44.1/48 kHz | 352.8k-768k |
|---|---|---|
| Room outside the band | 2-4 kHz | 156-364 kHz |
| What an unweighted shaper can do | ≈ nothing (0.1-0.2 dB per dB of G) | almost anything (−48 dB for +2.9 dB at 705.6k) |
| What a shaper is for | perceptual: put the noise where the ear is deaf, *inside* the band | move the noise out of the band entirely |
| Right design criterion | weighted noise vs threshold (§5) | in-band noise *target* met at minimum total power, H∞ and ‖h‖₁ (headroom, DAC activity) |
| Psychoacoustic weighting at the high rate | – | unnecessary: once the in-band floor is far below any analogue floor, weighting it changes nothing measurable |

This is the central design fact for an upsampling player: **at 8x/16x the binding constraints are out-of-band ones**
(total ultrasonic power, peak error and therefore headroom, and how many DAC codes the noise toggles), not in-band
noise. `high-rate-shaper-design.md` works this out; `word-length-and-the-dac.md` shows what the DAC makes of it.

## 7. Limits of the theory
- Linear model: valid only while the quantiser does not overload (multi-bit, headroom ≥ 1.5‖h‖₁ LSB with TPDF;
  `stability-overload-limit-cycles.md`).
- The bounds are on spectra of a stationary error; they say nothing about the DAC's response to that error (glitches,
  inter-symbol interference, slew, intermodulation of the ultrasonic noise in the analogue stages).
- Arithmetic: below about −330 dBFS (in-band) double-precision rounding inside the loop is the floor (the [engineering page on noise shaping](../../engineering/noise-shaping.md)
  caveat); all shapers discussed here stay far above it except the highest-order binomials.
- The psychoacoustic ceilings depend on the weighting, which is a model of the threshold of a *single* noise in
  silence; masking by music (Sony SBM's adaptive approach) changes the target continuously (`psychoacoustic-shapers.md`).

## 8. Who found what
The first version credited the whole theory to the audio literature of 1989.

| Year | Step | Source |
|---|---|---|
| 1954 | error of one sample fed back into the next, before the quantiser | Cutler, US 2,927,962 [Cut54] |
| 1962 | the feedback filter chosen to minimise noise in a band; slight oversampling buys a large reduction ("25 percent increase in the sampling rate … 95 percent reduction in the mean-square quantizing error") | Spang & Schultheiss [SS62] (abstract) |
| 1989 | the log-integral theorem stated for audio requantising, with weightings | Gerzon & Craven [GC89] |
| 1991-92 | weightings from the hearing threshold | Lipshitz, Vanderkooy, Wannamaker [LVW91; W92] |
| 2008 | the optimum when the loop's own fed-back noise uses up quantiser range | Derpich, Silva, Quevedo, Goodwin [Der08] |
| 2016 | the same optimum in one parameter, with finite-order approximations | Ohno et al. [Ohno16] |

**The one-parameter optimum.** Let p(ω) be the weighting applied to the output error. Minimising the weighted noise at a given total noise power gives
(Ohno et al., Theorem 1 [Ohno16]; the same family appears in [Der08]):

```
|NTF(ω)|² = θ² / (p(ω)² + α),      θ² = exp( mean over ω of ln(p² + α) )
```

α = 0 is the Gerzon-Craven filter 1/p. A large α flattens the NTF. With p = 1 in the band and a small constant outside, it is the two-level NTF of §4.
This matters for a coarse quantiser, where noise that returns through the loop costs signal range. For 16 to 24 bits the fed-back noise costs a few LSB of headroom, so α is not set by
range; it becomes the knob for ultrasonic power. The linear-prediction filters of §5.2 with a floor added to the weighting are the FIR versions of this
family, so they are exact optima for their order (`optimal-high-rate-shapers.md` §3 uses them that way).
Min-max designs with a guaranteed no-overload bound (an ℓ₁ condition, our 1.5‖h‖₁) are in [Ohno17].
