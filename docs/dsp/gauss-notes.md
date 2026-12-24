# Gaussian filters: notes

The long version of [gauss.md](gauss.md): what we measured, tried and gave up, and what is open. Scripts are in [`host/engine/crates/dsp-gauss/design`](../../host/engine/crates/dsp-gauss/design); 05, 06, 07, 08, 09 and 10 need
`cargo build --release -p dsp-gauss --example bell` first. Frequencies in "Nyquists" are shares of half the lower sample rate.

## Is it really a bell curve?

`01_atlas_fit.py` takes two published figures of each filter (−0.1 and −3 dB), computes the cut and σ from them, and predicts the other two. All 44 rows fit: the −100 dB points to a tenth of the edge width, the level at Nyquist to 0.1 dB where it was measurable.
A second fit through three points at once missed by 1.4 Hz at most. So public measurements identify the shape down to about −170 dB. They cannot show the exact window below that, nor the true length.

## What "optimal time-frequency response" can mean

The phrase is used in public for this family. Three readings, all measured (`03_time_frequency.py`, `10_step.py`):

1. **Gabor's.** The spread of a window in time multiplied by its spread in frequency cannot be less than 1/(4π) = 0.07958 ([our survey](../research/dsp/04-phase-time-domain-apodizing/gaussian-and-time-frequency-optimal.md)). Only a Gaussian reaches it.
   Ours: 0.07958; prolate window 0.07970; Kaiser 0.07971; raised cosine 0.08167. True and unique, but the others miss it by 0.15 %. It holds for the window, that is for the shape of the edge, not for the whole filter: that has 3.5 to 21 times the least product.
2. **The shortest ringing for a given edge**, what a user would expect. Not so. With −0.1 dB at 20.00 and −100 dB at 21.43 kHz:

   | Window | Rings above −60 / −100 / −140 dB, ms on each side | Length |
   | --- | --- | --- |
   | Gaussian | 1.30 / 2.40 / 2.85 | 5.75 ms |
   | Kaiser | 1.13 / 1.79 / 1.91 | 3.88 ms |
   | prolate | 1.11 / 1.76 / 1.91 | 3.88 ms |

   The Gaussian pays for an edge that keeps falling: where the Kaiser filter stops at −100 dB, it goes on to −300.
3. **No overshoot, like a Bessel filter.** Not so either: a slow step overshoots by 8.9 % as with any sharp linear-phase filter (13 to 14 % when the jump falls between two samples of the source). A true Gaussian low-pass has none, but would lose 0.7 dB at 10 kHz.

What speaks for the Gaussian: edge and ringing are free of ripple, one formula covers every depth, and the formula makes the phase conversion exact.

## Phase

*Minimum phase*: the same loudness at each frequency, all ringing after the click. The usual way takes finished taps, their spectrum, its logarithm, and folds the cepstrum. Deep in the stop band finished taps are rounding noise and the logarithm turns that into errors.
The way out is to start from the formula. We also take only the *phase* from the cepstrum and put it on the exact magnitude.

- **The floor.** A logarithm needs a lowest level, and it changes the sound more than one would think. With −120 dB the tail above −60 dB lasts 1.43 ms, with −300 dB 1.77 ms (published: 1.8). But a floor of −120 dB also lets sound at −111 dB arrive before the filter begins. We took −300 dB, where the filter ends anyway.
  Our second version took −260 dB *and added it to the magnitude*, which guarantees a true minimum-phase filter (checked by a Schur recursion) at the price of a −260 dB stop band. The one in the code is minimum phase down to its rounding noise.
- **Working rate.** The logarithm at four times the sample rate. At twice, the part before the start is 80 dB stronger.
- **The blend** uses a quarter of the minimum phase. 0.4 or 0.5 do not give the published ringing:

  | Share | Before, ms | After, ms |
  | --- | --- | --- |
  | 0 | 0.74 / 1.28 / 1.66 | 0.74 / 1.28 / 1.66 |
  | **0.25** | 0.50 / 0.99 / 1.35 | 1.00 / 1.54 / 1.96 |
  | 0.5 | 0.26 / 0.75 / 1.23 | 1.26 / 1.82 / 2.25 |
  | 1 | none | 1.77 / 2.38 / 2.83 |

- **Precision** (`05_precision.py`, 40 digits): largest error of a tap −288 dB (minimum) and −306 dB (blend); the finished filter follows the formula to −279 and −288 dB. Doubling the cepstrum's length changes nothing.
- **`centre`** of these two is the tap where low notes arrive, not the highest tap. So all versions line up in the bass.
- **What minimum phase costs.** The tail after the click is 1.7 to 2.4 times as long as the linear filter's on each side and the overshoot doubles. High notes come later: 0.03 ms at 10 kHz, 0.4 ms at 17 kHz, for a 44.1 kHz source.

## One stage or two

A sharp filter that writes straight to 705.6 kHz spends 496 multiplications on every output sample when it sums in the time domain. It can go to a middle rate instead, and a short filter from there. With *e* the frequency (in Nyquists of the low rate) where the sharp filter has reached −300 dB, and *m* the middle rate over the low one,
the short filter must pass all below e/m and stop all above 2 − e/m. A bell centred at 1 does that with σ = 7.94 / (π (1 − e/m)). `split` tries every middle rate that halves the high one and takes the cheapest. For `bell-long` from 44.1 to 2822.4 kHz that is 4x and then 16x, with 83 multiplications.

The two forms differ by less than −285 dB (−240 for the phase versions), so the choice is one of cost. With fast transforms one stage is cheaper still ([costs](gauss.md#cost)). A Kaiser-windowed sinc can join the stages too (radius 12 middle samples, β = 34, −298 dB): 24 multiplications per output sample where a Gaussian
needs 56, *but* only behind a fixed 16x first stage. With fixed 16x stages the longest filter reached 0.93 times real time to 98.304 MHz.

## What adaptive can mean

What is public: the filter "adapts to the source content" to correct "ADC originated errors", and "more direct the source, better the result" ([J. Laako, 2026](https://community.roonlabs.com/t/261032/1447)). The published measurements, made with flat test signals, saw a plain fixed filter with its −6 dB point at 0.88 of Nyquist at
44.1 and 48 kHz and at 0.725 at 88.2 and 96.

A filter can only take frequencies away. So "adapt" can only mean: take away where, and when, the error outweighs the music. Which converter errors have a place in the spectrum that shows in the finished file?

**Folding, sources below 50 kHz.** Common converter chips are only 3 to 6 dB down at Nyquist and reach full depth at 0.55 to 0.58 of the sample rate. A tone at 1 + d Nyquists therefore lands at 1 − d. For a typical chip (`04_converter_leak.py`):

| d | 0 | 0.02 | 0.04 | 0.06 | 0.08 | 0.10 | 0.12 | 0.14 | 0.16 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Folded tone, dB | −3.8 | −6.3 | −9.8 | −14.4 | −20.3 | −27.9 | −38.0 | −52.2 | −79.4 |

With equal levels on both sides of Nyquist the folded tone is 40 dB below the music from **0.877** down. That is the 0.88 that was measured with flat signals; it may be coincidence. Music that falls towards the top folds less, and the same 40 dB is reached at 0.89 (−40 dB per Nyquist) or 0.91 (−77).
If the last hertz below Nyquist are empty, nothing was folded at all, because there music and folded music meet ([spectral forensics 5.1](../research/dsp/12-decimation-adc-src-quality-mqa/spectral-forensics.md)). Then the filter opens to 0.93. The reverse proves nothing: later processing also fills that gap. So without a gap the filter just stays careful.

**Shaped noise, sources above 50 kHz.** Converters push their noise upwards, and files made from DSD carry a lot of it from 25 kHz on. Music falls with frequency, so where the averaged spectrum rises again by more than 6 dB, noise begins. The filter closes to there, but only as far as 20 kHz stays within 0.1 dB.

*Why 40 dB.* Weighing lost music against removed error in equal squares puts the cut at Nyquist, so the filter would remove nothing. One per cent is a choice; it is one constant, `FOLD_LIMIT`.

*Why slow.* A filter that follows single notes modulates the treble. So `Follow` judges a 10 s average, needs a clear change (3/4 of a step), and glides. All filters of its bank have one length and one delay; between two neighbours the blend is again a linear-phase filter within 1.4 % of the true shape.

*What it brings*, on simulated recordings (`06_adaptive.py`). Levels in dB against the music above 15 kHz; "lost" is the difference between the wanted music before and after:

| Music, dB per Nyquist | Converter | Cut | Folded sound in the file | Left: fixed / follow | Lost: fixed / follow |
| --- | --- | --- | --- | --- | --- |
| noise, flat | leaky | .88 | −14.1 | −50.0 / −50.0 | −5.3 / −5.3 |
| noise, −40 | leaky | .89 | −23.1 | −62.1 / −58.3 | −10.8 / −11.5 |
| noise, −77 | leaky | .91 | −33.0 | −74.9 / −63.1 | −17.2 / −20.2 |
| notes, −77 | leaky | .91 | −34.1 | −76.0 / −64.0 | −17.6 / −20.7 |
| notes, −40 | folds nothing | .93 | −81.2 | −88.1 / −85.2 | −11.3 / −15.6 |
| noise, −77 | folds nothing | .93 | −92.4 | −102.6 / −98.4 | −17.2 / −22.6 |

High-rate files, noise left compared with the file: 88.2 kHz with DSD noise from 25 kHz −12 dB fixed, −34 dB following; 96 kHz −8 and −32; 192 kHz −3 and −20; 192 kHz with a converter's noise from 45 kHz −14 and −75.

### The survey

The other way to adapt. Public tests found no change of the filter during a play, so it decides once per recording. It cuts the file into frames of 2048 samples and compares the power in the last eighth of the band (bins 896 to 1023 of 1024) with an eighth below it (704 to 831). A rise counts from 6 dB on and fully at 18 dB.
It does not count when fewer than 32 of the 128 lines carry the power (notes, whistles) or when the frame is below −120 dB. The mean over all frames, 0.25 to 0.75, becomes a strength from 0 to 1, and the cut moves down by that share of the edge width. Fewer than 8 frames: no change.

| 44.1 kHz | Strength | At 18 kHz | At 20 kHz | At 22.05 kHz |
| --- | --- | --- | --- | --- |
| silence, white noise, clicks, one tone, a sweep, a short burst, noise 3 dB up | 0 | −0.05 dB | −16.8 dB | −118 dB |
| noise 12 dB up | 0.54 | −0.22 | −25.3 | −143 |
| noise 24 dB up, or a dense bright chord (a mistake it cannot avoid) | 1 | −0.60 | −34.2 | −165 |

### Signals made to mislead them

`08_hard_signals.py`. `bell-clean-follow` ends at 0.93 for a sharp converter, also with a whistle at 15.7 kHz, at −50 dB level, after silence, and for lossy files cut at 16 kHz (where it goes by the noise). 16-bit dither fills the gap at Nyquist when the music falls steeply; then it stops at 0.90. Clicks alone leave it at rest.
A 30 kHz whistle in a 96 kHz file closes it to 0.60, 28.8 kHz. **Broadband noise 20 to 30 dB up in the last eighth of a CD does not close it; it even opens to 0.90**, since it asks only about folding. The survey is the one that sees this. No signal here moved the survey wrongly.

*Not taken:* telling which converter was used (13 to 33 % wrong calls, spectral forensics 5.2); switching at transients (it changes the filter during the attack, and is the subject of US 5,388,221); subtracting the folded part (only its strength is known, not its waveform).
*A first version was fooled:* it took the mean level just below Nyquist, which follows single notes, so sparse music looked like a gap. The median cured it (`09_listener.py`, b).

## Extreme inputs

NaN, infinities and anything beyond ±10¹⁰⁰ count as silence. The taps used for one output add up to less than 5 in absolute value, so nothing can overflow and stay in the state. `Follow` limits what it *hears* to ±2: a broken sample a second then moves the cut back to rest at most.

## Speed

Plain sums, i9-12900K, one channel, times faster than real time: `bell-long` 44.1 → 768 kHz 49, 768 → 44.1 kHz 69, 44.1 → 2822.4 kHz 24, 44.1 → 22579.2 kHz 4.4; `bell-xlong-low` 44.1 → 768 kHz 7; `bell-gentle-minimum` 44.1 → 11289.6 kHz 8.8. `Follow` needs 53 MB at most over 195 upward rate pairs.
`design()` refuses more than 2²⁵ taps (256 MB). Sorting the taps into the order of use, instead of by phase, saved time for rates across families.

## The fitted edges

Our second version, fitted to the published figures within 1 Hz, for whoever wants to match those more closely. On a 44.1 kHz scale; σ in samples is 44100 / (2π · width).

| Name | Fitted: −6 dB point, Hz | Fitted: edge width, Hz | In the code, Hz |
| --- | --- | --- | --- |
| `bell-short` | 21025 | 632.1 (632.85 above 50 kHz) | 21029.5 / 620.4 |
| `bell-medium` | 20512.5 | 314.8 | 20507.1 / 310.2 |
| `bell-long` | 20512.5 | 219.84 | 20507.1 / 219.3 |
| `bell-xlong-low` | 20512.5 | 27.42 | 20507.1 / 27.4 |
| `bell-xlong-full` | 21793.75 | 27.42 | 21857.1 / 27.4 |
| `bell-gentle-*` | 18604.69 | 430.34 | 18566.4 / 438.7 |
| `bell-half` | 22050 | 249.1 | 22050 / 248.9 |
| `bell-half-short` | 22050 | 367.84 | 22050 / 365.6 |
| `bell-clean` | 19404, above 50 kHz 15986.25 | 560.8, 1130.75 | 19404 / 556.7, 15986.3 / 1120.7 |

The fitted positions are simple fractions: 1/2, 1/4 and 7/8 of the way from 20 to 22.05 kHz, and 27/32 of Nyquist. For `long` the edge was multiplied by a second one, Φ((21700 − f)/85), which brings the level at 22.05 kHz from −237 to −332 dB without moving the −100 dB point. That makes the public statements "−300 dB by 22.05 kHz" and the measured edge
agree. It doubles the length (16,385 taps) and works 100 dB below the noise of a 24-bit DAC, so it is not in the code.

## Public claims we cannot confirm

- "Gauss would be like Bessel" ([2026](https://community.roonlabs.com/t/322881/80)): for the shape of the edge yes, for the step response no.
- "Reaches −300 dB by 22.05 kHz" ([2024](https://community.roonlabs.com/t/261032/249)): the measured edge, continued as a Gaussian, gives −237 dB. The measurement ends at −166 dB, so it cannot decide.
- That a small part before the peak proves minimum phase: any causal filter has a rising main lobe.

## Open

- Listening comparisons, and real recordings for both adaptive forms. `NOTCH`, `RISE` and the survey's 6 to 18 dB should be checked first.
- A steady tone above 20 kHz is taken for noise by `Follow`.
- Sources from 50 to 80 kHz get the high-rate shape of `bell-clean` and so lose treble: at 64 kHz it is 3 dB down at 22.3 kHz.
- How such filters behave with DSD output: we found no published measurement.
- A Kaiser or prolate family with the same edges would ring a quarter shorter at −100 dB. Listening comparisons: open.
- The minimum and blended versions use the platform's sine, exponential and logarithm: their taps may differ in the last bits between machines.
