# Dither inside noise shapers, coloured dither, and dither for several channels

**Summary.** Wannamaker's thesis (1997, ch. 5) gives the exact conditions: inside *any* error-feedback shaper, iid
TPDF (or higher-order RPDF) dither makes the total error stationary, with mean, power and spectrum that do not depend on the input, and PSD = dither PSD × |NTF|²
plus the quantiser's white part; filtered ("coloured", high-pass) dither works only for special filter coefficients —
the common "difference of two RPDF" high-pass dither does *not* qualify inside a shaper, the difference of two TPDF
does. For several channels, independent generators per channel are the simple answer; sharing random numbers is
allowed only through (N, n)-optimal ±1 matrices (stereo "diamond dither").

Contents
1. Set-up and notation
2. Filtered dither without a shaper (Theorem 5.1, Corollary 5.1)
3. Dither inside a shaper (Theorem 5.3, Corollary 5.3) and the high-pass-dither trap
4. Special cases: FIR shapers with a delay, Craven's integer shapers, subtractive shapers
5. Multichannel dither: correlation, diamond dither, (N, n)-optimal matrices
6. Generators in practice: period, seeding, grid
7. What this means for our chain

---

## 1. Set-up
Non-subtractive (NSD) quantiser Q of step Δ, input x, dither ν, output y = Q(x + ν), total error ε = y − x. Filtered
dither: ν_n = Σ_i c_i η_{n−i} with η an iid random process. Error feedback: the quantiser input is
x_n + Σ_k h_k e_{n−k} + ν_n with e the quantiser's own error; the total error is then
ε = (1 − H) ∗ (quantiser error) [W97 §5.1-5.2]. Notation mRPDF: sum of m independent uniform variables of width Δ
(m = 2 is TPDF).

## 2. Filtered dither, no shaper [W97 Thm 5.1, Cor 5.1]
With η iid mRPDF, the total error is WSS and input-independent, PSD_ε = PSD_ν + Δ²/12 (white), if (sufficient
conditions):
1. for each lag l there is an i such that of c_i and c_{i+l} one is zero and the other a non-zero integer, and
2. either m ≥ 1 and at least two c_i are non-zero integers, or m ≥ 2 and at least one c_i is a non-zero integer.

Consequences (class a, read): high-pass TPDF ν_n = η_n − η_{n−1} with η 2RPDF (coefficients {1, −1}) satisfies it; so
does "shaped dither" with integer taps arranged so that condition 1 holds; a general real-coefficient dither filter
does *not* — its error PSD is then not guaranteed to be input-independent. Necessary (not sufficient): some
coefficient must be an integer [W97 Eq. 5.4 and text].

HQPlayer's "shaped" dither was measured by Archimago as "not as smooth as TPDF
with occasional spurious noise" [Archimago19].

## 3. Dither inside a shaper [W97 Thm 5.3, Cor 5.3]
Corollary 5.3: in an NSD system "with arbitrary noise-shaping error feedback and using filtered dither with η being
an iid mRPDF random process, the total error will be wide-sense stationary and independent of the system input …
if c_0 is a non-zero integer and m ≥ 2". The PSD is then (Eq. 5.28) |1 − H|²·(Δ²/12) + |G|²·PSD_η·(…) i.e. the
shaped quantisation noise plus the dither as filtered by the loop. "Independent of the system input" here refers to the wide-sense statistics (mean and
correlation function). Full statistical independence is impossible without subtracting the dither [W97 Thm 4.6; LV04 pp. 208-209].

Points that matter in practice:
- **Plain iid TPDF (c_0 = 1, m = 2) works with any feedback filter**, FIR or IIR, any order. This covers
  every design in `high-rate-shaper-design.md`. Checked numerically for third-order loops
  on the [engineering page on noise shaping](../../engineering/noise-shaping.md).
- **A dither of half the proper size breaks the rule.** By [LV04 p. 211] a TPDF of reduced width guarantees neither zero distortion nor constant noise: the
  noise switches on and off with the signal on the last LSBs and in digital silence.
- **The high-pass-dither trap**: high-pass dither from the difference of two *RPDF* samples (m = 1) "is not
  satisfied", shown by Wannamaker's simulation with a one-tap −0.5 feedback filter where the error spectrum changes
  with the static input (x = 0 vs 0.5 LSB) [W97 Fig. 5.7 and text]. The difference of two *TPDF* samples ("4RPDF
  high-pass", η 2RPDF, filter {1, −1}) does satisfy Theorem 5.3 [W97 §5.3]. Reproduced here
  (`scripts/hpdither_check.out`, one-tap feedback ±0.5, 2^18 samples, static inputs 0 / 0.25 / 0.5 LSB): total-error
  variance with HP-RPDF 0.411 / 0.396 / 0.378 (f = −0.5) and 0.214 / 0.234 / 0.253 (f = +0.5), i.e. 0.4-0.7 dB of noise
  modulation and spectral-shape changes up to 1.15 dB; with iid TPDF 0.312 / 0.312 / 0.312 and with HP-TPDF
  0.689 / 0.688 / 0.686 (shape changes ≤ 0.25 dB, the estimator's scatter). The [engineering page on noise shaping](../../engineering/noise-shaping.md) quotes Wannamaker that the deviations
  "decrease in size with increasing gain and complexity of the noise-shaping filter" [W97 p. 119], and that page's own
  check in N = 3 shapers (per-bin scatter ±1.0-1.6 dB) could not resolve an effect of this size; the rule stands: build
  HP dither from TPDF, or use iid TPDF.
- Why use high-pass dither at all? With a shaper it puts the dither power where the NTF is already large; the in-band
  gain is small at high rates (the in-band part of a shaped TPDF is set by |NTF|² anyway) and it costs total power. At
  1x it was a way to save ~3 dB in band before shapers were routine. For our chain it has no use (class f).
- **Subtractive dither** (SD) inside a shaper (Theorem 5.4) needs only one RPDF value per sample (m ≥ 1) and gives a
  lower total error, but requires the receiver to know and subtract the dither: not available for a DAC fed over
  USB/I2S (class f; the [engineering page on dither](../../engineering/dither.md)).

## 4. Special cases [W97 §5.3]
- An FIR feedback filter whose first l coefficients are zero, with an FIR dither filter of length ≤ l: the current
  dither sample is independent of what is fed back, so Theorem 5.1's conditions suffice.
- **Craven's integer shapers**: if every coefficient of H is an integer, the shaper's output is *identical* to a plain
  quantiser with dither filtered by 1 − H (no feedback); provided 1 − H is minimum phase, every dither meeting
  Theorem 5.1 gives the expected, input-independent spectrum [W97, citing Gerzon, Craven, Stuart, Wilson 1993].
  Binomial (1 − z⁻¹)^N shapers are of this class; loops with non-integer gains are not, but they don't need it
  if they use iid TPDF.

## 5. Multichannel dither [W97 §5.4]
- With independent generators per channel the channels' total errors are uncorrelated and the noise image is diffuse
  (no phantom centre). Sharing random numbers between channels saves generator work but correlates the errors, which
  "may affect the spatial image of the noise" [W97 §5.4].
- **Diamond dither** (Gerzon et al.): two channels from two new RPDF numbers per sample, ν₁ = η₁ + η₂,
  ν₂ = η₁ − η₂: each is TPDF, the two are uncorrelated (E[ν₁ν₂] = (Δ²/12)(1·1 + 1·(−1)) = 0, Eq. 5.44), but not
  independent; their joint pdf is supported on a diamond.
- **(N, n)-optimal matrices** generalise it: N channels of nRPDF dither from N iid RPDF numbers per sample via a matrix
  A with entries in {0, ±1}, exactly n non-zeros per row, rows mutually orthogonal. For n ≥ 2 orthogonality also gives
  input-independent interchannel error correlation (Theorem 4.9's conditions). Examples given: (2,2), (4,3), (6,5);
  rules to build more (permute, negate, direct sums) [W97 §5.4].
- Correlation between channels with a shaper: the errors are uncorrelated if the dithers are, since the shapers are
  linear in the (WSS) error (class e, from Cor 5.3 applied per channel).

Practical value today (class f): generators cost ~1 ns per value; independent TPDF per channel is the right default.
Diamond/optimal matrices are of interest only in a DSP-starved device.

## 6. Generators in practice
- Requirements from the theory: iid uniform draws (any correlation between successive values breaks "iid"); a period
  far beyond a play (705.6k × 2 ch × 2 draws ≈ 2.8·10⁶ s⁻¹ → a 2^32 generator wraps in 25 min); a fine output grid
  (the residual first-moment error of a TPDF on a grid g is ≤ g/2 LSB: `quantisation-and-dither-theory.md` §5).
- What a short period does (class e): a dither that repeats every P samples is a fixed sequence added to the signal; the
  moment theorems hold per sample over the ensemble, so a repeating sequence makes the error's statistics periodic
  rather than random. For music (not periodic in P) the effect is invisible; for a test tone commensurate with P it
  can produce discrete lines at multiples of fs/P. A 2^32 generator at 705.6k stereo repeats every 25 min: it matters
  only for long, steady test signals (the [engineering page on random numbers](../../engineering/random-numbers-for-dither.md)).
- Good current choices (class a/f): xoshiro256++ / xoroshiro128++ [BV21], PCG64 [PCG14], or a KISS-type combined
  generator (Marsaglia; period ≈ 2^124). Avoid: plain LCGs (low bits correlated), 32-bit generators on high-rate
  multichannel (period), `rand()`, Mersenne Twister's linear-artefact failures are harmless for dither but its state is
  large [Vigna19].
- **Seeding**: each channel's stream must be independent of the others. Seeds that differ by one fed into the same
  generator are the classic mistake: the first ~100 values of adjacent-seed channels can be correlated at a given
  index, though uncorrelated as time averages. Use a seed-expansion function (SplitMix64) or one
  generator with jump-ahead per channel.
- **Reproducibility**: a fixed seed per play makes captures bit-repeatable (useful for regression tests); a time seed
  does not.

## 7. What this means for our chain (class f)
1. Inside every shaper: iid TPDF, one fresh pair of uniforms per sample per channel. No high-pass RPDF dither; no
   coloured dither unless its taps meet Corollary 5.1/5.3.
2. One independent generator stream per channel (jump-ahead or SplitMix64-expanded seeds), period ≥ 2^64, 53-bit or
   finer grid.
3. Keep a fixed-seed mode for bit-exact regression captures.
