# Noise shapers at 8x and 16x: what order, what zeros and poles

**Summary.** At 352.8k-768k a shaper can take the noise out of the audio band entirely, so the design question flips:
meet an in-band target at the least *out-of-band* cost (total power, H∞, ‖h‖₁ = peak error = headroom). For −48 dB in band at 705.6k (−202 dBFS
at 24 bit) the Gerzon-Craven ideal needs 2.9 dB of H∞ and
2.6 dB of power gain, and a 7th-order elliptic NTF 4.5 dB and 3.6 dB. What this brings depends on the word length: at 16 bits it makes the format work, at 20 bits it takes the floor below the analogue one, and at 24 bits plain dither is already 20-30 dB below any analogue floor (§5).

Contents
1. The design problem at high rates
2. The candidate families (binomial, Legendre zeros, IIR highpass prototypes, LS FIR, LMI min-max, output-filter-aware)
3. Orders 1-15: achievable in-band noise, and the price
4. At the DAC's output
5. How much of this is audible or measurable
6. A design recipe for our chain
7. Open questions

Prerequisites: `noise-shaping-theory-and-limits.md` (the bounds), the [engineering page on noise shaping](../../engineering/noise-shaping.md) (binomial and Legendre tables, which
this file does not repeat).

---

## 1. The design problem at high rates
Three quantities matter once the in-band floor is below everything analogue (class f, own framing; each is grounded
in a later section):
- **Total noise power** `P = σ_w²·Σn_k²` (σ_w² = Δ²/4 for TPDF): the ultrasonic power the DAC's analogue stages and the
  amplifier must handle and the post-filter must remove.
- **‖h‖₁ (sum of |NTF impulse response|)**: the worst-case output error `|y − x| ≤ 1.5‖h‖₁` LSB with TPDF, hence the
  headroom the loop needs to never overload (`stability-overload-limit-cycles.md`), and the number of DAC codes the
  noise sweeps (`word-length-and-the-dac.md`).
- **H∞ (peak of |NTF|)**: a proxy for both, and the quantity the Gerzon-Craven bound trades against in-band depth.
The in-band noise itself is a *target to meet*, not a quantity to minimise without limit.

## 2. Candidate families

| Family | Form | Strengths | Weaknesses | Source |
|---|---|---|---|---|
| Binomial `(1 − z⁻¹)^N` | FIR, all zeros at DC | integer coefficients (Craven's exactness, int64 implementation), trivial | H∞ = 2^N, ‖h‖₁ = 2^N, power gain C(2N,N): huge out-of-band cost; zeros wasted at DC | the [engineering page on noise shaping](../../engineering/noise-shaping.md) |
| Legendre-optimised zeros | FIR, zeros spread over the band at Gauss-Legendre nodes | −18 dB in band at N = 5, −73 dB at N = 15 vs binomial, same ‖h‖₁ | still FIR: out-of-band gain rises to 2^N at fs/2 | the [engineering page on noise shaping](../../engineering/noise-shaping.md); [pyDS optzeros] |
| synthesizeNTF (Schreier) | IIR: optimised zeros + poles chosen to meet an H∞ target | the ΔΣ standard; H∞ explicit | H∞ was meant for 1-bit stability; for multibit it is just a cost knob | [DSToolbox; pyDS] |
| Chebyshev-II / elliptic highpass made monic | IIR, equiripple in band (and out of band for elliptic) | near min-max; cheapest found here for every in-band target | coefficient sensitivity at high order (use sections); not integer | computed here |
| LS FIR (linear prediction of a weighting) | FIR, minimises ∫W\|NTF\|² exactly | closed form per order; minimum phase; any weighting, incl. DAC filters | FIR cannot flatten out-of-band gain | computed here; [DKV] |
| Min-max via LMI | FIR (Nagahara-Yamamoto) or general | minimises the *maximum* in-band \|NTF\| with stability-type H∞ constraints, convex | needs an SDP solver | [NY12] |
| Output-filter-aware (SDP) | FIR | minimises the noise that passes the *reconstruction* filter | needs a filter model | [CB13] |

## 3. Orders 1-15: what is achievable, and the price

Computed here (`scripts/ntf_design_sweep.py`, `.out`): monic IIR NTFs from Butterworth, Chebyshev-II and elliptic
highpass prototypes (zpk, gain set so h[0] = 1), swept over corner and ripple; "best found" is therefore an
*achievable* value, an upper bound on the true optimum (the sweep's stopband depth stops at 160-200 dB, which caps the
deepest entries).

**705.6 kHz, best in-band noise (dB re unshaped) per order under an H∞ cap, with that design's power gain:**

| N | H∞ ≤ 3 dB | H∞ ≤ 6 dB | H∞ ≤ 10 dB | H∞ ≤ 16 dB |
|---|---|---|---|---|
| 1 | −15.1 / 1.5 | −19.7 / 3.0 | −22.5 / 5.0 | −24.3 / 8.0 |
| 2 | −21.7 / 2.0 | −35.5 / 4.2 | −39.8 / 7.2 | −46.3 / 10.9 |
| 3 | −30.3 / 2.3 | −43.1 / 4.5 | −54.6 / 6.9 | −65.8 / 12.7 |
| 4 | −30.8 / 2.3 | −56.6 / 4.9 | −72.3 / 8.6 | −82.4 / 13.6 |
| 5 | −39.2 / 2.5 | −57.8 / 4.5 | −75.1 / 8.5 | −90.6 / 10.5 |
| 6 | −40.1 / 2.6 | −58.2 / 4.4 | −92.5 / 8.5 | −106.3 / 13.2 |
| 7 | −40.1 / 2.5 | −63.3 / 4.9 | −94.1 / 8.1 | −119.0 / 13.0 |
| 8 | −40.2 / 2.5 | −77.0 / 5.3 | −94.9 / 7.3 | −121.2 / 10.9 |
| 10 | −40.3 / 2.5 | −77.3 / 5.3 | −110.9 / 8.7 | −148.2 / 14.1 |
| 12 | −40.3 / 2.4 | −77.6 / 5.1 | −123.7 / 8.7 | −150.5 / 11.9 |
| 14 | −40.3 / 2.4 | −77.7 / 5.0 | −124.0 / 8.4 | −151.8 / 10.6 |
| 15 | −40.3 / 2.4 | −77.8 / 4.9 | −123.9 / 8.6 | −151.5 / 11.0 |
| ideal (∞ order) | −49.9 | −99.8 | −166.4 | −266.2 |

**Cheapest design reaching −48 dB in band at 705.6k** (min power gain over the sweep; H∞ and ‖h‖₁ of that design):

| N | power gain | H∞ | ‖h‖₁ | | LS-optimal FIR of the same order (`lpc_optimal_shapers.out` (a)): power gain / H∞ / ‖h‖₁ |
|---|---|---|---|---|---|
| 3 | 5.46 dB | 7.11 | 4.86 | | 11.14 / 16.15 / 6.42 |
| 4 | 4.04 | 5.82 | 5.64 | | 8.48 / 12.39 / 5.28 |
| 5 | 4.06 | 5.10 | 6.06 | | 6.91 / 10.50 / 4.44 |
| 7 | 3.56 | 4.46 | 7.20 | | 5.60 / 7.95 / 3.92 |
| 10 | 3.75 | 4.36 | 9.14 | | 5.54 / 8.75 / 4.65 |
| 15 | 3.62 | 3.91 | 6.88 | | 4.23 / 6.94 / 4.19 |
| ideal | 2.63 | 2.88 | – | | – |

At 8x (352.8k) the same exercise: reaching −48 dB costs ≥ 7.1 dB power gain and
≥ 7.8 dB H∞ at orders 8-15 (ideal: 5.6 / 6.1 dB); at 4x (176.4k), −20 dB costs ≥ 7.1 dB power gain (ideal 4.75 dB).

Readings (class e):
1. **Order beyond about 7 buys almost nothing at a fixed in-band target** (power gain 3.6 → 3.6 dB from N = 7 to 15).
   Order is worth having only if one wants the in-band floor far deeper than any DAC can show (column H∞ ≤ 16 dB).
2. **IIR beats FIR by 2-5 dB of power gain at equal in-band depth**: poles flatten the out-of-band gain instead of
   letting it rise to fs/2.
3. **Spreading zeros over the band matters more than order**: 7 well-placed zeros reach −48 dB
   with a 4.5 dB H∞.

## 4. At the DAC's output
The best filters for a given order are stated and solved as optimisation problems in `optimal-high-rate-shapers.md`.
The sweep of §3 is an upper bound only; the solver improves on it by 0.5 to 0.9 dB of power gain at the same in-band noise and by
9 to 10 dB of in-band depth at orders 5 to 7 and equal peak gain.
- At the DAC output (computed here, `lpc_optimal_shapers.out` (c)): with a NOS zero-order hold and a 2nd-order
  Butterworth post-filter, the LS design that
  minimises the analogue-output noise gets a *total* analogue-output noise of −10.6 dB relative to flat TPDF (60 kHz
  filter), −6.0 dB (100 kHz) and −1.7 dB (200 kHz). Which criterion is right
  depends on whether the in-band floor or the ultrasonic power is the binding constraint in the real DAC; at 24 bits it
  is the ultrasonic one (§5).

## 5. How much is audible or measurable
Absolute in-band floors (0-20 kHz, dBFS re a full-scale sine; TPDF; computed from the tables above):

| Output | flat TPDF | 7th-order ellip (−48 dB target) |
|---|---|---|
| 24 bit, 705.6k | −153.9 | −202 |
| 20 bit, 705.6k | −129.9 | −178 |
| 18 bit, 705.6k | −117.9 | −166 |
| 16 bit, 705.6k | −105.8 | −154 |
| 16 bit, 352.8k | −102.8 | −151 |

Against these, real analogue floors: a top delta-sigma DAC chip 127-132 dB DR [PCM1792A]; Johnson noise of 100 Ω-10 kΩ
in 20 kHz at 2 Vrms: −141 to −121 dB [[engineering page on dither](../../engineering/dither.md)]; the PCM1704 R-2R chip has 112 dB A-weighted dynamic range
[PCM1704]; discrete R-2R output stages are presumably in the −112…−135 range (class f; no data, [still to read](../still-to-read.md)). Hence (class e/f):
- **24-bit output: shaping is unmeasurable in band.** Flat TPDF is already 20-30 dB below any analogue floor; a shaper
  only adds ultrasonic power.
- **20-bit output: flat TPDF (−130 dBFS) is at the analogue floor; ~20 dB of suppression is enough.** The
  7th-order ellip does it; so does the order-4 LS FIR (−48 dB).
- **16-bit output (TDA1541-class at 8x/16x): shaping is what makes it work**: −48 dB in band turns 16 bits into a −154
  dBFS floor at 705.6k; it needs headroom 1.5‖h‖₁ LSB of a 16-bit word (about 11 LSB for the 7th-order design, negligible).

## 6. A design recipe for our chain (class f, own recommendation; each step testable)
1. Fix the output word length W from the DAC (`word-length-and-the-dac.md`).
2. Set the in-band target: 10-15 dB below the DAC's measured analogue floor. For W = 24 that target is met by flat TPDF:
   stop there unless measurements say otherwise.
3. For W ≤ 20: design an IIR NTF (Chebyshev-II or elliptic prototype made monic, or synthesizeNTF with optimised
   zeros) of order 5-8 that meets the target at minimum H∞; or, if the DAC's post-filter and ladder are characterised,
   the output-filter-aware LS/SDP design that minimises noise at the analogue output subject to the in-band target.
4. Headroom = ⌈1.5‖h‖₁⌉ + 1 LSB below full scale (affordable at 16 bits and up; not at 8), input clamped before the loop (§1 and §3 of
   `stability-overload-limit-cycles.md`; reset the loop state on any clipped word).
5. If the DAC is an R-2R whose bit weights can be measured, feed back the ladder's actual output for the chosen code
   instead of the code (`known-level-shaper.md`: what it is worth, what breaks it; headroom grows by ‖h‖₁ × the largest ladder error).
6. Implement as second-order sections or as an accumulator chain in double with a fixed operation order, iid TPDF
   inside the loop; validate the NTF by injecting an impulse into the linearised loop.

## 7. Open questions
- What in-band floor and what ultrasonic tolerance does our actual DAC have? (Decides between "flat TPDF" and a low-H∞
  shaper; `open-questions-and-experiments.md` E1-E3.)
- Does a low-H∞ shaper sound or measure different from LNS15 on a NOS R-2R DAC? Only a
  measurement can say; the static model (`word-length-and-the-dac.md`) predicts no in-band difference with an ideal
  ladder and differences only through the DAC's nonlinearity.
