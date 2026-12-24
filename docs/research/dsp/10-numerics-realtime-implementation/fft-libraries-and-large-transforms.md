# FFT libraries and large transforms: what they do, and what a 2^21-2^24 FFT costs on our CPU

**Summary.** At million-tap sizes the FFT is memory-bound, not flop-bound. Measured here with FFTW 3.3.10 on one
P-core of the KVM guest (i9-12900K host): an r2c+c2r pair runs at 45 "GFLOP/s" while the data sit in L2, 20-25 up to
2^20 points, and drops to 5-8 GFLOP/s at 2^21-2^24 (binary64) once the working set leaves the last-level
cache (30 MB on the physical part): a 3-5x cliff. binary32 holds 29 GFLOP/s one size longer. Two threads give 1.7-1.9x at 2^21+.
Library choice matters less than staying in cache: blocking (four-step/six-step, cache-oblivious recursion) is what
large-FFT libraries do, and splitting a convolution into partitions that fit in L2 buys more than any library swap.
For our chain the measured FFT cost answers dsp-03's question: a 2^20-tap x16 filter runs 48-53x faster than real
time per channel on one core (`benchmarks-measured-here.md` §2).

## Contents
1. What the engineering notes already has
2. The libraries
3. Algorithms that matter at large N: split-radix, mixed radix, Bluestein, four-step/six-step, cache-oblivious
4. Measured: FFTW throughput from 2^10 to 2^24 (computed here)
5. What the cliff means for a convolver
6. Recommendations
7. Limits

---

## 1. What the engineering notes already has

PAPER Part A2 §4 [paper-A2] describes Ooura (variants, sign and scale conventions, table generation, licence texts,
threads), FFTW 3.3.11 (GPL, determinism FAQ, planner flags, alignment), PFFFT (single precision, SIMD), KISS FFT and
pocketfft (accurate twiddles by angle addition, Bluestein for large primes). Part D [paper-D] covers plan determinism
for bit-exactness. This document adds the performance side and the large-N algorithms.

## 2. The libraries

| library | precision | SIMD | algorithmic notes | licence | sources |
|---|---|---|---|---|---|
| FFTW 3 | f32, f64, long double, quad | SSE/SSE2/AVX/AVX2/AVX-512/NEON codelets | planner searches compositions of ~150 generated codelets (genfft) by measured run time; DIT and DIF, mixed radix with hardware-adapted radices; recursive depth-first plans that are cache-oblivious in effect; Rader and Bluestein-type plans for primes; wisdom files pin plans | GPL v2+ or commercial | [frigo2005; johnson-frigo2008; paper-A2] |
| Intel MKL / oneMKL DFTI, Intel IPP | f32, f64 | up to AVX-512 | vendor-tuned; MKL's accuracy equals FFTW's in benchFFT (2.8e-16 at 2^18) | free to use (Intel Simplified Software Licence), closed source (general knowledge, unverified) | [fftw-acc] |
| pocketfft (C++; numpy, scipy) | f32, f64, long double | vectorises multi-dimensional transforms only | mixed radix 2,3,4,5,7,11; Bluestein for large prime factors; twiddles from 2√n trig calls + angle addition | BSD-3 | [paper-A2; pocketfft] |
| PFFFT (Pommier) and the marton78 fork | original f32; fork f32 and f64 | SSE, AVX(2)/FMA, AVX-512 (f64), NEON | FFTPACK-derived; "unordered" transforms for convolution (skip the reordering pass); built-in frequency-domain convolve-accumulate | BSD-like | [paper-A2; pffft-marton78 README lines 26-62] |
| KISS FFT | float (default), double, Q15, Q31 | optional SSE | mixed radix, simple; fast-convolution tool "not available for fixed point" | BSD-3 | [kissfft] |
| Ooura fft4g/fftsg | f64 | none | radix-4/split-radix, in place, positive-exponent rdft, twiddles by direct libm calls; optional pthreads | permissive (two texts) | [paper-A2] |
| FFTS (Blake et al.) | f32 | SSE, NEON | runtime-generated code; the original is unmaintained and its README points to the linkotec and ValveSoftware forks; no speed claim checked | BSD | unverified |
| cuFFT, VkFFT (GPU) | f16-f64 | GPU | see `gpu-and-fpga.md` | NVIDIA EULA / MIT | — |

Accuracy across these is in one class (2.6-5.0e-16 at 2^18 double) except where twiddles come from recurrences
(`fft-and-convolution-error.md` §2). Bit-exactness across libraries is impossible; across runs of one library it needs a
fixed plan (FFTW_ESTIMATE or saved wisdom) and fixed alignment [paper-A2; paper-D].

## 3. Algorithms that matter at large N

- **Split-radix** (Yavne 1968; Duhamel-Hollmann 1984) has the lowest classical flop count for 2^k (≈ 4N log2 N − 6N
  + 8 real flops for complex data); FFTW's codelets and Ooura's `fftsg` use it locally. On current CPUs the flop count
  is secondary to memory traffic and SIMD fit (FFTW authors: radix-2 "operation counts ... no longer optimal on
  recent computer architectures" in the sense that the count is not the cost) [frigo2005 §II].
- **Mixed radix and Bluestein.** Sizes 2^a 3^b 5^c are almost as fast as 2^k; a large prime factor forces Bluestein
  (a chirp convolution of size ≥ 2N − 1) or Rader, 3-5x slower (Wefers measured a factor of about 40 between the best
  and worst sizes [paper-A2]). For a convolver the block size is free, so always pick a smooth size (f).
- **Four-step / six-step** (Gentleman-Sande 1966, popularised by Bailey 1990 [bailey1990]): view N = N1·N2 as a
  matrix, do N2 FFTs of length N1 (columns), multiply by twiddles, N1 FFTs of length N2 (rows), with one to three
  transposes. Bailey's point: most FFT algorithms make ~log2 N passes over the data; the four-step needs as few as two
  passes with unit stride, which is what external or hierarchical memory needs [bailey1990, abstract]. With N = 2^22
  and N1 = N2 = 2^11, every sub-FFT (2^11 complex = 32 KB) fits in L1/L2.
- **Cache-oblivious recursion.** Depth-first recursive Cooley-Tukey reaches the optimal cache complexity
  Θ(n log_Z n) misses for cache size Z without knowing Z; a radix of √n is the asymptotically optimal choice; FFTW's
  planner "can (and often does)" choose such plans [johnson-frigo2008 §3; frigo2005 §IV]. A breadth-first textbook
  radix-2 FFT has Θ(n log2 n) misses once n > Z: "no temporal locality at all is exploited" [johnson-frigo2008 §3.1].
- **Real-data transforms** cost about 50-60 % of a complex transform of the same length [paper-A2, Wefers].

## 4. Measured: FFTW throughput from 2^10 to 2^24 (computed here)

`scripts/bench_fft.c` (`bench_fft.out`): FFTW 3.3.10 (Ubuntu build, AVX2 codelets), FFTW_MEASURE plans, one r2c and
one c2r of size n, best of repeated runs; "GF/s" = 2 · 2.5 n log2 n / time (the conventional FFT metric, not real
flops). KVM guest on an i9-12900K host, one vCPU; the cache sizes the guest reports (4 MB L2 per vCPU, 16 MB L3) are
the hypervisor's fictional topology and explain nothing; the physical part has 1.25 MB L2 per P-core, 2 MB per E-core cluster and 30 MB
of shared L3, which other guests also use.

| log2 n | f64 1 thread: µs per pair / GF/s | f64 2 threads: µs / GF/s | f32 1 thread: µs / GF/s |
|---|---|---|---|
| 10 | 1.1 / 44.6 | | 1.1 / 44.6 |
| 12 | 5.4 / 45.5 | | 4.9 / 50.5 |
| 14 | 33.7 / 34.0 | 44.8 / 25.6 | 24.9 / 46.1 |
| 16 | 161.5 / 32.5 | 141.1 / 37.2 | 116.8 / 44.9 |
| 18 | 935 / 25.2 | 585 / 40.3 | 654 / 36.1 |
| 19 | 2,231 / 22.3 | 1,317 / 37.8 | 1,424 / 35.0 |
| 20 | 5,342 / 19.6 | 3,543 / 29.6 | 3,347 / 31.3 |
| 21 | 28,520 / 7.7 | 15,493 / 14.2 | 7,553 / 29.2 |
| 22 | 78,391 / 5.9 | 46,287 / 10.0 | 43,376 / 10.6 |
| 23 | 199,677 / 4.8 | 109,719 / 8.8 | 144,995 / 6.7 |
| 24 | 361,497 / 5.6 | 168,540 / 12.0 | 265,366 / 7.6 |

Readings (e):
- **The cliff is the cache, not the flops.** binary64 falls from 19.6 to 7.7 GF/s between 2^20 (8 MB in + 8 MB out)
  and 2^21 (16 + 16 MB, plus twiddles and scratch: beyond the physical 30 MB L3). The smaller step from 45 to 33 GF/s
  between 2^12 and 2^14-2^16 is L1 to L2. binary32, half the bytes, falls one size later (2^21 → 2^22).
  The same arithmetic at the same flop count runs 3-5x slower out of cache.
- **Threads help most out of cache** (1.7-2.1x at 2^21-2^24, where two cores bring two cores' worth of outstanding memory
  requests) and hurt at 2^14 (synchronisation overhead larger than the work).
- **binary32 is ~1.5x faster in cache and up to 3.7x at 2^21** (half the traffic); by `precision-budget.md` §3-4 it is
  not usable for our chain, so this speed is not available to us.
- dsp-03's flop model (2.5 n log2 n per real FFT) is right in cache and optimistic by 3-5x beyond it; dsp-03 expected
  exactly this ("memory-bound, not flop-bound, is expected" [dsp03 open questions §2]).

## 5. What the cliff means for a convolver

- One huge block (K = 2^21-2^23) puts every transform past the cliff. Partitioning so that each FFT fits in L3 is
  *faster* even though it does more arithmetic: measured, 4 partitions of 2^18 taps (FFT 2^19) cost 21.6 ns per
  output against 33.1 ns for one 2^21 block (`partitioned-convolution-engineering.md` §3).
- A four-step or recursive FFT library recovers part of the cliff for a single large transform; FFTW_MEASURE already
  searches such plans and still drops 3x, so the remaining gap is DRAM bandwidth (e).
- The filter spectrum of a 2^20-tap filter (≈ 16 MB in binary64 per channel, 32 MB stereo) cannot stay in cache with
  the transforms; it is streamed once per block. Per output that is cheap for big blocks and dominant for small ones
  (`partitioned-convolution-engineering.md` §3).

## 6. Recommendations

(f) For our engine: (1) any of FFTW (GPL), pocketfft (BSD) or PFFFT-fork (BSD, f64 with AVX) is accurate enough;
choose by licence and bit-exactness needs (a vendored, fixed FFT for reproducibility [paper-A2]); (2) pick smooth
sizes; (3) size transforms to the L2/L3 of the target CPU, not to the filter length; (4) measure, as FFTW's planner
and Battenberg-Avizienis's partition search do, rather than trusting flop counts [battenberg2011 §3.6].

## 7. Limits

- One CPU in a VM; the cache cliff's position depends on the real cache sizes and on what else runs on the host.
- FFTW only; pocketfft/PFFFT/MKL throughput was not measured here.
- No four-step implementation was written to test how much of the cliff it recovers.
