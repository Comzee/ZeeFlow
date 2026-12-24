# Very long filters

## What is established

**Length vs transition width.**

- *Kaiser (1974), window method*: N − 1 ≈ (A − 7.95)/(14.36·Δf/fs). Oppenheim–Schafer write it
  as M = (A − 8)/(2.285·Δω), the same thing, since 2.285·2π = 14.36 (as implemented in
  `scipy.signal.kaiserord`: `numtaps = (A − 7.95)/2.285/(π·width) + 1`, width relative to
  Nyquist) [A1-scipy-kaiserord; A1-scipy-kaiser_beta; scipy `_fir_filter_design.py`].
- *Equiripple (Parks–McClellan) estimates*: Kaiser's N ≈ (−20log10√(δpδs) − 13)/(14.6·ΔF) + 1,
  and Herrmann–Rabiner–Chan's D∞(δp,δs) − f(δp,δs)·ΔF², with
  D∞ = (0.005309L_p² + 0.07114L_p − 0.4761)L_s − (0.00266L_p² + 0.5941L_p + 0.4278) and
  f = 11.01217 + 0.51244(L_p − L_s), L = log10 δ [A1-selesnick-remez p. 25]. Bellanger's:
  N ≈ −(2/3)·log10(10·δp·δs)·fs/Δf [A1-weckesser2016 eq. 8, citing Bellanger, *Digital
  Processing of Signals*, 3rd ed., 2000]. These formulas were fitted at moderate δ. Using them at
  δ = 1e-10 is extrapolation (inference).
- *Parks–McClellan at large N*: Filip et al. say MATLAB, SciPy and GNURadio could not provide
  high-degree (n > 500) designs. Their barycentric implementation designed degree 53 248, but "did
  not converge when using uniform initialization" [A1-filip2015-slides pp. 11–12]. Weckesser:
  iterative remez length search works "for moderate sized filters (up to 1000 or so taps)", and
  for longer ones "it is more likely that remez will fail to converge" [A1-weckesser2016 p. 15].
  The window method has no convergence problem at any N: its cost is evaluating N closed-form
  coefficients.

**What the length buys in the time domain.** The JOS analysis bounds the error of a table-driven
resampler. With n_c-bit coefficients the table needs ~2^(n_c/2) entries per zero-crossing when
it interpolates linearly; the linear-interpolation error of the ideal sinc is ≤ π²/(24L²) ≈
0.412/L². Designed that way the resampler "will typically be limited primarily by the lowpass
filter design, rather than by quantization effects" [A1-jos-resample §3.6]. The direct time-domain
measure is the error of the interpolated output against the analytically known band-limited signal.
Computed here (16× interpolation of 200 random-phase tones, error vs exact analytic
values):

| Filter | tones up to 19.9 kHz: error rms (re signal) / peak | tones up to 21.9 kHz |
|---|---|---|
| 140 dB Kaiser, 20–22.05k, 3331 taps | −155.0 dB / −166.4 dBFS | −13.6 dB / −27.0 dBFS |
| 200 dB Kaiser, 20–22.05k, 4757 taps | −215.6 dB / −226.6 dBFS | −13.9 dB / −28.6 dBFS |
| 200 dB Kaiser, 1,048,575 taps, fc 22.05k | −219.4 dB / −226.7 dBFS | −218.5 dB / −226.5 dBFS |

So for content below 20 kHz a 4.8k-tap 200 dB filter is already at the double-precision floor,
the same as a million-tap filter. **The only thing a million taps buys is accurate reconstruction
of content between ~20 kHz and ~22.04 kHz**, i.e. a transition band a few Hz wide (the next
table). It also costs ~0.74 s of delay and long low-level ringing at 22.05 kHz ([Windowed-sinc interpolation](windowed-sinc.md) table).

**Coefficient generation precision.**

- *sin(πx) for large x.* Computing `sin(M_PI*x)` multiplies by a π that is off by
  π_double − π = −1.2246e-16 and rounds the product, so the argument error grows with x. Computed
  here, the max absolute error of naive sin(π·x) against mpmath is 3.9e-14 for
  x < 100, 1.1e-11 for x < 3.2e4 (the sinc argument range of a million-tap, L = 16 filter), 3.5e-10 for
  x < 1e6 and 4.0e-8 for x < 1e8. Exact reduction first (r = fmod(x, 2), exact in IEEE, then fold
  into [−½, ½]) gives ≤ 1.1e-16 at every x. Effect on the filter (computed here): at the sinc zeros naive sin gives |h| up to 1.4e-16 instead of exactly 0, so
  **the Nyquist pass-through property is lost bit-wise**. The spectral difference is only −249 dB,
  so the frequency response does not care. 94 % of the million coefficients differ in bits between
  the two methods, and the reduced method agrees with correctly rounded sinpi in
  75 % of sampled cases (naive: 7 %). C23 `sinpi` is in glibc since 2.41 (January 2025)
  [A1-glibc241-news]. So last-bit results of `sin` can change with the libm version.
- *Bessel I0.* The power series has only positive terms, so it is well conditioned: max relative
  error 1.9e-15 on [0, 25] in double with ≤ 41 terms, against 4.8e-16 for scipy's Cephes Chebyshev
  `i0` (computed here). The Abramowitz–Stegun 9.8.1/9.8.2 polynomials (as in Numerical Recipes'
  `bessi0`) are only accurate to 8.4e-8. Yet they gave the **same** −201.6 dB stopband,
  because a smooth relative error in the window only perturbs its shape. Window
  precision is not the bottleneck; random per-coefficient errors are.
- *Window edge.* `sqrt(1 − r²)` vs `sqrt((1−r)(1+r))` near |r| → 1: both gave ≤ 1.5e-14
  relative window error at N ≈ 1e6, and the edge value there is 1/I0(21.08) = 8.0e-9. Not
  critical (computed here).
- *Double vs long double.* With the errors above (≤ 1e-14 relative, mostly ≤ 1e-16 absolute),
  double is enough for the response. Long double (x87 80-bit on x86-64, but 128-bit software
  quad on AArch64) mainly makes results platform-dependent. For bit-exactness the safer route is
  to compute the table once, correctly rounded (e.g. in MPFR or mpmath), and ship it (inference).

**Summation error.** For recursive summation |ŝ − s| ≤ γ_{n−1}·Σ|p_i|, with γ_n = n·u/(1 − n·u) and
u = 2⁻⁵³. Compensated summation and Dot2 (built from TwoSum and TwoProduct, or FMA:
`y = FMA(a, b, −x)`) give results "as accurate as if computed in twice … the working precision"
[A1-ogita2005 eqs. 2.4, 1.3, Alg. 3.3–3.5, §5]. Kahan-Babuška/Neumaier and Higham's survey
(SIAM J. Sci. Comput. 14 (1993) 783–799) are the background [cited via A1-ogita2005]. Computed
here for one 65 536-tap branch of the million-tap filter (Σ|h_k| = 2.18) on
full-scale noise, with the reference exact (TwoProduct plus `math.fsum`):

| Method | worst abs. error | in dBFS |
|---|---|---|
| Higham worst-case bound n·u·Σ\|h\| | 1.6e-11 | −216 |
| pairwise bound log2(n)·u·Σ\|h\| | 3.9e-15 | −288 |
| naive sequential double / `np.dot` | 2.6e-15 | −292 |
| pairwise double | 1.7e-16 | −316 |
| Kahan double | 5.6e-17 | −325 |
| float32 coefficients + float32 accumulate | 9.0e-7 | **−121** |

Double accumulation is about 70 dB clear of a 24-bit LSB (−144.5 dBFS) even done naively. Float32
accumulation is not. Σ|h_k| = 2.18 also means that the worst-case input pattern can make an
output sample 2.18× (+6.8 dB) full scale. That is the inter-sample-over headroom the volume
and limiter stage must allow for (computed here).

**Per-branch normalisation.** The DC gain of polyphase branch k, g_k = Σ_j h[k + jL], equals 1 for
all k only if H is zero at every image centre m·fs_in (m = 1…L−1). Any spread of g_k makes a DC
or slowly varying input produce tones at multiples of fs_in. For a double-precision 200 dB
Kaiser, max |g_k − 1| = 7.6e-14 (−266 dB) at 1M taps (computed here), so
renormalising each branch is unnecessary in double. After quantisation
the spread is 4.4e-8 (−147 dB) for float32, 5.3e-8 (−146 dB) for Q31 and 6.6e-6 (−104 dB) for
Q23 coefficients. For quantised tables per-branch renormalisation (then re-rounding) is
worth doing. It forces H(m·fs_in) = 0, a change at the stopband level only.

**Coefficient quantisation.** The classic model treats each rounded coefficient as an independent
error, uniform over ±q/2, giving a flat error spectrum of power ≈ N·q²/12 relative to the gain. JOS
derives the table-size and interpolation-bit rules from the same budget [A1-jos-resample §3.6].
Computed here, for L = 16 and an error spectrum relative to
unity passband gain:

| Coefficients | 5403-tap, 200 dB: stopband after quantisation | 1,048,575-tap, 200 dB: error-spectrum peak | taps rounded to 0 (1M) |
|---|---|---|---|
| double | −201 dB | — | 0 |
| float32 | −156.5 dB | −157.8 dB | 0 |
| Q31 (of peak) | −173.5 dB | −136.0 dB **at 22.05 kHz** | 195 350 |
| Q23 (of peak) | −125.3 dB | −82.6 dB **at 22.05 kHz** | 405 656 |

Two separate effects show up here. (a) Floating-point coefficients add relative error 2⁻²⁴|h|,
whose floor does not depend on N: 20log10(2⁻²⁴·√(Σh²/3)/L) ≈ −144.5 − 10log10(3L) ≈ −161 dB
for L = 16, matching the measured −158 to −171 dB. **Float32 coefficients cap any design near
−157 dB, whatever its nominal stopband.** (b) With fixed point, the long tails of a million-tap
filter lie below one LSB, so 19 % (Q31) or 39 % (Q23) of the taps round to exactly zero. The filter is
then effectively truncated, and the error lands **on the transition band** (22.05 kHz), exactly
where the long filter was supposed to help. A million-tap filter is only meaningful with double (or
float64-equivalent) coefficients and accumulation.

## Formulas

```
Kaiser 1974 (window method):    N ≈ (A − 7.95) / (14.36 · Δf/fs) + 1
Kaiser equiripple estimate:     N ≈ (−20 log10 √(δp δs) − 13) / (14.6 · Δf/fs) + 1
Herrmann et al.:                N ≈ [D∞(δp,δs) − f(δp,δs)(Δf/fs)²] / (Δf/fs) + 1   (Selesnick eq. 16–18)
Bellanger:                      N ≈ −(2/3) · log10(10 δp δs) · fs/Δf
Transition bought by N taps:    Δf ≈ D(A) · fs / N,   D(A) ≈ (A − 7.95)/14.36 (Kaiser, best β)
Branch DC gain:                 g_k = Σ_j h[k + jL] = (1/L) Σ_{m=0}^{L−1} H(e^{j2πm/L}) e^{j2πmk/L}
Recursive sum bound:            |ŝ − s| ≤ γ_{n−1} Σ|p_i|,  γ_n = nu/(1−nu),  u = 2⁻⁵³
Dot product bound:              |fl(xᵀy) − xᵀy| ≤ γ_n |x|ᵀ|y|
Dot2 / compensated:             |res − xᵀy| ≤ u|xᵀy| + γ_n² |x|ᵀ|y|   (Ogita–Rump–Oishi, schematically)
Float coefficient floor:        E ≈ 2⁻²⁴ · √(Σh²/3) / L   (float32);   2⁻⁵³·… (float64)
Fixed-point floor (random):     E ≈ q · √(N/12) / L,  but taps with |h| < q/2 become 0 (truncation)
sinpi by exact reduction:       r = fmod(x, 2) (exact);  r ∈ (−1,1];  fold to [−½,½];  sin(π r)
```

## Numbers

**Kaiser β and length, 44.1k → 705.6k, passband 20 kHz, stopband 22.05 kHz
(Δf/fs = 2050/705 600 = 0.0029053), L = 16**:

| A (dB) | β textbook | N by formula | stopband actually reached at that N | N needed with textbook β | β best | N needed with best β | taps/branch | length @705.6k |
|---|---|---|---|---|---|---|---|---|
| 140 | 14.469 | 3 167 | 136.8 dB | 3 331 | 14.57 | ≈ 3 195 | 200 | 4.5 ms |
| 160 | 16.673 | 3 647 | 154.8 dB | 3 927 | 16.77 | ≈ 3 677 | 230 | 5.2 ms |
| 180 | 18.877 | 4 125 | 171.7 dB | 4 657 | 19.08 | ≈ 4 183 | 262 | 5.9 ms |
| 200 | 21.081 | 4 605 | 189.1 dB | 5 403 | 21.28 | ≈ 4 665 | 292 | 6.6 ms |

The textbook β formula falls short by 3/6/8/11 dB at 140/160/180/200 dB. Raising β by about
0.1–0.2 brings the length back to Kaiser's length formula within ~1.5 %. At the formula length
with β = 21.08 the stopband is 189.1 dB; with β = 20.98, 197.7 dB.
Passband ripple at 200 dB is about ±1e-9 dB.

**48k family → 768k (L = 16)**, using the best-β D values:

| Transition | Δf/fs | 140 dB | 160 dB | 180 dB | 200 dB |
|---|---|---|---|---|---|
| 20k → 24k | 0.0052083 | ≈ 1 783 (formula 1 767) | ≈ 2 052 (2 034) | ≈ 2 334 (2 302) | ≈ 2 603 (2 569) |
| 21.768k → 24k (same relative band as 20–22.05k) | 0.0029053 | ≈ 3 195 | ≈ 3 677 | ≈ 4 183 | ≈ 4 665 |
| 20k → 22.05k (same absolute band) | 0.0026693 | ≈ 3 478 | ≈ 4 002 | ≈ 4 553 | ≈ 5 077 |

β is the same as for the 44.1k family (it depends on A only).

**Equiripple comparison** (D = N·Δf/fs, δp = δs): Kaiser equiripple estimate 8.70/10.07/11.44/12.81;
Bellanger 8.67/10.00/11.33/12.67; Herrmann 8.60/9.80/10.88/11.81 (extrapolated); and with
δp = 1e-5 (≈ 0.0001 dB) Herrmann gives 7.37/8.07/8.77/9.47. An equiripple
design could therefore be about 5 % (equal ripple) to 30 % (relaxed passband) shorter. At these
N (≈ 3–5k taps) that is achievable only with a robust Remez (Filip et al.), and it brings
equiripple passband ripple, i.e. Dunn's echoes.

**Million-tap class: transition width bought** (Kaiser D(A)):

| N (taps) | taps/branch (L=16) | length | Δf @705.6k for 140 / 160 / 180 / 200 dB | Δf @768k (200 dB) |
|---|---|---|---|---|
| 65 536 | 4 096 | 93 ms | 99 / 114 / 129 / 144 Hz | 157 Hz |
| 262 144 | 16 384 | 372 ms | 24.8 / 28.5 / 32.2 / 36.0 Hz | 39.2 Hz |
| 524 288 | 32 768 | 743 ms | 12.4 / 14.3 / 16.1 / 18.0 Hz | 19.6 Hz |
| 1 000 000 | 62 500 | 1.42 s | 6.5 / 7.5 / 8.5 / 9.4 Hz | 10.3 Hz |
| 2 000 000 | 125 000 | 2.83 s | 3.2 / 3.7 / 4.2 / 4.7 Hz | 5.1 Hz |
| 4 000 000 | 250 000 | 5.67 s | 1.6 / 1.9 / 2.1 / 2.4 Hz | 2.6 Hz |
| 16 000 000 | 1 000 000 | 22.7 s | 0.4 / 0.5 / 0.5 / 0.6 Hz | 0.6 Hz |

(Lengths at 705.6k; group delay is half the length.) A measured 1,048,575-tap, β = 21.08
Nyquist filter has its −189 dB stopband from 22 054.5 Hz and −204.6 dB from 22 059 Hz, with the
passband flat to ±2.4e-12 dB to 20 kHz and ±3e-9 dB to 22 045.5 Hz. Its
FFT-based response check used a 2²⁴-point FFT and ≈ 850 MB RSS.

**Other numbers**: I0(21.08) = 1.2505e8; the A&S I0 polynomial error is 8.4e-8; naive sin(πx)
error at x ≈ 3.2e4 is 1.1e-11; float32 coefficient floor ≈ −157 to −161 dB at L = 16;
float32-accumulated dot product ≈ −121 dBFS; Σ|h_branch| = 2.18 (+6.8 dB worst case).

## What it means for a build

- For the 20–22.05k spec, **200 dB costs only ≈ 4.7k taps (≈ 292 per branch)**. Choosing a
  "million-tap" filter is a choice of transition width (≈ 9 Hz at 200 dB), not of depth. Its only
  benefit is content between 20 and 22.05 kHz; its costs are ~0.7 s of latency, 0.5 s of −144 dB
  pre-ringing (linear phase), a heavy minimum-phase conversion, and much more arithmetic.
- Use β ≈ 0.1102(A − 8.7) + 0.2 (or scan β) for A ≥ 160 dB, and check the stopband by FFT for
  every shipped table. Do not trust the closed-form length.
- Coefficients and accumulation in **double**. Float32 caps the stopband near −157 dB and
  float32 accumulation near −121 dBFS. Fixed-point tables destroy the long tails.
- Compute sinc with an exactly reduced sinpi (or C23 `sinpi`), so that the Nyquist zeros are
  exact. Better still, generate the tables once offline, correctly rounded, and ship them as
  versioned binary blobs with hashes. That removes libm and FMA variance from coefficient
  generation entirely, so bit-exactness only has to be guaranteed in the run-time dot products.
- In the run-time dot product fix the summation order (and FMA use) explicitly. Naive double is
  numerically ample (−290 dBFS); determinism, not accuracy, is the constraint.
- Leave double tables un-renormalised per branch (7.6e-14 spread). If any quantised table is ever
  used, renormalise each branch after rounding.
- Budget +6.8 dB of worst-case inter-sample peak at the filter output for the volume/limiter stage.
