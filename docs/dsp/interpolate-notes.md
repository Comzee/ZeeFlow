# Notes on the long sinc filters and the free ratio

For [interpolate.md](interpolate.md): reasoning, trials and dead ends. Figures are for 44.1 kHz sources unless said otherwise.

## Which formula

"By explicit formula" fits many filters. All of these give the original samples back. 16,384 taps per source sample, 16x ([`formulas.py`](../../host/engine/crates/dsp-interpolate/design/formulas.py)):

| Formula | −0.1 dB, kHz | 100 dB down from, kHz | Images, dB | Verdict |
| --- | --- | --- | --- | --- |
| sinc, cut off | 22.028 | 41.2 | −78 | the cut leaves images |
| trigonometric interpolation (periodic sinc) | 22.043 | 22.288 | −137 | exact only for music that repeats; with joined blocks it depends on the position and falls to −86 dB |
| Lagrange polynomial | 21.801 | 22.518 | −302 | most of its taps are nearly zero, so the edge is wide |
| sinc × Gaussian | 22.037 | 22.075 | −278 | good, wider edge |
| sinc × Kaiser | 22.041 | 22.065 | −241 | as good; needs a Bessel function |
| **sinc × sinh** (β 21.3) | 22.041 | 22.065 | −262 | chosen: only square root and exponential, zero at the ends, a proven error bound |
| sinc × cosh/√ | 22.042 | 22.064 | −219 | no gain |
| trigonometric × cos¹² | 22.040 | 22.067 | −277 | within 1 Hz of the chosen one; not taken: ratios that are powers of two only |
| trigonometric × cos², 4,096 taps | 22.031 | 22.155 | −201 | not taken: a wider edge |

The last two are `sin(πx) cot(πx/N)/N · cos(πx/N)^2p`, from the even-length periodic kernel of [Brückl and Schönle 2026](https://doi.org/10.17743/jaes.2026.0307), eq. 10, with a power of the cosine that makes it end. For N much longer than a few samples this is a sinc times a window, the same kind of filter.

**No loss of digits.** With r = √(1−u²): sinh(βr)/sinh β = e^(−βu²/(1+r)) · (1−e^(−2βr))/(1−e^(−2β)). It neither overflows nor cancels near u = 0. The sine is taken of the distance to the nearest whole number, so it is exactly 0 where it has to be.

**Lengths and depth** ([`parameters.py`](../../host/engine/crates/dsp-interpolate/design/parameters.py)). β sets the depth beyond the edge, about −8.7 β dB: 17 gives −148 dB, 20 −174, 22.5 −195. One step of 24 bits is −138 dB, of 32 bits −187. The width of the edge is 2β/(π·length) of the sample rate.
For the short filters the paper's Theorem 4.2 gives β from the band they must keep, so no shape was tuned by hand: 36 taps next to the edge filter (−227 dB), 20 at 8 times the rate or more (−237 dB).

## Stages

A single filter for 16 million taps means transforms of 16 million points and more. Every stage after the first has a wide gap to work in and can be short.

- The **second short filter** starts at 8 times the source rate or more. We tried 2, 4, 8 and 16: for the long filters no difference beyond the machine's noise; the free ratio is up to 1.7 times faster with 2 for PCM, DSD rates 1.5 times faster with 8.
- **Downwards** the edge comes last, at the output rate. If the rates are closer than 1 : 2 the source is doubled first, or the images of the moving part would fold back.
- The long filters use the engine's own short "bridge" ([dsp-fir-tools](../../host/engine/crates/dsp-fir-tools/src/stages.rs)) instead of one of their own: it is 240 dB deep and shared by all filters. Far away (beyond 16x) it is used twice.

### Bursts

Transforms work in blocks. The engine's convolver takes large ones: 0.6 % of a core for 16 million taps, but calls of 30 ms to 705.6 kHz, and of 0.23 s to 88.2 kHz. For files the buffer hides that. A filter that needs 15 seconds of music ahead is not for live sources, so the work is not spread over the calls; [convolver.md](convolver.md) describes an engine that answers at once.

### The first and the last sample

Two filters in a row: the first gives its output from time 0 on, and the second gets nothing before that. If the music is loud from its first sample on (a track cut out of a concert), the first filter rings before time 0 too, and the second needs the last bit of it. Without it the first millisecond is up to −37 dB wrong, and the last one −25 dB. A few zeros ahead of the music and behind it, as many as the filters after the first reach to one side, take the error to −290 dB and below ([`ends.rs`](../../host/engine/crates/dsp-interpolate/src/ends.rs)). The output that belongs to these zeros is dropped. This is in `sinh-sinc-*`. `free-ratio*` do not need it: each of their stages passes on its whole delay, which is taken off at the end.
Not covered are rates so close that no table fits, such as 44,100 → 44,101 Hz ([below](#close-and-large-ratios)): there the zeros would have to last a whole second to end on a whole output, and the last millisecond stays off by up to −49 dB, the first by −123 dB.

## Exact time

A place in the source is a whole number: 64 bits of samples, 64 bits of fraction. The step per output is rounded once, by at most 2⁻⁶⁵ of a sample. After N outputs the error is at most N · 2⁻⁶⁵ samples: 10⁻⁹ of a sample after ten hours at 768 kHz. Adding whole numbers adds no error of its own.
For scale: a crystal clock is right to about 10⁻⁵, a good one to 10⁻⁷.

**Drift** changes the step by step × drift. A glide adds the same whole number to the step at each output and lands on the exact target. Time then bends as a parabola: no click, no jump in pitch. Through glides of +300 and −500 ppm a 9 kHz tone kept −195 dB of error.

**A delay of whole samples.** A player lines music up by dropping the first `delay()` outputs. The half lengths of the filters add up to A source samples, which is rarely a whole number of outputs. So the moving part starts a fraction later: with S and M the rates before and after it, m = ⌊A·M/S⌋ is the delay and the start moves by A − m·S/M. All in whole numbers.

### A moving ratio

Between two input samples each of the 36 weights is given by 32 polynomials of degree 5. They miss the formula by −244 dB, summed over all weights, with a table of 54 kB. 64 pieces of degree 4 reach −227 dB with 90 kB, 128 of degree 3 −199 dB with 144 kB.
The ratio may move by 5 % either way. The original 36-weight moving stage has room to spare. Near a crossing of the two clocks the final edge needs separate attention.

## The closed one

At a ratio near 1 a filter that is 6 dB down at the limit lets what lies above it fold back: −6 dB for a tone 0.1 % above, −18 dB at 2 %. So the edge lies inside the limit. A window of length L and shape β has an edge of 2β/(π·L) of the rate on both sides together; for L = 384 and β = 22.5 that is 0.0373 of the rate, or 0.0373 of the limit on each side. With the middle at 0.9627 of the limit the edge ends exactly there. Tones from 1.001 of the limit on come out below −215 dB (tested).
It does not return the original samples.

## Bad input

Samples that are not finite, above 10¹² or below 10⁻⁶⁰ count as silence. One NaN would otherwise spoil a whole block, seconds of music with the longest. No stage feeds its output back, so nothing can get stuck.

## Remarks on public claims

- **−1.2 dB at the source limit.** A fixed symmetric interpolator whose samples come back and whose further images are negligible has to meet its mirror at ½ (−6.02 dB). A periodic sum with both endpoints gives a different result, derived below. It adds a small alternating term at the original instants. Exact preservation is still available with the fixed sinc at 2×.
- **Many taps do not by themselves give depth.** The published images of −71 dB with 16 thousand taps are what a hard cut costs. With a window the same length gives −245 dB.
- **"Computationally heavy and not recommended"** (HQPlayer's [manual 5.7.3](https://cdn.head-fi.org/a/12503835.pdf), filter table, on its asynchronous conversion): measured here at 1 % of a core per channel to 705.6 kHz.

## Tested

`cargo test -p dsp-interpolate`: the long filters against the formula summed directly (−238 dB or better, at twice the rate −280); the original samples; twelve tones through nine rate pairs (−201 dB or better); folding; blocks of 1 to 4,096 samples give the same bits; NaN and infinity; all rate pairs; music that is loud from its first sample to its last; the periodic filters against their formula; no memory asked for while running; the ratio over 20 minutes, and over three hours with `--ignored`; glides; two simulated clocks.

## Open

- `sinh-sinc-16m` and `periodic-16m` were run for speed and memory, not compared with the direct sum.
- The host has no place yet that calls `set_drift`.
- `sinh-sinc-*` between rates a few hertz apart: loud last samples ([above](#the-first-and-the-last-sample)).
- A design that closes at 22.05 kHz *and* has thousands of taps: that is [`cascade-4096`](cascade.md) and longer.

## Periodic interpolation

At 16×, 65,536 output samples between repeats and 327,680 samples of ringing point to a hop B of 4,096 inputs and a span of 5B. The lighter case repeats after 2B and spans 4B. The million case has a hop of 262,144 **outputs** at both 8× and 16×. These are deductions from the impulse and position measurements of the [Sautium HQPlayer Atlas](https://sautium.net/hqplayer/atlas/) v1, 2026, engine 6.2.3 ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). The calculation below and [the model](../../host/engine/crates/dsp-interpolate/design/periodic.py) are our own.

Set N = 4B. Sum the complex exponentials from −N/2 through +N/2 and divide by N. The finite geometric sum gives, at a distance t in input samples,

`h(t) = [sin(πt) cot(πt/N) + cos(πt)] / N`, with `h(0) = 1 + 1/N`.

The first term is the even periodic interpolation kernel (Brückl and Schönle, eq. 10, above). The second is what keeping full weight at both endpoints adds. In a real inverse transform on a longer grid, the old Nyquist bin now has a separate mirror. Leave its value intact. At integer t the extra term is (−1)ᵗ/N. A unit alternating input therefore picks up the mean of the block window, ¾, in addition to the original sample.

A way to distinguish windows is to divide the envelope in the published impulse decay by `1/(N |sin(πt/N)|)`, the envelope of this sum. The result has steps. At a position about 3,410 inputs into the hop at 44.1 kHz the five heights are about 0.034, 0.534, 1, 0.966 and 0.466. The first two differ by ½, so do the last two. The outside pair sums to ½. This suggests **two views** of the same point. Multiply each input block by a window, one in the middle half and sin²(πd/(2B)) at distance d from the nearest end in the outer quarters. Keep the middle half of the interpolated block. Light uses it once. The other versions advance B and average the two answers.

With p the position in a hop and a = cos²(πp/(2B)), the heights are a/2, (1+a)/2, 1, 1−a/2 and (1−a)/2. They add to 3, giving about ½ + 3B/(2N) = 0.875 (−1.16 dB) at the source limit. For Light the heights over the first half of its cycle are a, a, 1, 1. The gain there moves from 1 to ¾ (−2.50 dB). Splitting the endpoints missed both readings. Moving a click to another position tests the explanation independently of the first click's span.

The middle half needs up to 3B input samples ahead. Start with zeros, keep the first view for the next block and give out one hop while filling the next. Caller block boundaries have no bearing on this cycle. Keep the same N = 16,384 for the two input-relative filters. At ratio r the fixed output lengths give N = 2²⁰/r and N = 2²⁴/r. The latter extrapolates the million model to SDM rates. Starting at r = 64 keeps N at most 262,144. No published pulse is known for that version.

Up to 16× the inverse transform evaluates the sum directly. Beyond that, 16× puts its highest frequency at 1/32 cycle per grid sample. A 16-point sinh interpolation then has β = 15π/2 by Theorem 4.2 above, about −205 dB on the exponential scale. Store eight extra grid points on both sides of a view so interpolation at a join uses the same pair of views throughout. The largest inverse then takes 2²² points. The direct-sum check in `tests/periodic.rs` includes 32× and points on both sides of a join.

## A shorter edge

At 44.1 kHz the three measured crossings for ASRC are 21.120, 21.816 and about 23.569 kHz. A [Kaiser fit](../../host/engine/crates/dsp-interpolate/design/kaiser.py) to these at −0.1, −3 and −100 dB gives 128 periods and β = 14.964. The adjacent lengths 124 and 132 miss the deep crossing by over 10 Hz. Normalise each row for unit gain at zero. The 128-period filter alone leaves its strongest image at −146 dB here. The published figure is −125.1 dB.

Two other measurements separate the stages. At 16× the peak near 7.5 times the source rate and the quarter-rate residual of −136.2 dB suggest testing a final doubling. [Six to twenty taps](../../host/engine/crates/dsp-interpolate/design/outer.py) give a close pair of figures at 12 taps and β = 12.65. Use this only when the final rise is two. At 8× the targets are about −154 and −158 dB. [Testing the audio band](../../host/engine/crates/dsp-interpolate/design/middle.py) alone favours 20 moving weights. [Testing every image](../../host/engine/crates/dsp-interpolate/design/band.py) finds one at 1.49 times the source rate as high as −142 dB. With 24 weights and β = 15.8 the corresponding worst case is −153.6 dB and the residual −158.4 dB. These are fits to Sautium's measurements, with the same attribution as above.

## Clock faults

At +5 % drift a 21.5 kHz source tone at nominal 44.1 kHz lands at 22.575 kHz. When the output clock also says 44.1 kHz, closing only at the source leaves a folded tone at −24.6 dB. Use the downward arrangement including the final closed edge whenever output < 1.05 × source. That gives −211 dB in the same test. Open edges still let some folding through. Allow a further ceil(0.05 × sharp length) output times of zero extension on the way down, since the moving stage can consume 5 % more input while draining the final stage.

A missing reading would leave NaN in the clock integrator for good. Ignore a nonfinite reading or a nonpositive time interval. Disable correction if the settling time gives an invalid gain or its square overflows.

## Close and large ratios

At 44,100 → 44,101 Hz a table of phases for the short bridge exceeds its size limit. Use a moving sum on the doubled grid instead. Its band extends to about 0.54 of the original rate, hence 0.27 of the doubled rate. The 36 weights are those of the longer free ratio. Start 18 doubled samples ahead and extend with 18 zeros to remove its delay. Round the fixed-point stride upwards so a point exactly at the right end stays outside. This route also covers a doubled rate too large for a 32-bit integer.

For large downward ratios halve first while the intermediate remains at least eight times the output. It need not be a whole number of hertz. Measure both clocks in units of 1/fall Hz when the first division is by fall. At 16,383 → 1 the middle window otherwise takes 294,896 taps and its polynomial table about 453 MB. A division by 1,024 reduces it to 288 taps. The final rate and delay calculation still uses integers. Compare the larger rate against 2¹⁴ times the smaller in 64 bits. This retains the free ratio's memory limit even when the quotient would round down. At this limit the million-point periodic version still has 64 inputs per block.

## Plan inputs

The user-supplied sharp edge needs at least four taps and a multiple of four for the vector loops. At 2²⁰ taps even two rows already take 16 MiB, a generous upper limit for this short filter. Require a positive finite shape with transition ending below one cycle per input sample, and a positive cutoff no higher than Nyquist.

## Pacing

One transformed block of half-way values could cause a burst multiplied by the entire output ratio. Hold the values in order and take at most one pair per new input. If a burst has at most H values, less than a burst can be left over when the next input piece arrives. Allow H plus the result of a 1,024-input piece. The original samples wait for half the filter span plus a block, with two pieces of margin for the call and the queue. Feed zero pieces at the end until all original samples are paired. This assumes a convolver that continues to emit blocks on silent input, as both engines do.

At 48 kHz → 98.304 MHz the 16k fixed filter asks for 1,048,705 output slots for 512 inputs. That bound is for `process`. The caller still needs space for every sample owed at `flush`.
