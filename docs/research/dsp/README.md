# Digital audio DSP: the deep research (started 2026-12-21)

Everything under an upsampling player, to research depth: sampling theory, filter design, converters, quantisation,
modulators, what is audible, what the commercial players do, and where a real advance could come from. Fifteen
topics, each researched from primary sources (papers, theses, source code, datasheets, patents,
designers' own statements, video transcripts) with numbers recomputed here where a script could check them.

**Status (2026-12-22): complete.** Every topic was researched once and then examined a second time: the
claims were checked against the scripts and sources; each topic's `examination.md` says what was found and changed. What could not
be read is in [still to read](still-to-read.md).

## How to read it (three levels, go down only as far as you need)

| Level | File | What it holds |
| --- | --- | --- |
| 0 | this page, then [findings.md](findings.md) | the conclusions and the map; then the headline findings of each topic |
| 1 | `<topic>/README.md` | one topic in about 200 lines: the ten things to know, what is settled, contested and open, what it means for our chain, and a table of its deep docs |
| 2 | `<topic>/<subject>.md` | the full treatment of one subject: definitions, equations, derivations, worked numbers, design recipes, history, citations |

Beside them in each topic: `sources.md` (every source and how much of it was read) and
`scripts/` (the code behind every number marked "computed here").

Names used throughout: "the R26" is the Gustard DAC-R26, the ladder DAC of the setup these notes were written for; "the C19" is the
Raspberry Pi CM4 based I2S source that feeds it; "our Volt 1" is a 192 kHz USB audio interface; sinc-Mx, sinc-Ll and LNS15 are HQPlayer's
names for two filters and a noise shaper.

## The conclusions (across all topics)

Numbers in brackets are the topics that prove each line; the per-topic findings are in [findings.md](findings.md).

**1. For ordinary PCM playback, reconstruction is a solved problem.** Below 20 kHz every flat, deep filter gives the
same output, sample for sample; a long filter is already exact there, and none of the "beyond sinc" methods
(sampled-data H-infinity, Bayesian, neural) improves it. [02, 05, 13]

**2. Filter length buys one thing: a narrower transition band.** The best possible length of a linear-phase equal-ripple
filter is a published theorem, and a Kaiser window needs 3.2 % more at 200 dB (minimum phase about 24 % less).
sinc-Mx's million taps buy the band from 20.0 to 21.02 kHz; 12,207 taps give the same output as a million-tap filter with that edge to
−260 dB below 21 kHz with 8.7 ms of delay instead of 743. Above 21 kHz the two differ, by an estimated −82 dBFS in the median
track. [01, 02, 04]

**3. The real choice at 44.1 kHz is what to do with 20 to 22.05 kHz,** and no theory settles it. That band holds signal
in most tracks (one local library). By models of common converters, part of it is often alias, which no fixed filter
can separate from the content: keeping the band is closer to the sound at the microphone in the models, and cutting it
("apodizing") removes both. The original apodizing paper does not support doing it at 44.1k; from 88.2k up it shortens
the ringing as claimed (computed at 96k), and whether that is heard has not been tested. Offer both, as options. [01, 04, 12]

**4. What these choices do for the sound is open: controlled tests of them are still missing.** No controlled blind test of long against
short, or apodizing against plain, reconstruction filters was found. In a small 2026 forum test two listeners compared two clean 20 kHz
filters with the unfiltered original, not with each other: 45 of 82 correct (55 %, p = 0.22), too few to settle it. The nearest study had listeners tell a steep
filter from *no* filter 61 % of the time. High-resolution against CD pools to about 52 to 54 %, and the stricter figure's
interval includes chance. Minimum phase is an option with these computed effects: it moves
the ringing behind the transient; at 44.1k a sharp one delays 20 kHz by
0.2 to 0.5 ms, under the roughly 2 ms found audible with clicks, and raises peaks by 0.3 dB in the median
and 2.4 dB at the 99th percentile. [04, 05, 11]

**5. HQPlayer's filters look like standard designs with chosen corners.** By its manual, its author's statements and a third party's
measurements, what distinguishes them is where the −3 dB point sits and whether the band from 20 to 22.05 kHz is removed. How its modulators work is
not published. Free libraries reach the same depth. Its value is the choice of corners and many years of
tuning. [03, 09]

**6. At 24 bits, dither and noise shaping are far below every DAC.** In the audio
band it makes no measurable difference which shaper is used. They matter at 16 bits. [06, 08]

**7. The R26 reads higher SINAD with PCM than with DSD.** One published measurement gives 95-96 dB for PCM at full scale and 68 dB for its DSD Direct mode, a limit of the DAC that no modulator changes. If
another DAC wants DSD, start from a plain 7th-order loop at DSD256 or above with a limiter in front; it is good in
simulation and untested on music. [07, 08]

**8. Arithmetic is not a limit.** Double-precision convolution is accurate to about −310 dBFS, and an exact integer one
costs only 1.2 to 1.5 times as much. Figures such as −665 dB (a whole test result) or −900 dB (one
filter's design error alone) can be real, but are lost at the 24-bit input, which sets the floor near −145 dB. [10, 15]

**9. Levels are where audible-size errors still hide.** 54 % of the library's tracks exceed full scale between samples,
the worst by 4.8 dB. Our speakers' output starts at −16 dB and is safe up to about −5 dB; any path at full
volume meets them, and the headphones profile starts at 0 dB. [11, 14]

**10. What we do not know is the DAC, not the DSP.** The R26's ladder coding, its error per step and its behaviour at
705.6k are unpublished. By our model a ladder-aware correction could win at most about 23 dB at full scale, a
few dB at our −16 dB and nothing at −60 dBFS; on another maker's 16-bit ladder it gained 12 dB at 99 Hz and 3 dB at
1 kHz. Its treble error is another matter: −55 dB on a 20 kHz tone at 48k without
oversampling, against −100 dB for the best ladder in the same laboratory; it is dynamic, and beyond any table; 705.6k should move most of it out of the
audio band, but nobody has measured that. Only a recording of its output can answer either. [06, 08, 14]

### What to do, in order

1. **Check our convolver's own rounding.** Files only. [14 F1; 10]
2. **The 12,207-tap filter: not now, for now. The recipe is written,** with the null against sinc-Mx to run first ([02, short-filter-recipe.md](02-fir-design-long-filters/short-filter-recipe.md)). It would
   sit beside the filters the chain uses now. It keeps most of the top band, where sinc-Mx cuts from
   21.02 kHz: those two are the choice. A filter centred on 22.05 kHz (6,111 taps) is worth adding only if exact input
   samples or 4.3 ms latency are wanted; it leaves images up to 23.1 kHz. [02, 04]
3. **Listen blind** from pre-rendered files: first a control (0.5 dB at 10 kHz), then the largest difference. If the
   control is heard and sample-and-hold against sinc-Mx is not, stop. [14 L1; 05]
4. **For 88.2k sources and above, add Craven's short apodizer** as an option. [04]
5. **With an analog capture, record the R26** with a 192 kHz interface (our Volt 1 will do by its manual, one channel at a
   time): output rate, clock lines, and whether its
   distortion is static. That decides ladder correction and nothing else does. [14 A1, A3, A5]

**Leave alone:** 24-bit LNS15 as it is, and 705.6/768k until a recording compares it with 352.8/384k (another ladder's 1 kHz distortion rises with the rate, 08). **Do not build:** DSD output for the R26, 1.4 MHz PCM, a
ladder-aware shaper before the recording, neural or H-infinity reconstruction, a −990 dB mode. [06, 07, 08, 13, 15]

**If we ever build our own chain** from scratch (filter, shaper, FFT): [our-own-design-recipe.md](our-own-design-recipe.md).

### Where topics pulled apart, and what holds

| Question | Said | What holds |
| --- | --- | --- |
| Apodizing as the default at 44.1k | 09 for it; 04, 05 only as an option | An option. Craven's own condition can be met at 44.1k only by cutting well below 20 kHz (14 dB at 18 kHz), and no controlled test has looked for the benefit yet. sinc-Mx is itself apodizing, at 21.02 kHz |
| Word length to a ladder DAC | 06: match the DAC's linear range; 08, 14: stay at 24 bits | 24 bits, until a recording of the R26 says otherwise |
| Per-track gain from a true-peak scan | 11 ranks it first; 14 drops it | Not needed at the speakers' −16 dB start; needed for any path at full volume |
| "The modulator is the real work" | 09; 07 and 08 against DSD here | True for a DSD DAC, not for this chain |
| Error from the C19's clock | [digital-audio.md](../digital-audio.md) had −87 dB, 08 has −118 dB | −118 dB at 705.6k (simulated, if the R26 has no clean-up loop); −87 dB was an upper bound, now corrected there |

### What may be new

"Not found in print" is the most that is claimed, after a search of open sources. What any of it does for the sound has not been tested.

- The signal that reaches the largest peak between samples, which makes a published upper bound exact at some band limits
  and pins it to 0.003 dB at 20 kHz in 44.1k. [11]
- A high-order delta-sigma loop computed in parallel segments, each started from the right state; one case shown (at 2nd
  order it is prior art). [10]
- Fitting a finished audio DAC's bit weights from an outside recording, and testing ladder structures against each other;
  the principle is published, this form is simulated only. [14]
- Telling a clean 44.1k master from a folded one by a notch in the last hertz below 22.05 kHz; simulated only, and none
  of 136 occupied library files showed it. [12]
- A blind tracker of aliased tones, much weaker than first thought. [13]
- A shortfall in shipped software: r8brain loses 20 to 36 dB at 16x and above since a deliberate speed change in 7.4
  (proved here; the loss is undocumented). [03]

## The topics

Open a topic's `README.md` first (level 1); it links down to its deep docs.

| # | Topic (level 1) | Subject | State |
| --- | --- | --- | --- |
| 01 | [Sampling theory](01-sampling-theory/README.md) | The sampling theorem and its generalisations, oversampling as reconstruction, undersampling (bandpass sampling), non-bandlimited signals | **examined** |
| 02 | [FIR design, long filters](02-fir-design-long-filters/README.md) | Designing interpolation filters, windows, tap-count laws, the million-tap class | **examined** |
| 03 | [Multirate structures and SRC code](03-multirate-structures-and-src-code/README.md) | Polyphase, multistage, arbitrary-ratio and FFT structures; the open-source resamplers read at source level | **examined** |
| 04 | [Phase, time domain, apodizing](04-phase-time-domain-apodizing/README.md) | Linear and minimum phase, ringing, apodizing, slow-rolloff and NOS, Gaussian filters, DAC filter menus | **examined** |
| 05 | [Psychoacoustics and audibility](05-psychoacoustics-audibility/README.md) | What is audible: the listening-test evidence for every design choice, graded | **examined** |
| 06 | [Dither and noise shaping](06-dither-noise-shaping/README.md) | Quantisation theory, dither, noise shaping for multi-bit PCM, the Gerzon-Craven limit | **examined** |
| 07 | [Delta-sigma and DSD](07-delta-sigma-dsd/README.md) | Delta-sigma modulators and DSD: theory, design, look-ahead and trellis modulators, DSD DACs | **examined** |
| 08 | [DAC architecture](08-dac-architecture/README.md) | What the DAC does with our samples; internal against external oversampling | **examined** |
| 09 | [HQPlayer and commercial upsamplers](09-hqplayer-and-commercial-upsamplers/README.md) | The catalogue: every HQPlayer filter and modulator as published, its designer's statements, the competitors, patents | **examined** |
| 10 | [Numerics and real-time implementation](10-numerics-realtime-implementation/README.md) | Rounding error of long convolutions, fast FFT convolution, SIMD, GPU, real-time cost | **examined** |
| 11 | [Level, headroom, EQ, convolution](11-level-headroom-eq-convolution/README.md) | Intersample peaks, headroom, limiting, volume, EQ (parametric, graphic, linear-phase, dynamic), room and headphone correction, crossfeed, 3D sound | **examined** |
| 12 | [Decimation, ADCs, SRC quality, MQA](12-decimation-adc-src-quality-mqa/README.md) | The recording side: ADC filters, downsampling, SRC quality, MQA, legacy sources | **examined** |
| 13 | [Frontier: optimal reconstruction](13-frontier-optimal-reconstruction/README.md) | Beyond a longer sinc: sampled-data optimal reconstruction, model-based and learned methods, a research agenda | **examined** |
| 14 | [Measurement and experiments](14-measurement-and-experiments/README.md) | How to measure what the other topics say must be measured: standards, instruments and their floors, a protocol per experiment | **examined** |
| 15 | [Extended-precision reconstruction](15-extended-precision-reconstruction/README.md) | How computer arithmetic could give a "−990 dB floor", what such a figure means, how CPUs do multi-word arithmetic fast, what it buys a reconstruction filter | **examined** |

## Beside this
- [still to read](still-to-read.md): the papers not read and the measurements not made yet, and what each would settle.
- `../prior-art/`: the narrower question this grew from: did HQPlayer's oversampling filters do anything that is
  not public.
- The [engineering notes](../engineering/README.md) (2026-11-30): the earlier background paper this research extends; the topic docs point into it and do
  not repeat it.
