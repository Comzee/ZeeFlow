# From DSD to DSD

`Status: built and measured by us` (digital measurements on DSD we made ourselves). Code: [`host/engine/crates/dsp-dsd-to-dsd`](../../host/engine/crates/dsp-dsd-to-dsd/src/lib.rs). Studies, derivations and dead ends: [dsd-to-dsd-notes.md](dsd-to-dsd-notes.md). The host uses the filter `matched` for DSD inside FLAC that goes out at a DSD rate, or another one of this page: `dsd_to_dsd = "dsd-dsd-gentle"` in its config, the names here with `dsd-dsd-` in front. The quiet starts and stops of untouched DSD are not in the host yet, and it does not read DSD files.

A DSD recording is a stream of single bits, 2.8 million a second for DSD64. The music in it hides under a great deal of noise, which the recorder has pushed above the range of hearing. Two things follow:

- **You cannot turn it up or down, or change its rate, by working on the bits.** You must filter most of the noise away, do your work on the clean signal, and make new bits.
- **You cannot simply cut it.** At a cut some of the hidden noise comes down into the audio band as a click.

This part has an answer to each.

| | `Remodulator`: new bits | `DirectPath`: the original bits |
| --- | --- | --- |
| What happens | noise filter, change of rate, volume, [limiter](level.md) if you like, [modulator](dsd-follow.md) | nothing, except in the 35 ms around a start or stop |
| Take it for | volume control, a DAC that measures lower noise at another DSD rate, room correction | a DAC that takes the disc's rate, volume set on the amplifier |
| You pay | a second modulator's noise; computing | no volume control, no processing |
| Computing, one channel | 2 to 6 % of a core plus the modulator | next to nothing; at a join that of the modulator |

If your DAC takes only PCM, see [from DSD to PCM](from-dsd.md).

## The choices

### Same rate or a higher one

**Start: DSD256**, if your DAC takes it and you use the volume: at −20 dB the noise stays at −126 dB, against −110 at DSD64. Audio-band noise and distortion, dB against the music, both modulators `seven-pair`, 997 Hz at −1 dBFS:

| DSD64 recording by itself: −126 | volume 0 dB | volume −20 dB |
| --- | --- | --- |
| made again at DSD64 | −124 | −110 |
| made again at DSD256 | −126 | −126 |

The second modulator adds its own noise. At DSD64 that is as much as the recording has; at DSD256 it is 30 dB less. Turning down brings the music closer to it. Whichever filter you choose changes these figures by less than 1 dB.

A second gain: the DSD64 recording carries −26 dB of ultrasonic noise from 24 to 100 kHz. At DSD256 the new modulator's own is at −93 there, so the filter decides how much stays. At DSD64 the new modulator puts as much noise back as the filter has taken out.

### Which noise filter

**Start: `matched`**, −80 dB of noise left with 90 µs of ringing and 0.04 dB of loss at 20 kHz. All figures for DSD64; for a source of twice the rate double all frequencies and halve all times. "Rings" is how long before / after its peak the filter stays above a thousandth of it, for a click; with the `early` ones the first figure is only the rise, there is no ringing ahead. "Noise left" is from 24 to 100 kHz after going to DSD256, dB against 0 dBFS.

| Name | At 20 kHz | At 50 kHz | Rings, µs | Overshoot | Noise left | Take it when |
| --- | --- | --- | --- | --- | --- | --- |
| **`matched`** | −0.04 dB | −85 dB | 90 / 90 | 8 % | −80 | the start: least noise for ringing under 100 µs, both sides |
| `band` | 0.00 | −164 | 154 / 154 | 9 % | −77 | nothing may change up to 24 kHz |
| `wall` | 0.00 | −173 | 344 / 344 | 9 % | −92 | you want the least noise and no loss at 20 kHz |
| `gentle` | −0.02 | −3 | 24 / 24 | 6 % | −45 | you want to keep up to 50 kHz and ring little |
| `gentle-deep` | 0.00 | −3 | 41 / 41 | 7 % | −48 | the same, with less noise |
| `early-50k` | 0.00 | −3 | 11 / 67 | 13 % | −46 | you want the filter by which SACDs are measured |
| `early-30k` | 0.00 | −47 | 29 / 211 | 18 % | −80 | little noise, and no ringing before a sound |
| `early-30k-deep` | 0.00 | −71 | 36 / 331 | 20 % | −83 | the same, deeper |
| `early-25k` | −0.16 | −49 | 30 / 194 | 16 % | −87 | the same, less noise and a trace less treble |
| `early-25k-deep` | −0.02 | −72 | 37 / 312 | 19 % | −91 | the least noise without ringing before |
| `average` | −0.48 | −3 | 9 / 9 | 0 | −41 | no ringing and no overshoot at all |
| `average-long` | −1.11 | −7 | 12 / 12 | 0 | −49 | the same, less noise, less treble |
| `comb` | −0.11 | −3 | 18 / 18 | 4 % | −43 | you want the filter of many converter chips |
| `comb-plain` | −0.92 | −6 | 12 / 12 | 0 | −46 | the same without correction of the treble |

**How to read it.**

- **What the noise could mean.** It lies above 20 kHz. An amplifier that is not quite linear folds a little of it back into the audible range. How much depends on the amplifier. For scale: from a DAC of 2 V, −45 dB is 11 mV and −80 dB is 0.2 mV.
- **What the ringing could mean.** It is at the filter's edge, 25 kHz and above, above the range in which hearing is usually measured. The `early` filters move it behind the sound, at the price of a phase that turns with frequency: 15 µs of delay more at 20 kHz than in the bass for `early-25k`.
- **Between 24 and 50 kHz** DSD64 holds mostly noise. That is why `matched` stops at 30 kHz. From DSD128 on every filter reaches twice as far.

### How wide a change of rate is

With a change of rate a second filter works along: `narrow` keeps up to 25 kHz, `medium` to 50, `wide` to 100 kHz, for DSD64 as the lower of the two rates. It matters only for filters that reach that far: `gentle`, `gentle-deep`, `early-50k`, both averages and both combs. For `gentle` the noise left is −71, −45 and −44 dB. Start: `medium`; `narrow` keeps the shape of `gentle` in the audio band and leaves 26 dB less above it. At equal rates the width has no effect.

### Which modulator, and how loud

**Start: `seven-follow`** ([page](dsd-follow.md)). A disc may peak at +3.1 dBFS. The loudest DSD64 recording it took without an overload was +2.75 to +3 dBFS behind all filters but the averages and combs, +2.25 to +2.75 behind those. `seven-roomy` takes as much for four times the computing; `seven-pair` and `seven-single` take +1.25 to +1.5, so with them turn the volume down 2 dB or use the limiter. An overload is held back or clipped for a moment and counted.

With the [limiter](level.md) none of them overloads. A 997 Hz sine as loud as a disc can be, made again at DSD64, overloads in 0.1 s / everything in the audio band that is not the sine, dB against 0 dBFS:

| Peak of the disc | `seven-follow` | `seven-pair` | either, limited |
| --- | --- | --- | --- |
| +1.5 dB | 0 / −70 | 0 / −70 | 0 / −71 |
| +2.5 | 0 / −69 | 199 / −25 | 0 / −72 |
| +3.1 | 198 / −48 | 199 / −21 | 0 / −72 |
| +4.0 | 199 / −23 | 199 / −16 | 0 / −71 |
| +5.8 | 199 / −14 | 199 / −12 | 0 / −54 |

**So for loud discs at full volume take the limiter**, `with_limiter`. The last column is the noise of the test disc itself, whose own loop is a simple one.

## What it costs

Filter and change of rate, one channel, % of a core of an i9-12900K. The modulator comes on top: 4 % per channel for `seven-follow` at DSD256, 13 % for `seven-pair`.

| From / to | DSD64 | DSD256 | DSD1024 | DSD256 of the other family | DSD1024 of the other family |
| --- | --- | --- | --- | --- | --- |
| DSD64 | 1.6 | 4.7 | 4.9 | 5.6 | 16 |
| DSD256 | 4.6 | 6.4 | | 10 | |

All 14 filters cost the same within a third. All 144 pairs of the twelve rates work, DSD64 to DSD2048 of both families, 44.1 and 48 kHz.

## Using it

- **`Remodulator`**: `play` fades in, `pause` fades out, both in 5 ms. Call `pause` 5 ms before the end of the music and `end` at the very end: 15 ms of live silence follow, in which the noise comes to rest, and then the bits may stop. `finish` gives exactly the bytes that belong to the length, for a stream that something else continues; if nothing does, that cut is a click. In a pause the modulator runs on, so the DAC gets live silence and not a pattern at which some mute with a click. Output byte `m` belongs to input bit `8 m · source rate / output rate`: all delays are taken off.
- **`DirectPath`**: call `stop_after` with the bytes left until the end, at the latest `notice()` bytes before it, and go on feeding until `silent()`, with `01101001` after the music. If the length is known, call it right after `play`: the middle stays untouched all the same. A track too short for two fades of 5 ms gets half its length for each. For tracks that belong together call nothing: they play on without a gap. It delays by 3 ms.
- If the player learns only afterwards that the music has ended, there is nothing left to fade. Keep at least 5 ms back.
- **Each channel needs its own seed** for the modulator.
- **`BitDelay`** delays by whole bits, for speakers at different distances, and leaves every bit as it is, the first and the last included. `Delay::samples` turns seconds or metres into bits, and gives 0 for a time or a speed that is no number, infinite or not above zero.
- The registry has the filters as `dsd-dsd-<name>`, with `-narrow` or `-wide` behind it. They take +1 and −1 and give what our modulators want: 50 % modulation, the 0 dB of an SACD, becomes 1.0. The first and last 5 ms swell and die away: a piece cut out of a recording clicks at −113 dBFS or lower, without these fades at −27 to −38. The output comes 5 ms later for it: it begins with 5 ms of zeros, and `delay()` counts them. A disc at its nominal full level is therefore as loud as a full-scale PCM file, 6 dB louder than after [DSD to PCM](from-dsd.md#level).

## How it works

### New bits

    bits -> fade -> noise filter (and width) -> new rate -> volume -> limiter -> modulator -> bits

Every filter is a plain list of weights, at most 5,700, run by our [convolver](convolver.md). This holds for the recursive ones too: they are used as the list of what they would do to a single click, until nothing is left of it. It costs no more than the others and cannot become unstable.

A higher rate needs values between the samples. After the filter nothing is left above a fourteenth of the rate, so a polynomial through the 16 nearest samples is right to 11 digits. That is three times faster to DSD1024 than doing it with one large filter.

### The original bits, and joins without clicks

A one-bit stream cannot be faded without making new bits. But that is needed only while it fades:

1. A new stream of the same music runs beside the original and does the fading. Should the music be too loud for its modulator, a simpler loop takes over within the same byte.
2. Between original and copy there is one **step**. Made just anywhere, it is a click of up to −23 dBFS. Made at an instant when both streams have so far given the same sum, it stays near −90.
3. Four resonators between 0 and 20 kHz follow the difference of the two streams. When all four are near rest, the step is made.
4. That instant would often never come: the running sum of the difference is always an even number, and its mean is an accident. So the mean is measured, and a very slow bump, 10 ms long and at most −82 dBFS, shifts the copy by what is missing.

Between the joins every bit is the original. The loudest thing that 24 starts and 24 stops added below 17 kHz, the bump included, dB against 0 dBFS:

| | DSD64 | DSD128 | DSD256 | DSD1024 |
| --- | --- | --- | --- | --- |
| start, median / worst | −86 / −84 | −93 / −89 | −96 / −95 | −108 / −99 |
| stop, median / worst | −91 / −85 | −93 / −88 | −97 / −95 | −109 / −103 |

Discs with peaks above 0 dB join as quietly: up to +4.5 dB the joins do not stand out from the noise of the test disc (−50 dBFS), at +5.8 dB, 98 % modulation, they are at −32. The end of a stream made anew, cut by `finish` or brought to rest by `end`, median / worst of 12, below 20 kHz:

| | DSD64 to DSD64 | DSD64 to DSD256 |
| --- | --- | --- |
| `seven-follow`, `finish` | −55 / −31 | −82 / −40 |
| `seven-follow`, `end` | −66 / −62 | −83 / −82 |
| `seven-pair`, `finish` | −58 / −29 | −82 / −38 |
| `seven-pair`, `end` | −68 / −63 | −89 / −82 |

While the copy runs it costs its filter and its modulator: with `seven-follow` 6 % of a core per channel at DSD64, 27 % at DSD256, 108 % at DSD1024 and 219 % at DSD2048, on a machine shared with others; starting it takes 0.2, 0.7, 2.7 and 5.5 ms at once. A player must have that much output waiting, at DSD2048 some 50 ms. Between the joins the path only moves bytes.

Silence is the byte `01101001`. It is the only one, with its mirror image, that can start and stop without a click: ones and zeros are balanced in number, in place and in the square of the place. The usual `01010101` clicks 54 dB louder.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Which kinds of filter and which widths to offer; 50, 25 and 30 kHz; 24 to 45 and 21.5 to 30 kHz; delay by whole samples; PCM at −3 dB beside untouched DSD | HQPlayer Desktop User Manual 6.3.0, sections 4.5 and 7.2 |
| `early-50k` (Butterworth, fifth order); highest peak 20/28 | Super Audio CD System Description, part 2, v2.0, 2004: [archive.org](https://archive.org/details/super-audio-cd-system-description) |
| Orders and depths of the other `early` filters; `gentle`, `average`; the widths 25, 50, 100 kHz | new here: [`filters.py`](../../host/engine/crates/dsp-dsd-to-dsd/design/filters.py), [notes](dsd-to-dsd-notes.md) |
| Butterworth and inverse Chebyshev filters, windowed sinc, weights cos⁴, Lagrange interpolation | textbook |
| `matched` | our [DSD to PCM](from-dsd.md) |
| Comb of plain averages | E. B. Hogenauer, IEEE Trans. ASSP 29(2), 1981 |
| Putting a comb's treble right with a few weights | G. Jovanovic Dolecek, [ECTI Trans. CIT 4(1), 2010](https://ph01.tci-thaijo.org/index.php/ecticit/article/download/54219/45007); the three weights: new here |
| Streams can be joined where their modulators agree | D. Reefman, P. Nuijten, AES 110, 2001, as told by [Reiss and Sandler, DAFx 2004](https://dafx.de/paper-archive/2004/P_372.PDF), section 3.6 |
| Finding the instant from the bits alone: resonators, even numbers, measured mean, bump and its shape, drift | new here: [`switch.rs`](../../host/engine/crates/dsp-dsd-to-dsd/src/switch.rs), [`joins.py`](../../host/engine/crates/dsp-dsd-to-dsd/design/joins.py), [notes](dsd-to-dsd-notes.md#joining-two-bit-streams) |
| A simpler loop for discs that are too loud | second-order loop: textbook; bound of its second sum: Naus 1991 and Thurston 1994 in A. J. Magrath's thesis, King's College London, 1996, 2.5.1; taking over from the sum of the error: new here, [notes](dsd-to-dsd-notes.md#a-copy-of-discs-that-are-too-loud) |
| Soft ends of the filters in the registry | [notes on DSD to PCM](from-dsd-notes.md#starts-and-ends) |
| The quiet end | [chain changes](chain-changes.md#the-end-of-a-dsd-stream) |
| Silence byte `01101001` | AKM, data sheet of the AK4493EQ, 2017, note 23; why it is the right one: new here |

**The same job** as HQPlayer's publicly documented SDM integrators (IIR, FIR, CIC), SDM conversion (wide, narrow, XFi) and DirectSDM. Only the words and the few frequencies above are published; orders, lengths and depths here are our own, and we have not compared the results.

**Patents.** We know of no patent that covers this; we did not search beyond the sources named here. This is not legal advice.

## Shorter and steeper

For most kinds there are two filters, where they differ by more than a few dB.

| | Shorter | Steeper |
| --- | --- | --- |
| No ringing ahead, 25 kHz | `early-25k`: −87 dB left, 194 µs | `early-25k-deep`: −91, 312 µs |
| No ringing ahead, 30 kHz | `early-30k`: −80, 211 µs | `early-30k-deep`: −83, 331 µs |
| Up to 50 kHz | `gentle`: −45, 24 µs | `gentle-deep`: −48, 41 µs |
| Flat to 20 kHz and more | `band`: −77, 154 µs | `wall`: −92, 344 µs |
| Average | `average`: −41, 9 µs | `average-long`: −49, 12 µs |

Also tried: one large filter in the frequency domain for the change of rate, 1.1 / 3.3 / 15 % of a core from DSD64 to DSD64 / 256 / 1024. The filter with interpolation behind it takes 1.6 / 4.7 / 4.9 %, so the other is not included. Also tried: the recursive filters computed the usual way, 13 % at DSD64; as lists of weights they take 1.8 %. What else was tried is in the [notes](dsd-to-dsd-notes.md#left-out).

## Open

- Real discs. Our recordings are sines, steady levels and silence from our own modulators. Another maker's modulator could be harder to join.
- A stream of zero bytes only, a steady level at the very end of the range, joins with a click of −25 dBFS: nothing can be added to such a copy.
- Listening comparisons between the filters: open; all are there to try.
- Joins at DSD2048 need more than two cores per channel while they last.
- Each channel finds its own instant, a few milliseconds from the other's. Both streams are the same below 20 kHz; the effect on the stereo image was not measured.
- During a join the music between 24 and 45 kHz is missing.
