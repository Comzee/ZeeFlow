# Spectral forensics: what a file's spectrum says about its history, and what a player can detect

**Summary.** Measured here on two public 24/96 and 24/192 live recordings and on fakes made from them: real music
holds energy above 22 kHz 60-85 dB below the audio band, and a 192 kHz file shows its ADC's shaped-noise hump
(70-96 kHz louder than 32-48 kHz). A "hi-res" file made from 44.1k, 48k or a lossy decode has a cliff at 21.2-23 kHz
and nothing above (−127 to −134 dB): trivially detectable. At 44.1k, a mastering SRC's empty top band is detectable
too. A full top band says one more thing: a converter that folds nothing must be zero at 22.05 kHz and leaves a **notch** in the last
hertz, a folding one leaves none (no error in 30 recordings × 13 converters, simulated). Later clipping fills the notch, so its absence proves
little; none was found in 136 occupied files of one library. **Which** folding filter was used stays unreliable: 13-33 % errors.

## Contents
1. What lives above 20 kHz in real recordings (measured)
2. Fake hi-res: tells and a measured table
3. Noise signatures: ADC humps, shaped dither, DSD noise, tape, tones
4. Lossy-in-lossless detection: what the streaming industry found
5. Fingerprinting the band edge of a 44.1k file (measured, mostly negative); 5.1 the notch at Nyquist; 5.2 error rates; 5.3 the notch in a library
6. A detector specification for our chain; 6.1 its classes applied to a real library; 6.2 payloads and fake hi-res counted
7. Limits

Pointers: the ADC models used → `adc-and-decimation-chains.md` §4; SRC presets → `downsampling-and-mastering-src.md`
§4; dsp-04's proposal to fingerprint the edge and match an apodizer → `../04-phase-time-domain-apodizing/decision-framework.md`
(Experiment B) and `apodizing.md` §9; dsp-09's report that three products ship per-track 20-22 kHz handling without
publishing the rule → `../09-hqplayer-and-commercial-upsamplers/README.md`.

---

## 1. What lives above 20 kHz in real recordings

Measured [calc-realmusic, `scripts/real_music_band_edge.py` + `.out`] on the left channel of two public audience
recordings (Live Music Archive; sources.md "Audio used"): band power relative to the 0.02-20 kHz power.

| Band (kHz) | 24/96, MixPre-3, rock (60 s) | 24/192, SD 744T, rock (45 s) |
|---|---|---|
| 10-16 | −39.4 | −37.5 |
| 16-20 | −47.9 | −45.1 |
| 20-22.05 | −60.1 | −61.0 |
| 22.05-26 | −69.7 | −64.0 |
| 26-32 | −78.5 | −73.0 |
| 32-48 | −85.1 | −69.8 |
| 48-70 | — | −71.8 |
| 70-96 | — | **−61.0** |

- Music energy falls ~30-35 dB per decade above 10 kHz in both; 20-22.05 kHz holds ~−60 dB of the audio power;
  the 22-26 kHz band that a 44.1k ADC folds is only 3-10 dB lower still. This is what makes the ADC alias in
  `adc-and-decimation-chains.md` §4 real: computed on these signals, a half-band ADC model leaves the alias 21-24 dB
  below the true content at 21-21.5 kHz and 6.5-7.4 dB below at 21.5-22.05 kHz; the Cirrus/AKM asymmetric models
  9.8-14 dB and 2.9-4 dB [calc-realmusic] (the AKM figures are 1-2 dB too pessimistic: its model was later refitted, `adc-and-decimation-chains.md` §4); the earlier spectral-slope model gave the same within 1-3 dB.
- In the 192 kHz file the band 70-96 kHz is **louder** than 32-70 kHz: the ADC modulator's shaped noise rising
  towards the 192k Nyquist (the 744T's converter in a fast, short-filter quad-rate mode, `adc-and-decimation-chains.md`
  §5). Content above ~40 kHz in such files is mostly converter noise, not music (class (e) for these two files; the
  same pattern is reported for many DXD/192k releases by Miska [miska-2016]: "modulator noise begins to rise from
  about 60 kHz").

## 2. Fake hi-res: tells, measured

Fakes made from the 24/96 recording (40 s, mono) by down-conversion and back to 96 kHz with SoX `-v`
[calc-forensics, `scripts/forensics_demo.py` + `.out`]. "Edge" = highest frequency where the 200 Hz-smoothed PSD is
within 40 dB of its 12-15 kHz level.

| Variant | 19-20.5 | 20.5-22 | 22-24 | 24-30 | 30-47 kHz | edge (kHz) |
|---|---|---|---|---|---|---|
| original 24/96 | −55.6 | −64.3 | −71.7 | −73.6 | −84.7 | 28.3 |
| from 44.1k | −55.6 | −67.1 | −133.9 | −130.2 | −127.3 | 21.2 |
| from 48k | −55.6 | −64.3 | −75.2 | −130.2 | −127.3 | 23.0 |
| from 44.1k/16-bit, shaped dither | −52.8 | −61.7 | −133.9 | −130.2 | −127.3 | 21.5 |
| from MP3 320 (mono) | −56.6 | −113.1 | −133.9 | −130.2 | −127.3 | 20.2 |
| from MP3 128 (mono) | −57.0 | −113.0 | −133.9 | −130.1 | −127.2 | 20.2 |
| from AAC 256 (FFmpeg native) | −55.8 | −67.2 | −133.9 | −130.2 | −127.3 | 21.2 |

Tells (class (e)): a **cliff** at the source's Nyquist minus the SRC transition (21.2 kHz for 44.1k, 23 kHz for
48k) with **nothing above** (−127 to −134 dB: numerical noise of a float conversion; a fixed-point fake would show
its dither floor instead); a lossy source cuts lower (20.2 kHz here for LAME without its lowpass; 15-19.7 kHz with it,
`legacy-and-lossy-sources.md` §1). A real recording's spectrum instead **continues** smoothly into its own noise
floor. The shaped-dither fake also lifts 17-22 kHz by 1.3-2.8 dB on this quiet-HF material: the shaped noise is
visible above the music there. These tells are what Spek/Audacity users read by eye; a detector is in §6.

## 3. Noise signatures

| Signature | Where it shows | Meaning | Class |
|---|---|---|---|
| Rising noise above ~40-60 kHz in 176.4k-384k files (here 70-96 kHz at −61 dB vs −70 dB at 32-48 kHz) | high-rate PCM | ADC modulator shaped noise passed by a short quad-rate decimator | (b) here, (d) [miska-2016] |
| Noise rising steeply from ~20-25 kHz | PCM made from DSD64/128 | the DSD modulator's noise, kept by the DSD→PCM decimator | (a) theory, `../07-delta-sigma-dsd/` |
| Noise rising above ~15-18 kHz to near fs/2 | 16-bit 44.1k files | noise-shaped dither (POW-R, SoX `-s`, etc.) | (a), (b) here |
| HF noise in the LSBs, flat-ish mid-band at the 16-bit level | MQA files undecoded | buried data | `mqa.md` §6 |
| A cliff at 15-20 kHz and holes that change over time | any PCM | lossy-codec history | (b) here; [hennequin-2017] |
| Hump or tone near 100-150 kHz | 192k+ tape transfers | bias leakage | (d), not measured |
| 15.734 kHz (NTSC) / 15.625 kHz (PAL) whistle; 19 kHz pilot | broadcast or video-sourced transfers | line-scan whistle, FM stereo pilot | (a) |
| Combs or gaps in the **sample-value histogram** (not the spectrum) | 16- and 24-bit masters | an undithered gain change after the last quantiser: missing codes after a gain increase, regular spikes after a decrease, their spacing giving the gain (0.1 dB → 87 codes); a doubled zero bin means truncation towards zero. Later EQ or SRC hides it, so its absence proves nothing | (a), with real CD examples [sc-dither2019, §4.1] |
| Idle tones (discrete lines at low level that move with DC offset) | ΔΣ ADC output in quiet passages | modulator limit cycles not dithered away | (a) theory (`../07-delta-sigma-dsd/`), not measured here |

## 4. Lossy-in-lossless: what the industry found

Deezer (Hennequin, Royo-Letelier, Moussallam, ICASSP 2017 [hennequin-2017]) built a codec-independent detector (CNN
on 512-sample spectrograms of 10 s excerpts) because label deliveries in FLAC sometimes carried lossy artefacts; in
building a clean training set, the first pass flagged "about 10 %" of supposedly unaltered files as previously
lossy-encoded. Detection rates 98-99 % for most codec/bitrate pairs, but AAC at 256-320 kbit/s was largely missed.
Universal Music (Koops, Micchi, Quinton, 2024 [koops-2024]) showed that such models learn the **cutoff frequency**
("Clever Hans"): varying the encoder's cutoff (14-20 kHz) degraded a naively trained model severely; a random
spectral mask during training restored robustness. Lesson for us: a cutoff is a cheap, strong cue, and an
incomplete one (high-rate AAC and cutoff-free encodes evade it).

**How common are fake hi-res releases?** No census with a stated method was found. Trade articles repeat "up to 99.8 %",
which traces to M. Waldrep's remark that about 4,500 of the Pono store's two million tracks were high-rate transfers
[headphonesty-2025]; most of the rest were sold as CD-quality files, so the figure measures a store's catalogue, not
mislabelling (class (d)). Documented single cases exist (the same article lists several). The hi-res part of
experiment X1 (`ideas-and-open-questions.md`) has now been run on one collection: 22 of 235 high-rate files show the cliff (§6.2).

## 5. Fingerprinting the band edge of a 44.1k file

The question (dsp-04 Experiment B; dsp-09's adaptive products): can a player tell, from a 44.1k file alone, which
filter made its top band, so as to choose or match its own reconstruction filter? Method [calc-realmusic]: take the
44.1k file's long-term PSD, fit a straight line (in log f) over 12-18 kHz, smooth the residual over 200 Hz, and
read it at 19-21.95 kHz. Applied to the two recordings converted to 44.1k by four ADC models and four SRCs, plus the
"no filter" reference (the source's own residual):

| Path to 44.1k (96k recording) | residual at 19 / 20 / 20.5 / 21 / 21.5 / 21.95 kHz (dB) |
|---|---|
| source itself (no 44.1k filter) | 0.3 / −3.6 / −6.1 / −10.2 / −12.6 / −16.0 |
| half-band ADC model | 0.1 / −3.8 / −6.4 / −10.6 / −14.6 / −19.0 |
| Cirrus 0.47/0.58 ADC model | 0.1 / −3.8 / −6.4 / −10.2 / −12.6 / −14.9 |
| AKM AK5578 sharp model | 0.1 / −3.8 / −6.4 / −10.5 / −13.3 / −15.9 |
| TI low-delay model | 0.1 / −4.1 / −7.3 / −12.0 / −15.8 / −19.1 |
| SoX -h | 0.1 / −3.8 / −6.4 / −14.0 / −38.3 / −80.9 |
| SoX -v -s | 0.1 / −3.8 / −6.4 / −10.2 / −12.7 / −53.9 |
| SoX -v -b 90 | 0.0 / −8.4 / −21.3 / −45.3 / −78.7 / −81.2 |
| FFmpeg swr default | −0.1 / −5.0 / −8.8 / −14.4 / −19.2 / −23.4 |

(The 192 kHz recording gives the same picture with a source residual of −4.6/−10.8/−11.6/−12.0/−13.4/−14.2.)

Reading (class (e)):
- **Detectable**: any filter that empties the top band (SoX -h/-v: −38 dB at 21.5 kHz, −81 dB at 21.95; `-b 90`:
  −21 dB at 20.5 kHz); a steep filter's last-200-Hz cliff (SoX -s: −54 dB at 21.95 kHz); FFmpeg's droop (−1.4 dB at
  20 kHz relative to the others, −7 dB at 21.95 kHz).
- **Not detectable on this material**: half-band vs asymmetric ADC vs no filter. The music's own roll-off (−10 dB at
  21 kHz relative to the trend) is as large as the filters' effect, and the alias fills in exactly where the filter
  attenuates (Cirrus at 21.95 kHz: −14.9 dB, indistinguishable from the unfiltered −16.0). The differences
  (≤ 3-4 dB, only above 21.3 kHz) are within the variation between recordings (the 192k recording's source residual
  differs from the 96k one by 5 dB at 19-20 kHz).
- The residual was smoothed over 200 Hz, which hides the last few hertz below 22.05 kHz; §5.1 looks there.
- So a per-track policy can reliably classify "empty top band" (SRC-made or lossy: an apodizing filter at the
  detected edge loses nothing) against "occupied top band" (direct ADC, steep SRC or a folding mastering SRC: the choice between Nyquist and
  apodizing remains a preference, dsp-04/dsp-05). Identifying the converter model would need a better cue: the
  alias's lack of harmonic relation, the shape of the ring after strong onsets, or the coherence of the top band between channels.
  None was tested here (Idea F6, Experiment X2 in `ideas-and-open-questions.md`).

### 5.1 The notch at Nyquist: folded or not

*Added in the examination; it corrects this topic's earlier statement that a clean and a folded top band cannot be told apart.*

**Principle** (class (a)). Decimation adds the band above 22.05 kHz, mirrored, to the band below. At f = 22.05 kHz both terms meet: the output density is
P = 2·|H(22.05 kHz)|²·S. A converter that folds nothing has H = 0 there. However steep it is, its output must therefore drop to the noise floor in the last
hertz to hundreds of hertz. A converter with its −6 dB point at Nyquist leaves P = S/2 and no drop at all. The two look alike with 200 Hz smoothing and unlike at 1 Hz resolution.

**Test** [calc-notch, `scripts/band_edge_notch.py`] (class (e)). Spectrum with 65,536 points. D = level at 21.0-21.8 kHz, continued to Nyquist with the
file's own slope, minus the level in the last 12 Hz. D ≥ 20 dB: notch. D below that and the last 12 Hz more than 6 dB above the word length's dither: no notch. Otherwise: cannot tell.
Thirty genuine high-rate recordings (random choice from a local library, with real content above 24 kHz) were passed through 15 converter
responses: three ADC models and twelve software converters, the latter from curves digitised to ±0.1-0.3 dB (`downsampling-and-mastering-src.md` §3.1).

| Converter group | Called correctly, 24 bits | 16-bit TPDF dither | D at 24 bits, 5-95 % |
|---|---|---|---|
| **Folding** (half-band, Cirrus and AKM ADC models; Saracon, RX default, Pro Tools, Pyramix, FinalCD gentle, FFmpeg default, Live) | 300 of 300 "no notch" | 300 of 300 | −2.4 to +1.9 dB |
| **Clean and full** (WaveLab, r8brain Pro 99 %, FinalCD sharp) | 90 of 90 "notch" | 81 of 90; 9 "cannot tell" | 61 to 97 dB |

No folding converter was called clean and no clean one folding. With 30 recordings the 95 % upper limit for either error is about 11 % per converter. A real
decimation of one recording gave the same decisions as the formula for five converters.

**What destroys the notch.** Anything non-linear or added after the conversion fills it. With the clean files of that recording clipped by 6 dB, D
fell from 91 to 15 and from 45 to 15 dB; by 12 dB, to 6 dB. Limiting, saturation, an added track or strong shaped dither at 44.1 kHz do the same. So:
- **Notch found:** the last filter folded nothing, and nothing was done after it. Strong evidence.
- **No notch:** a folding filter, **or** later processing. Weak evidence; it cannot be used to say "this file is folded".

### 5.2 Which filter? Error rates

Same simulation; a linear discriminant on eight residuals from 19 to 22.04 kHz, each recording tested with a rule trained on the other 29 (24 bits; a coin toss is 50 %):

| Question | First missed | Second missed |
|---|---|---|
| Half-band ADC or Cirrus-type ADC | 20 % | 13 % |
| Half-band ADC or Saracon | 20 % | 23 % |
| Half-band ADC or RX default | 30 % | 33 % |
| Any ADC or a mastering SRC with its −6 dB point at Nyquist | 21 % | 13 % |
| Folding or clean and full | 0 % | 0 % |
| Empty top band or not | 0 % | 0 % |

The negative result above is thus confirmed with numbers, and extends to mastering converters: better than chance, useless for a decision about one track. Averaging over an album
might help, since the tracks share a converter; not tested. These rates are optimistic, since mastering adds equalisation and limiting.

### 5.3 The notch in one library

164 files at 44.1 kHz from 56 folders (random, at most three per folder, 60 s from the middle; aggregates only; class (b) for that library):

| Class | Files | Share (95 % interval) |
|---|---|---|
| top band empty (21.5 kHz more than 30 dB below the 12-18 kHz trend) | 16 | 10 % (6-15) |
| 21.0-21.8 kHz within 6 dB of dither | 7 | 4 % (2-9) |
| **occupied, notch at Nyquist** | **0** | 0 % (0-2) |
| occupied, no notch | 136 | 83 % (76-88) |
| cannot tell | 5 | 3 % (1-7) |

Not one occupied file carries the mark of a clean, steep converter as the last step. Either such converters are rare here, or loudness processing after
them is nearly universal; the test cannot separate the two. Either way a player should assume that an occupied top kilohertz is a mixture.
The 10 % "empty" differs from topic 04's 20 % (§6.1) because the rules differ: 04 also counts files whose edge lies below 21.5 kHz.

## 6. A detector specification for our chain

Per track (or per album), offline at library scan, from the decoded PCM (cost: one Welch PSD per channel):
1. **Payload checks first**: MQA magic, HDCD code, DTS/IEC 61937 sync (`legacy-and-lossy-sources.md` §9, `mqa.md` §4).
2. **Long-term PSD** (Welch, 16k-point Blackman-Harris, 50 % overlap), smoothed over 200 Hz.
3. **Edge**: highest frequency within 40 dB of the 12-15 kHz level; **cliff depth**: level 500 Hz above the edge
   minus level 500 Hz below. Classes: edge ≤ 20.5 kHz with cliff > 40 dB → lossy or heavily filtered; edge 20.5-21.5
   kHz with empty top (residual < −30 dB at 21.5 kHz) → SRC of the SoX-default or Logic kind; occupied to 21.9 kHz →
   direct ADC, steep SRC, or a half-band-edged mastering SRC (Saracon, RX default, Pro Tools:
   `downsampling-and-mastering-src.md` §3.1). Within "occupied", test for the notch at Nyquist with a 65,536-point spectrum (§5.1): found → clean and
   untouched since; not found → no conclusion.
4. **Hi-res sanity** (for 88.2k+ files): energy above the source-family Nyquist (22.05 or 24 kHz) more than 20 dB
   above the file's floor → real high-rate content; otherwise → upsampled from 44.1/48k (or 48k-family cliff at
   23-24 kHz). Report, do not silently change behaviour.
5. **Noise shape**: slope of the floor above 25 kHz (rising = ADC/DSD modulator noise) for information and to keep
   any adaptive policy from treating noise as content.

Outputs drive only labelled defaults (e.g. "lossy source: early roll-off filter"), never hidden processing.

### 6.1 The classes applied to a real library (topic 04's survey)

Topic 04 ran the 44.1k band-edge classes above on one local library: 164 FLAC tracks picked at random from 56 folders, at
most three per folder, up to 90 s from the middle, left channel [calc-census; class (b), computed in
`../04-phase-time-domain-apodizing/`, write-up in its `ringing-and-gibbs.md` §6].

| Class | Share | 95 % interval (computed here, Wilson, n = 164) |
|---|---|---|
| lossy-looking (edge ≤ 20.5 kHz, cliff over 40 dB) | 0 % | 0-2 % |
| empty top band (edge below 21.5 kHz, under −30 dB at 21.5 kHz) | 20 % | 15-27 % |
| occupied to 21.9 kHz or more | **77 %** | 70-83 % |
| other | 3 % | 1-7 % |

By two other measures of the same survey, 80 % of tracks are more than 10 dB above their own word length's dither at
21.95-22.05 kHz, and 70 % have no edge as steep as 20 dB per kHz below 22.0 kHz. The median density at Nyquist is 62 dB
below that at 1 kHz (5th to 95th percentile: −88 to −41 dB).

Reading (class (f)): in this library the top band usually holds something, so the choice of what to do there applies to
about three tracks in four. "Occupied" covers direct ADC recordings, steep SRCs, folding SRCs and noise or processing added
in mastering; the shares say nothing about which. The intervals cover sampling error only, and are slightly too narrow because
tracks from one folder resemble each other. It is one collection, not commercial releases in general. Lossy sources that
keep the full band (§4) would not be caught by the 0 %.

**What this census does and does not show.** It shows how often the question "what to do with 20-22 kHz" arises in one collection. It does not show how many files are folded, which converter made
them, whether other collections look alike, or how the shares move with release year; no year or genre split was made.

### 6.2 Payloads and fake hi-res, counted in the same library

[calc-payload, `scripts/library_payload_scan.py`, `library_payload_scan_all.out`, `library_payload_scan_sample.out`] (class (b) for that library). MQA and the cliff were tested on 1,225 of its 1,267 files, HDCD on a random
sample with at most three files per folder.

| Looked for | Found | Share |
|---|---|---|
| MQA marker (rule of `mqa.md` §4), all rates | 2 of 1,225 | 0.2 % |
| HDCD code (FFmpeg's `hdcd`), 16-bit 44.1 kHz files | 0 of 154 | 0 % (95 % interval 0-2.4) |
| "Pre-emphasis" in the tags | 0 of 1,225 | not a test of the audio: rippers often miss the flag (`legacy-and-lossy-sources.md` §2) |
| **Cliff of more than 30 dB at 22.05 or 24 kHz**, files at 88.2 kHz and above | **22 of 235** | 9 % (6 of 60 in the sample limited per folder: 10 %, interval 5-20) |

The two MQA files are also the only two whose tags name MQA. The step across 22.05 or 24 kHz is 24 dB or less in 213 high-rate files and 34 to 90 dB in 22; nothing lies between, so the threshold is not
critical. Those 22 were band-limited at a 44.1 or 48 kHz rate somewhere: upsampled releases, or sessions recorded or mixed at the lower
rate and issued in a larger container. The file cannot say which, so a player should write "no content above 22 kHz" and not "fake".
Files of one album stand or fall together, so 22 files are far fewer independent cases. This is a first number for one collection, not the market's.

## 7. Limits

- Two recordings, both live rock audience tapes; studio and classical material will have other HF slopes and floors.
  The fingerprint result (§5) is a single-family negative, not a proof of impossibility.
- ADC models are Remez fits to datasheet corners (`adc-and-decimation-chains.md` §10).
- The MP3 tests were mono (LAME's lowpass multiplied by 1.5, effectively disabled); stereo encodes cut lower.
