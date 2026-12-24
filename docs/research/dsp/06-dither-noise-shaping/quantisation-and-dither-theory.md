# Quantisation and dither: the exact theory

**Summary.** Rounding is a deterministic function of its input; the "additive white noise of variance Δ²/12" model is a
theorem only under conditions on the input's characteristic function (Widrow's QT I/II, Sripad-Snyder), which no
bounded audio signal meets exactly. Non-subtractive dither cannot make the error independent of the signal, but it can
make chosen *moments* of it independent (Wannamaker's Theorems 4.7-4.11): 2 LSB p-p TPDF is the unique minimum-power
dither that fixes the mean and the variance. Everything below is derived from one Fourier series and checked by an
exact (not Monte Carlo) computation, including Gaussian and other dithers and the effect of a dither that
lives on a finite grid.

Contents
1. Set-up and notation
2. Undithered quantisation: Widrow's quantizing theorems and Sripad-Snyder
3. Subtractive dither: Schuchman's condition
4. Non-subtractive dither: the moment theorems, derived
5. The numbers: every common dither, computed exactly
6. Time structure: whiteness, and why "iid" matters
7. Digital (discrete) dither
8. What the theory does *not* say (limits and common errors, one of them in the engineering notes)
9. History: who showed what
10. Open points

Read first: the [engineering page on dither](../../engineering/dither.md) (the summary table and the 24-bit floors). This file is the full theory behind it
and corrects one inference there (§8.2).

---

## 1. Set-up and notation

- Quantiser step Δ (one LSB of the target word). Work in LSB units, Δ = 1, unless stated.
- Rounding quantiser `Q(v) = Δ·round(v/Δ)` (mid-tread). Rounding error `r(v) = Q(v) − v`, a sawtooth of period Δ with
  values in [−Δ/2, Δ/2).
- Input x (a sample of the signal), dither d (random, independent of x), characteristic function (cf) of the dither
  `G_d(u) = E[exp(j2πud)]` (u in cycles per LSB; the cf of a pdf p is its Fourier transform).
- Three systems [LWV92 §2; W97 Ch. 3]:
  - **undithered (UD):** `ε = Q(x) − x`;
  - **subtractively dithered (SD):** `ε = Q(x + d) − d − x` (the same d is removed after the quantiser);
  - **non-subtractively dithered (NSD):** `ε = Q(x + d) − x` (the dither stays in the output). This is the only one
    open to a player: the DAC receives plain PCM.
- "Total error" ε is what corrupts the output: in NSD it is `d + r(x + d)`.

The whole theory follows from the Fourier series of the sawtooth (established; any table of series):

```
r(v) = Σ_{k≠0} (−1)^k / (j2πk) · e^{j2πkv}                       (period 1, mean 0, power 1/12)
r(v)² = 1/12 + Σ_{k≠0} (−1)^k / (2π²k²) · e^{j2πkv}
```

## 2. Undithered quantisation

**Widrow's Quantizing Theorem I (QT I)** [Widrow96 §IV; W97 Thm 4.3]: if the input's cf vanishes for |u| > 1/(2Δ)
(in Widrow's radian units, `Φ_x(u) = 0 for |u| > π/q`), the input pdf can be recovered from the output pdf.
Quantisation is *area sampling of the pdf*; QT I is its sampling theorem.

**QT II** [Widrow96 §IV]: if `Φ_x(u) = 0 for |u| > 2π/q − ε`, the moments of x can be recovered from those of the
output (Sheppard's corrections are then exact: `E[x²] = E[x'²] − q²/12`, `E[x⁴] = E[x'⁴] − (q²/2)E[x'²] + 7q⁴/240`),
and the quantisation noise behaves for all moment calculations like an independent uniform noise of variance q²/12
("pseudo quantization noise", PQN) [Widrow96 §IX].

**The weaker, exact conditions.** QT I/II are sufficient, not necessary. The necessary and sufficient condition for
the error of a UD quantiser to be *uniformly distributed* is that the input cf vanishes at the non-zero multiples of
1/Δ: `Φ_x(k/Δ) = 0, k ≠ 0` [W97 Thm 4.1]. Sripad and Snyder (1977) gave the condition for the errors to be uniform
*and white*: the joint cf of two input samples vanishes at all `(k₁/Δ, k₂/Δ) ≠ (0, 0)` [Widrow96 eq. (17), quoting
Sripad-Snyder with a typo in the original corrected]. Widrow and Kollár later number these as QT III/QT IV (conditions
on zeros of the cf and its derivatives) [WK08 §19.4, read via the free chapter].

**Why it never holds for audio.** A cf with compact support belongs to a pdf with unbounded support (a function and its
Fourier transform cannot both be compactly supported) [W97 p. 49; Widrow96]. A real signal is bounded by full scale, so
QT I/II hold only approximately; Widrow notes Gaussian inputs with σ ≳ Δ come close (residual error of Sheppard's
second-moment correction ~1e-8 q² at σ = q) [Widrow96 §VI]. Worse, the classical model fails *exactly where it
matters*: on low-level, simple, slowly varying signals (a fade-out, a reverb tail, a sine of a few LSB), where the error
is a deterministic periodic function of the signal and appears as harmonic distortion and noise modulation [LWV92 §3;
W97 §4.2.4].

## 3. Subtractive dither

**Schuchman's condition** [W97 Thm 4.4; Schuchman 1964]: in an SD system the total error is statistically independent of
the input, for *every* input distribution, iff `G_d(k/Δ) = 0` for all k ≠ 0; and then it is uniform on [−Δ/2, Δ/2).
RPDF dither of exactly 1 LSB p-p (cf `sinc(u)`, zeros at all non-zero integers) is the minimal example. Successive errors
are also independent if the dither is iid [W97 Thm 4.5]. So SD achieves the ideal PQN model *exactly*, with error power
Δ²/12, the lowest possible.

SD needs the receiver to regenerate and subtract the same dither. Craven and Gerzon proposed doing so compatibly for
16-bit media (the dither sequence keyed by data hidden in the signal) [CG92, cited via W97 refs; not read: [still to read](../still-to-read.md)].
**For a player feeding a DAC it is impossible**: nothing downstream knows the dither. SD is out for our chain; it remains
the reference against which NSD's cost (+3 dB to +4.8 dB of noise) is measured.

## 4. Non-subtractive dither: the moment theorems, derived

### 4.1 What NSD cannot do
NSD cannot make ε independent of x, nor uniformly distributed, for arbitrary inputs [W97 Thm 4.6; LWV92 §5.4]. The
reason is visible in Kollár's example: d and r(x+d) can each be independent of x while their sum is not [WK08 Ex. 19.2].

### 4.2 Conditional moments (my derivation from §1; the results are W97 Thm 4.7-4.8)
With `ε = d + r(x + d)` and d independent of x:

```
E[ε | x]  = μ_d + Σ_{k≠0} (−1)^k/(j2πk) · G_d(k) · e^{j2πkx}                                          (4.1)
```

For the second moment use `E[d·e^{j2πkd}] = G_d'(k)/(j2π)` and the series for r²:

```
E[ε² | x] = E[d²] + 2E[d·r(x+d)] + E[r(x+d)²]
          = E[d²] + 1/12 + Σ_{k≠0} (−1)^k e^{j2πkx} · ( G_d(k)/(2π²k²) − G_d'(k)/(2π²k) )             (4.2)
```

So the mean error is independent of x iff `G_d(k) = 0` for all k ≠ 0, and the mean-square error is then independent of
x iff in addition `G_d'(k) = 0`. The general statement is Wannamaker's [W97 Thm 4.8]:

> **E[ε^m | x] is independent of x for m = 1 … M iff `G_d^{(i)}(k/Δ) = 0` for all k ≠ 0 and i = 0 … M−1.**

(The m-th moment involves derivatives of G_d up to order m−1 at the non-zero integers.) Consequences:

| Condition on the dither cf at u = ±1, ±2, … | What becomes input-independent |
|---|---|
| G_d = 0 | the mean error: no distortion (the transfer curve is linear on average) |
| G_d = 0 and G_d' = 0 | also the error power: no noise modulation |
| G_d, G_d', G_d'' = 0 | also the third moment (skew) |

**nRPDF** (sum of n independent 1-LSB uniforms) has cf `sinc(u)^n`, an n-fold zero at each non-zero integer, so it fixes
the first n moments and has total error power `(n+1)Δ²/12` [W97 Thm 4.10]. **TPDF = 2RPDF**, total power Δ²/4
(+4.77 dB over Δ²/12). **Uniqueness:** among zero-mean NSD dithers that fix the first two moments, 2RPDF has the least
error power, and it is the unique one [W97 Thm 4.11]. Wannamaker also notes (via the generalised sampling theorem) that a dither whose pdf is confined to |d| ≤ nΔ/2 and fixes n
moments is unique and is nRPDF [W97 after Thm 4.11].
**The width is not a free parameter** [LV04 p. 211]: only TPDF of exactly 2 LSB p-p has both properties. Any narrower triangle gives neither zero distortion nor
constant noise. RPDF of 1 LSB removes the distortion but not the noise modulation; RPDF whose width is not a whole number of LSBs removes neither.

**Gaussian dither** has cf `exp(−2π²σ²u²)`, never zero: it fixes no moment exactly. From (4.1) the mean error is a
periodic function of x with first-harmonic amplitude `exp(−2π²σ²)/π` LSB [derived here; matches LWV92 §3.3 and the
computation below].

### 4.3 What "moment independence" buys for audio
- Fixed first moment = the dithered transfer curve `x → E[Q(x+d)]` is exactly the identity: no harmonic or
  intermodulation distortion from the quantiser at any level, including signals far below 1 LSB ("resolution below the
  LSB" [Vanderkooy-Lipshitz 1984, cited via W97]).
- Fixed second moment = the error power does not vary with the signal: no "noise modulation" (a hiss that breathes with
  the music).
- Wannamaker et al.'s informal listening at 8 bits: undithered → audible distortion and noise modulation; NSD RPDF → no
  distortion but audible level-dependent noise; NSD TPDF → no instance where the error could be told from steady white
  noise unrelated to the input [W97 §7.2; LWV92 §6]. **These tests were informal and the authors say formal tests are
  still needed** [W97 §7.2]. Higher moments (skew, kurtosis) varying with the signal are "believed to be inaudible";
  that belief rests on those tests (class c/d evidence, not a measured threshold). Pointer: psychoacoustic evidence on
  noise modulation belongs to `../05-psychoacoustics-audibility/`.

## 5. The numbers: every common dither, computed exactly

Computed here (`scripts/dither_moments_exact.py`, `.out`): exact conditional moments by summing the dither's
probability over each rounding cell (no Monte Carlo), x swept over one LSB at 4000 points. P = conditional variance
(noise power); "m1rms" = rms over x of the mean error, which for a busy signal that covers x mod 1 uniformly is the
power that becomes distortion; last column: that distortion power at 24 bits in dBFS re a full-scale sine.

| Dither | max \|E[ε\|x]\| LSB | P min … max (LSB²) | noise modulation dB | mean P / (Δ²/12) | distortion at 24 bit, dBFS |
|---|---|---|---|---|---|
| none (rounding) | 0.500 | 0 … 0 (deterministic) | n/a | 0 | −146.3 |
| RPDF 1 LSB p-p | 0 | 0.0001 … 0.25 | 33 | 2.0 | none |
| RPDF 2 LSB p-p | 0 | 0.25 … 0.50 | 3.0 | 5.0 | none |
| **TPDF 2 LSB p-p** | **0** | **0.25 … 0.25** | **0.00** | **3.0** | **none** |
| TPDF 1 LSB p-p (two 0.5-LSB uniforms) | 0.125 | 0 … 0.25 | 69 | 1.4 | −156.3 |
| 3RPDF | 0 | 0.333 … 0.333 | 0.00 | 4.0 | none |
| Gaussian σ = 0.25 | 0.093 | 0.046 … 0.250 | 7.4 | 1.70 | −159.1 |
| Gaussian σ = 1/3 | 0.036 | 0.134 … 0.255 | 2.8 | 2.33 | −167.5 |
| Gaussian σ = 0.5 | 0.0023 | 0.325 … 0.341 | 0.21 | 4.0 | −191.3 |
| Gaussian σ = 0.6 | 0.00026 | 0.442 … 0.445 | 0.02 | 5.3 | −210.1 |
| TPDF 2 LSB on a 2^−4 LSB grid | 0.031 | 0.249 … 0.249 | 0.00 | 2.99 | −170.3 |
| TPDF 2 LSB on a 2^−8 LSB grid | 0.0020 | 0.250 … 0.250 | 0.00 | 3.00 | −194.4 |

Readings:
- **TPDF is exact and costs 4.77 dB** over Δ²/12. A Gaussian needs σ ≈ 0.6 LSB (5.3 × Δ²/12, +7.3 dB) to get its noise
  modulation down to 0.02 dB, and still leaves a −210 dBFS (24-bit) distortion residual. Gaussian is strictly worse
  in noise for the same linearity [agrees with LWV92 §3.3, the [engineering page on dither](../../engineering/dither.md)]. For σ = 0.5, [LV04 p. 210] gives "about 1.25 dB" more noise than TPDF; the table's 4.0 against 3.0 is that figure.
- **A smaller Gaussian trades linearity for noise.** σ = Δ/3 costs only 2.3 × Δ²/12 (+3.7 dB, 1.1 dB less than TPDF)
  but leaves a mean-error residual of 0.036 LSB peak (−29 dB re 1 LSB) and 2.8 dB of noise modulation. At 24 bits that
  residual is −168 dBFS, far below any DAC; at 16 bits it is −120 dBFS, below the 16-bit noise floor (−94 dBFS
  full-band for TPDF) but not negligible for a purist claim of "distortion-free".
- **Half-size TPDF (1 LSB p-p) is not a proper dither**: its cf `sinc²(u/2)` vanishes only at even integers, so the odd
  harmonics of the error survive (0.125 LSB mean-error residual, 69 dB noise modulation). [LV04 p. 211] says the same in general terms: a TPDF of reduced width
  loses both properties.
- **Wider RPDF (2 LSB) fixes the mean but not the power** (3 dB modulation), at 5 × Δ²/12: dominated by TPDF.
- **Discrete dither.** A TPDF made of values on a grid of g LSB leaves a mean-error sawtooth of peak g/2 for inputs that
  are not on the grid (the table: 2^−4 → 0.031 = 2^−5). Derivation: the cf of a lattice dither is periodic with period
  1/g, so `G_d(k) = 1` at k = multiples of 1/g, and (4.1) leaves a sawtooth of period g [derived here; the
  representable-input version is Kollár's QTDD, WK08 App. J, and W97 Thm 6.2]. A 32-bit-resolution dither (g ≈ 2^−32
  LSB) leaves ≤ 1.2e−10 LSB: −328 dBFS at 24 bits, irrelevant.

## 6. Time structure: whiteness, and why "iid" matters

**Uncorrelated is not independent.** After TPDF the error is uncorrelated with the signal, and its mean, power and spectrum are constant, but it is still not statistically
independent of the signal [LV04 pp. 208-209, Fig. 7; W97 Thm 4.6]: its third moment, for one, varies (§8). Where these documents say "input-independent" of a dithered error,
they mean those first two moments and the spectrum.

Values of ε at different times are never independent under NSD, but their *joint second moments* can be made
input-independent: with iid dither satisfying the first-moment condition, `E[ε_n ε_m | x] = E[ε_n|x]E[ε_m|x]` for n ≠
m, so the total error is white [W97 Thm 4.9 and §4.4.4 item 2; LWV92 §5.4]. The conditions of Thm 4.9 are on the
*joint* cf of two dither values: they hold for iid dither; they can fail for dither generated so that successive values
are dependent (e.g. `d_n = r_n − r_{n−1}`, the "high-pass TPDF"; treated with noise shaping in
`dither-in-noise-shapers-and-multichannel.md`).

Practical meaning: the PSD of the total error is flat at the level `E[ε²] = Δ²/4` (TPDF), i.e. `(Δ²/4)·(2/fs)` per Hz
one-sided. The in-band fraction for a 20 kHz band is `2B/fs`: 0.907 at 44.1 kHz, 0.0567 at 705.6 kHz (−12.5 dB), which is
where the −153.9 dBFS in-band figure at 705.6k on the [engineering page on dither](../../engineering/dither.md) comes from.

## 7. Digital (discrete) dither and requantisation of digital data

When the input is itself digital with L more bits than the target, both input and dither are on grids.
- SD: Theorem 6.1 [W97]: the digital dither must satisfy the cf condition only at the 2^L − 1 non-trivial points; a
  dither finer than the input grid buys nothing [W97 §6.2].
- NSD: Theorem 6.2 [W97] and Kollár's QTDD [WK08 App. J]: the first M moments are fixed for every *representable*
  input if the derivatives of the dither cf vanish at `l = 1 … 2^L − 1`. Wannamaker, Lipshitz, Vanderkooy and Wright
  (2000) showed no digital dither removes the bias for *all* inputs, hence the restriction to representable values
  [WK08 App. J, quoting them].
- In a player the input to the final quantiser is a double (53-bit mantissa) after filtering and volume: effectively
  continuous. Then §5's grid result applies: residual bias ≤ g/2, so the dither's resolution only needs to be a few
  bits finer than the floor one cares about. 32 fractional bits are ample.

## 8. What the theory does not say (limits, and common errors)

8.1 **Moments, not distributions.** TPDF leaves the third and higher conditional moments signal-dependent (third
central moment varies by up to 0.048 LSB³ over x, computed here). 3RPDF fixes the third at +1.25 dB more noise. No one
has shown this matters; it is the basis of the "TPDF is enough" consensus (class d/f evidence, see §4.3).

8.2 **Noise added after the quantiser is not dither.** LWV92 footnote 13 says analogue noise can act as dither *for an
ADC*, where it is present before the quantiser. The [engineering page on dither](../../engineering/dither.md) extends this to the DAC: "the DAC's own analogue noise …
dithers the analogue output anyway". That is not correct as stated: noise added after a digital requantiser (in the DAC's
analogue stage) cannot change the deterministic error the requantiser already made; it can only *mask* it, i.e. bury the
distortion products under a larger noise. The practical conclusion there (24-bit truncation products near −140 dBFS
are below real DAC noise) still holds, as masking. The distinction matters for 16-bit or 20-bit outputs, where the
undithered products are larger. (Own reasoning, class f; follows directly from §1.)

8.3 **The theory assumes an ideal uniform quantiser.** A real DAC's levels are not uniform (R-2R weight errors, see
`word-length-and-the-dac.md`). Dither fixes the error of the *digital* requantiser; it does not linearise the DAC's own
code-dependent errors unless its amplitude spans many codes. Widrow and Kollár note that for nonlinear converters a
smooth (Gaussian) dither is preferable because its effect does not depend critically on σ/q [WK08 §19.6.5].

8.4 **Clipping breaks everything.** All results assume an unbounded quantiser; at full scale the error is no longer
bounded by the dither range (overload; `stability-overload-limit-cycles.md`).

**Two consequences for a chain, from Stuart and Craven's 2019 tutorial [SC19]**:
- *Every requantiser needs its own, independent dither.* Two quantisers in cascade with a gain change between them, the second undithered, give a
  slow ripple in the transfer curve ("washboard distortion") even when the first was dithered correctly. A small gain change does not
  make it smaller, only slower with level, and so more correlated with a decaying signal. In our chain that forbids an undithered integer step after the volume control.
- *Moments are averages over time.* With TPDF at 48 kHz the measured error power takes about 43 ms to settle to its expected value; with a noise shaper
  at 96 kHz about 1 ms, because the error left in the band is smaller and its bandwidth larger. The theorems do not promise anything for a single short event.
They also give a cheaper dither for dropping exactly one bit: 1.25 dB less noise than TPDF and still no noise modulation, with a small DC offset. This does not break the
minimum-power theorem of §4.2, which demands zero mean error for every input: here the mean error is a constant, not zero, and the input lies on a half-LSB grid. It has no use at the
end of a floating-point chain.

## 9. History (who showed what)

| Year | Who | What | Source used |
|---|---|---|---|
| 1897 | Sheppard | corrections for grouped moments | via Widrow96 |
| 1956-61 | Widrow | quantisation as pdf sampling; QT I, QT II; PQN model | Widrow96 |
| 1962 | Roberts | pseudo-random noise dither for picture coding | via W97 refs |
| 1964 | Schuchman | condition for SD error independence | via W97 Thm 4.4 |
| 1977 | Sripad, Snyder | necessary and sufficient condition for uniform and white UD error | via Widrow96 |
| 1979-84 | Wright; Stockham; Brinton (MSc, Utah) | early NSD moment results | via W97 refs, WK08 §19.5 |
| 1984-89 | Vanderkooy, Lipshitz | "resolution below the LSB", TPDF practice, digital and high-pass dither | via W97 refs |
| 1992 | Lipshitz, Wannamaker, Vanderkooy | the survey: SD/NSD/UD unified with cf's | LWV92 (read in full) |
| 1993 | Gray, Stockham | elementary Fourier proofs of SD/NSD properties | abstract only ([still to read](../still-to-read.md)) |
| 1997 | Wannamaker | the thesis: full theory incl. noise shaping, multichannel, digital dither | W97 (Ch. 2-7 read) |
| 2000 | Wannamaker, Lipshitz, Vanderkooy, Wright | "A theory of non-subtractive dither", IEEE TSP | via W97, WK08 |
| 2006-08 | Kollár; Widrow and Kollár | QTDD for digital dither; the book *Quantization Noise* | WK08 chapters (free from the author) |

## 10. Open points

- Formal listening tests of residual higher-moment dependence (TPDF vs 3RPDF) at realistic levels: none found. At 24
  bits the question is moot; at 16 bits it is the only open "dither audibility" question left.
- Whether the *measured* noise of a real DAC is Gaussian and large enough to mask undithered 20-bit truncation products
  of a specific DAC: a measurement, not a theorem (`open-questions-and-experiments.md`).
