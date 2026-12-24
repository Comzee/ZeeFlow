# Constrained and structured designs: eigenfilters, linear programming, Nyquist and time-domain constraints, masking

**Summary.** What the methods between "window" and "Remez" deliver at audio depths, computed here in extended precision.
Eigenfilters equal least squares to 0.05 dB and are worse conditioned (§1). A
linear-programming solver in plain double reaches 250 dB once its solution is refined in 80-bit arithmetic (§2). The Nyquist constraint is almost free at
equal ripple (0–1.3 dB) but takes away the whole gain of a relaxed passband (37–40 dB) (§3). Bounding the pre-ringing directly shortens it by
only 5–19 % against a Kaiser window (§4). Masking saves arithmetic only against a direct form; an audio ×16 interpolator
is served better by a ×2 cascade or an FFT; piecewise-polynomial filters need as few operations as the FFT, but in words of 140–220 bits (§5).

## Contents
1. Eigenfilters
2. Linear programming at 200 dB: iterative refinement
3. Nyquist (L-th band) constraints
4. Time-domain constraints: a pre-ringing budget, a step-overshoot limit
5. Frequency-response masking, IFIR, cascades and piecewise polynomials: what structure saves
6. Which specifications are convex, and which are not
7. Limits

`optimal-design-methods.md` has the main line (least squares, minimax, PCLS). This file holds the methods that add a
constraint or a structure. Notation: D = N·Δf/f_s, A = −20 log10 δ, Type I filters of N = 2M + 1 taps.

## 1. Eigenfilters

**The method** [vaidyanathan-nguyen1987-eig §II, read]. Write A(ω) = bᵀc(ω) with c = (1, cos ω, …, cos Mω). The stopband energy is
bᵀP_s b with P_s = ∫_stop c cᵀ. For the passband, instead of comparing A with 1 (which gives the linear term of ordinary
least squares), compare it with its own value at a reference frequency ω₀, usually 0: the deviation is bᵀ(c(ω₀) − c(ω)), a
quadratic form without a linear term. So

```
minimise  bᵀP b / bᵀb,     P = α·P_s + (1 − α)·P_p,     P_p = ∫_pass (c(ω₀) − c(ω))(c(ω₀) − c(ω))ᵀ dω
```

and the filter is the eigenvector of the smallest eigenvalue of P. No linear system is solved; linear side conditions (zero
taps, flatness at DC) are imposed by shrinking the vector space; an iteration that feeds the error back as a weight makes the
result nearly equiripple. The DPSS window is the special case of pure energy concentration (`window-method.md` §4.1).

**What it is worth against least squares** (computed here in 500-bit arithmetic, `scripts/eigen_ls.py`,
`scripts/out/eigen_ls.out`):

| N | D | eigenfilter, peak pass / stop | least squares, peak pass / stop | λ_min of P | λ_min of the LS matrix |
|---|---|---|---|---|---|
| 201 | 6.0 | 84.71 / 84.68 dB | 84.70 / 84.70 | 2·10^−11 | 2·10^−7 |
| 201 | 13.5 | 187.72 / 187.68 | 187.71 / 187.71 | 1·10^−21 | 1·10^−17 |
| 301 | 13.5 | 187.26 / 187.24 | 187.25 / 187.25 | 8·10^−22 | 1·10^−17 |
| 201 | 17.8 | 247.89 / 247.84 | 247.88 / 247.88 | 1·10^−27 | 1·10^−23 |

The two are the same filter for every practical purpose, so the eigenfilter shares least squares' loss of about 17–20 dB of peak
error against minimax. Its matrix is much closer to singular: the smallest eigenvalue falls below double precision's 10^−16 relative
to the largest somewhere between D = 6 and D = 13.5, so a deep eigenfilter needs extended precision even sooner than least squares
does (inference from the eigenvalues; no double-precision run was made). The weight α moves error between the bands, about 9 dB each way per factor
of 100 near the balance (N = 201, D = 13.5: 198.3 / 180.1 dB at α = 0.01).

Raza & Liu point out a weakness that the textbook accounts omit: the passband gain itself is not controlled, only its
flatness relative to the reference, and for some specifications the solution has a passband level tens of dB away from the
intended one; a constraint on the reference response cures it [raza-liu2018, read in part]. With the reference at DC and a
low-pass that extends to DC, as here, the problem does not arise.

## 2. Linear programming at 200 dB

**The formulation.** Minimise δ over the taps and δ subject to −δ ≤ W(ω_i)(A(ω_i) − D(ω_i)) ≤ δ on a grid [rabiner1972-lp;
selesnick-el713, linprog]. It gives the same filter as Remez and is much slower. Its value is that *any* further condition that
is linear in the taps can be added: Rabiner's own example bounds the ripple of the step response, trading it against the
frequency ripple of a 25-tap filter [rabiner1972-lp, last design section].

**The precision barrier is not one.** LP solvers work to a feasibility tolerance of about 10^−9, so a single solve stops near
180 dB. An earlier version of this topic concluded that "LP cannot reach 140–260 dB in double at all". That is wrong. *Iterative refinement*
[gleixner2015, abstract] removes the limit: given a solution, compute its residual in higher precision, scale it up to order
one, solve the *same* LP for the correction with the same double-precision solver, and add. Each pass gains the solver's own
number of digits. Computed here with HiGHS and an 80-bit residual (`scripts/convex_design.py` part 1):

| N | D | δp/δs | LP, stopband | passes | quadruple-precision Remez |
|---|---|---|---|---|---|
| 121 | 6 | 1 | 98.26 dB | 2 | 98.24 |
| 121 | 13.5 | 1 | 205.28 | 2 | 205.25 |
| 201 | 13.5 | 1 | 204.39 | 2 | 204.37 |
| 201 | 17 | 1 | 253.86 | 2 | 253.88 |
| 121 | 12 | 10^6 | 250.32 | 3 | 250.29 |

Agreement is within 0.08 dB in all six cases run, which is the effect of the two different grids.

The cost stays that of LP: a dense matrix of (N/2 + 1) columns and about 10·N rows, practical to N ≈ 10³. For audio lengths
beyond that, the result is transferred (`optimal-design-methods.md` §9).

## 3. Nyquist (L-th band) constraints

An L-fold interpolator returns the input samples unchanged if h[c + jL] = 0 for j ≠ 0 (`optimal-design-methods.md` §6). As a
constraint it removes one unknown in L. What does it cost in depth? (`scripts/convex_design.py` part 2; L = 4, N = 199, cutoff f_s/8)

| D | equal ripple: free / Nyquist | cost | δp/δs = 10^4: free / Nyquist | cost |
|---|---|---|---|---|
| 6 | 99.22 / 99.19 dB | 0.03 dB | 141.70 / 101.27 | 40 dB |
| 10 | 157.00 / 156.09 | 0.9 dB | 195.30 / 157.12 | 38 dB |
| 13.5 | 206.29 / 205.02 | 1.3 dB | 243.56 / 206.31 | 37 dB |

**At equal ripple the property is nearly free; with a relaxed passband it is unaffordable.** The reason is the frequency-domain form of
the constraint: the response and its shifted copies add up to a constant, so a passband error must be cancelled by stopband errors of
the same size. A filter that returns the input samples cannot also have a passband ripple far above its stopband ripple. So "sample-preserving"
and "28 % shorter by relaxing the passband" (`optimal-design-methods.md` §3.5) exclude each other.

The other routes to the same filters:

- the half-band "trick", exact and at half the design effort [vaidyanathan-nguyen1987]; for the half-band case a closed form
  exists that comes within 6 dB of the optimum [zahradnik2010], and is within 0.2 dB of it after a rescaling (`tap-count-laws.md` §3);
- eigenfilters with the zero taps removed from the basis [vaidyanathan-nguyen1987-eig §V]: their Examples 7 and 8 match the
  linear-programming and Mintzer designs of the same length closely (by their plots);
- factorable Nyquist filters, for a pair of matched filters whose product is Nyquist: minimise stopband energy under a peak
  bound and a non-negativity condition, a PCLS problem [liu1999, abstract];
- a windowed sinc with its cutoff at exactly f_in/2, which is Nyquist for free at every window.

## 4. Time-domain constraints

**What can be bounded convexly.** The impulse response, the step response and the response to any fixed test signal are linear in
the taps, so upper and lower bounds on them are linear constraints, and bounds on their energy are convex quadratic ones
[davidson2010, "Time-domain criteria", read]. For a linear-phase filter this makes "ringing below X dB outside ±T" and "step
overshoot below p %" exact design specifications rather than properties to be inspected afterwards.

**How much shorter can the ringing be at a given stopband?** For a stage from 44.1k to 88.2k with a 20-kHz passband, the
smallest T such that |h| stays below −100 dB of its peak beyond ±T, for filters of up to 281 taps (`scripts/convex_design.py`
part 3):

| stopband from | depth | Kaiser | best possible, ≤ 281 taps | saving |
|---|---|---|---|---|
| 22.05 kHz | 100 dB | 1.485 ms (277 taps) | 1.406 ms | 5 % |
| 24.1 kHz | 100 dB | 0.760 ms (139 taps) | 0.624 ms | 18 % |
| 24.1 kHz | 120 dB | 0.850 ms (169 taps) | 0.692 ms | 19 % |

(At 22.05 kHz and 120 dB the Kaiser needs 337 taps, more than the 281 allowed to the optimiser, so that case says nothing.) Measured at −60 dB the savings
are 2–8 %. **The ringing time is set by the transition width, and no linear-phase design method escapes it**; doubling the width halves it.
That is why the choice of band edges, not the design method, decides how long a filter rings.

**Step overshoot.** The overshoot of a sharp low-pass is a property of the edge, not a fault of the design: 8.95 % for the
ideal brick wall, whatever the length. The smallest overshoot any 121-tap filter at 88.2k can have with a flat 0–20 kHz passband
(±10^−4) and an 80-dB stopband from f₂ (part 4):

| f₂ | smallest overshoot |
|---|---|
| 22.05 kHz | infeasible with 121 taps |
| 24.1 kHz | 6.8 % |
| 28 kHz | 5.5 % |
| 34 kHz | 4.6 % |
| 40 kHz | 2.5 % |
| 44 kHz | 0.7 % |

An overshoot below 5 % needs a transition of more than 10 kHz above a flat 20-kHz passband. For a 44.1k source that means passing images.

## 5. Frequency-response masking, IFIR, cascades and piecewise polynomials

**The ideas.** An L-fold stretch G(z^M) of a short filter has a transition M times narrower, and M − 1 unwanted images. *IFIR*
(Neuvo, Dong & Mitra 1984, secondary) removes the images with a second, wide-transition filter; it works when the passband is
narrow against f_s/M. *Frequency-response masking* (Lim 1986, secondary; [saramaki-frm2003; tugraz-frm], read in part) also
forms the complement z^(−Mc) − G(z^M) and passes the two through two masking filters, whose sum can have the sharp edge
anywhere in the band. Applied repeatedly (the masks and the model filter each being masked designs) the number of non-zero taps
falls from O(1/Δ) towards O(log 1/Δ)-like growth, at a delay slightly longer than the direct filter's. Neither changes what
the response can be, nor the ringing, which belongs to the response.

A measured case: ω_p = 0.4π, ω_s = 0.402π, δp = 0.01, δs = 0.001 needs order 2,541 direct (1,271 multipliers with symmetry);
FRM with M = 16 needs 168 multipliers at order 2,690, jointly optimised 129 [saramaki-frm2003 §6, read in part]; two stages need 107 at order 2,920, three stages 94 at order 3,196
[lehto2009 Publication III, Table 5].

**What it means at 260 dB** (computed here from the length law, `scripts/sparse_cost.py`; multiplications per output sample at
705.6 kHz, without using symmetry):

| Realisation | 14.6-Hz transition (a million-tap filter's) | 1,033-Hz transition (C1) |
|---|---|---|
| direct length | 860,100 taps | 12,190 taps |
| polyphase ×16 | 53,756 | 762 |
| IFIR | 59,863 | 1,677 |
| FRM, 1 / 2 / 3 / 4 stages | 15,671 / 4,909 / 2,992 / 2,338 | 1,866 / 1,188 / 1,032 / 998 |
| ×2 cascade | 6,760 | 136 |
| overlap-save FFT | ≈ 70 operations | ≈ 52 operations |
| piecewise polynomial (below) | ≈ 75, plus 22 additions of ≈ 220 bits | ≈ 43, plus 22 additions of ≈ 155 bits |

Three readings. FRM's famous savings (55–370×) are against the *direct* form; an interpolator already saves 16× by polyphase, because
15 of 16 input samples are zero, and FRM's sparse filters cannot use that. For the sharp filter three or four stages of FRM still beat the ×2 cascade by a factor of
2–3; for a right-sized filter FRM is worse than plain polyphase and the cascade wins by 5–6×. The FFT beats all of these on operation count. IFIR never pays here.

**Piecewise-polynomial impulse responses** [lehto2009; methods, results and conclusions read in full]. The impulse response is cut into M pieces per side, each a polynomial of
degree L. A chain of L + 1 accumulators generates polynomials for nothing, so the filter needs only the (L + 1)·M or so numbers injected where the pieces meet, whatever its length. For a cutoff that is not
narrow the *envelope* is made of polynomials and multiplied by a sinusoid, with a few separate taps at the centre (after Chu & Burrus 1984).

*The published counts,* all at 60 dB (δp = 0.01, δs = 0.001), multipliers with symmetry used:

| Specification | direct | IFIR or FRM | piecewise polynomial |
|---|---|---|---|
| 0.025π / 0.05π | 108 | IFIR 24 | 22 |
| 0.00625π / 0.0125π | 432 | IFIR 44 | 34 |
| 0.4π / 0.402π | 1,271 | FRM 168 / 107 / 94 (1 / 2 / 3 stages) | 37 real **and 36 complex** (41 in the paper) |

- *Scaling.* A transition four times narrower costs a direct filter 4×, this one 1.5×. The thesis concludes that its advantage grows as the band narrows, but over IFIR it is small at these sizes.
- *The wideband claim does not hold as counted.* "Fewer multipliers than FRM" counts a complex multiplication as one. At the thesis' own 3 or 4 real ones each, its structure needs 145–201, more than two- or three-stage FRM.
  Shifting the input down to zero frequency once and the output back up, instead of rotating inside every accumulator, would need about 67 (own count: two rails of 26, 11 centre taps, 4).
- No polyphase comparison is made, and nothing deeper than 80 dB is designed.

*For our filters* (computed here, `scripts/piecewise_poly_cost.py`, `scripts/out/piecewise_poly_cost.out`). Unlike FRM, this structure does profit from interpolation: only every 16th input is non-zero, so its multiplications run at the
input rate. The envelopes of our Kaiser designs, fitted to −260 dB and checked by rebuilding the kernels (−260.0 to −260.4 dB), with the best degree up to 10, which was 10 every time:

| Filter | taps | pieces per side | coefficients | multiplications per output | accumulator word | polyphase | FFT |
|---|---|---|---|---|---|---|---|
| C1N | 6,095 | 17 | 283 | 19 | ≈ 143 bits | 381 | – |
| C1 | 12,189 | 21 | 327 | 43 | ≈ 155 bits | 762 | ≈ 52 |
| 14.64 Hz wide | 860,099 | 44 | 580 | 75 | ≈ 222 bits | 53,756 | ≈ 70 |

A 70 times narrower transition needs 1.8 times the coefficients, slower growth than anything here except the FFT. **It still does not beat the FFT**: the counts are about equal, but the FFT's operations are ordinary double-precision ones.
The accumulators have their poles on the unit circle and never forget a rounding error, so they must be exact, in integers modulo 2^W, and W grows by about L bits per doubling of the piece length. (W here is 24 input bits plus a worst-case bound on the coefficient step; with two rails the shifted input needs more.)
In double precision the error grows without limit: with pieces of 1,000 samples and degree 4 it stands at −142 dB after 0.1 s at 705.6 kHz, −67 dB after 1 s, and above the signal after 6 s; with pieces of 100,000 samples at −179 dB after 6 s and rising.
The thesis knows this. It asks for double-length accumulators in two's complement and two copies of the filter, reset in turn; its 220th-order, 60-dB example already needs 33-bit coefficients.

**So it is a method for hardware**, where wide adders are cheap and multipliers are not, and there it suits long filters as well as short ones. On a CPU it offers us nothing: the FFT costs the same and rounds harmlessly.
Polynomial kernels for *resampling* are a different use of the same idea (pieces one input interval long, evaluated at a fractional position, no accumulators): topic 03, `../03-multirate-structures-and-src-code/arbitrary-ratio-and-asrc.md` §3–5. The two do not conflict:
the thesis' "best degree is three, or two for wideband filters" is a multiplier count at 60 dB with free piece lengths, topic 03's "the degree sets the ceiling" is about unit pieces; at 260 dB the best degree rises here too.

A related structure trades differently: Beylkin, Lewis & Monzón build a near-optimal IIR filter with few poles and expand it
into an FIR cascade of factors (1 + p^(2^k) z^(2^k)). For a low-pass with a 10^−4 error their cascade needs 161 multiplications per sample where
the Parks–McClellan filter needs 4,057 taps (2,029 with symmetry) [beylkin2012 §III, read in part]. The number of factors grows
only with log(1/ε), so the idea extends to deep designs; no design beyond 10^−8 is shown, and the cascade's rounding error at 200 dB is
not examined there.

## 6. Which specifications are convex

| Specification | Linear phase (taps symmetric) | General taps |
|---|---|---|
| Upper and lower bounds on the amplitude | linear | upper bound convex; lower bound not, but convex in the autocorrelation [wu-boyd-vandenberghe1997; davidson2010] |
| Peak or energy of the error against a complex target | linear / quadratic | convex (second-order cone) |
| Zero taps (Nyquist), DC and image-centre gains | linear | linear |
| Bounds on impulse response, step response, any test response | linear | linear |
| "Minimum phase" | – | by spectral factorisation of a convex autocorrelation design |
| Group-delay bounds | – | not convex; usable convex approximations exist |
| Number of non-zero taps, coefficient word length | not convex | not convex |

For a linear-phase interpolator everything an audio specification contains is therefore solvable to a certified optimum. A
constrained minimum-phase design (say, least post-ringing for a given mask) is not covered by the autocorrelation trick,
because the time response is not linear in the autocorrelation; topic 04 treats that case.

## 7. Limits

- The LP designs here have N ≤ 281. Their conclusions carry to long filters through the N-independence of D(A), which holds for
  constraints that scale with the transition (ringing measured in units of 1/Δf) and not for constraints in absolute time.
- The original papers on IFIR (Neuvo et al.), FRM (Lim) and piecewise-polynomial filters (Chu & Burrus) were not read; they are described from later work by others.
- The piecewise-polynomial figures of §5 are counts and a checked kernel; no exact-integer filter was run, and degrees above 10 were not tried.
- The arithmetic of §5 is a count of multiplications from the length law; it ignores memory traffic, which at 10^5–10^6 taps
  dominates the cost on a CPU (topic 03, topic 10).
