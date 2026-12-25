# `hearing-16` and `music-16`: the hiss that is hardest to hear

`Status: built and measured by us` (digital measurements). Nobody has listened yet: what can be heard comes from models of hearing. Code: [`host/engine/crates/dsp-dither-follow`](../../host/engine/crates/dsp-dither-follow/src/lib.rs). First read [dither and noise shaping](dither.md): what a shaper is for, and which DAC needs one.

At 44.1 and 48 kHz there is hardly any place above hearing to put the hiss of the last rounding. So every curve is a compromise, and these two are made for quiet music on a loud system, with a DAC of 16 good bits.

- **`hearing-16`** keeps one curve: of all filters with sixteen taps and the same noise in all, the one whose noise is hardest to hear in silence.
- **`music-16`** starts from the same curve and moves it with the music, about 350 times a second, to where the music hides the noise. **For 5 to 10 ms after a sound stops, its noise lies bare.**

## Which one

| Your case | Take |
| --- | --- |
| any rate, any DAC with 16 to 20 good bits, or ears and tweeters that mind treble | [`ladder-quiet`](ladder.md), not one of these |
| quiet music played loud, 44.1 or 48 kHz | **`hearing-16`** |
| only quiet music that is **held**: strings, an organ, soft bells | `music-16` can be 2 to 6 dB better |
| speech, percussion, anything that stops, and you want a curve that follows the music | [`mask-follow`](mask-follow.md) or `hearing-16`, **not `music-16`** |
| 24 good bits, or 176.4 kHz and up | `triangular`, or `ladder-quiet`: nobody hears a difference |

Both take 16 to 32 bits at 44.1, 48, 88.2, 96, 176.4 and 192 kHz.

## Side by side

Noise over what the music hides at that moment, in the worst hearing band, 99 % of the time / the worst millisecond. 0 dB is the edge of being heard. 16 bits at 44.1 kHz, full scale at 105 dB SPL. "Older" is the best of the older shapers, chosen anew for each piece.

| Music | Older | `hearing-16` | `music-16` | `mask-follow` |
| --- | --- | --- | --- | --- |
| quiet strings | −13 / −11 | −15 / −15 | **−21 / −18** | −17 / −16 |
| flute | −5 / −3 | −15 / −14 | −15 / −9 | −14 / −12 |
| dense | −63 / −57 | −67 / −62 | −64 / −59 | −67 / −62 |
| hard stops | −4 / −2 | −15 / −14 | −11 / **+1.6** | −14 / −12 |
| noise with gaps | −4 / −3 | −15 / −14 | −6 / **+0.4** | −14 / −12 |
| speech | −4 / −3 | **−15 / −14** | −3 / **+6.5** | −14 / −13 |
| 11 pieces, gain over the older, mean / least | | **8.7** / 2.7 | 6.5 / −0.9 | 8.2 / **4.1** |
| the same without a model of masking | | **9.6 / 4.4** | 3.7 / −9.4 | 8.5 / 4.2 |
| 7 pieces at 96 kHz, mean / least | | **16.3 / 8.1** | 13.4 / 3.9 | 14.7 / 7.2 |

With the system 10 dB louder `hearing-16` still stays under the threshold in every hearing band of every piece. So a shaper that follows the music has nothing audible left to win there, and the gain of `music-16` with strings is a reserve, 15 dB under hearing already.

## What you pay

Noise in silence, dB against `triangular`:

| Rate | 0–10 kHz | 0–20 kHz | Noise in all | Peak |
| --- | --- | --- | --- | --- |
| 44.1 | −6.6 | +8.7 | +10.0 | +16 at 20 kHz |
| 96 | −20.3 | +0.8 | +8.0 | +12 at 22 kHz |
| 176.4 | −42.0 | −13.4 | +9.0 | +12 at 32 kHz |

- **More noise in all.** At 16 bits and 44.1 kHz −83.3 dBFS, against −90.4 with `ladder-quiet`. Nearly all of it lies above 14 kHz: −85.7 dBFS between 16 and 20 kHz, which is 19 dB SPL when full scale is 105. The threshold of hearing at 16 kHz is 40 dB SPL, but ears differ, and a tweeter gets it whether you hear it or not.
- **Bare noise after a stop** (`music-16`). The curve needs 5 to 10 ms to notice that a sound has gone, and is back on the curve for silence after 13 to 16 ms. In speech the noise stood 4 to 9 dB over the threshold of hearing in 32 of 4900 ms. An ear that has just heard a sound is less keen for some milliseconds, so it may well stay unheard. It is still a risk that `hearing-16` and `mask-follow` do not take.
- **Computing.** `hearing-16` 7 ns for each sample, 0.3 to 0.4 % of one core for stereo at 192 kHz. `music-16` 79 ns at 44.1 kHz, 56 at 88.2 and 45 at 176.4: 0.7 to 2 %.
- **On a resistor ladder** part of the gain is lost, because the ladder's own errors remain ([ladder.md](ladder.md)).

## How it works

    owed  = h1 * error[-1] + ... + h16 * error[-16]
    word  = round(x + owed + dither)
    error = word - x - owed

It is [the loop](dither.md#the-loop) of the other shapers with sixteen taps and nothing else to remember.

**From the music to a target** (`music-16`). Every 128 samples at 44.1 and 48 kHz, as long in time above, the last 1024 samples and the last 256 go through a Fourier transform each. In every band of the ear the lower of the two powers counts: the long look keeps tones apart, the short one sees sooner that a sound has stopped. Music that is itself noise hides noise 10 dB below it, a tone only 20 dB below. In the bands beside it music hides less, by 20 dB for each width upward and 40 downward. Up to 15 dB more come off because two ears hear noise better that is not where the music is.

**From the target to a filter.** Of all filters with sixteen taps and no more than a fixed noise in all, the one that makes the mean of the noise over what is hidden least. Both are quadratic in the taps, so there is one answer: linear prediction with a price on the diagonal, found in fourteen halvings. `hearing-16` does this once, for silence. The taps of `music-16` glide to each new goal in a straight line. Nothing is delayed.

### How much noise in all

At 44.1 kHz the first 4 dB over `triangular` make the worst band 12 dB quieter and the next 6 only 3 more, so we stop at 10. At 88.2 and 96 kHz the noise is under hearing long before, and we stop at 8; at 176.4 and 192 at 9 ([`bounds.py`](../../host/engine/crates/dsp-dither-follow/design/bounds.py)). The figure is held at every moment, whatever plays.

### How loud is it?

`music-16` takes a sine at 0 dBFS for 105 dB SPL, a loud system. If yours is quieter, it follows where the curve for silence would be right; if louder, it stops following a little too soon. There is no setting for it.

### Dither keeps doing its job

The filter depends on the music only, never on the words. So the error in the loop is white, with mean 0 and a power of ¼ step², whatever the filter does. A tone at −100 dBFS comes out with its level right and no harmonic above the noise, also while the curve moves. **It is noise modulation all the same,** and meant to be: with `music-16` the hiss changes its colour with the music.

## Safety

- **It cannot ring or run away.** The only memory is sixteen errors of at most 1.5 steps each. The noise in all is held, so the taps never add up to more than √(17 · 10) = 13, and no word is farther than 20 steps from the music.
- **Broken input.** Not-a-number, infinite and anything more than twice full scale count as silence, also for the part that listens to the music. A target that makes no sense gives the curve for silence.
- **Nothing waits.** No memory allocation, locks or files while music plays; the work does not depend on the music, nor the words on the block size.

## Tried and left out

dB in the worst band at 99 % of the time against what we chose, 44.1 kHz, our own model of hearing; plus is worse ([`tune.py`](../../host/engine/crates/dsp-dither-follow/design/tune.py)).

| | On average | At worst |
| --- | --- | --- |
| Tones hide as much as noise | −0.3 | +0.6, and bare noise between the partials of a flute ([`bare.py`](../../host/engine/crates/dsp-dither-follow/design/bare.py)) |
| 12 / 24 taps | +0.2 / 0.0 | +0.7 / +0.3 |
| One look of 1024 samples | −0.3 | +0.3, and later still when a sound stops |
| Looking ahead 3 / 6 / 12 ms | −0.1 / −0.1 / +0.5 | +0.1 / +0.1 / +9.3 |

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Shaping by the music's own masking, least squares | W. Verhelst, D. De Koning, WASPAA 2001, through [our survey](../research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md). An error filter that adapts to the music: M. Akune, R. Heddle, K. Akagiri, AES preprint 3371, 1992, through [the same](../research/dsp/06-dither-noise-shaping/psychoacoustic-shapers.md) |
| A price on the noise as such | S. Ohno and others, 2016, through the first survey |
| The recursion for the taps | N. Levinson 1946, J. Durbin 1960 |
| Triangular dither stays right with any filter that does not look at the words | R. A. Wannamaker 1997, as on the [dither page](dither.md) |
| Width, scale and shape of the ear's filters | B. R. Glasberg, B. C. J. Moore 1990; R. D. Patterson and others 1987 |
| Threshold of hearing | ISO 389-7:2005 and ISO 226:2003, through [our survey](../research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md) |
| What two ears gain; how much noise and tones hide | I. J. Hirsh 1948; N. I. Durlach, H. S. Colburn 1978; R. P. Hellman 1972; as we remember them, not looked up |
| Holding the noise in all at every moment; the lower of two looks; tone or noise by how many lines share the power | new here |

Sony applied for patents on a filter that adapts to the music (EP 0 596 663, published 1994), longer ago than a patent lasts. We made no patent search.
