# Gaussian filters: notes

The long version of [gauss.md](gauss.md): what we measured, tried and gave up, and what is open. Scripts are in [`host/engine/crates/dsp-gauss/design`](../../host/engine/crates/dsp-gauss/design); 05, 06, 07, 08, 09 and 10 need
`cargo build --release -p dsp-gauss --example bell` first. Frequencies in "Nyquists" are shares of half the lower sample rate.

## Is it really a bell curve?

`01_atlas_fit.py` takes two published figures of each filter (−0.1 and −3 dB), computes the cut and σ from them, and predicts the other two. All 44 rows fit: the −100 dB points to a tenth of the edge width, the level at Nyquist to 0.1 dB where it was measurable.
A second fit through three points at once missed by 1.4 Hz at most. So public measurements identify the shape down to about −170 dB. They cannot show the exact window below that, nor the true length.

## The window behind the width

The same filter, published at 16 and at 8 times the source rate, has slightly different widths: `short` 632.1 Hz against 632.9 Hz on a 44.1 kHz scale. A window of S source samples that has one output tap less than S × density explains it, with σ = (S − 2/density) / (2E) and E the number of σ on each side.
`11_window_law.py` lets S run through round numbers and fits E (largest difference from the 24 printed edges, which are rounded to 1 Hz):

| Filter | One σ for both densities | With the missing tap |
| --- | --- | --- |
| `short`, S = 128, E = 5.759 | 2.05 Hz | 0.55 Hz |
| `gentle`, 256, 7.843 | 1.01 | 0.53 |
| `half-short`, 192, 5.026 | 1.01 | 0.46 |
| `medium`, `long`, both `xlong`, `half`, `clean` | 0.5 or less | 0.5 or less |

S itself shows only where the width is small: 128 for `short` (96 gives 0.72 Hz, 192 gives 0.86) and 192 for `half-short`. For the others it is the round number that goes with the fitted σ. The cuts are fractions: with CDs 1/2, 3/4 and 1/8 of the way from 22.05 down to 20 kHz, and 27/32 of Nyquist.
In the code the density is that of the first stage, 1 to 16, so a conversion has one shape whether it runs in one stage or in two.

## What does not agree

- **The published linear filters are not quite linear.** Their decay curves, energies before and after the peak (−14.8 and −15.0 dB for `clean` at 88.2 kHz) and a group delay that varies by 0.1 to 0.7 µs all follow from a window whose middle lies one output tap before the peak of the sinc; with that the decay curves fit within 0.04 dB rms.
  Here window and sinc share one middle. The price is those figures, the gain a delay that is the same at every frequency. A shift of one tap cannot be heard, so there is no second set of filters with it.
- **`half-short` is deeper here.** The published filter leaves its strongest image at −150.4 dB (44.1 kHz) and −152.9 dB (48 kHz) and its samples end after 4.3 ms. A window that stops after 191 source samples gives −150.4 and −153.0 dB. The window here goes on to 296 samples and −300 dB, and holds the music back 1.2 ms longer.
- **Where the other published windows end** cannot be seen: the measurements stop near −165 dB.
- **`gentle-blend` and `gentle-minimum`** agree in the edges, the ringing and the group delay at 1, 10 and 20 kHz (0.05 µs). The group delay from end to end is printed 2.6 µs lower of 850, which a smoothing of the measured curve would explain. Symmetry and single values of the decay curve depend on where the peak falls between two output samples; low notes arrive on a whole sample here.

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

- **The floor.** A logarithm needs a lowest level, and it changes the sound more than one would think. With −120 dB the tail above −60 dB lasts 1.46 ms, with −326 dB 1.85 ms (published: 1.8). A floor of −120 dB also lets sound at −111 dB arrive before the filter begins.
  The published group delay fixes the floor: with −326 dB the delay between 1 kHz and 10 or 20 kHz is the printed one within 0.08 µs in all six cases, with −300 dB it misses by up to 3.5 µs, with −340 dB by 1.8 (`12_floor.py`).
  Adding a floor of −260 dB *to the magnitude* as well guarantees a true minimum-phase filter (checked by a Schur recursion) at the price of a −260 dB stop band. The one in the code is minimum phase down to its rounding noise.
- **Working rate.** The logarithm at four times the sample rate. At twice, the part before the start is 80 dB stronger.
- **The blend** uses a quarter of the minimum phase. 0.4 or 0.5 do not give the published ringing:

  | Share | Before, ms | After, ms |
  | --- | --- | --- |
  | 0 | 0.77 / 1.30 / 1.68 | 0.77 / 1.30 / 1.68 |
  | **0.25** | 0.50 / 1.01 / 1.37 | 1.03 / 1.59 / 1.99 |
  | 0.5 | 0.25 / 0.78 / 1.25 | 1.29 / 1.88 / 2.33 |
  | 1 | none | 1.82 / 2.46 / 2.94 |

- **Precision** (`05_precision.py`, 40 digits): largest error of a tap −299 dB (minimum) and −311 dB (blend); the finished filter follows the formula to −287 and −297 dB. Doubling the cepstrum's length changes nothing.
- **`centre`** of these two is the tap where low notes arrive, not the highest tap. So all versions line up in the bass.
- **What minimum phase costs.** The tail after the click is 1.7 to 2.4 times as long as the linear filter's on each side and the overshoot doubles. High notes come later: 0.03 ms at 10 kHz, 0.4 ms at 17 kHz, for a 44.1 kHz source.

## One stage or two

With fast transforms one stage is cheapest up to 16 times the lower rate. Beyond that, and at odd ratios, the filters run in the [two stages](edge-sinc.md#two-stages) of the edge sincs. The two forms differ by less than −225 dB on full-scale noise. Stereo, one core of an i9-12900K that was busy with other work:

| Conversion | Filter | One stage | Two stages |
| --- | --- | --- | --- |
| 44.1 → 768 kHz | the ten that offer it | 25 to 115 ns a sample, 7 to 254 MB | 6 to 10 ns, 3 to 17 MB |
| 192 → 44.1 kHz | `bell-long` | 280 ns, 4.5 MB | 59 ns, 2.4 MB |
| 48 kHz → DSD2048 | `bell-long` | 10 ns, 214 MB | 0.7 ns, 5 MB |
| 48 kHz → DSD2048 | `bell-xlong-low` | 15 ns, 1,427 MB | 0.7 ns, 17 MB |

`bell-clean-follow` moves its taps, so it sums in the time domain, and its split is another one. A sharp filter that writes straight to 705.6 kHz spends 496 multiplications on every output sample. It can go to a middle rate instead, and a short filter from there. With *e* the frequency (in Nyquists of the low rate) where the sharp filter has reached −300 dB, and *m* the middle rate over the low one,
the short filter must pass all below e/m and stop all above 2 − e/m. A bell centred at 1 does that with σ = 7.94 / (π (1 − e/m)). `split` tries every middle rate that halves the high one and takes the cheapest. For `bell-long` from 44.1 to 2822.4 kHz that is 4x and then 16x, with 83 multiplications.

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
The level of each band is the median of its lines: a steady tone fills a few lines, noise all of them. With the mean, a whistle at 27 kHz, 60 dB below full scale, looked like a rise of 39 dB; with the median it is none.

**Noise at the top of a CD's band.** Where the spectrum rises by 6 dB above 0.75 of Nyquist (16.5 kHz), the filter stays at rest, whatever the folding rule says. In 40 simulated recordings the music alone rose by 5.8 dB at most; a hump of cymbals at 15.5 kHz would count from a start at 0.55, not from 0.65 on (`09_listener.py`, g).

*Why 40 dB.* Weighing lost music against removed error in equal squares puts the cut at Nyquist, so the filter would remove nothing. One per cent is a choice; it is one constant, `FOLD_LIMIT`.

*Why slow.* A filter that follows single notes modulates the treble. So `Follow` judges a 10 s average, needs a clear change (3/4 of a step), and glides. All filters of its bank have one length and one delay; between two neighbours the blend is again a linear-phase filter within 1.4 % of the true shape.

*What it brings*, on simulated recordings (`06_adaptive.py`). Levels in dB against the music above 15 kHz; "lost" is the difference between the wanted music before and after:

| Music, dB per Nyquist | Converter | Cut | Folded sound in the file | Left: fixed / follow | Lost: fixed / follow |
| --- | --- | --- | --- | --- | --- |
| noise, flat | leaky | .88 | −14.1 | −50.0 / −49.8 | −5.3 / −5.3 |
| noise, −40 | leaky | .89 | −23.1 | −62.0 / −58.2 | −10.8 / −11.5 |
| noise, −77 | leaky | .91 | −33.0 | −74.8 / −63.0 | −17.2 / −20.2 |
| notes, −77 | leaky | .91 | −34.1 | −75.9 / −63.9 | −17.6 / −20.7 |
| notes, −40 | folds nothing | .93 | −81.2 | −88.1 / −85.2 | −11.3 / −15.6 |
| noise, −77 | folds nothing | .93 | −92.4 | −102.6 / −98.4 | −17.2 / −22.6 |

High-rate files, noise left compared with the file: 88.2 kHz with DSD noise from 25 kHz −12 dB fixed, −35 dB following; 96 kHz −8 and −34; 192 kHz −3 and −19; 192 kHz with a converter's noise from 45 kHz −14 and −75.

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
A 30 kHz whistle in a 96 kHz file leaves it where it is, and broadband noise 10 to 30 dB up in the last eighth of a CD keeps it at 0.88. The survey goes further there and closes by one edge width. No signal here moved the survey wrongly.

*Not taken:* telling which converter was used (13 to 33 % wrong calls, spectral forensics 5.2); switching at transients (it changes the filter during the attack, and is the subject of US 5,388,221); subtracting the folded part (only its strength is known, not its waveform).
*Why the median.* The mean level just below Nyquist follows single notes, so sparse music looks like a gap (`09_listener.py`, b). The mean level of a band above 20 kHz follows a steady tone, so a whistle would close the filter. The median of the lines does neither.

## Ends and timing

**Fixed filters.** Where a conversion takes two stages, the recording is padded with silence at both ends and trimmed once, at the final rate. So the second stage gets all the ringing of the first ([how](edge-sinc-notes.md#ends-of-a-stream)). N samples give ⌈N · output rate / source rate⌉. `tests/ends.rs` sends five samples through each option at four pairs of rates, alone and between two silences; the results agree within 10⁻¹².

**`bell-clean-follow`** gives its whole tail and tells the host its delay. All positions of the edge have one length, so the delay never changes. For a ratio u/d and H taps on each side it is H/d output samples, and not always a whole number: 2985 from 44.1 to 705.6 kHz, 179.98 from 44.1 to 48. A full tail can take ⌈taps/d⌉ samples. Room for another ⌈u/d⌉ is kept for the last group, before the count is cut to the exact one.

## Extreme inputs

As in the [convolver](resampling.md#garbage-in), NaN, infinity, magnitudes above 10¹² and magnitudes below 10⁻¹⁰⁰ count as silence, in `bell-clean-follow` and in the survey. A block of nothing else gives exact silence. The taps used for one output add up to less than 5 in absolute value, so nothing can overflow and stay in the state.
What the filters *hear* is limited further: `Follow` to ±2, the survey to ±4. A broken sample a second then moves the cut back to rest at most.

## Speed

`Follow` needs 53 MB at most over 195 upward rate pairs. `design()` refuses more than 2²⁵ taps (256 MB). Sorting the taps into the order of use, instead of by phase, saved time for rates across families.

## Public claims we cannot confirm

- "Gauss would be like Bessel" ([2026](https://community.roonlabs.com/t/322881/80)): for the shape of the edge yes, for the step response no.
- "Reaches −300 dB by 22.05 kHz" ([2024](https://community.roonlabs.com/t/261032/249)): the measured edge, continued as a Gaussian, gives −237 dB. The measurement ends at −166 dB, so it cannot decide.
- That a small part before the peak proves minimum phase: any causal filter has a rising main lobe.

## Open

- Listening comparisons, and real recordings for both adaptive forms. `NOTCH`, `RISE` and the survey's 6 to 18 dB should be checked first.
- Sources from 50 to 80 kHz get the high-rate shape of `bell-clean` and so lose treble: at 64 kHz it is 3 dB down at 22.3 kHz.
- How such filters behave with DSD output: we found no published measurement.
- A Kaiser or prolate family with the same edges would ring a quarter shorter at −100 dB. Listening comparisons: open.
