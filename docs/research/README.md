# Research library

A few hundred pages on what is known about playing digital audio well: filters, dither, delta-sigma, DACs, hearing, measurement, networks and real-time systems. It was gathered from papers, standards,
datasheets, source code, published measurements and computations made for this survey. Nothing here is needed to follow the build chapters; it is the evidence behind them, and a place to look when you want to decide something yourself.

## How to read it

`saved-sources/` and `build/` in the pages are the working folders of this survey: copies of papers and program output that are not included here. Every source has its address in the topic's `sources.md`. A label such as `dsp-07` or `dsp07` means topic 07.

In three steps: this page, then the README of a topic (its main points, what is settled and what is not, one line per page), then a page. Give an LLM the topic README first and let it choose the pages; one topic fits comfortably, the whole library does not.

The topics are research notes, written for a builder with one particular chain: PCM raised to 705.6 or 768 kHz and sent to a ladder DAC. "Our chain" and "our DAC" mean that one. The theory and the figures hold for any chain; check the advice against yours. In most topics `examination.md` is a second reader's check of the claims,
[still to read](dsp/still-to-read.md) lists what could not be read, and `scripts/` holds the programs behind the computed figures.

| Part | What is in it |
| --- | --- |
| [Engineering notes](engineering/README.md) | Building questions with numbers to use: filters, dither, level, exact builds, networks, real-time Linux |
| [Findings](dsp/findings.md) | The main results of all signal processing topics on one page |
| [Topics](#the-signal-processing-topics) | Fifteen topics in depth |
| [HQPlayer, from public sources](hqplayer-public/README.md) | What the maker says it does, its author's views, and what others measured |
| [Prior art of long filters](prior-art/README.md) | What Wikipedia, papers and other makers say about the methods behind million-tap filters |
| [The digital side of audio gear](digital-audio.md) | Interfaces, clocks, jitter, reclocking, isolation: what each box does, by which mechanism, and what has been measured |
| [Network audio protocols](protocols/README.md) | How other systems carry audio over a network: clocks, buffers, formats, discovery, licences, and what ZeeFlow can learn |
| [Hardware](hardware/README.md) | Getting from the network to the DAC without USB; the USB host of older Raspberry Pis |

## The best pages for a question

| Question | Read |
| --- | --- |
| What does upsampling before the DAC bring? | [measured evidence](dsp/08-dac-architecture/measured-evidence-external-oversampling.md), [ladder DACs](dsp/08-dac-architecture/r2r-ladder-dacs.md) |
| Which filter, and how long? | [decision framework](dsp/04-phase-time-domain-apodizing/decision-framework.md), [tap count laws](dsp/02-fir-design-long-filters/tap-count-laws.md), [very long filters](engineering/very-long-filters.md) |
| Which resampling library? | [comparison](dsp/03-multirate-structures-and-src-code/comparison.md), [players and resamplers](dsp/09-hqplayer-and-commercial-upsamplers/software-players-and-resamplers.md) |
| How do I run a long filter fast enough? | [partitioned convolution](dsp/10-numerics-realtime-implementation/partitioned-convolution-engineering.md), [FFT convolution](engineering/fft-convolution.md) |
| Which dither or noise shaper? | [word length and the DAC](dsp/06-dither-noise-shaping/word-length-and-the-dac.md), [dither](engineering/dither.md) |
| How would one design a filter and shaper from scratch? | [short filter recipe](dsp/02-fir-design-long-filters/short-filter-recipe.md), [design recipe](dsp/our-own-design-recipe.md) |
| How do I write a DSD modulator? | [software modulators](dsp/07-delta-sigma-dsd/software-modulators-and-measurements.md), [stability prediction](dsp/07-delta-sigma-dsd/stability-prediction.md) |
| How do I stop clipping? | [peaks measured](dsp/11-level-headroom-eq-convolution/intersample-peaks-measured.md), [limiting](dsp/11-level-headroom-eq-convolution/limiting-and-clipping.md) |
| How do I add EQ or room correction? | [EQ design](dsp/11-level-headroom-eq-convolution/iir-eq-design-and-numerics.md), [convolution and correction](dsp/11-level-headroom-eq-convolution/convolution-and-correction.md) |
| What can people hear? | [listening evidence](dsp/05-psychoacoustics-audibility/hi-res-listening-evidence.md), [artefacts](dsp/05-psychoacoustics-audibility/artefact-audibility.md) |
| Does jitter or packet timing matter? | [digital audio](digital-audio.md) §4 to §6, [clocking models](engineering/clocking-models.md) |
| Which network protocol, and why? | [ZeeFlow and the others](../../protocol/comparison.md), then [who owns the clock](protocols/clocks-and-sync.md), [buffering](protocols/buffering.md) |
| How do I get a quiet system? | [real-time Linux](engineering/realtime-linux.md), [virtual machines](engineering/kvm-tuning.md) |
| How do I prove that my build is right? | [nulls and bit-exact tests](dsp/14-measurement-and-experiments/null-and-bit-exact.md), [measurement method](engineering/measurement-method.md) |
| How do I run a fair listening test? | [listening statistics](dsp/14-measurement-and-experiments/listening-statistics.md), [method](dsp/05-psychoacoustics-audibility/listening-test-methodology.md) |
| What is still unknown? | [open questions](engineering/open-questions.md), [gaps](engineering/reconciliation-and-gaps.md), [research agenda](dsp/13-frontier-optimal-reconstruction/research-agenda.md) |
| What does HQPlayer do? | [features](hqplayer-public/hqplayer-features.md), [measurements](hqplayer-public/hqplayer-measurements.md), [libDSP, public code by the same author](dsp/09-hqplayer-and-commercial-upsamplers/laako-libdsp.md) |

## The signal processing topics

| Topic | In one line |
| --- | --- |
| [01 Sampling theory](dsp/01-sampling-theory/README.md) | What sampling preserves, and the limits no filter can pass |
| [02 FIR design and long filters](dsp/02-fir-design-long-filters/README.md) | Windows, optimal designs, how many taps a job needs |
| [03 Multirate structures and resampler code](dsp/03-multirate-structures-and-src-code/README.md) | Cascades, fast convolution, and the open libraries measured |
| [04 Phase, time domain, apodizing](dsp/04-phase-time-domain-apodizing/README.md) | Ringing, minimum phase, slow filters, how to choose |
| [05 Hearing](dsp/05-psychoacoustics-audibility/README.md) | What controlled listening tests have and have not shown |
| [06 Dither and noise shaping](dsp/06-dither-noise-shaping/README.md) | Shortening words without distortion |
| [07 Delta-sigma and DSD](dsp/07-delta-sigma-dsd/README.md) | One-bit audio: theory, stability, software modulators |
| [08 DAC architecture](dsp/08-dac-architecture/README.md) | Ladders, chips, jitter, what a DAC does with high rates |
| [09 HQPlayer and commercial upsamplers](dsp/09-hqplayer-and-commercial-upsamplers/README.md) | HQPlayer, Chord, PGGB, players and DAC makers, from public sources |
| [10 Numerics and real-time code](dsp/10-numerics-realtime-implementation/README.md) | Precision, FFT error, threads, GPUs |
| [11 Level, headroom, EQ, convolution](dsp/11-level-headroom-eq-convolution/README.md) | Peaks, limiters, equalisers, room and headphone correction |
| [12 Recording side and MQA](dsp/12-decimation-adc-src-quality-mqa/README.md) | What the ADC and the mastering converter left in the file |
| [13 Frontier methods](dsp/13-frontier-optimal-reconstruction/README.md) | What has been proposed beyond a long filter, with computed gains and limits |
| [14 Measurement and experiments](dsp/14-measurement-and-experiments/README.md) | Instruments, FFT practice, nulls, listening statistics |
| [15 Extended precision](dsp/15-extended-precision-reconstruction/README.md) | Arithmetic beyond double precision, and what a −990 dB claim means |

## How claims are graded

Many pages put a letter after a statement:

| Letter | Meaning |
| --- | --- |
| (a) | Established: a theorem, or theory in standard textbooks and reviewed papers |
| (b) | Measured by someone who published the method or the plot |
| (c) | A maker's or designer's claim, not checked |
| (d) | A forum post or a user's report |
| (e) | Computed or derived for this survey ("computed here") |
| (f) | A judgement |

"Inferred" marks a conclusion drawn from evidence that does not state it. Pages without a `scripts/` folder beside them give the method and the parameters, so that a figure can be worked out again. Words in square brackets
are source keys, explained on the `sources.md` page of each topic, which also says how far each source was read. Quotes are short and belong to their authors. Prices, versions and patents are as of late 2026.

## Limits

- Controlled tests show that trained listeners can sometimes tell a steep filter near 22 kHz from no filter, by a small margin. No controlled test was found that compares two long filters with each other, the clocks of good modern gear, or the timing of network packets.
- The library covers what could be read openly; some paywalled papers were read only in part or in summary, and are marked.
- HQPlayer appears as a product: through its maker's public statements and through measurements of its output.
