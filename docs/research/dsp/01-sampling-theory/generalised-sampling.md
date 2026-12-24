# Generalised sampling: Papoulis, nonuniform and derivative sampling, shift-invariant spaces, consistency, frames

**Summary.** Uniform point samples are one of many ways to determine a bandlimited signal. Papoulis' generalised
expansion (M filtered channels each at 1/M of the rate) covers derivative, interlaced and periodic nonuniform sampling
and shows their conditioning is set by a small matrix that becomes singular when samples bunch. Fully nonuniform
sampling is stable when the samples are no denser than needed on average (Landau's density) and not too irregular
(Kadec's 1/4), and computed here a single sample moved to 0.99 of the way to its neighbour costs a factor 4×10⁴ in the
condition number at the Nyquist rate (×140 in worst-case noise) but only ×2.1 in noise with 25 % oversampling. Unser's shift-invariant framework replaces the
sinc by any Riesz generator (splines) and turns sampling with a non-ideal acquisition device into a consistent
oblique projection with a digital correction filter, which is exactly the tool for compensating a DAC's or ADC's known
response. Redundancy reduces random noise like 1/R, deterministic quantisation error like 1/R² with consistent
reconstruction (Thao-Vetterli), and faster with sigma-delta feedback; with TPDF dither (as in audio) a Fisher-information
bound shows that only the 1/R and noise-shaping routes remain.

## Contents
1. Notation
2. Papoulis' generalised sampling expansion, and its conditioning (derived)
3. Derivative sampling
4. Nonuniform sampling: Kadec, Landau, Yen, and the cost of bunching (computed)
5. Shift-invariant spaces and splines (Unser)
6. Consistent reconstruction and oblique projections
7. Oversampled frames and redundancy: 1/R, 1/R², and beyond
8. What an upsampling player could exploit
9. Limits

---

## 1. Notation
PW_σ as in [classical-theorem.md](classical-theorem.md). Unit-rate normalisation `T = 1`, band `σ = π` unless stated.
`φ̂` is the Fourier transform of φ.

## 2. Papoulis' generalised sampling expansion (GSE)

**Statement** (Papoulis 1977, as restated with its matrix by [cheung-marks1985 §III; seidner-feder2000 eqs. 4-7]; the
original is paywalled). Let f ∈ PW_σ pass through M
linear time-invariant systems with responses `H_1(ω), ..., H_M(ω)`, and sample each output `g_k = h_k * f` at rate
`σ/(Mπ)`, i.e. every M-th Nyquist instant (period `M T_N`, `T_N = π/σ`). Define the M × M matrix

```
𝐇(ω)_{k,m} = H_k(ω + m·c),   c = 2σ/M,   m = 0..M-1,   ω ∈ [-σ, -σ + c)                     (G1)
```

If 𝐇(ω) is invertible for every ω in that interval, f is recovered as
`f(t) = Σ_k Σ_n g_k(n M T_N) · y_k(t - n M T_N)`, with the interpolating functions y_k obtained from the rows of 𝐇⁻¹.
The total rate is the Nyquist rate; the samples are distributed over M channels.

**When it is ill-posed.** Invertibility at every ω is not enough for stability. With white noise of variance ε on every
sample the average reconstruction noise is [cheung-marks1985 §IV; seidner-feder2000 eq. 4]

```
A_e = (output noise variance)/(sample noise variance) = (1/c) ∫_{−σ}^{−σ+c} tr{ (𝐇ᴴ𝐇)^{-1} } dω              (G2)
```

and it is infinite when any interpolating function has infinite energy. Cheung and Marks' example is worth knowing:
value and derivative taken *at the same instants* at half rate is stable, but value and derivative *interlaced*, half
a period apart, is ill-posed ("one would wish to sample an odometer and speedometer simultaneously, rather than
sequentially"); the determinant then vanishes inside the band. Oversampling can restore it [cheung-marks1985 §V-VI].
Unser and Zerubia give the same analysis without the band limit: the condition number is `√(B/A)`, B and A the extreme
eigenvalues of the analysis/synthesis correlation matrix over the band [unser-zerubia1997 Theorem 2, eqs. 12-14].

**Conditioning of the two cases that matter (e; corrected and completed,** `scripts/exam_noise_gain.py`**).**

1. *Derivative sampling* (M = 2, H_1 = 1, H_2 = κT_N·iω; κ sets how noisy the derivative channel is):
   `det = iπκ` is constant over the band, but a constant determinant alone does not settle the conditioning. From (G2),
   **`A_e = 2/3 + 2/(π²κ²)`**. If the derivative is measured with the same SNR as the value on a white signal
   (κ = √3/π, since f′ T_N has rms π/√3 times that of f) this is 4/3, **1.25 dB** worse than uniform sampling; if its
   noise is σ/T_N (κ = 1) it is 0.87; a derivative ten times noisier than that costs 13 dB. This is Shannon's "value and
   derivative at every other sample point" [shannon1949 §II]. The interpolants are `sinc²(Bt)` and `t·sinc²(Bt)`
   [marks1991 eqs. 4.53-4.54].
2. *Two interleaved uniform streams with offset τ* (M = 2, H_1 = 1, H_2 = e^{iωτ}; the time-interleaved ADC with two
   channels, Kohlenberg's case for low-pass): `𝐇 = [[1, 1], [e^{iωτ}, e^{i(ω+σ)τ}]]`, `|det| = 2|sin(στ/2)|`. With
   u = τ/T_N the singular values are `sqrt(2 ± 2|cos(πu/2)|)`, independent of ω, and (G2) gives

   ```
   A_e = 1/sin²(πu/2)          (noise power);   worst single direction: 1/(1 − |cos(πu/2)|)                  (G3)
   ```

   At u = 1 (uniform interleaving) both are 1. As u → 0 the rms gain is ≈ 2/(πu) = **0.64/u** and the worst-direction
   gain ≈ 0.90/u. *(The first version gave 0.9/u as "the noise gain": that is the worst direction, 3 dB above the noise
   power that is actually added.)* Channels that sample within 1 % of a Nyquist interval of each other (u = 0.01)
   amplify noise 64 times (36 dB) in rms, 90 times (39 dB) in the worst direction. Offsets near u = 1 are harmless:
   u = 0.9 costs 0.1 dB, *if the skew is known*; an uncorrected skew is a different error, a modulation image at
   `20 log₁₀(πf·Δτ)` below the tone. (G3) is the M = 2 case of Seidner and Feder's formula for M channels with
   `x_k = e^{icτ_k}`,
   `A_e = Σ_l [ (1/M) Σ_k Π_{i≠l} |e^{2πik/M} − x_i|² ] / Π_{i≠l} |x_l − x_i|²` [seidner-feder2000 eqs. 14, 16], which should be used for
   more than two converters. The reconstruction itself is Yen's: on one period,
   `k_p(t) = sinc(2B_N(t − α_p)) Π_{q≠p} sin(2πB_N(t − α_q))/sin(2πB_N(α_p − α_q))` [marks1991 eq. 4.47, B_N the band per channel].

The GSE is the general frame for **time-interleaved ADCs**, whose timing skews make the sampling periodic-nonuniform;
Strohmer and Tanner give fast, root-exponentially accurate reconstruction for that case with finitely many samples,
where the classical formulas are of order 1/√L or worse [strohmer-tanner2006 abstract, §1].

## 3. Derivative sampling

Shannon: "the value of the function and its derivative at every other sample point are sufficient. The value and first
and second derivatives at every third sample point give a still different set of parameters" [shannon1949 §II]. In
GSE terms these are M = 2 and M = 3 with H_k = (iω)^{k-1}. For audio the relevance is the local polynomial
interpolators (Hermite, osculatory) that use estimated derivatives; they are low-order approximations to these
expansions and are treated in the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md). Derivative samples would also be what a slope-sensitive (e.g.
delta-modulation) converter measures; no audio converter uses this today (inference).

## 4. Nonuniform sampling

**Stability for perturbed grids (Kadec 1/4).** For `t_k = k + d_k` with `sup|d_k| ≤ a < 1/4`, the normalised kernels
`sinc(· - t_k)` form a Riesz basis of PW_π with bounds `1 ∓ λ`, `λ = 1 - cos πa + sin πa`; the bound 1/4 is sharp
(Kadec 1964, Ingham/Levinson counterexample; via [zwaan1990 §1] and [aldroubi-grochenig2001 §1.2]). Reconstruction coefficients come from the inverse of
the Gram matrix `G_ij = sinc(t_i - t_j)` [zwaan1990 eq. 1.10].

**Density (Landau 1967; read).** Landau's own statements, for S a finite union of intervals of total measure m(S)
(m(S) = 2σ for a low-pass band), with n⁻(r) and n⁺(r) the least and greatest number of sample points in any interval
of length r [landau1967 Theorems 1-2, p. 38]:

```
Λ a set of (stable) sampling for B(S):        n⁻(r) ≥ m(S) r / 2π − A log⁺ r − B
Λ a set of (stable) interpolation for B(S):   n⁺(r) ≤ m(S) r / 2π + A log⁺ r + B
```

with A, B independent of r (Landau's convention is angular frequency). Dividing by r: lower Beurling density `D⁻(Λ) ≥ m(S)/2π` (σ/π for a low-pass band, the
Nyquist rate), upper density `D⁺(Λ) ≤ m(S)/2π` for interpolation; for a multiband spectrum the threshold is the
measure of the spectrum over 2π (the Landau rate), whatever the positions of the bands. Two points from the paper
itself matter here. (1) The proof goes through the eigenvalues of time-and-band limiting, the operator of
[time-frequency-limits.md](time-frequency-limits.md) §1, and the log r slack is the same log r as the width of the
eigenvalue plunge: the density theorem and the 2WT + O(log WT) degrees of freedom are one fact. (2) "Sets of
sampling ... differ greatly from sets of uniqueness, whose density need bear no relation to the measure of S"
[landau1967 p. 39]: a set of samples can determine a bandlimited signal uniquely at any density, even far below
Nyquist, but recovering it *stably* (with bounded noise gain) needs the Nyquist density. Every "the information is
in there" argument about sub-Nyquist or irregular samples is about uniqueness; every practical one is about
stability. Beurling's converse: *for a single interval* a separated set with lower density strictly above the Nyquist
rate is a stable sampling set [aldroubi-grochenig2001 §1.2]; for a multiband spectrum Landau's density is necessary but
not sufficient, the arrangement of the samples matters too (the bandpass windows of
[bandpass-sampling.md](bandpass-sampling.md) §1 are the simplest example: a uniform grid of legal density fails). So exactly-Nyquist nonuniform sampling is fragile; any oversampling makes irregular
sampling robust.

**Bunching (Yen 1956; Shannon's warning).** Yen gave explicit formulas for a uniform grid with finitely many samples
moved, for missing samples, and for the recurrent grid of §2, without using Lagrange interpolation; Yao and Thomas later put the general case in Lagrange form
[leow2010 §1.1]. The samples still determine the signal at the Nyquist density, but bunching makes it
ill-conditioned; Shannon already wrote that with "considerable bunching, the samples must be known very accurately"
[shannon1949 §II]. Computed here (`scripts/kadec_gram.py`, 801-point finite sections of the Gram matrix):

| Perturbation | min eigenvalue | condition number |
|---|---|---|
| none | 1.00 | 1.0 |
| random, abs(d_k) ≤ 0.1 | 0.68 | 2.0 |
| random, abs(d_k) ≤ 0.2 | 0.39 | 4.3 |
| random, abs(d_k) ≤ 0.24 | 0.33 | 5.5 |
| random, abs(d_k) ≤ 0.3 | 0.20 | 9.9 |
| random, abs(d_k) ≤ 0.4 | 0.057 | 38 |
| one sample moved 0.5 of the way to its neighbour | 0.23 | 7.7 |
| ... 0.9 | 6.0e-3 | 332 |
| ... 0.99 | 5.1e-5 | 3.9e4 |
| ... 0.999 | 5.0e-7 | 4.0e6 |

The condition number of the Gram matrix grows like 1/(1 - e)²; the amplification of sample noise, which is its square
root, like 1/(1 − e) (the pair becomes a value-and-derivative sample whose derivative is obtained by a difference of
two nearly equal numbers). Finite sections cannot show the sharp 1/4 threshold, which is a property of the infinite
system.

**The same move with oversampling (the first version claimed this result without a computation that showed
it).** The Gram matrix is the wrong object when the kernels are redundant; the stability constant is the lower frame
bound on the band-limited space. `scripts/exam_noise_gain.py` computes it exactly in a periodic model (601
harmonics). Deleting one sample from a grid oversampled R times leaves the lower frame bound at exactly 1 − 1/R of its value (the frame operator loses a
rank-one term of relative size 1/R), so **even a lost sample costs at most √(R/(R − 1)) in worst-case noise gain**, and
a moved sample costs less:

| oversampling R | sample moved by e = 0.5 | 0.9 | 0.99 | 0.999 | sample deleted, √(R/(R−1)) |
|---|---|---|---|---|---|
| 1.00 | ×2.1 | ×12.9 | ×140 | ×1413 | unbounded |
| 1.10 (20 kHz content at 44.1k) | ×1.70 | ×3.00 | ×3.22 | ×3.24 | ×3.32 |
| 1.25 | ×1.45 | ×2.01 | ×2.11 | ×2.12 | ×2.24 |

(worst-case gain on sample noise relative to the unmoved grid; the rms gain, averaged over all samples and directions, is
at most ×1.007 for R ≥ 1.1.) With *every* sample displaced at random by up to a, the worst gain at R = 1 is ×1.8 for
a = 0.24, ×4.0 for a = 0.4 and ×16 for a = 0.5; at R = 1.25 it is ×1.5, ×2.6 and ×4.7 (worst of 5 draws, 601 harmonics).
The 1/4 of Kadec is a guarantee against the worst arrangement; random displacement degrades smoothly through it. So a
44.1k recording of 20 kHz content tolerates the loss of any single sample at a worst-case cost of 10.4 dB in one
direction and nothing measurable elsewhere. The closed-form restoration is Marks' [marks1983 eq. 7a]:
`f(0) = (r/(1−r)) Σ_{n≠0} f(nT) sinc(rn)`, r = 1/R, and its noise power is r/(1 − r) = 1/(R − 1) of the sample noise (e, by
Parseval on the sinc), the same figure from the other side.

**Time encoding: samples that are times, not values.** An asynchronous ΣΔ loop (integrator plus Schmitt
trigger) outputs only the instants at which its integral crosses thresholds. Lazar and Tóth show that a bandlimited
signal is perfectly recoverable from those instants if consecutive instants are never further apart than the
Nyquist period, that the decoder is the irregular-sampling algorithm below, and that "under Nyquist-type rate
conditions, quantization of a bandlimited signal in the time and amplitude domains are ... largely equivalent methods
of information representation" [lazar-toth2004 abstract]. This is the density theorem again, with the signal's
information carried by timing rather than levels; it also bounds what timing quantisation costs (the jitter laws of
[error-bounds.md](error-bounds.md) §5 seen from the encoder side).

**Algorithms and shift-invariant spaces (Aldroubi-Gröchenig 2001, read in part).** Their survey restates the
bandlimited facts (Kadec 1/4; Beurling density `D(X) = liminf_r inf_y #X∩(y + [0, r]) / r`, sufficient if D > 1,
necessary D ≥ 1 for stable reconstruction, "the marginal case D(X) = 1 is very complicated"; sets of uniqueness of
arbitrarily small density) and carries them to shift-invariant spaces V(φ): a Beurling density D ≥ 1 is again
necessary, for polynomial splines the maximal allowable gap between samples is known, and reconstruction from any
sufficiently dense set is done by iterative algorithms (the iterative frame algorithm and a Neumann-series
"approximate-and-project" iteration) that "converge geometrically and are robust in the presence of noise"
[aldroubi-grochenig2001 abstract, §1.2, Thm 6.1]. For bandlimited data the standard numerical route is the same
iteration as conjugate gradients on a Toeplitz system (Feichtinger-Gröchenig-Strohmer "ACT"; secondary). For audio
this matters only where samples are genuinely irregular: dropout repair and clock-domain bridging without an ASRC
(f).

## 5. Shift-invariant spaces and splines (Unser)

Replace PW by `V(φ) = { Σ_k c_k φ(t - k) : c ∈ ℓ² }` for a generator φ [unser2000 §III]. Requirements:

- **Riesz basis:** `0 < A ≤ Σ_k |φ̂(ω + 2πk)|² ≤ B < ∞` for almost all ω (the representation is stable).
- **Partition of unity:** `Σ_k φ(t - k) = 1` (equivalently φ̂(2πk) = δ_k), needed for the approximation error to
  vanish as the sampling step goes to zero; the sinc and all B-splines satisfy it [unser2000 §III-A, Appendix B].
- **Approximation order L:** the error of the best approximation at step h decays as `C h^L ‖f^{(L)}‖`; this holds
  iff φ̂ has zeros of order L at 2πk, k ≠ 0 (Strang-Fix conditions) [unser2000 §IV-B]. The B-spline of degree n has
  order n + 1; the sinc has "infinite" order on PW.
- **Interpolation without the interpolation constraint.** For splines of degree ≥ 2 the cardinal interpolant needs a
  digital prefilter (the inverse of the sampled B-spline, a recursive filter); the result is a different kernel with
  the same support cost. Unser's comparison of four cubic kernels of equal support (Keys, cubic Lagrange-like, cubic
  B-spline with prefilter, O-MOMS) finds "enforcing the interpolation constraint ... is detrimental", the optimal
  O-MOMS best and Keys worst [unser2000 §IV-D]. As the spline degree grows, cardinal spline interpolation converges to
  sinc interpolation [unser2000 §III-D].

For a 705.6k output these spaces matter in two places: as the model of the DAC's output (a ZOH is the degree-0
B-spline; [converter-chain.md](converter-chain.md)) and as cheap tail stages after a sinc-based 8-16× stage ([engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md):
B-splines have response sinc^{n+1}(f/fs)).

## 6. Consistent reconstruction and oblique projections

**Setting** [unser-aldroubi1994; unser2000 §III-C]. The measurements are `c_k = ⟨f, φ̃(· - k)⟩` (an acquisition device
with analysis function φ̃, e.g. an ADC's anti-alias response), and the reconstruction must lie in V(φ) (a synthesis
device, e.g. a DAC's output pulse). Define the cross-correlation
`a_{φ̃φ}(e^{iω}) = Σ_k ⟨φ̃(· - k), φ⟩ e^{-iωk} = Σ_k conj(φ̃̂(ω + 2πk)) φ̂(ω + 2πk)`.

**Theorem (Unser-Aldroubi; Unser 2000 Thm 2).** If `a_{φ̃φ}` is bounded away from zero, there is a unique f̃ ∈ V(φ)
that is *consistent* (re-measured by the same device it gives the same c_k); it is obtained by the digital correction
filter `q = 1/a_{φ̃φ}` applied to c before synthesis; the operator is a projector onto V(φ) (an *oblique* projection,
orthogonal to the analysis space), it reproduces exactly every f already in V(φ), and its error satisfies
`‖f - f̃‖ ≤ ‖f - P_orth f‖ / cos θ`, θ the largest angle between analysis and synthesis spaces [unser2000 Thm 2,
eqs. 26-28, text]. When φ̃ = φ the oblique projection is the orthogonal one. Interpolation is the special case
φ̃ = δ (point samples) [unser2000 §III-D]. Unser notes the symmetric roles allow "the design of a digital filter that
compensates for the nonideal response of some specific output device; for example, the sample-and-hold of a
digital-to-analog converter" [unser2000 §III-C].

**Reading for audio.** A converter chain is an analysis device (ADC: prefilter + decimator) and a synthesis device
(DAC: output pulse + analogue filter) with digital processing in between. Consistency gives a principled correction:
the digital filter that makes the analogue output, re-measured by an ideal analyser, match the data. For a ZOH DAC at
rate fs_out this is the inverse-sinc droop correction (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)) derived as a theorem rather than a trick;
for a known ADC response it is the passband correction of
[oversampling-and-reconstruction.md](oversampling-and-reconstruction.md) §3. The angle θ says how much worse than
optimal the correction can be when analysis and synthesis disagree.

## 7. Oversampled frames and redundancy

A family {φ_k} is a frame for PW if `A‖f‖² ≤ Σ|⟨f, φ_k⟩|² ≤ B‖f‖²`; uniform samples at R times the Nyquist rate give a
tight frame with redundancy R.

1. **Independent noise: MSE ∝ 1/R.** Reconstructing with the canonical dual (equivalently, ideal low-pass of the R×
   oversampled samples) keeps only the in-band 1/R of white sample noise. This is the "-3 dB per octave of
   oversampling" of classical oversampled A/D [thao-vetterli1994 §I].
2. **Deterministic quantisation: MSE ∝ 1/R² with consistent reconstruction.** If the quantiser is undithered, each
   quantised sample confines the signal to a known cell; an estimate that is re-quantised to the same codes
   (consistent) has MSE O(1/R²), "-6 dB per octave", provided the signal crosses enough quantisation thresholds
   (Thao-Vetterli prove it for periodic bandlimited signals; their Thm 4.1 needs more than a set number of threshold
   crossings) [thao-vetterli1994 abstract, §IV-V]. Linear low-pass reconstruction is not consistent and stays at 1/R.
3. **Feedback quantisation (sigma-delta): faster still, but not as fast as PCM.** Daubechies and DeVore construct,
   for every order k, a stable one-bit sigma-delta scheme whose reconstruction with a fixed kernel g has error
   `|f(t) − (1/λ)Σ q_n g(t − n/λ)| ≤ C_g(k) λ^{−k}` uniformly in t, for f bandlimited with |f| ≤ a < 1 and
   oversampling ratio λ, robust to an imprecise sign comparator [daubechies-devore2003 eq. 4, §3]. Choosing the
   order optimally for each λ gives `C λ^{−γ log λ}`: "better than any inverse polynomial in λ, but still far from
   the exponential decay in λ that one would get from spending the bits on binary approximations to samples taken at
   a frequency slightly above the Nyquist frequency"; one-bit schemes with convolutional (linear-filter) decoding
   "can never obtain the optimal accuracy of binary expansions", though Güntürk's filtered scheme reaches a smaller
   exponential rate [daubechies-devore2003 §6, pp. 708-709]: `O(2^{−rλ})` with r ≈ 0.076 (Güntürk 2003), since raised
   to about 0.102 (Deift et al. 2011), against r = 1 for PCM's binary expansion (via [lomont2026 §4.4]; originals not
   read). Güntürk's thesis raises the first-order bound to
   λ^{−4/3} and shows by Kolmogorov ε-entropy that an ε-net of the bandlimited class needs only about 2T log(1/ε) bits
   [gunturk2000 Ch. 1, Ch. 4]. **Reading for audio (f):** per bit spent, multibit PCM near Nyquist is
   exponentially better than one-bit ΣΔ in the mathematics; ΣΔ wins in hardware because its one comparator need
   not be precise. Topic 07 owns sigma-delta (`../07-delta-sigma-dsd/`).

**The audio twist, as a theorem (e).** Audio
quantisation is dithered (the [engineering page on dither](../../engineering/dither.md)). With TPDF dither of ±1 LSB the code k comes out with probability
`P(k|x) = B₂(k − x)`, the quadratic B-spline (the triangular density convolved with the rounding cell; x in LSB). The
Fisher information a sample carries about x is `I(x) = Σ_k B₂′(k − x)²/B₂(k − x)`, and with the three codes in reach,

```
I(x) = 4 + 4x²/(3/4 − x²)     per LSB²,   |x| ≤ 1/2:    I(0) = 4,   I(1/2) = 6,   mean over the cell 4.562            (F)
```

It is bounded, so by the Cramér-Rao inequality any unbiased estimate from R independent looks has variance at least
`1/(6R)` LSB²: **the 1/R² gain of consistent reconstruction is not available for properly dithered audio, whatever
the estimator.** (F) also says how much a clever estimator can still win: plain averaging reaches 1/4 (the familiar
q²/4), the bound is on average 0.57 dB lower and at best 1.76 dB. The dithered error is uncorrelated with the signal
but not independent of it [lipshitz-vanderkooy2004 §2], and those 0.57 dB are all that is left of the consistency information. Checked
(`scripts/exam_dither_info.py`): maximum likelihood on R looks at a random level gives variance·R = 0.236, 0.235, 0.230 LSB²
for R = 16, 64, 256, against 0.25 for averaging and 0.222 for the bound (mean of 1/I), i.e. about 0.3 dB better than averaging.
With *RPDF* dither the sum is `I = 1/(x(1 − x))`, unbounded at the code centres: the information returns exactly
where noise modulation does. Redundancy helps audio only through 1/R averaging and
through noise shaping (moving the noise out of band with feedback), which is what LNS-type shapers and sigma-delta
modulators do. Consistency would help with *undithered* (truncated) sources, of which there are some (early digital
masters, careless processing), but a 44.1k file of 20 kHz content has R ≈ 1.1, so the gain at full band is
negligible; it grows only for content whose band is far below Nyquist.

## 8. What an upsampling player could exploit

1. Compute the DAC-side correction as the Unser-Aldroubi consistent correction for the actual output pulse
   (ZOH or the DAC chip's own interpolation filter if known), instead of an ad hoc inverse-sinc (it is the same thing
   for an ideal ZOH; it differs for real pulse shapes measured from the DAC).
2. For time-interleaved or multi-DAC outputs (e.g. several converters per channel with offset clocks, used by some
   high-end DACs), the GSE gives the exact correction and its noise cost, 1/sin(πu/2) in rms for two channels whose
   instants are u Nyquist intervals apart (§2, G3).
3. A consistency-based estimator for undithered sources is a research idea with small expected gain
   ([research-front.md](research-front.md)).

## 9. Limits
- Papoulis 1977, Yen 1956, Kadec 1964 and Beurling were not read ([still to read](../still-to-read.md)); Yen's priority for the recurrent case is confirmed by
  [leow2010 §1.1]. Papoulis' matrix condition and Yen's
  interpolant are now quoted from papers and a book that restate them exactly (Cheung-Marks, Seidner-Feder, Marks).
- The noise gains for M = 2 are derived here and agree with Seidner-Feder's published general formula.
- (F) is per sample and asymptotic: estimators reach it when many looks are combined.
- Finite-section Gram computations illustrate conditioning trends; they do not prove the infinite-dimensional bounds.
