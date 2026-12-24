# The linear model of a delta-sigma modulator, the SQNR laws, and where they fail

**Summary.** A delta-sigma modulator (SDM) is a quantiser inside a feedback loop; the linear model replaces the
quantiser by an additive error and gives the signal and noise transfer functions (STF, NTF) and the in-band noise
laws. For a 1-bit quantiser the model has one free parameter it cannot fix by itself, the quantiser's effective
gain; with that gain measured from simulation it predicts in-band noise to within 1 to 2 dB, without it the plain
model is 6 to 7 dB pessimistic (computed here). The textbook MODN law (all zeros at DC) is unusable for 1-bit above
order 2; realisable 1-bit NTFs (max|NTF| about 1.5) give 72 to 160 dB at DSD64 for orders 2 to 9, and the 20 kHz
SNR stops being the design limit from DSD256 up: the double-precision floor of a software modulator (about
-310 to -320 dB noise in 20 kHz) is reached at DSD512 with order 8 and above.

## Contents
1. The loop and its two transfer functions
2. The linear model, and the 1-bit quantiser's gain
3. The SQNR laws: MODN, optimised zeros, realisable 1-bit NTFs
4. Worked numbers, DSD64 to DSD1024, orders 2 to 9 (computed here)
5. Information-theoretic ceiling
6. Where the linear model fails
7. What this means for our modulator

Related: the [engineering page on noise shaping](../../engineering/noise-shaping.md) has the Gerzon-Craven noise-shaping theorem, the `(1-z^-1)^N` family, its norms and the
multibit no-overload headroom; this file does not repeat them. Structures and NTF design are in
`structures-and-ntf-design.md`; stability in `one-bit-stability-and-nonidealities.md`.

---

## 1. The loop and its two transfer functions

Generic single-loop modulator [Sch-slides "Generic single-loop"; DST §realizeNTF]: a linear loop filter with two
inputs (the signal `U` and the fed-back output `V`) produces the quantiser input `Y`; the quantiser produces
`V = Y + E`, `E` the quantisation error. In the slides' sign convention `Y = L0·U + L1·V`, so

```
V = STF·U + NTF·E,      NTF = 1 / (1 - L1),      STF = L0·NTF
L1 = 1 - 1/NTF,         L0 = STF / NTF                         (inverse relations)
```

(Writing the feedback with a minus sign, `Y = L0·U - L1'·V`, gives `NTF = 1/(1 + L1')`; same thing.)

Symbols: `z` the delay variable at the modulator rate `fs`; `fB` the signal band edge; `OSR = fs/(2 fB)`.

Causality forces `NTF(∞) = 1`, i.e. the first sample of the NTF impulse response is `h(0) = 1`: the quantiser
cannot correct the error it is making right now, only future samples [Sch-slides "NTF synthesis"]. This is why a
realisable NTF is written monic, `NTF(z) = Π(z - z_i) / Π(z - p_i)`.

**A DD modulator is fixed by its NTF and STF alone.** For a digital-to-digital modulator (our case: PCM in, DSD
out) every structure with the same `L0, L1` produces the same output sequence in exact arithmetic, because the
quantiser input is `Y = L0·U + L1·V` whatever the internal states are. With `STF = 1` this is the
"error-feedback" form `y[k] = u[k] + Σ_{i≥1} h(i)·e[k-i]` [Sch-slides "Inductive proof"; LV01 Fig. 3 shows the
same equivalence between the noise-shaper and sigma-delta topologies]. Our simulator uses this form with the NTF as
monic second-order sections; it reproduces a brute-force convolution of the NTF impulse response to 3e-13 for the
same error sequence (computed here, `scripts/sdmcore.c`, checked in a debug run). The structure matters only for
finite-precision arithmetic, for state clipping and resets (which are structure-specific nonlinear fixes), and in
hardware for scaling.

## 2. The linear model, and the 1-bit quantiser's gain

The linear model treats `E` as white, uniform over one step `Δ`, independent of the signal:
`σ_e² = Δ²/12`. With levels spaced `Δ = 2` (the toolbox convention, levels ±1, ±3, …) `σ_e² = 1/3`.

For a multi-bit quantiser that never overloads and is TPDF-dithered this model is exact in its first and second
moments (the [engineering page on dither](../../engineering/dither.md); [LV01 §1]). For a **1-bit** quantiser it is not even well defined: `sign(Y)` is
unchanged if `Y` is scaled by any `c > 0`, so the loop filter `L1` and `c·L1` give the same bitstream, while the
linear model would predict two different NTFs, `1/(1 - L1)` and `1/(1 - c·L1)`. The usual repair is an effective
gain `k`: model the quantiser as `V = k·Y + E'` with `E'` uncorrelated with `Y`. The least-squares gain is
`k = E[V·Y]/E[Y²]`. The realised noise transfer is then

```
NTF_k = NTF / (k + (1 - k)·NTF)                                 (derived here by substitution)
```

which in the signal band (where `|NTF| << 1`) is `≈ NTF / k`.

**Computed here** (`scripts/exp1b_gain.py`; 1-bit, Butterworth-pole NTFs with max|NTF| = 1.5 and Legendre-optimal
zeros, DSD64, 1 kHz sine, `N = 2^20`, our error-feedback scaling):

| order | amplitude | k | var(E') | measured in-band noise | plain model (σ²=1/3, k=1) | k-model |
| --- | --- | --- | --- | --- | --- | --- |
| 3 | 0.5 | 1.73 | 0.287 | -100.6 dB | -93.9 dB | -99.3 dB |
| 5 | 0.5 | 1.71 | 0.288 | -130.1 | -123.3 | -128.5 |
| 5 | 0.01 | 1.88 | 0.295 | -131.5 | -123.3 | -129.2 |
| 7 | 0.5 | 1.70 | 0.288 | -152.1 | -145.3 | -150.6 |
| 9 | 0.5 | 1.70 | 0.289 | -169.3 | -162.3 | -167.5 |
| 9 | 0.01 | 1.89 | 0.292 | -169.7 | -162.3 | -168.4 |

Reading: the plain model is 6.7 to 7.4 dB pessimistic for every order; the `k`-model brings it to within 1.1 to
2.3 dB. `k` depends on the signal (1.70 at amplitude 0.5, 1.89 near idle), which is one face of **noise
modulation**: the in-band noise of a 1-bit modulator moves with the signal by about 1 to 1.5 dB here even
without overload. `k` also depends on the arbitrary scale of the realisation: Janssen, with CIFF loop filters
scaled differently, finds that an effective gain of 0.735 predicts where his look-ahead modulators become
critically stable [J10 §12.3.2]. Only the realised NTF, not `k` itself, is physically meaningful.

Validation of the simulator against published numbers:
- Janssen's 5th-order loop filters "SDM1" (Butterworth prototype, 100 kHz corner, all zeros at DC) and "SDM2"
  (same, plus resonators at 12 and 20 kHz) [J10 app. B]: our equivalent NTFs (exact 100 kHz Butterworth poles,
  max|NTF| = 1.435) give SNR 99.3 dB and 113.9 dB for a 1 kHz sine at amplitude 0.5; Janssen plots 96 to 98 dB and
  112.5 to 114.5 dB for the same test [J10 figs 11.1, 11.2]. Rebuilding SDM1 from his four-digit published
  coefficients instead gives 93.6 dB: the 1-significant-digit last coefficient (b5 = 0.0004) moves the in-band NTF
  enough to cost 6 dB (computed here, `scripts/val1_janssen.py`, `scripts/val1b_corner_scan.py`).
- Our pole synthesis reproduces the toolbox's `synthesizeNTF(5,32,1)` example [DST p. 5]: poles
  `(z-0.7756)(z²-1.6126z+0.6649)(z²-1.7988z+0.8572)` against the toolbox's
  `(z-0.7778)(z²-1.613z+0.6649)(z²-1.796z+0.8549)`, both max|NTF| 1.5, in-band rms gain -65.8 dB for both
  (computed here, `exp1b_gain.py`).

## 3. The SQNR laws

**MODN** (`NTF = (1 - z^-1)^N`, all zeros at DC). With `|NTF(e^{jω})|² = (2 sin(ω/2))^{2N} ≈ ω^{2N}` in band:

```
IQNP = ∫_{-fB}^{fB} |NTF|² σ_e² df/fs ≈ σ_e² · π^{2N} / ((2N+1)·OSR^{2N+1})          [Sch-slides "Predicted performance"]
SQNR_peak = 10log10(A²/2) - 10log10(IQNP)
```

so each doubling of OSR gains `6N + 3` dB. For a 1-bit quantiser and `N ≥ 3` this law is fiction: MODN3 with a
binary quantiser is unstable even with zero input [Sch-slides "Simulation of MOD3-1b"], because
`max|NTF| = 2^N`.

**Optimised zeros.** Spreading the zeros over the band minimises `∫|NTF|²`; in the small-angle approximation the
optimal normalised zero positions are the roots of the Legendre polynomial `P_N` (the [engineering page on noise shaping](../../engineering/noise-shaping.md) gives the
values). The SQNR gain over all-at-DC is [Sch-slides "Solutions up to order = 8"]:

| order | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| gain (dB) | 0 | 3.5 | 8 | 13 | 18 | 23 | 28 | 34 |

Each resonator pair needs feedback around two integrators; with one delaying and one non-delaying integrator (an
LDI loop) the poles of the pair are exactly on the unit circle, `cos θ = 1 - g/2`, whatever `g`; with two delaying
integrators they are at `z = 1 ± j√g`, slightly outside [Sch-slides "Topological implication"]. Janssen's
resonator coefficients 0.0007 and 0.0020 at 2.8224 MHz give 11.9 and 20.1 kHz by the LDI formula (computed here).

**Realisable 1-bit NTFs.** Poles are added to hold `max|NTF| = H∞` down (Lee's rule of thumb, §1 of the stability
doc). The in-band noise then depends on order, OSR and `H∞`; there is no closed form, but for fixed `H∞` the slope
against OSR stays close to the MODN slope minus a constant (table below).

## 4. Worked numbers (computed here, `scripts/exp1_sqnr_table.py`)

DSD rates: DSD64 = 64 × 44.1 kHz = 2.8224 MHz; DSD128 5.6448; DSD256 11.2896; DSD512 22.5792; DSD1024 45.1584 MHz
(the 48 kHz family is 3.072 … 49.152 MHz). OSR is quoted for a 20 kHz band.

Columns: MODN law at amplitude 0.5 (σ² = 1/3); the linear model (σ² = 1/3, k = 1) of a realisable NTF with
`H∞ = 1.5`, Butterworth poles and Legendre zeros; the corner frequency of that NTF; the simulated 1-bit SNR of
the same NTF (1 kHz sine, 20 Hz to 20 kHz, amplitude 0.5, or 0.25 where 0.5 was unstable, marked *).

| rate | order | corner kHz | MODN law | linear, H∞ 1.5 | **simulated** | THD |
| --- | --- | --- | --- | --- | --- | --- |
| DSD64 | 2 | 256 | 75.3 | 66.0 | **72.1** | -80 |
| DSD64 | 3 | 181 | 103.8 | 84.9 | **91.5** | -103 |
| DSD64 | 4 | 139 | 131.9 | 100.7 | **107.4** | -117 |
| DSD64 | 5 | 112 | 159.8 | 114.2 | **121.1** | -130 |
| DSD64 | 6 | 94 | 187.5 | 126.0 | **132.6** | -145 |
| DSD64 | 7 | 81 | 215.2 | 136.3 | **143.1** | -152 |
| DSD64 | 8 | 71 | 242.8 | 145.3 | **145.8*** | -162 |
| DSD64 | 9 | 63 | 270.3 | 153.3 | **160.2** | -167 |
| DSD128 | 5 | 225 | 192.9 | 147.3 | **154.0** | -161 |
| DSD128 | 7 | 162 | 260.3 | 181.4 | **187.8** | -193 |
| DSD256 | 3 | 724 | 145.9 | 127.0 | **133.0** | -139 |
| DSD256 | 5 | 449 | 226.0 | 180.4 | **186.9** | -191 |
| DSD256 | 7 | 324 | 305.5 | 226.5 | **226.6*** | -237 |
| DSD512 | 5 | 898 | 259.1 | 213.5 | **220.1** | -221 |
| DSD512 | 7 | 647 | 350.6 | 271.6 | **271.8*** | -281 |
| DSD512 | 9 | 506 | 441.9 | 324.7 | **303.4*** (floor) | -312 |
| DSD1024 | 5 | 1795 | 292.2 | 246.6 | **252.6** | -252 |
| DSD1024 | 7 | 1295 | 395.8 | 316.8 | **305.6*** (floor) | -316 |

(The script prints all 40 rows and writes them to `/tmp/dsd-build/exp1.tsv`.)

Readings:
1. The MODN column is 40 to 110 dB above anything a 1-bit loop delivers; it is the multibit ceiling, not a DSD
   number.
2. With `H∞` fixed the realisable NTF gains about 15 to 16 dB per extra order at DSD64 and about 6N+3 dB per OSR
   doubling minus a few dB, so DSD256 with a 5th order (187 dB) already beats DSD64 with a 9th (160 dB).
3. **The 20 kHz SNR is not the design limit at DSD256 and above.** The `H∞ = 1.5` corner then sits at 0.3 to
   1.8 MHz, so in-band noise is 190 to 300 dB down, far below any DAC (about -125 to -130 dB analogue floor,
   topic 08) and below the 24-bit PCM source. What constrains a DSD256+ modulator is the ultrasonic noise it puts
   into 20 kHz to 1 MHz (see `dsd-format-and-processing.md` §5) and its stability margin, not its in-band SNR.
4. **The double-precision floor.** From DSD512 order 8-9 and DSD1024 order 7 up, the simulated SNR stops at
   300 to 306 dB with the signal at -15 dB, i.e. a noise floor near -320 dB in 20 kHz: the rounding noise of
   double-precision arithmetic in the loop (about 2^-53 relative, white over the whole band) and of the FFT. A
   software modulator cannot be measured, or matter, below that; it is also an existence proof that
   double-precision state is enough for any 1-bit modulator at any DSD rate (computed here).
5. Amplitude 0.5 is the SACD 0 dB reference (50 % modulation) [SB2 Annex D.2]; several designs at `H∞ = 1.5` are
   not stable there (8th order at DSD64, 7th and up at DSD256+): `H∞` must come down, or the stabiliser must act
   (stability doc).

## 5. Information-theoretic ceiling

A 1-bit stream at `fs` carries at most `fs` bits per second. Janssen [J10 §12.5] uses the Shannon-Hartley capacity
`C = B·log2(1 + S/N)` to bound the SNR: at DSD64 (`C` = 2.8224 Mbit/s) the full-band SNR cannot exceed 4.77 dB;
if all of the capacity could be spent on a 22.05 kHz band, 385 dB would be possible, 425 dB in 20 kHz ("70-bit
PCM"). His ninth-order pruned-tree look-ahead modulator reaches 190 dB, 44.7 % of the capacity; he extrapolates
a 14th-order loop (critically stable corner 102 kHz) to about 290 dB. He concludes the practical limit is
computation for stabilisation, not information, and that 150 dB (sixth order look-ahead) is enough for any
recording chain, 120 to 130 dB (fifth order) for the usual one [J10 §12.5, §12.6]. (Category (a) for the bound,
(b) for his simulated SNRs, (f) for "enough".)

Same bound at higher rates (computed here from the same formula, `C = fs` bit/s into 20 kHz:
`SNR_max = 10log10(2^(fs/B) - 1)`): DSD256 gives 1700 dB, so capacity is never the issue above DSD64.

The mathematical literature states the same ceiling as a decay rate. With oversampling ratio λ, 1-bit schemes can
reach a worst-case reconstruction error `O(2^(-rλ))`; information-entropy arguments force `r < 1`, and the best
known constructions (greedy quantiser, "minimally supported" feedback filters whose optimum relates to the zeros
of Chebyshev polynomials of the second kind) reach `r ≈ 0.102` (Deift, Güntürk, Krahmer 2010 [DGK10, abstract
read]). These are worst-case (sup-norm) bounds on bandlimited inputs, not audio SQNR, so they compare only in
shape (category (a)): accuracy can keep growing exponentially with OSR, and the order needed grows with it, which
is the regime of the 25th-order loops in `software-modulators-and-measurements.md` §4.

## 6. Where the linear model fails

- **Overload and instability.** The model has no amplitude limit; a 1-bit loop does. Stability of 1-bit loops of
  order ≥ 3 has no exact theory (stability doc).
- **Gain ambiguity** (§2): the model needs `k`, which depends on the signal and the realisation.
- **Tones and limit cycles.** Undithered loops with DC or slowly varying inputs produce idle tones; the model
  predicts a white spectrum (LV01 and our reproduction, stability doc §5).
- **Noise modulation.** In-band noise moves with level: here 1 to 1.5 dB from `k` alone; LV01 measured about 10 dB
  for an undithered 7th-order design between idle and a full-scale 22.05 kHz tone, 8 dB in our reproduction
  (stability doc §6).
- **Large-signal compression.** Near the maximum stable amplitude the noise rises (Janssen's SDM2 SNR peaks at
  amplitude 0.7 whatever the look-ahead [J10 §11.3.2]).
- **Distortion.** The harmonics in the table above (THD -80 to -167 dB at DSD64) are not in the model at all.

## 7. What this means for our modulator

1. Do not design from the MODN law; design from a simulated NTF, and report simulated SNR. The `k`-corrected model
   is a good quick check (±2 dB).
2. At DSD256 and above, specify the modulator by its ultrasonic noise profile and its stability margin at +3.1 dB
   SACD (the format's peak limit), not by 20 kHz SNR.
3. Double precision is sufficient for the loop states at every rate; extended precision buys nothing measurable.
4. Any claim of a 1-bit modulator's "resolution" in bits should be checked against the 190 dB look-ahead record
   at DSD64 [J10] and against the double-precision floor.
