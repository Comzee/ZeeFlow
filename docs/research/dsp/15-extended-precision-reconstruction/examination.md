# Examination of topic 15

**In five lines.** The main judgements stand: the author's figures are sound as arithmetic, and no such precision changes a recording. The centre of the topic has moved: the "−990 dB" is an unconfirmed recollection, and his final scorecard shows −665.30 dBFS in all, −900.56 for the filter design alone. A small-scale build reproduces that total within 0.5 dB
and shows that it is the rounding of the input and output samples. Eleven explanations, figures or credits in the first version were wrong or over-stated and are corrected. Thirteen programs were added. The formats behind the scorecard remain inferred.

Contents: 1 wrong or over-stated, and corrected · 2 missing or thin, and added · 3 re-run · 4 claims checked against their sources · 5 the scorecard and the −990 dB figure · 6 for other topics · 7 what was changed · 8 what could not be settled

## 1. Wrong or over-stated, and corrected

| # | first version | finding | evidence |
|---|---|---|---|
| 1 | the 5 to 12 dB between the length law and his −330 dB filters is tap rounding | **wrong.** He used one β = 36.03125 for all lengths, which fixes about −331 dB. Rounding costs 1 to 3 dB | `tap_rounding.py` |
| 2 | replicas agree "within 1 to 10 dB" | **unlike things compared:** a five-tone rms over 32 outputs against his worst case. Worst case against worst case, both readings of his word lengths bracket his figure within 2.4 to 3.9 dB | `ladder_check.c` |
| 3 | "two more 22-bit digits per word" would give −990 | **wrong.** 176-bit words have a rounding floor near −1040; −990 would then be the filter's own error | the same |
| 4 | a recorded input leaves −148.3 dB (24-bit) and −100.2 (16-bit) | single undithered draws. Theory and 14 signals: −149.3 and −101.1 without dither, **−144.5 and −96.3 with TPDF** | the same |
| 5 | judged against the words themselves, "at best −181 dB" | **over-stated.** It is set by the band edge, 3 dB per doubling of length: −169 to −193 dB for his 4,097 taps to a million | `words_limits.py` |
| 6 | an 84th-order shaper needs 512-bit arithmetic | true only of the direct form. A cascade of second-order sections reaches the same −1040.6 dB in 212 bits; at order 16 a cascade in 53 bits gives −350 against −265 | `shaper_check.c` |
| 7 | contraction into FMA breaks the error-free transformations | **not reproduced** in a million pairs with three compiler settings. Kept as a precaution for bit-identical builds | `contract.c` |
| 8 | the big-integer filter is 2.9 to 3.7 times faster than real time | without rounding and interleaving. The whole filter: 2.7 to 3.5 times, one channel, quiet machine; 1.2 to 2.9 under load | `kronecker_full.c` |
| 9 | exact products by splitting are due to Ozaki et al. 2012 (marked unverified) | earlier: FFLAS/FFPACK, from 2002, with the same 2^53 condition | [fflas] |
| 10 | eprint 2018/335 is by Gueron and Krasnov, on multiplication | it is Drucker and Gueron, on squaring, with instruction counts and no speeds | [drucker-gueron] |
| 11 | "the fragments show no shaper" as an argument | his player has one ("Deep", at 705.6 or 768 kHz) | [screens-items] |

## 2. Missing or thin, and added

- **The final scorecard,** term by term, with formats, design law, feasibility and a small-scale build (`the-salvaged-ladder.md` §4.1). The first version treated word length as one number for the whole pipeline; samples, taps and sums each have their own floor.
- **Further routes to −990:** 50-digit decimal arithmetic (−976.7 and −997.5), a filter sized for the figure with any wider word (−994.7), 20·log10 of a power, full scale against signal level.
- **The recording claim made precise,** with three objections answered: dither, wider input formats, volume before the filter (`what-precision-buys-a-filter.md` §1).
- **Every other checkable fragment figure,** with its computation (`the-salvaged-ladder.md` §12). None contradicts theory.
- **Why timing reads 38 or 67 dB worse** than the waveform in different rows: input error is band-limited, output error is white (§5 there).
- **Literature:** the 2023 Acta Numerica survey, Dekker's paper, Kulisch and Snyder, Ozaki 2013, FFLAS, residue-number filters (1977), 64-bit FIR code for audio processors (2005), IEEE 754-2019's augmented operations.

## 3. Re-run

- **Identical output:** `number_map`, `ntt_primes`, `ladder_replica`, `floor_demos`, `words_as_given`, `fragment_tests`, `drift`. The later claims in `fragment_tests` (half the taps, β, digit bounds, bank construction) were also checked against theory, and the limit of an all-double Kaiser kernel by separate code: −294.7 dB at 4,097 taps, against −334.1 rounded once.
- **`bench_arith`:** same errors; timings within 3.5 % between two quiet runs. The saved output had noisy MPFR rows and is replaced. The `-ffast-math` collapse is reproduced for all four kernels.
- **Phase drift:** exact rationals give −133.2 dB after an hour for 997 Hz at 705.6 kHz; other frequencies −128 to −160.
- **Not re-run:** `shaped_floor` (its result is confirmed by a separate program and by theory, −1040.6 and −1045 against its −1049.8), and dsp-10's timings.
- **Not reproduced exactly:** his peak error in index order at 1,048,577 taps (−265.9 dBFS; ours −278.0). The gain from summing inwards is: 40 dB rms here, 45 in his, 51 in dsp-10.

## 4. Claims checked against their sources

Correct as cited: the bounds from [ogita-rump-oishi], [joldes-dw], [fabiano-tw], [zhang-aiken] and [mca, Thm 3.6]; the speeds from [zhang-aiken], [hexl], [zhou-amx], [collange], [neal]; the defaults of [firpm-src], [boost-src], [mpmath-src]. The guaranteed −990 dB at about 180 bits was derived again and holds.

## 5. The scorecard and the −990 dB figure

Established: input and output rounding add up to the total; binary128 samples are excluded (they would read about −699). Inferred: two binary64 words per sample, though 109-bit fixed point fits as well; taps with about 134 fraction bits or scaled words. Unknown: the "basis recomposition" term, which speaks against a residue transform, since that would leave no error.
A direct sum is impossible in real time at this length but quite possible as a diagnostic, so the scorecard does not show that a transform was used.

During the examination the order of explanations for −990 changed twice: first "a 168-bit rung", then "three words per sample" (from the scorecard: −990.4 by rule). Since the number itself is uncertain, the second became a coincidence as likely as not, and a misremembered −900.56 the simplest reading. It is judgement, and nothing else in the topic rests on it.

## 6. For other topics

- **Topic 02:** agrees. The length law holds to 0.1 dB at the band edge in separate code. C1N there is his design. Its −318 dB correction, from this topic, is already taken in.
- **Topics 03 and 12:** his −181 dB for SoX VHQ agrees with topic 03's −180.7 dB images.
- **Topics 04 and 05:** the rule "echo = ripple − 6 dB" fits his precision equiripple filter within 1 dB; his sharp filter does 6 dB better than the rule (−82.1 against −76.2) and Kaiser designs 9 to 18 dB better on his pulse. Consistent if the rule is read as a level for energy at the band edge; not tested further.
- **Topics 06 and 07:** the precision a deep shaper needs belongs to the loop's structure; use second-order sections before wider words.
- **Topic 10:** agrees on summation order, on −310 dB for FFT convolution (he says about −300) and on exact integer convolution as the better tool. The number-theoretic transform stays faster than one big product.

## 7. What was changed

All ten documents: `the-salvaged-ladder.md` (§1-5, 11, new §4.1 and §12), `how-the-figure-arises.md` (§1, 2, 6-10), `what-precision-buys-a-filter.md` (§1, 5, 6), `what-990-db-is.md` (§2), `extended-precision-algorithms.md` (§1, 3-5, 7, 8), `integer-and-transform-arithmetic.md` (§2, 3, 7), `costs.md`, `what-it-means-for-our-chain.md`, `sources.md`, [still to read](../still-to-read.md), and the README.
New: this file and thirteen programs with outputs in `scripts/`. Corrected statements say what they replaced where the old one mattered.

## 8. What could not be settled

1. Whether any run read −990 dB, and the scorecard's formats, band edge, convolution method and "effective basis recomposition". The two result files it names would show them.
2. Whether his "66-bit" and "128-bit" words count the sign.
3. His index-order peak at a million taps (12 dB above ours), the 686 ns shift of a burst (P27), and how many samples lie behind the eight changed codes (P69).
4. His costs on Apple's matrix unit, AVX-512 IFMA speeds, and the seven-prime transform's real speed (an estimate).
5. Whether another resampler claims less than −800 dB; the likeliest forums are blocked.
