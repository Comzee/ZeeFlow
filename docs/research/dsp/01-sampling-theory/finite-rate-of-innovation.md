# Finite rate of innovation: sampling signals that are not bandlimited but have few parameters

**Summary.** A signal described by finitely many numbers per second can be recovered exactly from samples taken at
about that rate, although its spectrum never ends: K Diracs per period need 2K + 1 Fourier coefficients, an
annihilating filter and a polynomial root-finder. With noise the picture changes: the error of any unbiased estimator
is at least ρ·σ², the usual algorithms reach the Cramér-Rao bound only above a threshold SNR, and closeness of events
is paid in powers of the super-resolution factor. For audio, two clicks inside one reconstruction lobe can be told
apart at 16 bits far below 25 µs, but only if the signal *is* two clicks; music is not such a signal.

*The short form is in [beyond-bandlimited.md](beyond-bandlimited.md) §1.*

## Contents
1. Definition, and why bandlimited signals do not fit it neatly
2. The noiseless theorem: annihilating filter and roots
3. Which signals and which kernels
4. Noise: total least squares, Cadzow, and the threshold
5. Performance bounds
6. Close events: what separation costs (derived)
7. Two clicks in a CD file (computed)
8. What it is good for in audio, and what it is not
9. Limits

Evidence classes, as in [how claims are graded](../../README.md#how-claims-are-graded): (a) established theory, (b) measured, (e) own derivation or computation, (f) own
judgement.

---

## 1. Definition, and why bandlimited signals do not fit it neatly

Vetterli, Marziliano and Blu count free parameters: with `C_x(t_a, t_b)` the number of parameters of x on [t_a, t_b],
the rate of innovation is `ρ = lim_{τ→∞} C_x(−τ/2, τ/2)/τ` [vetterli2002 §II]. K Diracs per period τ have ρ = 2K/τ (a time
and a weight each). In this asymptotic sense a signal bandlimited to W has ρ = 2W, Shannon's count, and FRI contains
the classical theory.

Ben-Haim, Michaeli and Eldar use a *local* version, `ρ_{T₀} = max_t N_{T₀}(t)/T₀`, N the number of parameters that define the
segment of length T₀ around t, and call a signal FRI if that is finite for all large T₀ [benhaim2010 eq. 4]. **Under
it bandlimited signals are not FRI signals**: the sinc has no compact support, so every finite segment depends on
infinitely many coefficients. They stress that this is "not a flaw": it is impossible to recover any finite-duration
segment of such a signal from finitely many samples [benhaim2010 §III-A]. That is the exact form of a point made
elsewhere in this folder: a finite record of a bandlimited signal is only approximately finite-dimensional, with the
O(log 2WT) fringe of [classical-theorem.md](classical-theorem.md) §5-6 as the price. Quoting "ρ = 2W" without the word
*asymptotic* is loose. (a)

## 2. The noiseless theorem: annihilating filter and roots

**Theorem** [vetterli2002 Theorem 1]. Let x be τ-periodic with K Diracs `x(t) = Σ_k c_k δ(t − t_k)` per period, t_k
distinct. Sample `y_n = ⟨h_B(t − nT), x⟩` with h_B(t) = B sinc(Bt), B ≥ ρ = 2K/τ, at N ≥ 2⌊Bτ/2⌋ + 1 uniform instants,
T = τ/N. Then the y_n determine x.

**Proof and algorithm.**

1. The samples give, by an inverse DFT, the Fourier coefficients inside the band,
   `X[m] = (1/τ) Σ_k c_k u_k^m`, `u_k = e^{−i2πt_k/τ}`, |m| ≤ ⌊Bτ/2⌋: a sum of K exponentials in m.
2. Let `A(z) = Π_k (1 − u_k z^{−1}) = Σ_{l=0}^{K} a_l z^{−l}`. Then `Σ_l a_l X[m − l] = (1/τ) Σ_k c_k u_k^m A(u_k) = 0` for every m. A
   annihilates X. With a_0 = 1, K such equations fix a_1 … a_K; they use **2K consecutive coefficients**
   [blu2008 eqs. 7-8]. The Toeplitz system is invertible because K distinct Diracs make it of rank K.
3. The roots of A are the u_k, so the t_k (mod τ).
4. The c_k follow from a K × K Vandermonde system.

A band symmetric about zero contains an odd number of coefficients, so the practical minimum is
`N ≥ B_min·τ = 2K + 1` samples for 2K unknowns, "the next best thing to critical sampling" [blu2008 §"Sampling
Diracs"]. Nothing iterates, and only step 1 depends on N.

Three remarks that the short account left out. (a)

- **The kernel does not have to be low-pass around zero.** Any 2K consecutive coefficients do, "one can use bandpass
  sampling" [vetterli2002, after Theorem 1].
- **The whole spectrum follows from the annihilating filter** by the recursion `X[m] = −Σ_{l≥1} a_l X[m − l]` [Corollary 1].
  This is super-resolution in its purest form; the recursive filter has its poles on the unit circle, "will lead to
  numerical instability", and the authors call it "mostly of theoretical interest".
- **The model is nonlinear.** The set of all K-Dirac signals is a union of subspaces, one per choice of positions; the
  sum of two of them has 2K Diracs. Every linear statement in this folder (projection, noise gain, superposition) fails
  for the class.

The algebra is Prony's (1795), and appears as Pisarenko's method and in high-resolution spectral estimation; the
paper's own comparison is with the error-locator polynomial of Reed-Solomon decoding [vetterli2002 §III]. What was new
is the reading as a sampling theorem.

## 3. Which signals and which kernels

| Signal (τ-periodic, K events) | ρ | Reduction |
|---|---|---|
| Diracs | 2K/τ | §2 |
| Nonuniform splines of degree R, K knots | 2K/τ | the (R+1)-th derivative is a Dirac stream: multiply X[m] by (i2πm/τ)^{R+1} [vetterli2002 Theorem 2] |
| Derivatives of Diracs, orders r_k, K̃ = Σ r_k weights | (K + K̃)/τ | annihilating filter with multiple roots `Π(1 − u_k z^{−1})^{r_k}` [Theorem 3] |
| Piecewise polynomials, K pieces of degree ≤ R | (R + 2)K/τ | differentiate R + 1 times [Theorem 4] |
| A known pulse g repeated, `Σ a_l g(t − t_l)` | 2K/τ | divide X[m] by G(2πm/τ) where it is not zero; this is time-delay estimation [benhaim2010 eq. 14] |

Kernels: the sinc and its periodic form (Dirichlet) and the Gaussian [vetterli2002 §§III-IV]; for local, streaming
reconstruction, kernels of compact support whose integer shifts reproduce polynomials or exponentials (Dragotti, Vetterli and Blu 2007, as
set out in [wei2016 §2.2]). Polynomials up to degree P are reproduced if and only if the Strang-Fix conditions hold, `Φ(0) ≠ 0` and
`Φ^{(m)}(2πl) = 0` for l ≠ 0, m ≤ P; every such kernel is a degree-P B-spline convolved with something, and the B-spline is the shortest.
Exponentials `e^{α_m t}` need `Φ(α_m) ≠ 0`, `Φ(α_m + i2πl) = 0`; the basic kernel is the exponential spline, a convolution of truncated exponentials.
A weighted sum of the samples then gives moments `Σ a_k u_k^m`, and §2's filter applies. For finite Dirac streams on the line with an infinite sinc kernel the
theorem still holds from 2K samples but only under two rank conditions, and the authors warn that the matrix is badly
conditioned if T is not well chosen [vetterli2002 Theorem 5 and the remark after it].

## 4. Noise: total least squares, Cadzow, and the threshold

With noise the annihilation equations hold only approximately. The standard chain is [blu2008 boxes "Annihilating
Filter: Total Least-Squares Method" and "Cadzow's Iterative Denoising"]:

1. **Oversample**: take N and Bτ well above 2K + 1, so the Toeplitz matrix **A** has many more rows than K + 1.
2. **Denoise (Cadzow)**: form **A** as nearly square as possible (filter length L ≈ Bτ/2, not K), keep the K largest
   singular values, average the diagonals to make the result Toeplitz again, repeat; "usually small (less than ten)"
   iterations.
3. **Total least squares**: with L = K, take the right singular vector of the smallest singular value as the filter.
4. Roots, then a linear least-squares fit for the weights.

Step 2 alternates projections between the Toeplitz matrices (a linear space) and the rank-K matrices (not convex), so
convergence to the nearest signal is not guaranteed; it is a heuristic that works. (a, f)

Their results: seven Diracs from 71 samples at 5 dB SNR; one hundred Diracs from 1,001 samples at 20 dB, positions
right and "a few amplitudes ... wrong"; for two Diracs in 21 samples the estimator is on the Cramér-Rao bound **above
about 5 dB SNR** and departs from it below [blu2008 Figs. 3-5]. The departure is a threshold effect common to all
subspace estimators: below it the noise takes over a singular vector that belongs to the signal ("subspace swap"), and
the error jumps to the size of the period. A bound of the Cramér-Rao type says nothing there. (a)

Wei and Dragotti put a formula on the threshold for two equal Diracs D apart [wei2016 eq. 3.18; also leung2022 eq. 7]. For
P + 1 harmonics per period τ and `n = P/2 + 1`, a necessary condition for a swap is

```
PSNR  <  8 n ln n / ( n − sin(nπD/τ)/sin(πD/τ) )²                                                           (SWAP)
```

For D well below a sample the bracket is `≈ n(n² − 1)(πD/τ)²/6`, so the threshold rises as D^{−4} in power, **40 dB for
each decade of closeness** (e), the same power of D as the relative error of the spacing in §6.

*Derivation* [wei2016 §3.2]. The noiseless n × n moment matrix has weakest signal singular value `s = a(n − sin(nπD/τ)/sin(πD/τ))`; the largest
singular value of the noise matrix is taken as at most `σ√(2n ln n)`; in the worst case one noise component weakens the signal while another
replaces it, so a swap needs `2σ√(2n ln n) > s`. That is (SWAP).

*What "PSNR" means here.* It is a²/σ² with a the amplitude and σ² the noise **of the moments**, not of the waveform's samples. With the thesis'
normalisation a click of amplitude a has a sample peak of a√N. For a click of given peak in N_s samples and L harmonics the two differ
by `10 log₁₀(L²/N_s)`, which is 25.6 dB in §7 (e).

*How firm it is.* The thesis calls the region above the threshold "guaranteed". The proof borrows the bound for real symmetric random Toeplitz
matrices and assumes that a first Cadzow step without a swap means no later one ("we conjecture"), so it is a sharp estimate, not a theorem. In
its simulations (N = 21-41) the breakdown lies on the curve or just below it [wei2016 Figs. 3.3-3.4], and §7 here agrees with it.

## 5. Performance bounds

**One event.** For one Dirac of amplitude x₁ through a Dirichlet kernel of Bτ harmonics, N samples, white noise σ, PSNR =
x₁²/σ² [blu2008 box "Uncertainty relation for the one-Dirac case"]:

```
std(t₁)/τ  ≥  (1/π) √( 3Bτ / (N(B²τ² − 1)) ) · PSNR^{−1/2},        std(x₁)/|x₁|  ≥  √(Bτ/N) · PSNR^{−1/2}              (FRI-1)
```

This is the timing bound (T) of [beyond-bandlimited.md](beyond-bandlimited.md) §4 for a flat spectrum: put
`f_rms² = (B²τ² − 1)/(12τ²)` and `SNR_tot = (N/Bτ)·PSNR` into `1/(2π f_rms √SNR_tot)` and (FRI-1) appears term by term (e,
checked by hand; at 44.1k, 20 kHz, −20 dBFS and 16-bit dither it gives 2.0 ns, the value in that page's table). It says
two things that matter for a converter. More bandwidth helps the position as B^{−1} at a fixed noise *per sample*; and
if the noise is instead in the signal before the filter, oversampling does not help at all.

**Any FRI signal.** For a continuous-time observation with white noise of density σ_c², any unbiased estimator obeys

```
(1/T₀)·MSE  ≥  ρ_{T₀} · σ_c²                                                                                 (FRI-2)
```

whatever the class [benhaim2010 eq. 20]: the rate of innovation is the ratio between the best error and the noise. For
sampled data the bound is higher, and it equals (FRI-2) at a finite rate **only if the sum of all the subspaces of
the union is finite-dimensional** [benhaim2010 eq. 22]; without noise it is enough that sums of *two* of them are
[eq. 23]. That gap is the numerical fragility of FRI recovery at the rate of innovation: it is "a fundamental aspect"
of the signal class and not of the algorithm, and it is worst where half of the parameters select the subspace (event
times) and mild where few do (one set of times shared by many periods) [benhaim2010 §IV].

## 6. Close events: what separation costs (derived)

Two equal clicks `a[φ(t + D/2) + φ(t − D/2)]`, φ the kernel with a flat spectrum to W, both positions and both amplitudes
unknown, noise σ per sample, D ≪ 1/(2W). (e)

By symmetry the four parameters split in two pairs. The *even* pair is (total amplitude, D): the derivative with
respect to D is `(aD/2)φ″`, and the part of it that an amplitude change cannot imitate is the part of φ″ orthogonal to φ.
The *odd* pair is (centre, amplitude difference): after removing what a shift of the centre imitates, a difference δ
in amplitude leaves only `−(D³/24)φ‴`, minus its component along φ′. With L = Bτ harmonics (`B = 2W`) and N samples in
the period, the sums `Σm², Σm⁴, Σm⁶ ≈ L³/12, L⁵/80, L⁷/448` give

```
std(D)   ≈  (σ/a) · (2√180 / √(N L³)) · (τ/2π)² · 1/D                                                            (S1)
std(a₁)  ≈  σ · (12√2800 / √(N L⁵)) · (τ/2π)³ · 1/D³                                                             (S2)
```

So the *relative* error of the spacing grows as D^{−2} and that of the individual amplitudes as D^{−3}. The second is
Demanet and Nguyen's `SRF^{2k−1}` for k = 2 [demanet-nguyen2014 abstract], here with its constant for an audio
channel; the first says that **how far apart two events are is much easier to know than how the energy divides
between them**. As D → 0 the pair is first a click, then a click plus a little second derivative; the split between
the two is the last thing the noise uncovers.

## 7. Two clicks in a CD file (computed)

`scripts/exam_fri.py`: period 10 ms, band 20 kHz (401 harmonics), 44.1 kHz, two equal clicks of −20 dBFS peak, noise of
TPDF-dithered quantisation (σ = q/2). The native resolution is 1/(2W) = 25 µs. One click alone can be placed to 2.0 ns
at 16 bits.

| Spacing | 16-bit: std of the spacing | relative | each amplitude | 24-bit: relative | each amplitude |
|---|---|---|---|---|---|
| 100 µs | 2.9 ns | 0.003 % | 0.015 % | < 0.0001 % | 0.0001 % |
| 25 µs | 2.5 ns | 0.010 % | 0.024 % | < 0.0001 % | 0.0001 % |
| 12.5 µs | 4.9 ns | 0.04 % | 0.26 % | 0.0002 % | 0.001 % |
| 6 µs | 10 ns | 0.17 % | 2.6 % | 0.0007 % | 0.010 % |
| 3 µs | 20 ns | 0.68 % | 21 % | 0.003 % | 0.083 % |
| 1.5 µs | 41 ns | 2.7 % | 171 % | 0.011 % | 0.67 % |
| 0.75 µs | 82 ns | 10.9 % | (meaningless) | 0.043 % | 5.3 % |

(S1) and (S2), evaluated by hand before the run, give 0.68 % and 21 % at 3 µs: the closed forms are right in the regime
D ≪ 25 µs. **The spacing is known to 10 % down to 0.78 µs at 16 bits and 0.05 µs at 24 bits; the split of the energy
between the clicks is lost (21 % each) at 3 µs already.**

The annihilating filter with eight Cadzow iterations (60 trials per cell; rms error of the spacing over the bound, and the
share of trials within 50 % of the true spacing):

| Noise | 50 µs | 25 µs | 12.5 µs | 6 µs |
|---|---|---|---|---|
| 16 bits | ×1.15 (100 %) | ×1.12 (100 %) | ×1.41 (100 %) | ×1.33 (100 %) |
| 12 bits | ×1.12 (100 %) | ×1.32 (100 %) | ×1.50 (100 %) | ×5.9 (90 %) |
| 8 bits | ×0.95 (100 %) | ×1.44 (100 %) | ×2.6 (20 %) | fails (0 %) |

The threshold of §4 is visible, and (SWAP) puts it where it is seen. In moment terms (25.6 dB below the peak-to-noise ratio of the samples) the
levels are 2.5 dB at 8 bits, 26.6 dB at 12 and 50.7 dB at 16; the thresholds are 2.0 dB at 25 µs, 13.2 dB at 12.5 µs and 25.7 dB at 6 µs
(by hand):

| Noise | (SWAP) allows down to | seen above |
|---|---|---|
| 8 bits | 24 µs | works at 25 µs, 20 % at 12.5 µs, 0 % at 6 µs |
| 12 bits | 5.7 µs | works at 12.5 µs, 90 % at 6 µs (0.9 dB above the threshold) |
| 16 bits | **1.4 µs** | works at 6 µs; closer spacings were not simulated |
| 24 bits | 0.09 µs | not simulated |

*(Corrected: the first version compared the samples' 28 dB with the threshold's 13 dB and concluded that this implementation "gives up about 15 dB
before the formula says it must". The two numbers are normalised differently, §4; there is no such gap.)* So between
0.78 and 1.4 µs at 16 bits the Cramér-Rao bound still promises a spacing known to 10 %, but the subspace method is no longer safe there.
Above the threshold it is within a factor 1.5 of the bound.

**What this does and does not say.** It says that a 44.1 kHz/16-bit file can carry the information that two clicks 6 µs
apart were two, provided the listener or the algorithm *knows* that the signal consists of exactly two
band-limited clicks of the kernel's shape in white noise. It does not say that a 44.1 kHz channel reproduces two separated pressure
peaks 6 µs apart: it does not, the output is one lobe slightly wider than the kernel. Both sides of the "temporal
resolution" argument are usually quoting one of these sentences against the other
([beyond-bandlimited.md](beyond-bandlimited.md) §4-5).

## 8. What it is good for in audio, and what it is not

- **Repair of impulsive defects** (e, f). A click in a digitised record, a lost-sample burst or an SPDIF error is a few
  parameters added to a smooth signal. FRI supplies the locations and the CRB supplies an honest error bar. The music
  underneath is then the "noise", and it is neither white nor small: whiten it first (a linear predictor over
  the neighbourhood, the classical declicking method), and expect to work near the threshold of §4.
- **Delay and echo estimation** (a). Known pulse, unknown arrival times: room responses, driver alignment, the
  position of a filter's own ringing. This is the "channel sounding" case of Ben-Haim et al.
- **Not music, and not upsampling.** A recorded transient is the output of a resonant, dispersive, reverberant system
  observed in noise. Its parameters per second are not fewer than 2W in any known basis, and a wrong model does not
  fail gracefully: the annihilating filter always returns K roots. An upsampler that placed "true" impulses between
  the samples would be inventing them. By the converse of the sampling theorem the file is equally consistent with the
  bandlimited waveform ([classical-theorem.md](classical-theorem.md) §2).
- **A clean counter-example for arguments** (f). FRI is the exact sense in which "Nyquist can be beaten", and it shows
  the price each time: a model known in advance, a noise threshold, and errors that grow with powers of closeness.

## 9. Limits

- §6 is a local (Cramér-Rao) analysis at two *equal* clicks and small D. Deciding whether there are two clicks or one is a
  different (detection) question, not treated here.
- Dragotti-Vetterli-Blu 2007 and Wei-Dragotti 2015 themselves were not read. Both are taken from Wei's thesis, written with Dragotti as supervisor.
- No recording was analysed; how close real clicks on real transfers come to the model is unknown here.
