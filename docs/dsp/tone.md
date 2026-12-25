# Tone: equaliser, room and headphone correction, channel matrix

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-tone`](../../host/engine/crates/dsp-tone/src/lib.rs). How to write a setup: [tone-setups.md](tone-setups.md). Derivations, tables, dead ends: [tone-notes.md](tone-notes.md).

Every other part of the engine tries not to change the music. This one changes it on purpose, because your room, your headphones or your DAC change it first:

- **Equaliser**: peaks, shelves, high-pass and low-pass filters, notches; files from Room EQ Wizard and AutoEq.
- **Room correction**: runs an impulse response (a WAV file from Room EQ Wizard, Acourate, Audiolense or DRC), at any sampling rate. [Room](room.md) makes one from your recordings, as bands.
- **Correction from a measurement**: you give the measured response of a DAC, a headphone or a speaker, it makes the filter.
- **Matrix**: any input to any output, gains, polarity, middle and side, delays; level and distance of each speaker.
- **Test tone**: pink noise from all speakers or one after the other, to set their levels.
- **For headphones**: cross-feed; [a stage as from two loudspeakers, and a correction made from other people's measurements](stage.md). **For quiet listening** in a program of your own: loudness that follows the volume; the player has [another one](loudness.md). **For vinyl**: the RIAA curve.

You write what you want in a short text:

```text
# two peaks of a room, a little less treble
pipe in0 > peak f=43 q=5 g=-8 > peak f=71 q=4 g=-5 > hshelf f=9000 g=-1.5 > out0
pipe in1 > peak f=43 q=5 g=-8 > peak f=71 q=4 g=-5 > hshelf f=9000 g=-1.5 > out1
```

**Start:** the defaults (`trim=auto`, `curve=analog`), cuts rather than boosts, and below about 300 Hz first: there the peaks of a room are narrow and ring longest, and a cut costs no headroom.

## Safe by default

- **Steady tones stay below full scale.** A boost of 6 dB makes a loud tone clip. So the setup is searched for the loudest steady tone it can make, and that much is taken off everything (`trim=auto`). The figure is told: `show` prints it, and the player's description of the setup has it. A file that brings its own pre-gain, as AutoEq's do, loses nothing more. A level that is not finite and a gain above +120 dB are refused, also with `trim=off`.
- **Music is not a steady tone and can peak higher:** loud, clipped music by 0.7 dB behind an AutoEq filter and by 2.3 dB behind ten lively bands. Keep a [limiter](level.md) behind the setup, or write `trim=peaks`, which takes off enough for every signal there can be: 1.8 dB more for that AutoEq filter, 6.6 dB more for the ten bands.
- **No filter can run away.** Coefficients of an unstable filter, or of one that would ring for minutes, are refused with a reason. Broken samples (not-a-number, infinite, above +120 dB) count as silence.
- **Every change is a fade.** Filters on and off: 10 ms. Loudness: 50 ms. A fade that runs is finished before the next one starts. With the filters off, a gain that made up for them is taken off again in full.
- **Volume up with loudness on is the one trap.** At −50 dB the bass is raised by 19 dB. If the volume jumps to 0 dB before that boost has gone, the bass comes out at up to +18.9 dB for a moment. A program that uses loudness must ask `safe_volume_db()` and not go beyond it; then the loudest moment is 0.00 dB (a 30 Hz tone at full scale).

## The choices

### How the curve is made

| `curve=` | What you gain | What you pay | Error to 20 kHz, 44.1 kHz | ns per sample, 10 bands (1 / 20) |
| --- | --- | --- | --- | --- |
| **`analog`** | follows the numbers you wrote; each band stands alone, no delay | up to 0.2 dB off at 20 kHz in rare cases (steep shelves near the top) | typical 0.0001 dB, 998 of 1000 within 0.01 dB, worst 0.21 | 45 (5 / 87) |
| `exact` | the same without rare cases, also above 20 kHz; an all-pass turns the phase as an analog one does | one more small filter for all bands together; up to 20 ms of delay, 5 to 55 ms with an all-pass | typical 0.0000002 dB, worst 0.00012 | 30 (9 / 52) |
| `bilinear` | the curve that AutoEq and Room EQ Wizard computed at 44.1 or 48 kHz | treble bands are squeezed: +6 dB at 15 kHz comes out up to 4.2 dB wrong | not meant to follow | 24 |

Start: `analog`, within 0.01 dB in 998 of 1000 random bands. `exact` is for many treble bands (at ten bands it also costs a third less), or for a filter that is part of a measurement. Take `bilinear` with an AutoEq file, if you play at 44.1 or 48 kHz and want exactly the curve that was fitted.

Ten `analog` bands in stereo take 0.4 % of one core at 44.1 kHz and 5 % at 705.6 kHz.

### As it is, or as a filter without phase shift

An equaliser shifts phase, as any analog one does. `fir=linear` removes the shift, and pays with *pre-ringing*: the filter's ringing is spread over both sides, so a little of it comes **before** the note. For a narrow bass filter that is a tenth of a second, for treble far less than a millisecond.

| Setting | Phase | Ringing before the note | Take it for |
| --- | --- | --- | --- |
| **nothing** | shifts like analog | none | rooms, headphones: their errors shift phase in the same way, and this undoes both |
| `fir=linear` | none | as long as the filter rings: 510 ms in the example below | gentle treble and midrange filters |
| `fir=linear prering=5ms` | none in the treble, slides into normal in the bass | 82 dB down from 5 ms on, fades out | setups with bass and treble bands |
| `fir=linear prering=5ms strict=yes` | per band: linear if it fits, normal if not | none at all before 5 ms | when the limit must hold to the sample, for example for film |
| `fir=minimum` | shifts like analog | none | the same level and phase as "nothing", run as one filter |

Example: −8 dB at 45 Hz Q 4, +4 dB at 120 Hz Q 2, −3 dB at 2.5 kHz, a treble shelf. The level is right in all rows, to 0.0001 dB (`strict` promises 0.001 dB). Simply cutting a linear filter off at 5 ms, instead, missed by 7 dB.

A time limit of 0 or more decides alone which bands become linear; at 0 all keep their phase. Without a limit, or with a negative time, `phase=minimum` on a band keeps that band out. All-passes always keep their phase. The limit is for the equaliser: a WAV file in the same pipe can have pre-ringing of its own, and with `curve=exact` so can an all-pass.

What is known about hearing it: above 1 kHz a broad filter rings for about a millisecond, around the threshold of the most sensitive test signals. For bass, where the ringing is longest, [we know of no controlled test](../research/dsp/11-level-headroom-eq-convolution/graphic-and-linear-phase-eq.md).

### Moving an impulse response to another rate

Room filters are made at one rate and music comes in many.

| `edge=` | What you gain | What you pay |
| --- | --- | --- |
| **`gentle`** | short; 117 dB of silence above the file's band; `expand=yes` finds the level to go on with by itself | begins to bend at 93 % of the file's band: 20.5 kHz for a CD-rate file |
| `sharp` | true to the file to −190 dB, up to its last hertz | rings at that frequency; 1 % above the band only 51 to 85 dB down; `expand=yes` goes on from the very last point, which in many files is close to nothing |

Below the bend `gentle` is true to the file to −121 dB or better. `expand=yes` keeps the level above the file's band instead of cutting there. You want it when a 44.1 kHz filter plays 96 kHz music. A file made at the highest rate you play serves every lower one without this question.

### Cross-feed

On headphones each ear hears one channel only. Cross-feed gives it some of the other, later and duller, as from a speaker.

| 700 Hz, 4.5 dB | 100 Hz | 700 Hz | 3 kHz | 10 kHz | Later by, in the bass | ns per sample |
| --- | --- | --- | --- | --- | --- | --- |
| **the known kind** (after Bauer, as libbs2b): own ear / other ear, dB | −4.0 / −8.7 | −3.2 / −11.6 | −2.0 / −21.4 | −1.8 / −31.7 | 264 µs | 11 |
| a voice in the middle | 0 | −1.1 | −1.7 | −1.7 | | |
| `middle=kept`: own ear / other ear | −3.9 / −8.7 | −1.6 / −11.6 | −0.1 / −21.6 | 0 / −33.3 | 356 µs | 4 |
| a voice in the middle | 0 | 0 | 0 | 0 | | |

The known kind lowers the treble of what is in the middle, usually the singer, by up to 1.7 dB. `middle=kept` leaves its tone alone and is brighter at the sides instead. The level of the middle falls with everything else: the default `trim=auto` takes 0.9 dB off with preset 1, so the middle is bit for bit only with `trim=off`. At the sides a sound is 1.8 dB louder in the treble than with the known kind. The time is that of a real speaker at 30 degrees in the treble (261 µs); in the bass a speaker has [about 380 µs](stage-notes.md#what-two-loudspeakers-do). What comes nearer to speakers in level, time and tone is the [stage](stage.md). Preset 1 is the strongest, 3 the mildest. [Listening tests disagree](../research/dsp/11-level-headroom-eq-convolution/crossfeed-matrix-bass-management.md) on cross-feed. It changes most where instruments sit hard left or right, as in many early stereo recordings.

### Loudness

The ear loses bass first when music gets softer. The default raises two shelves by what the hearing standard ISO 226 asks for: within 0.3 dB (mean) at 10 dB down and 1 dB at 40 dB down. Set `to=` to the volume at which your music sounds right. For music, as against tones, it gives too little treble, and the player cannot use it: there [the volume itself](loudness.md) does this job.

### Correction from a measurement

| `phase=` | Right for |
| --- | --- |
| **`minimum`** | analog filters, headphones: errors that shift phase as they bend the level |
| `linear` | the treble droop of a DAC without a filter, which shifts nothing |
| `measured` | everything, also the phase; needs a clean measurement with a phase column |

An invented DAC with 2.85 dB of error came out flat within 0.004 dB in all three ways. A real measurement has noise: ±1 dB of it, smoothed over a third of an octave, left 0.22 dB. Boosts stop at 6 dB, because a dip in a room is a cancellation and swallows any power you send.

A DAC can be measured at each output rate, all in one setup:

```text
correct out0 out1 "dac-352.txt" rate=352.8kHz phase=measured
correct out0 out1 "dac-384.txt" rate=384kHz phase=measured
```

An output with such lines plays only at a rate that one of them names; at any other the setup is refused. A line without `rate=` applies at every rate. With `phase=measured` the phase turns to a real value within the last 5 % of the output band, from 20.95 kHz at 44.1 kHz.

## Cost

ns per sample and channel, one core of an i9-12900K, machine shared, the lowest of three runs, each the best of nine (`cargo run --release -p dsp-tone --example bench`):

| | 44.1 kHz | 192 kHz | 705.6 kHz | Delay | Start-up at 705.6 kHz |
| --- | --- | --- | --- | --- | --- |
| 10 bands | 45 | 40 | 33 | 0 | under 1 ms |
| 10 bands, `exact` | 30 | 30 | 29 | 1 to 19 ms | 3 ms |
| 10 bands, `fir=linear` | 13 | 16 | 24 | 0.15 s | 0.2 s |
| 10 bands, `prering=5ms` | 10 | 13 | 20 | 0.05 to 0.17 s | 0.2 s |
| [stage](stage.md#cost), with its limiter | 19 | 13 | 10 | 5 ms | under 1 ms |
| cross-feed / `middle=kept` | 11 / 4 | 11 / 4 | 9 / 4 | 0 | under 1 ms |
| loudness | 10 | 10 | 8 | 0 | 30 ms |
| correction | 12 | 14 | 24 | 0.05 s | 0.1 s |

The player takes the delay off. 100 ns at 44.1 kHz is 0.4 % of a core; at 705.6 kHz it is 7 %. The largest setup, 128 pipes with ten bands each, starts in 0.04 s, and in 0.2 s as linear-phase filters of three bands each.

## In the player

Name the file in the [host's config](../../host/engine/crates/zeeflow-host/README.md); its path counts from the config's folder:

```toml
[tone]
my-room = "room.tone"

[output.speakers]                            # with its other settings
processes = ["my-room", "limiter-patient"]
```

It runs at the output rate, behind the volume. The host prints at its start how much level the setup takes at one rate, which it names: 44.1 kHz, or a rate the setup is made for. It ends with the reason if the file has a mistake. Each stream gets the trim of its own rate. The setup and every file it names are read once, at that start, and all streams are built from this copy. A file you change later counts after a restart, when the host tells the level again.

- **Channels apart** (equaliser, room filters, correction, levels, distances): each channel is a process of its own.
- **Channels mixed** (matrix, middle and side, cross-feed): one process for both. **Put `limiter-patient` behind it, not the plain `limiter`:** the core runs everything that works on one channel first, so a plain limiter would sit in front of the setup, and nothing would catch the peaks behind it.
- **More channels than two:** a setup that names them works on tracks with that many. A mixdown leaves the outputs it does not use silent, and the description names them.
- **The test tone** plays instead of the music while its setup is on. It is made behind the volume, so its level is what you write, whatever the volume is.
- **Loudness** is refused: a process is not told the volume, and a bass boost that stays while the volume rises can reach +18.9 dB. In the player choose [Loudness](loudness.md) in place of it. A program of your own can use this one through `Matrix`, `set_volume` and `safe_volume_db`.

**The same at the file's rate:** a name in `source_processes` runs in front of the upsampling filter and ahead of the volume, on 1/16 of the samples from 44.1 to 705.6 kHz. The limiter in `processes` still catches the peaks. The correction of a DAC and the speaker distances belong at the output rate.

## How it works

1. **Bands.** An analog band has at most two poles and two zeros. Each one inside the band is carried over exactly (z = e^s). What is then missing is a smooth curve without any sharp feature. `analog` fits one more small section to it per band; `exact` makes one filter of 192 taps from it for all bands.
2. **Running.** The sections count in differences between samples, not in samples (the *delta* form). A 20 Hz filter at 49 MHz still has its rounding noise at −276 dB.
3. **Linear phase.** The level comes straight from the sections; only the phase is changed. For the soft limit the phase is written as a sum of ringings, each with its length, and only the short ones are made symmetrical.
4. **Impulse responses** are moved by cutting or lengthening their spectrum. The care is all in the last few percent below the edge.
5. **Long filters** run in the [engine's convolver](resampling.md).

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| The curves of all bands; Q, octaves, slope | R. Bristow-Johnson, [Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/) |
| Poles and zeros at z = e^s | matched z-transform, textbook |
| The second section as a ratio in sin²(ω/2) | M. Vicanek, [Matched Second Order Digital Filters](https://www.vicanek.de/articles/BiquadFits.pdf), 2016, eqs. 25 to 29 |
| Splitting a band into exact roots and a fitted rest; the one 192-tap filter | new here: [`matched_proto.py`](../../host/engine/crates/dsp-tone/design/matched_proto.py), [`section_variants.py`](../../host/engine/crates/dsp-tone/design/section_variants.py), [`remainder_length.py`](../../host/engine/crates/dsp-tone/design/remainder_length.py) |
| Delta form | Kauraniemi, Laakso, Hartimo, Ovaska, IEEE TCAS-II 45(1), 1998; [our comparison of forms](../research/dsp/11-level-headroom-eq-convolution/iir-eq-design-and-numerics.md) |
| Minimum phase from the level alone | cepstrum, Oppenheim and Schafer; J. O. Smith, [Conversion to Minimum Phase](https://ccrma.stanford.edu/~jos/filters/Conversion_Minimum_Phase.html) |
| Soft and strict limit on pre-ringing | new here: [`prering_study.py`](../../host/engine/crates/dsp-tone/design/prering_study.py), [notes](tone-notes.md) |
| Edges when a response changes its rate | new here: [`rescale_study.py`](../../host/engine/crates/dsp-tone/design/rescale_study.py) |
| "Goes on flat from the last point" | J. Laako, [Roon forum](https://community.roonlabs.com/t/241958/379), 2024 |
| Cross-feed: relations and the three presets | B. Mikhaylov, [libbs2b](https://github.com/alexmarsev/libbs2b), MIT, adapted; after B. Bauer, 1961 |
| `middle=kept` | new here: only the difference of the channels is crossed |
| Loudness shelves | ISO 226:2003, tables from the [IoSR Matlab Toolbox](https://github.com/IoSR-Surrey/MatlabToolbox); fit: [`loudness_fit.py`](../../host/engine/crates/dsp-tone/design/loudness_fit.py) |
| RIAA time constants 3180, 318, 75 µs; 20 Hz pole | [Wikipedia](https://en.wikipedia.org/wiki/RIAA_equalization) |
| Filter files | [Room EQ Wizard help](https://www.roomeqwizard.com/help/help_en-GB/html/file.html), [Equalizer APO](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/), [AutoEq](https://github.com/jaakkopasanen/AutoEq) |
| Speed of sound 343.956 m/s; 128 pipes; a time limit goes before the marks of single bands; which functions to offer | [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0 |
| Trim, bypass trim, safe volume | new here: [notes](tone-notes.md) |
| Pink noise | poles and zeros at even distances, textbook; range and number: [`testtone_study.py`](../../host/engine/crates/dsp-tone/design/testtone_study.py); random numbers: G. Marsaglia, [Xorshift RNGs](https://www.jstatsoft.org/article/view/v008i14), 2003 |

This part does the jobs of HQPlayer's publicly documented matrix, parametric equaliser, convolution setup, cross-feed, loudness and DAC correction. How that program does them is not published.

## Open

- Listening comparisons: open. Filters can be switched on and off in step (`set_filters`), and each `curve=`, `fir=` and cross-feed kind is there to try.
- All figures come from invented rooms and devices. A real room, measured before and after, is open.
- The loudness shelves follow a standard for tones. For music they are right in the bass and up to 5 dB short above 8 kHz at 20 dB down, in models of hearing: [measured beside the newer way](loudness.md#does-it-fit-music).
- Filter files were written after the public descriptions. Exports of old versions may differ.
- Speed on ARM boards.
