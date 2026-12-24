# Error sources of sampling and reconstruction: truncation, aliasing, amplitude and jitter

**Summary.** Four errors separate a real reconstruction from the ideal cardinal series. Truncation of the plain sinc
converges slowly (worst case like 1/√N without a guard band, like 1/N with one), but a windowed kernel with a guard
band converges exponentially, as exp(-πD/2) in the time-bandwidth product D. Aliasing error is bounded by (1/π) times
the L¹ mass of the spectrum outside the band, a bound derived here in three lines. Independent amplitude errors pass
through the ideal interpolator with unchanged variance, while worst-case bounded errors are amplified by a Lebesgue
constant that grows like (2/π)ln N. White sampling jitter gives SNR = -20 log10(2π f σ), and at a higher sample rate
most of that error lands above the audio band. All four are computed here at 44.1k and 705.6k.

## Contents
1. Setting and notation
2. Truncation error: plain sinc, guard band, windowed kernels (with computed table)
3. Aliasing error: the L¹ bound, derived; what it means for an ADC and for a player
4. Amplitude (sample-value) errors: random and worst-case
5. Jitter (timing) error: white jitter, rms-frequency law, rate dependence, nonuniform bounds
6. Summary table of rates
7. What this means for our chain
8. Limits

---

## 1. Setting and notation

`T = 1/fs`, normalised time `u = t/T`. A signal f has spectrum in [-σ, σ] (rad/s) with **guard ratio**
`r = σT/π ≤ 1` (r = 20 kHz / 22.05 kHz = 0.907 for a 20 kHz signal at 44.1k). The truncated series uses samples
`|n - u| ≤ M` (2M terms). For windowed kernels the **time-bandwidth product** is `D = (kernel length in samples) ×
(transition width / fs)`; for a kernel of length 2M input samples and a transition from σ to 2π/T - σ,
`D = 2M(1 - r)` (this is the `D` printed by `scripts/errors.py`).

## 2. Truncation error

### 2.1 Plain sinc, no guard band (r = 1)
On a fixed interval around the centre of the kernel the worst-case rate over PW is 1/√N, and it needs only finite
energy. Derivation (e), two lines: with `u = t/T`, `e_N(u) = (sin πu/π) Σ_{|n|>N} (−1)^n f(nT)/(u − n)`; Cauchy-Schwarz
and `Σ_{|n|>N} (u − n)^{-2} ≤ 2N/(N² − u²)` give

```
|e_N(u)|²  ≤  (sin²πu / π²) · (E − E_N)/T · 2N/(N² − u²),     E − E_N = T Σ_{|n|>N} f(nT)²  (energy of the dropped samples)
```

which is Papoulis' 1966 bound as given by Marks [marks1991 eq. 5.84] and has the rate `(T − L)^{-1/2}` quoted by
[kircheis-potts-tasche2023 §2, citing their ref. 8]. What PW does not give is a rate *uniform in t*: near the ends of
the record (u → ±N) the bound blows up, and on C₀ the truncated operator is unbounded
([classical-theorem.md](classical-theorem.md) §3). *(Corrected: the text said there was "no rate in PW
alone".)* The first explicit bound, Tsybakov and Iakovlev's, is the same statement; Jerri prints it as
`(√2/π)·E·|sin(πt/Δt)|·√(TΔt/(T² − t²))` with "E the total energy" [jerri1977 eq. 127], which is dimensionally wrong
as printed: by the derivation above the factor in that place is the ℓ² norm of the samples, √(energy/Δt), not the
energy. The "universal" pointwise bounds of Olenko-Pogány for Bernstein classes are the modern form
[olenko-pogany2010].

### 2.2 Plain sinc with a guard band (r < 1): the classical 1/N bounds
The classical bounds, as reviewed by Jerri [jerri1977 §VI-A, eqs. 130-144; the 1960s originals themselves not read,
[still to read](../still-to-read.md)], for f band-limited to rW with sampling at 2W (so `1 − r` is the guard band as a fraction of
Nyquist), M = max|f|, 2N + 1 terms centred on t:

| Who | Bound | Reading |
|---|---|---|
| Helms-Thomas 1962 | `max abs(e_T) ≤ 4M / (π² N (1 − r))` | 1/N, constant ∝ 1/(1 − r). Their example: N = 24, W = 1 kHz, f below 750 Hz: ≤ 0.068·M |
| Helms-Thomas, asymmetric N₁, N₂ terms | `≤ 2M/(π²(1 − r)) · (1/N₁ + 1/N₂)` | the same, one-sided |
| Yao-Thomas 1966 | `≤ M abs(sin 2πWt) / (2π cos(πr/2)) · (1/N₁ + 1/N₂)` | tighter; zero at the sample points; cos(πr/2) ≈ π(1 − r)/2 near r = 1, so the same 1/(1 − r) blow-up |
| Yao-Thomas, energy E instead of M | `≤ 2(2ErW)^{1/2} abs(sin 2πWt) / (π²(1 − r)) · {1/N₁ + 1/N₂}` | for L² signals |
| Brown 1969 (real-variable proof) | `≤ (2√2/π^{3/2}) abs(sin πt) √E (tan(πr/2))^{1/2} (1/N₁ + 1/N₂)^{1/2}` (W = 1/2) | better than Yao-Thomas when r is close to 1 |
| Helms-Thomas "self-truncating" series | `≤ 1.48 M (qN − 1.74)^{−1/2} (3.2)^{−qN}`, q = 1 − r | the kernel is sinc × [sinc(qWt·2π/m)]^m with m ≈ Nqπ/e: a time window, and the error is **exponential**: 6.8·10⁻⁴·M in the same example, 1/100 of the plain bound |

My own derivation of the 1/N form (e), kept because it shows where the 1/(1 − r) comes from:

1. Write `sinc(u - n) = sin(πu)·(-1)^n / (π(u - n))`. The truncation error is
   `e_M(u) = (sin πu / π) · Σ_{|n-u|>M} g_n /(u - n)` with `g_n = (-1)^n f(nT)`.
2. `g_n` are the samples of `f(t)e^{iπt/T}`, whose spectrum is f's shifted by π/T: it occupies
   `[π/T - σ, π/T + σ]` and so, modulo 2π/T, avoids a neighbourhood of zero frequency of half-width
   `π(1 - r)/T`. A bounded sequence with no spectral content near DC has bounded partial sums:
   `|S_n| = |Σ_{k≤n} g_k| ≤ K·max|f| / (1 - r)` with K a modest constant (replace the step that forms the running sum
   by the step minus a smooth low-pass step of width π(1 - r); the difference is absolutely summable with norm
   ∝ 1/(1 - r)).
3. Abel summation of the tail against the monotone weights `1/(u - n)` gives
   `|e_M(u)| ≤ 2K max|f| / (π (1 - r) (M - |u|))`.

This is the Helms-Thomas form with an unspecified K; their published constant is 4/π² per side-pair (table above),
and the |sin| factor of Yao-Thomas is the `sin πu` in step 1. So with a guard band the plain sinc converges like
**1/M, with a constant that blows up as 1/(1 - r)**. At r = 0.907 the constant is 11 times that at r = 0.

**The exact constant (e).** For the tone at the band edge, f = e^{iπru}, the tail is a geometric series with
slowly varying weights, and summation by parts gives its leading term exactly:
`Σ_{n>N} (−1)^n e^{iπrn}/(n − u) = ± e^{iθ} / ((1 + e^{iπr})(N − u)) + O(N^{-2})`, with `|1 + e^{iπr}| = 2cos(πr/2)`. Hence each side
contributes `|sin πu| / (2π cos(πr/2) N)`: the tone at the band edge **attains the Yao-Thomas bound** to first order
when the two tails add in phase, so its constant cannot be improved and the plain sinc cannot do better than
1/((1 − r)N) on bounded signals. Checked (`scripts/exam_truncation.py`): the supremum error of the tone over the bound is
1.000 at r = 0.5 and 0.75 for N = 64 to 4096; at r = 0.907 it is 0.97, 0.31 and 0.82 for N = 64, 512, 4096, because the
relative phase of the two tails depends on N. For r near 1, `cos(πr/2) ≈ π(1 − r)/2`, and the Helms-Thomas constant is a
factor 2 above it.

**The 1962 self-truncating series against the modern limit (e; corrected).** A kernel with 2N taps
and a guard band q (fraction of Nyquist) has its transition from (1 − q)·fs/2 to (1 + q)·fs/2, width q·fs, so
**D = 2qN** (the D of §1 and §2.3). Helms-Thomas decay as 3.2^{−qN}; since their optimum power is m = πqN/e and the
error is then e^{−m}, the exact exponent of the *bound* is `e^{−πqN/e} = e^{−πD/(2e)}`. The windowed kernels of §2.3
decay as e^{−πD/2}, and the minimax limit of [time-frequency-limits.md](time-frequency-limits.md) is e^{−πD/2}/(π√D). So
the 1962 bound guarantees **1/e = 37 % of the optimal exponent**. (The first version of this page used D = qN here and
reported 74 % for the bound.)

The *kernel* is better than its bound, which replaces |sin| by 1 and adds the tail terms without their alternating signs.
Computed with the best integer power for each length, r = 0.75, tones over the whole band (`scripts/exam_truncation.py`):

| N per side | D = 2qN | 1962 bound | self-truncating kernel, best power | best Kaiser | e^{−πD/2}/(π√D) |
|---|---|---|---|---|---|
| 16 | 8 | -40.5 dB | -95.2 dB | -116.5 dB | -128.1 dB |
| 24 | 12 | -63.5 | -143.2 | -172.7 | -184.5 |
| 32 | 16 | -85.4 | -177.8 | -228.7 | -240.3 |
| 40 | 20 | -106.8 | -217.3 | -283.3 | -295.8 |

The fitted exponent of the kernel is 2.31 per unit qN against π for the optimum: **about 74 % of the optimal rate in
practice** over D = 8-20 (a fit over four lengths, not an asymptotic statement). The old figure was thus about right
for the kernel, by accident, and wrong for the statement it was attached to. In length, the 1962 kernel needs about 1.3
times the taps of a Kaiser window at equal depth. Everything since has been a better window, not a new principle.
(The Kaiser column is about 12 dB above the last one: 6 dB is the window's known distance from the minimax ripple, and
the rest is mostly that this is a peak time-domain error, where the images on both sides of the band add.) Jerri also records that Mendelovicz and Sherman
found "a few percent oversampling gives a significant improvement" and that the cardinal series "converges slowly
but is best at the Nyquist rate" [jerri1977 p. 1586], which is the same statement as D, not N, setting the error.

### 2.3 Windowed (regularised) kernels: exponential convergence
Multiply the sinc by a window φ supported on `|t| ≤ mT`. Kircheis, Potts and Tasche prove, for f in PW with
bandwidth N/2 sampled at rate L = N(1 + λ):

```
‖f - R_{sinh,m} f‖_∞ ≤ N · e^{-m π λ/(1+λ)} · ‖f‖_2          (sinh-type window)              [KPT Thm 4.2]
‖f - R_{cKB,m} f‖_∞ ≤ (7Nmπλ(1+λ+4mλ) / (4(1+λ)²)) · e^{-mπλ/(1+λ)} · ‖f‖_2   (continuous Kaiser-Bessel) [KPT Thm 4.3]
```

with window parameter `β = πmλ/(1+λ)` [kircheis-potts-tasche2023 §4]. Translating: the transition runs from N/2 to
L - N/2, so its width over the rate is `λ/(1+λ)`, the kernel spans 2m samples, and `mπλ/(1+λ) = πD/2`. **The error
falls as e^{-πD/2}, 13.64 dB per unit of D.** Regularising in the frequency domain instead (a smooth filter with a
compactly supported spectrum) gives only algebraic decay for explicit filters [KPT §3] and root-exponential decay for
Gevrey-class filters [strohmer-tanner2005 abstract]; the time-domain window wins. This is the theoretical reason the
windowed sinc, not the frequency-sampled filter, is the right family; the minimax version of this limit is in
[time-frequency-limits.md](time-frequency-limits.md).

### 2.4 Computed at 44.1 kHz
`scripts/errors.py` part A (computed here): a 200-tone random signal band-limited to B, sampled at 44.1k,
reconstructed at mid-sample points from 2M samples, by the plain sinc and by a Kaiser-windowed sinc with
`β = πD/2`. Error rms relative to signal rms:

| M (each side) | B = 20 kHz: D | plain sinc | Kaiser | B = 21.9 kHz: D | plain sinc | Kaiser |
|---|---|---|---|---|---|---|
| 16 | 3.0 | -31.1 dB | -57.7 dB | 0.2 | -26.1 dB | -26.3 dB |
| 64 | 11.9 | -41.9 | -185.5 | 0.9 | -38.8 | -42.1 |
| 256 | 47.6 | -54.7 | -275.1 (floor) | 3.5 | -51.5 | -83.4 |
| 1024 | 190 | -66.8 | -275.1 (floor) | 13.9 | -60.1 | -229.7 |
| 4096 | 762 | -80.3 | -268.3 | 55.7 | -74.3 | -273.9 (floor) |
| 16384 | 3047 | -90.1 | -263.3 | 223 | -87.0 | -273.9 (floor) |

Readings: (a) the plain sinc improves by about 6 dB per doubling of M, the 1/M law of §2.2, and is still only at
-90 dB with 32,768 taps. (b) The Kaiser kernel follows e^{-πD/2} until it hits the
evaluation floor near -270 dB (double-precision evaluation of the 200 test cosines at large t, not a property of the
kernel; the slight worsening at the largest M is that floor rising with the argument size). (c) What decides the
error is D, not M: at B = 21.9 kHz the same 2048 taps give -230 dB only because D reached 13.9. This is the
transition-band trade that the [engineering page on very long filters](../../engineering/very-long-filters.md) tabulates for the shipping filters.

## 3. Aliasing error

### 3.1 The bound, derived (e)
Let f have an integrable spectrum F, not necessarily bandlimited, and let `S f` be the cardinal series of its samples.
By the aliasing formula ([classical-theorem.md](classical-theorem.md) eq. 3), the spectrum of `f - Sf` is
`-Σ_{k≠0} F(ω - 2πk/T)` inside the band and `F(ω)` outside it. Bounding the inverse transform by the L¹ norm:

```
|f(t) - (Sf)(t)| ≤ (1/2π) [ ∫_{|ω|>π/T} |F| dω  +  ∫_{|ω|<π/T} Σ_{k≠0} |F(ω - 2πk/T)| dω ]
                 = (1/π) ∫_{|ω|>π/T} |F(ω)| dω         for all t.                               (A)
```

The two terms are equal because the folded copies tile the out-of-band region exactly once. This is the classical
Weiss (1963) and Brown (1967) bound. Brown needs only F ∈ L¹; the series is the limit of its symmetric partial sums, for each t
[brown1967 Theorem 1, Lemma 2]. (His Lemma 3 also claims uniform convergence on ℝ for every bandlimited F ∈ L¹. That is false, his 1968 erratum
adds square integrability [brown1967-ieantn], and Theorem 1 does not need it; see [classical-theorem.md](classical-theorem.md) §3 item 3.) The constant
cannot be reduced: `f(t) = sin 2π(t − ½)/(π(t − ½))` with unit sampling is zero at every sample, so the whole signal is alias error, and
its peak, 2, equals the bound [brown1967 p. 81, with W = ½; also higgins1985 §2.5]. *(Corrected: the text said the bound "is attained except at the sample points", as if for every signal; it is
attained by such examples, while the test signals below reach 41-60 % of it.)*

**Bandpass form, now first-hand.** Take a band of width W (Hz) around ω₀, `I = {| |ω| − ω₀ | ≤ πW}` with ω₀ > πW, and sample f and its Hilbert
transform f̂, each at rate W. With `ψ(t) = cos(ω₀t)·sinc(Wt)`:

```
| f(t) − Σ_n [ f(n/W) ψ(t − n/W) − f̂(n/W) ψ̂(t − n/W) ] |  ≤  (1/π) ∫_{ω ∉ I} |F(ω)| dω                    (A-BP)
```

**the same constant as the low-pass form**, and again not reducible [brown1967 Theorem 2 and the note on p. 83]. *(Corrected: this page
said "twice the constant", from [jerri1977 eq. 187], which prints 2 where Brown has 1/π.)* Two remarks on the paper (e). Brown assumes only that |F|
is even, but his proof takes a real part and so needs f real. The statement holds for any F ∈ L¹: apply Theorem 1 to `f + if̂` and `f − if̂`
separately, each shifted to zero frequency, and add half of each error. And his closing remark, that without evenness the bound becomes
(2/π) times the integral over *positive* out-of-band frequencies, fails for complex f: an F that lives on negative frequencies only would get the bound 0.
For real signals the bound holds as printed.

Standish showed that no bound of the form α(t)·∫_{|ω|>σ}|F|² (out-of-band
*energy*) can hold for all finite-energy signals [jerri1977 eq. 188]: for deterministic signals the out-of-band L¹
mass, not the out-of-band energy, is what controls the worst-case alias. For random signals the energy form returns:
Thomas and Liu showed that with a uniformly random sampling phase the mean-square aliasing error is exactly
**twice the power outside the band**, `E|f − f_s|² = (1/π)∫_{|ω|>σ}Φ(ω)dω`, halved by an optimum prefilter;
Brown showed that fixed sampling phase gives at most twice that [jerri1977 eq. 182]. Computed check (`scripts/alias_bound.py`):
for Gaussian pulses and Gaussian-windowed tones near the band edge, the true maximum error is 41-60 % of the bound
and never exceeds it (e.g. a Gaussian of width s = 0.8 sample periods: error 1.25e-2, bound 2.39e-2; a tone at
0.95 of Nyquist under an s = 1 window: 0.53 vs 0.89). So the bound is tight within about a factor of 2 for ordinary
signals, which makes it a usable engineering estimate, not only a theorem. Kozachenko and Olenko give joint
aliasing-truncation bounds for non-bandlimited stochastic signals [kozachenko-olenko2016, abstract].

### 3.2 What it means in audio
- **For the ADC:** (A) is the error of a converter with no anti-alias filter. Real converters filter first; the
  residual is what the decimation filter passes above fs/2. Computed here (`scripts/adc_band_edge.py`) with a
  131-tap equiripple 2:1 decimator meeting a PCM1804-class spec (pass 0.453 fs, stop 0.547 fs, 100 dB
  [ti-pcm1804]): a source tone at 24.1 kHz lands at 20.0 kHz attenuated by 94 dB; one at 23.1 kHz lands at 21.0 kHz
  attenuated by only 26 dB; at 22.1 kHz it is attenuated 6.6 dB and lands at 22.0 kHz next to the true content,
  itself attenuated 5.5 dB. Integrated over 20-22.05 kHz, the aliased power is only **13-16 dB below the true
  content** for flat to -24 dB/octave source spectra. Below 20 kHz the file is alias-free to 94-116 dB; **the top
  2 kHz of a 44.1 kHz file from a half-band ADC is a mixture of signal and alias.** Details and consequences in
  [oversampling-and-reconstruction.md](oversampling-and-reconstruction.md) §4.
- **For the player:** a player that only interpolates never aliases. It aliases when it *decimates* (e.g. a
  705.6k → 44.1k path for analysis, 48k-family → 44.1k-family conversion, or a DSD → PCM stage) and then (A) with F
  replaced by the decimation filter's stopband leakage is the bound. Topic 12 owns decimation
  (`../12-decimation-adc-src-quality-mqa/`).

## 4. Amplitude (sample-value) errors

Let the samples carry errors `ε_n` (quantisation, dither, arithmetic). The reconstruction error is
`Σ ε_n sinc(u - n)`.

- **Random, independent, variance s²:** the error variance at every t is `s² Σ_n sinc²(u - n) = s²` exactly
  (computed here: 0.9798 with 20 terms, 0.99980 with 2000, 0.999998 with 200,000 at the mid-sample point,
  `scripts/errors.py` B). The ideal interpolator neither adds nor removes white noise power; at 16× it places it all
  in 0-fs/2, where its density per Hz is what it was in the file (total power s² over the same 22.05 kHz); the
  band from 22.05 to 352.8 kHz is empty. *(Corrected: the text said the density falls to 1/16.)*
  Oversampling therefore never reduces noise already in the file. What does fall to 1/16 per Hz is noise *added at the
  output rate* with a fixed power per sample, such as the player's own output quantisation (topic 06).
- **Random noise of bounded size, at the Nyquist rate exactly:** the worst case of the next item does not occur by chance.
  For independent, uniformly distributed sample errors the interpolated noise has almost surely a globally bounded
  average modulus [thakur2010 abstract, §1]; for bounded errors without such a statistical condition it need not.
- **Worst case, |ε_n| ≤ ε:** the error can reach `ε Σ_{|n|≤M} |sinc(u - n)|`, the Lebesgue function of the
  truncated series. At u = 1/2 this equals `(2/π)(ln 4M + γ)` (computed here: 2.716 for M = 10, 5.648 for M = 1000,
  8.579 for M = 100,000, i.e. +8.7, +15.0, +18.7 dB; the closed form matches to all printed digits). Kircheis et al.
  prove `‖f̃ - f‖_∞ < ε((2/π)ln T + 5/4 + 1/(2T))` for any errors bounded by ε on 2T + 1 samples, and show it is
  attained to within 1/(2T): the pattern `ε_k = ε·sign(sinc(1/2 - k))` gives
  `‖f̃ - f‖_∞ ≥ ε((2/π)ln T + (4/π)ln 2 + 2γ/π)`, and `(4/π)ln 2 + 2γ/π = 1.250`
  [kircheis-potts-tasche2023 Thm 2.4]. With a windowed kernel
  the gain is bounded: `ε(2 + L φ̂(0))`, which for the sinh window grows only like √m [KPT Thms 4.4-4.5]. For a real
  FIR the worst-case gain is the sum of absolute taps of the worst polyphase branch; the [engineering page on very long filters](../../engineering/very-long-filters.md) measured 2.18
  (+6.8 dB) for a 65,536-tap branch. This is the same quantity as the worst-case inter-sample overshoot of
  full-scale input (the [engineering page on headroom](../../engineering/headroom-and-true-peak.md)), seen from the error side.

## 5. Jitter (timing) error

### 5.1 White jitter on a sine: the standard law, verified
Sampling `A sin(2πf t)` at `nT + τ_n` with independent `τ_n ~ N(0, σ_τ²)` gives, to first order, an error
`A·2πf·cos(2πf nT)·τ_n` of power `A²(2πfσ_τ)²/2`, so

```
SNR_jitter = -20 log10(2π f σ_τ)    (dB, relative to the sine's power)                     (J1)
```

Computed here (`scripts/errors.py` C, 65,536 samples): σ = 1 ns, 1 kHz → 104.0 dB (formula 104.0); σ = 100 ps,
20 kHz → 98.0 dB (98.0); σ = 10 ps, 20 kHz → 118.1 dB (118.0). The law holds to 0.1 dB at both 44.1k and 705.6k.

### 5.2 For a general signal: the rms-frequency law (e)
For a stationary signal with power spectrum S(f), the same first-order argument gives error power
`σ_τ² · E[f'(t)²] = σ_τ² (2π)² ∫ f² S(f) df`, so

```
SNR_jitter = -20 log10(2π f_rms σ_τ),   f_rms² = ∫ f² S(f) df / ∫ S(f) df.                   (J2)
```

Music's f_rms is a few kHz (its spectrum falls with frequency), so (J1) at 20 kHz full scale is a worst case by
10-20 dB (inference; the f_rms of real music was not measured here).

### 5.3 Where white jitter noise lands, and why a high rate helps
Independent τ_n make the error sequence white over 0-fs/2. Only the part below 20 kHz matters: at 44.1k the in-band
share is -0.4 dB (10 log10(22.05/20)), at 705.6k it is **-12.5 dB** = 10 log10(352.8/20) (computed here: −12.4). So
for *white* jitter of equal σ_τ a 16× converter gains the difference, **12.0 dB** = 10 log10 16, of in-band SNR
*(corrected: the text counted the −12.5 dB share as the gain)*. Real clock jitter is not white: low-frequency phase noise puts
the error in sidebands close to the tone, which no rate change moves; sinusoidal jitter at f_j makes sidebands at
f ± f_j of level `20 log10(π f Δt)` (peak Δt) — the [engineering page on clocking](../../engineering/clocking-models.md) has the spur table. A 1-bit or few-level DAC is
more jitter-sensitive than (J2) suggests because the jitter multiplies the slew of the *modulated* output, including
its shaped noise; that is topics 07/08's subject (`../07-delta-sigma-dsd/`, `../08-dac-architecture/`).

Where white jitter comes from is itself a folding fact (§3, [bandpass-sampling.md](bandpass-sampling.md) §5):
Brannon's ADC note shows the sampling clock's *wideband* noise, out to the encode input's bandwidth (750 MHz in his
example), aliased into the Nyquist band "over 24 times", raising the jitter noise density by almost 14 dB, while
close-in phase noise "cannot alias and therefore only contributes once" [adi-an756 pp. 5-6, class (c)]. So the white
part of a converter's jitter is set by how much broadband noise reaches its clock pin, not by its PLL's close-in
spec; filtering the clock line is as much a jitter measure as a clean oscillator (f).

### 5.4 Deterministic timing perturbations and the 1/4 limit
If the sampling instants are `t_k = k + d_k` (in units of T) with `|d_k| ≤ a < 1/4`, the kernels `sinc(· - t_k)` form a
Riesz basis of PW_π (Kadec's 1/4 theorem) with bounds `1 ∓ λ`, `λ = 1 - cos πa + sin πa`, and the Gram-matrix inverse
satisfies `‖G⁻¹‖ ≤ 1/(1 - λ)²`; reconstruction is stable but its conditioning degrades as a → 1/4, where λ → 1
[zwaan1990 eqs. 1.6-1.8, §2]. Zwaan bounds the jitter error of reconstructing with the *wrong* time markers by
`‖I - V‖·‖T'‖·‖g‖` (V the operator mapping exact to perturbed kernels) [zwaan1990 Prop. 3.1]. Computed here
(`scripts/kadec_gram.py`, 801-sample finite sections): random uniform perturbations of half-width a give Gram
condition numbers 2.0 (a = 0.1), 4.3 (0.2), 5.5 (0.24), 9.9 (0.3), 38 (0.4). Finite sections cannot show the exact
1/4 threshold (it is a property of the infinite system); they show the steady loss of conditioning. These matter
for nonuniform-sampling reconstruction ([generalised-sampling.md](generalised-sampling.md)), not for a clocked DAC,
whose jitter is tiny (σ_τ/T ~ 10⁻⁷ at 705.6k with 100 ps).

## 6. Summary table of rates

| Error | Plain sinc | Windowed sinc, guard band | Notes |
|---|---|---|---|
| Truncation | 1/√N worst case (r = 1); 1/N with guard band, constant ∝ 1/(1-r) | e^{-πD/2}, D = length × transition | §2; computed |
| Aliasing | (1/π)∫_{out} abs(F) | same (a property of the input) | §3; derived |
| Random amplitude | variance unchanged | variance × Σh²-normalised, ≈ unchanged | §4 |
| Worst-case amplitude | (2/π) ln N + O(1) | Σ abs(h) of worst branch (2.18 measured) | §4; the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) |
| White jitter | -20log10(2π f_rms σ) | same; in-band share falls 10log10(fs/2/20k) | §5; computed |

## 7. What this means for our chain

1. **Truncation is a solved problem** given a guard band: e^{-πD/2} means every 0.73 extra units of D buys 10 dB
   (13.64 dB per unit).
   The only expensive case is content near fs/2, where the guard band vanishes; see
   [time-frequency-limits.md](time-frequency-limits.md) for the minimax limit and what a million taps buys.
2. **Aliasing in a 44.1k file is the ADC's fixed contribution in 20-22.05 kHz** (13-16 dB below the content there
   for a half-band ADC, 4.5-8.4 dB for the asymmetric filters of several current chips, computed); no fixed player filter can
   separate it. A steep filter that preserves 21-22 kHz preserves that alias too.
3. **Noise in the file is not reduced by upsampling.** Arithmetic and dither noise added by the player is what the
   player controls (topic 06, topic 10).
4. **Worst-case gain ≈ Σ|h| per branch** sets the headroom budget; already in the [engineering page on headroom](../../engineering/headroom-and-true-peak.md).
5. **A 705.6k DAC clock gains ~12 dB against white jitter**, nothing against close-in phase noise.

## 8. Limits
- The classical constants in §2.2 and §3.1 are quoted from Jerri's 1977 review (OCR of a scan, checked against the
  page images and, for Helms-Thomas, against his worked example); the 1960s originals were not read ([still to read](../still-to-read.md)). My own O(1/N) derivation has an unspecified constant K.
- Jitter analysis is first order (σ_τ·f ≪ 1), valid by many orders of magnitude at audio rates.
- The ADC alias numbers depend on the decimator model; real converters with slow-roll-off or minimum-phase
  decimators alias more (topic 12).
