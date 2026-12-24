# Notes to the resampling engine

What we measured, derived, tried and gave up, as far as it is not on [the page](resampling.md). All timings: one thread of a shared i9-12900K, 30 % and more apart between runs.

## The light filter: how many taps

Error in dB of the hardest phase (half a sample) over 0 to the edge, for K taps per output (`light_filter_study.py`, 60 digits). A is the oversampling of the first stage, the edge a share of the source rate.

| K | Kaiser, best beta | Lagrange | exact at Chebyshev points | the same, A = 8, edge 0.5 | A = 16, edge 1 |
| --- | --- | --- | --- | --- | --- |
| 8 | −82 | −78 | −117 | −166 | −166 |
| 12 | −125 | −113 | −174 | −248 | −248 |
| 14 | −144 | −130 | −203 | −289 | −289 |
| **16** | −161 | −147 | **−231** | −330 | −330 |
| 20 | −210 | −181 | −288 | −411 | −411 |

The first three number columns are for A = 8 and an edge of 1 (the whole source rate). Fewer taps would do: 14 give −203 dB, which is what a good first filter reaches, and after a 16x stage 12 give −248. We kept 16 because it already is the cheapest part of the chain. The absolute
weights of a phase sum to 1.74, so a signal the light filter is not made for can come out at most 2.74 times off; that is where "the first filter's leakage times 2.8" comes from.

Checked on the taps the program writes, in 80-bit arithmetic: −231.0 dB for every factor from 2 to 256; ripple up to 1/8 of the middle rate −235 dB, images of that band −237 dB (factor 2) to −244 dB.

Not taken: a cascade of half-band filters (fewer multiplications, more code; for DSD rates see [the DSD part](dsd-oversampling.md)), a comb filter with correction (cheap, but the correction would have to go into the chosen filter, which would then no longer be the chosen filter).

## The bridge's error

For a tone of f cycles per source sample behind an R-fold first stage, the polynomial through 2q points is off by at most, at every point between the two middle ones,

    (2π f / R)^(2q) · product over j = 1..q of (j − ½)² / (2q)!

This is the remainder term of Lagrange interpolation, with the derivative of the tone put in. For R = 8:

| Points | f = 0.5 (Nyquist) | f = 0.625 | f = 1 |
| --- | --- | --- | --- |
| 20 | 1.3·10⁻¹⁵ | 1.1·10⁻¹³ | 1.3·10⁻⁹ |
| 24 | 1.7·10⁻¹⁸ | 3.7·10⁻¹⁶ | 2.9·10⁻¹¹ |
| **28** | 2.4·10⁻²¹ | 1.2·10⁻¹⁸ | 6.4·10⁻¹³ |

28 is the smallest of the sizes tried whose error at 0.625 is far below 64-bit rounding. With rounded weights the worst phase is 2.4·10⁻¹⁶ off at 0.625, whatever the ratio.

## Two stages from a finished filter

If only the taps for the *final* rate exist, the first stage can be read out of them: with S = L/8, every S-th tap is the 8x filter, on exactly the same curve. It works for any L, also when L is not a multiple of 8 (the first rate is then a fraction). It is not in the engine: it needs the
whole final table first, half a gigabyte at DSD1024, where asking the design for 8x costs nothing. It is the way to go if a filter ever comes as a file.

No such trick is safe for *any* taps: a filter with all its weight on one odd tap has the right sum at DC, and the first stage would never see it. Use one stage for odd filters; `certificate.py` tells for a given one.

## Things tried and dropped

- **Leaving vectors to the compiler** gave 128-bit code at half the speed.
- **Phases in order of number** instead of use: 19 against 9 ns per output for the 320/147 bridge into 98 MHz (two runs, the machine's load differed).
- **No limit on the filter's table:** 2.7 GB for one stage at 2560/147.
- **Fitting the cost of transforms from whole jobs:** they cannot be told from the rest. They were timed alone.
- **A stand-in filter** of 224 periods each side with beta 30 (Kaiser) is flat within 10⁻¹⁴ to 20 kHz with a −279 dB stopband; beta 35 has a deeper stopband but loses 2·10⁻⁹ at 20 kHz, 192 periods lose 3·10⁻⁸.

## Checks beyond the test suite

- Clock: every output labelled with its input and phase, 3 hours of 160/147 and 147/160 and one hour of 2560/147 (2.8 billion outputs): no mismatch.
- Two stages against one, by frequency, full table: `design/pair_against_single.py`. With a filter of −217 dB the difference is −230 dB below 20 kHz; with −117 dB it is −145 dB.
- Against 80-bit sums (`check_engine.py`): dot products −286 to −317 dB, transforms −297 to −308 dB. Long sums of dot products lose the most: −286 dB with 16,384 taps per output, where the engine would take the transform.

## Remarks on public claims

- That overlap-add takes less processor power than overlap-save (HQPlayer's [manual 5.7.3](https://cdn.head-fi.org/a/12503835.pdf), section 6) is not a property of the methods: both need the same transforms for the same block.
- Whether a second stage pays depends on the rate. At 705.6 kHz a short filter is *faster* in one stage.

## One output clock

For a rate p/q, n inputs cover ceil(np/q) outputs. Rounding at every stage can give extra results. One sample into ÷3 gives one, and ×3 immediately makes three of it. Only the first belongs to that input time. The next two are already determined but must wait. Otherwise a stop at one sample leaves two that cannot be taken back.

The maximum number ahead starts at zero. Carry it through each stage by rounding up its product with p/q. In aligned mode add one for each intermediate q > 1, since rounding a time up advances it by less than one sample. At the last stage the final ceiling is already in the required count. In whole mode, for L taps, a nonempty record ends at ceil(((n−1)p+L)/q). Here the possible surplus is at most ceil(max(p−L,0)/q). These recurrences size a queue. Each call pays out the older results first and holds anything beyond the count for the entire chain. At end of stream any unpaid surplus is outside the record.

## Reverse bridge

For a real, even interpolation filter from a to b, each output is a row of a matrix of shifted taps. Transpose the matrix, scaling by a/b to recover unit gain. The tap sequence is the same, up and down exchange places and the product of two stages changes order. The polynomial bridge is symmetric about its centre. As with `reversed`, the selected design keeps its own phase convention. Ask it for the lower to the higher rate so the edge is at the lower limit. The comparison in `tests/two_stage.rs` uses 48, 192, 352.8, 768 and 3,072 kHz into 44.1 kHz and the same windowed sinc designed in one stage.

## Plan limits

A zero rate has no ratio. In particular, zero stays divisible by every power of two. Stop before looking for the last such power. The 16-tap light stage has the bridge's table budget of 2²⁴ taps, hence at most 2²⁰ phases. Use the same 2²⁴ limit for each reduced rate factor and for the number of early results. At eight bytes each that many values already take 128 MiB. Compute the padded filter directly at multiples of the common factor. Even large unreduced rates can then have small tables.

The factors of the whole ratio must multiply without overflow. Allow up to four such buffers' worth (2²⁶ doubles, 512 MiB) in one intermediate, including bursts. Check a transform by dividing the table budget by the phase count first. Removing the old lower bound on the user's block limit lets a single input be a real limit. Tap magnitude below 10¹⁰⁰ leaves over 190 decimal orders of headroom for sums and transforms even at the 10¹² input limit. These are per-plan checks. The caller still budgets for all channels, scratch and output.

## Open

- No minimum-phase filter was compared between one and two stages.
- The patent the survey names for sample-rate conversion, US 7,890,563 (Analog Devices, 2011), concerns interpolated coefficients shared across channels, which is not done here. We know of no other, and made no legal search.
