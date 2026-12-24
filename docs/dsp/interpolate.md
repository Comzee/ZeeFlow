# Very long sinc filters, and a converter between any two rates

`Status: built and measured by us` (digital measurements; clock drift simulated). Code: [`host/engine/crates/dsp-interpolate`](../../host/engine/crates/dsp-interpolate/src/lib.rs). More detail, dead ends and open questions: [interpolate-notes.md](interpolate-notes.md).

Theory gives one exact formula for the points between the samples of a recording: a weighted sum over all samples, with weights that follow the curve sin(πt)/πt. It never ends, so it has to be cut somewhere. Three families make the sum finite.

- **`sinh-sinc-*`** cut it very late: 8 thousand to 16 million weights ("taps"). They keep everything the recording holds and give every original sample back unchanged. They only raise the rate.
- **`periodic-*`** sum a finite set of frequencies on overlapping blocks. Their response depends slightly on where the music falls in a block.
- **`free-ratio*`** cut it early, but work out the weights anew for each output sample. So the ratio between the two rates can be any number, and may change while the music plays.

**What they are for:** the fixed long ones for interpolation as close to the theory as the length allows, with the original samples kept. `free-ratio` for two devices on two clocks (a turntable or a TV into a DAC that keeps its own time), for odd rates, and for live sound.
**What others do differently:** the fixed long ones let through what lies between 22.05 and 22.08 kHz, and they keep the ringing that the recording's own converter left at the edge. Filters that are closed at 22.05 kHz remove it, such as [`cascade-512`](cascade.md) and [`bell-long`](gauss.md).

## The choices

For a fixed response or a moving clock use the table below. The [periodic filters](#periodic-filters) have a separate table. The largest ratio in either direction is 16,384. The fixed long filters only go up. All channels use 64-bit floating point.

| If you want | Take | You pay |
| --- | --- | --- |
| **The long kind. Start within this family** | `sinh-sinc-8k`: −0.1 dB at 22.03 kHz, −100 dB from 22.08 kHz, 0.3 % of a core | rings 50 ms on each side above −100 dB; 0.8 s of music ahead |
| The same, deeper | `sinh-sinc-16k`: −0.1 dB at 22.04 kHz; what is left beyond the edge lies at −195 instead of −148 dB | rings 80 ms; 1.1 s of music ahead |
| A million taps at every output rate | `sinh-sinc-1m` | 0.9 s of music ahead at 705.6 kHz, 7 s at 88.2 kHz |
| 16 million taps | `sinh-sinc-16m` | 15 s of music ahead and 0.12 GB for stereo at 705.6 kHz; 119 s and 0.93 GB at 88.2 kHz |
| **Two clocks, or live sound. Start here** | `free-ratio`: any rate to any other, 2 ms of music ahead, rings 0.8 ms | −0.1 dB at 21.2 kHz; what lies just above 22.05 kHz passes or, going down, folds back into the top 2 kHz |
| The same without folding | `free-ratio-closed`: closed at the lower rate's limit | −0.1 dB at 20.8 kHz; rings 1.5 ms; 4.6 ms of music ahead |
| A shorter reach on two clocks | `free-ratio-short` or `FreeRatio::short`, 1.6 ms ahead at 16× | −0.1 dB at 21.12 kHz, images at −125 dB at 16× |

**Music ahead** is how much of the recording a filter must have read before its first sample can go out. For a track that the host already holds in memory it is not a wait for the listener: with `sinh-sinc-16m` and music of 44.1 kHz the sound begins 0.3 s after play at 705.6 kHz and 2 s after it at 88.2 kHz. While a track is still loading, and with a live source, it is a wait.
**By length.** More taps bring the sum closer to the endless one of the theory. Between 8k and 16M the tone changes between 22.03 and 22.08 kHz, and the ringing at 22.05 kHz gets longer and fainter: from 50 to 233 ms above −100 dB. The sizes are there to compare.
**By DAC.** The fixed long filters keep the images of audible sound at least 190 dB down; the noise of the quietest DACs lies near −130 dB.
**By recording.** A click from a steep converter comes out with that converter's ringing as it was. A file cut hard at 22.05 kHz gets the longest ringing, a recording made at 96 kHz none at all: it has nothing at the edge.

### Sound figures, 44.1 → 705.6 kHz

Measured on a click through the finished filter (`cargo run --release -p dsp-interpolate --example interpolate`). Ringing in ms above −60 / −100 dB, the same before and after. For 48 kHz multiply frequencies by 1.088; for 88.2 kHz by 2, and halve the times (not for `1m` and `16m`: their length counts at the output). "Images" is the strongest image of any tone up to 20 kHz.

| Name | −0.1 / −3 / −100 dB at, kHz | At 20 kHz | At 22.05 kHz | Images | Rings | Overshoot |
| --- | --- | --- | --- | --- | --- | --- |
| **`sinh-sinc-8k`** | 22.03 / 22.05 / 22.08 | 0 dB | −6 dB | −219 dB | 6.9 / 50 | 14 % |
| `sinh-sinc-16k` | 22.04 / 22.05 / 22.07 | 0 | −6 | −245 | 7.1 / 80 | 14 % |
| `sinh-sinc-1m` | 22.05 / 22.05 / 22.05 | 0 | −6 | −245 | 7.2 / 233 | 14 % |
| **`free-ratio`** | 21.17 / 21.83 / 23.55 | 0 | −6 | −191 | 0.8 / 1.3 | 14 % |
| `free-ratio-closed` | 20.84 / 21.13 / 21.90 | 0 | −195 | −228 | 1.5 / 2.8 | 14 % |

`sinh-sinc-16m` reaches 12 seconds to each side here and was not read off this way; its figures are those of `-1m` at 16 times the output rate. Leave 3 dB of headroom before any of them. For scale: one step of 24 bits is −138 dB of full scale.

**Going down** with `free-ratio`: a tone 2 % above the new limit comes back only 18 dB weaker, one 8 % above it 188 dB weaker. With `free-ratio-closed` both are gone, −215 dB.

### Periodic filters

An impulse at 44.1 → 705.6 kHz, median of 32 positions for image rejection and attenuation. The span is the full length for a position away from a block boundary. Music ahead counts the samples that have to arrive before output can start.

| Name | Purpose | Images | At 22.05 kHz | Span | Music ahead |
| --- | --- | --- | --- | --- | --- |
| `periodic-light` | one view of each point, half as many transforms | −70.5 dB | 0 to −2.5 dB | 371.5 ms | 278.6 ms |
| `periodic-16k` | average two views for a steadier edge | −70.7 dB | −1.16 dB | 464.4 ms | 278.6 ms |
| `periodic-1m` | length fixed at the output, weaker images here | −82.7 dB | −1.16 dB | 1,857.6 ms | 1,114.6 ms |
| `periodic-16m` | the same length in time at 16 times this output rate | — | — | 1,857.6 ms at 11.2896 MHz | 1,114.6 ms there |

**Images against the fixed filters.** Strongest image of any tone up to 20 kHz, in dB, for one click (`cargo run --release -p dsp-interpolate --example interpolate figures 44100 705600`, and the other rates in its place). With the periodic filters the figure depends on the place of the click:

| From → to, kHz | `sinh-sinc-8k` | `sinh-sinc-16k` | `sinh-sinc-1m` | `periodic-light` | `periodic-16k` | `periodic-1m` |
| --- | --- | --- | --- | --- | --- | --- |
| 44.1 → 705.6 | −219 | −245 | −245 | −71 | −75 | −86 |
| 48 → 768 | −225 | −245 | −245 | −77 | −84 | −98 |
| 88.2 → 705.6 | −238 | −248 | −248 | −86 | −87 | −104 |
| 96 → 768 | −239 | −248 | −248 | −87 | −95 | −115 |

The images of the fixed filters lie 124 to 174 dB lower. One step of 24 bits is −138 dB: those of the fixed filters lie below it, those of the periodic ones above.

The ratio has to be a power of two. Unity is a cleaned pass-through. The 16 million version starts at 64×, so it is not in the host's list, whose filters end at 768 kHz; a program of your own adds it with `dsp_interpolate::register_high_rate`. The times for it are from the block lengths.
The result depends on where the music falls in a block: the same loud noise, with one second of silence ahead, came out up to −52 dB different in single samples (`periodic-16k`, 44.1 → 705.6 kHz). The other three give the original music an especially narrow edge but leave appreciable energy above it. With a tone alternating between +1 and −1, the value at those instants can reach 1.75. With the light version the peak between those instants reached +5.001 dB. Allow 6 dB for this test signal. There is no limiter here.

The figures below are image rejection in dB from the source rate less 20 kHz on, median of 32 places of the click for the periodic filters, measured with half-scale impulses and 32-bit rounding at the output. The 8× and 16× short designs have different last stages.

| From → to, kHz | Light | 16k | 1m | Free ratio, short |
| --- | --- | --- | --- | --- |
| 44.1 → 705.6 | 70.5 | 70.7 | 82.7 | 125.2 |
| 48 → 768 | 75.6 | 75.7 | 87.7 | 125.2 |
| 88.2 → 705.6 | 85.7 | 85.8 | 103.8 | 153.0 |
| 96 → 768 | 86.3 | 86.4 | 104.3 | 153.0 |

### Cost

One channel of the fixed and free filters, share of one core of an i9-12900K:

| | to 88.2 kHz | to 705.6 kHz | to 11.3 MHz (DSD256 rate) | to 45.2 MHz (DSD1024) |
| --- | --- | --- | --- | --- |
| `sinh-sinc-8k`, `-16k` | 0.1 % | 0.3 % | 1.6 % | 6 to 8 % |
| `sinh-sinc-1m` | 0.5 % | 0.4 % | 1.6 % | 5 % |
| `sinh-sinc-16m` | 0.5 % | 0.6 % | 1.8 % | 6 % |
| `free-ratio` | 0.4 % | 1.0 % | 4.6 % | 16 % |
| `free-ratio-closed` | 0.7 % | 1.3 % | 4.9 % | 16 to 29 % |

The others, stereo in one thread, 44.1 → 705.6 kHz, on another machine that was shared with other jobs: `periodic-light` 39 times real time, `periodic-16k` 34, `free-ratio-short` 33, `periodic-1m` 10.5.

The price of length is memory and music ahead more than computing. `sinh-sinc-16m` holds, for both channels of 44.1 kHz music, 0.93 GB to 88.2 kHz, 0.44 GB to 176.4 kHz and 0.12 GB to 705.6 kHz (measured in the host). (Not measured on an ARM board.) The long ones work in blocks: `16m` does up to 0.23 s of work in one go to 88.2 kHz, 0.03 s to 705.6 kHz, which the player's buffer has to cover. A seek with it at 88.2 kHz left a short gap in the sound, at 705.6 kHz none.
`free-ratio` works evenly, sample by sample. Designing takes 0.3 to 80 ms, for `16m` at ×2 0.7 s. Each channel can have its own core.

## How it works

**The fixed formula.** `weight(t) = sin(πt)/πt × sinh(β√(1−u²)) / sinh β`, where t is the distance in samples and u the same as a share of the reach. The second part, a *window*, lets the weights fade to zero at the ends. Cutting the curve off without it leaves images at −78 dB even with 16 thousand taps.
At a distance of whole samples the first part is exactly 0, and at 0 it is 1: that is why the original samples come back.

**The fixed long ones, cheaply.** A single filter from 44.1 to 705.6 kHz would need 262 thousand weights for the 16k one, and 16 million for `16m`. Instead the long filter only doubles the rate. Half of its outputs are then original samples, simply copied; the others are one long sum, done with Fourier transforms by the engine's [convolver](resampling.md).
A short filter does the rest of the way. The result is the same as with the single filter to −238 dB (tested). The original samples come back bit for bit at twice the rate, and to −220 dB or better above it.

**The first and the last sample.** A filter rings before a sound as well as after it. The short filter behind the long one must see that ringing also where a track is loud from its first sample on. So a few zeros run ahead of the music and behind it, and what comes out for them is dropped. A track cut out of loud music then begins and ends as it would with silence around it, to −290 dB; without the zeros the last millisecond is off by up to −25 dB ([notes](interpolate-notes.md#the-first-and-the-last-sample)).

**Periodic interpolation.** A real transform gives a sum of cosines and sines. Keep both terms at the old Nyquist frequency and evaluate the sum on a denser grid. Use only the middle half of each block and taper the outer quarters of its input. Light moves on by half a block, the others by a quarter. The [notes](interpolate-notes.md#periodic-interpolation) give the sum, the reason for the two end terms and what they change at the original samples.

**Any ratio.** First the rate is doubled with the filter that makes the edge. Then comes the moving part: for each output sample, 36 weights are worked out from short polynomials for exactly the moment that is due. A last short filter goes to very high rates. Downwards it runs the other way round, with the edge at the end.
The moment is kept as a whole number of 128 bits, 64 of them for the fraction. The ratio is right to 10⁻¹⁹, and nothing adds up: after three hours the tone is where it should be, as far as a 64-bit number can show.

The short version uses a Kaiser edge spanning 128 samples at the lower rate, and 24 weights for each moving sum going up. At a final doubling from 8× it adds a 12-weight Kaiser stage. Going down it uses the longer moving sum. The closed version filters on both sides of the moving sum when drift can make either clock the lower one. That costs another 4.4 ms or so at 44.1 kHz.

**Following a clock.** `FreeRatio::set_drift` says how much faster the source runs (at most 5 %); the speed then glides there, so the pitch never jumps. `ClockFollower` finds that number from how full the buffer between the two devices is. In a simulation of two clocks 120 ppm apart that also wandered, the buffer stayed within 0.06 ms.
**The host does not call them yet**: from the list of filters `free-ratio` runs at the fixed ratio of the two rates.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| That an interpolator by explicit formula, in lengths from 16 thousand to 16 million taps, and a converter for free ratios are of use | [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6 |
| 16,384 taps, counted per source sample | its author, [Roon Community, 2015](https://community.roonlabs.com/t/6210/34) |
| The curve sin(πt)/πt | textbook: Whittaker, Kotelnikov, Shannon |
| The sinh window, and β from length and band edge | [Kircheis, Potts, Tasche 2024](https://arxiv.org/abs/2407.16401), eq. 1.6 and Theorem 4.2 |
| Which window of ten; β 17, 20 and 22.5; 8,192, 160, 36 and 20 taps; polynomials | new here: [`formulas.py`](../../host/engine/crates/dsp-interpolate/design/formulas.py), [`parameters.py`](../../host/engine/crates/dsp-interpolate/design/parameters.py). 160 was chosen against the edge that the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (CC BY 4.0) publishes for a converter of this kind |
| Closing at the lower limit (384 taps, −6 dB at 0.9627 of it) | new here: [notes](interpolate-notes.md#the-closed-one) |
| Edge at the lowest rate, wide stages after; tables for fixed ratios | Crochiere and Rabiner, *Multirate Digital Signal Processing* |
| Weights as polynomials in time | textbook: interpolation at Chebyshev points; the idea of a table read between its entries: [J. O. Smith](https://ccrma.stanford.edu/~jos/resample/) |
| Position in 64 + 64 bits, glide, whole-number delay | new here: [notes](interpolate-notes.md#exact-time) |
| Zeros around the music | new here: [notes](interpolate-notes.md#the-first-and-the-last-sample) |
| The control loop of `ClockFollower` | textbook: second-order phase-locked loop |

The periodic and short designs are independent models of published behaviour. See [design and measurements](interpolate-notes.md#periodic-interpolation), using the [Sautium HQPlayer Atlas](https://sautium.net/hqplayer/atlas/) v1 (2026), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The measured responses constrain the choice of formula. The other program's formula is unpublished.
A patent lies near: [US 7,890,563 B2](https://patents.google.com/patent/US7890563B2/en) (Analog Devices, filed 14 March 2006, granted 15 February 2011) describes working out one set of weights per moment and using it for all channels. Our code works them out for each channel by itself. Read the claims before you change that. This is a remark, not legal advice.

## Open

- Listening comparisons; the four lengths are there to try.
- Two real clocks: so far simulated.
- What long, faint ringing at 22.05 kHz does to the ear: [the evidence](../research/dsp/05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md) so far.
