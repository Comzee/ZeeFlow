# Jussi Laako in his own words: background, design philosophy and technical claims

**Summary.** Jussi Laako (forum names "Miska", "jussi_laako") is HQPlayer's sole author. He began amplifier and DAC
design around 1990–93, had DSP algorithms "ready already in 98 … originally made actually for different purpose"
(passive sonar), kept HQPlayer internal for ten years and founded Signalyst in 2008 [laako-axpona-2025]. His public
statements, gathered here from 860 forum posts, two 2025 talks and Signalyst's pages, are consistent over a decade:
(1) apodizing upsampling to remove the recording ADC's decimation-filter errors matters most; (2) tap count alone does
not tell how good a filter is; (3) time and frequency trade 1/x, and he aims "as short as possible in time domain while being
as good as possible in frequency domain"; (4) PCM is "a historical remnant", so the best path is high-rate SDM with
the modulator run in the computer. He has named no window, no NTF, no adaptation rule, and no patent.
Everything here is category (c), a designer's statement, unless marked.

Contents
1. Background and timeline
2. Filter design philosophy
3. Apodizing and the recording ADC
4. Ringing, phase, length and taps
5. Modulators, SDM and PCM
6. DACs, chips and hardware (incl. his DSC1)
7. On competitors: Chord, PGGB, MQA, NOS, FPGAs
8. On what is proprietary
9. Where his claims are testable, and what tests exist
10. From the full index of his Roon posts (2015–2026)

---

## 1. Background and timeline

- "I started … with my some of my own amplifier designs in 1990 and … I designed my first DA converter in 93 … then I
  had a quite a bit of DSP algorithms ready already in 98 that I originally made actually for different purpose. But I
  realized that actually I could use these algorithms for audio playback … So the HQ player project was started in 98
  and it was mostly for myself … internal development for 10 years … I started the company in 2008 and … released also
  the HQ player 1.0 … simple PCM upsampling software that could play CD directly from disk"; "eventually HQ player was
  first player application to play DSD from computer" [laako-axpona-2025 08:00–10:38]. (The change log's first post
  is HQPlayer 1.1.0 on 2009-01-06 [sig-changelog].)
- 2004, on his sonar project page: "programming as hobby since 1984, and made first commercial program at 1994. I have
  over five years of experience on passive sonar systems and teaching antisubmarine warfare at Finnish coastal
  artillery and navy" [wb-hasas-overview]. The "different purpose" of the 1998 algorithms is HASAS, whose DSP library
  he published as libDSP (`laako-libdsp.md`).
- 2017: "algorithms in HQPlayer have taken me soon 20 years to refine. Next year is 20th birthday of HQPlayer"
  [laako-roon-2017-10-23]; 2020: "I've been doing DSP software on PCs for nearly 30 years now" [laako-roon-2020-05-17];
  2026: "These span almost 30 years of development" [laako-roon-2026-04-26]; release note: "After 28 years of
  development" [sig-changelog 2026-05-25].
- Signalyst is also a vendor of "professional low-frequency signal (mainly audio) measurement, recording and playback
  systems … GIS integration" [sig-about] and of embedded Linux work ("over twenty years of experience on embedded
  Linux") [sig-embedded-page].
- Production work: HQPlayer Pro exists because mixing in native DSD256 was not possible in Pyramix (DXD) and Sonoma
  was DSD64-only: "I had the algorithms to do it … but I don't have the … full audio editor user interface. So … I
  created HQ player pro which … processes source file to output file" [laako-axpona-2025 22:40–24:11];
  demonstrations of DSD256 mixes made in HQPlayer Pro against Pyramix DXD round trips at the Linkwitz Parlor, Munich
  2025 [laako-munich-2025 20:13, 33:53].

## 2. Filter design philosophy

- "For me, the more interesting challenge is to make the filter as short as possible in time domain while being as
  good as possible in frequency domain without early roll-off or leaky/images. While simultaneously having very high
  attenuation. So going as close as possible to the impossible. Since time and frequency are 1/x related, it is
  particularly challenging" [laako-roon-2023-02-12b].
- "time and frequency are bound to each other by 1/x relationship … So essentially you have two views to the same
  thing, but from different angle. I personally prefer to stay somewhere in the middle. But offer the full spectrum of
  choices between the extremes" [laako-roon-2020-10-29].
- Target shape at 44.1k: "fair bit down by 21.5 kHz, so that it can reach full attenuation by 22.05 kHz (Nyquist),
  thus not leaking any images. And not becoming too steep to ring like hell … filter that preserves original samples
  will thus always produce some amount of images"; "steeper/longer the filter, better it looks in frequency domain and
  worse it looks in time domain. And vice versa" [laako-roon-2024-04-18b].
- Attenuation targets: "Normal poly-sinc filters are created to reach excess of 32-bit PCM resolution (> −192 dB)
  stop-band attenuation"; xtr "exceeds needs of 40-bit PCM, being over −240 dB … Since high-rate modulators can reach
  peak SNR higher than 32-bit PCM resolution at audio band frequencies" [laako-roon-2017-05-23]; "Now the filters vary
  from 192 dB to 300 dB" [laako-roon-2021-10-09].
- Families: "gauss" like Bessel, "ext2" like Butterworth [laako-roon-2026-08-19]; "Gauss is particularly correct on
  transients … ext2 is specifically focusing on harmonic constructs … xtr is more like "best of traditional filter
  approach"" [laako-roon-2026-11-07]; gauss "about 50 bits worth of reconstruction accuracy" [laako-roon-2021-06].
- Listening is part of the design: "sinc-S was result of my own listening tests, to me it is the sweet spot. And since
  is scales it behaves the same at all input/output rates" [laako-roon-2020-05-15]; on choosing between his filters,
  "focus more on what you like" [laako-roon-2024-01-16 via sautium-atlas].
- Single stage: "The non-2s poly-sinc filters are single stage, going in one step from 44.1k to for example
  22.5792 MHz (DSD512), not cascaded" [laako-roon-2017-10-23].
- Threads: "HQPlayer runs tens to hundreds of threads inside, each performing different kinds of tasks. Each thread
  is assigned a specifically designed priority by HQPlayer" [laako-as-2026-01-27].
- Asynchronous processing: "the DSP system in HQPlayer is not run synchronously with the input data, so it can go back
  and redo the calculations multiple times as necessary to arrive at better solution, based on running analysis of the
  output data" [laako-roon-2017-10-23]. He has not said which part of the program this is about.

## 3. Apodizing and the recording ADC

- Two functions: "1) Any ADC anti-alias / decimation filter will leave it's "fingerprint" on the data. Apodizing filter
  can modify this fingerprint. 2) Typical ADC anti-alias / decimation filter is pretty imperfect and leave errors to the
  data, these errors can be cleaned up with an apodizing filter. In addition to ADC, these can also originate from the
  mastering software tools" [laako-roon-2023-02-16].
- The ADC numbers he cites: "popular AKM ADC chip when producing 44.1k sampling rate output, will reach the full alias
  attenuation of 85 dB at around 18 kHz. Thus the 18 - 22.05 kHz band has rising slope of aliases" [laako-roon-2025-04-05
  via sautium-atlas]; in the 2025 talk, the AK5572's "85 decibel" attenuation and aliasing "down to 18 kHz", plus the
  ADC's DC-blocking filter as a second embedded error [laako-axpona-2025 15:20–18:31].
- Vienna 2026 restates it with datasheet plots: an ADC chip as used in the RME ADI-2 Pro has "85 decibels of
  attenuation", a transition band from 20 kHz to 25.6 kHz, "aliasing down to about 18 kilohertz"; another popular
  chip aliases to 18.5 kHz; passband ripple "can be high as 0.1 dB, which creates a pre-echo" [laako-vienna-2026
  03:39–09:53].
- "With lot of modern recordings it is essential for the upsampler to fix the errors created by the ADC and/or
  mastering stage" [laako-roon-2020-05-17b]; "With RedBook you have sort of inevitable ringing, already originating from
  the ADC's decimation anti-alias filter" [laako-roon-2021-03-20 via sautium-atlas]; "the error is baked into the PCM
  data already when the music was produced" [laako-roon-2016-03-21 via sautium-atlas].
- Detector: "If the apod counter grows to figures over 10 during a track, you know you should be using an apodizing
  filter" [laako-roon-2022-06-29 via sautium-atlas].
- The 2024 debate with PGGB's author on Audiophile Style. Zaphod Beeblebrox: removing aliasing in the audible range
  would need an apodizing corner "well into the audible range".
  Laako: "None of the filters start cutting below 20 kHz. Apodizing filters can correct three classes of different
  errors. For example one commonly used recording ADC chip has pass-band of 0.47fs (−3 dB at 20.7 kHz) and stop-band
  at 0.58fs (−95 dB). Meaning it will have aliasing down to 18522 Hz"; another "0.46fs (−3 dB at 20.2 kHz) and
  stop-band at 0.58fs (−85 dB)"; "short filter keeps the transient's energy concentration as close as possible to the
  transient"; polynomial interpolators "give best result" in time but are weak in the frequency domain;
  on bandwidth, "I consider all frequencies that are recorded from the instruments as something that matters. But not
  the distorted/erroneous ones. At least to 50 kHz, possibly also up to 100 kHz" [laako-as-2024-05-04] (c)(d).
  (e) Arithmetic check: a stop-band at 0.58 fs aliases fs − 0.58 fs = 0.42 fs; at 44.1 kHz that is 18,522 Hz, as he says.
- The 2026 "adaptive clean" filters are the continuation: "particularly good choices always when you know you are
  listening to the original recording format" [laako-roon-2026-11-07]. Theory of apodizing: `../04-phase-time-domain-apodizing/`.

## 4. Ringing, phase, length and taps

- "Filter only rings when content touches it's transition band and rings at the transition frequency"; "By definition
  linear-phase filter has as much pre-ringing as it has post-ringing. Longer the filter, longer it rings"
  [laako-roon-2021-03-20b].
- "a million tap filter rings for a million samples" [laako-roon-2021-09-27 (prior-art)].
- Taps: "number of taps is very irrelevant number. You can have few good taps, or many bad taps too" [laako-roon-2017-01-10]; "When you
  upsample to DSD, the filter operates at the modulator rate. So you get 512x16k=8M taps for DSD512"
  [laako-roon-2017-01-10]. He repeats in 2017 and 2023 that the tap count is no figure to judge a filter by
  [laako-roon-2017-10-23; laako-roon-2023-02-12].
- Length is steepness: "It is about length of the filter in time domain, in other word number of taps. If affects only
  width of the transition band. Longer the filter, steeper the slope … It is not really any measure of effectiveness"
  [laako-roon-2023-02-16].

## 5. Modulators, SDM and PCM

- "HQPlayer modulators have about 160 dB SNR at DSD64 rate. This exceeds 144 dB of 24-bit PCM" [laako-roon-2021-09-09];
  the same post shows a Dirac-pulse train at 0 and −60 dBFS through DSD64 and back with the peak "still on the same
  sample" (offered against Rob Watts's timing claims for DSD).
- "DSD256 is enough to provide over 24 PCM-bit worth of dynamic range for 100 kHz bandwidth. For DSD512 this is 200 kHz
  and for DSD1024 this is 400 kHz. With any SDM, output quality essentially depends pretty much 50/50 on the modulator
  and the D/A conversion (analog reconstruction filter)" [laako-roon-2021-09-08].
- PCM DACs: "Main issue with PCM D/A converters (R2R etc) is settling time vs analog reconstruction filter … the true
  conversion linearity is usually between 15 and 20 bits … DSD/SDM/PWM ultimately solves this linearity and settling
  time issue because there are only two values to settle to" [laako-roon-2021-09-08].
- "PCM is mostly historical remnant from the days when available DSP processing power was low" [laako-roon-2023-04-13].
- EC, Gen7, AHM, 512+fs: see `hqplayer-modulators-shapers-and-pipeline.md` §4.

## 6. DACs, chips and hardware

- On DAC chips' own oversampling (Vienna 2026): "practically all AKM, ESS … if you start with Red Book input, it only
  converts it up to 352.8 kHz rate. And then rest is done … by just copying the same sample multiple times or
  so-called sample and hold"; their filters "are usually half-band filters"; the leaked first images just above
  22.05 kHz fall where "metal dome tweeters typically have a resonance peak"; "I have practically all chips of DACs"
  at the office and measures the analogue outputs into the MHz range. In HQPlayer, by contrast, "the digital filter
  always runs … to the final actual sampling rate … if you play Red Book the digital filter runs at 11.2 MHz"
  (DSD256) [laako-vienna-2026 09:53–16:14]. DSP headroom when processing at DSD256: "about 80 to 90 dB extra … in
  the audio band" [laako-vienna-2026 19:51].

- Chip advice for direct DSD: "avoid ESS chips and go with a chip that supports Direct DSD. Like TI/BB (always), ROHM
  (always), AKM (needs to be configured) or CL (needs to be configured, and max DSD128)" [laako-roon-2026-06-22];
  manual: fifth-order modulators for ESS Sabre [hqp-man-5.7.3].
- His own system: Holo and T+A DACs on their DSD sections ("I don't use the R2R part … I also run my T+A DACs through
  their separate bit-perfect DSD D/A section") [laako-roon-2023-02-05b].
- NOS DACs: "without oversampling, timing of the transients can be off by one sample period, and the level can be
  totally incorrect … Holo Audio DACs can run at 1.5 MHz PCM rate, and have just enough analog filters" (with sweep and
  19 kHz-sine screenshots of a NOS DAC at 44.1k vs 384k) [laako-roon-2023-07-13]; "input frequencies higher than
  22.05 kHz alias (fold) down to the audio band" [laako-roon-2017-01-24 via sautium-atlas].
- **DSC1** (Signalyst's open hardware): "an Open Hardware, "discrete" delta-sigma D/A-converter specifically designed
  for 256x and higher sampling rates and optimized for seventh order modulators … no hardware support for PCM at all
  … Pure 1-bit direct delta-sigma design (DSD128+ compatible), 33-level multi-level conversion, Transient optimized
  analog reconstruction filter, Supports up to 24.576 MHz … No ultrasonic noise bumps at 22.5792 MHz and higher rates
  … as simple as possible but not any simpler"; designed for the Amanero Combo384 USB board; Rev. A documents
  [sig-hw-page]. On it: "DSD-specific ladder … On SDM (one or more bits), each bit has equal weight" [laako-roon-2021-09-09b];
  "So do most DSD DAC's, including the one I published" (multi-bit D/A stages) [laako-roon-2023-04-13b]. Rev A was announced 2014-04-18 ("open hardware design optimized for use with high order modulators of
  HQPlayer") [sig-dsc1-2014]. Its structure, from the 2017 Audiophile Style thread on the schematic: the 1-bit stream
  enters four 8-bit shift registers whose 32 outputs are summed through equal resistors (a 32-tap moving-average FIR),
  then I/V and a 4-pole Sallen-Key filter [as-dsc1-2017] (d). Laako there: "Analog FIR... Since there are 32 elements,
  there are 33 different possible output levels. The shift registers essentially create a scrambled unary coded
  value … "thermometer code". This is how most SDM converters work (for example ESS Sabre, which has 64 elements)";
  "Every bit goes through every element once and every bit is converted 32 times … the maximum sample-to-sample
  voltage step after I/V is 1/32th of the full range. Using equal weighting for each element provides best possible
  jitter rejection but less filtering effect"; agreeing that this is dynamic element matching, "ESS Sabre calls their
  DEM "Revolver" because it's a barrel rotator" [laako-as-2017-05-31]. Later boards DSC2 and DSC3 exist (reviews 2023–
  2024, DIYAudio assembly notes 2024) [dsc1-search]. On DIYAudio (2014-11-02), as "Signalyst", he ran it with
  "DSD5v3 or DSD7 modulator … Filter is poly-sinc-short-mp-2s", and on DSD64: "the Sallen-Key filter's fc is too high
  for it and it will also have some roll-off already at 20 kHz because fc of the conversion stage scales linearly with
  sampling rate. Taking the last 8-bit shift register out … would improve DSD64" [laako-diy-2014-11-02] (c). (e) The
  32-tap moving average has its first null at fs/32 and −3 dB at about 0.44·fs/32: at DSD64 −0.75 dB at 20 kHz,
  −3 dB at 39.1 kHz, null 88.2 kHz; at DSD256 −0.05 dB at 20 kHz, −3 dB 156 kHz, null 352.8 kHz (computed here),
  which is why the board is "designed for 256x and higher". DAC architectures: `../08-dac-architecture/`.

## 7. On competitors

- **Chord / Rob Watts.** Laako reports about 120 dB of attenuation for WTA1, from his own and others' measurements
  [laako-roon-2021-10-09], and spurious and idle tones in the modulator of a Chord Mojo he measured [laako-roon-2021-09-09]. "sinc-M is
  not trying to be replacement or "sound like" Chord's M-Scaler filter, it is just my take on a million tap filter"; he takes
  the M-Scaler's filter to be probably non-apodizing, so that the aliasing in the source stays [laako-roon-2020-05-17b]. Of Chord's
  products only the M-Scaler has a million-tap filter; sinc-M at 16x took "half of one core" of a fanless Pentium Silver N5000
  [laako-roon-2020-05-17]. DAC chips and Chord run the long filter only for a low ratio and use sample copy or linear
  interpolation for the rest [laako-roon-2017-01-10]. poly-sinc-xtr: "I created it for people who like Chord Dave -style filters"
  [laako-roon-2017-05-23]; sinc-L is mostly for people who prefer the type of filters Chord uses, and he does not use it
  himself [laako-roon-2025-03-27]; "technically sinc-L is maybe closer to Chord WTA although being longer" [laako-roon-2021-09-26].
  On the sinc-L sizes (2022): "These are now roughly equivalent like: sinc-Ls = Chord Mojo/Hugo sinc-Lm = Chord Dave
  sinc-Ll = Chord MScaler"; "sinc-L is 2x sinc-Ll meaning "MScaler x2"" [laako-as-2022-02-18].
- **PGGB:** his objection to filtering a track offline is the truncation at its start and end [laako-roon-2021-10-09] (section 10, "Offline long filters").
- **MQA:** filters "to clean up high frequency noise added by the MQA or MP3 encoding" [hqp-man-5.7.3]; asked about
  "MQA – It's About Time", he points to Chord as "pretty much at the opposite side of the spectrum" and himself "in
  the middle" [laako-roon-2020-10-29].

## 8. On what is proprietary

No statement found that names any filter window, modulator topology or shaper NTF (prior-art search; this search of
860 posts). No "proprietary" or "patent" claim about
his own algorithms was found; the only trademark-style mark is "AdaptiveSDM(tm)" (2014) [sig-changelog]. The
EULA forbids reverse engineering [hqp-man-5.7.3 §11]. Patents: none found (`patents.md`).

## 9. Testable claims, and the tests that exist

| Claim | Status |
| --- | --- |
| Filters reach 192–300 dB stopband | only "≥ 165 dB" verifiable by the atlas (its floor); unverified beyond (b) |
| "about 160 dB SNR at DSD64" | atlas measured idle in-band noise of −157 to −167 dB at DSD128–DSD256 re 0 dBFS PCM for most one-bit modulators (b); DSD64 not measured; consistent in order of magnitude |
| sinc-M = fixed-length sinc-Mx | atlas: bit-identical at 16x (b) |
| Gen7 / EC are improvements | atlas: in-band idle noise *rises* with EC and Gen7 (b); contested, see the modulators file |
| Apodizing corrects ADC errors audibly | no blind test found (d/f); the mechanism (removing energy near fs/2) is (a); audibility belongs to `../05-psychoacoustics-audibility/` |
| M-Scaler/WTA1 ≈ 120 dB stopband | GoldenSound measured M-Scaler ">100dB attenuation in less than 15hz" [goldensound-mscaler] (b); not a direct check of 120 dB |

## 10. From the full index of his Roon posts (2015–2026)

Sections 1 to 9 rest on 860 posts. The index holds all 8,315 posts by his account from December 2015 to
2026-12-21 (excerpts [laako-roon-index]); the posts quoted here were then opened in full (keys: `laako-roon-<date>`,
topic and post numbers in `sources.md`). All (c).

**What he recommends, counted** (e; posts whose excerpt names the item, so a lower bound). Filters: poly-sinc-gauss-long
71 (2021–2026), poly-sinc-ext2 57 (peak 2020–2021), sinc-L 47, poly-sinc-gauss-hires-lp 45, sinc-M 40, sinc-S 27,
sinc-Mx 16, gauss-xla 15, xtr 13 (none after 2021). Modulators: ASDM7EC-fast 48 (all since 2025), ASDM7ECv2 38,
ASDM7EC 37, ASDM7EC-light 34, AHM7EC8B 32, ASDM7 28. Shapers: LNS15 34, NS9 19, NS5 10. Most of the sinc-L and sinc-M mentions
answer other people's questions; he says he uses neither (section 4). So the working recommendation has moved ext2 →
gauss-long (1x) with gauss-hires (Nx), and ASDM7EC → v2 → -light → -fast.

**Window functions.** In 11 years no excerpt names a window.

**Length, steepness and attenuation are separate.** "Length of the filter mostly defines sharpness of the cut-off. Not
strictly even that. All the rest of properties depend on type of the filter. So two filters with exact same length can
have totally different attenuation and response."
In the same post: "sinc-M is always 1M taps. sinc-Mx is 1M taps at 16x conversion ratio … at DSD256 rate it is thus
256/16=16x longer and thus 16M taps" [laako-roon-2023-02-12]. sinc-L at DSD512 is "a 64 million tap filter"
[laako-roon-2024-04-16]. "There is no relation between number of taps and whether filter is apodizing or not"
[laako-roon-2021-05-25].

**Chord's filter, as he sees it.** "technically sinc-L is maybe closer to Chord WTA although being longer"
[laako-roon-2021-09-26]; the sinc-L kind has much less attenuation than his other long filters [laako-roon-2023-05-13], and he speaks of
about 120 dB higher HF leakage for the WTA1 filter [laako-roon-2020-05-18]. His objection to a filter that does not apodize: it
takes the source data to be perfect, while apodizing filters exist to correct errors in it [laako-roon-2021-05-25].

**Offline long filters.** The same post gives a testable objection to per-track offline processing: transients near the
start and end of a track "get truncated (unless you have equally excessive lead-in and lead-out times)": a 768,000-tap filter
at 768 kHz "needs 0.5 second "lead-in" and "lead-out"" (a: true of any FIR run on a track alone; gapless albums suffer most).

**Which filters do not apodize.** "minringFIR, poly-sinc-hb, closed-form and polynomial are non-apodizing ones … With
non-apodizing you can expect more album to album variation depending on what kind of tooling was used for making the album"
[laako-roon-2017-11-21]. "When there is nothing to fix in the source, poly-sinc-ext2 will sound closer to sinc-L"; most modern
recordings need an apodizing filter, he says, because of the ADC's decimation filter [laako-roon-2020-12-25].

**The adaptive-clean filters (2026).** "aclean upsamplers adapt to the source content and attempt to correct range of such
ADC originated errors. More direct the source, better the result" [laako-roon-2026-11-14]; the order gauss, ext2, xtr "is the
order of preference from my point of view … They all have same specifications like length, etc." and they suit cases "when
you know you are listening to the original recording format" [laako-roon-2026-11-07].

**20 kHz cleanup filter.** "for cleaning up hires material that doesn't have proper content beyond 20k, but contains just
some "junk" there … It was the first "fake hires" cleanup filter" [laako-roon-2026-11-26].

**Phase.** "Minimum-phase filters don't have pre-ringing, but have effect on phase response. Linear-phase filters have 50% of
the length pre-ringing. Intermediate-phase filters are between the two … If you cannot decide, go for the linear phase
variant" [laako-roon-2022-09-06]. For old progressive rock he personally prefers poly-sinc-short-mp (index, 2025-08-24 and
2026-06-23).

**Precision.** "There is no single precision, but 64, 80, 128 or arbitrary precision as necessary for the particular
operation(s) to retain wanted accuracy" [laako-roon-2025-03-22].

**Modulators.** "HQPlayer modulators have about 160 dB SNR at DSD64 rate. This exceeds 144 dB of 24-bit PCM"
[laako-roon-2021-09-09]; at DSD1024, "completely no modulator produced idle tones, spurious tones or things correlated
with the input data … All noise is totally random although frequency shaped" [laako-roon-2025-12-12]. The -fast name: "You could
think it as "fast transients", but it is also relatively light to process, only a bit heavier than -light"
[laako-roon-2026-01-13]. AHM7EC8B is his choice for DSD1024 on Holo DACs "unless you have a class-D or a tube amp"
[laako-roon-2026-08-13], in which case the fifth order: the reason he gives elsewhere is how much weight "is put on the
ultrasonic noise distribution vs audio band" [laako-roon-2026-10-16].

**DAC output filters.** His DSC1 "has 32 elements and combined with it's analog filter stage it gives flat ultrasonic noise
floor at DSD512"; some low-cost DACs "have barely 1st order analog post-filter. It would be more challenging for them to get
the SINAD ratings if they would make a proper analog filter" [laako-roon-2026-12-19].

**Hearing and tests.** He trained passive-sonar operators: "what people can hear heavily depends on practice and learning"
[laako-roon-2025-01-14]; "I listen 90% through headphones, especially when developing algorithms" [laako-roon-2023-01-28]; "there
are audible differences that don't appear in certain common types of objective measurements" [laako-roon-2025-01-07]. The index
has **no** post reporting a blind test of his filters or modulators.

**On design details.** In one post he says that there is a limit to how much of his work he explains
[laako-roon-2025-12-12].

**The 2012 guide, his fullest early explanation** [laako-as-2012-09-10] (Audiophile Style, then Computer Audiophile; read in full):
- *Apodizing, in his words:* ""Apodizing" filter is one that replaces or modifies this original ringing with it's own - that can be
  less than the original. All the filters explained below are more or less "apodizing" unless otherwise noted." Noted as
  non-apodizing: the polynomials and minringFIR. So he used the word by September 2012.
- *FFT:* "technically closer to how audio codecs work than how upsampling is traditionally done". *IIR:* "how a steep analog
  filter would sound like". *poly-sinc:* "the ones I use most and recommend the most … Single pass approach maximizes the
  filter precision". *polynomial:* "These are the controversial upsampling "filters" some people like a lot while others don't".
- *Phase:* "Minimum-phase filters for studio productions of non-classical music"; "Linear-phase filters for classical and other music
  recorded in real acoustics with minimal miking".
- *Shapers:* none at 44.1/48 kHz output, "because there is no proper frequency space available where to park the noise". NS5
  "moves aggressively roughly 40 dB worth of noise from low frequencies to ultrasonic range"; NS9 for 192 kHz, NS5 for 384 kHz.

**One design idea per filter.** Asked for a minimum-phase gauss-xl: "I don't have such thing … Would be easy to make, but there would
need to be a reason. So far, every single filter has some specific design idea (goal) behind it". On phase: "You need to pick your
poison. I prefer to focus minimizing the acausal distortion of linear-phase filters while keeping the frequency domain response good"
[laako-as-2025-02-05]. ext2-long "matches gauss-long in terms of parameters, but I didn't want to replace the original ext2"
[laako-as-2025-09-15].

**DAC correction, interview of 2026-11-11** [as-dacc-2026]: it corrects "some of the errors caused by DAC's mixed domain and analog
hardware", applied "at the last stage at the output sampling rate, which can be in the MHz range", from "a vast number of
measurements performed from the DAC analog outputs with HQPlayer driving the DAC. Separately for each output sampling rate and DAC
settings", repeated with the correction on. "Better ones usually benefit more"; "it levels out differences between DACs further, but
doesn't make those go away". No before-and-after measurement is shown.
