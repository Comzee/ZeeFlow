# The window method in depth: an exact large-N law, and 40 windows measured as sinc windows

**Summary.** For a windowed sinc of length N, the error at b bins (bin = fs/N) from the cutoff is the tail integral
T(b) of the window's transform, so the transition factor D = N·Δf/fs needed for an attenuation A is a property of the
window alone, D(A), independent of N (§1, derived and checked to 0.3 %). Computed for 40 windows (§3): the one-
parameter families need D ≈ (A − 8)/14.4 and grow linearly in A; every fixed-shape window (Hann, Blackman, Nuttall,
flat-tops, Lanczos, Tukey) hits a wall beyond which D grows geometrically. Kaiser, Saramäki, Dolph–Chebyshev and the
sinh-type window are one family with one closed form (§4.2); Kaiser's β should be πD/2, and no window can beat a Kaiser by
more than 6 dB. HFT248D, a flat-top, needs 53 % more taps than a Kaiser at 200 dB and 22 % more at 260 dB (§4.5).

## Contents
1. The tail-integral law (derivation)
2. Consequences: why "PSLL + 30 dB", the linear and the geometric regimes
3. The table: D(A) for 40 windows, 60–260 dB
4. Family by family: defining optimisation, main lobe, sidelobes, what each does as a sinc window
5. Kaiser at extreme attenuation (beyond double precision)
6. Limits of these results
7. What the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) already had, and what changed

The [engineering page on windowed sincs](../../engineering/windowed-sinc.md) already gives the window method's basics, the Heinzel coefficient table, the Nuttall table,
and D at N = 4097 for Kaiser, DPSS, HFT144D/196D/248D, BH7 and the 4-term windows [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]. This file does not repeat
the coefficient tables; it gives the law behind those numbers and extends the comparison to every window family in
common use.

---

## 1. The tail-integral law

Let the ideal low-pass have cutoff f_c, h_id[n] = (2f_c/f_s)·sinc(2f_c n/f_s), and let w[n] be a window of length N,
symmetric, with w(centre) = 1. The designed filter is h[n] = h_id[n]·w[n]. Its response is the periodic convolution

```
H(ν) = ∫ H_id(ν − μ) W(μ) dμ          (ν, μ in cycles/sample; W = DTFT of w; ∫ W(μ) dμ over one period = w(centre) = 1)
```

Measure frequency in bins, b = N·(ν − ν_c), so that the window's main lobe has a width of a few bins whatever N is,
and write K(b) = W(b/N)/N, which integrates to 1 over b. If the cutoff is many main-lobe widths from 0 and from
Nyquist (always true for audio interpolators at N ≥ 10^3), only one edge of the brick wall matters and

```
H(f_c + b·f_s/N) = T(b),        1 − H(f_c − b·f_s/N) = T(b),        T(b) = ∫_b^∞ K(u) du.
```

The two equalities use only that K is even and integrates to 1. So:

- the passband error at distance b below the cutoff and the stopband level at distance b above it are the **same
  number** T(b). This is the familiar statement that a windowed design has δp = δs [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)], made exact;
- the response at the cutoff is T(0) = 1/2 exactly (−6.02 dB), for every window;
- the transition from error δ to error δ is Δf = D·f_s/N with **D(A) = 2·b(δ)**, b(δ) = the smallest b with
  |T(b')| ≤ δ for all b' ≥ b, and δ = 10^(−A/20). D depends on the window's *shape* only, not on N.

This is the large-N limit; for finite N the discrete window's transform differs from the continuous one by aliasing
of order W(N/2), which is negligible for N ≥ 10^3 at the levels here. Check (computed here, [calc-winlaw]): the law
gives the best-Kaiser D = 9.27 / 10.68 / 12.14 / 13.57 at 140 / 160 / 180 / 200 dB; the direct designs on the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) at
N = 4097 gave 9.28 / 10.68 / 12.15 / 13.55.  For the rectangular window T is known in closed form,
T(b) = 1/2 − Si(πb)/π, with envelope 1/(π²b); the numerical law gives b(60 dB) = 101.04 bins against 101.3 from the
envelope (`scripts/tukeylaw.py`). The script `scripts/winlaw.py` computes T(b) from a 2^20-point zero-padded FFT of a
1025-point window and a cumulative trapezoid integral from the top.

A last check against an outside measurement: Remastero published, from MATLAB/Advanpix computations at 386–1024
bits, the worst-case reconstruction accuracy of four 260k-tap Nyquist-cutoff filters at 705.6k (their metric counts
passband error and images together) [remastero-2026-meas]. The law, evaluated at 2050 Hz and 50 Hz from the cutoff,
gives (computed here, `scripts/pggb_check.py`):

| 260k taps, fc = 22.05 kHz | Remastero, DC–20 kHz | law | Remastero, 20–22 kHz | law |
|---|---|---|---|---|
| rectangular | 12 bits | 12.9 | 7 bits | 7.6 |
| Kaiser β = 10.35 | 24 bits | 24.8 | 19 bits | 19.5 |
| Tukey α = 0.5 | 28 bits | 29.4 | 13 bits | 13.7 |

The law sits 0.5–1.4 bits above their figures. That is the expected direction and size: their metric adds the image
at the mirror frequency to the passband error, which can cost up to one bit. So the law also predicts measurements
made independently at very high precision.

## 2. Consequences

**Where the error comes from.** Split T(b) into the main-lobe part (b inside the first zero of K) and the sidelobe
part. Outside the main lobe, write K(u) ≈ s(u)·K(0)·cos(πu + φ), with s(u) the sidelobe envelope relative to the
peak. Integrating an oscillation of period 2 bins whose envelope varies slowly gives

```
|T(b)| ≈ K(0)·s(b)/π,      K(0) = Σw/N = coherent gain (CG) of the window
```

so the stopband a windowed sinc reaches at distance b is the window's sidelobe level there, lowered by
20·log10(π/CG). For CG between 0.2 and 0.45 this is 17–24 dB, and because the edge sits a little beyond the highest
sidelobe the usual observed margin is 30–40 dB [[engineering page on windowed sincs](../../engineering/windowed-sinc.md) states the margin; this is its derivation].

**Two regimes.** The law separates windows into two kinds.

1. *Windows with a shape parameter tied to the target* (Kaiser β, DPSS NW, Dolph–Chebyshev sidelobe level,
   ultraspherical x_μ). For each A the parameter is chosen so that the main lobe just reaches δ; the sidelobes
   are then all below δ. The result is linear in A: D ≈ (A − 8)/14.4, about 14.4 dB per bin of transition
   (the slope is 13.64 + 4.34/D, `tap-count-laws.md` §2: it falls slowly toward 13.64 dB per bin).
2. *Fixed-shape windows* (rectangular, Bartlett, Hann, Hamming, Blackman, the Nuttall and Blackman–Harris
   cosine sums, all flat-tops, Lanczos, Parzen, Bohman, Tukey at a fixed r). For A below the window's own
   sidelobe region they behave like regime 1 at a fixed parameter. Beyond it, the edge must move out along the
   sidelobe envelope, and if the envelope decays as u^−p then **D(A) ∝ 10^(A/(20p))**: a factor of 10^(1/p) in
   taps per 20 dB. Rectangular (p = 1): ×10 per 20 dB. Hann, Blackman, Tukey (p = 3): ×2.15. Lanczos (p = 2):
   ×3.2. Nuttall3 (p = 5): ×1.6. This is why the 4-term windows "cannot reach 140 dB" [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]: they can, but
   only at 10–100× the length.

**What a window does to passband ripple.** Nothing separate: the passband error is T(b) too. A window's passband
ripple cannot be traded against its stopband (only a non-window method can, see `optimal-design-methods.md` §3),
and a windowed sinc tuned to 200 dB has passband error ~10^−10, which is wasted accuracy for audio
(`optimal-design-methods.md` §3.5 prices it: 27–41 % of the length).

## 3. The table

D = N·Δf/f_s from passband error δ to stopband level δ, in the large-N limit; "—" means D > 460 (the edge moved far
out along a slowly decaying envelope; the window does not serve that depth). Parametric windows show the best
parameter for each A. Computed here: the first block by `scripts/ultra_limit.py` without a parameter grid
(`scripts/out/ultra_limit.out`; 60 dB entries from the older grid search), the rest [calc-winlaw], `scripts/winlaw.py`.

| Window | 60 | 80 | 100 | 120 | 140 | 160 | 180 | 200 | 220 | 240 | 260 dB |
|---|---|---|---|---|---|---|---|---|---|---|---|
| *minimax (no window; `tap-count-laws.md` §2)* | 3.29 | 4.65 | 6.03 | 7.43 | 8.84 | 10.26 | 11.68 | 13.11 | 14.54 | 15.98 | 17.42 |
| **Ultraspherical limit, best μ** | – | 4.74 | 6.14 | 7.56 | 8.98 | 10.40 | 11.83 | 13.27 | 14.71 | 16.15 | 17.59 |
| μ | – | 0.36 | 0.36 | 0.35 | 0.35 | 0.41 | 0.41 | 0.40 | 0.39 | 0.44 | 0.43 |
| Ultraspherical, μ = 0.5 | – | 4.75 | 6.15 | 7.57 | 8.99 | 10.41 | 11.84 | 13.27 | 14.71 | 16.15 | 17.59 |
| **DPSS (Slepian), best NW** | 3.57 | 4.87 | 6.29 | 7.72 | 9.13 | 10.55 | 11.96 | 13.38 | 14.85 | 16.25 | 17.61 |
| NW | 1.84 | 2.48 | 3.18 | 3.89 | 4.60 | 5.30 | 6.01 | 6.71 | 7.45 | 8.15 | 8.81 |
| Dolph–Chebyshev (μ = 0), best level | 4.28 | 4.85 | 6.26 | 7.68 | 9.11 | 10.54 | 11.98 | 13.41 | 14.85 | 16.30 | 17.74 |
| **Kaiser (= Saramäki, μ = 1), best β** | 3.62 | 5.02 | 6.42 | 7.83 | 9.25 | 10.67 | 12.10 | 13.53 | 14.97 | 16.41 | 17.85 |
| β | 5.7 | 7.87 | 10.08 | 12.30 | 14.53 | 16.76 | 19.01 | 21.26 | 23.51 | 25.77 | 28.03 |
| sinh-type (μ = 3/2), best β | – | 5.34 | 6.80 | 8.26 | 9.72 | 11.19 | 12.65 | 14.11 | 15.58 | 17.04 | 18.50 |
| Ultraspherical μ = −0.5 (finite N, grid) | 5.09 | 5.91 | 7.28 | 8.75 | 10.21 | 11.56 | 13.02 | 14.48 | 15.94 | 17.27 | 18.72 |
| Gaussian, best σ | 5.25 | 8.46 | 10.15 | 13.32 | 16.65 | 18.50 | 21.74 | 24.93 | 27.63 | 30.81 | 33.46 |
| σ/N | .198 | .148 | .130 | .115 | .103 | .095 | .088 | .083 | .078 | .073 | .070 |
| Approx. confined Gaussian, best σ_t | 5.70 | 7.81 | 10.43 | 13.70 | 16.97 | 19.24 | 21.83 | 45.2 | 157 | — | — |
| HFT248D | 12.74 | 14.67 | 16.21 | 17.48 | 18.52 | 19.39 | 20.11 | 20.69 | 21.15 | 21.49 | 21.71 |
| HFT223D | 12.08 | 13.88 | 15.30 | 16.45 | 17.39 | 18.14 | 18.75 | 19.22 | 19.55 | 21.06 | 144 |
| HFT196D | 11.37 | 13.03 | 14.32 | 15.34 | 16.15 | 16.79 | 17.26 | 17.59 | 20.37 | 162 | 360 |
| HFT169D | 10.65 | 12.14 | 13.29 | 14.16 | 14.83 | 15.32 | 15.65 | 68.2 | 188 | — | — |
| HFT144D | 9.87 | 11.20 | 12.18 | 12.90 | 13.41 | 13.82 | 70.2 | 160 | 350 | — | — |
| HFT116D | 9.01 | 10.14 | 10.93 | 11.48 | 13.26 | 68.3 | 152 | 332 | — | — | — |
| HFT90D | 8.06 | 8.96 | 9.51 | 26.2 | 60.3 | 132 | 286 | — | — | — | — |
| NI flat-top (3-term) | 5.31 | 84.1 | — | — | — | — | — | — | — | — | — |
| BH7 (7-term, −180 dB PSLL) | 8.60 | 10.06 | 11.19 | 12.07 | 12.75 | 13.26 | 13.60 | 18.67 | — | — | — |
| BH92 (4-term minimum) | 6.15 | 6.99 | 7.56 | 22.3 | 98.1 | — | — | — | — | — | — |
| Nuttall4c (Blackman–Nuttall) | 6.11 | 6.95 | 7.51 | 66.1 | — | — | — | — | — | — | — |
| Nuttall4b | 6.20 | 7.04 | 7.56 | 24.3 | 56.3 | 124 | 268 | — | — | — | — |
| Nuttall4a | 6.42 | 7.20 | 7.58 | 16.6 | 28.4 | 44.4 | 72.3 | 114 | 182 | 290 | 459 |
| Nuttall4 (f^−7) | 6.76 | 8.48 | 10.76 | 14.64 | 20.43 | 28.34 | 38.49 | 54.33 | 76.12 | 104 | 146 |
| Nuttall3 (f^−5) | 5.19 | 8.65 | 12.74 | 20.59 | 34.28 | 54.27 | 86.25 | 136 | 216 | 344 | — |
| Nuttall3a / 3b | 5.08 / 5.00 | 6.25 / 5.51 | 20.4 / 106 | 46.3 / — | 102 / — | 222 / — | — | — | — | — | — |
| Blackman (0.42/0.5/0.08) | 5.00 | 10.30 | 24.13 | 52.20 | 112 | 244 | — | — | — | — | — |
| Exact Blackman | 4.99 | 5.48 | 138 | — | — | — | — | — | — | — | — |
| Hann (= Tukey r = 1) | 6.68 | 14.55 | 34.19 | 72.33 | 158 | 342 | — | — | — | — | — |
| Hamming | 14.12 | 162 | — | — | — | — | — | — | — | — | — |
| Bohman | 8.28 | 16.99 | 37.26 | 80.93 | 176 | 377 | — | — | — | — | — |
| Parzen | 11.16 | 20.71 | 44.94 | 99.85 | 213 | 460 | — | — | — | — | — |
| Lanczos (sinc main lobe) | 11.27 | 35.26 | 113 | 379 | — | — | — | — | — | — | — |
| Kaiser–Bessel-derived α = 4 | 8.60 | 11.22 | 27.57 | 133 | — | — | — | — | — | — | — |
| Bartlett (triangle) | 197 | — | — | — | — | — | — | — | — | — | — |
| Rectangular | 206 | ≈2,000 | ≈20,000 | ≈2·10^5 | … | | | | | | |
| Exponential (Poisson), best τ | 444 | — | — | — | — | — | — | — | — | — | — |

Rectangular beyond 60 dB is from its closed-form envelope, D = 2·10^(A/20)/π². The Tukey family is in §4.8.

Reading the table:

- **The parametric families are within 3.5 % of each other** at 120 dB and 1.4 % at 260 dB. In order: ultraspherical with
  μ ≈ 0.4, DPSS, Dolph–Chebyshev, Kaiser (the middle two change places below about 180 dB); the first is 1.4 % shorter than Kaiser at 260 dB, 2.0 % at 200 dB and 4 % at 100 dB. Dolph–Chebyshev, despite
  its non-decaying sidelobes, is slightly *better* than Kaiser, because at the optimum its sidelobe level sits 20 dB *above*
  the target A and the alternating sidelobes integrate to ~CG·s/π (§2).
- **A minimax filter is only 1–2 % shorter** than the best window and 2.4–6 % shorter than Kaiser from 100 dB up. The window
  method's loss at audio depths is therefore small, *as long as the window is one of these*.
- **Flat-tops are the worst usable choice**: HFT248D needs D = 20.69 at 200 dB against 13.53 for Kaiser (+53 %), and
  21.71 at 260 dB against 17.85 (+22 %). The penalty shrinks as A approaches the window's own design depth.
- **The Gaussian is a poor sinc window** (+85 % taps at 200 dB). The Gaussian minimises the time–bandwidth product in
  the rms sense, which is a different objective from the peak error that sets D.

## 4. Family by family

### 4.1 Kaiser (I0-sinh) and the DPSS (Slepian) window

*Definition.* DPSS: the length-N sequence that maximises the fraction of its energy inside |ν| ≤ W, the first
eigenvector of the N×N matrix sin(2πW(m−n))/(π(m−n)); NW is the time–half-bandwidth product [Slepian 1978, via
scipy `dpss` documentation; secondary]. Kaiser's window, I0(β·√(1−(2n/(N−1)−1)²))/I0(β), is a closed-form
approximation to the continuous prolate spheroidal function [Kaiser 1974; Kaiser & Schafer 1980, both secondary via
the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) and scipy]. Main lobe: first zero at √(1 + (β/π)²) bins for Kaiser; about NW bins for DPSS (its
concentration band is |ν| ≤ W, i.e. NW bins).

*As a sinc window.* The energy concentration that DPSS maximises is not the peak-error criterion that sets D, but it is
close: DPSS is 0.8–2 % shorter than Kaiser from 100 to 260 dB (§3).

**The best β.** Solved without a parameter grid (`scripts/ultra_limit.py`), the β that minimises the length at depth A is
7.869, 10.079, 12.298, 14.527, 16.764, 19.007, 21.257, 23.511, 25.770, 28.032 and 30.296 at 80, 100, … 280 dB. In every
case it equals **β = πD/2** to 0.15 % at 80 dB and to 0.01 % from 180 dB, where D is the transition factor at that depth. So
the design rule for a Kaiser-windowed sinc has no fitted constants:

```
solve  2·e^(−πD/2)/(π√D) = 10^(−A/20)  for D;     N = D·f_s/Δf;     β = πD/2 = (π/2)·N·Δf/f_s
```

and DPSS likewise has its best NW at D/2. The rule says that the window's main-lobe edge, β/π bins from the centre, sits
exactly at the edge of the transition band. It is known in approximation theory: Kircheis, Potts & Tasche prove error
bounds for sinc interpolation of a signal of bandwidth δ with 2m samples using β = m(π − δ), for the sinh-type and the
continuous Kaiser–Bessel window, and conjecture that this β is optimal [kircheis2024 Theorems 4.2 and 5.3, Conjectures 4.3
and 5.4, read in part]; with N = 2m and Δω = 2(π − δ), m(π − δ) = πD/2, the same number. An unrefereed, AI-assisted
preprint of October 2026 claims a proof of the exponential rate and adds that, *at a fixed length*, the error behaves as
e^(−β) below the optimum and as e^(−β + √(β² − β₀²)) above it, so there a β one unit too large costs far more than one unit
too small [evidencepress2026, abstract and summary read; category c until refereed].

*Which side to err on depends on what is fixed.* With N and the band edges fixed, err low: 0.18 too small costs
8.7·0.18 = 1.5 dB. With the depth fixed and N free, err high: a β slightly above the optimum only widens the main lobe in
proportion, while a β slightly below leaves the sidelobes standing above the target, and N must grow until the edge has moved
out along their slow decay. That is what the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) measured: the textbook β = 0.1102(A − 8.7) is only 0.18 too small at
200 dB, and D rises from 13.55 to 16.24 (+20 %) to meet the depth.

*Cost at large N:* closed form, O(N), and I0 is well conditioned (the [engineering page on very long filters](../../engineering/very-long-filters.md)). DPSS needs
the top eigenvector of Slepian's commuting tridiagonal N×N matrix, O(N) work and memory. Computed here
(`scripts/dpss_big.py`): scipy's `dpss` at N = 1,048,577 and NW = 21.3/π (the 200-dB setting)
takes 0.37 s; the eigen-residual is 4·10^−14 relative per sample in the median and 1.6·10^−8 relative at the very edge,
where the window is 9.1·10^−9 of its peak, i.e. an *absolute* error of ~1.5·10^−16 of the peak there, at rounding
level. **A million-point DPSS is cheap and accurate in double**; DPSS and Kaiser are equally usable at a million taps.

### 4.2 Dolph–Chebyshev and ultraspherical

*Dolph–Chebyshev* [Dolph 1946; secondary]: the window whose transform is T_{N−1}(x₀·cos(πk/N)); all sidelobes equal
at a chosen level; the narrowest main lobe for that peak sidelobe level. Known problem: for large N the end samples
spike (the window is not monotone toward its ends), because equal sidelobes mean an impulse-like pair at the edges.
As a sinc window this does not matter for D (table), but the equal sidelobes put the stopband ripple at an equal level
all the way to Nyquist instead of decaying, so the stopband *energy* is far larger than Kaiser's at equal D (inference
from the construction; the rms stopband is not tabulated here).

*Ultraspherical (Gegenbauer)* [bergen-antoniou2004, bergen-antoniou2005, both read in part; kabal2025, read in part]:
transform C^μ_{N−1}(x_μ·cos(πk/N)), a two-parameter family. μ = 0 is Dolph–Chebyshev; μ controls the sidelobe roll-off
(μ > 0: sidelobes decrease away from the main lobe; μ < 0: they increase), and x_μ sets the main-lobe width. The
implementation here is scipy's chebwin construction with T_n replaced by the Gegenbauer C^μ_n, checked to reproduce chebwin
to 1·10^−10 at μ → 0.

**The large-N limit is one closed form that contains the others** (Kabal's continuous-time ultraspherical window
[kabal2025 §4], in this file's variables; |x| ≤ 1 is the position along the window, b the frequency in bins):

```
w(x) = (1 − x²)^((μ−1)/2) · I_{μ−1}(β√(1 − x²)) / I_{μ−1}(β)
W(b) ∝ J_{μ−½}(z)/z^(μ−½),     z = √((πb)² − β²)
```

| μ | the window in the limit |
|---|---|
| 0 | Dolph–Chebyshev (equal sidelobes; the edge impulses of the discrete window) |
| **1** | **the Kaiser window, I0(β√(1 − x²))/I0(β), exactly; and Saramäki's** [kabal2025: "For α = 1, the window is the Kaiser-Bessel window"] |
| 3/2 | the sinh-type window, sinh(β√(1 − x²))/sinh β, of [kircheis2023, kircheis2024] |

D(A) follows from the tail integral of W without a parameter grid (`scripts/ultra_limit.py`; for μ < 1 the largest tail extremum
is not the first one, which the solver takes into account). Three results:

1. **The best member is μ ≈ 0.35–0.44**, not Kaiser and not Dolph–Chebyshev: D = 6.142 at 100 dB, 13.268 at 200 dB, 17.587 at
   260 dB. The optimum is flat; μ = 0.5 loses at most 0.02 in D.
2. It recovers about **60 % of the gap between Kaiser and the minimax filter** (0.26 of 0.42 in D at 200 dB, i.e. 3.7 of the
   6 dB), and beats the DPSS by 0.1 % (260 dB) to 2.7 % (80 dB). So the DPSS is not the best window for this purpose, as an earlier version of this
   file concluded; energy concentration and peak error are different criteria.
3. The gain is real and small: at a million taps, 0.17 Hz of transition. For a design at 10^2–10^3 taps per phase it is free taps;
   the window has the closed form above, with a weak (integrable) singularity at the very edge for μ < 1 that only affects
   the end taps.

Bergen & Antoniou report the same ordering from finite designs: at 60–100 dB and fixed length their ultraspherical designs
reach on average 2.48 dB more stopband than Kaiser and 4.29 dB more than Dolph–Chebyshev, and Parks–McClellan 2.93 dB more
again [bergen-antoniou2005 §5; category b]. Kaiser + 2.48 + 2.93 = 5.4 dB, consistent with the 6.02 dB of the theorem.

### 4.3 Saramäki's window

Saramäki's window (ISCAS 1989; 1991 tutorial) is the ultraspherical window with μ = 1: its transform is the Chebyshev
polynomial of the second kind U_{N−1}(x₀·cos(ω/2)), i.e. the rectangular window's Dirichlet kernel sin(Nθ/2)/sin(θ/2)
under the frequency transformation cos(θ/2) = x₀·cos(ω/2). It is computable by a polynomial recursion, needs no Bessel
function, and was designed to approximate the DPSS ("slightly better than a Kaiser-Bessel window" at matching it at
moderate lengths); μ ≈ 0.8 matches the DPSS more closely still [kabal2025 §3.6, read in part; karam-handbook §11.3.1.1].

**For long filters it is the Kaiser window** (§4.2): the two transforms, U_{N−1} and sin√(…)/√(…), have the same limit. At a
million taps there is no choice to make between them except which is easier to compute. (An earlier version of this file
found it "0.5–1 % longer than Kaiser"; that was the 2-dB step of the parameter grid in `winlaw.py`, not a property of the
window.)

### 4.4 Cosine sums: Hann, Hamming, Blackman, Harris, Nuttall, Albrecht

*Definition.* w_j = Σ_{k=0}^{K−1} (−1)^k a_k cos(2πkj/N). With K terms, the main lobe's first zero cannot be closer
than K bins for a minimum-sidelobe design (BH92: 4 bins, BH7: 7, HFT248D (11 terms): 11). The constraints
Σ(−1)^k a_k = 0, Σ(−1)^k k² a_k = 0, … set the smoothness at the window edge and hence the sidelobe decay f^−3,
f^−5, … [Heinzel et al. 2002 eqs. 86–88, read; Nuttall 1981, secondary]. Two goals are traded: the lowest peak
sidelobe (Nuttall4c, BH92: f^−1 decay) or fast decay (Nuttall3, Nuttall4: f^−5, f^−7).

*As sinc windows* (table): the minimum-sidelobe versions are excellent down to their own sidelobe level and then hit
a wall (BH92 at ~100 dB, BH7 at ~190 dB). The fast-decaying versions start worse and degrade slowly (Nuttall4 still
reaches 260 dB at D = 146, 8× a Kaiser). Albrecht's 2001 family extends minimum-sidelobe cosine sums to 11 terms
[Albrecht ICASSP 2001; **not obtained**, [still to read](../still-to-read.md)]; the 7-term "BH7" usually attributed to it reaches 180 dB at
D = 13.60, only 13 % behind Kaiser.

**Albrecht's catalog, all 6,363 windows** [albrecht2012-catalog, read in part; albrecht2010, read in part]. Albrecht's
PTB catalog (2012) lists the coefficients of minimum-sidelobe and "tailored" (modified minimum-sidelobe) cosine-sum
windows, 2 to 11 zero pairs, PSL from −70 to −350 dB in steps of ≤ 0.52 dB, with sidelobe decay 20 to 860 dB/decade;
the tailored windows are designed for an exact PSL and trade ENBW against it, computed in extended precision because
"the data type used … has a decisive influence on the achievable PSL" [albrecht2012-catalog §1.1]. Parsing the
catalog's coefficient tables and running every window with PSL between −170 and −330 dB (1,292 windows, decay 20–140
dB/decade) through the law (computed here, `scripts/albrecht_catalog.py`):

| A | best cosine sum in the catalog | its PSL | D | best Kaiser D | DPSS D | HFT248D D |
|---|---|---|---|---|---|---|
| 180 dB | w-06-00-17000 (7 terms) | −170.0 dB | 12.92 | 12.10 | 11.96 | 20.11 |
| 200 dB | w-07-00-18341 (8 terms) | −183.4 dB | 14.05 | 13.53 | 13.38 | 20.69 |
| 220 dB | w-08-00-20800 (9 terms) | −208.0 dB | 15.77 | 14.97 | 14.85 | 21.15 |
| 240 dB | w-08-00-22533 (9 terms) | −225.3 dB | 17.14 | 16.41 | 16.25 | 21.49 |
| 260 dB | w-09-00-24213 (10 terms) | −242.1 dB | 18.32 | 17.85 | 17.61 | 21.71 |
| 280 dB | w-10-00-26982 (11 terms) | −269.8 dB | 20.32 | 19.29 | ≈ 19.1 | > 22 |

Three conclusions. (1) **The best cosine sum is only 2.5–6 % behind Kaiser** at 180–280 dB; the cosine-sum form is
not the problem. (2) The best member for a target A has its PSL about 10–18 dB *above* A (the tail integral lowers the
sidelobe level by ~20·log10(π/CG), §2). (3) **HFT248D is 18.5 % longer than the best cosine sum of the same family at
260 dB** (D 21.71 vs 18.32): that is the price of Heinzel's flatness term in the optimisation, which widens the main
lobe (zero-crossing width 22 bins against 18.5 for w-09-00-24213). The practical point: **a cosine sum is competitive
only at exactly its design depth, and a flat-top never**; a Kaiser is competitive at every depth.

### 4.5 The HFT flat-tops

*Definition and purpose.* Heinzel's HFT windows are cosine sums found by nonlinear optimisation of "a combination of
the flatness for −0.5 ≤ f ≤ 0.5, the width of the main lobe, and the peak sidelobe level"; HFT248D "was optimized for
the lowest sidelobe level that is achieveable with 10 cosine terms" under the D-constraint 1 + Σc_k = 0 (continuity at
the edge, f^−3 decay). Its first zero is at ±11.00 bins, highest sidelobe −248.4 dB at ±13.37 bins, emax 0.0009 dB
[heinzel2002 §D.3, §D.3.9, read]. The paper's stated purpose is amplitude measurement of sinusoids in a spectrum
[heinzel2002 §D; prior-art].

*As a sinc window.* (Its cost against the best non-flat cosine sum of the same depth, 18.5 % at 260 dB, is in §4.4.)
The flatness of the main lobe top is irrelevant for a filter: what matters is how fast the main
lobe's integral approaches 1, and a flat top is the opposite of that (the main lobe is wide and square). HFT248D
holds A ≥ 200 dB from D = 20.69 and reaches 260 dB at D = 21.71: its error, after the main lobe, collapses within
~1 bin because the sidelobes are all below −248 dB. So HFT248D is a **"one-depth" window designed for ~250 dB**, and
for that depth it is 22 % longer than a Kaiser with β = 28. At a million taps and 705.6k that is a transition of
14.6 Hz instead of 12.0 Hz at 260 dB.

### 4.6 The Lanczos window

*Definition.* w(x) = sinc(x/a) for |x| < a: the main lobe of a sinc. Its transform is a rectangle of width 2 bins
convolved with the truncation's sinc, so the windowed-sinc response is a **linear ramp 2 bins wide** (the rectangle)
plus the truncation's ripple. Edge value 0 with a slope discontinuity: sidelobes decay as f^−2, peak sidelobe
−26.4 dB (computed here). As a sinc window (table): D(60) = 11.3, D(100) = 113, D(120) =
379; ×3.2 per 20 dB (p = 2). The window is
designed for nothing deep.

An exact remark that the literature on Lanczos resampling does not make (derivation here): the *untruncated* kernel
sinc(x)·sinc(x/a) is the inverse transform of a brick wall convolved with a rectangle of width 1/a, i.e. a low-pass
with a **linear transition band of width f_in/a** centred on the cutoff. That is the least-squares-optimal filter
for a "spline transition" of order 1 [Burrus, Soewito & Gopinath 1992, secondary; `optimal-design-methods.md` §2].
The Lanczos kernel is that LS-optimal filter **rectangularly truncated at its own first zero crossing** |x| = a. So
for a large a it is a well-behaved, very sharp filter (ramp width 44100/a Hz at 44.1k) with poor stopband,
because the truncation edge is a slope discontinuity.

### 4.7 Gaussian, confined Gaussian, and why "Gauss" filters are not about stopband

The Gaussian minimises the product of rms duration and rms bandwidth (the uncertainty relation, attained only by the
Gaussian). Truncation spoils this; the *confined Gaussian* windows (Starosielec & Hägele 2014) minimise the rms
time-frequency product among windows of finite support, with the approximate confined Gaussian (ACG) in closed form
[Starosielec & Hägele 2014, Signal Processing 102, secondary; Remastero used an ACG with "alpha = 0.065" for a
4065-tap comparison filter, remastero-2025]. As sinc windows (table) Gaussians need 85 % more taps than Kaiser at 200
dB and the ACG fails beyond ~190 dB. A designer choosing a Gaussian window or a Gaussian filter (HQPlayer's
poly-sinc-gauss family, "Optimal time-frequency response" in the manual [[prior art](../../prior-art/README.md)]) is optimising the time-domain
compactness of the impulse response, not D; the price shows up as transition width. The Gaussian *filter* (a
Gaussian frequency response) is a different object from a Gaussian *window* on a sinc; see
topic 04 (`../04-phase-time-domain-apodizing/`) for time-domain criteria.

### 4.8 Tukey (cosine-tapered), the shape claimed for "most coefficients equal to sinc"

A Tukey window of taper fraction r is flat (w = 1, coefficients exactly sinc) over (1 − r)N and has raised-cosine
tapers over rN/2 at each end; r = 1 is Hann, r = 0 rectangular. Its edge is C¹ (value and slope continuous), so the
sidelobes decay as f^−3 with an amplitude ∝ 1/r². Half-transition b(A) = D/2 in bins (computed here, M = 16384,
`scripts/tukeylaw.py`):

| r | 60 dB | 80 | 100 | 120 | 140 | 160 |
|---|---|---|---|---|---|---|
| 0 (rect.) | 101 | 1019 | 10,132 (analytic) | | | |
| 0.02 | 65.7 | 126 | 297 | 614 | 1315 | 2908 |
| 0.05 | 38.1 | 54.6 | 161 | 327 | 725 | 1601 |
| 0.1 | 22.3 | 44.3 | 101 | 220 | 462 | 1020 |
| 0.2 | 12.5 | 30.2 | 61.3 | 140 | 300 | 650 |
| 0.5 | 8.3 | 16.4 | 36.3 | 84.1 | 180 | 392 |
| 1.0 (Hann) | 3.3 | 7.3 | 17.1 | 36.1 | 79.1 | 171 |
| Kaiser, best β | 1.8 | 2.5 | 3.2 | 3.9 | 4.6 | 5.3 |

Two facts follow. (1) Every Tukey window is a fixed-shape window in the sense of §2: past ~80 dB it needs 5× to
500× a Kaiser's length. (2) Keeping more coefficients equal to sinc (smaller r) makes every column worse. That
"coefficients equal to sinc" is a frequency-domain cost, and what it buys, is the subject of
`million-tap-class.md` §3 (the L2 optimality of truncation).

## 5. Kaiser at extreme attenuation (beyond double precision)

Multi-precision designs (PGGB reports 107-, 128- and 256-bit targets [remastero-2026-meas]) need D at A = 600–1600 dB,
where FFT checks in double are impossible. For the continuous Kaiser window the tail integral has a closed form: for
b > β/π, substituting x = √(π²u² − β²),

```
T(b) = (1/(π·I0(β))) · ∫_{x_b}^∞ sin(x)/√(x² + β²) dx,    ∫_0^∞ sin(x)/√(x²+β²) dx = (π/2)(I0(β) − L0(β))
```

(L0 = modified Struve function), so T needs only one finite quadrature, and |T(b)| ≤≈ 1/(π²·b·I0(β)). Computed here
at 40 digits (`scripts/kaiser_mp.py`): the envelope agrees with the exact maximum to 0.2–0.4 dB at β = 21.3 and 60,
and is 6 dB optimistic right at the main-lobe edge at β = 136. With I0(β) ~ e^β/√(2πβ), the best trade gives an
**asymptotic slope of 20·log10(e)·π/2 = 13.64 dB per unit of D**, slightly below Kaiser's empirical 14.36 [Kaiser
1974] fitted at moderate A. The Fuchs–Kaiser–Landau asymptotics (`tap-count-laws.md` §2) give the sizes directly, from
2e^(−πD/2)/(π√D) = δ: **D = 45.7 at 644 dB (107 bits), 54.9 at 770 dB (128 bits), 111.2 at 1,541 dB (256 bits)**.
Kaiser's formula gives 44.3, 53.1 and 106.8, i.e. it stays within 5 % to 1,500 dB. (The envelope bound used here before
gave 47, 56 and 112, which is an upper bound.)

Applied to Remastero's compact designs at 16×, 705.6k, with the passband to 20 kHz and the stopband from 22.05 kHz
(Δf/f_s = 0.0029053): a Kaiser needs about 15–16k taps for 107 bits, 18–19k for 128 bits and 37–39k for 256 bits,
against Remastero's "~50k", "~60k" and "~200k" [remastero-2026-meas] (computed here from the law; Remastero's metric
adds images, worth ≤ 1 bit). Their designs also hold the 20–22 kHz band to 4–9 bits, which a Kaiser with these
edges does not attempt, so the comparison is not like for like; it shows only that **107–256-bit accuracy below
20 kHz needs tens of thousands of taps, not millions**.

## 6. Limits of these results

- Large-N limit, cutoff far from 0 and Nyquist. For an L-band interpolator the cutoff is at most a few % of f_s from
  Nyquist only when L = 2; at L = 16 the cutoff is at f_s/32, hundreds of thousands of bins from Nyquist at N = 10^6.
- The Kaiser, DPSS, Dolph–Chebyshev and ultraspherical rows of §3 are solved without a grid (`scripts/ultra_limit.py`,
  ±0.0001 in D for the closed-form family); the Gaussian and confined-Gaussian rows are a grid search, ±0.3 %.
- D is the equal-ripple transition (δp = δs). For a criterion that weights passband and stopband differently, or uses
  rms instead of peak error, the ranking changes (the rectangular window is the L2 optimum, `million-tap-class.md` §3).
- Everything is in double precision except §5; T values below ~10^−15 relative (≈ 300 dB) are not resolved in §3.

## 7. Against the [engineering page on windowed sincs](../../engineering/windowed-sinc.md): what is confirmed, sharpened and superseded

That page measured D at N = 4097 for nine windows and found the Kaiser/HFT gap. Its measurements stand: every D in its table is
reproduced by the law to 0.3 %. These statements there, and in the [page on very long filters](../../engineering/very-long-filters.md), are sharpened here:

| Engineering notes | Here |
|---|---|
| tune β "slightly above the textbook formula for A ≥ 160 dB"; "raising β by about 0.1–0.2" | **Superseded.** Drop the textbook formula; β = πD/2 (§4.1), no fitted constants, any depth |
| D(A) ≈ (A − 7.95)/14.36 | Still a fair estimate (0.2–1.7 % short at 100–260 dB). **Superseded** as the reference by 2e^(−πD/2)/(π√D) = δ |
| using the Kaiser, Herrmann and Bellanger formulas at δ = 10^−10 "is extrapolation" | **Settled**: a theorem gives the exact law; Kaiser's and Bellanger's estimates hold to 4 %, Herrmann's does not (`tap-count-laws.md` §3) |
| flat-tops and 4-term windows "cost 25–35 % more taps" | **Depth-dependent**: HFT248D costs 152 % more than a Kaiser at 100 dB, 53 % at 200 dB, 22 % at 260 dB (§3) |
| 4-term BH and Nuttall windows "cannot reach 140 dB as sinc windows at all" | **Too strong**: Nuttall4b reaches 140 dB at D = 56, six times a Kaiser's length; the fast-decaying Nuttall4 at D = 20 (§2–3) |
| "a windowed sinc reaches roughly PSLL + 30 to 40 dB" | Confirmed and derived (§2) |
| DPSS "needs the same transition width as the best Kaiser to within 0.5 %" | **Corrected**: 0.8–2 % shorter at 100–260 dB |
| an equiripple design "about 5 % (equal ripple) to 30 % (relaxed passband) shorter" | **Sharpened**: 6.02 dB in the limit, 2.4–6 % fewer taps, at equal ripple; 28 % at 260 dB with a 10^−7 passband |
| Open: "whether Remez in double converges for 5k-tap, 200 dB designs" | **Settled**: double stops near 185 dB; quadruple precision converges in 4–10 exchanges at 200–282 dB and N up to 11,885 (`optimal-design-methods.md` §3) |

New here: the exact law and its N-independence; 40 windows; the geometric wall and its exponent; the
one closed form behind Kaiser, Saramäki, Dolph–Chebyshev and sinh; the check against a vendor's high-precision
measurements; the extreme-attenuation law.
