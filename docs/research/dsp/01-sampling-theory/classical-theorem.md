# The classical sampling theorem: statements, proofs, history, and what "bandlimited" means for music

**Summary.** A finite-energy signal whose spectrum vanishes outside [-W, W] is the sum of its samples, taken 1/(2W)
apart, times shifted sinc functions; the shifted sincs are an orthogonal basis, so the samples are the signal's
coordinates and the energy is the sum of squared samples. The theorem was found independently by Kotel'nikov (1933),
Raabe (1939), Shannon and Someya (1949), on mathematics going back to Borel and E. T. Whittaker. It applies exactly to
the Paley-Wiener space, which contains no time-limited signal; Slepian and Landau-Pollak resolve this by showing a
signal of duration T and band W has 2WT degrees of freedom plus a logarithmically small transition set, so the model
error is below any measurable level. For an upsampling player the operational content is: every PCM file, whatever
was recorded, defines exactly one bandlimited waveform, and the player's job is to evaluate it.

## Contents
1. Definitions: Fourier convention, Paley-Wiener and Bernstein spaces
2. The theorem, three proofs, and the converse
3. Edge cases that matter: sampling exactly at Nyquist, pure tones, convergence
4. Who showed what, and when
5. A time-limited signal is never bandlimited, and why that does not matter
6. Degrees of freedom of a piece of music, computed
7. What this means for an upsampling player
8. Limits of the results

---

## 1. Definitions

Fourier transform (angular frequency): `F(ω) = ∫ f(t) e^{-iωt} dt`, inverse `f(t) = (1/2π) ∫ F(ω) e^{iωt} dω`.
Sample period `T = 1/fs`; `sinc(u) = sin(πu)/(πu)`, `sinc(0) = 1`.

- **Paley-Wiener space** `PW_σ = { f ∈ L²(ℝ) : F(ω) = 0 for |ω| > σ }`, with the L² norm. With σ = π fs the band is
  [-fs/2, fs/2] in Hz. Every element has a smooth representative: `f^{(r)}(t) = (1/2π)∫_{-σ}^{σ} (iω)^r F(ω) e^{iωt} dω`
  exists and is continuous for all r [kircheis-potts-tasche2023 §1].
- **Paley-Wiener theorem** (classical; stated here for orientation, not taken from a read source): f ∈ PW_σ if and only
  if f extends to an entire function of exponential type at most σ, `|f(x+iy)| ≤ C e^{σ|y|}`, that is square integrable
  on the real line. Consequence used in §5: a nonzero element cannot vanish on any interval (an entire function that
  vanishes on a segment vanishes everywhere).
- **Bernstein space** `B^p_σ`: entire functions of exponential type σ that are in L^p on ℝ [olenko-pogany2010 §2].
  `B^2_σ = PW_σ`. `B^∞_σ` holds bounded signals such as a sine of frequency below σ/2π: a pure tone is in `B^∞` but
  not in `PW`, because it has infinite energy. Music excerpts are modelled in PW; test tones live in `B^∞`.
- **Plancherel-Pólya inequality** [olenko-pogany2010 eq. 3]: for f ∈ B^r_σ and samples separated by at least δ,
  `Σ |f(t_n)|^r ≤ B ‖f‖_r^r` with `B = 8(e^{rδσ/2} - 1)/(rπσδ²)`. It is the reason samples of a finite-energy
  bandlimited signal are square-summable at any separated set, not only on the uniform grid.

## 2. The theorem, three proofs, and the converse

**Theorem (Whittaker-Kotel'nikov-Shannon, WKS).** Let f ∈ PW_{π/T}. Then

```
f(t) = Σ_{n∈ℤ} f(nT) · sinc((t - nT)/T)                                    (1)
‖f‖²_{L²} = T · Σ_n |f(nT)|²                                                (2)
```

with convergence in L² and absolutely and uniformly on ℝ [ferreira-higgins2011 eqs. 3-4; kircheis-potts-tasche2023
eq. 1.2].

Shannon's wording: "If a function f(t) contains no frequencies higher than W cps, it is completely determined by
giving its ordinates at a series of points spaced 1/2W seconds apart" [shannon1949 Theorem 1]. Kotel'nikov's: "Any
function F(t) consisting of frequencies from 0 to f1 cycles per second can be represented as a series" (the cardinal
series), "and vice versa, any function F(t) represented as a series (1) consists of only the frequencies from 0 to
f1" [kotelnikov1933 Theorem I], with Theorem II adding that the numbers follow one another 1/(2f1) seconds apart.

**Proof 1 (Fourier series; Shannon's and Kotel'nikov's route).** On [-π/T, π/T] expand F in a Fourier series. Its
coefficients are `(T/2π)∫ F(ω) e^{iωnT} dω = T·f(nT)`, so the samples fix F, and F fixes f. Substituting the series
into the inverse transform and integrating term by term gives (1) [shannon1949 eqs. 2-7; kotelnikov1933 eqs. 2-7].
Ferreira and Higgins note that none of the 1933-1949 proofs is strictly rigorous (term-by-term integration, the
class of functions) though all are sound in outline [ferreira-higgins2011 p. 1449].

**Proof 2 (Hilbert space).** The Fourier transform is (up to √2π) an isometry from PW_{π/T} onto L²(-π/T, π/T). The
exponentials `e^{-iωnT}` are an orthogonal basis of L²(-π/T, π/T); their pre-images are the shifted sincs
`φ_n(t) = sinc((t - nT)/T)`, so {φ_n/√T} is an orthonormal basis of PW_{π/T}, the coefficients are
`⟨f, φ_n⟩/T = f(nT)` (φ_n is the reproducing kernel at nT), and (1)-(2) are the basis expansion and Parseval.
Uniform convergence follows from Cauchy-Schwarz and `Σ_n sinc²(t/T - n) = 1` for all t [ferreira-higgins2011
pp. 1446-1447]. Hardy remarked in 1941 that the sinc translates are orthogonal [unser2000 §II].

**Proof 3 (Poisson summation; the engineer's proof, and the one that gives aliasing).** The impulse train
`f_s(t) = T Σ f(nT) δ(t - nT)` has transform `Σ_k F(ω - 2πk/T)` (Poisson summation). Multiplying by the ideal
low-pass `T·1[|ω| < π/T]` and inverting gives (1) when the copies do not overlap. When f is not bandlimited the same
computation gives the **aliasing formula**: the cardinal series of the samples is the PW function whose spectrum is

```
F_alias(ω) = Σ_k F(ω - 2πk/T)   for |ω| < π/T,   0 outside.               (3)
```

This identity is the base of every error bound in [error-bounds.md](error-bounds.md) §3 and of bandpass sampling
([bandpass-sampling.md](bandpass-sampling.md)).

**The converse (Kotel'nikov).** Any square-summable sequence (D_k) put into the series (1) defines an element of
PW_{π/T} whose samples are D_k [kotelnikov1933 Theorem I, second part; ferreira-higgins2011 p. 1449 notes this
converse is found only in Kotel'nikov]. **This is the most important statement for a player**: a PCM file is a
square-summable sequence, so it *defines* a unique bandlimited waveform, regardless of what the microphone heard or
how the file was made. "Reconstruction" is the evaluation of that waveform at new instants; whether it equals the
acoustic event is a question about the recording chain, not about the player
([oversampling-and-reconstruction.md](oversampling-and-reconstruction.md) §4).

## 3. Edge cases that matter

1. **Sampling exactly at Nyquist.** For `f(t) = sin(πt/T)`, all samples f(nT) are zero, so (1) returns 0. There is
   no contradiction with the theorem: a sine has infinite energy (it is in B^∞, not PW), and a sine at exactly the
   band edge is a limit of PW functions whose spectral mass concentrates at ±π/T, where the representation
   degenerates. For finite-energy signals the band edge carries zero measure and (1) holds. For a player: content
   at exactly fs/2 is undefined; content at fs/2 - ε is defined but its representation needs ever longer support as
   ε → 0 (§5 of [time-frequency-limits.md](time-frequency-limits.md)).
2. **Bounded rather than finite-energy signals.** For a pure tone e^{iat} strictly below Nyquist (|a| < π/T), the
   cardinal series converges to the tone, uniformly on compact sets, but **not absolutely** (Hardy 1941, Campbell
   1968, in [higgins1985 §3.4 example, p. 71]); for t·e^{iat} it diverges (Campbell). More generally, if f is the
   transform of an L¹ spectrum on the open band (Higgins' class BL¹) the series represents f pointwise, absolutely
   if the spectrum is in L^p, p > 1 [higgins1985 Theorems 3-4]. For a function only bounded and of type exactly π
   the plain series is not enough; Tschakaloff's 1933 series adds one derivative value, f′(0), to the samples
   [higgins1985 eq. 9]. With a regularised kernel that decays faster than 1/t (any windowed sinc, possible because of
   the guard band π/T − σ) the reconstruction of a tone converges absolutely. Any practical interpolator is of the
   regularised kind, so this is a remark about the ideal formula, not a practical limit. Higgins adds a warning that
   reads well for audio: "the existence of the sum of a cardinal series is no guarantee that this sum is band-limited
   in the conventional sense"; the ideal low-pass filter's step response Si(t) is in none of the BL^p classes
   [higgins1985 p. 71].
3. **Convergence for arbitrary continuous signals fails.** The truncated operator
   `(S_T f)(t) = Σ_{|k|≤T} f(k) sinc(t - k)`, viewed on C₀(ℝ), has norm
   `(2/π)(ln T + 2 ln 2 + γ) + O(1/T)`, which is unbounded, so by Banach-Steinhaus there are continuous functions for
   which the series diverges [kircheis-potts-tasche2023 Thm 2.2, Rem. 2.3]. This is the same Lebesgue-constant growth
   that makes the plain series amplify bounded sample errors by up to (2/π)ln T ([error-bounds.md](error-bounds.md)
   §4). Even inside BL¹ (integrable spectrum), where Higgins' Theorem 3 gives pointwise convergence, Boche and
   Mönich showed that at the Nyquist rate the peak of the reconstruction error can diverge although the series converges
   uniformly on every bounded interval; the divergence is strong (along *every* subsequence of N) and can be made as
   fast as ε_N·log N for any ε_N → 0 [boche-monich2015 §III, Theorem 3]. Any oversampling restores global uniform
   convergence of the *signal* series [boche-monich2015 §III, citing their ref. 4]. It does **not** restore it for
   *systems* computed from the samples: for every oversampling factor there are a stable time-invariant system and a
   signal with integrable spectrum for which the sampled-data approximation diverges, and the conjugated series (the
   Hilbert transform) diverges as fast with oversampling as without [boche-monich2015 §III, Theorem 2]. None of this
   touches finite-energy signals (item 4) or a finite regularised kernel; it is a warning about taking the word
   "stable" from one signal space to another. *(Primary now read; the first version had it second-hand.)*
4. **Uniform vs norm convergence.** For f ∈ PW the convergence is uniform on ℝ, but its *rate* depends on how fast
   the samples decay, which the space does not control: on a fixed interval the truncation error of the plain series
   decays only like `(T - L)^{-1/2}` in the worst case [kircheis-potts-tasche2023 §2, citing their ref. 8; derived in
   [error-bounds.md](error-bounds.md) §2.1]. Better rates need either decay assumptions on f [olenko-pogany2010] or
   oversampling plus a regularised kernel.

## 4. Who showed what, and when

| Year | Who | What | Source |
|---|---|---|---|
| 1897 | É. Borel | first part, for band-limited functions: if `f(z) = ∫_{−π}^{π} ψ(x)e^{izx}dx`, the values at the integers determine f "sans ambiguité", argued as Shannon later did | higgins1985 §1.1 (quoting p. 675) |
| 1898-1899 | É. Borel | the cardinal series, as a limit of Lagrange interpolation; not linked to his 1897 statement, so not the second part | higgins1985 §1.1, meijering2002 |
| 1903 | W. M. Miner (US patent 745,734) | time-division telephony; sampling rate found by experiment: poor below 3,000/s, best near 4,300/s for a channel of barely 2 kHz, i.e. the 2× rule by ear | luke1999 |
| 1908 | de la Vallée Poussin | finite-interval version with samples dense, convergence for bounded-variation functions | meijering2002 |
| 1910 | F. J. W. Whipple | cardinal series and the band-limited nature of its sum; unpublished manuscript, reported by Ferrar in 1926 | higgins1985 §1.4 |
| 1915 | E. T. Whittaker | the "cardinal function": of all functions through equidistant values, the one with no constituents of period below 2w | higgins1985 §1.4 (quoting pp. 186, 193), meijering2002 |
| 1920 | K. Ogura | both parts in a different form | meijering2002 |
| 1928 | H. Nyquist | N signal elements are determined by N/2 sinusoidal components; band ∝ signalling speed; no sampling theorem as such | nyquist1928 pp. 617-621 |
| 1925 | W. L. Ferrar | "consistency": sampling the cardinal function again at shifted points gives the same function | luke1999 |
| 1929-1935 | J. M. Whittaker, W. L. Ferrar | convergence and "consistency" of the cardinal series | meijering2002 |
| 1933 | V. A. Kotel'nikov | theorem, converse, bandpass version via quadrature (Theorems IV-V), capacity argument | kotelnikov1933 |
| 1939 | H. Raabe | built a time-division multiplex; derived rate ≥ 2 f_max; noted bandpass signals can be sampled lower; treated pulses of finite width ("natural sampling", the aperture of [converter-chain.md](converter-chain.md)) | ferreira-higgins2011, luke1999 |
| 1941 | W. R. Bennett | cites Raabe; Shannon in turn cites Bennett as a source | luke1999 |
| 1949 | C. E. Shannon | theorem with proof (manuscript of ~1940), 2TW geometry, remarks on nonuniform and derivative samples | shannon1949; meijering2002 |
| 1949 | I. Someya | independent Japanese statement | ferreira-higgins2011 |
| 1949 | Weston | independent English statement | meijering2002 |

**Whittaker 1915 as "first publication".** Lipshitz and Vanderkooy say the sampling theorem "was actually first published
by Whittaker as early as 1915" [lipshitz-vanderkooy2004 §0]. Higgins does not support that as it stands. The determination part was in
print in 1897 and the series in 1899, both by Borel. What was new in Whittaker's "groundbreaking" paper is the link between them: the
sum of the cardinal series is the one interpolant that is band-limited [higgins1985 §1.1, 1.4]. Meijering accordingly credits
Whittaker, and Ogura, with both parts "in a somewhat different form", and Borel with priority on the first [meijering2002 p. 325]. So
Whittaker 1915 is a fair date for the series *with* its band limit, not for the theorem as a whole. *(Corrected here:
the table said Borel made "no band-limited statement". That is true of his 1899 series, not of his 1897 paper.)*

**Cauchy, nuanced.** Cauchy 1841 does contain a sampling theorem, but the periodic, finite one: a
trigonometric polynomial with |n| ≤ M is given by its N = 2M + 1 equispaced values through an explicit
interpolation formula [benedetto-ferreira2001 Thm 1.1]; Lüke gives the same finite periodic statement to Lagrange
(1765) [luke1999]. This is the DFT's sampling theorem, not the cardinal series. The claim that Cauchy stated the
band-limited (cardinal-series) theorem is false: it comes from H. S. Black's *Modulation Theory* (1953,
p. 41), whose statement ("one instantaneous sample ... taken from each subinterval in any manner ... plus a knowledge
of the instant") cites Cauchy 1841; Higgins found nothing of the kind there or anywhere in Cauchy, whose paper is
about finite (Lagrange and trigonometric) interpolation with no band-limited function in it. Yen 1956, among others, repeated the
attribution; Jerri 1977 only reports that "some attribute it" to Cauchy [higgins1985 §1.2]. A second attribution, to Poisson (Neveu 1965), is equally without a
source [higgins1985 §1.3]. Black's wording is also wrong in substance: "in any manner" ignores the bunching cost of
[generalised-sampling.md](generalised-sampling.md) §4. "Nyquist rate" and "Nyquist interval" are Shannon's names in
recognition of Nyquist's 1928 telegraph result [shannon1949 p. 12], not a priority claim; the multiple-discovery
account is [ferreira-higgins2011].

Shannon's own extensions in the same paper are often forgotten: "the samples can be unevenly spaced, although, if
there is considerable bunching, the samples must be known very accurately"; "the value of the function and its
derivative at every other sample point are sufficient"; "any set of 2TW independent numbers associated with the
function can be used to describe it" [shannon1949 §II]. These are the seeds of generalised sampling
([generalised-sampling.md](generalised-sampling.md)) and he flagged the conditioning problem of bunched samples that
Yen and Kadec later made exact.

## 5. A time-limited signal is never bandlimited, and why that does not matter

**The contradiction.** A recording starts and stops, so it vanishes outside [0, T]. If it were in PW it would be an
entire function vanishing on an interval, hence zero (§1). So no recording is bandlimited, and the sampling theorem
never applies exactly. Equally, a bandlimited signal "goes on forever in time" [slepian1976 p. 292].

**Slepian's resolution.** Slepian separates *Facet A* (measurements in the real world, always finite precision)
from *Facet B* (the mathematical model) and argues that "bandlimited", "start" and "stop" are secondary constructs of
Facet B that must be made insensitive to unmeasurable details [slepian1976 pp. 292-295]. He defines: g is
*bandlimited to (-W, W) at level ε* if the energy of the difference between g and its band-truncated version is
below ε; *timelimited at level ε* likewise. With these definitions "all signals of finite energy are both bandlimited
to some finite bandwidth W and timelimited to some finite duration T" [slepian1976 p. 295].

**The dimension theorem.** Let N(W, T, ε, ε') be the smallest number of fixed functions whose combinations
approximate (at level ε') every signal band- and time-limited at level ε. Then for every ε' > ε,
`lim_{T→∞} N/T = 2W` and `lim_{W→∞} N/W = 2T`, so `N = 2WT + o(WT)` **independently of ε** [slepian1976 Theorem and
Appendix, a version of Landau-Pollak 1962]. The precision of measurement does not change the asymptotic count.

**The plunge.** The mechanism is the spectrum of the time-and-band-limiting operator, whose eigenfunctions are the
prolate spheroidal wave functions with eigenvalues `1 > λ_0 > λ_1 > ... > 0`: about 2WT of them are near 1, then
they fall ("plunge") to near 0 over a band of indices whose width grows only like log(WT) [slepian1976 Appendix eq.
9]. Landau and Widom's asymptotic, as quoted exactly by Karnik et al. (original not read; ScienceDirect is behind a
Cloudflare check), is `#{k : α < λ_k < 1 − α} = (2/π²) ln(c) ln(1/α − 1) + o(ln c)` as c → ∞, with c = πWT (so
that Σλ_k = 2c/π = 2WT) [karnik2020 §2]. The form used here,

```
#{ k : α < λ_k < 1 - α }  ≈  (2/π²) · ln((1 - α)/α) · ln(2π W T)                (4)
```

is the same statement with ln(2c) in place of ln(c); the difference, (2/π²) ln 2 ln((1−α)/α), is inside the o(ln c)
term and fits the DPSS counts below better. A guaranteed (non-asymptotic) version for N samples and half-bandwidth W
(cycles per sample) is `≤ (2/π²) ln(100NW + 25) ln(5/(α(1 − α))) + 7` [karnik2020 Thm 2]; for the 4000-sample row
below at α = 10⁻¹⁰ it gives 53 against the true 32. Either way the plunge width is logarithmic in both the
time-bandwidth product and the precision.

## 6. Degrees of freedom of a piece of music, computed

`scripts/dof_plunge.py` (computed here) counts discrete prolate (DPSS) concentration eigenvalues in (α, 1 - α) and
compares them with (4):

| N samples, 2NW | count in (1e-3, 1-1e-3) | (4) | count in (1e-6, ...) | (4) | count in (1e-10, ...) | (4) | eigenvalues > 0.5 |
|---|---|---|---|---|---|---|---|
| 1000, 40 | 8 | 6.8 | 16 | 13.5 | 24 | 22.6 | 40 |
| 2000, 100 | 10 | 8.0 | 18 | 16.1 | 28 | 26.8 | 100 |
| 4000, 200 | 12 | 9.0 | 20 | 18.0 | 32 | 30.1 | 200 |

The count above 0.5 equals 2NW exactly, and the transition set matches (4) to within 1-3 (the lower-order terms of
the asymptotic). Extrapolated with (4) to a **3-minute track band-limited to 20 kHz**: 2WT = 7.2 × 10⁶ dimensions,
and the transition region is only 40 dimensions at α = 10⁻⁵, 79 at 10⁻¹⁰ and 119 at 10⁻¹⁵ (computed here). In plain
terms: the "not quite bandlimited because it starts and stops" part of a track is a few dozen degrees of freedom out
of seven million, at energy levels from -100 to -300 dB. The edges of a track (fade-in, the first transient) carry
it. Practically it is the ringing of the reconstruction filter at the very start and end of the file, which is
exactly what a player sees when it starts a stream with zero history (inference).

## 7. What this means for an upsampling player

1. **The target is well defined.** By the converse (§2) the samples define a unique PW function; oversampling to
   705.6k means computing its values on a 16× finer grid. There is no ambiguity to resolve and no "missing
   information between samples" to invent ([oversampling-and-reconstruction.md](oversampling-and-reconstruction.md)
   §2 for what an interpolator can and cannot recover).
2. **Energy and noise are preserved exactly** by the ideal interpolator (Parseval (2)); any departure is the filter's
   (passband ripple, stopband leakage, truncation), and is quantified in [error-bounds.md](error-bounds.md) and
   [time-frequency-limits.md](time-frequency-limits.md).
3. **The start and end of a stream are the only places where "time-limited" bites.** A player that pre-rolls with
   zeros makes the file time-limited by construction; the reconstruction then rings at the cut. Fading the first and
   last few milliseconds, or reflecting rather than zero-padding, are choices with measurable, tiny effects (an open
   detail; not studied in a read source).
4. **Pure test tones are a different function class (B^∞).** Measurements with steady sines test the filter's
   frequency response; they do not test the finite-energy reconstruction properties (truncation, edge effects) that
   music exercises.

## 8. Limits of the results

- WKS is exact only in PW; real signals are approximately bandlimited at a level set by the ADC's anti-alias filter
  and noise floor. The approximation is quantified by (3) and Slepian's ε-levels, not by the theorem itself.
- The degrees-of-freedom count says nothing about *which* 2WT functions the ear resolves; perceptual dimension is
  topic 05's subject (`../05-psychoacoustics-audibility/`).
- The history table relies on secondary histories for the pre-1928 entries (Meijering, Ferreira-Higgins, Higgins
  1985, Lüke, Benedetto-Ferreira; Borel, de la Vallée Poussin, E. T. Whittaker, Ogura, Miner, Ferrar); the originals
  were not read. Higgins quotes Borel 1897 and Whittaker 1915 directly, with page numbers.
