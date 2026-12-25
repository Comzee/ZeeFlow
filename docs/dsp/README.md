# The sound parts of the host

What the host can do to the music, one page for each part: what it does, the choices, the figures, what it costs, and how to have an LLM change it. To pick settings without reading them all: [which sound settings do I pick?](../sound-settings.md)

The music passes the parts in this order:

```mermaid
flowchart TB
    F[file] --> C[correction at<br>the file's rate] --> U[filter<br>to a higher rate] --> V[volume,<br>loudness] --> T[your correction] --> L[limiter] --> D{output}
    D -->|PCM| S[dither or<br>noise shaper] --> Z[target]
    D -->|DSD| M[up to the DSD rate,<br>modulator] --> Z
```

All of it runs in 64-bit numbers up to the last step. With everything off, the file's own samples leave the host.

A correction runs in one of two places: behind the volume at the output's rate (`processes`), or ahead of the filter at the file's rate (`source_processes`), on 1/16 of the samples from 44.1 to 705.6 kHz.

## Which rate goes out

The filter goes to the highest rate that the chosen format, your DAC (`max_rate_hz`, `rates_hz`) and the filter itself allow. The rule says which families may be used:

| `rate` | What goes out | For | 44.1 / 48 / 96 kHz, limit 705.6 kHz | The same, limit 768 kHz |
| --- | --- | --- | --- | --- |
| **`own-family`** (the start) | the highest rate in the file's own family, a whole ratio | any DAC that takes both families | 705.6 / 384 / 384 kHz | 705.6 / 768 / 768 |
| `as-needed` | the highest rate from either family | a DAC that lacks a family or some rates | 705.6 / 705.6 / 705.6 | 768 / 768 / 768 |
| `all-44k`, `all-48k` | one rate for all music; a track that the filter cannot bring to it is refused | a DAC that clicks or falls silent when the rate changes | 705.6 / 705.6 / 705.6; with `all-48k` 384 for all | 705.6 for all; with `all-48k` 768 for all |

- **Down too.** Music above the limit is brought down to it, if the filter offers that: 192 kHz on a DAC for 48 kHz. What does not fit into the lower rate goes: a tone of 38.4 kHz at −3 dB leaves −176 dBFS or less (`bell-gentle-linear`). A filter for whole ratios upward cannot do this. Then the file goes out as it is if the DAC takes it, and is refused if not.
- **A step into the other family** keeps the quality: from 48 to 705.6 kHz a tone of 1 kHz at −3 dB keeps its level within 10⁻⁷ dB, and everything else up to 20 kHz is at −142 dBFS, the dither of 24 bits, as from 44.1. It takes 1.3 to 1.6 times the computing time of a whole ratio.
- **A filter for whole ratios** (`bell-short`, for example) stays in the file's family with `as-needed`: 705.6 and 768 kHz with a limit of 768. With `all-44k` it plays music of 44.1, 88.2 and 176.4 kHz, and tracks of 48, 96 and 192 kHz are refused.
- **No filter:** the file's own rate goes out.
- **DSD** goes out at 64 to 1024 times 44.1 or 48 kHz. With `dsd_48k = false` everything becomes a multiple of 44.1; the step behind the filter does that, so any filter will do.
- **DSD inside FLAC** (`dop_input`) becomes PCM, or DSD at the chosen rate, or goes out untouched: [the choices](../sound-settings.md#dsd-inside-flac).
- **Two filters:** one for music below 50 kHz, one for everything above.

## Changes while music plays

Another filter or dither, and a next track of another source rate, go on in the same stream when the rate behind the filter stays the same: the DAC notices nothing. The new filter is made beside the music and takes over in 20 ms. Another output rate, another modulator, and PCM to DSD begin a new stream.

Volume, pause, seek, stop and "next" are made in one of two ways. Without a line in the config it is as in this table. With `changes = "in-buffer"` they are heard about 0.4 s sooner and practically without a click, and with `soft_edges = true` a track that is cut hard begins and ends softly: [changes in the buffer](quiet-changes.md).

The loudest thing above 3 kHz that each leaves, in dBFS, with a tone of 1 kHz at −6 dBFS (`deep-linear`, 705.6 kHz, 24 bits; the floor of the measurement is −129):

| | PCM | DSD256, 3 to 20 kHz |
| --- | --- | --- |
| Nothing done | −129 | −133 |
| Another filter, linear to linear or to minimum phase | −129 | −134 |
| Another dither | −120, the noise of the new one | |
| Pause and on again | −121 | −123 |
| Stop | −121 | a cut |
| Seek | −109 | −119 |
| Volume by 20 dB and back | −79 | −79 |

A border between two tracks of different source rates is the sum of both, each as if it were played alone: to within the dither, −132.5 dBFS at most with loud noise.
Without `"in-buffer"` a stop in DSD cuts the bits where they are; a DSD stream that plays out [ends quietly](chain-changes.md#the-end-of-a-dsd-stream). DSD that goes out untouched is cut at a pause and a seek too.

## Filters

A filter computes the points between the samples and removes the mirror images above the music. The families differ in where the treble ends, how steep the edge is, how long it rings and how far ahead they need the music.

| Page | What sets the family apart |
| --- | --- |
| [Classic sinc](classic-sinc.md) | seven responses, 1 to 13 ms long, in linear and minimum phase |
| [Plateau](plateau.md) | a straighter fall: within 0.1 dB to 20.6 kHz and at −295 dB by 22.05. Some follow the recording |
| [Clear](clear.md) | flat to 21.1 kHz from a CD and closed at 22.05, with 3.4 ms of ringing. Comes with a noise shaper of its own |
| [Clear, faintest ringing](clear-faint.md) | from a CD flat to 20 kHz and closed at 22.05, ringing 13 to 17 dB fainter than Clear; gentler edges for hi-res files. With a table of who picks which |
| [Taper](taper.md) | less ringing before a click than after it; flat to 20 kHz from a CD, and one for hi-res files |
| [Human](human.md) | flat to 20 kHz with a gentle edge about half the file's rate: 0.25 ms of ringing before a click, and a faint mirror just above 22 kHz. One for hi-res, and a pair that gives back what one DAC loses |
| [Gaussian](gauss.md) | an edge in the shape of the bell curve, ringing of 0.5 to 3 ms, any rate to any other |
| [Long sinc](long-sinc.md) | from −0.1 to −100 dB within 9 to 141 Hz |
| [Sinc to the edge](edge-sinc.md) | everything the recording holds: within 0.1 dB to 21.98 kHz from a CD |
| [Very long sinc, periodic, any ratio](interpolate.md) | 8 thousand to 16 million taps that keep the original samples; filters that work block by block, with a very narrow edge and stronger images; and converters between two clocks |
| [Short](short.md) | 2 to 255 samples for each new point: the least ringing and waiting, with a wide edge |
| [Recursive, plain and cascade](cascade.md) | the classic ways: ringing only after a sound, or one doubling used again and again |

## Level and correction

| Page | What it does |
| --- | --- |
| [Level](level.md) | volume without clicks, headroom, and a limiter for the peaks that upsampling makes real |
| [Peaks moved above hearing](overs.md) | a limiter for loud masters that keeps most of their level: it adds pulses above 20 kHz and turns the music down only for the rest |
| [Loudness](loudness.md) | keeps bass and treble in balance when the volume is turned down. The price: higher peaks than the volume suggests, never over the highest volume allowed. Off until you say which volume is right |
| [Changes in the buffer](quiet-changes.md) | volume, pause, seek, stop and next at once, practically without a click. The price: computing time at each change, and memory. Off until you turn it on |
| [Tone](tone.md) | equaliser, room and headphone correction, corrections per output rate, channel matrix and mixdown, cross-feed, a test tone. The [text format](tone-setups.md) of a setup; the way there step by step: [correct your headphones or your room](../correction.md) |
| [Room](room.md) | makes a room correction from sweeps you recorded at 3 to 12 places: bass about as even as very good work by hand, with less of it taken away. Price: all music 1.3 dB quieter on average, and a limiter has to follow. Works while nothing plays |
| [A stage for headphones](stage.md) | each ear hears both channels as from two loudspeakers, in two ways; a little room; a correction from other people's measurements; the plain sound equally loud beside it |

## The last step

| Page | What it does |
| --- | --- |
| [Dither and noise shaping](dither.md) | rounds to the DAC's 16 to 32 bits: distortion becomes a steady noise, and a shaper moves it above hearing |
| [Clear, 24th order](clear.md#the-shaper) | a shaper for 705.6 and 768 kHz: −287 dBFS of noise to 20 kHz with 24-bit words, more of it above 150 kHz |
| [For DACs with 16 to 20 good bits](ladder.md) | two shapers for every rate, with 1 to 9 dB less noise in all than the older ones with the least audible hiss, and less of that hiss at 44.1 and 88.2 kHz; one also keeps quiet music off an R2R ladder's worst step, for 0.13 % of direct current |
| [... with a hiss that never stops, or a measured step](ladder-steady.md) | another balance of the same; and a correction for an R2R ladder's worst step, for those who can measure it |
| [The hiss that is hardest to hear](dither-follow.md) | up to 192 kHz, for quiet music played loud: one fixed curve, and one that moves with held music |
| [Dither that follows the masking](mask-follow.md) | up to 192 kHz: moves some of the hiss under the music that hides it, and stays hidden when a sound stops |
| [DSD modulators](dsd-compensated.md) | turn music into single bits, and take back the part of the error that repeats |
| [... that follow the loudness](dsd-follow.md) | a hard-working loop for quiet music, a calmer one for loud: peaks to +3 dBFS, 8 % of a core for stereo at DSD256 |
| [... that write words](dsd-words.md) | control the number of bit edges, for a DAC that turns DSD straight into voltage |
| [Up to a DSD rate](dsd-oversampling.md) | brings the filter's output to the 2.8 to 98 million samples a second a modulator wants |

## Before the chain

| Page | What it does |
| --- | --- |
| [Source care](source-care.md) | looks for faults in a recording, such as folded treble or cut peaks, and repairs them if you ask. Clean-up filters go into `processes` or `source_processes`, `declip` and `edge-repair` into `source_processes`; the scan is not in the host yet |
| [Rebuild peaks](rebuild-peaks.md) | gives back the peaks that mastering cut or rounded off, also behind an equaliser or MP3. The one we recommend for clipped masters, with the most work and a wait of 1.7 s; an instrument distorted on purpose and alone in the file may be "repaired" too. Stands in `source_processes` |
| [Adaptive declipping](adaptive-declip.md) | a lighter repair of cut peaks, best at slight, clean cuts. `declip-adaptive-half` makes the music 6 dB quieter for the room it needs; `declip-adaptive` is only for files well under full scale and does nothing for a hard-clipped master at full scale. Stands first in `source_processes` |
| [From DSD to PCM](from-dsd.md) | thins the bits of DSD out to normal samples, and decides how much of the DSD noise passes. The host does this for DSD inside FLAC, with `dsd-matched` or the filter you name in `dsd_to_pcm`. It does not play DSF and DSDIFF files yet: convert them first |
| [From DSD to DSD](dsd-to-dsd.md) | volume and a new rate for DSD, or the original bits with quiet starts and stops. The host uses `dsd-dsd-matched` for DSD inside FLAC, or the filter you name in `dsd_to_dsd`; the quiet starts and stops are not in the host yet |

## The engines

They run what you chose above and add no sound of their own.

| Page | What it does |
| --- | --- |
| [Resampling engine](resampling.md) | applies any filter, from 1 tap to 16 million, at any ratio of whole numbers. The host uses this one |
| [Adjustable convolver](convolver.md) | the same with its lengths in your hands: long filters that answer at once, and exact sums. For your own program |
| [Graphics card](graphics-card.md) | runs filters of a million taps and more on an NVIDIA card, and goes on with the processor if the card fails. Not in the host yet |
| [Changes in the middle of the music](chain-changes.md) | another filter or another source rate without a gap, and a DSD stream that ends 28 to 43 dB quieter (median) than when cut |

## Which one do you hear?

| Page | What it does |
| --- | --- |
| [The blind listening test](listening-test.md) | plays the setting you have and any other one, equally loud and in step, without telling you which: do you hear the difference, or which one do you like better? Says beforehand whether it is worth an evening |

## Several options for one job

Two filters can have the same edge and differ in ringing, in what they cost or in how far ahead they need the music, and which of these counts depends on your DAC and your computer. Each page puts its options side by side, with their figures.

The pages that end in `-notes` hold the derivations, all measurements and what was tried and left out. The theory behind everything is in the [research library](../research/dsp/README.md).

## Add your own

A part is a small Rust crate written against [`dsp-api`](../../host/engine/crates/dsp-api/README.md); [`dsp-basic`](../../host/engine/crates/dsp-basic/README.md) has the simplest one of each kind.

- "Read `docs/dsp/README.md` and `host/engine/crates/dsp-api`. I want a filter that (what it should do). Which page comes nearest, and what would have to change? Write it as a new crate with a test for its response, and measure it with the `compare` example."
