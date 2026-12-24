# FFT convolution

## What is established

**Block FFT convolution.** Overlap-add (OLA) and overlap-save (OLS) compute running linear convolution by K-point FFTs on blocks of B input samples with K ≥ B + N − 1 [A2-wefers2015, §4.1]. Wefers' cost per output sample for unpartitioned OLS is (eq. 4.5):

```
T_OLS(B,N,K=B+N-1) = (1/B) [ 2k K log2 K + 6K ]
```

Two consequences follow. With B fixed, the cost per sample is O(N log N), so for any fixed latency a direct-form filter wins asymptotically. Wefers puts the break-even, for a realistic FFT constant k = 1.7, at filter lengths N > 10^23 (the PDF text layer renders it "N > 1023"; read here as 10^23, which fits his "enormously large"), which is never reached in practice [A2-wefers2015, §4.1.3]. Doubling B roughly halves the cost: "An eight-fold block length B = 1024 reduces the computation by about a factor of 7-8" [A2-wefers2015, §4.1.5].

**Uniformly partitioned convolution (UPOLS).** The filter is split into P = ⌈N/B⌉ parts, each transformed with a 2B-point FFT and kept in a frequency-domain delay line. Per block: one forward FFT, one inverse FFT, and P complex multiply-accumulates of B + 1 bins (eq. 5.6–5.10):

```
T_UPOLS(B,N) = 4k log2 B + 8 N/B + 4k + 6       (per output sample)
```

This is O(N) for a fixed B, the same class as direct form but with a much smaller constant. Wefers' guideline is that UPOLS with partition = B and K = 2B is "the method of choice for short to medium length FIR filters in the range B < N < 20·B" [A2-wefers2015, §5.2.1, §8.2].

**Non-uniform partitions.** Gardner (JAES 43(3):127–136, 1995) combined a direct-form head for zero latency with block FFT segments whose sizes double [A2-gardner1995, as described in A2-wefers2015 §6.4.6]. Wefers formalises the "Gardner partition" as [B]², [2B]², …, [2^(k−1)B]², [2^k B]^l with l ∈ {1, 2}: each size appears twice, so each sub-convolution gets a computation window equal to its own block length (eqs. 6.34–6.39). García (AES 113th Convention, 2002) cast partition choice as a shortest path in a weighted DAG solved by the Viterbi algorithm. His work showed that Gardner's "most rapid increase" rule does not minimise cost [A2-garcia2002, as described in A2-wefers2015 §6.2, §6.5.2]. Wefers adds that minimum-cost partitions mostly have zero "clearance": their load peaks make them "unusable in practice", so real partitions trade some cost for scheduling slack [A2-wefers2015, §6.5.3–6.5.4]. Non-uniform cost grows as O(log² N/B), and latency enters only logarithmically [A2-wefers2015, eq. 6.53–6.54, §8.2].

**FFT cost model.** T_FFT(N) ≈ k·N log2 N. Measured k varies by a factor of about 40 between highly composite sizes and primes, and the most efficient sizes are 2^a·3^b·5^c [A2-wefers2015, §7.6]. Real-input transforms take "approximately 50-60% of the runtime of a complex-valued N-point transform" [A2-wefers2015, §2.5.2]. Split-radix (Yavne 1968, Duhamel–Holland 1984) has the lowest operation counts for power-of-two sizes [A2-wefers2015, §2.5.2].

**Libraries.**

- **FFTW 3.3.11.** Licence: GPL v2 or later; "Non-free versions of FFTW are available … you must purchase a license from MIT's Technology Licensing Office" [A2-fftw-license]. Determinism, from the FAQ Q3.8 [A2-fftw-faq3]: "If you use FFTW_MEASURE or FFTW_PATIENT mode, then the algorithm FFTW employs is not deterministic: it depends on runtime performance measurements. This will cause the results to vary slightly from run to run." And: "If you use saved plans (wisdom) or FFTW_ESTIMATE mode, however, then the algorithm is deterministic and the results should be identical between runs." FAQ Q3.7 adds that different algorithms differ by "typically a fractional difference of 1e-15 or so in double precision". From the planner documentation [A2-fftw-planner-flags]: wisdom of equal or higher rigor overrides the requested mode ("in FFTW_ESTIMATE mode any available wisdom is used"). The planner "automatically detects misaligned arrays", and FFTW_UNALIGNED disables SIMD, so array alignment alone can change the plan. Frigo and Johnson report that all FFTW algorithms "achieve the same O(√log n) L2 error as the Cooley-Tukey FFT", citing Schatzman [A2-frigo2005].
- **PFFFT** (Pommier): "single precision real and complex vectors", using SSE, Altivec or NEON. Derived from FFTPACK v4 through f2c. "The license is BSD-like." It provides "unordered" FFTs and a frequency-domain convolution helper [A2-pffft-readme].
- **KISS FFT:** mixed radix, "trivial licensing", BSD-3-Clause (SPDX in the repository), with float, double, int16 or int32 scalars and an optional SSE build [A2-kissfft-readme]. Its twiddles are one cos/sin per entry: inference from its source design, not read in this pass.
- **pocketfft** (C++): 3-clause BSD; "More accurate twiddle factor computation". All angles are "reduced to the range [0; pi/4]", and for n twiddles "the trigonometric functions are only called 2*sqrt(n) times; the remaining values are obtained by evaluating the angle addition theorems in a numerically accurate way". It uses Bluestein for large prime factors and vectorises only multi-dimensional transforms [A2-pocketfft-readme]. NumPy's `numpy.fft` is pocketfft-based (used for the experiments below; stated from general knowledge, not re-verified here).

**Accuracy theory.** Schatzman's abstract [A2-schatzman1996]: "Fast Fourier transform (FFT)-based computations can be far more accurate than the slow transforms suggest. Discrete Fourier transforms computed through the FFT are far more accurate than slow transforms, and convolutions computed via FFT are far more accurate than the direct results. However, these results depend critically on the accuracy of the FFT software employed … Popular recursions for fast computation of the sine/cosine table (or twiddle factors) are inaccurate due to inherent instability." In numbers:

- The worst-case (upper-bound) relative error of a radix-2 FFT is O(ε log N).
- The **rms** error grows as **O(ε √log N)** when twiddles are accurate, which is what Frigo and Johnson cite [A2-frigo2005].
- With twiddles from an unstable recurrence, the error grows much faster [A2-schatzman1996].

## Formulas

```
Linear convolution by DFT:  y = IDFT_K(DFT_K(x_pad) .* DFT_K(h_pad) ),   K >= B + N - 1

OLS per block: take K input samples (B new + K-B history), keep the last B outputs.
OLA per block: transform B new samples padded to K, add the K-B tail into the next block.

UPOLS:  P = ceil(N/B) parts; Y_b = sum_{p=0}^{P-1} H_p .* X_{b-p}  (FDL);  K = 2B
        cost/sample = 4k log2 B + 8N/B + 4k + 6       (Wefers eq. 5.10)

FFT interpolation by L (inference: standard identity, not from a single cited source):
  zero-stuffing by L in time = L-fold periodic replication of the spectrum, so
  Y_K = H_K .* replicate_L(DFT_{K/L}(x_block))  ->  one small FFT at the input rate,
  one K-point inverse FFT at the output rate, K/2+1 complex multiplies.
  cost/output ~ [ C_rfft(K/L) + 6(K/2+1) + C_irfft(K) ] / (K - N + 1)

FFT error (Schatzman; Frigo-Johnson): rms ||e||/||y|| = O(eps * sqrt(log2 K)) with accurate twiddles.
FFT error is norm-wise: it is relative to the energy of the whole block, not to each sample.
```

## Numbers

**Table 4.1.** FFT ×16 interpolation cost, assuming a real FFT costs 2.5·K log2 K flop (conservative: Wefers' table implies ≈ 1.6·K log2 K for the Johnson–Frigo real split-radix).

| Filter N | K | Outputs per block (ms at 705.6k) | flop per output | f64 block buffer | Filter spectrum |
|---|---|---|---|---|---|
| 2^16 | 2^18 | 196 609 (279 ms) | 66.9 | 2 MiB | 2 MiB |
| 2^18 | 2^20 | 786 433 (1115 ms) | 74.0 | 8 MiB | 8 MiB |
| 2^20 | 2^21 | 1 048 577 (1486 ms) | 116.3 | 16 MiB | 16 MiB |
| 2^20 | 2^22 | 3 145 729 (4458 ms) | 81.1 | 32 MiB | 32 MiB |

Compare direct polyphase at 2 flop per MAC: 8 192 / 32 768 / 131 072 flop per output for N = 2^16 / 2^18 / 2^20. The FFT route is **100–1800× cheaper** for these lengths. With the whole track in RAM, block latency only matters for seek, start-up and live volume changes, and volume can be applied after the filter. Very large blocks (K = 2^21…2^23) are therefore acceptable.

**Table 4.2.** Convolution error against an 80-bit long-double direct reference: windowed sinc at L = 16, uniform white input, 2048 outputs, numpy dot (SIMD-blocked summation) and pocketfft.

| N | Direct f64 rms / max | FFT f64 rms / max | Direct f32 rms | FFT f32 rms |
|---|---|---|---|---|
| 1 024 | −299.8 / −284.3 dB | −309.9 / −299.2 dB | −124.9 dB | −135.6 dB |
| 16 384 | −287.4 / −270.9 dB | −309.0 / −296.0 dB | −113.7 dB | −135.0 dB |
| 131 072 | −278.1 / −259.8 dB | −307.8 / −296.2 dB | −104.8 dB | −134.9 dB |

FFT convolution is **more accurate** than the direct dot product, and its error barely grows with N (√log K). The direct-form error grows with N. This matches Schatzman. Plain sequential summation (no SIMD blocking) would do worse than the direct column shown.

**Quiet passage next to a loud one**. When one FFT block holds a full-scale section and a −120 dB section, the quiet section's FFT error is −191.7 dB relative to its own rms (−323.7 dB re full scale). Direct form gives −287.7 dB relative to the quiet rms. FFT error is set by the loudest material in the block. In double precision it stays about 180 dB below the 24-bit LSB, so it is inaudible and irrelevant to quality. It does matter for **bit-exactness**: two FFT implementations differ at the ~1e-15 level, so a 24-bit requantiser after noise shaping will flip an LSB now and then wherever the pre-quantisation value lies near a decision threshold. That is an inference, consistent with FFTW FAQ Q3.7.

## What it means for a build

- Use FFT (OLS, uniform partition or one large block) for any filter longer than a few thousand taps. Never run direct polyphase with 2^16+ taps.
- For reproducible bits, **carry one FFT in your own source tree**, compile it with `-ffp-contract=off` and without `-ffast-math`, and ship its twiddle tables or pin the libm. Avoid FFTW_MEASURE and FFTW_PATIENT; with FFTW, use FFTW_ESTIMATE and aligned buffers, or pinned wisdom, and note the GPL.
- Keep the whole FFT path in f64. f32 is around −135 dB, too close to the 24-bit / noise-shaper floor.
- Test against a direct sum in higher precision on a small corpus.
