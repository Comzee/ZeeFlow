# Lossy and legacy sources: codecs, pre-emphasis, HDCD, DTS-CD, early digital, tape transfers, rate families, clipped masters

**Summary.** An upsampler meets more than clean PCM. Lossy codecs remove everything above a bitrate-dependent
lowpass (LAME: 17 kHz at 128 kbit/s, 20.5 kHz at 320) and leave codec noise and pre-echo that no reconstruction
filter touches. Pre-emphasised CDs (50/15 µs, +9.5 dB at 20 kHz, +10.5 dB at most) must be de-emphasised, and doing it after
upsampling makes a first-order IIR exact (computed). HDCD hides a peak-extension and low-level-extension curve and a
filter-switch code in the LSB; ffmpeg decodes the amplitude part, nobody publicly the filter part. DTS-CDs are data,
not audio. Early digital masters carry steep analog filters, sometimes 14-bit or non-standard rates. These decide
what "the best filter" can achieve before it starts.

## Contents
1. Lossy codecs: lowpass, holes, pre-echo
2. CD pre-emphasis and de-emphasis, with a computed accuracy comparison
3. Sample-rate families: why 44.1 and 48 kHz exist
4. HDCD
5. DTS-CD and other data-in-PCM formats
6. Early digital and 14-bit sources
7. Analog tape transfers
8. Clipped and loudness-war masters; declipping (pointer)
9. What our chain should do (ranked)

---

## 1. Lossy codecs

**Lowpass.** Perceptual coders drop the top of the spectrum to spend bits where they matter. LAME's table
(`optimum_bandwidth` in `libmp3lame/lame.c` [lame-src]) for CBR/ABR: 96 kbit/s → 15.1 kHz, 112 → 15.6, 128 → 17.0,
160 → 17.5, 192 → 18.6, 224 → 19.4, 256 → 19.7, 320 → 20.5 kHz (stereo; for mono CBR/ABR the lowpass is multiplied
by 1.5, which at 128 kbit/s and up removes it entirely at 44.1 kHz); for the default VBR mode (`vbr_mtrh`) quality
V0-V9 interpolates 24.0 (no lowpass at 44.1 kHz), 19.5, 18.5, 18.0, 17.5, 17.0, 16.5, 15.6, 15.2, 7.23 kHz [lame-src].
Measured here on a mono 44.1 kHz excerpt (so without LAME's lowpass): 128 and 320 kbit/s both leave nothing above
≈ 20.2 kHz (−113 dB re the audio band in 20.5-22 kHz against −64 dB in the source) — the codec's top scale-factor
band, not a configured filter [calc-forensics]. The filter is applied in the polyphase subband domain with a transition of about
one subband (22050/32 ≈ 690 Hz at 44.1 kHz) [lame-src, "Using polyphase lowpass filter, transition band"]. The Fraunhofer FDK AAC encoder (AAC-LC, 1024-sample frames; `libAACenc/src/bandwidth.cpp` [fdk-src]) sets its
bandwidth by bitrate **per channel**: < 12 kbit/s 5.0 kHz (stereo), 12-20 → 6.4, 20-28 → 9.6, 28-40 → 13.05,
40-56 → 14.26, 56-72 → 15.5, 72-96 → 16.1, ≥ 96 kbit/s per channel → **17.0 kHz, the cap at any higher bitrate**
(so a 256 or 320 kbit/s stereo FDK encode stops at 17 kHz unless the caller overrides the bandwidth); its VBR
modes 1-5 use 13.0, 13.0, 15.75, 16.5, 19.29 kHz. FFmpeg's native AAC encoder at 256 kbit/s left the band to
≈ 21.2 kHz in the test of `spectral-forensics.md` §2 (its edge equals the 44.1k SRC's; no codec cliff seen). Consequences for an upsampler (class (e)):
- Above the codec's lowpass the decoded file holds nothing but codec artefacts (at high rates, sporadic "sfb21"
  noise in the top scale-factor band; at low rates, spectral holes that come and go). A reconstruction filter's
  behaviour between the lowpass and fs/2 changes only those artefacts, never music. An early-rolloff filter
  (HQPlayer's "poly-sinc-mqa/mp3", corner ≈ 18.4 kHz, "to clean up high frequency noise" [dsp-09 catalogue §4.7]) is
  a reasonable default for lossy sources; a filter cutting just above the detected lowpass would be the matched one.
- **The measured edge is often lower than the encoder's table** (next block): the table is an upper limit, and the encoder also empties the top band when it runs out of bits.
- **Pre-echo** is quantisation noise spread over a transform block (MP3: two 576-sample granules per 1152-sample
  frame, long blocks of 576 or short of 192 coefficients; AAC: 2048/256-sample MDCT windows) ahead of a transient: milliseconds, all frequencies. It lives in the decoded
  samples; reconstruction filters, whose ring is at the band edge, neither cause nor cure it (contrast the
  "pre-ringing" debate of dsp-04, which concerns 20-22 kHz rings of tens of µs to a few ms).
- Lossy-decoded audio is often hotter than 0 dBFS between samples (the codec's own reconstruction overshoots);
  headroom before oversampling (the engineering notes Part C §9.6) matters more for lossy than for lossless sources.

### 1.1 Bandwidth and pre-echo, measured

The encoders of one PC on 40 s of the 24/96 rock recording, brought to a full-band stereo 44.1 kHz file, and on a worst-case generated signal: 40 bursts of
decaying noise out of near silence [calc-codec, `scripts/codec_band_and_preecho.py` + `.out`] (class (e)). "Edge" is the highest 250 Hz band still within 6 dB of the source. Pre-echo is the error
power before the burst, relative to the burst's first 5 ms: mean of 40, worst case in brackets.

| Encoder | Edge | 18-20 kHz | 20-21.5 kHz | error 4-10 kHz | pre-echo 0-1 ms before | 2.5-5 ms | 5-10 ms | 10-20 ms |
|---|---|---|---|---|---|---|---|---|
| MP3 128 CBR | 16.0 kHz | −56 dB | −50 dB | −9 dB | −20 (−16) dB | −32 (−26) | −45 (−36) | −86 |
| MP3 192 CBR | 17.75 | −14 | −50 | −14 | −20 (−15) | −34 (−23) | −48 (−41) | −85 |
| MP3 320 CBR | 20.0 | 0 | −16 | −24 | −22 (−14) | −41 (−33) | −56 (−48) | −90 |
| MP3 V2 (190 kbit/s) | 16.0 | −19 | −50 | −14 | −20 (−15) | −41 (−31) | −51 (−42) | −85 |
| MP3 V0 (247 kbit/s) | 21.0 | 0 | −1 | −19 | −38 (−30) | −43 (−34) | −52 (−44) | −87 |
| AAC 128 (FFmpeg) | 17.25 | −61 | −56 | −8 | −13 (−4) | −33 (−22) | −68 (−55) | −70 |
| AAC 256 (FFmpeg) | 22.0 | 0 | 0 | −17 | −15 (−5) | −34 (−22) | −70 (−57) | −71 |
| Vorbis q3 / q6 / q9 | 17.25 / 20.0 / 21.0 | −33 / −1 / 0 | −70 / −12 / −2 | −6 / −15 / −24 | −16 / −27 / −37 | −36 / −44 / −52 | −85 to −91 | −85 to −91 |
| Opus 96 / 160 / 256 | 20.0 (all) | +2 / 0 / 0 | −15 to −19 | −9 / −13 / −20 | −18 / −21 / −21 | −44 / −50 / −50 | −75 to −83 | −82 to −85 |
| AC-3 448 | 20.75 | +1 | 0 | −38 | −23 (−15) | −40 (−32) | −56 (−47) | −88 |

Reading:
- **The edge depends on the music as well as the bitrate.** MP3 at V2 and 192 kbit/s stop at 16.0 and 17.75 kHz here although LAME's table says 18.5 and 18.6: above 16 kHz MP3 has one scale-factor band without a
  scale factor of its own, and this quiet treble is quantised to zero. A detector must not expect the table's figure.
- **High-rate codecs have no tell-tale edge.** AAC at 256 kbit/s and MP3 V0 fill the band to 21-22 kHz. This is why Deezer's detector missed AAC at 256-320 kbit/s (`spectral-forensics.md` §4).
- **All these codecs alter the music far more than any resampler**: the error at 4-10 kHz is −6 to −38 dB relative to the music, masked or not, against −125 dB and better for a good SRC (`round-trips-and-matched-inversion.md` §1).
- **Pre-echo reaches 5-10 ms back at most** with these encoders; before that the error is at the noise floor. All of them switch to short blocks at this attack. Painter and Spanias (2000) give the theory: the inverse transform spreads quantisation noise over the whole block, and only blocks of
  about 2-5 ms are short enough for the ear's backward masking [painter-spanias2000]. They list the four countermeasures (bit reservoir, window switching, gain modification, temporal noise shaping).
- **Compared with filter ringing**: codec pre-echo is broadband noise 13-40 dB below the attack in the last few milliseconds. A linear-phase reconstruction filter's pre-ring is a tone near 22 kHz. They share a name and nothing else.
- Limits: one piece of music, one generated attack, the encoders of this FFmpeg build; Apple's and Fraunhofer's own were not available.

## 2. CD pre-emphasis and de-emphasis

The Red Book allows a first-order shelf with time constants 50 µs and 15 µs; a flag in the subcode Q channel (and
in some rips' metadata or cue sheets) marks it. Pre-emphasis `P(s) = (1 + s·50 µs)/(1 + s·15 µs)`: zero at
1/(2π·50 µs) = 3183 Hz, pole at 10610 Hz, asymptotic boost 20·log10(50/15) = 10.46 dB [standard; Sony's PCM-1610
brochure describes it as "an approximate 10 dB lift at around 20 kHz" [sony-pcm1610]]. It was common on early
digital masters (the PCM-1610 era) and rare after the mid-1980s (class (d); no census found).

**The flag has two homes, and rippers often read the wrong one.** It can be set in the disc's table of contents, in the
subcode of the track itself, or in both; a CD player acts on the subcode, while most ripping software looks only at the table of contents. A collectors' list
of pressings [nibble-preemph] (class (d)) records both for 55 pressings. Of the 38 with both fields checked and the flag present in the track, **18 (47 %) do not have it in the table
of contents** (counted here). A rip of such a disc looks ordinary and plays up to 10 dB too bright at the top. The list also has 17 pressings
often said to be emphasised that are not. It is a list of suspects, not a sample, so it gives no prevalence. For a player:
trust a flag that is present, do not conclude anything from its absence, and offer a manual switch per album.

**Getting de-emphasis right digitally.** The target is the analog `D(s) = (1 + s·15 µs)/(1 + s·50 µs)`. A
first-order digital shelf at 44.1 kHz cannot match it everywhere because the analog response keeps falling towards
−10.46 dB while the digital one must be periodic in fs; the usual designs (bilinear, prewarped bilinear,
matched-z, least-squares fit) trade error near 20 kHz. Computed [calc-deemph, `scripts/deemphasis.py` + `.out`]:
see the table in §2.1 (filled from the script's output). The point for our chain: **apply de-emphasis after the
first upsampling stage** (at 705.6 kHz the warping is negligible and a matched first-order section reproduces the
analog curve over 0-20 kHz far below any audible or measurable limit), or design it as part of the FIR (a
long linear-phase FIR approximating |D| with D's minimum phase, or the analog phase exactly). Doing it before
upsampling at 44.1 kHz with a plain bilinear filter leaves a top-octave error (§2.1).

### 2.1 Computed accuracy of digital de-emphasis

Analog target |D| at 1 / 3.18 / 5 / 10 / 15 / 20 kHz: −0.37 / −2.64 / −4.53 / −7.60 / −8.89 / −9.49 dB (an emphasised
disc played without de-emphasis is too bright by these amounts). Maximum error of first-order digital
de-emphasis against the analog curve over 20 Hz-20 kHz [calc-deemph]:

| Design | 44.1 kHz: max magnitude error / phase error | 48 kHz | 88.2 kHz | 705.6 kHz |
|---|---|---|---|---|
| bilinear, no prewarp | 0.97 dB (17.1 kHz) / 14.5° | 0.85 dB / 11.6° | 0.28 dB / 2.7° | 0.0045 dB / 0.04° |
| bilinear, both corners prewarped | 2.66 dB (19.7 kHz) / 13.0° | 2.22 dB / 9.6° | 0.60 dB / 1.7° | 0.0090 dB / 0.02° |
| matched-z, DC-normalised | 0.38 dB (20 kHz) / 15.4° | 0.26 dB / 12.9° | 0.020 dB / 3.7° | < 0.0001 dB / 0.06° |
| least-squares first order (log-magnitude fit 20 Hz-20 kHz) | 0.15 dB (20 kHz) / 15.2° | 0.10 dB / 12.7° | 0.0062 dB / 3.6° | < 0.0001 dB / 0.06° |

Reading: at 44.1 kHz no first-order design gets within 0.1 dB, and all are 13-15° off in phase near 20 kHz
(a digital first-order section cannot follow the analog phase near Nyquist); prewarping both corners, a common
textbook recipe, is the worst. At 705.6 kHz every design is exact to < 0.01 dB and < 0.06°. So the right place for
de-emphasis in an upsampler is after the first ×8-×16 stage (it costs one biquad per channel at the high rate), or
folded into the long FIR as its exact analog response; a 44.1 kHz implementation needs a higher-order fit (e.g. a
second-order section or a short FIR correction) to reach 0.01 dB.

## 3. Sample-rate families: why 44.1 and 48 kHz exist

- **44.1 kHz** came from PCM adaptors that stored audio on video tape: 3 samples per active line per channel. PAL:
  294 active lines/field × 50 fields/s × 3 = 44,100; NTSC: 245 × 60 × 3 = 44,100 (monochrome rate). With colour NTSC's
  59.94 fields/s the same scheme gives 44,056 Hz, the "NTSC" rate of early Sony processors [wiki-44100,
  sony-pcm1610]. Sony's PCM-1600 (1979) carried it into the Red Book (1980), with 16 bits rather than Philips' 14
  [wiki-44100].
- **48 kHz** came from professional/broadcast standardisation from 1981; candidates between 45 and 54 kHz with simple
  relations to film and video frame rates were weighed, 60 kHz judged wasteful; 48 kHz divides evenly by 24 fps
  [wiki-48000] (the article cites Hoffner, TV Technology 2003; class (secondary)).
- **Consequences:** 44.1 and 48 kHz families do not share a small ratio (147:160), so material crossing families
  goes through a rational SRC (`downsampling-and-mastering-src.md`). 44.056 kHz masters played at 44.1 kHz are
  0.1 % (1.7 cents) sharp and short. Our chain upsamples within a family (×16 to 705.6/768 kHz) and should never
  cross families silently.

## 4. HDCD

HDCD (Pacific Microsonics, Keith Johnson and Michael Pflaumer; patent US 5,479,168, priority 1991 [pat-us5479168])
encodes a 16-bit CD compatibly and hides control codes in the LSB:
- **Peak Extension**: a "restorable soft peak limiter", "easy-over" curve from −3 dBFS that squeezes the top 9 dB of
  the input into the top 3 dB of the 16-bit file; the decoder applies the inverse curve, so decoded peaks reach
  +6 dBFS relative to the undecoded scale (hence "gain scaling": the decoder lowers non-PE material by 6 dB to match)
  [pm-model-two, pp. 35, 69-70].
- **Low Level Extension**: an average-level-driven compressor, "Normal" mode starting 45 dB below peak and raising
  gain 4 dB over an 18 dB range ("Special": from −39 dB, 7.5 dB over 26 dB); the decoder expands it back
  [pm-model-two, p. 36].
- **"Time domain" encoding**: the encoder's signal analysis selects among decimation filters; the code tells the
  decoder which complementary interpolation filter to use; in the Model Two, "time domain decoding is automatic with
  HDCD decoder filtering" [pm-model-two, p. 69; pat-us5479168: "a filter control signal ... tells the decimation
  filter which parameters to use"; "selecting complementary interpolation filters"]. The patent describes three
  symmetric FIR types and when each is chosen: *low alias* (flat, steep, "long settling time"), for strong high
  frequencies; *compromise* (less HF, wider transition), "best for simple low level signals"; and *high resolution*
  ("a dip and then a peak" at HF, fast settling, "poor alias rejection"; "poor cymbal sound"), for isolated transients.
  Each condition raises a time-weighted "call"; a change is made only when a call persists, then further changes are
  held off, with cross-fading between filters [pat-us5479168]. Coefficients and code format are not given.
- **Did decoders switch filters?** The decoder chip's datasheet gives one filter response (±0.0001 dB to 20 kHz,
  > 120 dB) "when operating as a digital filter" for ordinary discs, eight output dithers, and says nothing of a
  second filter for HDCD discs [ds-pmd100]; the manual and trade accounts say the matching filter is applied [purifi-2026,
  pm-model-two]. Unresolved: no measurement of a PMD-100 on coded material was found.
- **Decoding in software**: FFmpeg's `hdcd` filter decodes the amplitude features (peak extension, low-level gain
  adjustment, with analysis modes to show where each acts; `force_pe` extends peaks even when not signalled)
  [ffmpeg-hdcd]. It does not apply HDCD's filter selection (inference from its option list; the filter-switching
  code's meaning is not public).
- **For an exact chain**: HDCD must be decoded **before** anything that changes a bit (volume, SRC, EQ), because the
  code lives in the LSB and is checked as a pattern [pm-model-two: "Digital processing which alters the data will
  destroy the HDCD encoded information"; even "phase inversion", says the datasheet, which adds that the code occupies
  "only 1 to 5% of the LSB" over time [ds-pmd100]]. Decoded output needs ≥ 20 bits and 6 dB of extra headroom when PE is
  active. Undecoded HDCD discs with PE sound compressed at the top 3 dB, and with LLE slightly lifted at low level.

## 5. DTS-CD and other data-in-PCM formats

A DTS-CD ("5.1 Music Disc") carries a DTS Coherent Acoustics bitstream in the 16-bit PCM words of an audio CD; a CD
or DVD player cannot decode it and passes it to an external decoder over S/PDIF [wiki-dts]. On CD the stream is
usually packed **14 bits per 16-bit word** (the top two bits sign-extended), so the undecoded "audio" is noise about
12 dB below full scale rather than at full scale (class (d) for the level; the packing is in FFmpeg's DTS code:
the 14-bit core sync words `0x1FFFE800` (big-endian) / `0xFF1F00E8` (little-endian) beside the 16-bit
`0x7FFE8001` / `0xFE7F0180`, and the unpacking `& 0x3FFF` per 16-bit word [ffmpeg-dca]). The same holds for AC-3/DTS
over S/PDIF (IEC 61937, burst preamble Pa = `0xF872`, Pb = `0x4E1F` [ffmpeg-spdif]) and for MQA's buried bits
(`mqa.md` §4). An upsampler must recognise these and either pass them bit-exact (to a decoder) or refuse them;
upsampling them destroys them and plays loud noise. A sync-word scan over the first seconds is the standard guard.

## 6. Early digital and 14-bit sources

- Proprietary rates and word lengths before 1983: Soundstream (50 kHz, 16 bit), 3M (50 kHz), Mitsubishi/Denon
  variants, Sony PCM-1600/1610 (44.056/44.1 kHz, 16 bit) [wiki-48000 for the "32 to 50 kHz" range; sony-pcm1610].
  Their converters were SAR or dual-slope with analog anti-alias filters (`adc-and-decimation-chains.md` §7-8): steep,
  dispersive in the top octave, emphasis common.
- Philips' first CD players used 14-bit DACs (TDA1540) with 4× oversampling and noise shaping; this is a playback
  fact, not a source fact, but "14-bit era" masters exist from consumer PCM adaptors (Sony PCM-F1 had a 14/16-bit
  switch) [class (d), not verified here].
- What an upsampler can do: nothing about the word length (the noise is in the file); something about the analog
  filter's phase if it is known (`adc-and-decimation-chains.md` §7: an exact model reduces 116 µs of top-octave
  dispersion to < 1 µs; a ±400 Hz edge error leaves 17-28 µs); de-emphasis if flagged.

## 7. Analog tape transfers

Hi-res transfers of analog tape carry: tape hiss with its own spectrum (rising relative to music above ~10 kHz);
head-bump and azimuth errors; and, at 192 kHz and above, sometimes the recorder's **bias tone or its leakage**
(typically 100-150 kHz in professional machines) and the replay electronics' ultrasonic noise (class (d); no
measurement read here). For an upsampler this means: a "hi-res" tape transfer's content above 25-30 kHz is mostly
noise (see `spectral-forensics.md` §3), and a transfer at 96 kHz loses nothing of the tape's signal; nothing in
the file needs special reconstruction, but its ultrasonic noise should not be mistaken for content by any adaptive
filter policy.

## 8. Clipped and loudness-war masters; declipping

Masters clipped or brick-wall limited at or near 0 dBFS (the "loudness war", worst c. 1995-2015) have two problems
for an upsampler: inter-sample peaks above 0 dBFS (up to several dB; the engineering notes Part C §9.4 computes them) that clip
any fixed-point path without headroom, and the clipping distortion itself, which is in the file. Declipping is an
inverse problem: classical methods (consistent sparse reconstruction, e.g. the SPADE family; dsp-01
`beyond-bandlimited.md` treats declipping as a consistent inverse problem) and learned methods
(`../13-frontier-optimal-reconstruction/`). In our chain: headroom first (attenuate 3-6 dB before oversampling in
float), declipping only as an opt-in restoration with a detector (runs of equal samples at the extremes).

## 9. What our chain should do (ranked, class (f))

1. **Recognise non-PCM payloads before processing**: DTS/IEC 61937 sync, MQA magic (`mqa.md` §4), HDCD LSB codes.
   Pass through bit-exact or decode; never upsample a bitstream.
2. **De-emphasise flagged sources after the first upsampling stage** (or inside the FIR design), not with a 44.1 kHz
   bilinear shelf (§2.1).
3. **Decode HDCD** (amplitude features) when the code is present, before volume; give it 6 dB of headroom.
4. **For lossy sources, use an early-rolloff filter** or one matched to the detected codec lowpass; never spend a
   long Nyquist filter on codec noise.
5. **Keep 3-6 dB of float headroom** for loud masters and lossy decodes before oversampling.
6. **Flag 44.056 kHz and cross-family material** rather than silently resampling.
