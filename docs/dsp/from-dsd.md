# From DSD to PCM

`Status: built and measured by us` (digital measurements on DSD we made ourselves). Code: [`host/engine/crates/dsp-from-dsd`](../../host/engine/crates/dsp-from-dsd/src/lib.rs). Studies and dead ends: [from-dsd-notes.md](from-dsd-notes.md).

DSD, the format of the SACD, stores music as 2.8 million single bits a second (DSD64) or a multiple of that. One bit is very coarse, so the recorder pushes its error above the music: from about 25 kHz up a DSD stream holds more noise than most music has treble.

You need this part when your DAC takes only PCM, or when you want volume, equaliser or room correction, none of which work on single bits. It thins the bits out to normal samples and decides **how much of that noise to let through**. That is the main choice here.

**Start:** `dsd-matched`, to 1/16 of the DSD rate (DSD64 gives 176.4 kHz): −0.04 dB at 20 kHz, −92 dBFS of noise left, 91 µs of ringing, 0.3 to 0.5 % of a core at DSD64. DSD music comes out 6 dB lower than PCM, see [Level](#level).

## The choices

Measured on the running code at DSD64. "Noise" is what is left between 20 and 88 kHz, in dBFS, of a loud tone recorded by a 5th and by a 7th-order modulator (older and newer style). "Rings" is how long before / after a click the filter stays above a thousandth of its peak.

### With a noise filter

| Name | At 20 kHz | −3 dB at | Noise, 5th | Noise, 7th | Rings, µs | What sets it apart |
| --- | --- | --- | --- | --- | --- | --- |
| **`dsd-matched`** | −0.04 dB | 30 kHz | −92 | −96 | 91 / 91 | the start: least noise for ringing under 100 µs |
| `dsd-matched-deep` | 0.00 | 30 | −93 | −97 | 120 / 120 | 0.00 dB at 20 kHz |
| `dsd-fast-lin` | 0.00 | 33 | −90 | −93 | 154 / 154 | flat to 24 kHz |
| `dsd-fast-min` | 0.00 | 33 | −90 | −93 | 43 / 268 | short ringing before a sound, longer after |
| `dsd-deep-floor` | −0.09 | 25 | −104 | −108 | 175 / 175 | 11 to 12 dB less ultrasound than `dsd-matched` |
| `dsd-narrow-lin`, `-min` | 0.00 | 27 | −102 | −111 | 460 / 460, 62 / 930 | the same, with 20 kHz untouched |
| `dsd-wall` | 0.00 | 25 | −109 | −121 | 2071 / 2071 | least noise, longest ringing |
| `dsd-steep-floor` | −0.01 | 30 | −91 | −91 | 141 / 141 | evens out the noise of 7th-order recordings |
| `dsd-flat-floor` | −0.07 | 30 | −83 | −78 | 94 / 94 | evens out the noise of 5th-order recordings |
| `dsd-sacd-50k` | 0.00 | 50 | −63 | −55 | 67 / 67 | the filter the SACD book asks of a player |
| `dsd-slow-lin`, `-min` | 0.00 | 59 | −57 | −48 | 74 / 74, 24 / 133 | flat to 20 kHz with short ringing |
| `dsd-sacd-average` | −1.6 | 28 | −63 | −53 | 16 / 16, **no overshoot** | no ringing, 1.6 dB less at 20 kHz |
| `dsd-hann-average`, `dsd-average` | −1.8 | 26 | −66, −69 | −56, −59 | 17 / 17, no overshoot | the same, a little less noise |

### Without a noise filter: `dsd-open-…`

These pass whatever fits into the output rate, noise included, for example for a noise filter of your own.

| Name | −3 dB at | Noise, 5th | Noise, 7th | Rings, µs |
| --- | --- | --- | --- | --- |
| `recursive` (−1.1 dB at 20 kHz, no ringing) | 33 kHz | −56 | −46 | 13 / 16 |
| `soft-lin`, `soft-min` | 46 | −68 | −62 | 57 / 57, 24 / 84 |
| `soft-gauss` | 53 | −63 | −58 | 88 / 88 |
| `gentle-lin`, `gentle-min` | 63 | −54 | −45 | 73 / 73, 21 / 128 |
| `compact` | 75 | −46 | −35 | 108 / 108 |
| `steep` | 81 | −43 | −31 | 181 / 181 |
| `clean-lin`, `clean-min` | 84 | −41 | −29 | 300 / 300, 19 / 690 |
| `gauss-edge` | 85 | −40 | −28 | 587 / 587 |
| `deep-short`, `deep`, `wide` | 86 to 87 | −40, −39 | −28 | 554 to 908 |
| `sinc-64k`, `sinc-1m` (a million taps) | 88 | −39 | −27 | 1510, 1766 |

And **`dsd-keep-rate`**: bits in, clean samples at the same rate out, for making DSD again after a change of volume.

**How to read this.**

- **Long and short conversions.** Behind `matched`, the million-tap conversion and the short `gentle-lin` (81 taps behind the table stage) give the same response within −140 dB. A long filter keeps more of 50 to 88 kHz, where DSD64 holds mostly noise. So each noise filter above comes with one fixed, short conversion.
- **At 44.1 and 48 kHz output** the rate itself removes what it cannot hold; `sacd-50k` and `matched` leave the same noise. At 88.2 kHz they differ by 15 to 20 dB, at 176.4 kHz by 30 to 40.
- **All corners move with the DSD rate**, because the noise does: 30 kHz here is 60 kHz at DSD128 and 480 kHz at DSD1024.
- **What the noise could mean.** It lies above 20 kHz. In theory an amplifier's non-linearity folds a part of it back into the audible band; how much depends on the amplifier. For scale: with a DAC of 2 V, −45 dBFS is 11 mV and −90 dBFS is 0.06 mV.

### Level

0 dB on an SACD is half of full scale, so it comes out at −6 dBFS, and peaks may reach 3.1 dB above that. Nothing is clipped here. `Settings::gain_6db` doubles the level; then a [limiter](level.md) must follow.

### Rates and cost

DSD64, 128, 256, 512 and 1024 of both rate families, to 1/16 of the DSD rate or to any usual rate from 44.1 kHz to 1.536 MHz. One channel, one core of an i9-12900K shared with others, best of three runs:

| | DSD64 | DSD256 | DSD1024 |
| --- | --- | --- | --- |
| any of them but the two below | 0.3 to 0.5 % | 1.1 to 2.0 % | 4.5 to 7.4 % |
| `sinc-1m` | 0.9 % | 3.8 % | 14 % |
| `dsd-keep-rate` | 2.1 % | 8.6 % | 34 % |

`cargo run --release -p dsp-from-dsd --example table` prints all of this for your machine. ARM boards were not measured.

## How it works

1. **Bytes, not bits.** A filter multiplies each sample with a number; here every sample is +1 or −1, so eight of them have only 256 possible sums. These are kept in a table. Each byte adds one row of 30 numbers to the next 30 outputs, and no multiplication is needed. This stage gives one sample per byte,
   is flat to 88 kHz within 10⁻⁸ dB, and what it folds back is 218 dB down.
2. **One filter for the rest.** Conversion and noise filter are multiplied together beforehand and run as one, on the engine's shared [convolver](resampling.md). It keeps every other sample.
3. **If you ask for another rate** (48 kHz, say) a third filter follows, flat to 20 kHz at 44.1 and 180 dB deep.

The delay is taken off: output sample m belongs to bit 16 m, for every filter. Running and defined result agree to 15 digits.

**What the names mean.** `matched`: the edge is a Gaussian curve from 12 to 52 kHz, the shape that left the least noise for the ringing of a gentle filter. `…-floor`: slopes of 30, 48 and 54 dB per octave against the noise's rise of 30 to 42. `…-average`: sliding averages. None of their weights is negative, so they cannot
overshoot. `recursive`: the response of a classic analogue filter (Bessel), which hardly rings; computed as a finite filter, so it can never become unstable. `-min`: minimum phase, all ringing after the sound, with 23 % overshoot instead of 8.

**Files.** The crate reads DSF and uncompressed DSDIFF, and DSD packed into PCM frames (DoP). DST, the compression used on many SACDs, is refused with a message. `cargo run --release --example convert -- music.dsf music.f64` turns a file into raw samples.

**In a program of your own:** `Preset::from_name("dsd-matched")`, its `settings(2_822_400)`, `DsdToPcm::new`, then `process` with the packed bytes of one channel. The player does not play DSD files yet, so these names are not in its list.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Which rate comes out (1/16), 25 kHz for the steepest filter, 65,536 and "a million" taps, what kinds of filter to offer | [HQPlayer's manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, sections 1.1 and 4.4 |
| 0 dB = 50 % modulation, peaks to 20/28, the 50 kHz and 30 dB per octave filter | Philips and Sony, [*Super Audio CD System Description, Part 2*](https://archive.org/details/super-audio-cd-system-description), v2.0, 2004, Annex D and E |
| Table instead of multiplication, windowed sinc, Butterworth, polyphase, minimum phase through the cepstrum | textbook (Oppenheim and Schafer, *Discrete-Time Signal Processing*) |
| Weights cos² and cos⁴ | F. J. Harris, "On the Use of Windows for Harmonic Analysis", Proc. IEEE 66(1), 1978 |
| Length of a Kaiser window for a depth | [our survey](../research/dsp/02-fir-design-long-filters/window-method.md) |
| `matched` and `matched-deep`; split into two stages, 240 bits; all edges and depths not named above | new here: [`study_matched.py`](../../host/engine/crates/dsp-from-dsd/design/study_matched.py), [`study_params.py`](../../host/engine/crates/dsp-from-dsd/design/study_params.py) and the [notes](from-dsd-notes.md) |
| Bessel poles with seven averages (`recursive`) | new here: [`study_recursive.py`](../../host/engine/crates/dsp-from-dsd/design/study_recursive.py) |
| DSF, DSDIFF, DoP | [Sony](https://dsd-guide.com/sites/default/files/white-papers/DSFFileFormatSpec_E.pdf) 1.01, [Philips](https://www.sonicstudio.com/pdf/dsd/DSDIFF_1.5_Spec.pdf) 1.5, [DoP open standard](https://dsd-guide.com/sites/default/files/white-papers/DoP_openStandard_1v1.pdf) 1.1 |
| Test modulators: zeros at Legendre nodes, Butterworth poles, noise gain 1.5 | Schreier and Temes, *Understanding Delta-Sigma Data Converters*; the loop in `tests/common` is ours |

These filters do the same jobs as that manual's 14 DSD conversions and 13 noise filters.

## Two versions

We made the whole list twice, 52 filters, and measured 51 of them with one program (of one recursive filter only the speed).

| | This crate | The other version |
| --- | --- | --- |
| Structure | 1/8 by table, then one merged filter | table straight to 1/16, noise filter after it |
| Time per bit, recommended pair, DSD64 | 1.3 ns | 3.0 ns |
| Its recommended pair, 5th / 7th order (this 7th at a noise gain of 1.4) | −92 / −86 dBFS, −0.04 dB at 20 kHz, rings 91 µs | −95 / −87 dBFS, −0.14 dB, rings 128 µs |
| Checked against | sums with 32 digits, every filter | sums with 70 digits, six filters |

This structure takes less than half the time, and `matched` leaves 1 to 3 dB more noise than the other's recommended pair with 29 % less ringing. From the other version come `soft-*`, `narrow-*` and `deep-floor`, which had no counterpart. The rest of its filters differ from one that is here by less than one could
tell from the table, and are left out; the [notes](from-dsd-notes.md) list each.

## Open

- Real recordings. The figures come from two modulators of ours, and from published plots of a commercial player's modulators in the notes.
- The effect of ultrasonic noise at these levels in a given amplifier.
- Listening comparisons; all presets are there to try.
- Joins: the first and last quarter of a millisecond of a stream lack part of the filter's swing. Tracks that belong together must run through without `flush`.
