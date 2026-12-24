# Very long sinc filters: notes

The long version of [long-sinc.md](long-sinc.md): how the windows were identified, what we tried, and what is open. Published figures are those of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (dataset hqp-atlas v1, 2026-11-19, CC BY 4.0).

## Which window

We repeated the atlas's measurement in software (an impulse of half of full scale, stored in 32 bits, with the rounding of its plots) and counted the published values that a candidate misses.

| Window, edge at 21,025 Hz | Levels missed, `flattop-short` (of 438) | `-fixed`, `-long` (of 608) | Ringing times missed (of 28 each) |
| --- | --- | --- | --- |
| **HFT248D, nothing fitted** | **0** | **0** | **0 / 0** |
| HFT223D, its neighbour in the paper | 158 | 164 | 24 / 20 |
| Kaiser, beta 28 | 204 | 196 | 24 / 24 |
| Gaussian, 5.8 sigma | 206 | 194 | 28 / 20 |

- All 24 published edges fit too. An edge 0.4 Hz off costs 12 to 20 levels; a window one source sample longer or shorter costs 6 to 8 on `flattop-short`.
- A formula with a Bessel function and a change of sign, two constants fitted, does as well (0.0401 against 0.0400 dB rms). So the plots do not prove HFT248D. We took it because it is published and has nothing to fit.
- A smooth window without a change of sign cannot do it: it misses the second, quieter wave of the ringing.

**The Gaussian.** Two readings of the ringing give its width without a fit: for a tap envelope exp(−t²/2σ²)/(2πft) the times at −100 dB (161.3 ms) and at −140 dB (307.1 ms) both ask for σ = 92.8 ms. Half the filter is 743 ms, which is 8 σ.

| Cut off at | Error of the decay, dB rms | Error of the times, ms rms |
| --- | --- | --- |
| 7.9 sigma | 0.353 | 5.16 |
| **8 sigma** | 0.039 | 0.04 |
| 8.06 sigma | 0.212 | 3.27 |

**The stray values.** 6 of 1,260 published values of the Gaussian pair are missed, each by a hair. Two samples lie at 0.500015 of a 32-bit step, so whether they count as "not zero" is chance. The atlas also prints 124.0 ms before and 123.9 ms after one peak, so its impulse is not quite symmetric. A window one output sample early against the sinc
explains the three missed times; it would change no tap by more than −185 dB. We kept exact symmetry. In the plots of the peak itself 39 of 11,200 values are one plot step off, whatever the window; we have no explanation.

## 65,536 taps per what?

The manual says "65536 × ratio". From 88.2 to 705.6 kHz the ratio is 8, which would be 743 ms; the published responses are *visibly* 1131, 824 and 824 ms long. Counted per 44.1 or 48 kHz sample everything fits, and that is also what "constant in time" means.

The literal reading gives another filter: for a source of 88.2 kHz it waits half as long and its edge is twice as wide, at 42 kHz, far above the audible band. One line makes it: `length: Length::PerSourceSample(65536)`. It has no name in the list because from CDs it is the same filter.

## `flattop-fixed` over the rates

From 44.1 kHz. A fixed number of taps is a shorter time at a higher rate.

| Ratio | Delay, ms | −0.1 to −100 dB, Hz | Stopband |
| --- | --- | --- | --- |
| 2 | 5944 | 1.1 | below −290 dB |
| 16 | 743 | 8.8 | below −290 dB |
| 256 | 46 | 141 | below −290 dB |
| 512 | 23 | 282 | −280 dB |
| 1024 | 12 | 565 | −278 dB |
| 2048 | 5.8 | 1130 | −267 dB |

At 2048 there are 11.9 window bins between edge and Nyquist and the window's first zero is at 11, so there is no room for a higher ratio.

## What the five let through

Tones at 20, 20.75 and 21.5 kHz together, 44.1 → 705.6 kHz: all five keep the first, only `gauss-early` removes the second, only `gauss-late` keeps the third. Removed tones are at −282 dB or less, images at −290 dB or less. Below 20 kHz the five differ by −312 dB at most.

"Apodizing", the word for filters that close before the recording's own filter, is a matter of degree: all five are closed before 22.05 kHz, `gauss-late` at 21.81, the flat-tops at 21.03 to 21.14, `gauss-early` at 20.52. For HQPlayer's models of these filters the word is used in three ways. The [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6, column "Apod", has a Y for all but `gauss-late`'s. The names in the program's log, as the [Sautium atlas](https://sautium.net/hqplayer/atlas/) prints them, have it for `gauss-early`'s only. The author calls the models of the flat-tops apodizing ([Roon forum, 2026-10-19](https://community.roonlabs.com/t/277529/159)).
The frequency from which a filter is under −100 dB is in the tables of the page.

## The arithmetic

- **The window as polynomials.** Eleven cosines with coefficients up to 2 cancel to zero at the ends. As a polynomial in cos² of half the angle, with whole-number coefficients, the sum has no constant term and ends at zero exactly. The first attempt used it everywhere and was wrong by −295 dB of the peak near the centre. The same polynomial in sin² is
  exact there. Now each is used where it is good, and the largest error is −311 dB.
- **Normalising** is not needed: the formula sums to the ratio within 10⁻¹⁸.
- **One table with 134 million taps** (48 kHz to 98.304 MHz) was compared with a separate calculation, tap by tap: largest difference 1.6·10⁻¹⁵.

- **Precision.** The largest tap error against 40 digits is 1.5·10⁻¹⁶ of full scale. Sine and exponential are the engine's own, so the bits are the same on every machine.
- **Speed.** One half of the taps is computed and mirrored.

**A convolver for symmetric filters**, not used: in a filter cut into Q equal parts, part Q−1−j is part j backwards, and its spectrum is that of part j conjugated with alternating signs. So half the spectra are enough, which would halve the memory of every linear-phase filter.

## Sampling the prototype

At 48 kHz to 98.304 MHz, the fixed filter spans 512 input samples. Constructing a million taps at the final rate and running them directly costs more than making the same response in two steps. Keep the span from the **final** plan. At 16× use every 128th tap, including the peak. The formula depends on distance in input samples, so this needs just 512 × 16 taps. Simply asking for the fixed design at 16× would put its edge in the wrong place.

The first factor *m* is at most 16. For a constant time it aims at 16 times the base rate, with at least a doubling if another stage is needed. This bounds the longest first table by 2,097,152 taps even from 768 kHz. Up to the chosen rate there is just one filter.

The second sinc is centred on the middle rate's Nyquist. It must pass the original band and reject its images around the middle rate. Each edge has room 1 − 1/m in middle Nyquists. For *n* samples of the middle rate the existing Gaussian window has σ = (n − 1)/16, hence the distance in edge widths is πσ(1 − 1/m). Take the next even *n* that gives at least 8.25 widths. A normal tail there is below 10⁻¹⁶. At 16× that takes 46 samples. `tests/taps.rs` compares the resulting convolution with individual full-rate taps, including the ends and the 768 kHz case.

## Ends of a stream

A single full-scale impulse at the very beginning exercises the whole interpolation step. At 32×, clipping the middle stream to the duration of the input also cuts off part of the signal used by the second stage. We [pad both ends](edge-sinc-notes.md#ends-of-a-stream) before the first conversion. The first 32 outputs agree with the corresponding direct taps within 2·10⁻¹².

## Open

- Published figures exist for 44.1 and 88.2 to 705.6 kHz and 48 and 96 to 768 kHz only. That the model of `flattop-fixed` stays at a million taps elsewhere is what HQPlayer's author says: "sinc-M is always 1M taps" ([Roon forum, 2023-02-12](https://community.roonlabs.com/t/244185/56)).
- One public measurement shows a filter of this class going *down*, 352.8 to 176.4 kHz. Ours do not.
- The lobes at −267 and −327 dB follow from the formulas. 32-bit recordings end at about −165 dB.
