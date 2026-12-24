# Notes to the adjustable convolver

What we derived, measured and gave up for [the convolver](convolver.md). Timings: one thread of a shared i9-12900K; single figures are good to a quarter, some only to a half.

## The transform

Take K real samples as a polynomial x(t) of degree below K, and its remainder modulo t^(K/2) − i. Since t^(K/2) then *is* i, the second half of the samples simply becomes the imaginary part of the first half: K real numbers are K/2 complex ones, without arithmetic. Its values at the K/2
points where t^(K/2) = i are a spectrum of K/2 bins, all alike. Multiplying two spectra multiplies the polynomials modulo t^K + 1: a convolution whose overhang comes back with its sign changed. Overlap-save drops the overhang, overlap-add leaves zeros so that there is none.

**Which root belongs to which block.** Write e(a) for the point at a turns on the unit circle. The transform splits t^m − e(a) into t^(m/2) − e(a/2) and t^(m/2) − e(a/2 + 1/2), and so on. Number the first block n and its halves 2n and 2n + 1. Read the 64 binary digits of n backwards, as a fraction of a turn: r(n). A digit 0 at the end
halves r(n), a 1 halves it and adds 1/2, so the rule "block n has angle r(n)" holds on every level if it holds on the first. The convolver starts at block 2, r(2) = 1/4 turn = i; an ordinary transform at block 0. All factors of one block are equal, so the inner loops look nothing up.

**Where the bins lie.** After the last level block n (counted within its level) holds the value at e(r/N), r being n with its digits reversed, N = K/2. With root 0 this is the ordinary transform but for the sign of the exponent. The last level works in groups of four bins, stored crosswise; `RealFft::places` has the rule.

One transform there and one back, fastest of several runs (`cargo run --release --example transforms 6 24`; FFTW from [our survey](../research/dsp/10-numerics-realtime-implementation/fft-libraries-and-large-transforms.md)):

| Length | Time, µs | GF/s | `realfft` | FFTW, published | Double-double, times slower | Error, 10⁻¹⁶ | `realfft` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2⁶ | 0.07 | 27 | 24 | | 7 | 1.30 | 1.66 |
| 2¹⁰ | 1.8 | 29 | 32 | 45 | 9 | 2.04 | 2.54 |
| 2¹⁴ | 37 | 31 | 27 | 34 | 9 | 2.39 | 3.60 |
| 2¹⁶ | 182 | 29 | 22 | 33 | 7 | 2.58 | 3.90 |
| 2¹⁸ | 925 | 26 | 21 | 25 | 7 | 2.73 | 4.39 |
| 2²⁰ | 5,088 | 21 | 15 | 20 | 6 | 2.90 | 4.82 |
| 2²² | 24,652 | 19 | 11 | 5.9 | 5 | 3.05 | 5.11 |
| 2²⁴ | 119,600 | 17 | 11 | 5.6 | 5 | 3.19 | 5.61 |

An exact integer transform was considered and not built: it would be a second engine, and double-double from the same source already gives correctly rounded output.

## Roots of unity

An inaccurate root spoils a transform more than anything else. So 1024 roots come from the Taylor series in double-double, and every other one is the product of at most four of them, rounded once. Angles are folded into an eighth of a turn; with 15 terms the first one left out is 2⁻¹²⁹ for the cosine and 2⁻¹³⁴ for the sine, far below the 2⁻¹⁰⁶ of
a double-double; with 13 it would be 2⁻¹⁰⁸, too close (`design/constants.py`).

## Branches

Ratio U/D, filter h. Output m is the sum over i of h[i]·x_up[mD − i], and x_up is zero unless its index is a multiple of U. With m = Uq + r and the input index Dp + s, mD − i = U(Dp + s) gives i = (q − p)UD + rD − sU, so

    y_r[q] = sum over s and j of  h[jUD + rD − sU] · x_s[q − j]

These are U·D ordinary convolutions, all at the low rate of "frames" of D inputs and U outputs. Each input phase s needs one forward transform, each output phase r one inverse, all branches together one product per bin and branch. Against one long transform the products are the same; U inverse transforms of length K replace one of length UK. That
saves 3 to 36 % of the operations; measured, 1.0 to 1.6 times in transform time, more for longer ones and higher ratios (`design/branches.py`). Also: 160/147 needs no factors 3, 5, 7; samples a downsampler drops are never computed; inverse transforms can be shared among threads.

The price comes at ratios with many branches: 160/147 has 23,520, each output costs 147 products per partition, and long transforms would only take memory. Such plans end up with transforms of 64 points.

## Memory order

For long filters the time goes into fetching numbers. The filter's spectra lie in exactly the order the multiplication reads them: group of four output phases, step of four cells (16 bins), output phase, input phase, partition. One uninterrupted read. Past input is kept in a plain stretch and moved to the front when the end is reached, sized so that this
costs about 8 copies per frame, never above 16.

## Graded plans

**Offset.** Let the smallest block be B0 and a larger stage have blocks of B. Its block of input is complete at time B. The work is cut into B/B0 slices, one per small block, the first at once; the last is done in the cycle that ends at 2B − B0, and that cycle gives out the frames from 2B − 2B0 on. So the stage may start at tap 2B − 2B0, and not before.

**Slices** are cut by estimated operations (2.1·K·log₂K for a transform, 32 per product of four bins). The estimate only decides where to pause; it cannot change the result. Busiest cycle against the mean, a million taps ×16: 1.35 with 23 ms blocks, 1.6 with 6 ms, 4.5 to 5 with 0.4 ms, because one transform is the smallest piece.

Everything runs on the calling thread. A background thread per size would even the load, but needs locks or priorities. Growth 8 is a good middle: 4 costs less on paper, 16 needs less memory.

## Measuring and choosing

`Speed::measure` times five things: a transform at every power of two; a product of four bins with the filter in 16 KB to 64 MB (the smallest value is the arithmetic, the growth is the fetching); the overhead of a sum; one tap of the plain sum; moving one sample in or out. Runs last at least 0.5 ms, at least four of them and 20 ms in total, at most 0.1 s; the
shortest counts, because other programs only add time.

The model adds these per block, the filter being fetched once per cycle and the input once per group of four output phases. A first version left out the overheads and was wrong by up to 4.9 times. Now half of 77 predictions are within 1.25 of the measurement, nine in ten within 1.6, all within 2.

The list holds the plain sum; transforms from 64 to 2²⁴ with blocks of a half, a quarter, an eighth, or all the room one partition leaves; 1 to 16 blocks per cycle; graded plans with first blocks of 16 to 65,536 and growth 2 to 16. Overlap-add is left out: same samples, about the same load. Of all plans within 10 % of the cheapest the one with the shortest wait is taken, 10 %
being about the scatter of the measurement. Spectra above 4 GB are refused; without that cap a careless plan for 160/147 asked for 6 GB.

The cheapest measured plan for other filters:

| Filter | Plan | Wait | ns per output | Filter + channel, MB |
| --- | --- | --- | --- | --- |
| 64 taps, 1:1 | `save:256:192:1` | 4.3 ms | 4.1 (plain sum: 13) | 0 |
| 65,536 taps, 1:1 | `save:262144:196608:1` | 4.5 s | 11 | 4 + 8 |
| 327,680 taps, 160/147 | `graded-save:16:8` | 53 ms | 95 | 6 + 0.1 |
| a million taps, 1/16 | `save:262144:196608:1` | 4.5 s | 203 | 36 + 94 |
| 16.8 million taps, ×16 | `save:1048576:524288:1` | 12 s | 12 | 277 + 71 |
| the same | `graded-save:1024:8` | 23 ms | 77 | |
| 16.8 million taps, 1:1 | `save:4194304:2097152:1` | 48 s | 49 | 302 + 386 |
| 4.2 million taps, 2560/147 | `save:64:52:8` | 1.4 s | 61 | 193 + 2 |

## Range of the input

A sample counts as silence if it is not a number, infinite, above 2⁶⁴ (+385 dB) or below 2⁻⁴⁰⁰ (−2408 dB). Within these limits, and with taps below 10¹⁰⁰, nothing in between can overflow, and ordinary taps cannot bring a product into the subnormal range, where processors are slow (`design/constants.py`).

## Rounding error

65,536 taps, ×16, rms / largest error in dBFS against sums without any rounding (`examples/accuracy.rs`). "Published" is one long transform of 2¹⁸ points in pocketfft, from [our survey](../research/dsp/10-numerics-realtime-implementation/fft-and-convolution-error.md).

| Input | `save:16384:8192:1` | `graded-save:64:8` | plain sum | published |
| --- | --- | --- | --- | --- |
| white noise | −314 / −302 | −315 / −302 | −320 / −307 | −311 / −297 |
| pink noise | −323 / −310 | −323 / −308 | −329 / −313 | −319 / −305 |
| constant, full scale | −307 / −294 | −308 / −295 | −315 / −313 | **−322 / −319** |
| 50 Hz square wave | −309 / −297 | −310 / −298 | −317 / −307 | −307 / −293 |
| 7 clicks | −348 / −319 | −350 / −319 | none | −340 / −310 |
| −90 dBFS noise, one click | −358 / −331 | −358 / −326 | −368 / −331 | −350 / −317 |
| worst case for one sample | −321 / −304 | −322 / −300 | −323 / −302 | −310 / −294 |

Better in every row but one: an ordinary transform puts a constant into one bin that is nearly free of rounding, and this one has no such bin.

**What an exact spectrum gains.** The taps are transformed in double-double and rounded once: 0.3 to 3.3 dB better than in double, mostly 1 to 2, for start-up time only.

**Double-double:** before the last rounding a convolution of 2048 by 2048 is 628 dB below the output. **A caution:** if the true sum lies exactly halfway between two 64-bit numbers, a double-double engine can return either neighbour. In a test made to provoke it, 4 of 476 samples were such ties. Both answers are equally near.

**A guarantee** is another matter. Percival's theorem 6.1 bounds a radix-2 transform of this kind; our survey puts such bounds near −200 dBFS for 2²⁰ to 2²⁵ points. The constant for this radix is still to be worked out.

## Dimensions

For U input-to-output numerator and D denominator the largest branch index is floor((L−1+(D−1)U)/(UD)), where L is the tap count. Count in 128 bits, as for the spectra, whose byte count is UD times the sum of transform length times partitions times number size. A cycle also holds at least the larger of U and D times the transform length times the block count in numbers. Apply the existing 4 GiB ceiling separately to that array and the spectra. A fitted plan can still be too expensive for a particular host.

The longest transform has 2²⁸ points. Limit an even cycle to that many transform points per phase, the first graded block to half that, growth to the largest next block (2²⁶), and padded phase counts to 2²⁴ as in the [everyday engine](resampling-notes.md#plan-limits). Check before multiplying. A centre outside [0,L) or any unusable tap fails preparation, even if that tap falls between the selected points.

## Aligned tails

Let c be the centre, u/d the ratio, and l the least nonnegative number that makes round(c)+l a multiple of d. Pad by l on the left. Each term now uses index jd−iu, always a multiple of gcd(u,d). Select just these taps, then divide both factors by that divisor. Retain the fractional delay from the original c. Reducing **before** padding could select the wrong taps.

From n samples the player needs ceil(nu/d) results after dropping (round(c)+l)/d. With m still to deliver or skip, ceil(md/u) zero inputs suffice apart from a partly filled block. Feed up to 1,024 at a time as in the everyday engine and check again. Remove the excess of the last block and restart. This avoids asking the caller to store the rest of a long causal tail.

## Tuning values

Each was tried by building the crate with other values.

| Value | Tried | Result |
| --- | --- | --- |
| `LEAF` 128, cells finished level by level | 64 to 8192 | within about 10 % |
| `STEP` 4, cells multiplied together | 1, 2, 4, 8 | 13.2, 12.2, 11.3, 11.0 ns; 1 and 2 are slower everywhere |
| `RUN` 32, products before a sum is put aside | 8, 32, 128, all | 2048 partitions: −309, −311, −309, −299 dBFS; no cost |
| `TILE` 32, frames sorted at a time | 8 to all | up to 1.4 times faster than all, for the longest blocks |
| `STRETCH` 128, plain sum without splitting | 32 to 4096 | −320, −320, −318, −310 dBFS; no cost |
| `LOOKS` 2000, before a helper sleeps | 1 to 20,000 | no difference that can be measured |

With the slow path forced (no AVX2, no FMA) six cases in both precisions gave the same bits as the fast one. A trap for whoever changes the code: closures passed to `array::from_fn` or `map` were compiled outside the AVX2 function at first, and one pass became three times slower. Use plain loops and `#[inline(always)]` functions there.

## Not taken

- **Transforms of any length**, by Bluestein's identity 2jk = j² + k² − (j − k)². A convolver chooses its lengths, and powers of two are enough.
- **A transform longer than needed**: more work per block, for a little less rounding.

## Remarks on public claims

- **"Overlap-add consumes less CPU power"** than overlap-save (HQPlayer's [manual 5.7.3](https://cdn.head-fi.org/a/12503835.pdf), section 6; the [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, p. 43, also calls it the lighter one). With equal lengths both need the same transforms and products. We found the two equal or overlap-save ahead at most lengths. A difference can come from an engine that uses different lengths for the two; the methods themselves cost the same.
- **"Processing more blocks at once reduces overhead … fewer blocks at once helps keeping most of the data in CPU cache"** (the same manual 6.3.0, p. 39): confirmed, up to 4 times with many short partitions, next to nothing with few long ones.
