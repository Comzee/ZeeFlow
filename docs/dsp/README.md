# The sound parts of the host

What the host can do to the music, one page for each part: what it does, the choices, the figures, what it costs, and how to have an LLM change it. To pick settings without reading them all: [which sound settings do I pick?](../sound-settings.md)

The music passes the parts in this order:

```mermaid
flowchart TB
    F[file] --> U[filter<br>to a higher rate] --> V[volume] --> T[your correction] --> L[limiter] --> D{output}
    D -->|PCM| S[dither or<br>noise shaper] --> Z[target]
    D -->|DSD| M[up to the DSD rate,<br>modulator] --> Z
```

All of it runs in 64-bit numbers up to the last step. With everything off, the file's own samples leave the host.

## Filters

A filter computes the points between the samples and removes the mirror images above the music. The families differ in where the treble ends, how steep the edge is, how long it rings and how far ahead they need the music.

| Page | What sets the family apart |
| --- | --- |
| [Classic sinc](classic-sinc.md) | seven responses, 1 to 13 ms long, in linear and minimum phase |
| [Plateau](plateau.md) | a straighter fall: within 0.1 dB to 20.6 kHz and at −300 dB by 22.05. Some follow the recording |
| [Clear](clear.md) | flat to 21.1 kHz from a CD and closed at 22.05, with 3.4 ms of ringing. Comes with a noise shaper of its own |
| [Gaussian](gauss.md) | an edge in the shape of the bell curve, ringing of 0.5 to 3 ms, any rate to any other |
| [Long sinc](long-sinc.md) | from −0.1 to −100 dB within 9 to 141 Hz |
| [Sinc to the edge](edge-sinc.md) | everything the recording holds: within 0.1 dB to 21.98 kHz from a CD |
| [Very long sinc, any ratio](interpolate.md) | 8 thousand to 16 million taps that keep the original samples; and a converter between two clocks |
| [Short](short.md) | 2 to 256 samples for each new point: the least ringing and waiting, with a wide edge |
| [Recursive, plain and cascade](cascade.md) | the classic ways: ringing only after a sound, or one doubling used again and again |

## Level and correction

| Page | What it does |
| --- | --- |
| [Level](level.md) | volume without clicks, headroom, and a limiter for the peaks that upsampling makes real |
| [Tone](tone.md) | equaliser, room and headphone correction, channel matrix, cross-feed. The [text format](tone-setups.md) of a setup; the way there step by step: [correct your headphones or your room](../correction.md) |

## The last step

| Page | What it does |
| --- | --- |
| [Dither and noise shaping](dither.md) | rounds to the DAC's 16 to 32 bits: distortion becomes a steady noise, and a shaper moves it above hearing |
| [Clear, 24th order](clear.md#the-shaper) | a shaper for 705.6 and 768 kHz: −287 dBFS of noise to 20 kHz with 24-bit words, more of it above 150 kHz |
| [DSD modulators](dsd-compensated.md) | turn music into single bits, and take back the part of the error that repeats |
| [... that follow the loudness](dsd-follow.md) | a hard-working loop for quiet music, a calmer one for loud: peaks to +3 dBFS, 10 % of a core for stereo at DSD256 |
| [... that write words](dsd-words.md) | keep the number of bit edges constant, for a DAC that turns DSD straight into voltage |
| [Up to a DSD rate](dsd-oversampling.md) | brings the filter's output to the 2.8 to 98 million samples a second a modulator wants |

## Before the chain

| Page | What it does |
| --- | --- |
| [Source care](source-care.md) | looks for faults in a recording, such as folded treble or cut peaks, and repairs them if you ask. Not in the host's list of parts yet |
| [From DSD to PCM](from-dsd.md) | thins the bits of a DSD file out to normal samples, and decides how much of the DSD noise passes. The host does not play DSD files yet: convert them first |
| [From DSD to DSD](dsd-to-dsd.md) | volume and a new rate for DSD, or the original bits with quiet starts and stops. Not in the host yet |

## The engines

They run what you chose above and add no sound of their own.

| Page | What it does |
| --- | --- |
| [Resampling engine](resampling.md) | applies any filter, from 1 tap to 16 million, at any ratio of whole numbers. The host uses this one |
| [Adjustable convolver](convolver.md) | the same with its lengths in your hands: long filters that answer at once, and exact sums. For your own program |
| [Graphics card](graphics-card.md) | runs filters of a million taps and more on an NVIDIA card, and goes on with the processor if the card fails. Not in the host yet |
| [Changes in the middle of the music](chain-changes.md) | another filter or another source rate without a gap, and a DSD stream that ends 28 to 43 dB quieter (median) than when cut. Not in the host yet |

## Several versions of one thing

Some parts exist more than once, on purpose. Two filters can have the same edge and differ in ringing, in what they cost or in how far ahead they need the music, and which of these counts depends on your DAC and your computer. Each page puts its versions side by side, with their figures.

The pages that end in `-notes` hold the derivations, all measurements and what was tried and left out. The theory behind everything is in the [research library](../research/dsp/README.md).

## Add your own

A part is a small Rust crate written against [`dsp-api`](../../host/engine/crates/dsp-api/README.md); [`dsp-basic`](../../host/engine/crates/dsp-basic/README.md) has the simplest one of each kind.

- "Read `docs/dsp/README.md` and `host/engine/crates/dsp-api`. I want a filter that (what it should do). Which page comes nearest, and what would have to change? Write it as a new crate with a test for its response, and measure it with the `compare` example."
