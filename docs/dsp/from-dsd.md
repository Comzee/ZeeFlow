# From DSD to PCM

`Status: built and measured by us` (digital measurements on DSD we made ourselves). Code: [`host/engine/crates/dsp-from-dsd`](../../host/engine/crates/dsp-from-dsd/src/lib.rs). Studies and dead ends: [from-dsd-notes.md](from-dsd-notes.md).

DSD, the format of the SACD, stores music as 2.8 million single bits a second (DSD64) or a multiple of that. One bit is very coarse, so the recorder pushes its error above the music: from about 25 kHz up a DSD stream holds more noise than most music has treble.

You need this part when your DAC takes only PCM, or when you want volume, equaliser or room correction, none of which work on single bits. It thins the bits out to normal samples and decides **how much of that noise to let through**. That is the main choice here.

**Start:** `dsd-matched`, to 1/16 of the DSD rate (DSD64 gives 176.4 kHz): −0.04 dB at 20 kHz, −92 dBFS of noise left, 91 µs of ringing, 0.3 to 0.5 % of a core at DSD64. DSD music comes out 6 dB lower than PCM; `dsd-matched-6db` makes up for that, see [Level](#level).

## The choices

Measured on the running code at DSD64. "Noise" is what is left between 20 and 88 kHz, in dBFS, of a loud tone recorded by a 5th and by a 7th-order modulator (older and newer style). "Rings" is how long before / after a click the filter stays above a thousandth of its peak.

### With a noise filter

| Name | At 20 kHz | −3 dB at | Noise, 5th | Noise, 7th | Rings, µs | What sets it apart |
| --- | --- | --- | --- | --- | --- | --- |
| **`dsd-matched`** | −0.04 dB | 30 kHz | −92 | −96 | 91 / 91 | the start: least noise for ringing under 100 µs |
| `dsd-matched-deep` | 0.00 | 30 | −93 | −97 | 120 / 120 | 0.00 dB at 20 kHz |
| `dsd-fast-lin` | 0.00 | 33 | −90 | −93 | 154 / 154 | flat to 24 kHz |
| `dsd-fast-min` | 0.00 | 33 | −90 | −93 | 43 / 268 | short ringing before a sound, longer after |
| `dsd-deep-floor` | −0.10 | 25 | −103 | −106 | 174 / 174 | 11 dB less ultrasound than `dsd-matched` |
| `dsd-narrow-lin`, `-min` | 0.00 | 27 | −102 | −111 | 460 / 460, 62 / 930 | the same, with 20 kHz untouched |
| `dsd-wall` | 0.00 | 25 | −109 | −121 | 2071 / 2071 | least noise, longest ringing |
| `dsd-steep-floor` | −0.01 | 30 | −89 | −87 | 128 / 128 | evens out the noise of 7th-order recordings |
| `dsd-even-floor` | −0.05 | 29 | −85 | −77 | 112 / 112 | evens out the noise of all kinds best on average |
| `dsd-flat-floor` | −0.07 | 30 | −78 | −69 | 94 / 94 | evens out the noise of 5th-order recordings |
| `dsd-sacd-50k` | 0.00 | 50 | −57 | −47 | 134 / 134 | the filter the SACD book asks of a player |
| `dsd-slow-lin`, `-min` | 0.00 | 59 | −57 | −48 | 74 / 74, 24 / 133 | flat to 20 kHz with short ringing |
| `dsd-sacd-average` | −1.6 | 27 | −63 | −52 | 17 / 17, **no overshoot** | no ringing, 1.6 dB less at 20 kHz |
| `dsd-hann-average` | −1.8 | 26 | −66 | −56 | 18 / 18, no overshoot | the same, 3 dB less noise |
| `dsd-average` | −1.8 | 26 | −68 | −59 | 17 / 17, no overshoot | the same, 5 to 7 dB less noise |

**The three floors** cut nothing out that stands above the noise: they fall as fast as the noise rises, and what is left is roughly level. From 30 to 80 kHz it varies, for twelve modulators, five of ours and seven published, by 6 to 35 dB behind `dsd-flat-floor`, 5 to 27 behind `dsd-even-floor` and 11 to 28 behind `dsd-steep-floor`; behind `dsd-matched` it varies by 130 to 159 dB.

### Without a noise filter: `dsd-open-…`

These pass whatever fits into the output rate, noise included, for example for a noise filter of your own.

| Name | −3 dB at | Noise, 5th | Noise, 7th | Rings, µs |
| --- | --- | --- | --- | --- |
| `recursive` (−1.1 dB at 20 kHz, no ringing) | 33 kHz | −56 | −46 | 13 / 16 |
| `soft-lin`, `soft-min` | 46 | −68 | −62 | 57 / 57, 24 / 84 |
| `soft-gauss` | 53 | −63 | −58 | 88 / 88 |
| `gentle-lin`, `gentle-min` | 63 | −54 | −45 | 73 / 73, 21 / 128 |
| `compact` | 73 | −47 | −36 | 111 / 111 |
| `steep` | 81 | −43 | −31 | 181 / 181 |
| `clean-lin`, `clean-min` | 84 | −41 | −29 | 300 / 300, 19 / 690 |
| `gauss-edge` | 85 | −40 | −28 | 587 / 587 |
| `deep-short`, `deep`, `wide` | 86 to 87 | −40, −39 | −28 | 554 to 908 |
| `sinc-64k`, `sinc-1m` (a million taps) | 88 | −39 | −27 | 1510, 1800 |

And **`dsd-keep-rate`**: bits in, clean samples at the same rate out, for making DSD again after a change of volume.

**How to read this.**

- **Long and short conversions.** Behind `matched`, the million-tap conversion and the short `gentle-lin` (81 taps behind the table stage) give the same response within −140 dB. A long filter keeps more of 50 to 88 kHz, where DSD64 holds mostly noise. So each noise filter above comes with one fixed conversion. Most have a short one. The three floors and `dsd-sacd-50k` have `clean-lin`, because a conversion that falls off early would bend their slopes. The averages have `smooth`, whose weights are not negative either.
- **At 44.1 and 48 kHz output** the rate itself removes what it cannot hold; `sacd-50k` and `matched` leave the same noise. At 88.2 kHz they differ by 15 to 19 dB, at 176.4 kHz by 35 to 49.
- **All corners move with the DSD rate**, because the noise does: 30 kHz here is 60 kHz at DSD128 and 480 kHz at DSD1024.
- **What the noise could mean.** It lies above 20 kHz. In theory an amplifier's non-linearity folds a part of it back into the audible band; how much depends on the amplifier. For scale: with a DAC of 2 V, −45 dBFS is 11 mV and −90 dBFS is 0.06 mV.

### Level

0 dB on an SACD is half of full scale, so it comes out at −6 dBFS, and peaks may reach 3.1 dB above that. Nothing is clipped here. `dsd-matched-6db` is `dsd-matched` at twice the level, 6.02 dB more: 0 dB of the disc becomes digital full scale. For any other pair `Settings::gain_6db` does the same. A volume control or a [limiter](level.md) must follow, because the peaks then reach +3.1 dBFS.

### Starts and ends

A file cut out of a recording starts and ends in the middle of its noise, and that clicks: at −50 dBFS as a rule and −19 at worst. `with_fades` lets the first and the last 5 ms swell and die away; the click is then at −95 dBFS or lower with every option, −136 with `dsd-matched`. The output comes 5 ms later, because the last samples must be known when they come: it begins with 5 ms of zeros, and `delay()` counts them. Drop that many samples and each one is in its place. The options in the registry have it. Tracks that belong together go through one converter without `flush`, and then nothing fades between them.

### Rates and cost

DSD64 to DSD2048 of both rate families, to 1/16 of the DSD rate or to any usual rate from 44.1 kHz to 1.536 MHz. One channel, one core of an i9-12900K shared with others, best of three runs:

| | DSD64 | DSD256 | DSD1024 |
| --- | --- | --- | --- |
| any of them but the two below | 0.3 to 0.5 % | 1.1 to 2.0 % | 4.5 to 7.4 % |
| `sinc-1m` | 0.9 % | 3.8 % | 14 % |
| `dsd-keep-rate` | 2.1 % | 8.6 % | 34 % |

`cargo run --release -p dsp-from-dsd --example table` prints all of this for your machine. ARM boards were not measured.

## How it works

1. **Bytes, not bits.** A filter multiplies each sample with a number; here every sample is +1 or −1, so eight of them have only 256 possible sums. These are kept in a table. Each byte adds one row of 30 numbers to the next 30 outputs, and no multiplication is needed. This stage gives one sample per byte,
   is flat to 88 kHz within 10⁻⁸ dB, and what it folds back is 218 dB down. For the averages the table holds six sliding averages of 8 bits instead.
2. **One filter for the rest.** Conversion and noise filter are multiplied together beforehand and run as one, on the engine's shared [convolver](resampling.md). It keeps every other sample.
3. **If you ask for another rate** (48 kHz, say) a third filter follows, flat to 20 kHz at 44.1 and 180 dB deep.

The delay is taken off: output sample m belongs to bit 16 m, for every filter, to within a quarter of an output sample; `delay()` gives what is left. Running and defined result agree to 15 digits.

**What the names mean.** `matched`: the edge is a Gaussian curve from 12 to 52 kHz, the shape that left the least noise for the ringing of a gentle filter. `…-floor`: slopes of 30, 36, 48 and 54 dB per octave against the noise's rise of 30 to 42. `…-average`: sliding averages. None of their weights is negative, and none of the `smooth` conversion before them, so they cannot
overshoot. `recursive`: the response of a classic analogue filter (Bessel), which hardly rings; computed as a finite filter, so it can never become unstable. `-min`: minimum phase, all ringing after the sound, with 23 % overshoot instead of 8.

**Files.** The crate reads DSF and uncompressed DSDIFF, and DSD packed into PCM frames (DoP). DST, the compression used on many SACDs, is refused with a message. `cargo run --release --example convert -- music.dsf music.f64` turns a file into raw samples.

**In a program of your own:** `Preset::from_name("dsd-matched")`, its `settings(2_822_400)`, `DsdToPcm::new`, `with_fades`, then `process` with the packed bytes of one channel. For the engine's list `register` adds all of them as filters from a DSD rate to a PCM rate, which take +1 and −1 for the bits. The host uses `dsd-matched` for DSD inside FLAC (`dop_input = true`), to 176.4 or 192 kHz; `dsd_to_pcm = "dsd-wall"` in its config takes another one of this page. It does not play DSD files yet, and these names are not in the player's list.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Which rate comes out (1/16), 25 kHz for the steepest filter, 65,536 and "a million" taps, what kinds of filter to offer | [HQPlayer's manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, sections 1.1 and 4.4 |
| 0 dB = 50 % modulation, peaks to 20/28, the 50 kHz and 30 dB per octave filter | Philips and Sony, [*Super Audio CD System Description, Part 2*](https://archive.org/details/super-audio-cd-system-description), v2.0, 2004, Annex D and E |
| Table instead of multiplication, windowed sinc, Butterworth, polyphase, minimum phase through the cepstrum | textbook (Oppenheim and Schafer, *Discrete-Time Signal Processing*) |
| `even-floor`: a slope near that of the noise, so that the floor becomes roughly flat | the aim: J. Laako, [10 March 2023](https://community.roonlabs.com/t/244327/115); order and corner: new here, [notes](from-dsd-notes.md#why-the-filters-look-as-they-do) |
| Fades of 5 ms | new here: [notes](from-dsd-notes.md#starts-and-ends) |
| Weights cos² and cos⁴ | F. J. Harris, "On the Use of Windows for Harmonic Analysis", Proc. IEEE 66(1), 1978 |
| Length of a Kaiser window for a depth | [our survey](../research/dsp/02-fir-design-long-filters/window-method.md) |
| `matched` and `matched-deep`; split into two stages, 240 bits; all edges and depths not named above | new here: [`study_matched.py`](../../host/engine/crates/dsp-from-dsd/design/study_matched.py), [`study_params.py`](../../host/engine/crates/dsp-from-dsd/design/study_params.py) and the [notes](from-dsd-notes.md) |
| `smooth`: six averages and six zeros spread over the band that folds | new here: [`study_smooth.py`](../../host/engine/crates/dsp-from-dsd/design/study_smooth.py), [notes](from-dsd-notes.md#positive-conversion); the spread: Chebyshev polynomials, textbook |
| Bessel poles with seven averages (`recursive`) | new here: [`study_recursive.py`](../../host/engine/crates/dsp-from-dsd/design/study_recursive.py) |
| DSF, DSDIFF, DoP | [Sony](https://dsd-guide.com/sites/default/files/white-papers/DSFFileFormatSpec_E.pdf) 1.01, [Philips](https://www.sonicstudio.com/pdf/dsd/DSDIFF_1.5_Spec.pdf) 1.5, [DoP open standard](https://dsd-guide.com/sites/default/files/white-papers/DoP_openStandard_1v1.pdf) 1.1 |
| Test modulators: zeros at Legendre nodes, Butterworth poles, noise gain 1.5 | Schreier and Temes, *Understanding Delta-Sigma Data Converters*; the loop in `tests/common` is ours |

These filters do the same jobs as that manual's 14 DSD conversions and 13 noise filters. Published of them are the rates, the 25 kHz, the two lengths and words on their character; no one has published a measured response, so edges and depths here are our own.

## Open

- Real recordings. The figures come from two modulators of ours, and from published plots of a commercial player's modulators in the notes.
- The effect of ultrasonic noise at these levels in a given amplifier.
- Listening comparisons; all presets are there to try.
- `recursive` lets noise of the best DSD64 recordings fold back: −155 dBFS in the audio band where the recording has −160. A steeper one would cost treble.
- `smooth` folds nothing at DSD64, but adds 3 dB to the audio-band noise of the best DSD256 recordings and 10 dB at DSD1024, at −174 and −181 dBFS.
