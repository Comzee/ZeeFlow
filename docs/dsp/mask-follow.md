# Dither that follows the masking

`Status: built and measured by us` (digital measurements). Nobody has listened yet: what can be heard comes from models of hearing. [Code](../../host/engine/crates/dsp-dither/src/follow.rs), [the other choices](dither.md#the-choices).

**`mask-follow`** is a noise shaper for DACs with 16 to 20 good bits at 44.1 to 192 kHz. A loud sound hides a little hiss near its own frequency. This shaper moves some of the rounding noise there, away from the parts of the spectrum where nothing covers it. When the sound dies away it goes back to a fixed curve for listening in quiet. The music itself is not changed.

**Who takes it:** 16 good bits, 44.1 or 48 kHz, a loud system, all kinds of music. With 24 good bits take `triangular`; from 88.2 kHz up `ladder-quiet` is under hearing too, with less noise in all.

## What you gain

16 bits, a full-scale sine at 105 dB SPL, masking counted. How much less audible the noise is than that of the best older shaper for the same piece, in dB, mean over the pieces and the piece with the least gain:

| | `mask-follow` | [`hearing-16`](dither-follow.md) | `music-16` | `ladder-quiet` |
| --- | --- | --- | --- | --- |
| 11 pieces at 44.1 kHz | 8.2 / **4.1** | 8.7 / 2.7 | 6.5 / −0.9 | 5.8 / 1.2 |
| 7 pieces at 96 kHz | 14.7 / 7.2 | 16.3 / 8.1 | 13.4 / 3.9 | 8.2 / −2.6 |

Its noise was never over the threshold in any hearing band at any moment, speech and the gaps in it included.

**It moves little.** The curve changes by at most 4.9 dB, and most of the gain comes from its fixed part: held still, it lost 0.3 dB on average in our own test. Do not expect to hear it move.

## What you pay

- **The most noise in all** of the shapers for these rates: −81.4 dBFS at 16 bits and 44.1 kHz, against −83.3 with `hearing-16`, −90.4 with `ladder-quiet` and −93.3 with `triangular`. At 44.1 and 48 kHz it lies above 14 kHz, from 88.2 kHz up above 20 kHz.
- **Computing:** 20 to 22 ns for each sample, 0.8 % of one core for stereo at 192 kHz. `hearing-16` takes 7.
- **Headroom:** leave 0.01 dB, as with the other shapers.
- In mono a sound in the middle hides hiss that differs between the channels less well than a test with one ear says. 15 dB of the reserve below are for that.

## How it works

Two filters without feedback work on the past rounding errors, one after the other.

1. **The quiet one**, 32 taps, is solved when a stream starts: the least noise weighted by the threshold of hearing, for +12 dB of noise in all up to 48 kHz and +11 dB above. A small extra weight protects the bass, where the ear's bands are narrow, and 14 to 18 kHz, where ears differ most.
2. **The moving one**, 16 taps, is solved every 2.7 to 2.9 ms from a spectrum of the last 5 to 6 ms of the **input**. Up to 14 kHz each part of the spectrum gets some credit if the music there is loud enough to cover noise 52 dB below it, and only if two spectra in a row say so. The filter puts noise where there is credit, and glides from one setting to the next.

**Why moving it is safe** ([the tests](../../host/engine/crates/dsp-dither/tests/follow.rs)):

- The settings come from the music alone, never from the errors. Each error has a mean of zero whatever came before, so there is no distortion.
- The taps of the moving filter add up to at most 0.75. So its gain stays between 0.25 and 1.75 at every frequency: a completely wrong guess adds at most 4.9 dB of noise.
- No word is farther than 32 steps from the music, whatever comes in. Words are clipped outside the loop; broken numbers count as silence.
- After a cut to silence it is back at the quiet curve within 16 ms.
- Nothing is allocated while music plays, and there is no delay.

The words are checked against [50-digit arithmetic](../../host/engine/crates/dsp-dither/design/reference_follow.py) at 44.1, 96 and 192 kHz.

## Sources

Least squares from a masking curve that changes with the music: D. De Koning and W. Verhelst, 2001 to 2003, through [our survey](../research/dsp/06-dither-noise-shaping/psychoacoustic-shapers.md). Threshold and bands of the ear: ISO 389-7:2005, Glasberg and Moore, through [our survey](../research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md). Error feedback, dither and random numbers: as in [dither.md](dither.md#where-every-idea-comes-from). The two filters, the weights, the credit rule and the limits are ours.
