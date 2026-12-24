# What each arithmetic costs

**In five lines.** On one AVX2 core a binary64 tap costs 0.08 ns in cache. Compensated: 2.6 times. Double-double 8, exact 21-bit digits 8, three-limb integers with 24-bit input 20, triple-double 32, quad-double 69, MPFR about 380, `__float128` about
300. Published figures on a newer CPU with better code are 3.8, 10 and 20 times for two, three and four words. For whole filters the transform wins: exact number-theoretic convolution costs 1.2 to 1.5 times binary64 at 48-bit taps and an estimated 3 times at 168-bit taps.

Contents: 1 measured here: one dot product · 2 published: branch-free expansions and libraries · 3 whole filters · 4 how to read these numbers

## 1. Measured here: one dot product

4,096 taps of a windowed-sinc shape, data in L1/L2 cache, one core of a KVM guest on an i9-12900K, GCC, AVX2 + FMA, no AVX-512. Best of 7 runs. Error is against a 2,000-bit reference with **unrounded** taps, so it includes the rounding of the taps to the format
(`scripts/bench_arith.c`, `.out`; two full runs on a quiet machine agreed within 3.5 %; under load the same program is up to twice as slow. The examination re-ran it: all errors identical, `.out` is the new run).

| arithmetic | ns per tap | ratio | error, dB |
|---|---|---|---|
| binary64, AVX2, 16 lanes | 0.079 | 1 | −317.0 |
| binary64, scalar, index order | 0.41 | 5 | −287.7 |
| Dot2, AVX2, binary64 taps | 0.21 | 2.6 | −369.5 |
| exact superaccumulator, scalar, binary64 taps | 2.4 | 30 | −369.5 |
| x87, 80-bit taps, scalar | 0.62 | 7.8 | −378.2 |
| double-double, AVX2 | 0.67 | 8.5 | −637.9 |
| **8 digits of 21 bits in binary64, AVX2, 24-bit input, exact** | **0.63** | **8.0** | **−976.4** |
| triple-double, branch-free, AVX2 | 2.6 | 32 | −954.5 |
| quad-double, branch-free, AVX2 | 5.5 | 69 | −1299 |
| `__float128` (software) | 24 | 300 | −660.0 |
| MPFR 53 / 113 / 165 / 169 / 256 bits | 24 / 26 / 30 / 30 / 48 | 304 / 329 / 382 / 382 / 604 | −305 / −660 / −969 / −1002 / −1515 |
| 24-bit input × 2 / **3** / 4 limbs, exact | 1.48 / **1.62** / 2.21 | 19 / **20** / 28 | −725 / **−1114** / −1500 |
| 2 × 2 / 3 × 3 / 4 × 4 limbs, exact | 5.2 / 7.3 / 9.5 | 66 / 92 / 120 | −736 / −1140 / −1503 |

One dot product is one sample of the error, so single values scatter by several dB around the laws of `what-990-db-is.md`.

**The three cheapest ways past or near −990 dB** are, in order: digits in binary64 (8 digits gave −976; 9 are needed for a true −990), a 3-limb integer kernel, quad-double. A 128-bit float is both slower and 300 dB short.

## 2. Published: branch-free expansions and libraries

Zhang and Aiken, dot products on a 16-core Ryzen 9 9950X (AVX-512), billions of extended operations per second [zhang-aiken]:

| library | 53 bits | 103 | 156 | 208 |
|---|---|---|---|---|
| theirs (branch-free) | 117.4 | 30.9 | 11.8 | 5.8 |
| QD | | 4.66 | | 0.51 |
| CAMPARY | 52.8 | 5.40 | 0.36 | 0.25 |
| MPFR | 1.44 | 1.16 | 0.78 | 0.55 |
| FLINT | 1.62 | 1.21 | 1.00 | 0.92 |
| Boost.Multiprecision | 1.40 | 0.63 | 0.34 | 0.32 |

Ratios to plain binary64: **3.8, 10 and 20 times** for two, three and four words. Ours are 8.5, 32 and 69: AVX2 has half the lanes and half the registers, and our kernels are straightforward ones, so treat them as upper limits. The older rule of thumb, 5 to 10 times for double-double and at least 25 for
quad-double [bailey-borwein], is still a fair estimate for library code without vectorisation.

## 3. Whole filters: ×16 to 705.6 kHz, one channel, one core

The time available is 1,417 ns per output sample.

| method | taps × input | ns per output | × real time | status |
|---|---|---|---|---|
| binary64 FFT convolution, 2^20 taps | 53-bit | 16-22 | 64-90 | measured, dsp-10 |
| three-prime NTT, 2^20 taps, exact | Q48 × 24-bit | 21-26 | 54-68 | measured, dsp-10 |
| seven-prime NTT, exact | Q168 × 24-bit | about 50-60 | about 25 | **estimate** (7/3 of the row above) |
| Kronecker + GMP, 12,337 taps, exact | Q168 × 24-bit | 406-526 | 2.7-3.5 | measured here, whole filter with rounding and interleaving; one channel, no shaper (`scripts/kronecker_full.c`) |
| direct 3-limb integers, 771 taps per phase | Q190 × 24-bit | about 1,250 | 1.1 | from §1, not run as a filter |
| direct 21-bit digits, 771 taps per phase | Q168 × 24-bit | about 490 | 2.9 | from §1, not run as a filter |
| direct triple-double, 771 taps per phase | 159-bit | about 1,970 | 0.7 | from §1 |
| direct MPFR, 165 bits | | about 24,000 | 0.06 | from §1 |

The salvaged project's exact 66 × 88-bit filter cost 6.59 times his binary64 kernel with 12 digit pairs and 1.21 times the taps (P63), i.e. 14.5 times the multiply-adds in 6.59 times the time: the matrix unit did each about 2.2 times faster than his baseline.

## 4. How to read these numbers

- **"Times faster than real time" is one channel, one core, one stage.** Halve it for stereo on the same core, and leave room for the shaper, input and output, and load from other work.
- **In cache or not.** Direct kernels that leave the cache are limited by memory. Wider taps then cost their size: 2, 3 or 4 times, not 8, 32 or 69. Compensation should then cost little. This is reasoning, not a measurement: every row of §1 is in cache.
- **Short filters hide the point.** At 771 taps per phase a direct sum is competitive; at 65,536 it is not, and only the transforms remain.
- **Precision is cheap offline.** Designing and checking a 60,019-tap kernel at 420 bits, with 32 outputs, took 8 s in plain Python integers and mpmath. There is no reason to design filters in binary64.
