# Which sound settings do I pick?

`Status: built and measured by us` (digital measurements). Listening comparisons: open.

The player lists about a hundred filters, twenty dithers and noise shapers, and 44 ways to make DSD. This page gives one place to start for each kind of music and DAC, with the figure behind it, and then four filters that differ clearly from it.

**In one line:** format = the highest rate your DAC takes, filter `deep-linear` for 44.1 and 48 kHz and `bell-gentle-linear` above, dither `triangular`, `limiter-patient`, volume at −3 dB or lower.
At 705.6 kHz that takes 1.4 % of one core for both channels (i9-12900K).

## 1. A table to start from

**Your music sets the filter.** The player keeps two filters, one for 44.1 and 48 kHz and one for everything above.

| Music | Start | The figure behind it |
| --- | --- | --- |
| CD, streams, files at 44.1 and 48 kHz | `deep-linear` | −0.04 dB at 20 kHz, −146 dB at 22.05 kHz, 1.8 ms of ringing on each side above −100 dB |
| Files at 88.2 kHz and up | `bell-gentle-linear` | −0.1 dB at 35 kHz, −300 dB at 44.1 kHz, 0.6 ms of ringing. If music up to 20 kHz is enough: `bell-clean`, −0.1 dB at 27 kHz, 0.3 ms |
| DSD files (DSF, DSDIFF) | `dsd-matched`, to 176.4 kHz from DSD64; then as a file above 48 kHz | −0.04 dB at 20 kHz, −92 dBFS of DSD noise left. The host does not play DSD files yet: [convert them first](dsp/from-dsd.md) |

**The rule behind the two filters:** of all filters in linear phase, those that keep the top of the band within 0.1 dB and are under −130 dB (about the noise of the quietest DACs) at half the file's rate, and of these the one that rings shortest above −100 dB.
For CDs the top of the band is 20 kHz. For higher rates we took 35 kHz; that is a choice, not a measurement, and with 20 kHz the same rule gives `bell-clean`.

**Your DAC sets the rest.** `limiter-patient` and −3 dB belong to every row: at −3 dB, 99 of 100 tracks of our library stay under full scale after upsampling, and the limiter leaves those unchanged ([level](dsp/level.md)).

| DAC | Format | Dither or modulator | The figure behind it |
| --- | --- | --- | --- |
| Delta-sigma chip, 24 or 32 bit (most DACs) | the highest PCM it takes; `bits = 24` or 32 | `triangular` | its noise is at −142 dBFS or lower; low-noise chips have −127 to −132 |
| R2R ladder with 16 to 20 good bits | the highest PCM; `bits` = the good bits, not those it accepts | at 705.6 and 768 kHz `slope-15`, at 352.8 and 384 `shelf-5`, at 176.4 and 192 `shelf-9` | rounding noise below 10 kHz falls by 53, 30 and 23 dB. The price is 8, 4 and 7 dB more noise in all, above hearing |
| R2R ladder without a filter of its own | as above | as above | it plays every mirror image it gets. With `deep-linear` those of tones up to 20 kHz are at −263 dB, and at 705.6 kHz the DAC's own begin at 685 kHz |
| Takes DSD, and you want to use it | `dsd256`; `dsd128` if it stops there | `seven-pair` in place of the dither | everything wrong in the audio band is at −162 dB (DSD128: −159, DSD64: −130). 26 % of a core at DSD256 |
| Stops at 192 kHz | `pcm192` | `triangular`; with 16 good bits `shelf-9` | the filter has the same edge and ringing at every output rate; at 176.4 kHz it costs 0.1 % of a core |
| Stops at 96 or 48 kHz | `pcm96`, `pcm48` | `triangular`; with 16 to 20 good bits at 88.2 and 96 `slope-4` | a file above `max_rate_hz` is refused, not converted |
| Headphones | as for their DAC, on an output of their own | as for their DAC | first the ceiling, `volume_max_db` ([first power-on](first-power-on.md#headphones)), then the [correction](correction/headphones.md): it changes whole decibels |
| Any DAC, small computer as host | `pcm384`, or `pcm192` | `triangular`; no DSD | half the rate is half the work: `deep-linear` takes 0.4 % of our core at 705.6 kHz and 0.2 % at 352.8. Not measured on an ARM board; `zeeflow-host --bench` prints it for yours |

At 44.1 and 48 kHz without upsampling every shaper raises the noise up to 20 kHz as a whole; `triangular` is the start there with any DAC.

## 2. Four other filters

All figures come from one program that runs each finished filter as the player does, a click and loud music through it: `ZF_SENDER_ALLOW_FAKE=1 cargo run --release -p zeeflow-host --example compare` in `host/engine`.
Behind it: source rate, output rate, names. Without names it measures the whole list.

**From 44.1 to 705.6 kHz.** For 48 kHz multiply frequencies by 1.088.

| | **`deep-linear`**, the start | `flattop-short`, flat and steep | `gentle-linear`, gentle and short | `deep-minimum`, minimum phase | `least-ringing-44`, light |
| --- | --- | --- | --- | --- | --- |
| −0.1 dB at | 20.08 kHz | 20.97 | 16.75 | 20.08 | 20.45 |
| −3 dB at | 20.56 kHz | 21.01 | 18.43 | 20.56 | 21.57 |
| Level at 20 kHz | −0.04 dB | 0.00 | −15.4 | −0.04 | +0.04 |
| Level at 22.05 kHz | −146 dB | −292 | −66 | −146 | −6 |
| Strongest image of a tone up to 20 kHz | −263 dB | −296 | −116 | −255 | −60 |
| Rings before a click, above −60 / −100 dB | 1.05 / 1.80 ms | 5.20 / 22.6 | 0.33 / 0.47 | none | 0.38 / 0.46 |
| Rings after it | 1.05 / 1.80 ms | 5.20 / 22.6 | 0.33 / 0.47 | 2.70 / 3.60 | 0.38 / 0.46 |
| 10 kHz / 20 kHz arrive after the bass by | 0 | 0 | 0 | 0.04 / 0.8 ms | 0 |
| Loud, clipped music comes out higher by | 3.3 dB | 3.6 | 2.6 | 5.9 | 3.6 |
| Music held back | 26 ms | 232 | 1 | 23 | under 1 |
| One core, both channels | 0.4 % | 0.7 % | 0.3 % | 0.4 % | 0.2 % |

- **`flattop-short`** keeps 0.9 kHz more treble and falls to −100 dB within 0.14 kHz. A steeper edge rings longer: here twelve times as long above −100 dB.
- **`gentle-linear`** has a quarter of the ringing and takes treble from 17 kHz up. It also shortens the ringing that the recording's own filter left at 22 kHz.
- **`deep-minimum`** has the same loudness at every frequency as the start, and all its ringing after the sound. Loud peaks come out 2.6 dB higher than with the start, so turn the volume down that much further ([how much room](dsp/level.md#how-much-room-to-leave)).
- **`least-ringing-44`** keeps the treble with short ringing. What lies between 20 and 22 kHz passes together with its image; a DAC without a filter plays that.

Figures near −300 dB are the limit of 64-bit numbers; one step of 24 bits is −138 dB of full scale.

**From 88.2 to 705.6 kHz.** For 96 kHz multiply frequencies by 1.088.

| | **`bell-gentle-linear`**, the start | `flattop-short` | `bell-clean`, gentler | `bell-gentle-minimum` | `half-band-34`, light |
| --- | --- | --- | --- | --- | --- |
| −0.1 / −3 dB at | 35.1 / 36.7 kHz | 41.9 / 42.0 | 26.9 / 30.8 | 35.1 / 36.7 | 38.5 / 42.7 |
| Level at 44.1 kHz | −300 dB | −292 | −150 | −295 | −6 |
| Strongest image of a tone up to 20 kHz | −297 dB | −297 | −298 | −296 | −110 |
| Rings before a click, above −60 / −100 dB | 0.37 / 0.63 ms | 2.59 / 11.3 | 0.16 / 0.26 | none | 0.13 / 0.18 |
| Rings after it | 0.37 / 0.63 ms | 2.59 / 11.3 | 0.16 / 0.26 | 0.88 / 1.19 | 0.13 / 0.18 |
| Music held back | 13 ms | 208 | 5 | 9 | under 1 |
| One core, both channels | 0.4 % | 0.7 % | 0.3 % | 0.4 % | 0.2 to 0.3 % |

All five are level to 20 kHz within 0.01 dB; they differ above it.

## 3. What each setting changes

- **Filter.** It computes the points between the samples and removes the mirror images above the music. You choose where the treble ends, how steeply, how long the edge rings and on which side of a sound. The families: [classic](dsp/classic-sinc.md), [plateau](dsp/plateau.md),
  [Gaussian](dsp/gauss.md), [short](dsp/short.md), [recursive and cascade](dsp/cascade.md), [long](dsp/long-sinc.md), [to the edge](dsp/edge-sinc.md).
- **Dither or noise shaper** (PCM only). It decides what the last rounding leaves: distortion, an even noise, or a noise moved above hearing. The fewer good bits the DAC has, the more this changes: flat dither is at −93 dBFS with 16 bits and at −142 with 24. [Dither](dsp/dither.md)
- **Modulator** (DSD only). It turns the music into single bits and sets how much noise and distortion stay in the audio band, how much lies above it, and how loud a peak may be. It costs the most: 8 to 90 % of a core at DSD256. [Modulators](dsp/dsd-compensated.md), [some that follow the loudness](dsp/dsd-follow.md), [some that write in words of bits](dsp/dsd-words.md)
- **Format.** The rate, and PCM or DSD. A higher rate moves the images and the shaped noise further from the music and leaves less to the filter inside the DAC. The rate stays in the family of the file: 44.1 kHz becomes 705.6, 48 becomes 768.
- **Limiter and volume.** Upsampling makes the peaks between the samples real; 54 % of the tracks we measured then go over full scale. The volume makes room, the limiter catches the rest. [Level](dsp/level.md)
- **Correction.** Headphones and rooms change music by whole decibels; a filter takes back what they add. [Correction](correction.md)
- **Repairs.** For recordings with faults of their own, such as clipped peaks or treble folded back by the converter. [Source care](dsp/source-care.md)

## 4. Comparing two settings

1. **Change one thing at a time.** The player can switch in the middle of a track.
2. **Same level, within 0.1 dB.** The filters above have the same level up to 16 kHz. A limiter at work, PCM against DSD (up to 6 dB with many DACs) and a changed volume are not at the same level: measure with a tone and a meter.
3. **Random order**, chosen by software or another person, with the answers hidden, at least 40 times. 26 right is the usual line.

The whole method, and what listening tests have covered so far: [what matters](concepts/what-matters.md#testing-it-yourself). Between `deep-linear` and `flattop-short` the difference up to 20 kHz is 0.04 dB; it lies in the ringing and above 20 kHz.
Whether such differences can be heard is [open](concepts/what-matters.md#what-listening-tests-have-covered).

## Ask your LLM

- "Read `docs/sound-settings.md`. My DAC is (name). Find its highest PCM rate, its word length and whether it takes DSD, and write the `[output]` section for `host.toml`, with the figure behind each setting."
- "Run the `compare` example of `zeeflow-host` for `deep-linear` and (another filter) from 44,100 to 705,600 Hz, and explain each column where they differ."
- "Run `zeeflow-host --bench` on my host and tell me which formats and filters of `docs/sound-settings.md` it can run in real time."
