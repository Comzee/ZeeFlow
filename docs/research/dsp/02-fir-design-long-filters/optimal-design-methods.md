# Optimal and structured FIR design methods, and how each scales to 10^4–10^8 taps

**Summary.** Least squares, minimax (Parks–McClellan/Remez), linear programming, peak-constrained least squares (PCLS), frequency
sampling and Nyquist constraints, each with its defining optimisation, its cost as N grows, and its failure mode. Computed
here: a minimax filter is only 2–6 % shorter than a Kaiser design at equal ripple (§3.4), but 28 % shorter at 260 dB when the passband ripple is
relaxed to 10^−7 (§3.5); double-precision Remez and least-squares solvers fail near 150–185 dB, quadruple precision does
not. On the peak-against-rms frontier the Kaiser window lies within 0.2–0.6 dB of the optimum at 100 dB, 1.3 dB at 200 dB and
4.6 dB at 260 dB (§5). For million-tap audio filters the window method is within a few per cent of the optimal length.
Eigenfilters, constraints in time, and sparse structures are in `constrained-and-structured-designs.md`.

## Contents
1. The problem in one notation
2. Least squares (L2): truncation, transition bands, spline transitions, double-precision failure
3. Minimax (L∞): Chebyshev, Remez, Parks–McClellan, barycentric and scalable versions
4. Linear and convex programming; constrained designs (pointer)
5. Peak-constrained least squares (Adams; Selesnick–Lang–Burrus)
6. Nyquist (L-th band) and half-band constraints; when an interpolator should preserve the input samples
7. Frequency sampling, FFT-domain and whole-track interpolation
8. IFIR and frequency-response masking (pointer)
9. Scaling table, and how to reach 10^6 taps
10. Limits

The baseline (the [engineering page on windowed sincs](../../engineering/windowed-sinc.md)) has the tap-count formulas and Filip's statement that standard Remez codes fail
beyond degree ~500 [[engineering page on very long filters](../../engineering/very-long-filters.md)]; it does not develop the methods themselves.

---

## 1. Notation

A Type I (odd length N = 2M + 1, symmetric) filter has zero-phase response A(ω) = Σ_{k=0}^{M} a_k cos(kω), a
polynomial of degree M in x = cos ω. Every linear-phase design problem below is an approximation problem for A on
the bands of interest: passband [0, ω_p] with target 1, stopband [ω_s, π] with target 0, weights W(ω) > 0, and the
transition band (ω_p, ω_s) either left free ("don't care") or given a target. Interpolation filters for audio are
Type I: an odd length gives an integer group delay (the k = 0 polyphase branch lines up with the input samples),
and Types II–IV force zeros at ω = 0 or π that a low-pass does not want or that land at the output Nyquist, where they
are harmless but buy nothing (standard).

Two norms matter: L2, E₂ = ∫W(ω)²(A − D)² dω (error energy, i.e. the rms error of a white input), and L∞,
E∞ = max W|A − D| (peak error, i.e. worst-case ripple and image level). Audio specifications are written in L∞
(ripple in dB, attenuation in dB); arguments about "accuracy of reconstruction" are often L2 in disguise
(`million-tap-class.md` §3).

## 2. Least squares

### 2.1 Full band, no transition band: truncation is optimal

By Parseval, for the unweighted error over the whole circle, E₂ = 2π·Σ_n (h[n] − d[n])², where d = inverse transform
of D. The terms outside the filter's support are fixed, the terms inside are minimised by h[n] = d[n]. **So the
L2-optimal length-N approximation of any desired response is its rectangularly truncated impulse response.** For the
brick wall that is the rectangular-window sinc (derivation; standard, e.g. Oppenheim–Schafer, not re-read here). Its
L2 error decreases as 1/N, but its L∞ error does not decrease at all: the Gibbs overshoot stays at ≈ 9 % (−21 dB peak
error) for every N; only the width of the region where it occurs shrinks, as 1/N. Computed here, κ = ∫(A − D)² db in
bins is 0.103 for the rectangle against 0.35–0.61 for Kaiser and HFT248D (`million-tap-class.md` §3): the rectangle
really is the best in L2, by 5–8 dB, and the worst in L∞ by 150 dB or more.

### 2.2 With a transition band left free

With W = 0 in (ω_p, ω_s), the normal equations are (T + H)a = b with T Toeplitz and H Hankel (entries are integrals
of cos(kω)cos(lω) over the bands), an (M+1)×(M+1) dense system. The solution is smooth and has no Gibbs overshoot, its
error concentrates at the band edges. Cost: forming the matrix O(M²) entries, solving O(M³) directly; with the
structure, O(M²) (Levinson-type) or O(M log M) per conjugate-gradient iteration using FFT-based Toeplitz-plus-Hankel
products. Conditioning: the matrix is close to the prolate matrix, whose eigenvalues cluster near 0 and 1 with a
transition of width ~log M; deep designs need small error components in the near-null space, so precision is lost.

### 2.3 Spline transitions: closed form at any N

If instead the transition band gets a target, a p-th order spline from 1 to 0 of width Δω, the desired response is
the brick wall convolved with p rectangles of width Δω/p, and its inverse transform is

```
d[n] = (sin(ω_c n)/(π n)) · [ sin(Δω n/(2p)) / (Δω n/(2p)) ]^p
```

so by §2.1 its truncation is the L2-optimal length-N filter for that target [parks-burrus1987 eq. 3.32a–c, read in
part (same formula, derived by convolving P rectangles of width 1/P); Burrus, Soewito & Gopinath 1992, secondary;
karam-handbook §11.3.1.2]. It costs nothing at any N (closed form, O(N)), and it is a windowed sinc whose
"window" is a power of a sinc. **The Lanczos kernel sinc(x)·sinc(x/a) is the p = 1 case, with Δ = f_in/a**, truncated
at the first zero of its own window (`window-method.md` §4.6). So a long Lanczos kernel is, before truncation, an L2
optimum with a very narrow linear transition; its stopband weakness is the truncation of that optimum, not the optimum.

### 2.4 Eigenfilters, and least squares in double precision

The eigenfilter method [vaidyanathan-nguyen1987-eig; tkacenko2003 §I–II, both read in part] replaces the linear system by an
eigenvector problem. In 500-bit arithmetic it gives the least-squares filter to 0.05 dB (`constrained-and-structured-designs.md` §1).

**Computed here** (`scripts/remez_bary.py`, scipy `firls`, N = 801, passband to 0.5−D/N, stopband from 0.5+D/N):

| D | LS peak error (pass/stop) | LS rms stopband | minimax peak (§3.4) |
|---|---|---|---|
| 4 | 57.7 dB | 88.6 dB | 70.6 dB |
| 6 | 84.9 dB | 115.7 dB | 99.6 dB |
| 8 | 112.1 dB | 143.0 dB | 128.0 dB |
| 10 | 139.3 dB | 170.2 dB | 156.1 dB |
| 12 | 151.8 / 146.8 dB (solver precision lost) | 178.2 dB | 184.1 dB |

At equal length LS gives up ~15 dB of peak error against minimax and gains ~30 dB of rms stopband against its own
peak. scipy's `firls` (dense normal equations in double) stops improving near 150 dB: at D = 12 it should give
≈ 166 dB peak by the trend and gives 147–152 dB. **Deep LS designs need either extended precision or a
better-conditioned basis** (Chebyshev or a well-conditioned orthogonal basis instead of the normal equations).
The same failure was reported and diagnosed on DSP Stack Exchange [dspse-80893, read in full]: `firls(287, [0, .4, .6,
1], [1, 1, 0, 0])` stalls near −212 dB, worse than a Kaiser window of the same length; scipy's `firls` catches the
"matrix singular" error of `linalg.solve` and silently falls back to `lstsq` (Niemitalo); the cause is the
ill-conditioning of the normal equations when the don't-care band is wide for the length (Matt L.); a 150-bit mpmath
port of `firls` reaches below −400 dB and then beats the Kaiser design of equal first null, but rounding its taps to
double loses most of that (Niemitalo), and an LS design given the Kaiser design's own transition shape as its target
reproduces the Kaiser response to 10^−12 (Matt L.). Two lessons for this chain: a silent fallback can return a
non-optimal "LS" filter without warning, so every deep design must be checked on a dense grid (`design-numerics.md`
§5); and the tap rounding to double, not the design, sets the floor once the design is done in extended precision.

## 3. Minimax

### 3.1 The alternation theorem and the exchange algorithm

Chebyshev's theorem: A of degree M is the unique best weighted L∞ approximation on a compact set F (the union of the
bands) if and only if the error W(A − D) attains its maximum magnitude, with alternating signs, at at least M + 2
points of F [the statement as given in destevez-fosdem26 slide 6 for polynomials, read; Parks & McClellan 1972
apply it to x = cos ω]. Remez's exchange: guess M + 2 points, solve the (M+2)-unknown system A(x_j) + (−1)^j δ/W(x_j)
= D(x_j) for A and δ, locate the extrema of the new error, exchange, repeat. Parks & McClellan (1972) made it
practical for filters by never forming the system: δ has a closed form and A is evaluated by barycentric Lagrange
interpolation through M + 1 of the points [Parks & McClellan 1972; McClellan, Parks & Rabiner 1973, both
secondary]. Consequences of the theorem worth knowing: an optimal low-pass has M + 2 or M + 3 equal ripples ("extra-
ripple" filters), δp/δs = W_s/W_p exactly, and the ripples do not decay toward Nyquist (unlike a window's sidelobes),
so the stopband *energy* of a minimax design is the largest of all methods at equal peak.

### 3.2 Why it fails at large N, and the fixes

Each iteration costs O(M × grid), grid ≈ 16–32 points per extremum; memory O(grid). The failures at large N are
numerical, not algorithmic [[engineering page on very long filters](../../engineering/very-long-filters.md) citing Filip; destevez-fosdem26 slide 12, read]:

1. *Interpolation instability.* The Lagrange weights b_k = 1/Π_{j≠k}(x_k − x_j) over- and underflow and lose
   relative accuracy when M is large or the points cluster. The barycentric "second form" is backward stable for
   Chebyshev-like point sets [Berrut & Trefethen 2004; Higham 2004, secondary]; Filip computes the weights with
   scaling and in extended precision when needed.
2. *Grid too coarse / extremum search.* On a fixed dense grid the extrema are found only to grid resolution, and near
   convergence δ changes by less than the grid error. Filip and pm-remez replace the grid search by local Chebyshev
   "proxy" interpolants of the error on short subintervals and find their critical points as eigenvalues of a
   colleague matrix [filip2016 §6.2, read in full]. The search evaluates E about 4n–8n times and is data-parallel over
   subintervals (3.3× on four cores for the largest example) [filip2016 §6.2, Table 7].
3. *Initialisation.* Uniform initial references fail to converge at high degree; Filip's heuristic is "reference
   scaling": design the degree ⌊n/2⌋ problem, keep its ⌊n/2⌋+2 final references and add the rest uniformly between
   them, recursively; it rests on the proportion of references per band being asymptotically constant in n. Over
   more than 70 test filters of degree hundreds to thousands, reference scaling always converged, uniform
   initialisation failed on more than 30 %, and approximate-Fekete-point initialisation failed on about 5 % (all of
   degree ≥ 1000) [filip2016 §4.3–4.4, read in full]. The failure mechanism is numerical: for his degree-520 comb
   example the uniform start has a levelled error of 1.5·10^−21 and a condition number 6.6·10^20 ≈ 73,000/u, so double
   gives δ wrong by a factor 400; the scaled start has δ ≈ 1.5·10^−7 and condition 6.9·10^6 [filip2016 §5].
4. *Depth.* δ ~ 10^−10 to 10^−13 means the interpolated A must be accurate to well below δ while its values are O(1):
   in double this leaves only 3–6 digits for the exchange to work with. Filip's MPFR build uses 165 bits by default
   ("150–200 bits of precision are more than enough"), and he remarks that "filters with minimax error δ < 10^−10
   seldom seem to be required" [filip2016 §5]: audio's 200–260 dB targets are exactly that rare case.

Pachón & Trefethen (2009) gave the barycentric-Remez formulation for best polynomial approximation in Chebfun: the
trial polynomial is represented by its values at the n + 2 reference points and evaluated with the barycentric
formula, forward stable for point sets with a small Lebesgue constant (Higham), which made degrees in the hundreds
"routine" and reached degree 10,000 for |x| [pachon-trefethen2009 abstract, §3, §5, read in part]; Filip's `firpm` (C++, Eigen, optional MPFR; BSD since 2024) and Estévez's `pm-remez`
(Rust with a Python package, arbitrary response and weights, higher-precision backends; presented at FOSDEM,
2026-02-01) are the open implementations that converge where SciPy's translation of the 1973 Fortran and GNU
Radio's code do not [destevez-fosdem26 slides 10–12, read; firpm-readme, read]. A fork of `pm-remez` designs in double-double, with the root finding still in binary64
(https://github.com/barstoolbluz/pm-remez, branch `r20-extended-precision`, commit f0505e47, read in part); no long design was found in it.

### 3.3 Scaling to 10^4–10^8

The largest published minimax FIR found is Filip's Example 1.4, a type II lowpass of degree n = 13·4096 = 53,248
(length ≈ 106,498) for an 8192-channel channelizer prototype, passband [0, π/8192], stopband [3π/8192, π], unit
weight [filip2016 §1, read in full]. Only his code converged (MATLAB, SciPy, GNU Radio and two other Remez codes did
not); it needed 80-bit long double and reference scaling applied twice (6, 3, 3 iterations), and took 538 s sequential,
163 s on four cores (2015 Xeon) [filip2016 Tables 2, 6, 7]. Its error (Figure 6) equioscillates at about ±9·10^−11, i.e.
**≈ 201 dB at D = N·Δf = 106,498/8192 = 13.0**. The isolated-edge limit at D = 13 is 198.5 dB (`tap-count-laws.md` §2); this
design is better because its edge is not isolated: the cutoff is only 13 bins from 0 Hz, so there is hardly any passband to
hold flat. Quadruple-precision designs with the same geometry (edges 6.5 and 19.5 bins from 0 Hz) give 200.84, 200.94 and
200.99 dB at N = 801, 1601 and 3201 (`scripts/out/remez_narrow.out`). (An earlier version of this file read the gap as "A grows by 0.3 dB per doubling of N". It does not:
quadruple-precision designs at N = 401–6401 converge to the limit, `tap-count-laws.md` §3.)

Nothing at 10^6 was found. It is not needed: D(A) is independent of N, so the gain of a 10^6-tap minimax design over a
Kaiser is known (6 dB, 2.4 % of the length at 260 dB), and §9 shows how to turn a 10^3-tap equal-ripple design into a 10^6-tap one. A
minimax filter can still be useful at large N when the *specification* is not one a window can express (relaxed passband,
§3.5; arbitrary weights, §4).

*Stretching a small design.* Comoretto (Arcetri, 2007) designs very long narrowband filters by running Remez at
N/k taps on a k-times coarser grid, zero-padding its spectrum k-fold (FFT interpolation of the taps), and re-fitting
the few end taps that the stretch spoils with an L^12 optimiser; his largest was 8,192 taps (82 dB), the Remez code
he used failing above 256 taps [comoretto2007, read in full]. In 2020 he published a 14,336-tap one, stretched 16 times, with the
end taps' discontinuity removed before the stretch and put back after (60 dB at the edge) [comoretto2020]. The stretch keeps D = N·Δf/f_s, and so the attenuation,
of the small design: it is the constructive form of the N-independence of D(A). The end-tap refit is the costly part (2 h for
200 taps in 2007); the transfer of §9 avoids it by interpolating the design's envelope instead of the taps.

### 3.4 Minimax vs the best window, computed

Quadruple precision (113-bit) barycentric Remez, `scripts/remez_quad.c` driven by `scripts/remez_quad.py`: 16 grid points per
extremum (which reads the ripple about 0.04 dB low), unit weights, cutoff f_s/4. **The starting reference is analytic**: in the
large-N limit the extrema of the optimal filter lie at b_j = √(j² + (D/2)²) bins from the cutoff, j = 0, 1, 2, …, on both
sides. That is the limit of the closed-form interpolation points of [shen-strang1999 Theorem 7], and it replaces both the
uniform start that fails and Filip's recursive "reference scaling". **Every design tried converged, in 4–6 exchanges**, at
D = 4–19 and N = 401–6401 (`scripts/out/remez_equal.out`):

| D | A, minimax (N = 1601) | theorem, N → ∞ | best Kaiser D at that A | minimax saving |
|---|---|---|---|---|
| 4 | 70.89 dB | 70.54 | 4.43 | 10 % |
| 8 | 128.22 dB | 128.12 | 8.43 | 5 % |
| 12 | 184.40 dB | 184.46 | 12.43 | 3.4 % |
| 14 | 212.24 dB | 212.42 | 14.42 | 2.9 % |
| 17 | 254.03 dB | 254.19 | 17.42 | 2.4 % |
| 19 | 281.71 dB | 281.96 | 19.42 | 2.1 % |

The advantage is a constant 6.02 dB in the limit (`tap-count-laws.md` §2), i.e. 0.43 in D, and shrinks relatively as A grows.
Against DPSS it is 0.24–0.27 in D.

*What precision is needed.* The same algorithm in double (`scripts/remez_bary.py`) agrees to 185 dB; above that it returned
δ values whose dense-grid check failed (error 7·10^−10 where δ was 3·10^−11) or crashed in the extremum search: **an untuned
double-precision Remez stops working at about 185 dB** at N = 400–1600. A 40-digit mpmath version (`scripts/remez_mp.py`,
N = 201) reaches 254 dB and agrees with the quadruple-precision code. Its failures at D = 14 and 18, reported here before as
"stalls", were a defect of its simple extremum picker; the C code converges at both. Quadruple precision has 34 digits and
spends 13 on δ = 10^−13, which leaves a comfortable margin at every audio depth.

*What it costs.* N = 11,885 at 260 dB, the right-sized interpolator's job (0–21,017/22,050 Hz at 705.6 kHz), took 7 exchanges and
about four minutes on two threads (`remez_quad.py c1`): 260.05 dB, against 12,207 taps for the Kaiser.

### 3.5 Relaxing the passband: where minimax really wins

A window forces δp = δs. A minimax design can set δp ≫ δs. Weighted designs at N = 801 (`scripts/remez_bary.py`):

| D | δp/δs | A_s (stop) | A_p (pass ripple) | Kaiser's estimate D̂ from (A_s + A_p)/2 | D/D̂ |
|---|---|---|---|---|---|
| 6 | 1 | 99.6 | 99.6 | 5.93 | 1.01 |
| 6 | 10^6 | 167.5 | 47.5 | 6.47 | 0.93 |
| 8 | 10^4 | 170.9 | 90.9 | 8.08 | 0.99 |
| 10 | 10^2 | 176.7 | 136.7 | 9.84 | 1.02 |
| 10 | 10^6 | 221.3 | 101.3 | 10.16 | 0.98 |
| 12 | 10^6 | 248.3 | 128.3 | 12.01 | 1.00 |

In quadruple precision, N = 1601 (`scripts/out/remez_weighted_q.out`; A_s, with A_p = A_s − 20 log10(δp/δs)):

| D | δp/δs = 1 | 10^2 | 10^4 | 10^6 | 10^8 |
|---|---|---|---|---|---|
| 8 | 128.2 | 149.0 | 170.9 | 194.3 | 219.1 |
| 10 | 156.5 | 177.1 | 198.5 | 221.4 | 245.2 |
| 12 | 184.4 | 205.0 | 226.3 | 248.6 | 272.0 |
| 13 | 198.4 | 218.9 | 240.2 | 262.2 | 285.3 |
| 14 | 212.2 | 232.8 | 254.1 | 275.9 | 298.8 |

The mean (A_s + A_p)/2 exceeds the equal-ripple value by 0.5–0.8 dB at 10^2, 1.9–2.7 dB at 10^4, 3.8–6.1 dB at 10^6: the geometric mean fixes
the exponent, and the prefactor adds a small bonus that shrinks with D.

So Kaiser's equiripple estimate D ≈ (−20 log10 √(δp δs) − 13)/14.6 [Kaiser 1974 via [engineering page on windowed sincs](../../engineering/windowed-sinc.md)] holds to ±3 % even at
248 dB stopband: **a minimax filter's length is set by the geometric mean of the two ripples.** A 260-dB stopband with
a passband ripple of 10^−7 (8.7·10^−7 dB, Dunn echoes at −140 dB, far below any audibility claim) needs D ≈ 12.8,
against 17.8 for the best window: 28 % fewer taps; at 10^−6 passband ripple, 32 % fewer. A full-size check: at the
right-sized interpolator's edges, N = 8,681 (D = 12.71) reaches 258.2 dB with a passband ripple of 1.2·10^−7, 29 % shorter than
the 260-dB Kaiser. This is the only large saving any optimal method offers over a good window for audio interpolators.

### 3.6 What minimax costs in the time domain

Equal-ripple passband error of amplitude δp with ripple period Δ (Hz) is a pair of echoes at ±1/Δ of amplitude
δp/2 [Dunn 1998 via [engineering page on windowed sincs](../../engineering/windowed-sinc.md)]. A minimax filter's ripples have a period of about two bins (2f_s/N), so its echoes
sit near ±N/(2f_s), i.e. at the two ends of the impulse response, which is where an equiripple design concentrates
its "excess" (the end taps are larger than a window's), at about −20 log10(δp/2). At δp = 10^−7 that is −146 dB. The equal stopband ripples also mean a constant-level "comb" of images instead of a decaying one; with
δs = 10^−13 (−260 dB) this is below any DAC's noise by > 100 dB (inference).

## 4. Linear and convex programming; constrained designs

Minimax design is a linear program [rabiner1972-lp; selesnick-el713], and as such admits any further linear constraint: Nyquist
zeros, a bound on the impulse response beyond a given time, a bound on the step response. **Corrected:** an earlier version said that LP
"cannot reach 140–260 dB in double at all". It can, by iterative refinement of the solution [gleixner2015]: with a double-precision
solver and 80-bit residuals, two or three passes reach 250 dB and agree with the quadruple-precision Remez to 0.08 dB. Dense LP
stays practical only to N ≈ 10^3. The formulation, the computed designs and what each constraint costs are in
`constrained-and-structured-designs.md` §2–4 and §6.

## 5. Peak-constrained least squares

Adams (1991) minimised stopband energy subject to peak-gain constraints; Selesnick, Lang & Burrus (1996) generalised
to "constrained least squares without specified transition bands": minimise the L2 error over the whole band, the
transition included, subject to |A − D| ≤ δ_p in the passband and |A| ≤ δ_s in the stopband, with the band edges emerging
from the constraints; solved by an exchange of the active constraint set, each step an equality-constrained LS solve whose
Lagrange multipliers are checked [selesnick-lang-burrus1996, read in part: §1–5; karam-handbook §11.4.1.7, read]. Their
argument is that a "don't care" band is justified only if the input really has no energy there; for an audio interpolator
that is exactly the question of the 20–22.05 kHz band. They report lowpass designs "of lengths over 3,000" and convergence
in 4–7 exchanges for N = 61; convergence is observed, not proven. Adams & Sullivan
(1998) prove the *PCLS tradeoff theorem*: the curve of total squared error against peak error decreases monotonically
and ends with zero slope at both ends, for any filter class (FIR, IIR, complex, analog), so "starting from the MM
solution, a very large reduction in the total squared error can be obtained at the expense of a very small increase in
the peak error" and vice versa from LS; LS and minimax are "the two special cases of PCLS solutions that have the
worst performance tradeoffs" [adams-pcls1998 §I, III-D, read in part]. Their algorithm combines multiple exchanges of
active constraints with the Goldfarb–Idnani dual QP (chosen after testing more than 30 single-exchange QP methods),
fast and guaranteed to converge [adams-pcls1998 §I, IV]. Two formulations exist [karam-handbook §11.4.1.7]: (a) bounds
on the local extrema only, no band edges: any ripple bound is feasible at any N, the transition widens by itself, and
at tight enough bounds the solution *is* the equiripple filter; (b) a QP with fixed band edges and bounds on the whole
bands: infeasible if the edges are too close or δ too small for N. The PCLS solution interpolates between LS (no
constraint active: Gibbs-free but large peaks near the edges) and minimax (all constraints active). For audio it is
the most defensible optimum: it bounds the
peak ripple and image level to the specification while putting as little energy as possible into the error,
i.e. it minimises the rms reconstruction error of white content subject to an L∞ spec (§2.1 and
`million-tap-class.md` §3). Cost: like LS per iteration, O(M²) to O(M³) dense, with a small number of exchanges;
precision limits as in §2.4.

**The tradeoff curve, computed here** at three depths in 500-bit arithmetic (`scripts/pcls_mp.py`, `scripts/out/pcls_mp.out`): N = 199, edges
π/2 ∓ D·π/N, unit weights, the QP solved by the Goldfarb–Idnani dual method; the peaks agree with the quadruple-precision Remez. Peak / rms
error, dB below unity:

| Design | D = 6.4 | D = 13.5 | D = 17.8 |
|---|---|---|---|
| minimax + 0.05 dB | 105.31 / 108.89 | 206.19 / 209.44 | 267.72 / 271.02 |
| PCLS, + 1 dB | 104.36 / 111.86 | 205.24 / 211.23 | 266.77 / 272.38 |
| PCLS, + 3 dB | 102.36 / 113.93 | 203.24 / 212.65 | 264.77 / 273.55 |
| PCLS, + 6 dB | 99.36 / 114.95 | 200.24 / 213.44 | 261.77 / 274.21 |
| least squares | 91.03 / 115.73 | 189.60 / 214.04 | 250.41 / 274.70 |
| **Kaiser, best β** | **100.12 / 114.56** | **200.20 / 212.16** | **260.30 / 269.78** |
| *best possible rms at Kaiser's peak* | *114.79* | *213.44* | *274.34* |
| *Kaiser's distance from the frontier* | *0.2 dB* | *1.3 dB* | *4.6 dB* |
| ultraspherical μ = 0.5, best β | 103.26 / 110.51 | 203.59 / 210.29 | 261.14 / 267.33 |
| *its distance from the frontier* | *2.8 dB* | *2.2 dB* | *6.9 dB* |

An older run at N = 401 in double precision (`scripts/pcls.py`; 70 and 99 dB) has the same shape and put the Kaiser within
0.1–0.6 dB of the frontier. Results:

1. **Adams' knee is real at every depth, and flatter when deep.** Giving up 1 dB of peak buys 3.0 dB of rms at 105 dB, 1.8 dB at 206 dB and
   1.4 dB at 268 dB (at N = 199; the first figure is 5.6 dB at N = 401, because a minimax filter's ripple does not decay and its rms error grows with the band's width in bins).
2. **Corrected: the Kaiser window is on the frontier only at moderate depth.** This file used to state it without a depth, from the 70- and 99-dB runs.
   At 200 dB the gap is 1.3 dB and at 260 dB 4.6 dB. "A window is very nearly the PCLS optimum" holds at 100 dB and is a fair
   approximation at 200 dB.
3. The windows with μ < 1 that beat Kaiser in peak error (`window-method.md` §4.2) pay for it in rms error, and lie further from the frontier.
4. None of this changes a length by more than a few per cent: 4.6 dB of rms at 260 dB is an error of 10^−13.7 against 10^−13.5. For an
   audio interpolator the choice between them is a matter of principle, not of sound (own judgement).

No published PCLS design above about 3,000 taps [selesnick-lang-burrus1996] or 10^−7 was found.

## 6. Nyquist (L-th band) and half-band constraints

**Definition.** An L-fold interpolation filter is Nyquist (L-th band) if h[c + jL] = 0 for j ≠ 0. Then the k = 0
polyphase branch is a pure delay and every input sample reappears unchanged in the output. Equivalent frequency
statement: Σ_{m=0}^{L−1} H(ω + 2πm/L) = L·h[c] (constant), i.e. the response and its L − 1 shifted copies add to a
constant (derivation: the polyphase decomposition; standard, e.g. Vaidyanathan's *Multirate Systems*, not re-read).

**Consequences.**
- For L = 2 (half-band) the constant-sum condition forces A(π/2) = 1/2 (−6 dB at the input Nyquist) and δp = δs,
  and every other tap is zero: half the multiplications are free. A half-band filter's transition is
  necessarily symmetric about the input Nyquist, so **images of content within Δ/2 below Nyquist leak**, and content
  between f_in/2 − Δ/2 and f_in/2 is attenuated. This is the "transition straddles Nyquist" choice [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)].
- A windowed sinc with cutoff exactly f_in/2 is Nyquist at *any* window, since the sinc's zeros are at the input
  instants and multiplying by w keeps them. sinc-Mx (−3 dB measured at 21,024 Hz) is not Nyquist.
- Optimal Nyquist filters: Mintzer (1982) designed minimax Nyquist filters; Vaidyanathan & Nguyen (1987) gave
  eigenfilter Nyquist designs; for half-band filters the standard trick designs a one-band "auxiliary" filter G of
  half the length by Remez (passband to 2ω_p, transition to π) and forms H(z) = ½[G(z²) + z^−(N−1)/2], which meets the
  half-band symmetry and the zero taps exactly instead of approximately, halves the Remez problem, and gives a
  structure whose stopband sensitivity is as low as its passband sensitivity; it extends to M-th band filters
  [vaidyanathan-nguyen1987, read in full; Mintzer 1982, secondary]. The windowed sinc is again within a few %
  of these, since a Nyquist-cutoff sinc meets the constraint automatically. Computed cost of the constraint: 0–1.3 dB at equal
  ripple, but 37–40 dB, i.e. the whole gain, for a relaxed passband (`constrained-and-structured-designs.md` §3).

**Should an interpolator preserve the input samples?** The argument for: the output passes exactly through the
given data, so a cascade "upsample then downsample by the same factor" is lossless and the k = 0 branch costs nothing.
The argument against: the transition must straddle f_in/2, so either the last few Hz below Nyquist are attenuated and
the first few above leak as images (a long filter makes both bands a few Hz wide), or one gives up the property and
puts the whole transition below f_in/2 (sinc-Mx). Mathematically the choice is about **≈ D·f_s/(2N) Hz at the top of
the band** (7 Hz for a million taps at 705.6k and 200 dB). It is not about the audio band. The property is also not
preserved through anything that follows (volume, noise shaping, a DAC's own filters), so its value is in test and
cascade design, not in the sound (inference). Sampling-theory aspects belong to topic 01 (`../01-sampling-theory/`).

**Decimation is the transpose.** A decimation filter is the same low-pass run at the high rate; every method and law
here applies unchanged. The specification differs in one place: for a decimator the stopband edge decides *aliasing*
into the output band instead of imaging above it. A stopband from f_out/2 gives no aliasing at all; a stopband from
f_out − f_p (the half-band choice, e.g. 24.1 kHz for 44.1k output with a 20-kHz passband) lets content between f_out/2
and f_out − f_p alias into the band f_p…f_out/2, above the passband, at full level ("aliasing allowed above the
passband", SoX's `-a` [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]). That is the origin of the alias products a 44.1k recording may carry just below
22.05 kHz (ADC-side filters: topic 12, `../12-decimation-adc-src-quality-mqa/`).

## 7. Frequency sampling, FFT-domain and whole-track interpolation

*Frequency sampling* [Rabiner, Gold & McGonegal 1970, secondary]: specify H at the N DFT frequencies (1 in the
passband, 0 in the stopband, a few optimised values in the transition) and invert by DFT. Without transition samples
the result is the **Dirichlet kernel**, the periodic sinc, i.e. a rectangular window applied to a time-aliased sinc;
L∞ behaviour like the rectangle (−21 dB overshoot between the samples of H). With 1–3 optimised transition samples
the stopband reaches 40–100 dB at moderate N. Cost O(N log N) at any N.

*FFT-domain interpolation of a whole block* (zero-padding the spectrum of an entire track, as in
PGGB's earlier "Nyquist–Shannon engine" [remastero-2026]) is
frequency sampling with the transition at one bin: the interpolation is exact for a signal that is periodic in the
block and band-limited to the retained bins. For a real track the block boundary acts as a discontinuity of size
J = x[end] − x[start] (plus derivative jumps), whose band-limited interpolation error decays like J/(π·n) at n input
samples from the boundary (derivation from the Dirichlet kernel's 1/n envelope). Tracks that start and end in
silence have J ≈ 0, which is why whole-track interpolation works in practice. This also explains a published test:
Remastero's 2025 "reconstruction accuracy" comparison used a *periodic* band-limited sawtooth with harmonics up to
"just short of" 22.05 kHz [remastero-2025, read]; on a periodic signal a whole-block DFT interpolator is exact by
construction and every finite FIR has a transition at the top of the band, so that test measures transition width
near Nyquist and block periodicity, not a general reconstruction property (inference from the stated test conditions).

*Tapering the spectral edge* turns whole-track FFT resampling back into a windowed-sinc filter. Salmi & Välimäki
(2026), improving Välimäki & Bilbao's whole-file FFT converter, show the effect and the fix [salmi2026, read in full,
CC BY]: zero-padding the spectrum of a whole file leaves a step at the old Nyquist frequency that rings "throughout
the signal" (about −60 dB in their 8 kHz → 22.05 kHz example; Gibbs ringing at Nyquist, distinct from passband ripple).
Tapering the top L bins with W = boxcar ⊛ (kernel window S) makes the time-domain response the product of the
Dirichlet kernel and S's transform, i.e. exactly the windowed sinc of `window-method.md` with the roles of time and
frequency exchanged; they derive a "double Dolph–Chebyshev" kernel with prescribed sidelobe level and find that with
a 1,102.5-Hz-wide taper at 44.1 kHz it brings the response below −150 dB within 6.45 ms (pre- and post-ringing
together), "91 % faster" than the cosine (Tukey) taper, and that the taper costs less than an overlap-add FIR of the
same response. So FFT-domain resampling is not a different kind of filter: untapered it is the rectangular-window
case (worst in L∞, `window-method.md` §2), tapered it obeys the same tail law, and its quality is set by the taper's
width and shape exactly as a window's is (inference from their construction, which is the time–frequency dual of §1
of `window-method.md`).

## 8. IFIR and frequency-response masking

Both build a narrow transition from stretched sparse filters; they save multiplications, not latency or ringing. Principles, a published case
and computed costs at 260 dB are in `constrained-and-structured-designs.md` §5. For an R = 16 audio interpolator the simple alternative is a
×2 cascade, which realises the narrow transition at 88.2k: 6,760 multiplications per output sample instead of 53,756 for a 14.6-Hz
transition at 260 dB, 8× fewer, for the same response to within the stopband floor (`scripts/out/sparse_cost.out`). The single-stage million-tap form is
an implementation choice, not a property of the response (structures: topic 03, `../03-multirate-structures-and-src-code/`).

## 9. Scaling table, and how to reach 10^6 taps

| Method | Optimises | Cost to design at N | Practical N, and precision | Best use here |
|---|---|---|---|---|
| Window (Kaiser, ultraspherical, DPSS) | nothing explicitly; D within 1–6 % of minimax | O(N) closed form (DPSS: eigenvector) | any | the default at every length |
| Spline-transition LS / Lanczos | L2 with a given transition shape | O(N) closed form | any | when L2 is the criterion |
| General LS / eigenfilter | L2 / Rayleigh quotient | O(N²)–O(N³) dense | ~10^4; double fails near 150 dB | moderate N, rms criteria |
| Minimax (robust Remez) | L∞, any weights | O(N·grid) per iteration, 4–30 iterations | ~10^5 published (Filip, 106k taps, ≈ 201 dB); 11,885 taps at 260 dB here in 4 min; double fails near 185 dB, quadruple does not (to 282 dB equal ripple, 326 dB weighted) | relaxed-passband designs (§3.5) |
| LP / SOCP | L∞ with any linear constraint | dense, O(N²·grid) per iteration | ~10^3; any depth with iterative refinement | constraint research |
| PCLS | L2 subject to L∞ | LS × number of active constraints | ~3,000 published; 199 taps at 268 dB here | when both errors matter |
| Transfer of a small design | as the small design | O(N) | any; **equal ripple only** | optimal designs at 10^4–10^6 taps |
| Frequency sampling / whole-block FFT | exact on block-periodic signals | O(N log N) | any | offline whole-track processing |
| IFIR / FRM / multistage | cost, not response | as its subfilters | any | implementation (topic 03) |

**Transfer: design once at 601 taps, use at a million** (own derivation; `scripts/transfer.py`, `scripts/out/transfer.out`). Any symmetric low-pass can be written
π·n·h[n] = p(x)·sin(ω_c n) + q(x)·cos(ω_c n) with x = 2n/N. For an isolated edge p and q do not depend on N or ω_c in the large-N limit, so
interpolating them from a small design gives the filter of any length and cutoff. Tested on least-squares designs of N = 601:

| Design | itself, pass / stop peak | moved to C1's band (N ≈ 9–12k) | moved to 1,048,559 taps |
|---|---|---|---|
| D = 17.8, equal weights | 245.9 / 245.9 dB | 247.9 / 246.0 | 256.7 / 253.8 |
| D = 13, δp/δs weight 10^6 | 125.4 / 245.4 | 126.1 / **156.8** | 129.8 / **159.1** |
| D = 14, δp/δs weight 10^6 | 138.8 / 259.0 | 139.6 / **164.9** | 143.5 / **177.8** |

**It works for equal ripple and fails for a relaxed passband.** With equal weights a million-tap design keeps its full depth. With a relaxed passband the stopband
comes out 80–95 dB too shallow. The probable reason is that the design's edge is not isolated at the precision needed: the large passband ripple of the
mirror edge at −ω_c reaches the stopband at about δp divided by the distance in bins, and that part changes with N and ω_c (inference from the levels; not isolated). A relaxed-passband design must
therefore be computed at its own length and edges. By the O(N²) cost of the quadruple-precision Remez, a 77,000-tap first stage (C3) would take on the order of ten hours on two
threads (extrapolated from the 11,885-tap run; not attempted).

## 10. Limits

- Minimax: quadruple precision, N ≤ 11,885, up to 282 dB at equal ripple and 326 dB weighted; nothing was designed here at 10^5–10^6 taps by exchange. The grid (16 points per extremum) reads the
  ripple about 0.04 dB low.
- PCLS: N = 199 only at 200 and 260 dB. The distance of a window from the frontier may depend on N, because the rms is taken over the whole band.
- The transfer was tested on least-squares designs, not on minimax ones.
- Adams 1991 and Burrus et al. 1992 were not obtained ([still to read](../still-to-read.md)); their results are taken from later papers that were read.
- The multiplication counts ignore memory traffic (topic 03, topic 10).
