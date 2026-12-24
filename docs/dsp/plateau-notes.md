# Plateau and ramp filters: notes

The long version of [plateau.md](plateau.md): the two windows, the control that listens, what we tried, and what is open. Published figures are those of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (dataset hqp-atlas v1, 2026-11-19, CC BY 4.0). N is a filter's length in samples of the lower rate; a bin is one cycle per N samples.

## The two windows

A sinc filter falls the way the running sum of its window's spectrum W rises. The slope at the middle is W at zero, and how long the slope stays the same depends on W's curvature there. A Kaiser window has its peak there, so the fall is steepest at one point. Published decay curves of this family miss every Kaiser window by 4 to 6 dB
(rms) and show a change of sign in the ringing. Two windows meet them:

- **Cosine times Kaiser** (`plateau-`): the mean of two filters with neighbouring cuts. Its spacing is a free number, so three published points can be met exactly.
- **Parabola times Kaiser** (`ramp-`): (1 − c·u²) · I0(β√(1−u²)), with c such that W has no curvature at zero. It meets the published decay within 0.12 to 0.41 dB rms.

**The c of the parabola.** Let M₂ and M₄ be the integrals of u² and u⁴ over the Kaiser window. The curvature of W at zero is −(M₂ − c·M₄), so c = M₂/M₄. The window's transform is known: 2·i₀(z) with z² = β² − ω² and i₀(z) = sinh(z)/z. Expanding it in ω² by the rule (1/z · d/dz)ᵏ i₀ = iₖ/zᵏ gives M₂ = 2·i₁(β)/β and M₄ = 6·i₂(β)/β², hence

    c = β · i₁(β) / (3 · i₂(β)),   i₁/i₀ = coth β − 1/β,   i₂/i₀ = 1 − 3·(i₁/i₀)/β

For β = 32 that is 11.3656, the same by integration ([`windows.py`](../../host/engine/crates/dsp-plateau/design/windows.py)). The window changes its sign at 0.297 of the half length.

**Beside a Kaiser window.** With equal edges (−0.1 dB at 20.60, −100 dB from 21.71 kHz) and about 245 dB of depth or more:

| Window | Length, samples | Ringing above −60 / −100 / −140 dB, ms |
| --- | --- | --- |
| Kaiser | 406 | 1.54 / 2.80 / 3.56 |
| parabola | 512 | 1.30 / 3.51 / 4.46 |
| cosine | 570 (299 dB deep) | 1.30 / 3.53 / 4.49 |

The loud part of the ringing gets 15 % shorter, the part 100 dB down 25 % longer, and the filter needs more samples. `deep-linear` of the [classic sincs](classic-sinc.md) is a Kaiser filter.
A next step, with the fourth derivative zero too, needs 616 samples and goes on the same way: 1.18 / 4.01 / 5.27 ms.

**How deep.** Beta 22, 28, 32 and 36 give about −165, −212, −245 and −277 dB, and a fall 10.4, 12.0, 12.9 and 13.7 bins wide. 32 was taken because HQPlayer's author gives "about -240 dB" for poly-sinc-ext2, one of this kind ([Audiophile Style, 2020-10-12](https://audiophilestyle.com/forums/topic/60694-help-me-to-understand-filters/)). A filter of 170 dB would be a fifth shorter; the data sheet of a PCM1792A converter states 127 dB of dynamic range.

**Lengths of the ramps.** With the window fixed, two edges give the length: N = 2 · (width in bins) / (distance of the edges as shares of Nyquist): 501.8 → 512, 140.5 → 144, 282.1 → 288, 502.3 → 512, 4025 → 4096, 250.6 → 256, 173 and 175 → 176, 86 and 87 → 88.

**The numbers of the plateaus.** Three edges leave one of the four numbers open, and the depth of the window with it. The published decay settles it. [`fit.py`](../../host/engine/crates/dsp-classic-sinc/design/fit.py), which the [classic sincs](classic-sinc-notes.md#two-sets-of-numbers) share, holds each filter against every bin of it down to −150 dB:

| Filter | Length, beta, spread, cut | Decay misses by, dB rms / largest | Best plain Kaiser window |
| --- | --- | --- | --- |
| `plateau-sharp` | 559, 32.618, 3.745, 0.95349 | 0.10 / 0.7 | 5.8 / 18 |
| `plateau-gentle` | 134, 24.450, 3.268, 0.95349 | 0.10 / 0.5 | 7.3 / 20 |
| `plateau-medium` | 269, 24.438, 3.271, 0.93027 | 0.07 / 0.5 | 5.2 / 18 |
| `plateau-long` | 559, 32.612, 3.743, 0.93025 | 0.09 / 0.6 | 5.6 / 17 |
| `plateau-steep`, `-full` | 4472, 32.579, 3.743, 0.93027 and 0.98838 | 0.05 / 0.2 | not tried |
| `plateau-early-` | 283, 33.510, 3.793, 0.84368 | 0.09 / 0.4 | 7.0 / 23 |
| `tidy-plateau`, clean | 180, 28.597, 3.517, 0.87995; hi-res 89, 28.277, 3.500, 0.72492 | 0.12 / 0.6; 0.50 / 2.3 | 6.6 / 19 |
| `tidy-steep`, clean | 173, 24.334, 1.025, 0.88003; hi-res 86, 24.327, 1.019, 0.72501 | 0.06 / 0.1; 0.15 / 0.4 | 0.05 / 0.1 |

- `plateau-steep` and `-full` are eight times `plateau-sharp` to the sample, and the same window gives both.
- `tidy-steep` fits a plain Kaiser window from CD rates as well as its own (167 samples); from hi-res the pair is the closer one. Its spread is one bin.
- A `plateau-early-` of 280 samples would meet 7 more of 122 printed figures by fractions of a hertz, and miss the decay by a little more.

## Mixed and minimum phase

The method is that of the [classic sincs](classic-sinc-notes.md#other-phases), at the output rate. Three ways were tried for the mixed one:

- three quarters linear, one quarter minimum phase, kept from −15/16 N to +21/16 N: less than −245 dB is cut off; this is what runs here;
- 0.27 of the minimum phase, with the rotation around the deep stopband smoothed by a bell curve, so that a shorter filter is enough (N/2 + 80 before and N/2 + 96 after): −263 dB, 0.6 ms shorter to the last visible sample than published;
- a plain quarter in 64 bits: tails up to 186 ms after the click, which were rounding noise. That is how the need for wider numbers showed.

The quarter is not a guess: the published spread of the delay is 244.8 and 979.4 µs at 44.1 kHz, 225.0 and 899.9 µs at 48 kHz, 1 to 4.00 both times.

## The control that listens

Constants and what we saw when we changed them ([`adaptive.py`](../../host/engine/crates/dsp-plateau/design/adaptive.py)):

- **What it measures.** For treble that falls by s dB per kHz, the top band against the reference band falls by 3.5 dB per dB/kHz, nearly the same for four models of recording converters. So it measures the slope of the music, not the converter.
- **Thresholds.** If folded sound counts 20 dB more than missing treble, the clean and the open filter break even at −5 dB; if it counts 30 dB more, at −18 dB. The two thresholds, −10 and −20 dB, lie across that range.
- **Lower edge of the top band, 0.90.** A folded tone at 20.6 kHz, 10 dB under the treble, should close the filter. From 0.93 it stays 43 % open, from 0.90 9 %. From 0.87 it also closes for real treble at 19.5 kHz.
- **Hold, 20 ms.** Bridges the gaps between the pulses of a low note. Both levels fade alike, so their ratio stays.
- **Clicks.** The click rings 0.53 ms above −60 dB before its peak through the clean filter, 1.33 ms through a fixed one of 512 samples.
- **Hi-res**, 192 kHz: music with converter noise rising from 60 kHz keeps it closed (what lies above 77 kHz comes out 40 dB lower); the same music without the noise leaves it half open.

Considered and left: another length or phase while playing (moves the sound in time); switching on clicks, as [older patents](plateau.md#where-every-idea-comes-from) do (a click is only one of the cases); always closed (there as `-fixed`).

**In a 16-bit file** quiet passages end in flat dither noise, and the filter rests closed there.

## Isolated treble

The two bands alone do not show how a recording falls. A single tone at 18.5 kHz fills the lower one and leaves the upper one empty, as music that has died away before Nyquist does. A sweep would open and close the filter on its way up.

So the listener also measures the sound below the two bands: six two-point means in a row, centred on the probes. For a tone at a fraction p of Nyquist the power behind them is cos¹²(πp/2) of the whole, 0.079 at p = 0.4 and 0.0017 at 0.6. Both powers are held for the same 20 ms as those of the bands. The opening is multiplied by a factor that rises from 0 at a ratio of 0.01 to 1 at 0.04.

A five-second sweep from 10 Hz to Nyquist then gives the −3 dB point of a single click within 0.1 Hz: 19,033, 20,716, 30,478 and 33,173 Hz for `tidy-plateau` from 44.1, 48, 88.2 and 96 kHz, 19,173, 20,868, 31,040 and 33,785 Hz for `tidy-steep`. The price: a recording with high treble only stays clean even if its top needs no repair.

## Moving gain

There is one opening for each sample of the source, and from 44.1 to 705.6 kHz 16 new samples for each of them. Held for that long, the opening would move in steps, and steps at the source rate make images of every change. The opening between two source samples is therefore a cubic B-spline over the last four. Its weights are not negative and sum to one. It runs two source samples behind, so nothing has to be read ahead.

*Measured* from 44.1 to 705.6 kHz with tones of 1, 17 and 19 kHz at amplitudes of 0.3, 0.02 and 0.01, and one of 21.6 kHz at 0.03 that goes on and off 2.5 times a second, in the middle 0.8 s of one second under a Hann window:

| | Strongest component above 44.1 kHz | At 19.010 kHz, beside the tone of 19 kHz |
| --- | --- | --- |
| `tidy-plateau` | −231 dBFS | −77 dBFS |
| `tidy-steep` | −234 dBFS | −81 dBFS |

The second column is the opening and closing itself, which the spline leaves as it is.

## Left and right together

Two channels with an opening each would drift apart. A test shows what that does: treble that stays open on the left, clicks and a folded tone on the right. A third channel gets the sum of both. With one opening for all, the third output is the sum of the other two to 10⁻¹⁴ at every sample; with an opening for each it is off by up to 6·10⁻⁴, in a test whose treble tones have 1 to 4·10⁻³.

- **The lowest opening counts.** A channel that needs cleaning gets it; the price is that the other loses its top for the same moment. The mean would clean neither.
- **Why a block of delay.** The player computes the channels at the same time on two cores and gives each the same block. Within a block neither knows how far the other has come. So a channel publishes what it heard in this block and filters the block before, for which all have spoken. No channel waits for another, and the result is the same bit for bit in every order.
- **Mono** played through both channels gives exactly what a single channel gives, only later.

**How they share it.** Each channel has a ring of openings that only it writes to, and a count of those already written. Reading and writing take no lock. While one channel reads the block before, another may write the present one, so a ring holds two blocks, the 65,536 samples a convolver may hold back, and three for the spline. The last openings stay until every channel has played out its end.

**Calls of any length give the same samples.** Room for calls of B = 131,072 source samples is made at the start. That is 40 ms at 3.072 MHz, or 3 s at 44.1 kHz. The ring and the music held back take 8·(3B + 65,539) bytes, 3.7 MB, for each linked channel. Playing asks for no memory up to that length. In a longer call a channel still has to keep the whole call, because the others have not heard theirs yet: it makes a ring for twice, four times or more the length, moves its openings there, and keeps it for the next long call.
The filtering itself runs in pieces of 4,096 samples. `Plateau::with_block_limit` sets another B. A single channel needs no room for whole calls.

## Hearing the recording first

The other way to adapt: go through the whole recording, find one number, and play with one fixed filter. Nothing moves during the music, and left and right are treated alike. The rule we tried, for sources below 50 kHz (in brackets from there up):

1. Cut the recording into frames of 2048 samples under a Hann window to the 4th power.
2. Take the median power of the lines from 0.95 (0.86) of Nyquist up, the edge, and from 0.68 to 0.82 (0.48 to 0.63), the shoulder. A median ignores single tones.
3. Skip frames under −120 dB; ask for at least four.
4. Score each frame: 0 if the edge is up to 3 dB stronger than the shoulder, 1 from 15 dB on; times 0 at −110 dB of edge level to 1 at −90 dB. The strength is the mean of all frames.
5. `Plateau::lowered(strength)`: the cut goes down by up to 0.05 (0.12) of Nyquist, which keeps −0.1 dB above 17 kHz (21.6 kHz).

| From 44.1 kHz | −3 dB at | Flat noise put in above 0.84 of Nyquist |
| --- | --- | --- |
| `tidy-plateau-fixed`, strength 0 / 1 | 19.03 / 17.93 kHz | −7.9 / −20.3 dB |
| `tidy-steep-fixed`, strength 0 / 1 | 19.17 / 18.07 kHz | −7.3 / −24.1 dB |

Silence, single tones, repeated clicks and white noise gave a strength of 0 to 0.002; a 6 dB step up near the edge 0.27; lasting noise 1; the same noise in half of the recording 0.5.

It did not become a filter in the list for two reasons. The player has no step that hears a recording in advance. And the rule asks for a top that is *louder* than the treble under it, which music hardly ever is; it finds recordings with rising converter noise, not folded music. The survey of the [Gaussian filters](gauss.md) asks the same question and is in the
code (`dsp_gauss::Survey`); its `strength()` can be handed to `lowered`.

## Ratios

- One table for 44.1 → 768 kHz needs 2560 branches, 84 MB for the longest filters. In plain sums it ran at half of real time, two stages at 2.7 times.
- A second filter of 20 samples is enough behind a first stage of 8x or more; downward, with a middle rate of 2 to 4 times the output, it takes 36.

## Public words, checked

- "8 times longer" for `plateau-steep`'s model (HQPlayer's [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, p. 31), against 7.7 measured: no contradiction. The measurement counts samples above one step of 32 bits. Ours is exactly 8 times longer and reads the same way.
- "Maximal ADC error correction and distortion reduction" (the same manual, section 4.6, of the models of the `tidy-` filters) read literally covers more than a playback filter can reach: that is what lies at the top of the band and nothing below.

## Open

- What the published filters adapt to. A sweep and single samples fit one fixed filter.
- The two thresholds, by ear; and all of the control on real recordings.
- The published depth below about −165 dB.
