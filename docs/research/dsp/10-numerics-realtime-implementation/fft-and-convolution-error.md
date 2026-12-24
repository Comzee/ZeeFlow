# Rounding error of FFTs and of FFT convolution, at million-tap sizes

**Summary.** With accurate twiddles, a binary64 FFT convolution's error is noise-like, relative to the energy of the whole
block, and grows only as √log K: measured here against an integer-exact (number-theoretic) reference, overlap-save
of a 2^20-tap ×16 interpolator in one 2^22-point block is −309.8 dBFS rms (−297 max), and the law
`rms ≈ 1.0 · u · √(log2 K) · rms(y)` holds from K = 2^10 to 2^22 to within about 15 %,
for every input class and both libraries tried (DC lower). Proven ceilings: −269 dBFS rms over a block, −204.5 dBFS for any one sample at 2^22. binary32 FFT convolution is
−136 dBFS. Storing only the filter spectrum in binary32 (a memory-saving shortcut) ruins a binary64 convolver:
−158 dBFS. Uniform partitioning adds error only through the frequency-domain accumulation over partitions, +7 dB at
1,024 partitions summed in sequence, nothing if summed pairwise. Twiddle generation is the one way to make an FFT
inaccurate (four to six orders of magnitude, measured by FFTW's benchmark), and every library worth using precomputes
them accurately.

## Contents
1. What the engineering notes already has
2. FFT error theory: worst case, statistical, twiddles
3. From FFT error to convolution error: the model
4. Measured at 2^10 to 2^22 against an exact reference (computed here)
5. Block-relative error: loud and quiet material in one block
6. Partitioned convolution: the accumulation over partitions (computed here)
7. Real-data FFTs, overlap-add against overlap-save, wrap-around
8. Scaling to 2^25 and beyond; what would change the picture
9. Limits

---

## 1. What the engineering notes already has

PAPER Part A2 §4 [paper-A2]: rms FFT error O(u√log N) with accurate twiddles (Schatzman), Table 4.2 (FFT vs direct to
131,072 taps against an 80-bit direct reference), the "quiet passage" experiment (block error set by the loudest
material), Ooura's twiddle table accurate to ≤ 1.01 ulp, FFTW determinism (FAQ 3.7-3.8). dsp-03 measured libDSP's
−97 dB wrap-around limit, which is an algorithmic error, not rounding [dsp03]. Not repeated here.

## 2. FFT error theory

**Worst case** (a). Gentleman and Sande (1966) bounded the radix-2 FFT error as O(u log2 N) relative, against
O(u N^{3/2}) for a direct DFT with recursive sums [weinstein1969 eq. III-41/42, quoting them; gentleman-sande1966
secondary]. Brenner's FOURT header quotes their mixed-radix form `rms relative error ≤ 3·2^-b Σ_j f_j^{3/2}` over the
prime factors f_j of N [brenner-fourt]. Modern constants: for radix-2 Cooley-Tukey with precomputed twiddles of error
`c_N u`, the normwise backward constant is `k_N = (√2 c_N + 4 + √2) log2 N` [potts2003 Thm 3.3]; for decimation in
frequency `(c_N + 2√2 + 1) log2 N` [potts2003 Thm 3.6].

**Statistical** (a). Weinstein (1969) modelled each rounding as an independent zero-mean error of variance σ_ε² and
derived for a radix-2 FFT of white input [weinstein1969 eq. III-31]
```
σ_E² / σ_X² = 2 σ_ε² ν,   ν = log2 N      (refined: 2σ_ε²[ν − 3/2 + (1/2)^{ν−1}],  III-39)
```
because the signal variance doubles at every stage while the number of noise sources feeding one output halves, so
each of the ν stages contributes equally. The rms relative error therefore grows as √ν = √log2 N, "to obtain a half-bit
increase ... we would have to double ν, or square N" [weinstein1969 III-34b]. Two experimental facts in his thesis
still matter: with round-half-up (biased) arithmetic the growth became ~ν², and truncation was worse still; only
unbiased rounding gives √ν. IEEE 754's round-to-nearest-even is unbiased, so the √ν law applies [weinstein1969 §III-D;
our measurement §4]. Schatzman (1996) confirmed O(u√log N) rms for modern codes and showed that the FFT, and FFT
convolution, are far *more* accurate than the corresponding direct sums with recursive summation [schatzman1996,
abstract; fftw-acc]. Weinstein also showed that a direct DFT computed with **tree (pairwise) summation** has the same
√ν statistics as the FFT [weinstein1969 §III-D-3]: the FFT's accuracy is that of a tree sum, which is why the pairwise
direct FIR in `summation-and-dot-product-error.md` §4 is as good as or better than FFT convolution.

**Twiddles** (a, b). The dominant practical error source is the twiddle table [fftw-acc comments; potts2003 §2;
schatzman1996]. Worst-case twiddle errors `c_N u` by generation method [potts2003 §2]:

| method | twiddle error constant c_N | resulting FFT constant |
|---|---|---|
| direct libm call per entry (Ooura, FFTW, MKL) | √2/2 | O(log N) |
| subvector scaling / Buneman bisection (O(log N) table) | O(log N) | O(log² N) |
| repeated multiplication ω^k = ω·ω^{k−1} | (5√2/2) k | O(N log N) |
| stabilised (Reinsch) or logarithmic recursion | O(k) | O(N log N) |
| three-term forward recursion | 2k² | O(N² log N) |

Measured consequences [fftw-acc, raw data]: relative L2 error at N = 2^18, double complex:
FFTW3 2.8e-16, MKL 2.8e-16, Ooura 2.6e-16, KISS FFT 5.0e-16, dfftpack 4.9e-16; codes with O(N) recurrences 1.6e-12 to
3.6e-12; one with angles by repeated addition 1.1e-11; an O(N²) recurrence 2.6e-10. FFTW3 on a Ryzen 7 (2017) goes from
1.2u at N = 32 to 2.7u at 2^18 in double and from 1.4u to 2.7u in single: `≈ 0.62 u √log2 N` for the transform alone.
FFTW combines two Θ(√N) tables with at most 2-3 complex multiplies per twiddle [johnson-frigo2008 §6]; pocketfft calls
trig functions 2√N times and gets the rest by angle addition "in a numerically accurate way" [paper-A2]. A 2026
arXiv note shows the error side of FMA-optimised butterflies: the 6-FMA radix-2 butterfly (Linzer-Feig) needs a
precomputed ratio cot θ that is singular at W^0; choosing per twiddle between cot and tan keeps the ratio ≤ 1 and
bounds the error growth [bergach2026, abstract]. For our engine the rule is simple (f): use a library with
precomputed direct-call or angle-addition tables; never a recurrence.

## 3. From FFT error to convolution error: the model

Overlap-save of one block: `y = IFFT_K(FFT_K(x) ⊙ H)` with `H` precomputed. Three error sources (e):
1. the forward FFT of x: relative error ≈ c u √log2 K in the energy norm of the block, white across bins;
2. the bin products (one complex multiply each, relative error ≤ √5 u or ≤ 2.31u depending on the analysis
   [plonka2004 Lemma 3]) and the stored `H`'s own rounding;
3. the inverse FFT: another c u √log2 K relative to the output block's energy.

The output error is white in time across the block (each output is a sum over all bins of independent errors) and its
rms is relative to the **rms of the whole block**, not to the local sample: `rms(e) ≈ C · u · √(log2 K) · rms_block(y)`,
C of order 1. This differs from direct-form error in two ways: it does not grow with the number of taps N except
through log K, and it does not follow the local level of the signal (§5).

## 4. Measured at 2^10 to 2^22 against an exact reference (computed here)

`scripts/fft_conv_error.py` (`fft_conv_error.out`). Taps: Kaiser(β = 20) windowed sinc for ×16, N = K/4, rounded to a
2^-30 grid; input: 24-bit white noise at full scale, zero-stuffed by 16; one overlap-save block, the K − N + 1 valid
outputs (2^15 sampled for K ≥ 2^16). Because input and taps are on dyadic grids, the exact convolution is an integer
/ 2^53; it was computed exactly by a three-prime NTT (998244353, 469762049, 167772161; product ≈ 2^86, above the
2^57.2 bound on |y|·2^53) and Chinese-remainder reconstruction in Python integers, then compared with scipy's
pocketfft (`rfft`/`irfft`). The NTT itself was checked bit-exact against a direct integer convolution at K = 256.

| K | N taps | f64 rms / max dBFS | f64 C = rms/(u·rms y·√log2K) | f32 rms / max dBFS | f32 C | f64 FFTs, H stored f32 |
|---|---|---|---|---|---|---|
| 2^10 | 256 | −316.1 / −307.1 | 0.84 | −141.5 / −132.0 | 0.84 | −157.9 |
| 2^12 | 1,024 | −313.8 / −301.6 | 0.94 | −139.2 / −126.2 | 0.95 | −159.5 |
| 2^14 | 4,096 | −312.5 / −299.1 | 0.97 | −138.1 / −125.9 | 0.94 | −158.3 |
| 2^16 | 16,384 | −311.7 / −299.1 | 1.01 | −137.6 / −124.7 | 0.96 | −158.5 |
| 2^18 | 65,536 | −310.9 / −297.5 | 1.04 | −136.9 / −124.5 | 0.98 | −158.3 |
| 2^20 | 262,144 | −310.4 / −297.5 | 1.05 | −136.4 / −123.9 | 0.98 | −158.3 |
| 2^22 | 1,048,576 | −309.8 / −297.2 | 1.07 | −135.8 / −122.9 | 1.00 | −158.3 |

rms(y) ≈ 0.58 (−4.8 dBFS). Readings (e):
- **The √log K law holds with C ≈ 0.84-1.07** in both precisions (C drifts up ~25 % over 12 doublings, consistent with
  Weinstein's refined `ν − 3/2` form). Per doubling of K the error rises by ≈ 0.5 dB at these sizes.
- **binary32 FFT convolution is −136 dBFS** at million-tap size, whatever the algorithm; the error of the binary32
  arithmetic itself ("f32 arith only" in the output file) is the whole of it.
- **Storing H in binary32 costs 150 dB**: the filter spectrum's relative error 2^-24 becomes an output error
  `≈ u_32/√3 · rms(y)` ≈ −158 dBFS (the C column of that row is 0.35 in u_32 units). Halving the spectrum's memory this way is
  not an option for a binary64 chain (f).
- **Direct against FFT at 2^20 taps** (with `summation-and-dot-product-error.md` Table 1): FFT −309.8 (per-branch
  N = 65,536 at ×16, i.e. the same filter) vs direct naive −289.7 at 65,536 taps per branch, 8-lane −294.6, pairwise
  −318.2, outside-in −324.2. FFT convolution is 20 dB better than the naive direct sum and 8-14 dB worse than a pairwise
  or outside-in one. All are 40-60 dB below the double design floor of the taps themselves (≈ −265 dB [dsp02]).

**The constant, from theory** (a, e). Kaneko and Liu (1970) derived the mean-square error of a radix-2 decimation-in-frequency
FFT for an *arbitrary* data sequence, with each rounding an independent error of variance u²/3: for m = log2 K
[kaneko-liu1970 eq. 18, 22]
```
m·u²/3  <  E‖δX‖² / ‖X‖²  <  m·u²            for any data sequence
E‖δX‖² / ‖X‖² = (2/3)(m − 1) u²               for white data
```
So no input can move the rms error of one FFT by more than √(3/2) (1.8 dB) above the white-noise value or √2 (3 dB) below it: in the
statistical model, "what if the music is not white" is answered for every signal at once. An overlap-save block with a
stored H has two transforms whose errors add in power, each relative to the block (for the forward one because the
error is white across bins and H passes 1/16 of it, as it passes 1/16 of the zero-stuffed input's images):
`rms(e) ≈ √(4/3)·√(m − 1)·u·rms(y)`, i.e. **C = 1.13 at m = 22** and 1.10 at m = 10 (e). Measured: 1.07 and 0.84. pocketfft's
radix-4/8 passes do fewer operations than the radix-2 model, which is why it sits just below. Calvetti (1992) analysed the
whole convolution in the same model: the variance grows as log2 n, and FFT convolution is "as accurate as the one computing
the convolution via cascade summations", i.e. as a pairwise direct sum [calvetti1992 §5]. Our numbers agree in kind (−310
against −318 dBFS at these sizes).

**The provable worst case** (a for the theorem, e for its evaluation; corrected in the examination). Percival (2003) proved for the
cyclic convolution of two length-2^n vectors by radix-2 FFTs
`‖ẑ − z‖∞ < ‖x‖₂ ‖y‖₂ ((1+ε)^{3n} (1+√5 ε)^{3n+1} (1+β)^{3n} − 1)`, ε = 2^-53, β the twiddle error, ε/√2 for correctly rounded
tables [percival2003 Thm 5.1]. (His proof that a complex product has error ≤ √5 ε had a slip; Brent, Percival and Zimmermann
repaired it and showed √5 is tight [bpz2007; brisebarre2020 §1].) To first order the bracket is
`(3n + √5(3n+1) + 3n/√2) ε` = **251ε, 262ε, 274ε at n = 21, 22, 23**. An earlier version of this document used 128 to 140ε, a
factor 2 too small, and so quoted bounds 6 dB too good. Evaluated with 200-bit arithmetic (`scripts/percival_bound.py`, which first
reproduces Percival's own benchmark: 0.348 < 1/2) for a full-scale input zero-stuffed by 16 (‖x‖₂ ≤ √(K/16)) and ‖h‖₂ = 4.000:

| K | largest error of any sample (dBFS) | rms error over the block (dBFS) | measured rms / max |
|---|---|---|---|
| 2^20 | −211.3 | −270.1 | −310.4 / −297.5 |
| 2^21 | −207.9 | −269.7 | |
| 2^22 | −204.5 | −269.3 | −309.8 / −297.2 |
| 2^23 | −201.1 | −268.9 | |
| 2^25 | −194.4 | −268.2 | |

The two columns answer different questions, and the difference matters:
- **Any single sample**: −204.5 dBFS at 2^22. That is 18 dB under a 32-bit LSB (−186.6 dBFS) but only *level with* the in-band floor of
  a strong 24-bit shaper (−205 dBFS re amplitude 1, `precision-budget.md` §1). The earlier text claimed 70 dB there; it was wrong.
- **Noise power in the block**: the rms column. Derivation (e): one radix-2 FFT has relative 2-norm error at most
  `c = n(1 + √5 + 1/√2) ε = 3.94 n ε` (the per-transform step of Percival's proof; Brisebarre et al. sharpen it to about
  2.7n + n − 5 ε with FMA [brisebarre2020 Thm 7-8, Tables 2-3]). With |H_k| ≤ Hmax = 16,
  `‖e‖₂ ≤ Hmax·c·‖x‖₂ + (c + (1+c)(√5+1)ε)·‖y‖₂`. All of the energy of x in the passband (worst case) makes the first term
  `4c·rms(y)` per sample, hence `rms(e) ≤ 5c·rms(y)`: −269 dBFS. **In-band noise cannot exceed total noise, so the
  convolver's in-band noise is provably 64 dB below the shaped floor.** The −204.5 figure is the case where all that error energy
  piles up in one sample (√K = 66 dB).

What the proof covers: complex radix-2 with accurate twiddles and one stored spectrum rounded from an accurate value. pocketfft and
FFTW use real-input, higher-radix and split-radix algorithms with fewer roundings; the constant for them has not been
derived, so for a *guarantee* of the product either run the radix-2 algorithm the theorem describes or use the exact
convolver (`exact-and-extended-arithmetic.md` §3). As an engineering margin the point is moot: every input tried is 52 to 101 dB inside the bound for that input (next table).

**Other inputs, and a second library** (b, `scripts/fft_error_inputs.py`, `.out`). The law was first measured with white noise and one tone in
pocketfft only. The same exact reference with seven more input classes and FFTW 3.3.10, at K = 2^18 (N = 65,536; K = 2^16 gives the
same picture); "C" is rms(e)/(u·√log2 K·rms(y)):

| input | rms error, pocketfft / FFTW (dBFS) | largest error | C | largest error against the bound for that input |
|---|---|---|---|---|
| white, full scale | −311.0 / −311.0 | −296.8 | 1.04 / 1.04 | −74 dB |
| pink | −318.9 / −318.8 | −305.1 | 1.04 / 1.05 | −74 |
| DC, full scale | −322.1 / −322.1 | −319.1 | 0.17 | −101 |
| 50 Hz square, full scale | −306.5 / −306.6 | −292.6 | 1.00 / 1.00 | −74 |
| 7 full-scale clicks in silence | −340.3 / −339.7 | −309.5 | 0.92 / 0.99 | −58 |
| −90 dBFS noise with one full-scale click | −349.5 / −350.1 | −317.2 | 0.91 / 0.85 | −57 |
| sign-matched (drives one output to its maximum) | −309.8 / −309.9 | −294.0 | 0.71 | −76 |

(At 2^16 the closest approach to the bound is −52 dB, for noise with a click.) No input class moves C above 1.05, as Kaneko and Liu's result says it
must not by much; the two libraries agree within 1.3 dB at 2^16 and 0.6 dB at 2^18; the in-band part is only 2-8 dB below the
total except for DC, because the error follows the lowpass H and is not white over the full output band. **So the √(2B/f_s) in-band factor
of `precision-budget.md` §3 (−12.5 dB) is optimistic by 4 to 10 dB for this convolver**; the budget has 100 dB to absorb it.

## 5. Block-relative error: loud and quiet material in one block

Because the FFT error is relative to the block's energy, a quiet passage inside a block that also holds loud
material is computed with the loud material's absolute error: PAPER measured −191.7 dB relative to a −120 dBFS
section's own rms (−323.7 dBFS absolute) [paper-A2]. In binary64 the absolute error stays near −310 dBFS, so the
consequence is philosophical (relative accuracy is not "floating") rather than audible. In binary32 it is not: a
−120 dBFS fade-out in the same 2^22 block as a 0 dBFS crescendo gets an error of ≈ −136 dBFS, only 16 dB below
itself (e, from the table). Million-tap blocks span 1.5-4.5 s at 705.6 kHz (dsp-03 [dsp03]), long enough to
contain both. This is a second, independent reason to keep the FFT path in binary64.

## 6. Partitioned convolution: the accumulation over partitions (computed here)

In uniformly partitioned overlap-save (UPOLS) the output spectrum is `Y_b = Σ_{p=0}^{P−1} H_p ⊙ X_{b−p}`, a sum of P
complex products per bin, then one inverse FFT [paper-A2; battenberg2011 §2.1]. That per-bin sum is a recursive sum,
so its error should grow as √P (`summation-and-dot-product-error.md` §3) once √P exceeds the FFTs' √log B.
`scripts/upols_error.py` (`upols_error.out`): N = 2^16 taps ×16, exact reference as in §4:

| P | B = N/P | sequential sum over p, f64 | pairwise sum over p, f64 | f32 |
|---|---|---|---|---|
| 1 | 65,536 | −311.3 | −311.3 | −138.9 |
| 4 | 16,384 | −311.7 | −311.7 | |
| 16 | 4,096 | −312.5 | −312.7 | |
| 64 | 1,024 | −312.1 | −313.7 | −138.7 |
| 256 | 256 | −309.3 | −315.0 | |
| 1,024 | 64 | −304.1 | −315.5 | |

(rms dBFS.) Partitioning is numerically free up to P ≈ 100; beyond, the sequential accumulation costs up to 7 dB at
P = 1,024, and a pairwise (or blocked) accumulation over partitions removes it and is slightly *better* than one big
block (smaller FFTs). Non-uniform partitions (a few FDLs of a few partitions each) stay in the free region (f).

## 7. Real-data FFTs, overlap-add against overlap-save, wrap-around

- **Real-input transforms** (packing a real sequence of length K into a complex one of length K/2, plus a
  post-processing butterfly) have the same error order as the complex FFT: FFTW's `drof` (double, real, out of place)
  error at 2^18 is 2.95e-16 against 3.03e-16 for `dcof` [fftw-acc, raw data]. Ooura's `rdft` uses the same
  precomputed-table approach [paper-A2]. The DCT-I/DCT-IV variants that multiply by bare cosines are the exception
  (O(√N) growth [frigo2005 §VIII-B; johnson-frigo2008 §6]); a convolver does not need them.
- **Overlap-add vs overlap-save**: numerically equivalent to first order (OLA adds two half-blocks' tails, one extra
  addition per output; OLS discards the wrapped part). The practical difference is in buffering and where the
  zero-padding sits (e).
- **Wrap-around** is an algorithmic error, not rounding: if the FFT size is less than B + N − 1, or a window or
  smoothing is applied across the whole block (libDSP 5.0.2's −97 dB [dsp03]), the error is set by the design, and
  can be 200 dB larger than any rounding effect. The test in §4 (comparison with an exact *linear* convolution, not
  with another FFT result) is the one that catches it (f).

## 8. Scaling to 2^25 and beyond; what would change the picture

From the law, a 2^25-point block (a 16.8 M-tap single-stage filter at 256x, dsp-03's DSD-rate case [dsp03]) adds
10 log10(25/22) = 0.6 dB: about −309 dBFS in binary64. No transform size reachable on a PC changes the conclusion.
What would change it (e): (a) a twiddle table from a recurrence (4-6 orders of magnitude, §2); (b) binary32 anywhere in
the spectrum path, including the stored filter spectrum (−136 to −158 dBFS); (c) fast-math reassociation (changes
bits, not accuracy class); (d) an algorithmic wrap-around (§7).

## 9. Limits

- pocketfft and FFTW were measured against the exact reference; other libraries only through benchFFT data [fftw-acc].
- The provable bounds of §4 are for radix-2; real-input higher-radix codes are better in practice but have no proof here.
- The statistical constant (§4) is for radix-2; the measured libraries are 0.5-2.5 dB better.
