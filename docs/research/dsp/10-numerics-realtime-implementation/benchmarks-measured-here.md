# Benchmarks and numerical experiments run for this topic: machine, method, results, how to repeat them

**Summary.** Every number in this topic marked "computed here" or "measured here" comes from one of fifteen programs in
`scripts/`, run on one KVM guest (16 vCPUs of an i9-12900K host, 38 GB RAM) under fixed limits
(4 GB address space, 2 threads, 20 min). The accuracy experiments use exact references (binary128 for dot products, a
three-prime NTT for FFT convolution) and are deterministic; the timing benchmarks are single runs of best-of-N loops and
vary by about ±10-15 % between runs in this VM, more when other jobs run (the examination's runs were on a shared machine). Headline: binary64 FFT convolution of a 2^20-tap x16 filter runs at
16-33 ns per output sample per channel per core (≈ 40-90x real time at 705.6 kHz) and is accurate to −310 dBFS; a
7th-order 1-bit loop costs 6-7 ns per sample single-stream and 2 ns per stream with 8 interleaved.

## Contents
1. Machine and method
2. Convolution throughput (the conv results in one place)
3. Index of every experiment
4. How to repeat
5. What was not measured

---

## 1. Machine and method

- **CPU**: KVM guest on an Intel Core i9-12900K host (8 P-cores + 8 E-cores, AVX2 + FMA, no AVX-512). The guest sees 16
  vCPUs, one thread each, and a synthetic cache topology (it reports 64 MiB of L2 and 16 MiB of L3; the real part has
  1.25 MB L2 per P-core, 2 MB per E-core cluster and 30 MB L3 [paper-F §18.1]). Which host cores the vCPUs run on,
  and the clock, are not visible to the guest; timings may come from P- or E-cores. vPMU is off on hybrid KVM hosts
  [paper-F §18.1], so no hardware counters.
- **Software**: Ubuntu, Linux 7.0, GCC 15.2.0, FFTW 3.3.10 (distribution build, AVX2 codelets), NumPy 2.3.5, SciPy
  1.16.3 (pocketfft).
- **Limits**: one program at a time, `ulimit -v` 4 GB, 2 threads, 20 min, for the Python runs and the C
  benchmarks alike. Arrays ≤ 2^23 elements.
- **Accuracy references**: binary128 (`__float128`) for direct sums; integer-exact three-prime NTT with CRT for
  convolutions (inputs on dyadic grids, so the exact result is an integer / 2^53); continuous run in binary64 for the
  modulator splice test.
- **Timing**: `clock_gettime(CLOCK_MONOTONIC)`, best of 3-5 repetitions, warm caches unless the working set exceeds
  them; FFTW plans with FFTW_MEASURE, created before timing.

## 2. Convolution throughput (the conv results in one place)

2^20-tap x16 interpolation filter, 705.6 kHz output, one channel, binary64 unless stated; ns per output sample, and
times faster than real time. From `bench_fft.out` Parts B and C.

| configuration | latency (block) | ns / output | x real time |
|---|---|---|---|
| OLS, K = 2^21, 1 thread | 1.49 s | 29.5 | 48 |
| OLS, K = 2^22, 1 thread | 4.46 s | 27.0 | 53 |
| OLS, K = 2^22, 2 threads | 4.46 s | 15.4 | 92 |
| OLS + spectral replication, K = 2^22 | 4.46 s | 17.2 | 82 |
| OLS, K = 2^21, binary32 (not usable: −136 dBFS) | 1.49 s | 8.4 | 170 |
| UPOLS, 4 partitions | 372 ms | 21.6 | 65 |
| UPOLS, 4 partitions + replication (`bench_partition.out`, machine shared) | 372 ms | 15.8 | 90 |
| exact integer NTT, K = 2^22, AVX2 (`ntt_conv_avx2.out`, machine shared) | 4.46 s | 20.7 | 68 |
| UPOLS, 16 partitions | 93 ms | 34.5 | 41 |
| UPOLS, 64 partitions | 23 ms | 94.4 | 15 |
| UPOLS, 256 partitions | 5.8 ms | 347 | 4.1 |
| UPOLS, 1,024 partitions | 1.45 ms | 1,362 | 1.0 |

"Latency" is the time to fill a block; computing it comes on top (`partitioned-convolution-engineering.md` §3). For stereo, use one core per channel: with 4 partitions the second channel slows the first by 8 % (`partitioned-convolution-engineering.md` §3). Interpretation and the memory-traffic columns:
`partitioned-convolution-engineering.md` §3; the FFT sizes' own rates: `fft-libraries-and-large-transforms.md` §4.
The first exact integer convolver (three-prime NTT, plain scalar C, `ntt_conv.c`): 189 ns per output at K = 2^21 (8x real
time), 137 ns at K = 2^22 (10x), bit-identical to a direct int128 sum (`exact-and-extended-arithmetic.md` §3).

## 3. Index of every experiment

| script (output) | what | headline | discussed in |
|---|---|---|---|
| `dot_error.c` (`dot_error.out`) | error of 15 summation/dot methods, one polyphase branch of a x16 Kaiser sinc, N = 2^10-2^20, binary128 reference | f64 naive −274, pairwise −318, outside-in −325, Neumaier −330, Dot2 −334 dBFS at 2^20; f32 −105 | `summation-and-dot-product-error.md` §4 |
| `fft_conv_error.py` (`.out`, `_tone.out`) | OLS FFT convolution vs exact NTT, K = 2^10-2^22, white and single-bin tone | f64 −310 dBFS (C ≈ 1 per √log2 K), f32 −136, H in f32 −158 | `fft-and-convolution-error.md` §4 |
| `upols_error.py` (`.out`) | accumulation error over P partitions | free to P ≈ 100; sequential −304 at P = 1,024, pairwise −315.5 | `fft-and-convolution-error.md` §6 |
| `coef_quant.py` (`.out`) | rounding taps to B fraction bits, N = 2^16, 2^20 | rms error = 2^-B √N/√12 within 0.1-4 dB; binary32 taps −167 dBFS | `exact-and-extended-arithmetic.md` §4 |
| `bench_fft.c` (`.out`) | FFTW r2c+c2r, 2^10-2^24, threads; OLS, replication, UPOLS | 45 GF/s in cache → 5-8 GF/s past 2^21; table §2 | `fft-libraries-and-large-transforms.md` §4, `partitioned-convolution-engineering.md` §3 |
| `bench_kernels.c` (`.out`) | dot kernels (scalar, AVX2, Kahan, Dot2, f32); 7th-order 1-bit loop, 1-16 streams | f64 AVX2 7.9-10 GMAC/s in cache, 4.6 out; loop 6.3 ns scalar, 2.0 ns/stream at 8 | `cpu-simd-threads-realtime.md` §2, `modulator-computation.md` §2 |
| `modsplit.c` + `modsplit.py` (`.out`) | DSD256 modulator: binary64 vs binary32 loop; segment splicing with warm-up | f64 −210 dB in band, f32 −136, f32 input only −190; splicing +122-142 dB worse | `precision-budget.md` §4, `modulator-computation.md` §4 |
| `ntt_conv.c` (`.out`) | exact three-prime NTT overlap-save convolver, 2^20 taps, K = 2^21, 2^22 | bit-exact vs int128; 137-189 ns/output (8-10x RT), 5-6x FFTW f64 | `exact-and-extended-arithmetic.md` §3, §8 |
| `modblock.c` + `modblock.py` (`.out`) | block state-space form of the same loop, P = 4-32 | same noise (−210 dB); 7.6-11.4 ns vs 7.4 plain: no gain unvectorised | `modulator-computation.md` §5 |
| **Added by the examination** | | | |
| `percival_bound.py` (`.out`) | Percival's Thm 5.1 evaluated with 200-bit arithmetic, K = 2^16-2^25 | worst sample −204.5 dBFS, rms −269.3 at 2^22 | `fft-and-convolution-error.md` §4 |
| `fft_error_inputs.py` (`.out`) | the FFT error law for 7 inputs, pocketfft and FFTW, K = 2^16, 2^18 | C ≤ 1.05 for all | same |
| `ntt_conv_avx2.c` (`.out`) | exact convolver, AVX2, range proof, sign-matched input | exact; 20.7-26.2 ns/output | `exact-and-extended-arithmetic.md` §3 |
| `bench_partition.c` (`.out`) | UPOLS plain and replicated, input generation untimed; 1-4 channels; memory streaming rate | P = 4 replicated 15.8 ns; 23/33/41 GB/s for 1/2/4 threads | `partitioned-convolution-engineering.md` §3 |
| `splice_theory.c` + `.py` (`.out`) | why a splice fails; binary32 in an integrator chain; prefix-sum exactness of (1 − z⁻¹)^L | search gains nothing; f32 −172, one float-float integrator −208 dB; 0 of 2^20 differ | `parallel-modulators.md` §3, §5; `precision-budget.md` §4 |
| `timesplit.c` + `.py` (`.out`, `_inputs.out`) | segments started in the input's residue class | order 7 −190 to −210 dB by signal and overlap (unbroken −210); orders 2, 3 exact | `parallel-modulators.md` §4 |

A defect in `bench_fft.c` Part C: it generates its test input inside the timed loop, so its UPOLS rows are slightly high. `bench_partition.c` does not.

## 4. How to repeat

```
cd scripts
gcc -O2 -march=x86-64 -mfma -ffp-contract=off -fno-fast-math -o /tmp/dot_error dot_error.c -lm && /tmp/dot_error
gcc -O2 -march=x86-64-v3 -o /tmp/bench_fft bench_fft.c -l:libfftw3.so.3 -l:libfftw3f.so.3 \
    -l:libfftw3_threads.so.3 -l:libfftw3f_threads.so.3 -lm && /tmp/bench_fft
gcc -O3 -march=x86-64-v3 -ffp-contract=off -o /tmp/bench_kernels bench_kernels.c -lm && /tmp/bench_kernels
gcc -O3 -march=x86-64-v3 -ffp-contract=off -shared -fPIC -o /tmp/modsplit.so modsplit.c -lm
gcc -O3 -march=x86-64-v3 -ffp-contract=off -shared -fPIC -o /tmp/modblock.so modblock.c -lm
gcc -O3 -march=x86-64-v3 -o /tmp/ntt_conv ntt_conv.c && /tmp/ntt_conv
gcc -O3 -march=x86-64-v3 -ffp-contract=off -shared -fPIC -o /tmp/timesplit.so timesplit.c -lm     # splice_theory.c the same way
python3 timesplit.py /tmp/timesplit.so [inputs]    python3 splice_theory.py /tmp/splice_theory.so
python3 percival_bound.py                          python3 fft_error_inputs.py 16 18
python3 fft_conv_error.py [tone] [lgK ...]         python3 upols_error.py      python3 coef_quant.py
python3 modsplit.py /tmp/modsplit.so [quick]       python3 modblock.py /tmp/modblock.so
```

(Each script's header gives its own build line. The largest run,
`fft_conv_error.py` at 2^22, needs ≈ 1.5 GB and 10 s; `modsplit.py` full ≈ 10 min.)

## 5. What was not measured

- P- against E-core speed; huge pages.
- A non-uniform partitioned convolver (`partitioned-convolution-engineering.md` §4 has an estimate and Wefers' figures).
- A cache-blocked exact NTT convolver.
- Any GPU (none on this machine).
- Other FFT libraries' accuracy constants against the exact reference (pocketfft and FFTW only).
- EC or look-ahead modulator variants.
