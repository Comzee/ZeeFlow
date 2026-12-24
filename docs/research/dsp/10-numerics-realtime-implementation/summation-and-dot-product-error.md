# Rounding error of a long FIR dot product: naive, lane-blocked, pairwise, compensated, extended

**Summary.** A direct-form FIR output is one dot product of N taps with N samples. In binary64 the error of the naive
loop grows as √N (not N) for music-like data and is −274 dBFS rms at N = 2^20, about 94 dB below the worst-case bound; with
constant (DC) data the errors stop being independent and it is −256 dBFS. Summing the taps **from the tails inwards**
(smallest first) costs nothing and gives −325 dBFS at every N, as good as Kahan or Dot2, because the error of
recursive summation is set by the size of the running sums. In binary32 the naive loop is −105 dBFS at 2^20 taps,
i.e. worse than 24-bit output, and no accumulation trick gets binary32 inputs below about −150 dBFS, the error of
merely storing taps and data in binary32. Compensated kernels cost about 2x the plain SIMD kernel.

## Contents
1. What the engineering notes already has
2. Model, notation, the classical bounds
3. Why the partial sums decide everything: the first-order error formula applied to a sinc
4. The measured table (computed here)
5. binary32: the arithmetic floor and the representation floor
6. Compensated and extended-precision dot products: algorithms, guarantees, costs
7. What the numbers mean in dB below full scale
8. Limits of these results

---

## 1. What the engineering notes already has

PAPER Part A2 §4 Table 4.2 [paper-A2] measures direct (numpy `dot`, SIMD-blocked) against FFT convolution up to
131,072 taps against an 80-bit reference (direct f64 −278 dB rms at 131k; FFT −308 dB) and concludes that FFT
convolution is the more accurate. Part D [paper-D] covers what changes the bits (contraction into FMA, reduction order,
x87). dsp-02 notes that "double accumulation of a 65,536-tap branch is −290 dBFS even naively" [dsp02]. This document
extends those to 2^20 taps, separates the summation methods, explains the numbers, and corrects one inference: FFT
convolution beats the *naive or lane-blocked* direct sum, but not a pairwise or outside-in one (§4, and
`fft-and-convolution-error.md` §4).

## 2. Model, notation, the classical bounds

Standard model (a): for each operation, `fl(a op b) = (a op b)(1 + δ)`, `|δ| ≤ u`, with unit roundoff `u = 2^-53 ≈
1.11·10^-16` (binary64), `2^-24 ≈ 5.96·10^-8` (binary32), `2^-64 ≈ 5.4·10^-20` (x87 80-bit), `2^-113 ≈ 9.6·10^-35`
(binary128). Write `γ_n = n u/(1 − n u)`. For the dot product `y = Σ_{i=1}^{N} h_i x_i` with products `p_i = h_i x_i`:

| Method | Bound on `|ŷ − y|` | Source |
|---|---|---|
| recursive (index order) | `γ_N Σ|p_i|` (attainable in principle) | (a) [plonka2004, Lemma 1; bhm2020 eq. 2.2] |
| blocked, block b (what L SIMD lanes do, b = N/L) | `(b + N/b − 2) u Σ|p_i| + O(u²)`, minimum `2√N u` at b = √N | (a) [bhm2020 eq. 2.4] |
| pairwise (tree) | `(⌈log2 N⌉ + 1) u Σ|p_i|` | (a) [plonka2004, Lemma 1; bhm2020 eq. 2.5] |
| Kahan compensated (on the products) | `(2u + O(N u²)) Σ|p_i|` plus the product roundings | (a) [bhm2020 eq. 2.7; kahan1965 via oro2005] |
| Neumaier | `u|y| + (0.75N² + N) u² Σ|p_i|` | (a) [oro2005 eq. 1.3] |
| Dot2 (Ogita-Rump-Oishi) | `u|y| + γ_N² Σ|p_i|`: "as if computed in doubled working precision and rounded" | (a) [oro2005 Prop. 5.5] |
| probabilistic (any order, independent δ) | `λ√N u Σ|p_i| + O(u²)` with probability ≥ `1 − N·2exp(−λ²(1−u)²/2)` | (a) [higham-mary2019 Thm 3.1] |

For an audio FIR, `Σ|p_i| ≤ max|x| Σ|h_i|`. For one polyphase branch of a sinc interpolator `Σ|h_i|` grows only
logarithmically, ≈ (2/π) ln N + c: 4.3 at N = 2^10, 8.7 at 2^20 for the half-sample phase used here (computed
here, `scripts/dot_error.out` headers). So the worst-case recursive bound at N = 2^20, full-scale data, is
`2^20 · 1.11·10^-16 · 8.7 ≈ 1.0·10^-9`, i.e. −180 dBFS. That bound is real but almost never approached: §3.

## 3. Why the partial sums decide everything

To first order the recursive sum `s_k = s_{k−1} + p_k` commits error `δ_k s_k` at step k, and the errors are not
amplified afterwards, so (a, standard; e.g. the derivation behind [bhm2020 eq. 2.2]):

```
ŷ − y ≈ Σ_{k=2}^{N} δ_k s_k  +  Σ_{k=1}^{N} η_k p_k          (δ: additions, η: multiplications)
```

If the δ_k behave as independent zero-mean variables with variance σ² ≈ u²/3 (the model of Weinstein [weinstein1969,
I-C-2] and Higham-Mary [higham-mary2019, Model 2.1]), the rms error is

```
rms(ŷ − y) ≈ (u/√3) · sqrt( Σ_k s_k² )                        (*)
```

(e). The product term is negligible (`Σ p_k² ≤ max p · Σ|p|`). So the error is set by **how large the running sum is
while it runs**, not by N as such:

- **Index order, centred sinc.** The taps before the centre are the small leading tail, so `s_k ≈ 0` for k < N/2;
  after the main lobe `s_k ≈ y`. Then `Σ s_k² ≈ (N/2) y²` and `rms ≈ (u/√3)·√(N/2)·rms(y)`. At N = 2^20 with white
  full-scale data (rms(y) ≈ 0.58) this predicts −271.4 dBFS; measured −273.6 (§4). At N = 2^10: predicted −301.5,
  measured −305.9. The √N law (3 dB per doubling of N) holds: measured 32 dB over 10 doublings.
- **Outside-in order** (alternate the two tails, the main lobe last). Every running sum is a tail sum until the last
  few hundred terms, so `Σ s_k²` is dominated by the final additions and the error is a few `u|y|` whatever N is:
  measured −322 to −329 dBFS for every N from 2^10 to 2^20. This is "sum the small terms first", a classical
  recommendation for positive data (Higham's book, §4.2, as commonly cited; not re-read here: unverified wording),
  applied to the fixed magnitude profile of a sinc. It costs nothing at run time: the taps are fixed, so the
  permutation is applied once to the tap table and to the index pattern of the data. (e)
- **L-lane blocked** (what a SIMD loop with L accumulators does). Each lane sums every L-th product, so each lane's
  running sum would be about y/L if y were shared evenly, which divides `Σ s_k²` by L² and the rms error by L
  (12 dB at 4 lanes, 18 dB at 8). Measured: 5.2 dB at 4 lanes and 8.1 dB at 8 (Table 1, 2^20), because the few large
  central taps fall into a few lanes, whose partial sums carry most of y (e).
- **Pairwise**: every partial sum is a sum over a short contiguous block; the tree has depth log2 N; measured −318 to
  −321 dBFS at every N.
- **Constant data (DC).** All partial sums move in step and the rounding errors are correlated: the probabilistic
  model fails, as Higham and Mary show for constant vectors [higham-mary2019 §4.2.2]. Measured in index order:
  −256 dBFS at 2^20, 17 dB worse than white data. Low-frequency content and DC offsets are ordinary in music, so the
  white-noise figure is not the worst case; the outside-in and pairwise orders are immune (−329 dBFS at DC).

## 4. The measured table (computed here)

`scripts/dot_error.c` (`dot_error.out`): one polyphase branch (the half-sample phase, largest `Σ|h|`) of a Kaiser
(β = 20) windowed-sinc ×16 interpolator, N taps per branch; four data kinds (24-bit-scale white noise in [−1, 1), a
0.999 full-scale 997 Hz sine, DC = 1.0, white noise at −120 dBFS); 64 outputs each; reference = exact products summed
in binary128 (`__float128`, error < −500 dB). Error in dB re full scale (1.0), rms over the 64 outputs (for DC all 64
are identical). Compiled with `-O2 -ffp-contract=off`, so `a*b+c` is never fused except where `fma()` is written.

**Table 1. rms error, dBFS, white full-scale data** (sine within ±4 dB of these; max over 64 outputs ≈ rms + 10 dB)

| method | N = 2^10 | 2^12 | 2^14 | 2^16 | 2^18 | 2^20 |
|---|---|---|---|---|---|---|
| f64 naive, index order | −305.9 | −299.1 | −292.2 | −289.7 | −280.4 | −273.6 |
| f64 naive with FMA | −305.7 | −299.3 | −292.2 | −289.8 | −280.4 | −273.6 |
| f64 4 lanes | −308.7 | −304.6 | −298.5 | −292.8 | −286.8 | −278.8 |
| f64 8 lanes | −312.5 | −306.6 | −301.7 | −294.6 | −290.8 | −281.7 |
| f64 pairwise | −320.7 | −319.7 | −321.2 | −318.2 | −319.1 | −318.0 |
| **f64 outside-in** | −324.4 | −325.2 | −324.5 | −324.2 | −322.5 | −324.6 |
| f64 Kahan | −325.0 | −326.6 | −327.2 | −326.7 | −327.3 | −327.8 |
| f64 Neumaier | −327.2 | −328.8 | −328.3 | −326.9 | −329.1 | −330.0 |
| f64 Dot2 (FMA) | −329.6 | −332.0 | −330.9 | −331.0 | −331.5 | −333.6 |
| x87 80-bit accumulator | −329.6 | −332.0 | −330.9 | −330.9 | −331.5 | −332.4 |
| f32 naive | −127.6 | −123.6 | −117.9 | −112.2 | −111.2 | −105.1 |
| f32 16 lanes | −142.2 | −135.8 | −129.7 | −121.9 | −120.9 | −112.5 |
| f32 pairwise | −144.1 | −144.7 | −145.6 | −145.2 | −142.8 | −141.9 |
| f32 Kahan | −148.5 | −150.3 | −152.7 | −148.5 | −150.2 | −147.7 |
| f32 data and taps, f64 accumulator | −154.9 | −154.0 | −157.3 | −152.4 | −152.3 | −152.6 |
| f32 data and taps, exact arithmetic | −154.9 | −154.0 | −157.3 | −152.4 | −152.3 | −152.6 |

**Table 2. Other data, N = 2^20, rms dBFS**

| method | DC = 1.0 | white at −120 dBFS |
|---|---|---|
| f64 naive | −256.4 | −395.4 |
| f64 8 lanes | −288.4 | −404.2 |
| f64 pairwise | −329.0 | −436.9 |
| f64 outside-in | −329.0 | −443.1 |
| f64 Dot2 | −329.0 | −450.7 |
| f32 naive | −91.2 | −223.2 |
| f32 data, f64 accumulator | −145.4 | −273.3 |

Readings (e):
- The **floor of every good f64 method is −325 to −333 dBFS**, set by the final rounding of y to binary64 (u/√3·rms(y)
  ≈ −329 dBFS). Dot2 and the x87 accumulator reach it exactly; they cannot do better because the result is stored in
  binary64.
- **FMA changes the bits but not the accuracy** of the naive loop (−273.6 either way): the product rounding it saves
  is not the dominant term (§3). Its consequence is reproducibility, not quality [paper-D §10].
- **Floating-point error is relative.** At −120 dBFS the error drops by ≈ 120 dB (−395 dBFS). Unlike fixed point,
  quiet music is computed as accurately, relative to itself, as loud music, as long as the quiet and loud material are
  not mixed in one sum (in FFT convolution they are: `fft-and-convolution-error.md` §5).

## 5. binary32: the arithmetic floor and the representation floor

Two different floors (e):
1. **Arithmetic.** The f32 naive loop at 2^20 taps is −105 dBFS (−91 at DC), 33-47 dB *above* a 24-bit LSB (−138.5
   dBFS). Lanes help a little (−112), pairwise a lot (−142), Kahan reaches the second floor.
2. **Representation.** Rounding taps and data to binary32 already moves y by −152 dBFS rms (white) and −145 at DC
   ("exact arithmetic" row), whatever the accumulation. A binary32 FIR cannot be better than about −150 dBFS, whatever
   the algorithm; this agrees with dsp-02's "float32 coefficients cap a design near −157 dB" [dsp02 §1] and with
   `scripts/coef_quant.out` (binary32 taps: stopband rms −167 dB, max −157 dB at 2^20 taps).

So binary32 data with a binary64 accumulator (the common "mixed" design: half the memory traffic, f64 accumulate) is
exactly as good as binary32 storage allows (−152 dBFS) and no better. Against the floors that matter (§7) that is
10 dB below a flat 24-bit TPDF floor over the full band, but 40-50 dB above a noise-shaped in-band floor at 705.6k.

## 6. Compensated and extended-precision dot products

Error-free transformations [oro2005 §3] (a):
```
TwoSum(a,b):      x = fl(a+b); z = fl(x−a); y = fl((a−(x−z)) + (b−z))      a+b = x+y exactly, 6 flops
FastTwoSum(a,b):  x = fl(a+b); y = fl((a−x)+b)                              exact if |a| ≥ |b|, 3 flops
TwoProductFMA:    x = fl(a·b); y = fma(a,b,−x)                              a·b = x+y exactly, 2 flops
Dot2:  [p,s] = TwoProduct(x1,y1); for i ≥ 2: [h,r] = TwoProduct(xi,yi); [p,q] = TwoSum(p,h); s = fl(s+(q+r));
       result = fl(p+s)            (25N flops without FMA, 6N−3 with FMA and ADD3)
```
- **Kahan** (1965) compensates the additions only; its bound has a `N u²` term that is irrelevant at audio N in f64
  (`N u² Σ|p| ≈ 10^-26`). Neumaier (1974) also handles a summand larger than the running sum. Both need
  value-safe compilation: `-ffast-math` deletes the compensation algebraically (the classic failure; PAPER Part D
  bans fast-math for other reasons [paper-D]).
- **Dot2/DotK** give a result "as if computed in K-fold precision and rounded" [oro2005 Prop. 5.5, 5.11];
  ReproBLAS's indexed sums give results independent of summation order (bit-reproducible across thread counts and
  SIMD widths) at 7 additions per element, 3.3-4.2x slower than MKL `ddot` [ahrens2015, abstract and §6]. Order
  independence is the property a multithreaded or GPU convolver would need for bit-exactness (`exact-and-extended-arithmetic.md` §5).
- **Double-double** (a pair of binary64, ≥ 106 bits) [hida2008] and the x87 80-bit format give the same final result as
  Dot2 here because the output is rounded to binary64 anyway.

**Cost, measured here** (`scripts/bench_kernels.c`, one vCPU of the KVM guest on an i9-12900K, AVX2+FMA,
`bench_kernels.out`; GMAC/s, higher is better):

| kernel | N = 65,536 (in L2) | N = 1,048,576 (DRAM/L3) |
|---|---|---|
| f64 scalar, one accumulator (index order) | 2.4 | 2.1 |
| f64 AVX2 FMA, 4 x 4 lanes | 7.9-10.0 | 4.6 |
| f64 AVX2 Kahan, 2 x 4 lanes | 3.5 | 2.6-2.9 |
| f64 AVX2 Dot2, 2 x 4 lanes | 4.4 | 2.4-2.9 |
| f32 AVX2 FMA, 4 x 8 lanes | 24-26 | 8-11 |

(Ranges are two runs.) Compensation costs 1.8-2.8x in cache and 1.6-1.9x beyond it, where every kernel is limited
by memory bandwidth; the outside-in order costs nothing at all if the data index pattern is precomputed (it adds a gather
or a reversed second stream; not benchmarked here, f). For context: direct-form 2^20 taps at ×16 needs 65,536 MAC per
output, 46 GMAC/s per channel at 705.6 kHz, i.e. 5-10 cores per channel with the fastest f64 kernel above. That is
why the direct form is out of the question for million-tap filters (dsp-03 §2 [dsp03]), and why the accuracy of the
direct sum matters only for short filters, polyphase second stages and reference computations.

## 7. What the numbers mean in dB below full scale

The floors an upsampler's arithmetic is measured against (dsp-06 [dsp06]; e for the 32-bit row):

| floor | level |
|---|---|
| 24-bit LSB | −138.5 dBFS |
| flat TPDF at 24 bits, full band | −144.5 dBFS rms |
| flat TPDF at 24 bits, in 20 kHz at 705.6k | −157 dBFS (−154 re full-scale sine) |
| strongly shaped 24 bits, in band at 705.6k | −205 dBFS (−202 re full-scale sine) |
| hypothetical 32-bit output, flat TPDF full band | −192.7 dBFS |
| design floor of a double million-tap table | about −265 dB [dsp02] |

Against these: every f64 method in Table 1 is ≥ 50 dB below the deepest of them (noise-shaped 24-bit in band):
the naive loop at 2^20 by 69 dB, the DC case (−256) by 51. f32 accumulation is unusable for long filters (−105 dBFS);
f32 storage with careful accumulation (−142 to −152 dBFS) is at the flat 24-bit floor and 50 dB above a shaped one.

## 8. Limits of these results

- One machine, one compiler, one filter family. The √N law and the partial-sum formula (*) are general; the
  constants depend on the tap profile (a minimum-phase filter has its main lobe at the start, so index order *is*
  "large first", the worst order: reverse it).
- The probabilistic model can fail for structured data (constant data shown; also very long all-positive sums
  [higham-mary2019 §4.2.1]); the DC rows are the evidence that it matters by ~17 dB here.
- Values are per output sample; whether an error of −274 dBFS is "white" or correlated with the signal was not
  analysed (it is far below any floor, so it was not pursued).
