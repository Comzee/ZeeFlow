# Notes to the resampling engine

What we measured, derived, tried and gave up, as far as it is not on [the page](resampling.md). "Version A" is the one the engine comes from, "version B" the other one. All timings: one thread of a shared i9-12900K, 30 % and more apart between runs.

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

If only the taps for the *final* rate exist, the first stage can be read out of them: with S = L/8, every S-th tap is the 8x filter, on exactly the same curve. Version B did this for any L, also when L is not a multiple of 8 (the first rate is then a fraction). Left out here: it needs the
whole final table first, half a gigabyte at DSD1024, where asking the design for 8x costs nothing. It is the way to go if a filter ever comes as a file.

No such trick is safe for *any* taps: a filter with all its weight on one odd tap has the right sum at DC, and the first stage would never see it. Use one stage for odd filters; `certificate.py` tells for a given one.

## Version B's convolution

Overlap-**add**, blocks of B = kM inputs, C = kL outputs, parts of BL taps, so that parts begin on both clocks. It stores only half of the filter's spectrum; when the rate also goes down, the ends of that half get half weight and the mirror image is added after folding, once for all parts. Its blocks end
at 8192 inputs, which is what makes it slow for a million taps at 1/1 and 1/16. Its cost estimate, in units of one tap of a dot product, is `[6 (F(2B) + F(2C)) + 5·parts·BL] / C` with F(n) = n·log₂n. It began with 12 and 10 for the weights, which chose dot products where transforms were 2.6 times
faster; halved, it chose right in all 22 cases it was tried on.

It allowed one odd case that version A did not at first: filters with fewer taps than L, with a zero gap between the responses.

## Things tried and dropped

- **Leaving vectors to the compiler** gave 128-bit code at half the speed.
- **Phases in order of number** instead of use: 19 against 9 ns per output for the 320/147 bridge into 98 MHz (two runs, the machine's load differed).
- **No limit on the filter's table:** 2.7 GB for one stage at 2560/147.
- **Fitting the cost of transforms from whole jobs:** they cannot be told from the rest. They were timed alone.
- **A stand-in filter** of 224 periods each side with beta 30 (Kaiser) is flat within 10⁻¹⁴ to 20 kHz with a −279 dB stopband; beta 35 has a deeper stopband but loses 2·10⁻⁹ at 20 kHz, 192 periods lose 3·10⁻⁸.

## Checks beyond the test suite

- Clock: every output labelled with its input and phase, 3 hours of 160/147 and 147/160 and one hour of 2560/147 (2.8 billion outputs): no mismatch (version B, dot products).
- Two stages against one, by frequency, full table: `design/pair_against_single.py`. With a filter of −217 dB the difference is −230 dB below 20 kHz; with −117 dB it is −145 dB.
- Against 80-bit sums (`check_engine.py`): dot products −286 to −317 dB, transforms −297 to −308 dB. Long sums of dot products lose the most: −286 dB with 16,384 taps per output, where the engine would take the transform.

## Remarks on public claims

- That overlap-add takes less processor power than overlap-save (HQPlayer's [manual 5.7.3](https://cdn.head-fi.org/a/12503835.pdf), section 6) is not a property of the methods: both need the same transforms for the same block.
- Whether a second stage pays depends on the rate. At 705.6 kHz a short filter is *faster* in one stage.

## Open

- A design for (output, source) turned round, together with the bridge, would also give every doubling filter the way *down* across families (48 → 384 → 352.8 → 44.1 kHz). Three stages; not built yet.
- No minimum-phase filter was compared between one and two stages.
- The patent the survey names for sample-rate conversion, US 7,890,563 (Analog Devices, 2011), concerns interpolated coefficients shared across channels, which is not done here. We know of no other, and made no legal search.
