# Wide integers, exact digits and number-theoretic transforms

**In five lines.** A filter is a sum of products, and with integers a sum of products can be exact. Three routes were built or timed here: multi-limb integers with carry chains, taps cut into small digits that ordinary floating-point
hardware multiplies without error, and one huge integer product per phase (Kronecker substitution). A fourth, the multi-prime number-theoretic transform, is topic 10's convolver with more primes, and is the fastest: about seven 30-bit primes carry 24-bit
input times 168-bit taps exactly. All four are bit-identical on every machine. For −990 dB, integers beat floating-point expansions, because audio input is short.

Contents: 1 multi-limb integers on x86 · 2 AVX-512 IFMA · 3 exact digits in binary64 and on matrix hardware · 4 number-theoretic transforms · 5 how many primes · 6 modular reduction: Montgomery, Barrett, floating point · 7 one big product: Kronecker
substitution · 8 the asymptotic champions

## 1. Multi-limb integers on x86

A W-limb by W-limb schoolbook product takes W² 64 × 64 → 128-bit multiplications plus carries. The carries are the difficulty: classic `MUL` and `ADD/ADC` share one carry flag. `MULX` multiplies without touching flags, and `ADCX` and `ADOX` use the carry and the
overflow flag separately, so **two independent carry chains** can be interleaved with the multiplications [intel-adx]. SIMD units have no carry flag at all, so vector code uses *redundant* limbs: fewer bits per lane than the lane holds, with carries settled at the end [vdh-amx].

**An audio filter does not need the full product.** The input is 24 bits, one limb. One output is a sum of 1 × W-limb products, W multiplications per tap, accumulated in W + 1 limbs. Measured here:

| exact integer kernel, scalar with carry chains | ns per tap | error against unrounded taps |
|---|---|---|
| 24-bit input × 126-fraction-bit taps (2 limbs) | 1.48 | −725 dB |
| **24-bit input × 190-fraction-bit taps (3 limbs)** | **1.62** | **−1114 dB** |
| 24-bit input × 254-fraction-bit taps (4 limbs) | 2.21 | −1500 dB |
| 191 × 191 bits, full product | 7.32 | −1140 dB |

So the cheapest scalar way past −990 dB costs 20 times a vectorised binary64 tap, less than triple-double (32 times), which does not reach it.

## 2. AVX-512 IFMA

`VPMADD52LUQ` and `VPMADD52HUQ` multiply 52-bit limbs in eight lanes and add the low or the high 52 bits of the product to a 64-bit accumulator, leaving 12 spare bits for carries. Van der Hoeven and Mezzarobba compare naive, Karatsuba and residue (CRT) methods for matrices of 8- to 800-bit integers with IFMA and with
Intel's AMX tiles, and come near the hardware peak [vdh-amx]. Intel's HEXL library reports up to 7.2 times over compiled C++ for a single-threaded NTT with IFMA [hexl]. For modular squaring Drucker and Gueron (2018) give instruction counts and no timings, since no processor had the instructions when they wrote [drucker-gueron]. Our machine (Alder Lake, AVX-512 absent) cannot run it, so there is no own measurement.

## 3. Exact digits in binary64 and on matrix hardware

Cut each tap into digits of d bits and each sample into digits of e bits. Every product is an integer of at most d + e bits, and a sum of n of them stays exact in binary64 while

    max|x-digit| · Σ|h-digit|  <  2^53       (the sum over the taps of one phase)

Each digit pair is then one ordinary, fully vectorised dot product, and the results are recombined with shifts in integer arithmetic. **Who did it first (corrected).** Dumas, Giorgi and Pernet's FFLAS (from 2002; ACM TOMS 2008) computes exact integer matrix products through floating-point BLAS under the condition λ·(p − 1)² < 2^53 for sums of λ products, and notes that digits centred on zero gain a factor of 2 [fflas, §2.1.2 and eq. 1]:
the bound above, for one digit. Splitting *floating-point* matrices into parts whose products are error-free is by Ozaki, Ogita, Oishi and Rump (2012), restated in their open 2013 paper [ozaki2013]; a similar split
serves Rump's AccSum [rump-accsum]. The salvaged project applied it to a polyphase filter with 22-bit digits, bounded each coefficient column, and ran it on the Apple matrix unit (P59-P61).

Why it is good engineering:
- it uses the fastest hardware there is for multiply-adds. One such unit was measured at 417 GFLOP/s in binary64 on an M2 Pro [zhou-amx, Table 4.3];
- the proof is one inequality per column, checked when the taps are built;
- the output is the exact integer, so it is reproducible.

**Exact or wide filtering is old in signal processing.** Residue number systems, a transform-free relative of §4, were used for a correlator by Cheney and for FIR filters by Jenkins and Leon in 1977 [jenkins]. Analog Devices published 64-bit fixed-point FIR code for its audio processors in 2005, at 4 cycles per tap against 1 [adi-ee270].

Our AVX2 version (24-bit samples, 8 digits of 21 bits, 4,096 taps) costs 0.63 ns per tap, **8 times plain binary64, exactly one dot product per digit**. A first version failed its own bound (2^53.94); splitting each sum in two brought it to 2^52.94, and the recombined value then equals a
GMP integer sum of the same taps bit for bit. The first version gave the same −976.4 dB, which shows why the bound has to be proven and not inferred from a good result. How far 22-bit digits go (2,048 products by counting, about 4,096 taps per phase by the column bound) and a tested −990 dB case are in `the-salvaged-ladder.md` §8.

## 4. Number-theoretic transforms

An FFT needs only a root of unity of the right order. In the integers modulo a prime p = c·2^k + 1 there is one of order 2^k, every operation is exact, and the convolution theorem holds modulo p. If the true result is smaller than p/2 in magnitude it is recovered exactly; if not, several primes are used and
the Chinese remainder theorem joins the residues. Topic 10 built this: three 30-bit primes, 24-bit input, 48-bit taps, 21 to 26 ns per output with AVX2, 1.2 to 1.5 times the binary64 FFT convolver (`../10-numerics-realtime-implementation/exact-and-extended-arithmetic.md` §3).

Practice elsewhere: y-cruncher's author calls floating-point FFTs the fastest in raw computation, NTTs about ten times slower but lighter on memory, so that huge products favour them [ycruncher]. FLINT's `fft_small` runs NTTs on primes of up to 50 bits **in doubles with FMA**, and is over 3 times as fast as GMP for huge
operands on one core and up to 10 times with 8 [flint-fft]; its polynomial product is a direct multimodular one with up to eight such primes, which is exactly the convolver of §5 [flint-choosing]. Harvey's lazy reductions (values kept in [0, 4p) between butterflies) are the standard trick for fast word-sized NTTs [harvey-ntt].

## 5. How many primes (computed here, `scripts/ntt_primes.py`)

Bits needed = input bits − 1 + tap fraction bits + log2 of the largest per-phase Σ|h| (8.7 used) + 1 for the sign.

| input × taps | bits | 30-bit primes, length 2^23 | 50-bit primes, length 2^24 |
|---|---|---|---|
| 24 × 48 (topic 10) | 75.1 | 3 | 2 |
| 24 × 128 | 155.1 | 6 | 4 |
| **24 × 168** | **195.1** | **7** | **4** |
| 24 × 256 | 283.1 | not enough such primes | 6 |
| 128 × 128 | 259.1 | 9 | 6 |
| 168 × 168 | 339.1 | not enough such primes | 7 |

The transforms scale with the number of primes, so seven primes should cost 7/3 of topic 10's 21-26 ns, **about 50 to 60 ns per output, some 25 times faster than real time at 705.6 kHz** (inferred, not built). A convolver exact to −990 dB is thus affordable; whether it is useful is another matter.

## 6. Modular reduction

- **Montgomery** multiplies by a precomputed inverse of p modulo the word size and shifts; no division, values stay in a scaled form.
- **Barrett** estimates the quotient from a precomputed 1/p; Shoup's variant for a known multiplier (a twiddle factor) needs one high and two low products. This is the usual NTT butterfly [harvey-ntt].
- **In floating point:** h = ∘(xy), l = fma(x, y, −h), c = floor(h/p), d = fma(−c, p, h), result d + l, corrected by ±p. It works for p up to about 50 bits and uses only FP units [vdh-simd, Function 16]; it is what FLINT uses.

## 7. One big product: Kronecker substitution

Write the samples and taps as the digits of two huge integers in base 2^256; their product holds every output in its own 256-bit field, provided the fields cannot overflow [mca §1.3]. This reduces a filter phase to a single library call. Built here with GMP (`scripts/kronecker_conv.c`, 771 taps per phase, 168 fraction bits, 24-bit input):

| inputs per block | ns per output | against real time, 705.6 kHz, one core, one channel |
|---|---|---|
| 4,096 (93 ms) | 520-526 | 2.7 times faster |
| 16,384 (372 ms) | 425-467 | 3.0-3.3 |
| 65,536 (1.5 s) | 406-430 | 3.3-3.5 |

These are the examination's figures for a whole filter, `scripts/kronecker_full.c`: packing, product, unpacking, correct rounding and interleaving of all 16 phases, three quiet runs each. All 3,200 outputs checked per run equal the direct integer sum after rounding. The first version timed packing and product only (482, 410, 385 ns); rounding and interleaving add 10 to 17 ns.
**Not counted:** the second channel, the shaper, input and output, and the latency of a block. On a busy machine the same program ran only 1.2 to 2.9 times faster than real time, so two channels on one core are not safe. **Under thirty lines of C give an exact −990 dB-class ×16 filter in real time.** It wastes space (24-bit samples in 256-bit fields), which is why the NTT is faster. The direct 3-limb kernel of §1 would
need 1.25 µs per output against 1.42 µs available: just real time.

## 8. The asymptotic champions

Schönhage and Strassen (1971): O(n log n log log n), by recursive transforms modulo 2^N + 1, used by GMP for large operands. Harvey and van der Hoeven (2021): O(n log n), conjectured best possible; their proof uses transforms in 1,729 dimensions and is not meant for practice [harvey-vdh]. At 200-bit words and 10^4 to 10^6 taps
neither is relevant: the multi-prime NTT is.
