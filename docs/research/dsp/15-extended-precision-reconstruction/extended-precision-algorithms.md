# Extended precision from ordinary floating-point hardware

**In five lines.** A rounded sum or product has an error that is itself a floating-point number and can be computed exactly with a handful of ordinary operations. Everything in
this document is built from that: numbers stored as sums of 2, 3 or 4 doubles, sums and dot products as accurate as if done in twice or K times the precision, and sums
that are exact. It runs on every SIMD unit, needs a fused multiply-add to be cheap, and breaks silently under `-ffast-math` (we show it falling from −638 to −310 dB). For a FIR filter
with binary64 taps the compensated dot product is the useful member; triple-double is the cheapest *floating* route towards −990 dB, and stops at −957.

Contents: 1 error-free transformations · 2 expansions: Priest and Shewchuk · 3 double-, triple- and quad-word arithmetic · 4 compensated sums and dot products · 5 correctly rounded and exact sums ·
6 reproducible sums · 7 what breaks it · 8 multiple precision in software: GMP and MPFR

Topic 10 already measures naive, Kahan, Neumaier, pairwise and Dot2 sums on long filters (`../10-numerics-realtime-implementation/summation-and-dot-product-error.md`). Those numbers are not repeated here.
Notation: ∘(·) is a rounded operation, u = 2^−p, p = 53. Costs count floating-point operations.

## 1. Error-free transformations

| name | computes | condition | operations |
|---|---|---|---|
| Fast2Sum (Møller 1965, Dekker 1971) | s = ∘(a+b), e = b − (s − a); s + e = a + b exactly | \|a\| ≥ \|b\|, round to nearest, base 2 or 3 | 3 |
| TwoSum (Møller 1965, Knuth 1969) | the same without the condition | none | 6 |
| Split (Veltkamp) | a = a_h + a_l, each at most 26 bits, by multiplying with 2^27 + 1 | no overflow (\|a\| below about 2^996) | 4 |
| TwoProduct (Dekker, Veltkamp) | p = ∘(ab), e with p + e = ab exactly | no underflow of e | 17 |
| TwoProduct with FMA | p = ∘(ab), e = fma(a, b, −p) | the same | 2 |

[ogita-rump-oishi; fabiano-tw; shewchuk; dekker1971, Thm 4.7; boldo-acta §4.2] Dekker's own paper credits Møller and Kahan (both 1965), Babuška and Knuth for the earlier steps [dekker1971]. *Why TwoSum works, in one line:* v = ∘(s − a) is the part of b that reached s, so b − v is what b lost and a − (s − v) is what a lost; both are exact, and their sum is
representable because the error of a round-to-nearest addition always fits in p bits. The FMA is what makes the family practical: it cuts the exact product from 17 operations to 2. It needs hardware with FMA (x86 since Haswell and Piledriver, every ARMv8). The FMA product is exact in *any* rounding mode, the sums only in round-to-nearest [boldo-acta §4.2.2].

**IEEE 754-2019 recommends these as operations** (augmentedAddition, augmentedSubtraction, augmentedMultiplication), with ties rounded towards zero so that reproducible sums can be built from them. As of 2023 no commercial processor had them in hardware [boldo-acta §4.2.3].

## 2. Expansions: Priest and Shewchuk

An *expansion* is an unevaluated sum of floating-point numbers that do not overlap, ordered by size. Priest gave the first general algorithms for add and multiply on arbitrary-length expansions, under weak assumptions
about the machine arithmetic [priest1991]. Shewchuk assumed IEEE round-to-even and got simpler ones without renormalisation at every step: Grow-Expansion adds one number to an m-term expansion with m TwoSums (his Theorem 10), Expansion-Sum
adds two expansions (Theorem 12), Fast-Expansion-Sum does it by merging (Theorem 13, which needs round-to-even) [shewchuk]. His main idea for geometry carries over to filters: compute the
cheap approximation with an error bound, and go further only when the bound does not settle the answer.

## 3. Double-, triple- and quad-word arithmetic

Fix the length at 2, 3 or 4 words, and the arithmetic has a fixed cost.

| | words | bits | u (dB) | proven relative error, add | multiply |
|---|---|---|---|---|---|
| double-word | 2 | 106 | −638 | 3u² + O(u³) for the accurate version | 5u² for the FMA variant (improved proof, 2022); up to 7u² in the original analysis |
| triple-word | 3 | 159 | −957 | O(u³) | 28u³ + 107u⁴ (accurate), 44u³ + 176u⁴ (fast) |
| quad-word | 4 | 212 | −1276 | 2^(−4p+3) (branch-free) | 2^(−4p+8) |

[joldes-dw Thm 3.1, 5.1, 5.3, 5.4; boldo-acta §5.1; fabiano-tw Table 1; zhang-aiken]

- **The sloppy double-word addition has no relative error bound when the signs differ.** Joldes, Muller and Popescu give a pair whose exact sum is 2^−2p and whose computed sum is zero [joldes-dw]; with equal signs the bound is the same 3u² [boldo-acta §5.1]. A sinc filter
  alternates in sign, so use the accurate version, or a compensated dot product, whose bound does not depend on this.
- **QD** (Hida, Li, Bailey 2001) made double- and quad-double usable; the authors say the algorithms are fast "at the cost of generality and unproven correctness", and that a quad-double cannot be made by nesting double-doubles [hida-arith15].
- **CAMPARY** (Joldes, Muller, Popescu, Tucker) targets GPUs, with two levels: certified algorithms and quick-and-dirty ones without proven bounds [campary].
- **Branch-free networks** (Zhang and Aiken, SC 2025) are the current state of the art: fixed sequences of TwoSum, Fast2Sum and TwoProduct found by search and verified by computer proof for all inputs inside the exponent range. With p = 53 the error
  bounds are 2^−(2p−1), 2^−(3p−3), 2^−(4p−3) for addition and 2^−(2p−3), 2^−(3p−6), 2^−(4p−8) for multiplication. No branches means they vectorise; speeds are in `costs.md` §2. Kouya (2026) confirms the pattern in matrix code: triple and
  quad precision gain 1.2 to 2.0 times, double-double loses slightly [kouya-2026].

*For −990 dB:* three words stop at −957 in u; a 60,019-tap filter in 159-bit arithmetic read −940 dBFS in index order and −966 summed inwards (computed here). It takes a fourth word, or wide integers, **if the sum itself is done in the format**. Three words for the *samples* are enough: with exact taps and sums, input and output in three words gave −993.4 dBFS (`scripts/words_ladder.py`).

## 4. Compensated sums and dot products

`Dot2` runs an ordinary dot product, collects the error of every product and every addition with TwoProduct and TwoSum, and adds the collected errors at the end. Ogita, Rump and Oishi prove

    |Dot2(x,y) − xᵀy|  ≤  u·|xᵀy| + γ_n²·|x|ᵀ|y|,      γ_n = n·u/(1 − n·u)

so the result is as good as computing in doubled precision and rounding once. `DotK` repeats the error-free vector transformation K − 1 times and gives the K-fold version, |DotK − xᵀy| ≤ (u + 2γ²₍₄ₙ₋₂₎)·|xᵀy| + γ^K₍₄ₙ₋₂₎·|x|ᵀ|y| [ogita-rump-oishi, Prop. 5.5, 5.11]. Three consequences:

1. **The result is still one double.** Dot2 on binary64 taps cannot beat one final rounding (about −319 dB) unless the error word is kept too, and even then the taps' own rounding remains: we measured −369.5 dB against the unrounded taps, identical to a fully exact sum.
   A −990 dB floor needs wide taps, not only a better sum.
2. **It is the cheapest insurance there is:** 2.6 times a plain AVX2 dot product in cache here, and probably little when memory bandwidth is the limit (not measured).
3. **Summing from the outer taps inwards does most of the job for a sinc**, free (dsp-10 §3-4; the salvaged project found the same, P30).

## 5. Correctly rounded and exact sums

- **AccSum** (Rump, Ogita, Oishi 2008) splits the summands against a power of two larger than the sum, adds the leading parts exactly, and repeats until the rest cannot change the rounding. The result is faithful (one of the two neighbours of
  the exact sum) for any condition number, with ordinary additions and no access to exponents [rump-accsum].
- **The Kulisch accumulator** is a fixed-point register wide enough for every binary64 product: 2·e_max + 2·|e_min| + 2·53 bits and some guard bits, 4,288 in all, enough for 2^88 additions [kulisch-snyder; collange]. Every product is added without error and the sum is rounded once.
- **Neal's superaccumulators** (2015) sum doubles exactly on a 64-bit CPU: the small one has 67 overlapping 64-bit chunks, the large one 4,096, one per exponent-and-sign value. Long sums take less than twice the time of the plain ordered sum [neal].
  Our own plain scalar version of the idea for a dot product cost 2.4 ns per tap, 30 times AVX2 binary64 (`costs.md` §1): the published speed needs the care he describes, and sums rather than products.
- **MPFR** has `mpfr_sum` and `mpfr_dot`, correctly rounded for any input [mpfr-src].

An exact sum of binary64 products is exact *for the rounded taps*. Its place is testing and reproducibility, not a lower floor.

## 6. Reproducible sums

Addition in floating point is not associative, so a change of SIMD width, thread count or block size changes the last bits. Two cures: fix the order for ever, or make the result independent of it. ExBLAS combines
short floating-point expansions with a superaccumulator and reports correctly rounded, reproducible sums at 8 to 9 % over the ordinary parallel sum on 64 processes for large data; it measured the one-reduction ReproBLAS sum at 20.6 % over [collange]. Both figures are for out-of-cache sums, where
memory is the limit. Integer arithmetic is reproducible for nothing, which is why dsp-10's NTT convolver is the better tool for us (`what-it-means-for-our-chain.md`).

## 7. What breaks it

1. **`-ffast-math`, `-fassociative-math`, `-Ofast`.** The compiler sees that `(a − (s − v)) + (b − v)` is algebraically zero and deletes it. The same source file built both ways (computed here, `scripts/bench_arith.c`):

   | kernel | strict, dB | `-ffast-math`, dB |
   |---|---|---|
   | Dot2 | −369.5 | −319.9 |
   | double-double | −637.9 | −310.4 |
   | triple-double | −954.5 | −308.2 |
   | quad-double | −1299.2 | −310.4 |

   Everything collapses to binary64, runs 2 to 11 times faster, and gives no warning. Test for it at run time: `TwoSum(1, 2^-60)` must return a non-zero error.
2. **Contraction into FMA** is a precaution, not a demonstrated failure. GCC contracts by default outside ISO mode, and the first version of this list said that it breaks the algorithms. The examination could not reproduce that: over a million random pairs TwoSum, Dekker's product and the FMA product had no wrong error term with GCC's default, with `-std=c11` or with `-ffp-contract=off`
   (computed here, `scripts/contract.c`). It can change *results* between builds, so `-ffp-contract=off` with hand-written FMAs is still right where bits must match.
3. **x87.** The same test with `-mfpmath=387`: TwoSum wrong in 94 % of pairs, Dekker's product in all but four of a million; `-ffast-math` on SSE broke TwoSum in 94 %. The 80-bit registers round twice, once to 64 bits and once on storing; TwoSum's proof assumes a single rounding, and values change when the compiler spills them. As a format of its own, x87 with 80-bit taps gave −378 dB at 7.8 times the AVX2 cost.
4. **Flush-to-zero.** Error terms are the smallest numbers around. With taps down to 10^−50 of full scale, a triple-double's third word is near 10^−82: safe in binary64, fatal in binary32, whose range ends near 10^−45.
5. **Rounding modes other than nearest:** TwoSum's error may then not be representable.
6. **Decimal or double literals.** π, window coefficients or `sin()` taken in binary64 cap the whole pipeline at −320 dB whatever follows.

## 8. Multiple precision in software: GMP and MPFR

- **GMP** multiplies n-limb integers by schoolbook, Karatsuba, Toom-Cook (four sizes) and, for operands above 3,000 to 10,000 limbs, a Schönhage-Strassen FFT modulo 2^N + 1, with thresholds tuned per CPU [gmp-manual §15.1]. At 3 limbs only the schoolbook base case matters.
- **MPFR** adds correct rounding: every result is the exact value rounded once, on every machine. For up to 3 limbs `mpfr_mul` has special code; above, it tries a short product (Mulders) that computes only the high part, and falls back to the full product when the rounding cannot be decided [mpfr-src; mpfr-rr].
  That makes it the natural *reference*. At 165 to 169 bits a multiply and add cost 30 ns here, 380 times one AVX2 tap; most of it is per-call bookkeeping, since 53 bits cost 24 ns.
- **Arb / FLINT** carry an error radius with each number, so that a result comes with a proof [arb].
