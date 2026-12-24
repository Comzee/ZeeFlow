# 12 — What happened before the file reached us: ADC decimation, mastering SRCs, MQA, lossy and legacy sources

Every digital recording has been through at least one filter that lowered its sample rate: inside the recording
converter, in the mastering studio's rate converter, or both. That filter, not ours, decided what the top two kilohertz
of a CD-rate file contain: music, nothing, or music mixed with folded-down ultrasonics. A player that upsamples can
choose how to treat that band but cannot undo what was done to it. This folder describes the filters recordings
really went through (chips, studio converters, mastering software, MQA, lossy codecs, HDCD, early digital), measures
several of them, and asks what a player can learn from the file itself. Reconstruction-filter choice is topic 04,
sampling theory topic 01, resampler structures topic 03, audibility topic 05.

*Examined 2026-12-22: what was wrong, what changed and what stays open is in [`examination.md`](examination.md).*

## The ten things to know

1. **Most ADC chips fold on purpose.** Their last ×2 stage is a half-band filter, −6 dB at fs/2, stopband from
   0.5465 fs. At 44.1 kHz the 20-22.05 kHz band then holds folded 22-24 kHz content, 9-19 dB below the wanted content for
   typical spectra, and no later filter can separate the two. It makes the last stage four times cheaper; Dunn described it in 1998.
   → [`adc-and-decimation-chains.md`](adc-and-decimation-chains.md) §2-4, [`controlled-aliasing-and-undersampling.md`](controlled-aliasing-and-undersampling.md) §2.
2. **The best-known mastering converters fold the same way.** In a public test, Weiss Saracon, iZotope RX at its
   defaults and Pro Tools are −6 to −7 dB at 22.05 kHz; Pyramix's default is still at −2.8 dB at 23 kHz (one upload). Plots read to
   ±0.1-0.3 dB; for Saracon the maker confirms the intent. A good mastering SRC does not imply a clean top kilohertz. → [`downsampling-and-mastering-src.md`](downsampling-and-mastering-src.md) §3.1.
3. **A 44.1k release has one of three top bands:** empty above about 21 kHz (SoX default, Logic), full and clean
   (WaveLab, r8brain), or full and folded (direct ADC, Saracon, RX default, Pro Tools). A player can recognise the first. It can
   sometimes prove the second: a filter that folds nothing leaves a **notch in the last hertz below 22.05 kHz** (no error in simulation), but later
   loudness processing fills it. In the one library surveyed (164 tracks, by topic 04), 77 % were occupied to 21.9 kHz and 20 % had an empty top;
   no occupied file showed the notch. *Which* folding filter was used cannot be told (13-33 % errors). → [`spectral-forensics.md`](spectral-forensics.md) §5-6.
4. **What folds is small and high.** In two real recordings the 22-26 kHz band lies 64-70 dB below the audio band, so an
   ADC's alias matters only above 20 kHz. This is an argument about the file; what is heard of it is topic
   05's question. → [`spectral-forensics.md`](spectral-forensics.md) §1.
5. **Undecoded MQA can fold ultrasonics deep into the audio band, but not every encode does.** Measured on seven encodes from one label against
   their DXD masters: in the five made in 2018, folded content is only 14 dB down at 10 kHz, 4 dB at 15 kHz and 0.4 dB at 20 kHz; in two from
   2016-2017 it is like an ordinary gentle converter's. The header's filter index does not tell which. With the decoder, the folding can be cancelled. → [`mqa.md`](mqa.md) §6.1.
6. **MQA's filters are largely public, and patent and firmware agree.** The 2014 patent prints a design family; all 16
   extracted render filters contain its triangle, 13 a "legacy unflattener", and three the patent's printed one to
   3·10⁻⁷. → [`mqa.md`](mqa.md) §3, §5.
7. **An MQA file is recognisable almost with certainty** by a 40-bit marker in the XOR of the left and right samples
   (27 of 27 real files found; no false alarm in 1,223 others), if two hits or a plausible header are required. Without a decoder it is ordinary PCM with buried noise and leaky sampling; the useful act is detection. → [`mqa.md`](mqa.md) §4, §9.
8. **Fake hi-res is easy to detect, its prevalence hardly known.** A 44.1k or lossy origin leaves a cliff at 21-23 kHz
   with nothing above. In the one library counted, 22 of 235 high-rate files have it (9 %); no published census has a stated method. → [`spectral-forensics.md`](spectral-forensics.md) §2, §6.2.
9. **Pre-emphasised CDs are the one legacy case where ignoring it is grossly wrong** (+9.5 dB at 20 kHz, +10.5 dB at most), and
   de-emphasis after upsampling is nearly exact with a first-order filter. The flag is easily missed: on 18 of 38 checked discs it was not in the table of contents. → [`legacy-and-lossy-sources.md`](legacy-and-lossy-sources.md) §2.
10. **Rate conversion itself is a solved problem when done well.** Sixteen 44.1 ↔ 96 kHz round trips with SoX `-v` leave
    −125 dB below 10 kHz; FFmpeg's default loses the band above 18 kHz. → [`round-trips-and-matched-inversion.md`](round-trips-and-matched-inversion.md) §1.

## Settled

- The half-band edge of most ADC chips at single rate, from their datasheets, and its folding, from arithmetic.
- MQA's design family (B-spline sampling, triangle rendering, flattener and unflattener), its buried bitstream, and
  that it is not lossless: patents, the authors' 2019 paper and independently extracted firmware agree.
- A folded component cannot be removed afterwards without extra data (MQA's decoder has such data, a player does not); magnitude droop can be (≤ 4.6 dB at 21.9 kHz for a half-band).
- With a long interpolator there is no gain in the audio band from matching it to the decimator (computed).
- Lossy codecs' lowpass corners by bitrate, from the encoders' source code.

## Contested

- Whether MQA's short end-to-end response is audible or better: asserted from the inventors' listening;
  the published blind tests of decoded MQA found no preference (topic 05).
- Whether cutting 20-22 kHz ("apodizing") to remove folded content is worth the lost content. Its cost and its benefit
  are both above 20 kHz, and no blind test settles it (topics 04, 05).
- Whether HDCD decoders switch their interpolation filter: the patent and trade accounts say yes, the decoder chip's
  datasheet shows one response.
- How GoldenSound's MQA test tones came to be so loud. Normal behaviour explains the 35 kHz tone (measured here); the
  40 kHz one may need the encoder overload MQA claims.

## Open

- Whether other libraries resemble the one surveyed (77 % occupied, 20 % empty; MQA 2 of 1,225, HDCD 0 of 154), and how many of the occupied tracks
  are folded rather than processed after a clean conversion.
- Which filters sat in the Pacific Microsonics, Apogee, Mytek and Weiss converters behind many well-known masters. A forum list names the chips of many other units, and they fall into two groups: half-band, and the leakier Cirrus kind.
- Whether Pyramix's measured default (one upload) holds in general; Sequoia and Samplitude were not in the test.
- Why MQA's undecoded layer folds strongly in some encodes and not in others (encoder version or setting), and whether other labels' files behave alike.
- A blind fingerprint better than the spectral trend; two-sided coherence with a second release is the best lead.

The full list, with experiments, is in [`ideas-and-open-questions.md`](ideas-and-open-questions.md).

## What this means for our chain (ranked)

1. **Classify the top band per album** (empty / occupied) and let it drive a *suggested* reconstruction corner, never
   a silent one. Empty: any filter, nothing to trade. Occupied: offer the ~21 kHz corner, unless the notch at 22.05 kHz
   proves the file clean. Costs one averaged spectrum; in the library surveyed the question arises for about three tracks in four. (ideas F1, F8)
2. **Detect MQA exactly and label it.** For undecoded files suggest an early roll-off (18-19 kHz), above which
   folded and wanted content pass almost equally. Do not emulate its render filters. (F4; [`mqa.md`](mqa.md) §9)
3. **Honour pre-emphasis**: read the flag or tag, de-emphasise after upsampling, in floating point.
4. **Leave headroom before any rate conversion.** A hard-clipped master exceeded full scale by up to 1.1 dB after
   conversion here, on nearly 5 % of its samples. ([`downsampling-and-mastering-src.md`](downsampling-and-mastering-src.md) §6)
5. **Never use FFmpeg's default resampler** or SoX `-q` anywhere in the chain; `soxr` at high quality is enough.
6. **Label suspected fake hi-res**, and process it as the 44.1/48k file it is.
7. **Do not promise "inverse ADC filtering".** The converter is unknown, the gain is small, the folding stays.

## The deep docs

| File | What is in it | Who should read it |
|---|---|---|
| [`adc-and-decimation-chains.md`](adc-and-decimation-chains.md) | Converter architecture, the half-band identity, a datasheet table of chips, computed folding, studio converters, history by era | Anyone deciding what 20-22 kHz in a file is worth |
| [`downsampling-and-mastering-src.md`](downsampling-and-mastering-src.md) | How to design a decimator, the mastering tools and their measured band edges, failure modes including clipping after SRC | Anyone building or choosing an SRC |
| [`mqa.md`](mqa.md) | Timeline, encoder and patent filters, bitstream, the 16 render filters analysed, independent measurements, claims against evidence, what a player should do | Anyone asked "should we support MQA?" |
| [`spectral-forensics.md`](spectral-forensics.md) | Real music above 20 kHz, fake hi-res, noise signatures, lossy detection, band-edge fingerprinting, a detector specification | Whoever writes the detector |
| [`legacy-and-lossy-sources.md`](legacy-and-lossy-sources.md) | Codec lowpasses, bandwidth and pre-echo measured, pre-emphasis, HDCD, DTS-CD, early digital, tape, clipped masters | Whoever handles odd files |
| [`round-trips-and-matched-inversion.md`](round-trips-and-matched-inversion.md) | Repeated SRC measured, decimators matched to interpolators, inverting a known filter, analog-era phase | Readers tempted by inverse filtering |
| [`controlled-aliasing-and-undersampling.md`](controlled-aliasing-and-undersampling.md) | What permission to fold saves, CIC stages, undersampling and its price, folding that is cancelled (filter banks, MQA) | For the principle, and before designing a decimator |
| [`ideas-and-open-questions.md`](ideas-and-open-questions.md) | Features, experiments, open questions, objections and answers | Planning |
| [`examination.md`](examination.md) | The independent examination: errors found, checks made, what is unsettled | Whoever wants to know how far to trust this folder |
| [`sources.md`](sources.md), [still to read](../still-to-read.md) | Every source with its read level; what is still to read | Checking a claim |

Scripts and their saved outputs are in `scripts/`.
