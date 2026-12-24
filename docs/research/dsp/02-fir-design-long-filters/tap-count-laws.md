# Tap-count laws: the theorem behind them, the checks, and what 65,535 taps per phase buy

**Summary.** The length of the best possible (minimax) filter is not an empirical matter: it is a theorem (Fuchs; Shen
& Strang 1999; Eremenko & Yuditskii 2007). At a transition factor D = N·Δf/f_s no linear-phase filter does better than
δ = e^(−πD/2)/(π√D), and a Kaiser window reaches exactly twice that, 6.02 dB less, in the limit. Checked here against
quadruple-precision designs to 0.1–0.5 dB for D = 4–19 (70–282 dB) and N = 201–6401. Against it the classic estimates
(Kaiser's two, Bellanger, Ichige) are right to 1–4 % and Herrmann's fails at equal deep ripples (−23 % at 260 dB). At
a million taps a 260-dB transition is 14.6 Hz (HFT248D), 12.0 Hz (Kaiser), 11.7 Hz (minimax), 8.6 Hz (relaxed passband).

## Contents
1. The laws as published
2. The theorem
3. Checked against exact designs
4. Exact laws for windowed sincs
5. What 65,535 taps per phase and 1,048,560 taps at 16× buy
6. The cost of doubling: transition, latency, arithmetic
7. Limits, and what was corrected

The [engineering page on very long filters](../../engineering/very-long-filters.md) gives the Kaiser, Herrmann and Bellanger formulas and a Kaiser length table for the 20–22.05
kHz specification [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]; it does not test the laws at depth and calls their use at δ = 10^−10 "extrapolation". §2
replaces that extrapolation by a proof.

## 1. The laws as published

Notation: D = N·Δf/f_s (Δf = transition width), A = −20 log10 δ, δp/δs = passband and stopband ripple.

| Law | Formula | Origin |
|---|---|---|
| **Minimax, theorem** | δ = e^(−πD/2)/(π√D), i.e. **A = 13.644·D + 10 log10 D + 9.943 dB** (δp = δs, N → ∞) | [shen-strang1999; eremenko-yuditskii2007]; §2 |
| Kaiser, window method | D = (A − 7.95)/14.36 (and β = 0.1102(A − 8.7) for A > 50) | Kaiser 1974, via scipy `kaiserord` [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]; [karam-handbook eq. 11.28–11.29] |
| Kaiser, equiripple estimate | D = (−20 log10 √(δpδs) − 13)/14.6 | Kaiser 1974 [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]; [karam-handbook eq. 11.59] |
| Herrmann–Rabiner–Chan | D = D∞(δp,δs) − f(δp,δs)·(Δf/f_s)², D∞ = (0.005309L_p² + 0.07114L_p − 0.4761)L_s − (0.00266L_p² + 0.5941L_p + 0.4278), f = 11.01217 + 0.51244(L_p − L_s), L = log10 δ | BSTJ 52 (1973) [herrmann1973, read in part: constants and fitting range checked]; [karam-handbook eq. 11.60] |
| Bellanger | D = (2/3)·log10(1/(10 δp δs)) | Bellanger, *Digital Processing of Signals*, via Weckesser [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)] |
| Ichige, Iwaki & Ishii | D = 1.101·(−log10 2δ)^1.1 for δp = δs, times an arctangent correction for cutoffs near 0 or f_s/2; a second term for δp ≠ δs | fitted to several hundred thousand odd *and* even designs, N mostly below 200 [ichige2000 eq. 8–13, pp. 1009–1012 read] |
| fred harris' rule of thumb | N ≈ (A/22)·(f_s/Δf), i.e. D = A/22 | harris, *Multirate Signal Processing for Communication Systems* (2004) [secondary: quoted by D. Boschen, dspse-37646; book not read] |

All but harris' say the same thing in different words: length is proportional to log(1/(δpδs)), i.e. to the *sum* of the
passband and stopband depths in dB, divided by the transition. harris' rule assumes a typical communications passband
ripple (~0.1–1 dB) that contributes little to the product; it is not meant for δp = δs. Its users say as much: designs
sized by it meet the rejection and "exceeded my passband ripple requirements" [dspse-37646, Boschen; category d].
Equating it with Kaiser's equiripple estimate gives the passband depth it implicitly assumes: A_p ≈ 0.33·A_s + 26 dB
(about 59 dB at A_s = 100 dB, 112 dB at 260 dB; own derivation).

## 2. The theorem

**The question.** With x = cos ω a Type I filter of N = 2M + 1 taps is a polynomial of degree M in x. How well can a
polynomial of degree M be 1 on one interval and 0 on another? This is a problem of approximation theory older than
digital filters, and its answer is known with the constant in front.

**Fuchs: geometric decay with a known rate** (via [shen-strang1999 Theorem 1]). For two intervals the best error obeys
A₋·M^(q−1/2)·e^(−Mβ) ≤ δ_M ≤ A₊·M^(q−1/2)·e^(−Mβ), where β is the value of the intervals' Green's function (the potential
of a conductor consisting of the two bands) at its one critical point, inside the gap. So δ falls exponentially in the
length, with a rate that depends only on the bands: the linear law of dB against taps is exact to leading order, for
every depth.

**Shen & Strang: the rate for a low-pass** [shen-strang1999 Lemma 3, Theorems 3–6]. For a transition centred on f_s/4,
β = ln cot(ω_p/2), which is Δω/2 for a narrow transition; for any other cutoff the rate is the same as long as Δω is
small against the distance to 0 and to π. With the double logarithm that comes from the 1/√M,

```
N ≈ (20 log10(1/δ) − 10 log10 log10(1/δ)) / (2.171·Δω)          2.171 = 5·log10(e)
```

They note that Kaiser's 2.324 in that place is 7 % too large, his "−13" standing in for the double logarithm over the
range he fitted [shen-strang1999 §I, §IV].

**Eremenko & Yuditskii: the constant.** The best odd polynomial of degree 2m + 1 to sgn(x) on a ≤ |x| ≤ 1 has error L with

```
L ~ (1 − a)/√(π a) · ((1 − a)/(1 + a))^m / √m          (m → ∞)
```

[eremenko-yuditskii2007 Theorem 1]. A half-band-centred low-pass is A(ω) = ½ + ½·P(cos ω) with P such a polynomial,
a = sin(πD/N) and δ = L/2 (own reduction, category e). Letting N → ∞ at fixed D, a → πD/N, m → N/4:

```
δ_min(D) = e^(−πD/2) / (π √D)            A = 13.644 D + 10 log10 D + 9.943 dB
```

which is also their Theorem 2 for functions of exponential type, and topic 01's equation (M) for the best interpolation
kernel of finite support (`../01-sampling-theory/`): the same number bounds a filter and an interpolator.

**Kaiser's window reaches exactly twice that.** Fuchs, Kaiser and Landau computed the asymptotics of the Kaiser window's
own error, δ ≃ √(8/(πΔω))·N^(−1/2)·e^(−ΔωN/4) [shen-strang1999 §V], which in D is

```
δ_Kaiser(D) = 2·e^(−πD/2) / (π √D)          6.02 dB below the optimum, at every large D
```

So the "about 6 dB" advantage of an equiripple filter that textbooks quote and this topic measured is a factor of exactly
two in the limit, worth 0.43 in D at audio depths. **No window-design cleverness can gain more than 6 dB (0.43 bins of
transition) at equal ripple**, because that is all there is between a Kaiser and the theorem. In length, from the exact values of §3:

| Depth | 80 dB | 100 | 120 | 140 | 160 | 200 | 260 |
|---|---|---|---|---|---|---|---|
| extra taps of a Kaiser over the optimum | 8.0 % | 6.5 % | 5.4 % | 4.6 % | 4.1 % | 3.2 % | 2.5 % |

Topic 01 states 7 % at 100 dB and 3 % at 200 dB (`../01-sampling-theory/time-frequency-limits.md` §2.1), from the asymptotic ΔD; the two agree to rounding.

**Whose result this is.** The law is published: the rate and the root are Fuchs' and Shen & Strang's, the constant Eremenko & Yuditskii's, the Kaiser asymptotics
Fuchs, Kaiser & Landau's. Added here are only the rescaling to D, the checks of §3 and the table above.

**What it does not cover: minimum phase.** The law bounds |H − 1| with the phase included, so it holds for linear-phase filters only. If just the magnitude
is specified, |H|² is a non-negative linear-phase response of 2N − 1 taps with stopband δ² and passband ripple 2δ. By the geometric-mean rule that gives
3/4 of the length at equal ripple in the limit (topic 01, same section). Checked here on two quadruple-precision designs (`scripts/minphase_from_weighted.py`,
`scripts/out/minphase_from_weighted.out`): a minimum-phase filter at 107 dB needs 0.763 of the linear-phase optimum's length, one at 145 dB 0.759, i.e.
**24 % fewer taps**. Topic 04 measured ratios of 0.79–0.83 at 60–90 dB with a looser passband. The price is phase distortion near the band edge (topic 04).

**Unequal ripples.** With δp = K·δs the exponent applies to the geometric mean √(δpδs): the equilibrium charge that sets
the rate splits equally between the two sides of an isolated edge, so a weight K on one side moves the two depths by
±10 log10 K about the same mean (own argument from the potential-theoretic picture, category e; the numbers are in
`optimal-design-methods.md` §3.5). The prefactor improves with K: at D = 12–12.7 and K = 10^6 the mean depth is 3.8 dB above
the equal-ripple value. [shen-strang1999 §IV] gives a semi-empirical shift for this case, and
[eremenko-yuditskii2011 Theorem 1.1] the exact asymptotics for two bands of unequal length.

## 3. Checked against exact designs

**The theorem against quadruple-precision Remez** (computed here, `scripts/remez_quad.py`, `scripts/laws.py`,
`scripts/out/remez_equal.out`, `scripts/out/laws.out`; every design converged in 4–10 exchanges to an equioscillation gap below
10^−4 dB):

| N, cutoff f_s/4 | D | Remez | theorem at that N | limit N → ∞ |
|---|---|---|---|---|
| 201 | 17 | 253.82 dB (40-digit mpmath) | 253.62 | 254.19 |
| 401 | 4 / 12 / 19 | 70.59 / 183.72 / 281.22 | 70.09 / 183.45 / 281.00 | 70.54 / 184.46 / 281.96 |
| 1601 | 8 / 14 / 19 | 128.22 / 212.24 / 281.71 | 127.91 / 212.07 / 281.53 | 128.12 / 212.42 / 281.96 |
| 6401 | 14 / 18 | 212.49 / 268.18 | 212.33 / 267.97 | 212.42 / 268.08 |

Agreement is 0.1–0.5 dB, the residue being the theorem's own O(1/D) term. With the cutoff at f_s/32 (the 16×
interpolator's place) N = 6401 gives 212.28, 254.08 and 267.95 dB at D = 14, 17 and 18, within 0.2 dB of the same limit.
**D(A) therefore does saturate: a 6,401-tap design already stands within 0.1–0.2 dB of the infinite-length value, and nothing
is gained at 10^6 taps.** The small rise with N at fixed D in these tables (0.1–0.4 dB per doubling, shrinking) is a finite-N
effect; part of it is parity: with N = 4k + 1 and the cutoff at f_s/4 the two end taps of the optimum are zero.

**The published formulas against the exact values**, δp = δs (`scripts/out/laws.out`; the Kaiser and DPSS columns are solved to
10^−4 in D by `scripts/ultra_limit.py`):

| A (dB) | minimax (theorem) | Ichige | Kaiser equiripple est. | Bellanger | Herrmann | best Kaiser | Kaiser window law | DPSS | harris A/22 | HFT248D |
|---|---|---|---|---|---|---|---|---|---|---|
| 100 | 6.03 | 6.04 | 5.96 | 6.00 | 5.97 | 6.42 | 6.41 | 6.29 | 4.55 | 16.21 |
| 140 | 8.84 | 8.92 | 8.70 | 8.67 | 8.60 | 9.25 | 9.20 | 9.13 | 6.36 | 18.52 |
| 180 | 11.68 | 11.89 | 11.44 | 11.33 | 10.88 | 12.10 | 11.98 | 11.96 | 8.18 | 20.11 |
| 200 | 13.11 | 13.40 | 12.81 | 12.67 | 11.81 | 13.53 | 13.37 | 13.38 | 9.09 | 20.69 |
| 240 | 15.98 | 16.47 | 15.55 | 15.33 | 13.10 | 16.41 | 16.16 | 16.25 | 10.91 | 21.49 |
| 260 | 17.42 | 18.03 | 16.92 | 16.67 | 13.39 | 17.85 | 17.55 | 17.61 | 11.82 | 21.71 |

- **Use the theorem** for equal ripples; it is closed-form and exact to 0.05 in D from 70 dB up.
- **Kaiser's window formula** is 0.2–1.7 % short of the best Kaiser: use it to size, then add 2 %, or solve
  2e^(−πD/2)/(π√D) = δ, which is within 1 % at 80 dB and 0.1 % from 180 dB.
- **Kaiser's equiripple estimate and Bellanger** are 1–4 % below the minimax at 100–260 dB: slightly optimistic.
- **Ichige's formula** is the most accurate of the fitted ones to 140 dB and 2–3.5 % too long at 200–260 dB, outside its data.
- **Herrmann's formula fails at equal deep ripples**: −10 % at 200 dB, −23 % at 260 dB, because its quadratic in
  log δ is extrapolated. The paper states the range: about 1,500 Remez designs at N = 3–127 covering
  10^−5 ≤ δs ≤ 0.5, the quadratic fit made to the N = 127 data over 10^−6 ≤ δp, δs ≤ 0.1 (at most 120 dB), peak error
  1.3 % in D there [herrmann1973 §IV, read in part]. With a relaxed passband (δp = 10^−7 or 10^−5) it agrees with
  Kaiser's estimate to 1 % at 140–260 dB (`scripts/out/laws.out`), so the failure is in the δp = δs corner only.
- **harris' A/22** is 25–32 % low for δp = δs and should not be used for audio interpolators specified that way.

**The theorem as a check on published designs.** Because it is a bound, a claim of optimality can be tested with a pocket
calculator. Zahradnik, Vlček & Šimák give a closed-form ("non-numerical") design of half-band filters which they call "optimal
in the Chebyshev sense" [zahradnik2010; zahradnik2011, both read in part]. Their two examples reach 120.91 dB with N = 159,
ω_p = 0.4502π and 81.23 dB with N = 207, ω_p = 0.4752π, against optima of 127.08 and 87.30 dB from the quadruple-precision
Remez (`scripts/out/remez_halfband.out`): 6.2 and 6.1 dB short. The shape is optimal; the *scaling* is not. Evaluating the
coefficients they print (`scripts/zahradnik_check.py`, `scripts/out/zahradnik_check.out`) shows a passband error that swings between 0 and −2δ: the
taps are normalised so that |H| ≤ 1. Scaling the odd taps so that the ripple is centred on 1 (by 1.000086 in the second
example) raises it from 81.18 to 87.09 dB, 0.2 dB from the optimum. (The first example's printed coefficients have too few digits for the same test beyond 126 dB.)
So the closed form is the minimax filter to within 0.2 dB, and its published normalisation gives away 6 dB that one multiplication recovers.

## 4. Exact laws for windowed sincs

From the tail-integral law (`window-method.md` §1–2), for a windowed sinc:

```
D(A) = 2·b(10^(−A/20)),   b(δ) = min{ b : |T(b')| ≤ δ for all b' ≥ b },   T(b) = (1/N) ∫_b^∞ W(u/N) du
```

with three closed forms:

```
Rectangular:        |T(b)| ≈ 1/(π² b)                 ⇒  D = 2·10^(A/20)/π²          (×10 per 20 dB)
Fixed shape, tail ∝ u^(−p) beyond its sidelobe region:  D ∝ 10^(A/(20p))   (Hann/Blackman/Tukey p = 3, Lanczos p = 2)
Kaiser, b > β/π:    |T(b)| ≤≈ 1/(π² b I0(β))           ⇒  dA/dD → 20 log10(e)·π/2 = 13.64 dB per unit D (A → ∞)
```

The Kaiser bound and its asymptotic slope are derived and checked at 40 digits in `window-method.md` §5; Kaiser's
empirical 14.36 dB per unit D is the value at A ≈ 100 dB of a slope that falls slowly to 13.64 (13.644 + 4.343/D, from
§2). The numerical table (40 windows, 60–260 dB) is `window-method.md` §3.

## 5. What 65,535 taps per phase and 1,048,560 taps at 16× buy

At R = 16, N = 1,048,559 non-zero taps (the length of sinc-Mx and sinc-Ll, by the manual), one bin is f_s/N = 0.6729 Hz at 705.6k (44.1k family)
and 0.7324 Hz at 768k (48k family). Transition Δf = D × bin (computed here, `scripts/out/laws.out`; the Kaiser column
confirmed on the full kernel, `scripts/out/long_kaiser28_16.out`):

| A | HFT248D | Kaiser (best β) | minimax δp = δs | minimax, δp = 10^−7 | Lanczos | 48k family: HFT248D / Kaiser |
|---|---|---|---|---|---|---|
| 100 dB | 10.9 Hz | 4.3 Hz | 4.1 Hz | (4.9 Hz)* | 76 Hz | 11.9 / 4.7 Hz |
| 140 dB | 12.5 Hz | 6.2 Hz | 5.9 Hz | 5.9 Hz | 764 Hz | 13.6 / 6.8 Hz |
| 200 dB | 13.9 Hz | 9.1 Hz | 8.8 Hz | 7.2 Hz | 23 kHz | 15.2 / 9.9 Hz |
| 260 dB | 14.6 Hz | 12.0 Hz | 11.7 Hz | 8.6 Hz | — | 15.9 / 13.1 Hz |

\* at 100 dB a 10^−7 passband is stricter than δp = δs, hence wider.

With a window the passband ripple equals the stopband level (10^−13 at 260 dB, i.e. ±10^−12 dB). The same length
with a minimax design could instead hold ±10^−6 dB passband ripple and narrow the transition by 41 %. And as a
ratio: **every one of these transitions is between 4 Hz and 15 Hz: all of them sit inside 0.1 % of the band below
Nyquist.**

**At other output rates (PCM 1× to DSD1024).** A constant-time design (sinc-Mx, by the manual) keeps its length in *input*
samples (65,536), so its transition in Hz is fixed by the source rate, f_in/65,536 per bin, whatever the output rate;
only the tap count and the arithmetic grow. Worked numbers for a 44.1k source (direct-form multiply-adds; FFT
convolution changes the absolute cost, topics 03/10):

| Output | Ratio R | Taps (65,536·R) | Latency (half-length) | MAC/s direct (65,536 per output sample) | Transition at 260 dB (HFT248D) |
|---|---|---|---|---|---|
| 705.6k PCM (16×) | 16 | 1,048,576 | 0.743 s | 4.6·10^10 | 14.6 Hz |
| DSD64 rate 2.8224 MHz (64×) | 64 | 4,194,304 | 0.743 s | 1.8·10^11 | 14.6 Hz |
| DSD256 11.2896 MHz (256×) | 256 | 16,777,216 | 0.743 s | 7.4·10^11 | 14.6 Hz |
| DSD1024 45.1584 MHz (1024×) | 1024 | 67,108,864 | 0.743 s | 3.0·10^12 | 14.6 Hz |

(Laako: sinc-Mx "at DSD256 rate … is thus … 16M taps" [[prior art](../../prior-art/README.md)].) The response a long filter delivers does not
improve with the output rate; a 1× → 16× PCM stage followed by cheap wide-transition stages to the modulator rate
delivers the identical response. HQPlayer's manual documents such a path for the Gaussian family, "two stages with 16x intermediate
rate" [[prior art](../../prior-art/README.md)].

The question "what do the taps buy" therefore has a precise answer: for a design whose cutoff sits inside 20–22.05 kHz,
N buys how close to the cutoff the response is flat and how close above it the images are gone. Content below
20 kHz is untouched by the choice between 4.7k taps and 1M taps (reconstruction error −216 dB vs −219 dB
[[engineering page on very long filters](../../engineering/very-long-filters.md)]). The million-tap class is examined in `million-tap-class.md`.

## 6. The cost of doubling

Doubling N halves Δf (exactly, by the law: D is fixed); roughly doubles the pre-ringing duration at deep thresholds
(the impulse is sinc envelope × window, |h| ≈ w(t/T)/(2π f_c t); where the window sets the decay, the crossing time
scales with T; only at shallow levels, where the 1/t envelope alone crosses first, is the duration independent of N:
at a million taps two Kaiser filters both cross −60 dB at 7.5 ms, but −144 dB at 449 and 503 ms, `million-tap-class.md` §5); doubles
the latency (half the length; 0.743 s at 1,048,560 taps and 705.6k), and doubles the multiply-adds per output sample
for a direct or polyphase form (FFT convolution grows as N log N per block of N, i.e. log N per sample; topic 03 and
topic 10). For full-band white content the rms reconstruction error falls only 3 dB per doubling
(`million-tap-class.md` §4): a factor of 2 in cost for 3 dB, against content that lives in the last few Hz below
Nyquist.

## 7. Limits, and what was corrected

- The theorem is asymptotic in N and D. Below D ≈ 4 (70 dB) use a design, not the formula. The transition must be
  *isolated*, i.e. many bins from 0 and from f_s/2; see the next point.
- **Corrected (2026-12-21).** This file used to say that A rises "about 0.3 dB per doubling of N" at fixed D and
  that the law is therefore 2–4 dB conservative at a million taps. That is wrong: §2 proves the limit and §3 shows designs
  sitting at it. The claim came from extrapolating the finite-N drift between N = 401 and 1601 and from reading Filip's
  106k-tap design (≈ 201 dB at D = 13, where the limit is 198.5) as confirmation. That design's passband is only
  [0, π/8192]: its cutoff is 13 bins from 0 Hz, so its edge is not isolated, and a filter with almost no passband to
  hold flat does better. With edges at 6.5 and 19.5 bins from 0 Hz the quadruple-precision
  Remez gives 200.84, 200.94 and 200.99 dB at N = 801, 1601 and 3201, D = 13 (`scripts/out/remez_narrow.out`): Filip's value
  is reproduced at a fraction of his length, and it has converged in N.
- harris' rule is quoted in its widely cited form (confirmed in a DSP Stack Exchange answer), not from the book
  ([still to read](../still-to-read.md)).
- The 48k-family figures assume constant-time scaling (bin = f_in/65,536).
