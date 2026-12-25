# Which sound settings do I pick?

`Status: built and measured by us` (digital measurements). Listening comparisons: open.

The player lists 125 filters, 32 dithers and noise shapers, and 53 ways to make DSD. This page gives one place to start for each kind of music and DAC, with the figure behind it, and then four filters that differ clearly from it.

**In one line:** format = the highest rate your DAC takes, filter `deep-linear` for 44.1 and 48 kHz and `bell-gentle-linear` above, dither `triangular`, `limiter-patient`, volume at −3 dB or lower.
At 705.6 kHz that takes 1.4 % of one core for both channels (i9-12900K).

## 1. A table to start from

**Your music sets the filter.** The player keeps two filters, one for 44.1 and 48 kHz and one for everything above.

| Music | Start | The figure behind it |
| --- | --- | --- |
| CD, streams, files at 44.1 and 48 kHz | `deep-linear` | −0.04 dB at 20 kHz, −145 dB at 22.05 kHz, 1.8 ms of ringing on each side above −100 dB |
| Files at 88.2 kHz and up | `bell-gentle-linear` | −0.1 dB at 35 kHz, −300 dB at 44.1 kHz, 0.6 ms of ringing. If music up to 20 kHz is enough: `bell-clean`, −0.1 dB at 27 kHz, 0.3 ms |
| DSD inside FLAC (DoP, 24 bits at 176.4 or 192 kHz) | `dop_input = true`; then [DSD or PCM](#dsd-inside-flac) | to PCM by `dsd-matched`: −0.04 dB at 20 kHz, −92 dBFS of DSD noise left; then as a file above 48 kHz |
| DSD files (DSF, DSDIFF) | [convert them first](dsp/from-dsd.md) with `dsd-matched`, to 176.4 kHz from DSD64; then as a file above 48 kHz | the same. The host does not play these files yet |

**The rule behind the two filters:** of all filters in linear phase, those that keep the top of the band within 0.1 dB and are under −130 dB (about the noise of the quietest DACs) at half the file's rate, and of these the one that rings shortest above −100 dB.
For CDs the top of the band is 20 kHz. For higher rates we took 35 kHz; that is a choice, not a measurement, and with 20 kHz the same rule gives `bell-clean`.

**Your DAC sets the rest.** `limiter-patient` and −3 dB belong to every row: at −3 dB, 99 of 100 tracks of our library stay under full scale after upsampling, and the limiter leaves those unchanged ([level](dsp/level.md)).

| DAC | Format | Dither or modulator | The figure behind it |
| --- | --- | --- | --- |
| Delta-sigma chip, 24 or 32 bit (most DACs) | the highest PCM it takes; `bits = 24` or 32 | `triangular` | its noise is at −142 dBFS or lower; low-noise chips have −127 to −132 |
| R2R ladder with 16 to 20 good bits | the highest PCM; `bits` = the good bits, not those it accepts | `ladder-quiet` at every rate. `ladder-lifted` only if something behind the DAC [blocks direct current](dsp/ladder.md#what-you-pay) | at 705.6, 352.8 and 176.4 kHz rounding noise below 10 kHz falls by 70, 35 and 29 dB, for 6.5, 2 and 5 dB more noise in all, above hearing. `ladder-lifted` adds 0.13 % of full scale of direct current, and errors of the ladder with music under −57 dBFS fall by 13 dB or more in our models |
| R2R ladder without a filter of its own | as above | as above | it plays every mirror image it gets. With `deep-linear` those of tones up to 20 kHz are at −262 dB, and at 705.6 kHz the DAC's own begin at 685 kHz |
| Takes DSD, and you want to use it | `dsd256`; `dsd128` if it stops there | `seven-pair` in place of the dither | everything wrong in the audio band is at −162 dB (DSD128: −159, DSD64: −130). 26 % of a core at DSD256 |
| Stops at 192 kHz | `pcm192` | `triangular`; with 16 to 20 good bits [`ladder-quiet`](dsp/ladder.md) | the filter has the same edge and ringing at every output rate; at 176.4 kHz it costs 0.1 % of a core |
| Stops at 96 or 48 kHz | `pcm96`, `pcm48` | `triangular`; with 16 to 20 good bits [`ladder-quiet`](dsp/ladder.md) | a file above it is brought down by `bell-gentle-linear`: up to 20 kHz everything wrong is at −145 dBFS, the dither of 24 bits |
| Lacks some rates, or a family | as above; name what it takes in `rates_hz`, and `rate = "as-needed"` | as above | the highest rate it takes, from either family: with a limit of 705.6 kHz, music of 48 kHz goes out at 705.6 instead of 384; with 768, music of 44.1 kHz at 768 instead of 705.6 |
| Clicks or falls silent when the rate changes | as above, with `rate = "all-44k"` | as above | one rate for all music. From 48 to 705.6 kHz the level stays within 10⁻⁷ dB. `deep-linear` and `bell-gentle-linear` do every ratio; with a filter for whole ratios, music of the other family is refused |
| Takes DSD at multiples of 44.1 kHz only, as most do | `dsd256`, with `dsd_48k = false` | `seven-pair` | music of 48 kHz becomes 11.29 MHz too: everything wrong in the audio band stays at −142 dBFS |
| Headphones | as for their DAC, on an output of their own | as for their DAC | first the ceiling, `volume_max_db` ([first power-on](first-power-on.md#headphones)), then the [correction](correction/headphones.md): it changes whole decibels |
| Any DAC, small computer as host | `pcm384`, or `pcm192` | `triangular`; no DSD | half the rate is half the work: `deep-linear` takes 0.4 % of our core at 705.6 kHz and 0.2 % at 352.8. Not measured on an ARM board; `zeeflow-host --bench` prints it for yours |

At 44.1 and 48 kHz without upsampling every shaper raises the noise up to 20 kHz as a whole. `triangular` is the start there with 24 good bits, `ladder-quiet` with 16 to 20; for quiet music played loud there is `hearing-16` ([who takes which](dsp/dither.md#the-choices)).

## 2. Four other filters

All figures come from one program that runs each finished filter as the player does, a click and loud music through it: `ZF_SENDER_ALLOW_FAKE=1 cargo run --release -p zeeflow-host --example compare` in `host/engine`.
Behind it: source rate, output rate, names. Without names it measures the whole list.

**From 44.1 to 705.6 kHz.** For 48 kHz multiply frequencies by 1.088.

| | **`deep-linear`**, the start | `flattop-short`, flat and steep | `gentle-linear`, gentle and short | `deep-minimum`, minimum phase | `least-ringing-44`, light |
| --- | --- | --- | --- | --- | --- |
| −0.1 dB at | 20.08 kHz | 20.97 | 16.74 | 20.08 | 20.45 |
| −3 dB at | 20.57 kHz | 21.01 | 18.43 | 20.57 | 21.57 |
| Level at 20 kHz | −0.04 dB | 0.00 | −15.4 | −0.04 | +0.04 |
| Level at 22.05 kHz | −145 dB | −292 | −66 | −145 | −6 |
| Strongest image of a tone up to 20 kHz | −262 dB | −296 | −112 | −262 | −60 |
| Rings before a click, above −60 / −100 dB | 1.05 / 1.80 ms | 5.20 / 22.6 | 0.33 / 0.47 | none | 0.38 / 0.46 |
| Rings after it | 1.05 / 1.80 ms | 5.20 / 22.6 | 0.33 / 0.47 | 2.75 / 3.63 | 0.38 / 0.46 |
| 10 kHz / 20 kHz arrive after the bass by | 0 | 0 | 0 | 0.04 / 0.8 ms | 0 |
| Loud, clipped music comes out higher by | 3.3 dB | 3.6 | 2.6 | 6.0 | 3.6 |
| Music held back | 26 ms | 232 | 1 | 23 | under 1 |
| One core, both channels | 0.4 % | 0.7 % | 0.3 % | 0.4 % | 0.2 % |

- **`flattop-short`** keeps 0.9 kHz more treble and falls to −100 dB within 0.14 kHz. A steeper edge rings longer: here twelve times as long above −100 dB.
- **`gentle-linear`** has a quarter of the ringing and takes treble from 17 kHz up. It also shortens the ringing that the recording's own filter left at 22 kHz.
- **`deep-minimum`** has the same loudness at every frequency as the start, and all its ringing after the sound. Loud peaks come out 2.7 dB higher than with the start, so turn the volume down that much further ([how much room](dsp/level.md#how-much-room-to-leave)).
- **`least-ringing-44`** keeps the treble with short ringing. What lies between 20 and 22 kHz passes together with its image; a DAC without a filter plays that.

Figures near −300 dB are the limit of 64-bit numbers; one step of 24 bits is −138 dB of full scale.

**From 88.2 to 705.6 kHz.** For 96 kHz multiply frequencies by 1.088.

| | **`bell-gentle-linear`**, the start | `flattop-short` | `bell-clean`, gentler | `bell-gentle-minimum` | `half-band-34`, light |
| --- | --- | --- | --- | --- | --- |
| −0.1 / −3 dB at | 35.3 / 36.7 kHz | 41.9 / 42.0 | 26.8 / 30.7 | 35.3 / 36.7 | 38.4 / 42.6 |
| Level at 44.1 kHz | −300 dB | −292 | −148 | −300 | −6 |
| Strongest image of a tone up to 20 kHz | −298 dB | −297 | −297 | −297 | −110 |
| Rings before a click, above −60 / −100 dB | 0.38 / 0.64 ms | 2.59 / 11.3 | 0.16 / 0.25 | none | 0.13 / 0.19 |
| Rings after it | 0.38 / 0.64 ms | 2.59 / 11.3 | 0.16 / 0.25 | 0.92 / 1.23 | 0.13 / 0.19 |
| Music held back | 13 ms | 208 | 4 | 9 | under 1 |
| One core, both channels | 0.4 % | 0.7 % | 0.3 % | 0.4 % | 0.2 to 0.3 % |

All five are level to 20 kHz within 0.01 dB; they differ above it.

**For fainter ringing with nothing let through** there are `clear-faint`, `taper-20` and `taper-hires`: [who picks which](dsp/clear-faint.md#which-one-do-i-pick). By every figure the ringing of the starts is already under the threshold of hearing.

**For the shortest ringing with all treble to 20 kHz** there are [`human` and `human-hires`](dsp/human.md), drawn after what listeners prefer. From a CD a faint mirror of the last 3 kHz passes above 22.05.

## 3. What each setting changes

- **Filter.** It computes the points between the samples and removes the mirror images above the music. You choose where the treble ends, how steeply, how long the edge rings and on which side of a sound. The families: [classic](dsp/classic-sinc.md), [plateau](dsp/plateau.md),
  [Gaussian](dsp/gauss.md), [short](dsp/short.md), [recursive and cascade](dsp/cascade.md), [long](dsp/long-sinc.md), [to the edge](dsp/edge-sinc.md).
- **Dither or noise shaper** (PCM only). It decides what the last rounding leaves: distortion, an even noise, or a noise moved above hearing. The fewer good bits the DAC has, the more this changes: flat dither is at −93 dBFS with 16 bits and at −142 with 24. [Dither](dsp/dither.md)
- **Modulator** (DSD only). It turns the music into single bits and sets how much noise and distortion stay in the audio band, how much lies above it, and how loud a peak may be. It costs the most: 8 to 90 % of a core at DSD256. [Modulators](dsp/dsd-compensated.md), [some that follow the loudness](dsp/dsd-follow.md), [some that write in words of bits](dsp/dsd-words.md)
- **Format.** The rate, and PCM or DSD. A higher rate moves the images and the shaped noise further from the music and leaves less to the filter inside the DAC.
- **Rate.** Which family it comes from. By itself the family of the file: 44.1 kHz becomes 705.6, 48 becomes 768. The other rules are for DACs that lack a rate or do not like to change it. A step into the other family takes 1.3 to 1.6 times the computing time of a whole ratio: [which rate goes out](dsp/README.md#which-rate-goes-out)
- **Pause.** In a normal pause the whole DSP goes on with silence. With `quick_pause = true` it rests: on our test machine 0.8 % of a processor in place of 37 to 49 at DSD256. Both are turned down and up in 10 ms, or in up to 80 with `changes = "in-buffer"`.
- **Changes.** `changes = "in-buffer"` makes a new volume, a pause, a seek, a stop and the next track in what already waits in the host: about 0.4 s sooner, and practically without a click. The price: each change costs computing time, at DSD256 a lot. `soft_edges = true` gives a track that begins or ends in the middle of a sound a way of 80 ms in or out. Both are off by default, and nobody has listened yet. [Changes in the buffer](dsp/quiet-changes.md)
- **Limiter and volume.** Upsampling makes the peaks between the samples real; 54 % of the tracks we measured then go over full scale. The volume makes room, the limiter catches the rest. [Level](dsp/level.md). For loud masters near full volume two others [keep more level](dsp/level.md#loud-masters-who-picks-which) and add ultrasound.
- **Loudness.** Turned down, music loses its bass first and then its top. Turn it up once until it sounds as loud as it should and choose "This volume is right": from there down the host gives back what is lost. The price: peaks are higher than the volume suggests, a 30 Hz tone by 17 dB when turned down by 40, though never over `volume_max_db`. Nobody has listened to it yet. Off by default. [Loudness](dsp/loudness.md)
- **Correction.** Headphones and rooms change music by whole decibels; a filter takes back what they add. In `processes` it works on the finished rate, in `source_processes` ahead of the filter at the file's rate: on 1/16 of the samples from 44.1 to 705.6 kHz. The limiter behind the volume catches the peaks of both. [Correction](correction.md)
- **Repairs.** For recordings with faults of their own. Clipped or crushed peaks: `source_processes = ["rebuild-peaks"]` with the volume 6 dB lower, `["declip-adaptive-half"]` for slight, clean cuts (always 6 dB quieter), or `["declip"]` for the least work ([which one](dsp/source-care.md#which-repair-for-clipped-peaks)). Treble folded back by the converter: `["edge-repair"]`. Clean-up filters such as `edge20-linear` take out what lies above the music. All off by default. [Source care](dsp/source-care.md)

### PCM louder than DSD

Many DACs play full scale in PCM louder than in DSD. `pcm_trim_db` takes the difference off PCM. The figures the HQPlayer manual gives for it (Signalyst, [HQPlayer Desktop](https://signalyst.com/hqplayer-desktop/) User Manual 6.3.0, p. 16):

| DAC or its chip | dB | DAC or its chip | dB |
| --- | --- | --- | --- |
| AKM AK4490 | −3.5 | ROHM BD34352 | −5.25 |
| AKM AK4493 | −1 to −3.5, by its reference level | Holo Audio | −6 |
| AKM AK4499 | −4.1 | Denafrips | −3.2 |
| AKM AK4499EX | −3, by its settings | Merging Hapi | −0.6 |
| Cirrus Logic | −3 | ESS Sabre | 0 |

Your own ears or a meter decide: play a tone of 1 kHz both ways.

### DSD inside FLAC

Some libraries keep DSD64 in 24-bit FLAC files of 176.4 or 192 kHz, with the marks of DoP. By itself the host plays such a file as the PCM it looks like, a faint noise. With `dop_input = true` it finds the marks and plays the music. `format` and `direct_dsd` say how:

| You want | `format` | What happens |
| --- | --- | --- |
| PCM | `pcm768` or another PCM format | the bits become 176.4 or 192 kHz, then your filter, volume and corrections. 0 dB of DSD, which is 50 % modulation, becomes −6 dBFS |
| DSD at the DAC's highest rate | `dsd256`, for example | one filter brings the bits to the new rate, with volume and limiter; your modulator makes the new bits. The level stays. From DSD64 to DSD256 this takes about twice the computing time of a CD to DSD256 |
| DSD from DSD and PCM from PCM | `follow` | as above for each. The DAC changes between the two, and each change is a new stream |
| The file's own bits | `follow`, with `direct_dsd = true` | they go out as they are: no volume, fades, corrections or limiter |

Both filters can be changed: `dsd_to_pcm` takes the names of [From DSD to PCM](dsp/from-dsd.md#the-choices), `dsd_to_dsd` those of [From DSD to DSD](dsp/dsd-to-dsd.md#which-noise-filter). The starts, `dsd-matched` and `dsd-dsd-matched`, have the same response: −0.04 dB at 20 kHz.

`direct_dsd` needs `volume_min_db = -3` and `volume_max_db = -3`: PCM beside it plays at that fixed level, **and DSD at full level from the first moment**. Use it only with a volume control behind the DAC, and turn that down first. A pause or a seek cuts the bits and can click.

## 4. Comparing two settings

**The player does it for you, blind:** pick the other setting in the sound panel and press **Compare blind** ([how it works and what it shows](dsp/listening-test.md)). It needs PCM on the way out. By hand:

1. **Change one thing at a time.** The player can switch in the middle of a track. Another filter or dither takes over in 20 ms without a gap; another rate, or DSD in place of PCM, starts a new stream.
2. **Same level, within 0.1 dB.** The filters above have the same level up to 16 kHz. A limiter at work, PCM against DSD (up to 6 dB with many DACs, see `pcm_trim_db` above) and a changed volume are not at the same level: measure with a tone and a meter.
3. **Random order**, chosen by software or another person, with the answers hidden, at least 40 times. 26 right is the usual line.

The whole method, and what listening tests have covered so far: [what matters](concepts/what-matters.md#testing-it-yourself). Between `deep-linear` and `flattop-short` the difference up to 20 kHz is 0.04 dB; it lies in the ringing and above 20 kHz.
Whether such differences can be heard is [open](concepts/what-matters.md#what-listening-tests-have-covered).

## Ask your LLM

- "Read `docs/sound-settings.md`. My DAC is (name). Find its highest PCM rate, its word length and whether it takes DSD, and write the `[output]` section for `host.toml`, with the figure behind each setting."
- "Run the `compare` example of `zeeflow-host` for `deep-linear` and (another filter) from 44,100 to 705,600 Hz, and explain each column where they differ."
- "Run `zeeflow-host --bench` on my host and tell me which formats and filters of `docs/sound-settings.md` it can run in real time."
