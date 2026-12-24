# Exact and order-independent arithmetic: NTTs, limb-split FFTs, fixed point, reproducible sums

**Summary.** Convolution of 24-bit integer audio with integer-quantised taps can be computed *exactly* by a
number-theoretic transform (NTT): no rounding, identical bits on every machine, FFT library, thread count and SIMD
width. The price is the coefficient quantisation: with B fraction bits the stopband floor of an N-tap filter is
`2^-B √N/√12` (confirmed here to 0.1 dB for B = 20-40 at 2^20 taps), so a −220 dB floor at a million taps needs
B ≈ 44 and an exact result of about 72 bits, 76 with B = 48: three 30-bit primes hold it with 11 bits to spare (proved and
checked at run time, §3). This turns the project's bit-exactness rule from a fragile property (same FFT, same compiler, same
order) into an arithmetic identity. Vectorised with AVX2 it costs **21-26 ns per output at a million taps, 54-68x real time per
core, about the price of the binary64 FFT convolver** (scalar code was 5-6x slower). Fixed-point FPGA designs face the same quantisation law; noise-shaping the
coefficient quantisation, as Chord says it does, can buy only a little for a 16x interpolator (Gerzon-Craven).

## Contents
1. Why exactness is interesting here
2. Number-theoretic transforms: the conditions (Pollard 1971)
3. Choosing moduli: three 31-bit primes, the 64-bit "Goldilocks" prime, Fermat and Mersenne transforms
4. Coefficient quantisation: the law, measured
5. Order-independent floating point: ReproBLAS, and fixed-lane reductions
6. Exact convolution with a floating-point FFT (limb splitting)
7. Fixed point on FPGAs, and noise-shaped coefficients
8. A design: an exact convolver for our chain
9. Limits

---

## 1. Why exactness is interesting here

PAPER Part D [paper-D] shows how fragile bit-exactness of floating-point DSP is: FMA contraction, summation order,
SIMD width, libm, FFT plan and twiddle tables all change bits, and a high-order noise shaper turns a 1-ulp difference
into a different 24-bit output within a few hundred samples. All of that is about rounding. An exact integer
convolution has no rounding, so any correct implementation (any NTT size, any radix, any thread split, CPU or GPU)
gives the same integers. Only the final scaling to the output format rounds, once, in a specified way (e).

## 2. Number-theoretic transforms: the conditions

Pollard (1971) [pollard1971 §1-3] (a): in a finite field GF(p) with an element r of order d (d | p − 1), the transform
`A_i = Σ_j a_j r^{ij}` has the cyclic convolution property and can be computed by any FFT algorithm with `e^{2πi/d}`
replaced by r. For integer sequences with `|a_i| ≤ M1`, `|b_i| ≤ M2`, the linear convolution satisfies
`|c_k| ≤ min(len) · M1 · M2 =: L` (a tighter bound is `max|a| · Σ|b|`), and choosing `p > 2L` and d ≥ the output length
lets the least absolute residue mod p equal the true c_k (Pollard eq. 12). Several primes `p_i ≡ 1 (mod d)` with
`Π p_i > 2L` can be combined by the Chinese remainder theorem. Pollard's own example multiplied 10,000-bit integers
with three primes ≡ 1 mod 2^10 below 2^23 [pollard1971 §3(iii)].

For audio (e): input 24-bit (`|x| ≤ 2^23`), taps scaled to integers with B fraction bits. In an interpolator each output meets only
**one** polyphase branch, because the other 15 of every 16 input positions are exact zeros, so the bound for the worst possible input is
`|y_int| ≤ 2^23 · max over branches of Σ|h_int|`, with `Σ|h| ≤ 8.7` per branch: no further factor of 16. (An earlier version added one.) That is
about `23 + B + 3` bits plus sign: 71 bits for B = 44, 75 for B = 48. The intermediate cyclic convolution wraps, but
modulo-p arithmetic does not care: only the outputs that are kept must fit.

## 3. Choosing moduli

| moduli | product | NTT length supported | multiply | note |
|---|---|---|---|---|
| three 30-bit primes 998244353 = 119·2^23+1, 469762049 = 7·2^26+1, 167772161 = 5·2^25+1 | ≈ 2^86 | 2^23 | 30x30-bit products in 64-bit integers | used here (`scripts/fft_conv_error.py`), bit-exact against direct integer convolution |
| p = 2^64 − 2^32 + 1 ("Goldilocks") | 2^64 | 2^32 | 64x64 → 128-bit product, reduction without multiplications | [goldilocks]; two of a similar kind, or one plus a 30-bit prime, for 70-90 bits |
| Fermat number transforms, modulus 2^{2^t} + 1, root 2 | word-length tied to length (N = 2^{t+1} for root 2) | short | multiplications by powers of 2 are shifts | N ≤ 2b for a b-bit modulus with root 2: 64 points for 32-bit words, 4b with root √2 [wefers2015 §2.5.7, citing Agarwal-Burrus 1975, itself not read] |
| Mersenne number transforms, modulus 2^q − 1, q prime | N = q or 2q only | short | shifts | [wefers2015 §2.5.7] |

Fermat and Mersenne transforms were attractive in the 1970s because the twiddle multiplications are shifts, but the
transform length is tied to the word length, which excludes million-point blocks at a sensible word size
[wefers2015 §2.5.7]. Modern practice (big-integer and cryptographic libraries,
the plonky2 project per [goldilocks]) uses NTT-friendly primes p = c·2^k + 1 and 64-bit integer multiplies (e).

Cost, first as an op count (e): an NTT butterfly mod a 30-bit prime is one 64-bit integer multiply, one modular
reduction (Barrett or Montgomery: 2 more multiplies) and two add/subtract-with-correction; a complex binary64 butterfly
is 6 flops (4 with FMA) on 2-wide data. Per real sample, a three-prime NTT convolution therefore costs roughly 3
(primes) x 2 (the transforms work on real integers, no real-to-complex halving) x 2-3 (modular multiply cost) ≈ 12-18
times the flops of a real FFT convolution, but integer SIMD (AVX2 `vpmuludq`, 4 lanes of 32x32 → 64-bit) and the
absence of the complex packing recover part of it; published NTT libraries reach a few ns per butterfly on AVX2
(not verified here). The expectation from this count was 3-6x the time of the binary64 FFT convolver; the AVX2 measurement below beat it.

**Measured, scalar** (b, `scripts/ntt_conv.c`, `ntt_conv.out`): a plain scalar three-prime NTT overlap-save convolver
(radix-2, Montgomery, no SIMD, no cache blocking, CRT by 64-bit `%`) for 2^20 taps of 47-bit integers and 24-bit input
reproduces a direct `__int128` convolution bit for bit (0 of 3,073 outputs differ at K = 4,096) and runs at **137 ns
per output sample at K = 2^22 (10x real time at 705.6 kHz) and 189 ns at K = 2^21 (8x)**, one core, one channel,
against 27-30 ns for FFTW binary64 on the same block sizes (`benchmarks-measured-here.md` §2): 5-6x slower, at the
top of the estimate, with untuned code. Out of cache, one scalar NTT of 2^22 for one prime (42 ms) costs about the
same as one FFTW binary64 real transform of that size (≈ 39 ms, half of the 78 ms r2c+c2r pair in
`fft-libraries-and-large-transforms.md` §4): both are memory-bound. The 5-6x comes from the three primes (six
transforms instead of two) and the CRT (≈ 30 % of the block, 64-bit divisions), which is the cheapest place to gain. (This
program's timing run used random 47-bit taps, whose Σ|h| is far beyond the range proof below, so only its small correctness run is
evidence of exactness. The next program closes that.)

**Measured, AVX2, with the range proof** (b, `scripts/ntt_conv_avx2.c`, `.out`; written in the examination). Real taps (Kaiser(20) ×16 sinc, B = 48),
Montgomery butterflies on 8 lanes of 32 bits, vectorised Garner recombination, and the ×16 zero-stuffing exploited (the input
is transformed at its own rate and its spectrum repeated). The program computes the bound from the taps before it runs:

| | N = 2,048 | N = 2^20 |
|---|---|---|
| largest possible output, 2^23 · max branch Σ\|h_int\| | 2^72.57 | 2^73.79 |
| p0·p1·p2 / 2 | 2^85.02 | 2^85.02 |
| spare | 12.4 bits | 11.2 bits |

| K (N = 2^20 taps) | outputs checked against direct `__int128`, sign-matched full-scale input / white | block time | per output | real time at 705.6 kHz |
|---|---|---|---|---|
| 2^21 | 0 of 401 differ / 0 of 401 | 27.5 ms | 26.2 ns | 54x |
| 2^22 | 0 of 401 differ / 0 of 401 | 65.1 ms | 20.7 ns | 68x |

(One core, one channel, machine shared with other jobs. At K = 8,192 all 6,145 outputs were checked, also with no difference.) The
sign-matched input drives an output to exactly the computed maximum, so the range proof is tested at its limit, not only on
noise. Word sizes inside: residues < 2^30, Montgomery products < 2^62 in 64-bit lanes, the recombined value in 128 bits. The
primes limit the transform length to 2^23 (998244353 = 119·2^23 + 1); beyond that another prime is needed.

**Reading** (e, f): exactness is close to free. The binary64 FFTW convolver takes 27-30 ns per output without and 17 ns with
the same zero-stuffing trick (`partitioned-convolution-engineering.md` §3), so the exact one costs about 1.2-1.5x.

## 4. Coefficient quantisation: the law, measured

Rounding each tap to a grid of step Δ = 2^-B adds an error filter `q_n` of i.i.d.-like uniform values (variance
Δ²/12), so the response error `E(ω) = Σ q_n e^{-jωn}` has mean power `N Δ²/12` at every frequency (a): a flat floor
`Δ √N/√12` relative to unit tap scale. For an interpolator of gain L, divide by L to quote it re passband.
`scripts/coef_quant.py` (`coef_quant.out`), Kaiser(20) x16 sinc, floor = rms of |H| over the stopband:

| B (fraction bits) | N = 2^16 measured / law | N = 2^20 measured / law | N = 2^20 max |
|---|---|---|---|
| 16 | −85.4 / −83.0 | −75.4 / −71.0 | −40.5 |
| 24 | −131.9 / −131.2 | −120.6 / −119.2 | −93.9 |
| 32 | −179.5 / −179.4 | −167.7 / −167.3 | −146.9 |
| 36 | −203.5 / −203.5 | −191.5 / −191.4 | −173.7 |
| 40 | −227.5 / −227.5 | −215.5 / −215.5 | −200.3 |
| 44 | −244.1 / −251.6 | −239.6 / −239.6 | −225.5 |
| binary32 taps (relative rounding) | −166.0 (max −158.8) | −167.3 (max −156.7) | |

(dB re passband; the unquantised designs' own floors are −245 and −269 dB.) Readings (e): the law holds to 0.1 dB
wherever the quantisation dominates; the **peak** floor is 15-25 dB above the rms (and at low B the tails round to
zero, which makes the peak much worse: −40 dB at 16 bits); each extra bit buys 6.02 dB and each 4x in N costs 6 dB.
Rule: `B ≥ (A_rms + 10 log10(N/12) − 20 log10 L)/6.02` for an rms floor A_rms dB, plus about 3-4 bits for the peak.
For a million taps at −220 dB peak: B ≈ 44.

## 5. Order-independent floating point: ReproBLAS and fixed-lane reductions

A middle way between exact integers and plain floating point: summation algorithms whose result does not depend on
the order of the summands. Ahrens, Nguyen and Demmel's indexed sums pre-round every summand to a fixed set of bins
determined by the data's maximum exponent, so partial sums can be combined in any order and give identical bits; cost
7 additions per element with a 6-word accumulator, and 3.3-4.2x the time of MKL's `ddot` for n = 2^10-2^12
[ahrens2015, abstract, §6]. For a direct-form FIR this would make the output independent of SIMD width and threading.
It does not help an FFT, whose operation order is fixed by the algorithm, not by a reduction. The cheaper practical
alternative PAPER recommends is to fix the lane count and reduction tree in code [paper-D §10]; that is reproducible
across runs on the same code, not across different vector widths (f).

## 6. Exact convolution with a floating-point FFT (limb splitting)

A binary64 FFT can produce exact integer convolutions if every result is far enough from a rounding boundary: split
the operands into limbs of b bits, convolve limb pairs by FFT, round each result to the nearest integer, recombine
(e; the standard technique of floating-point big-integer multiplication). The rounding is safe if the FFT's absolute
error stays below 1/2, i.e. roughly `2^{2b} · K · 2^-53 · C√log2 K < 1/2` for the worst limb result: with K = 2^22,
2b + 22 + 2.2 + a few bits of safety ≤ 53 gives b ≤ 13. 24-bit audio is 2 limbs; taps at B = 44 are 4 limbs; 8 limb
products (some can be merged by linearity: 2 forward input FFTs, 4 tap spectra precomputed, 2 x 4 products summed
into 5 output sequences by weight, 5 inverse FFTs) cost about 3-4x a single binary64 convolution, comparable to the
NTT. The rigorous bound needed to make this provably exact is Percival's (`fft-and-convolution-error.md` §4), which was derived for this very use; at
K = 2^22 its worst case (≈ 262 u·‖x‖‖y‖) is what sets the limb size, not the typical error used above, so a proven design needs somewhat smaller
limbs. The NTT is
simpler to prove correct; the limb-split FFT reuses an existing fast FFT (f).

## 7. Fixed point on FPGAs, and noise-shaped coefficients

FPGA upsamplers are fixed point. A Xilinx 7-series DSP48E1 slice multiplies 25 x 18 bits into a 48-bit accumulator
[ug479]; wider words take several slices. The
published facts: the M Scaler runs "528 [of 740 DSP cores] in parallel at 16Fs and a bit depth of 56"
[stereophile-mscaler]; the Quartet's coefficients are "calculated to 64 digits accuracy, then aggressively noise
shaped to preserve accuracy", "direct implementation, not through ... FFT convolution", 3,700 DSP cores in five
XC7A200T FPGAs [watts-headfi-quartet] (c). Arithmetic check (e): 1,015,808 taps at 16x is 63,488 MACs per output,
44.8 GMAC/s per channel at 705.6 kHz, 89.6 GMAC/s stereo; over 528 slices that is 170 M MAC/s per slice, i.e. one MAC
per clock at about 170 MHz (the 7-series DSP48E1 runs several hundred MHz), consistent with a single direct-form stage.

What noise-shaping coefficient quantisation can buy (e): the error filter `q_n` can be shaped along n by error
feedback, `q = NTF * w` with w white, moving the response error from the stopband into the passband, where a small
ripple is harmless. But the Gerzon-Craven theorem (dsp-06 §3 [dsp06]) holds for this sequence too: for a monic
minimum-phase NTF the average of `log|NTF|` over frequency is zero. For a 16x interpolator the passband is 1/16 of the
band, so pushing the error up by G dB in the passband lowers the stopband by only G/15 dB on average: +150 dB of
passband error buys about 10 dB of stopband. For a 2x half-band stage the trade is close to 1:1 and worthwhile. Our
reading: in a 16x single stage, coefficient noise shaping is a few-dB refinement; in a cascade of 2x stages ("four
filter stages", per Watts) it is a real tool (f). Our law in §4 shows why it is needed at all: at 1M taps, 24-25-bit
multiplier inputs would give a −120 dB stopband floor, so a fixed-point design must use multi-slice products or
shaping or both.

## 8. A design: an exact convolver for our chain

(f, a proposal with the numbers above.)
- Input: 24-bit integers (or 32-bit, adding 8 bits to the bound). Taps: the double-precision design rounded once to
  B = 44-48 fraction bits (stopband rms floor −240 dB at B = 44, −264 dB at B = 48, for 2^20 taps; B = 48 matches
  the double design's own −265 dB-class floor, B = 44 leaves the response unchanged down to about −225 dB peak).
  The exact result then needs 71-75 bits with sign: three 30-bit primes (≈ 86 bits) suffice with 11 bits to spare (§3).
- Transform: NTT over three 30-bit primes (or one 64-bit prime plus one 30-bit prime) of length 2^22 (overlap-save
  blocks of 3·2^20 outputs) or a partitioned variant; CRT to an exact integer of ≤ 75 bits; one rounding to the output
  format, specified bit for bit.
- Property: identical output on every platform and thread count, verifiable against a slow exact reference at any
  point; the convolver drops out of the bit-exactness problem entirely, leaving only the (separately specified)
  noise shaper.
- Test: the exact NTT in `scripts/fft_conv_error.py` is a reference at 2^22, and `scripts/ntt_conv_avx2.c` (§3) is a
  working C convolver: exact, range-proved, 54-68x real time per channel per core. Left to gain: a cache-blocked (four-step) NTT.
- What it does **not** do: match HQPlayer's own bits. HQPlayer works in double precision, by its designer's word [dsp09; laako-roon-2022-04-13]; the exact
  convolver is for our own filters, or for proving that a binary64 implementation is within its error bound.

## 9. Limits

- The limb-split FFT's cost is an op count; the NTT's is measured, on one machine and under other jobs' load.
- At N = 2^20 the exactness check covers 401 outputs per case (a direct 128-bit sum per output); the small size is checked in full.
- The Watts and Stereophile figures are vendor and press statements.
