# Notes on the long sinc filters and the free ratio

For [interpolate.md](interpolate.md): reasoning, trials and dead ends. "Version A" and "version B" are our two sets ([compared](interpolate.md#two-versions)). Figures are for 44.1 kHz sources unless said otherwise.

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
| trigonometric × cos¹² | 22.040 | 22.067 | −277 | version B; within 1 Hz of the chosen one |
| trigonometric × cos², 4,096 taps | 22.031 | 22.155 | −201 | version B, short |

Version B's form is `sin(πx) cot(πx/N)/N · cos(πx/N)^2p`, from the even-length periodic kernel of [Brückl and Schönle 2026](https://doi.org/10.17743/jaes.2026.0307), eq. 10, with a power of the cosine that makes it end. For N much longer than a few samples this is a sinc times a window, the same kind of filter.

**No loss of digits.** With r = √(1−u²): sinh(βr)/sinh β = e^(−βu²/(1+r)) · (1−e^(−2βr))/(1−e^(−2β)). It neither overflows nor cancels near u = 0. The sine is taken of the distance to the nearest whole number, so it is exactly 0 where it has to be.

**Lengths and depth** ([`parameters.py`](../../host/engine/crates/dsp-interpolate/design/parameters.py)). β sets the depth beyond the edge, about −8.7 β dB: 17 gives −148 dB, 20 −174, 22.5 −195. One step of 24 bits is −138 dB, of 32 bits −187. The width of the edge is 2β/(π·length) of the sample rate.
For the short filters the paper's Theorem 4.2 gives β from the band they must keep, so no shape was tuned by hand: 36 taps next to the edge filter (−227 dB), 20 at 8 times the rate or more (−237 dB).

## Stages

A single filter for 16 million taps means transforms of 16 million points and more. Every stage after the first has a wide gap to work in and can be short.

- The **second short filter** starts at 8 times the source rate or more. We tried 2, 4, 8 and 16: for the long filters no difference beyond the machine's noise; the free ratio is up to 1.7 times faster with 2 for PCM, DSD rates 1.5 times faster with 8.
- **Downwards** the edge comes last, at the output rate. If the rates are closer than 1 : 2 the source is doubled first, or the images of the moving part would fold back.
- The long filters use the engine's own short "bridge" ([dsp-fir-tools](../../host/engine/crates/dsp-fir-tools/src/stages.rs)) instead of one of their own: it is 240 dB deep and shared by all filters. Far away (beyond 16x) it is used twice.
- Version B ended with a 16-point Lagrange polynomial: −125, −183 and −241 dB with 8, 12 and 16 points at 8 times the rate. A windowed sinc reaches −237 dB with 20.

### Bursts

Transforms work in blocks. Version A spread the work of a 16-million-tap filter over the calls: only the newest block has to wait until it is full; its products with older parts of the filter can be done bit by bit while it fills. Longest call to 705.6 kHz: about 1 ms, at 0.9 % of a core per channel (57 times real time in stereo).
The engine's convolver takes larger blocks instead: 0.6 % of a core, but calls of 30 ms, and of 0.23 s at 88.2 kHz. For files the buffer hides that. A filter that needs 15 seconds of music ahead is not for live sources, so the spreading is not in the code; [convolver.md](convolver.md) describes one that answers at once.
Version B let blocks grow to 131,072 samples. A limit of 32,768 had been 3.4 times slower for 16 million taps at 768 → 1,536 kHz.

## Exact time

A place in the source is a whole number: 64 bits of samples, 64 bits of fraction. The step per output is rounded once, by at most 2⁻⁶⁵ of a sample. After N outputs the error is at most N · 2⁻⁶⁵ samples: 10⁻⁹ of a sample after ten hours at 768 kHz. Adding whole numbers adds no error of its own.
Version B counted in units of 1/2⁸⁰ of a period, with the nominal ratio kept as a fraction and therefore exact, and measured 7·10⁻²⁰ over six hours with five changes of drift. For scale: a crystal clock is right to about 10⁻⁵, a good one to 10⁻⁷.

**Drift** changes the step by step × drift. A glide adds the same whole number to the step at each output and lands on the exact target. Time then bends as a parabola: no click, no jump in pitch. Through glides of +300 and −500 ppm a 9 kHz tone kept −195 dB of error.

**A delay of whole samples.** A player lines music up by dropping the first `delay()` outputs. The half lengths of the filters add up to A source samples, which is rarely a whole number of outputs. So the moving part starts a fraction later: with S and M the rates before and after it, m = ⌊A·M/S⌋ is the delay and the start moves by A − m·S/M. All in whole numbers.

### A moving ratio

Between two input samples each of the 36 weights is given by 32 polynomials of degree 5. They miss the formula by −244 dB, summed over all weights, with a table of 54 kB. 64 pieces of degree 4 reach −227 dB with 90 kB, 128 of degree 3 −199 dB with 144 kB.
The ratio may move by 5 % either way: up to there the images stay below −196 dB, because the short filters have room to spare.

Version B kept the edge in the moving part itself: 392 weights, from a table of 256 steps, and six sums for each output with a Lagrange polynomial between them. That costs 2,352 multiplications for each output sample, against 36 with polynomials: 1.3 times real time in stereo at 768 kHz.

## The closed one

At a ratio near 1 a filter that is 6 dB down at the limit lets what lies above it fold back: −6 dB for a tone 0.1 % above, −18 dB at 2 %. Version B moved the edge inward for that reason, to 0.958 of the limit with 384 taps (β 24, Kaiser), which gave 100 dB down from 22.74 kHz going up, where it left the edge at the limit, and −220 dB at the limit going down.
Here the edge is always inside. A window of length L and shape β has an edge of 2β/(π·L) of the rate on both sides together; for L = 384 and β = 22.5 that is 0.0373 of the rate, or 0.0373 of the limit on each side. With the middle at 0.9627 of the limit the edge ends exactly there. Tones from 1.001 of the limit on come out below −215 dB (tested).
It no longer returns the original samples.

## Bad input

Samples that are not finite, above 10¹² or below 10⁻⁶⁰ count as silence. One NaN would otherwise spoil a whole block, seconds of music with the longest. No stage feeds its output back, so nothing can get stuck.

## Remarks on public claims

- **−1.2 dB at 22.05 kHz while keeping the original samples.** If they return unchanged, the response and all its images add up to 1 at every frequency. At the limit a symmetrical filter meets its own mirror image, so each is ½: −6.02 dB. The [atlas](https://sautium.net/hqplayer/atlas/) reads about −1.2 dB for the published closed-form filter, and its maker counts it [among those that keep the samples](https://community.roonlabs.com/t/261032/247). Both can hold only if the filter is not symmetrical or its response changes with position; the atlas does report such changes.
  We tried blocks of 4,096 samples worked out from the 20,480 around them, with a cut-off and a periodic sinc: images from −80 to −141 dB depending on the position, but −6 dB at the limit. So blocks alone do not explain it.
- **Many taps do not by themselves give depth.** The published images of −71 dB with 16 thousand taps are what a hard cut costs. With a window the same length gives −245 dB.
- **"Computationally heavy and not recommended"** (HQPlayer's [manual 5.7.3](https://cdn.head-fi.org/a/12503835.pdf), filter table, on its asynchronous conversion): measured here at 1 % of a core per channel to 705.6 kHz.

## Tested

`cargo test -p dsp-interpolate`: the long filters against the formula summed directly (−238 dB or better, at twice the rate −280); the original samples; twelve tones through nine rate pairs (−201 dB or better); folding; blocks of 1 to 4,096 samples give the same bits; NaN and infinity; all rate pairs; no memory asked for while running; the ratio over 20 minutes, and over three hours with `--ignored`; glides; two simulated clocks.
Version A was also compared with 50-digit arithmetic (−304 dB at twice the rate, −248 dB at 16x), version B with 60 digits (10⁻¹⁵).

## Open

- 16 million taps were run for speed and memory, not compared with the direct sum.
- The host has no place yet that calls `set_drift`.
- A design that closes at 22.05 kHz *and* has thousands of taps: that is [`cascade-4096`](cascade.md) and longer.
