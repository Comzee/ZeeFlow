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
| cosine | 588 (300 dB deep) | 1.32 / 3.53 / 4.51 |

The loud part of the ringing gets 15 % shorter, the part 100 dB down 25 % longer, and the filter needs more samples. `closed-linear` and `deep-linear` of the [classic sincs](classic-sinc.md) are Kaiser filters.
A next step, with the fourth derivative zero too, needs 616 samples and goes on the same way: 1.18 / 4.01 / 5.27 ms.

**How deep.** Beta 22, 28, 32 and 36 give about −165, −212, −245 and −277 dB, and a fall 10.4, 12.0, 12.9 and 13.7 bins wide. 32 was taken because HQPlayer's author gives "about -240 dB" for poly-sinc-ext2, one of this kind ([Audiophile Style, 2020-10-12](https://audiophilestyle.com/forums/topic/60694-help-me-to-understand-filters/)). A filter of 170 dB would be a fifth shorter; the data sheet of a PCM1792A converter states 127 dB of dynamic range.

**Lengths.** With the window fixed, two edges give the length: N = 2 · (width in bins) / (distance of the edges as shares of Nyquist). For `ramp-`: 501.8 → 512, 140.5 → 144, 282.1 → 288, 502.3 → 512, 4025 → 4096, 250.6 → 256, 173 and 175 → 176, 86 and 87 → 88. For `plateau-` the length was the one whose ringing and depth fit best; 480 for `plateau-sharp`
missed 240 dB. For `-gentle` and `-medium` *longer* trials through the same three points were worse at Nyquist.

## Mixed and minimum phase

The method is that of the [classic sincs](classic-sinc-notes.md#the-change-of-phase). Three ways were tried for the mixed one:

- three quarters linear, one quarter minimum phase, kept from −15/16 N to +21/16 N: −265 dB of error below the fall; this is what runs here;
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

Considered and left: another length or phase while playing (moves the sound in time); switching on clicks, as [older patents](plateau.md#where-every-idea-comes-from) do (a click is only one of the cases); always closed (now there as `-fixed`).

**In a 16-bit file** quiet passages end in flat dither noise, and the filter rests closed there.

## Left and right together

At first each channel had its own opening. A test shows what that does: treble that stays open on the left, clicks and a folded tone on the right. A third channel gets the sum of both. With one opening for all, the third output is the sum of the other two to 10⁻¹⁴ at every sample; with an opening for each it is off by up to 6·10⁻⁴, in a test whose treble tones have 1 to 4·10⁻³.

- **The lowest opening counts.** A channel that needs cleaning gets it; the price is that the other loses its top for the same moment. The mean would clean neither.
- **Why a block of delay.** The player computes the channels at the same time on two cores and gives each the same block. Within a block neither knows how far the other has come. So a channel publishes what it heard in this block and filters the block before, for which all have spoken. No channel waits for another, and the result is the same bit for bit in every order.
- **Mono** played through both channels gives exactly what a single channel gives, only later.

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

- "8 times longer" for `plateau-steep`'s model (HQPlayer's [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, p. 31), against 7.7 measured: no contradiction. The measurement counts samples above one step of 32 bits. Ours is exactly 8 times longer and reads 7.6 to 7.7 the same way.
- "Maximal ADC error correction and distortion reduction" (the same manual, section 4.6, of the models of the `tidy-` filters) read literally covers more than a playback filter can reach: that is what lies at the top of the band and nothing below.

## Open

- What the published filters adapt to. A sweep and single samples fit one fixed filter.
- The two thresholds, by ear; and all of the control on real recordings.
- The published depth below about −165 dB.
