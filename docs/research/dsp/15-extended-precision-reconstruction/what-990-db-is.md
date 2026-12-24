# What −990 dB is as a number, and which arithmetics land there

**In five lines.** −990 dB is an amplitude ratio of 3.16·10⁻⁵⁰, or 2^−164.4: one part in about 3·10^49, near the number of atoms in the Earth. Binary64 stops near
−319 dB, double-double near −638, binary128 near −680, triple-double near −957, quad-double near −1276. No common format has its rounding unit at −990;
the near misses are 165-bit, 168/169-bit ("50 decimal digits") and 168-bit fixed point. A long convolution loses only 7 to 9 dB if done by FFT or
summed from the outside in. Exact integer and modular arithmetic has no floor at all: only the rounding of the taps and the input is left.

Contents: 1 the number · 2 one rounding, by format · 3 fixed point · 4 long convolutions · 5 which precision reads −990 · 6 exact and interval arithmetic ·
7 absolute floors and subnormals

Notation: p = significand bits, u = 2^−p the unit roundoff, dB = 20·log10 of an amplitude ratio. One bit is 6.0206 dB, one decimal digit 20 dB.
All tables computed here by `scripts/number_map.py` unless a key is given.

## 1. The number

10^(−990/20) = 3.162·10⁻⁵⁰ = 2^−164.44, 49.5 decimal digits. For scale: if full scale were the diameter of the observable universe (about 10^27 m), −990 dB
would be about 3·10⁻²³ m, far smaller than a proton. If someone uses 10·log10 on a ratio that is not a power, −990 means 10⁻⁹⁹ (2^−328.9), so the first
question about any such figure is which logarithm was used.

## 2. One rounding, by format

| format | p | u (dB) | rms error of a rounded full-scale sine (dB) | smallest number (dB) |
|---|---|---|---|---|
| binary32 | 24 | −144.5 | −152.3 | −897 |
| binary64 | 53 | −319.1 | −326.9 | −6466 |
| x87 extended | 64 | −385.3 | −393.1 | −99,009 |
| double-double | 106 | −638.2 | −646.0 | −6466 |
| binary128 | 113 | −680.3 | −688.1 | −99,304 |
| **triple-double** | 159 | **−957.3** | −965.1 | −6466 |
| **50 decimal digits, nominal** | | **−986.0** | | |
| **MPFR at 165 bits** | 165 | **−993.4** | −1001.2 | |
| Boost `cpp_bin_float_50` [boost-src] | 168 | −1011.5 | −1019.2 | |
| mpmath `mp.dps = 50` [mpmath-src] | 169 | −1017.5 | −1025.3 | |
| quad-double | 212 | −1276.4 | −1284.1 | −6466 |
| 256-bit MPFR | 256 | −1541.3 | −1549.1 | |

The rms column is an upper model, (u/√3)·rms(y) with rms(y) = 0.707. Double-, triple- and quad-double keep binary64's exponent range, so their precision
also runs out near the bottom of it: the last word of a triple-double value underflows once the value itself is below about 2^−915.

Two defaults in public code sit right at this level: Filip's Remez package designs in MPFR at **165 bits** [firpm-src], and "50 digits" in Boost or mpmath gives 168 or 169.
Anyone who writes a high-precision reference in the usual way, asking for 50 digits, is working at −1010 to −1020 dB before error growth. True *decimal* arithmetic at 50 digits (Python's `decimal`) is coarser: a 60,033-tap filter read −976.7 dBFS summed in index order and −997.5 from the outside in (computed here, `scripts/decimal50.py`).

**Words per sample.** Input and output held in one, two, three or four binary64 words gave −337.4, −664.2, −993.4 and −1320.9 dBFS for signals at −14 dBFS rms, everything else exact (computed here, `scripts/words_ladder.py`). Three words per sample is therefore a second natural route to −990; two words are what the author's −665.30 dBFS scorecard fits (`the-salvaged-ladder.md` §4.1).

## 3. Fixed point

With F fraction bits the step is 2^−F and the rms error is 2^−F/√12: −390.1 dB at F = 63, −775.4 at 127, −974.1 at 160, **−992.1 at 163**, −1160.7 at 191,
−1546.0 at 255. The first word length that is a whole number of 64-bit limbs and passes −990 is 192 bits.

In a FIR filter with exact accumulation only two terms remain, for P taps per output and per-phase kernel h of unit norm:

    error from rounded taps  = (2^−F/√12) · √P · rms(x)
    error from rounded input = (2^−F/√12) · ‖h‖₂

This is the model that reproduces the measured ladder in `the-salvaged-ladder.md` §3. At F = 168 and P = 3,751 the tap term gives −995 dB, and the replica reads −995.5.

## 4. Long convolutions: how the floor moves with length

dsp-10 proves and measures these laws for binary64; they carry over with u replaced (`../10-numerics-realtime-implementation/fft-and-convolution-error.md` §4,
`summation-and-dot-product-error.md` §3).

| method | rms error | length dependence |
|---|---|---|
| FFT convolution, K points | C·u·√(log₂K)·rms(y), C about 1 | 2^12 to 2^24 points: 3.0 dB in all |
| direct sum, index order, N terms | about (u/√3)·√(N/2)·rms(y) for a sinc | +3 dB per doubling |
| direct sum, outer taps first | close to one final rounding | almost none |
| compensated sum (Dot2) | final rounding, plus a term in u² | none until N·u·cond reaches 1 |

**What is guaranteed rather than typical.** For a radix-2 FFT, Percival's theorem as given by Brent and Zimmermann bounds every output by
`‖x‖·‖y‖·((1+ε)^(3n)·(1+ε√5)^(3n+1)·(1+μ)^(3n) − 1)` for length 2^n, twiddle error μ [mca Thm 3.6]. To first order with μ = ε/√2 that is
ε·(11.8n + 2.2)·‖x‖·‖y‖. With n = 17, a full-scale sine over 2^16 inputs and a unit-norm phase it is 91 dB above u, so a **guaranteed** −990 dB needs
p ≈ 180 where 165.7 bits deliver it in practice. The classical bound for a direct sum of 3,751 terms, N·u·Σ|h|, lands at the same 180 bits (both our own arithmetic).
A claim of a proven −990 dB floor would therefore rest on some 180 bits; a measured one needs 165 to 172.

## 5. Which precision reads −990 dB, by kind of measurement

| what is measured | p needed |
|---|---|
| the rounding unit itself | 164.4 |
| rms rounding error of one full-scale value | 163.1 |
| FFT convolution, 2^12 to 2^24 points, rms | 165.4 to 165.9 |
| direct sum in index order, 2^10 / 2^16 / 2^20 terms | 167.4 / 170.4 / 172.4 |
| height of the noise per bin in a 2^16 / 2^20-point spectrum of that error | 158.9 / 156.9 |

**The last row matters most for reading claims.** A spectrum spreads the noise over its bins, so the plotted floor is lower than the rms error by
10·log10(M/4) for M points. Triple-double arithmetic (rms −949 for a 2^22-point convolution) shows a floor of −1002.8 dB per bin at 2^20 points, and −990.6 in
our 4,096-point example (`scripts/floor_demos.py` d). The same number can mean 157 or 172 bits.

## 6. Arithmetic with no floor, and arithmetic that carries its own

- **Exact integers, number-theoretic transforms, rationals.** The convolution of the rounded taps and samples has error zero, −∞ dB. What is left is the
  tap rounding of §3. A 24-bit input with 168-bit taps needs 195.1 bits for the result: seven 30-bit primes or four 50-bit primes
  (computed here, `scripts/ntt_primes.py`; mechanism in `integer-and-transform-arithmetic.md` §4-5).
- **Interval and ball arithmetic.** Arb keeps a midpoint at full precision and a radius with a 30-bit mantissa, at small extra cost [arb]. The radius grows with the
  worst case of §4, not the typical error, so a ball result that says −990 dB is a proof, and needs the 180 bits.

## 7. The absolute floor is not the precision

Binary64 can store numbers down to −6466 dB and binary32 down to −897 dB, so a very small *absolute* number is no evidence of high precision. Relative to
the signal, binary64 is limited to about −319 dB at any level above its subnormal range; a −990 dB reading in binary64 is simply a −666 dBFS signal with ordinary rounding
(`how-the-figure-arises.md` §3). With flush-to-zero, results below −6153 dB (−759 dB in binary32) become exactly zero, and a null reads −∞.
