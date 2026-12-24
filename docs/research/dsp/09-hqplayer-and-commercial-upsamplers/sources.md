# Sources (dsp-09: HQPlayer and the commercial upsamplers)

"Read" dates are 2026-12-21 unless given. Depth: **full** = read in full; **part** = which part; **abstract**; **secondary** = read
someone describing it. Kind: (a) theory, (b) measurement, (c) vendor/designer claim, (d) forum opinion.

## Signalyst / HQPlayer primary

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| hqp-man-5.7.3 | Signalyst, *HQPlayer Desktop User Manual* 5.7.3, © 2008–2024 | https://cdn.head-fi.org/a/12503835.pdf | full (c) | every filter, shaper, modulator, integrator, DSD→PCM option; convolution, matrix, plugins, CUDA, EULA |
| hqp-man-3.14 | Signalyst, *HQPlayer Desktop User Manual* 3.14.0, © 2008–2016 | https://www.sonore.us/HQPlayer-manual.pdf | part: §2.12–2.14, integrators (c) | the 2016 filter, dither and modulator set |
| hqp-man-6.1-via-sautium | Signalyst, *HQPlayer Desktop User Manual* 6.1.0, §4.5–4.6, 2026-09-22 | not found online | **secondary** via Sautium atlas (c) | 1–5 technical rating, focus, "a variant of" lineage, Apod Y/½/N, modulator generation column. **Superseded** by hqp-man-6.3.0 |
| sig-changelog | Signalyst release posts, 2009-01-06 … 2026-12-10, 543 posts | https://signalyst.com/wp-json/wp/v2/posts (pages 1–6) | full (c) | the date of every filter, shaper, modulator and feature |
| sig-desktop-page | Signalyst, "HQPlayer 6 Desktop" product page | https://signalyst.com/hqplayer-desktop/ | full (c) | counts: 71 filters (51 L/4 I/12 M/4 impulse-optimal/3 closed form), 36 modulators, 78 SDM oversampling filters, 4 dithers + 5 shapers, 10 cleanup filters, declipping |
| sig-pro-page | Signalyst, "HQPlayer Pro" page | https://signalyst.com/hqplayer-pro/ | full (c) | Pro counts (61 filters, 30 modulators, 688 options, 10 dither options), studio-only licence |
| sig-embedded-page | Signalyst, "HQPlayer Embedded" page | https://signalyst.com/hqplayer-embedded/ | full (c) | GPU claims, ADC-error corrections, custom products |
| sig-dac-corr | Signalyst, "DAC correction support" | https://signalyst.com/dac-correction-support/ | full (c) | DAC models and rates with correction profiles |
| sig-naa-page | Signalyst, "Network Audio Adapter" | https://signalyst.com/network-audio-adapter/ | full (c) | NAA concept, devices with built-in NAA |
| sig-hw-page | Signalyst, "Hardware products" (DSC1) | https://signalyst.com/hardware-products/ | full (c) | DSC1 open-hardware discrete DSD DAC description |
| sig-downloads | Signalyst, "Downloads" | https://signalyst.com/downloads/ | full (c) | current versions (6.3.1, 5.17.3), 30-minute trial rule, SDK source |
| sig-about | Signalyst, "About" | https://signalyst.com/about/ | full (c) | company scope (audio, low-frequency signal measurement, GIS) |

## Third-party measurement of HQPlayer

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| sautium-atlas | Sautium, "HQPlayer filters and modulators, measured" (atlas), engines 6.2.3/6.3.3, published 2026-11-19, data CC BY 4.0 | https://sautium.net/hqplayer/atlas/ | full: index, all 68 filter pages, 20 modulator pages, concept pages (b) | measured corner, transition, stopband, ringing, idle noise, NTF levels; HQPlayer's internal design names; manual 6.1 quotes |
| sautium-method | Sautium atlas, "Method" | https://sautium.net/hqplayer/atlas/method/ | part (b) | how captures were made and bounds read |
| sautium-ec | Sautium atlas, "EC and generations" | https://sautium.net/hqplayer/concepts/ec-generations/ | full (b)(c) | Gen1–Gen8 table; release dates of EC-fast, AHM8B, AHM4B |

## Jussi Laako (Miska / jussi_laako), Roon Community posts read in full (raw endpoint)

All (c) designer statements. URL form `https://community.roonlabs.com/t/<topic>/<post>`.

| Key | Date | Topic / post | What it gave |
| --- | --- | --- | --- |
| laako-roon-2020-05-21 | 2020-05-21 | 6061/713 "Which HQP Filter are you using? [2015-2023]" | sinc-L intro: 1M taps at 8x, 32M at 256x, different design, non-apodizing, GPU RAM |
| laako-roon-2021-06 | 2021-06-06 | 162190/6 "Poly-sinc-gauss filters" | gauss prototype since 2015, "about 50 bits worth of reconstruction accuracy" |
| laako-roon-2021-10-09 | 2021-10-09 | 92296/114 "HQPlayer -vs- Chord WTA1" | WTA1 measured 120 dB; HQPlayer filters "from 192 dB to 300 dB"; sinc-Mx ~240 dB; on PGGB |
| laako-roon-2023-02-12b | 2023-02-12 | 244185/59 | design philosophy: "as short as possible in time domain while being as good as possible in frequency domain" |
| laako-roon-2023-02-16 | 2023-02-16 | 244185/69 | definitions of attenuation, steepness, length; gauss-xl transition ≈250 Hz; two functions of apodizing |
| laako-roon-2024-04-18b | 2024-04-18 | 261032/247 | "fair bit down by 21.5 kHz"; half-band, closed-form and sinc-L leak images; steeper = worse in time |
| laako-roon-2025-07-20 | 2025-07-20 | 292696/10 | uses ASDM7EC-fast; 512+fs trades bandwidth 200→100 kHz for headroom; AHM7EC8B for DSD1024; default filters |
| laako-roon-2025-02-05 | 2025-02-05 | 292696/2 | 5.11 rework applies to all EC-ul/light/super incl. 512+fs; EC-fast "best of all worlds"; AHM tuning |
| laako-roon-2025-09-23 | 2025-09 | 261032/1165 | ext3 renamed poly-sinc-ext2-xla; ext2/gauss matching pairs |
| laako-roon-2026-04-26 | 2026-04 | 261032/1331 | "re-evaluation of all the filter categorizations … almost 30 years of development" (the ½ Apod class) |
| laako-roon-2026-10-19 | 2026-10-19 | 277529/159 "DAC Corrections" | sinc-M = fixed-length ext2-xla; sinc-S/Mx constant time; sinc-L(h) non-apodizing half-band |
| laako-roon-2026-11-07 | 2026-11-07 | 261032/1440 | aclean-gauss/ext2/xtr; gauss = transients, ext2 = harmonic constructs, xtr = "best of traditional" |

## Jussi Laako, posts read through a search excerpt or a secondary quote

Read **in part** (Discourse search blurb) unless marked; collected by `scripts/roon_posts.py` (860 posts by user jussi_laako across 80 searches, 2015–2026).

| Key | Date | Where | What |
| --- | --- | --- | --- |
| laako-roon-2023-02-12 | 2023-02-12 | 244185/56 (prior-art web.md, opened there) | sinc-M always 1M taps; sinc-Mx 1M at 16x, 16M at DSD256; the tap count is no figure to judge a filter by |
| laako-roon-2023-02-12c | 2023-02-12 | 244185/61 | "1x=poly-sinc-gauss-long Nx=poly-sinc-gauss-hires-lp" |
| laako-roon-2023-05-21 | 2023-05-21 | "Which HQP Filter are you using? [2023]" #480 (via Sautium) | "poly-sinc-ext3 is for poly-sinc-ext2, what poly-sinc-gauss-xla is for poly-sinc-gauss-long" |
| laako-roon-2024-04-18 | 2024-04-18 | 261032/249 (via Sautium) | gauss-long "flat to 20 kHz and reaches -300 dB by 22.05 kHz" |
| laako-roon-2026-07-19 | 2026-07-19 | "Eversolo Now Supports NAA" #94 (via Sautium) | Nx filter above 50 kHz; Integer-up meaning |
| laako-roon-2026-08-19 | 2026-08-19 | 322881/80 "HQPTuner" (prior-art web.md) | "gauss" like Bessel, "ext2" like Butterworth |
| laako-roon-2021-02-24 | 2021-02-24 | 6061/1204 (prior-art web.md) | sinc-L "nothing in common" with sinc-S/M |
| laako-roon-2025-03-27 | 2025-03-27 | 132298/2551 (prior-art web.md) | "I personally don't use sinc-L" |
| laako-as-2020-10-12 | 2020-10-12 | Audiophile Style "help me to understand filters" (prior-art web.md) | sinc-S, sinc-M, ext2, xtr "about -240 dB" |

| laako-roon-2017-01-10 | 2017-01-10 | 6074/276 (raw read in full) | "512x16k=8M taps for DSD512"; DAC chips and Chord use sample copy or linear interpolation for the rest; "number of taps is very irrelevant number" |
| laako-roon-2017-05-23 | 2017-05-23 | 25687/18 (raw, full) | xtr "for people who like Chord Dave -style filters", 5x poly-sinc, > −240 dB; poly-sinc > −192 dB |
| laako-roon-2017-10-23 | 2017-10-23 | 25687/66 (raw, full) | single-stage poly-sinc to DSD512; closed-form 8M taps ≈ 360 ms; the tap count is no measure; DSP "not run synchronously … redo the calculations"; "soon 20 years" |
| laako-roon-2020-05-15 | 2020-05-15 | 107054/8 (raw, full) | sinc-S from his listening tests |
| laako-roon-2020-05-17 | 2020-05-17 | 107054/13 (raw, full) | FPGAs inefficient; only M-Scaler has 1M taps; sinc-M 16x on Pentium N5000 at half a core; "nearly 30 years" of PC DSP |
| laako-roon-2020-05-17b | 2020-05-17 | 92296/93 (raw, full) | "Likely M-Scaler is non-apodizing …"; sinc-M "my take on a million tap filter"; ADC errors must be fixed |
| laako-roon-2020-10-29 | 2020-10-29 | 44057/2606 (raw, full) | time/frequency 1/x; "stay somewhere in the middle" |
| laako-roon-2021-03-20b | 2021-03-20 | 6061/1267 (raw, full) | linear phase: pre = post ringing; rings only at the transition band |
| laako-roon-2021-09-08 | 2021-09-08 | 171119/17 (raw, full) | DSD256 > 24 bits over 100 kHz; SDM quality 50/50 modulator vs analog filter; R2R settling and 15–20-bit linearity |
| laako-roon-2021-09-09 | 2021-09-09 | 171119/38 (raw, full) | "about 160 dB SNR at DSD64"; Dirac-train DSD64 round trip; Chord Mojo idle tones |
| laako-roon-2021-09-09b | 2021-09-09 | 171119/44 (search excerpt) | DSD-specific ladder like his DSC1; "each bit has equal weight" |
| laako-roon-2021-09-26 | 2021-09-26 | 165370/69 (excerpt) | sinc-S ≈ sinc-Mx; sinc-L "closer to Chord WTA" |
| laako-roon-2021-10-24 | 2021-10-24 | 175236/9 (excerpt) | price comparison with the M-Scaler |
| laako-roon-2023-04-13 | 2023-04-13 | 239948/17 (raw, full) | "PCM is mostly historical remnant"; no commercial native PCM ADCs |
| laako-roon-2023-04-13b | 2023-04-13 | 239948/16 (excerpt) | multi-bit D/A stages: "So do most DSD DAC's, including the one I published" |
| laako-roon-2023-07-13 | 2023-07-13 | 247142/5 (raw, full) | why R2R needs oversampling; NOS sweeps at 44.1k vs 384k; Holo at 1.5 MHz PCM |
| laako-roon-2016-03-21 | 2016-03-21 | "Yggdrasil v DSD" #33, via sautium-atlas | "the error is baked into the PCM data already when the music was produced" |
| laako-roon-2017-01-24 | 2017-01-24 | "HQP and NOS DACs" #15, via sautium-atlas | NOS: input above 22.05 kHz aliases into the audio band |
| laako-roon-2021-03-20 | 2021-03-20 | 6061/1269, via sautium-atlas | "inevitable ringing, already originating from the ADC's decimation anti-alias filter" |
| laako-roon-2021-09-27 | 2021-09-27 | via prior-art web.md | "a million tap filter rings for a million samples" |
| laako-roon-2022-06-29 | 2022-06-29 | "HQPlayer Embedded Discussion [2021-2022]" #1205, via sautium-atlas | apod counter over 10 per track → use apodizing filter |
| laako-roon-2024-01-16 | 2024-01-16 | "Which HQP Filter are you using? [2024]" #9, via sautium-atlas | "focus more on what you like" |
| laako-roon-2025-04-05 | 2025-04-05 | "Sinc function" #9, via sautium-atlas | AKM ADC at 44.1k reaches 85 dB alias attenuation only at ~18 kHz |
| laako-roon-2017-02-13 | 2017-02-13 | 20824/4 (excerpt) | AMSDM7 "new and different kind of beast, what I call \"pseudo-multibit\"" |
| laako-roon-2020-01-29 | 2020-01-29 | 6061/290 (excerpt) | dither vs "none": "the effect is very small" |
| laako-roon-2020-02-21 | 2020-02-21 | 62481/92 (excerpt) | set Sample rate "Auto" with Auto rate family |
| laako-roon-2021-02-16 | 2021-02-16 | 86441/29 (excerpt) | EC raises the modulator's CPU load roughly 3x |
| laako-roon-2021-02-24c | 2021-02-24 | 146009/7 (excerpt) | "ASDM7EC is about 3x heavier than ASDM7" |
| laako-roon-2021-02-24d | 2021-02-24 | 146972/8 (excerpt) | CPU advice (i9-10900K for multichannel) |
| laako-roon-2021-06-02 | 2021-06-02 | 6061/1486, 6061/1489 (excerpts) | measured shaper/modulator plot: "starts to go off at −120 dB" |
| laako-roon-2021-06-07 | 2021-06-07 | 162286/2 (excerpt) | apod counter: "If it stays at 0, you don't necessarily need … apodizing" |
| laako-roon-2021-07-20 | 2021-07-20 | 6061/1656 (excerpt) | output SDM instead of PCM; DAC Bits does not apply to SDM |
| laako-roon-2022-01-24 | 2022-01-24 | 183551/13 (excerpt) | filter "designed for >= 705.6 rates" |
| laako-roon-2022-08-05 | 2022-08-05 | 166213/302 "HQPlayer Desktop thread" (excerpt; also in atlas) | "GPU can offload filters and convolution, but not modulators" |
| laako-roon-2023-02-05 | 2023-02-05 | 208444/73 (excerpt) | "TPDF 24b" vs "LNS15_20b" purpose-built shaper |
| laako-roon-2023-02-05b | 2023-02-05 | 208444/67 (excerpt) | his own DACs (Holo, T+A DSD sections) |
| laako-roon-2023-02-15 | 2023-02-15 | 234151/6 (excerpt) | "AMSDM7(EC) is more demanding for the DAC's analog stages" |
| laako-roon-2023-03-22 | 2023-03-22 | 237895/4 (excerpt) | CUDA/filters "eat several gigabytes" of RAM |
| laako-roon-2025-12-01 | 2025-12-01 | 292696/12 "Further information on 5.11" (raw, full) | modulator vs real D/A hardware |
| laako-roon-2026-01-13 | 2026-01-13 | "HQPlayer Desktop thread" #2099, via sautium-atlas | Gen7 -ul/-light/-fast/-super "very good", differ in "sonic character" |
| laako-roon-2026-01-17 | 2026-01-17 | 261032/1272, via sautium-atlas | "AHMxEC8B modulators require minimum DSD1024 output rate" |
| laako-roon-2026-06-10 | 2026-06-10 | 261032/1362, via sautium-atlas | a modulator's minimum output rate ("not allowed for lower output rates") |
| laako-roon-2026-06-22 | 2026-06-22 | 304268/153 (excerpt) | chip advice: avoid ESS for direct DSD; TI/BB, ROHM, AKM, CL |
| laako-roon-2026-06-22b | 2026-06-22 | "DSD to PCM conversion: does HQPlayer reconstruct clipped peaks?" #2, via sautium-atlas | declipping in DSD→PCM |

## Talks and interviews (transcripts by yt-dlp auto-subtitles; `scripts/srt_to_text.py`)

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| laako-axpona-2025 | Linkwitz Parlor, AXPONA 2025, "Jussi Laako, developer of HQPlayer discusses DSD Authoring chain" (24:41) | https://www.youtube.com/watch?v=zVMJGkG3OzA | full (auto-captions; errors in names) (c) | biography 1990/93/98/2008; ADC decimation and DC-block errors (AK5572 85 dB); PCM vs DSD production chain; why HQPlayer Pro |
| laako-munich-2025 | Linkwitz Parlor, Munich 2025, "Jussi Laako (HQPlayer Pro) on DSD Post-processing avoiding PCM" (36:08) | https://www.youtube.com/watch?v=mB_EtdCGgAc | part: skimmed by keyword (c) | same talk given live; DSD256 mix in HQPlayer Pro vs Pyramix DXD round trip, listening comparison |

## libDSP and the author's early site

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| libdsp-5.1.0 | J. Laako, libDSP 5.1.0 source tarball (GPL v2+), assembled 2005-12-17 | SourceForge project "libdsp" | full: Filter, FFTMultiRate, Rec*, FIR/IIR tables, DSPOp windows, CREDITS, spec (a)(c) | classes, design rules, constants, history in spec changelog |
| wb-libdsp-download | libDSP download page (Wayback capture 2004) | http://www.sonarnerd.net/projects/libdsp/download.html | full | dated release list 3.3.0 (2000-11-26) … 4.9.2 (2004-02-29) |
| wb-libdsp-news | libDSP news page (Wayback 2004) | http://www.sonarnerd.net/projects/libdsp/news.html | full | what each release added; split from HASAS; move to SourceForge |
| wb-libdsp-overview | libDSP overview page (Wayback 2004) | http://www.sonarnerd.net/projects/libdsp/overview.html | full | function and window lists |
| wb-libdsp-licensing | libDSP licensing page (Wayback 2004) | http://www.sonarnerd.net/projects/libdsp/licensing.html | full | GPL, donations |
| wb-projects | author's projects index (Wayback 2003–04) | http://www.sonarnerd.net/projects.html | full | "HydroAcoustic Signal Analysis System / libDSP", ©1999–2003 |
| wb-hasas-overview | HASAS overview (Wayback 2004) | http://www.sonarnerd.net/projects/hasas/overview.html | full | HASAS purpose; author background (programming since 1984, sonar, ASW teaching) |
| wb-hasas-software | HASAS software page (Wayback 2004) | http://www.sonarnerd.net/projects/hasas/software.html | full | servers, beamforming, LOFAR/DEMON, variable interpolation/decimation |
| wb-cdx | Wayback CDX index of the author's site | http://web.archive.org/cdx/search/cdx?url=sonarnerd.net* | full | later contents: HQPlayer dependency builds 2015–2025 |
| prior-art-web | earlier prior-art search, `../../prior-art/web.md` | — | full | many secondary quotes and URLs, labelled there |

## Other third-party

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| goldensound-mscaler | GoldenSound (A. Cowie), "Chord Hugo M-Scaler Measurements and Technical Evaluation", 2022-03-17 | https://goldensound.audio/2022/03/17/chord-hugo-m-scaler-measurements-and-technical-evaluation/ | full (b)(d) | ">100dB attenuation in less than 15hz"; impulse test-detection (ZOH output); WTA reconstructed as rectangle convolved with cosine tapers (SBAF user); Gaussian dither (noise-shaped at 16x), floor ~130 dB vs LNS15 |
| sautium-noise-shaping | Sautium atlas, "Noise shaping" concept page | https://sautium.net/hqplayer/concepts/noise-shaping/ | full (b) | measured shaper NTFs |

## Chord, PGGB, AuraEngine 

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| chord-products | Chord Electronics product pages: DAVE, Hugo, Hugo 2, Hugo TT 2, Qutest, Mojo, Mojo 2, Hugo M Scaler | https://chordelectronics.co.uk/product/… | full (c) | tap counts, FPGAs, cores, Pulse Array elements |
| chord-quartet-page | Chord, "Quartet" product page | https://chordelectronics.co.uk/product/quartet/ | full (c) | Blackbird WTA, 4M taps, 5 FPGAs, Pulse Array ADC |
| monoandstereo-quartet | Mono & Stereo, "Chord Electronics Quartet — a landmark digital front end", 2026-05-21 | monoandstereo.com | full (c, press) | launch date, £25,000, "tenfold" claims |
| 6moons-quartet | 6moons news item on Quartet, 2026 | 6moons.com | full (c) | 108-bit ten-shelf EQ ±18 dB, £25K |
| hificritic-2018 | K. Howard, "Tapping Into Better Digital Audio", *HiFi Critic* Jul–Sep 2018 (Chord PDF "The theory behind M Scaler technology") | chordelectronics.co.uk PDF | full (a)(c) | 1,015,808 taps; XC7A200T 740 cores, 528 used, 4096×fs, 56-bit; latency 0.6 s; N = 31,831 for −100 dB; £3,495 |
| chord-dave-tech | Chord, DAVE technical presentation | chordelectronics.co.uk PDF | full (c) | 164k taps, 256FS WTA, 166 cores, 17th-order NS with 46 integrators, 20-element Pulse Array |
| stereophile-dave | J. Atkinson, Chord DAVE review with Rob Watts interview, Stereophile (2016) | stereophile.com | part: interview (c) | three-stage WTA history; DAC64 1,024 taps; Hugo TT 26,368 |
| hfn-hugo2 | Hi-Fi News, Chord Hugo 2 review and WTA sidebar | hifinews.com | part (b)(c) | 16x + 256x, 7th-order NS; filter responses |
| hifiplus-mojo2 | Hi-Fi+ issue 205, Mojo 2 feature | Chord PDF | part (c) | "−301dB" small-signal accuracy claim |
| watts-headfi-2020-11-11 | R. Watts, Head-Fi "Watts Up…?" thread, post #1,996, 2020-11-11 | https://www.head-fi.org/threads/watts-up.800264/page-134 | full post (c, with his measurements) | WTA "a unique windowing function"; 1M-tap rectangular 6 kHz / WTA 12 Hz / Kaiser 3 Hz transition; listening notes |
| watts-nintronics-2018 | R. Watts, talk on the M Scaler and the WTA filter, Nintronics open day 2018 | https://www.youtube.com/watch?v=cgoOz6OP4_I | transcript, part (c) | "half the coefficients are identical to an ideal sinc function" (00:08:40) |
| pinkfish-2021 | Pink Fish Media, "Chord M Scaler Opinions" p.5, 2021-05-22, quoting Laako | pinkfishmedia.net | part (d) | "sinc-M was because people were asking for such number. I don't use it myself" |
| remastero-2025-01-18 | Remastero, "What Affects Reconstruction Accuracy?", 2025-01-18 (legacy engine) | https://www.remastero.com/blog-reconstruction-accuracy.html | full (b)(c) | sawtooth method; Gaussian 4k and HFT248D 2M reference filters; V9 note |
| remastero-2026-09-13 | Remastero, "Is it possible to achieve perfect upsampling?", 2026-09-13 | https://www.remastero.com/blog-processing-engine.html | full (b)(c) | Tukey/Kaiser/PGGB window comparison at 260k taps; 1 bit per doubling; 20–22 kHz listening result; 50k–200k-tap sizing |
| remastero-specs | Remastero, "PGGB Specifications & Features" | https://www.remastero.com/specifications.html | full (c) | precisions, DSD orders 5–25, noise figures |
| remastero-v9 | Remastero, "V9 detailed guide" | https://www.remastero.com/v9-details.html | part (c) | Dynamic Filtering; V7→V9 modulator table |
| remastero-home | Remastero home page | https://www.remastero.com/ | full (c) | features, price from USD 350, trial |
| audiobacon-2021 | AudioBacon, "AudioWise Inc. Announces the Launch of PGGB.IO", 2021-07-13 | https://audiobacon.com/audiowise-inc-announces-the-launch-of-pggb-io/ | via prior-art (c) | proprietary window, 250M taps per 6-min track |
| archimago-pggb-2021 | Archimago, "Mega-taps upsampling: Remastero's PGGB", 2021-07 | https://archimago.blogspot.com/2021/07/mega-taps-upsampling-remasteros-pan.html | via prior-art (b) | tap counts 234M/26M/11M |
| archimago-auraengine-2026 | Archimago, "AuraEngine: Perfectionist off-line mega-tap digital filtering", 2026-08-29 | https://archimago.blogspot.com/2026/08/auraengine-perfectioni… | full (b)(c) | AuraEngine features; hybrid phase; Meitner IDAT 1993 precedent |
| goldensound-guide | GoldenSound, "Golden's HQPlayer Oversampling Guide", The Headphone Community | https://forum.headphones.com/t/goldens-hqplayer-oversampling-guide/25410 | part (d) | sinc-L/sinc-Mx, LNS15, DAC Bits = SINAD/6, ASDM7EC-Super |

## Software libraries and players

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| soxr-h | libsoxr `soxr.h` and README/NEWS | https://github.com/chirlu/soxr | part (a) | quality recipes, phase parameter |
| r8brain-readme | r8brain-free-src README (MIT licence) | https://github.com/avaneev/r8brain-free-src | part (c) | design, files |
| libsamplerate-api | libsamplerate "Miscellaneous API Documentation" | https://libsndfile.github.io/libsamplerate/api_misc.html | part (c) | SINC converters after J. O. Smith |
| ffmpeg-resampler-doc | FFmpeg Resampler Documentation | https://ffmpeg.org/ffmpeg-resampler.html | part (c) | filter_type kaiser/blackman_nuttall, soxr option |
| rubato-readme | rubato README | https://github.com/HEnquist/rubato | part (c) | async sinc and FFT synchronous resamplers |
| camilladsp-readme | CamillaDSP README (v4.1) | https://github.com/HEnquist/camilladsp | part (c) | engine scope |
| mpd-user | MPD User's Manual, Resampler | https://mpd.readthedocs.io/en/stable/user.html | part (c) | resampler plugins |
| audirvana-help | Audirvana help, "How upsampling works in Audirvāna (SoX, r8brain)" | https://help.audirvana.com/… | full (c) | SoX/r8brain parameters |
| roon-muse-src | Roon Help Center, "MUSE DSP Engine: Sample Rate Conversion" | https://help.roonlabs.com/portal/en/kb/articles/dsp-engine-sample-rate-conversion | full (c) | polyphase, mostly apodizing, min/linear phase |
| archimago-goldilocks | Archimago, "Archimago's 'Goldilocks' Intermediate Phase suggestion", 2018-01-01 | https://archimago.blogspot.com/2018/01/musings-more-fun-with-digital-filters.html | part (d) | squeezelite string `v::4:28:95:105:45` |
| archimago-hqp-2019 | Archimago, "A Look At HQPlayer 3.25; Filtering, Dithering and DSD Conversion", 2019-02-17 | https://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html | part (b) | impulses, dithers, NS5/NS9, CPU/GPU load |
| archimago-mele | Archimago, MeLE mini PC with HQPlayer Desktop 4 from Roon, 2022-02 | archimago.blogspot.com/2022/02 | title only (d) | AVX2 requirement |
| purifi-preecho | B. Putzeys, Purifi, "DAC Filter Pre-Echo: Hidden in the Ringing" ("DAC Filters: Solved? Look Again"), tech note for Danish Sound Day 2026 | https://purifi-audio.com/blog/tech-notes-1/dac-filters-pre-echo-26 | full text (a)(b)(c) | paired-echo theory, probe, measurements of DACs and Roon's SRC, reference timeline |
| sw-measure | own measurement of libsoxr 0.1.3, libsamplerate 0.2.2, ffmpeg 8.0.1, SoX_ng 14.7.0.9, r8brain 7.7 | — | computed here (e) | the measured table in `software-players-and-resamplers.md` |

## Hardware vendors 

| Key | Source | Read | What it gave |
| --- | --- | --- | --- |
| dcs-filtering | dCS, "Filtering in digital audio" white paper (https://dcsaudio.com/assets/dCS-Filtering-whitepaper.pdf) | part (c) | 904 ADC filter ~100 taps, 20 dB at Nyquist; argument against long replay filters |
| dcs-filters-qa | dCS, "dCS Filters: Your Questions, Answered" | part (c) | filters 1–4 use |
| sph-dcs-* | Stereophile measurements of dCS Bartók, Rossini Apex, Varèse, Vivaldi | titles/part (b) | filter types measured |
| hfn-msb-* | Hi-Fi News, MSB Discrete and Premier review and lab | part (b) | R-2R, filter per rate |
| hfn-emm-da2i*, sph-emm-da2i-meas, hfn-meitner-ma3, sph-meitner-interview | Hi-Fi News / Stereophile on EMM DA2i, Meitner MA3; Stereophile interview | part (b)(c) | MDAT 2x·8x·16x to 11.29 MHz; MDAC2 1-bit 1024x; transient detection |
| sph-wadia-*, gamma-wadia-interview | Stereophile Wadia 121 and X-32 measurements; Wadia founders interview (1996) | part (b)(c) | DigiMaster: one cycle of ringing, weak image rejection |
| pat-US5226000 | D. R. Moses et al., US 5,226,000, "Method and system for time domain interpolation of digital audio signals", filed 1991-05-31, granted 1993-07-06 (CIP of US 5,075,880) | part: abstract, description (a) | spline-based curve fitting interpolation |
| sph-theta-genv, gamma-theta-moffat | Stereophile Theta DS Pro Gen V; Moffat interview | part (c) | 8x DSP filter |
| sph-molamola-*, hfn-molamola-tambaqui-reprint | Stereophile and Hi-Fi News on Mola Mola Tambaqui | part (b)(c) | 3.125 MHz PWM, 32-tap FIR DAC, filter to 26 kHz |
| sph-bricasti-*, hfn-bricasti-m3-lab | Stereophile Bricasti M1/M21; HFN M3 | part (b) | seven filters; linear/minimum at 105 dB |
| linn-upsampling-wiki, linn-organik-wiki, linn-blog-organik | LinnDocs "Up-sampling", "Organik"; Linn blog | part (c) | Virtex-4 up-sampler; non-half-band linear phase |
| hfn-ta-*, sph-ta-dac8-meas | Hi-Fi News T+A DAC 200 and SDV 3100 HV; Stereophile T+A DAC 8 | part (b) | FIR/Bézier/NOS filters measured |
| ayre-mpfilter-tech, ayre-mp-filter, sph-ayre-qb9-meas | Ayre MP filter technical note (Japanese, 2009), Ayre white paper page, Stereophile QB-9 | part (c)(b) | Measure = Craven apodizing; Listen = apodizing + slow |
| sph-meridian-8082* | J. Atkinson, Meridian 808.2 review and measurements, Stereophile 2009-04-13 | part (b)(c) | apodizing filter after Craven JAES 2004; 808.2 from CES 2008 |
| hfn-auralic-*, hfn-lumin-x2-boxout | Hi-Fi News Auralic Altair/Sirius; Lumin X2 | part (b) | filter sets measured |
| accuphase-* | Accuphase MDS, MDSD pages; DC-1000 technical PDF | part (c) | MDS++, MDSD moving-average |
| phileweb-esoteric-msdd, hth-esoteric-d1xse | Phile-web (Japanese) on Esoteric MSDD; HomeTheaterHifi D1X SE | part (c) | 2 FPGAs, 64-bit, 32 elements |
| phileweb-marantz-* | Phile-web (Japanese) news/interview on Marantz SA-10 MMM (2016-09-01) | part (c) | DSP+CPLD, 1-bit 11.2/12.3 MHz, analogue FIR |
| theear-koch, hifiadvice-pd-mpd8 | The Ear interview with Andreas Koch; HiFi-Advice MPD-8 | part (c) | 16FS → DSD 5.6 MHz → ×8 → ~45 MHz |
| sph-holo-may-meas | Stereophile HoloAudio May measurements | part (b) | OS mode minimum phase |
| gs-rockna-wd, hifiplus-rockna-wd | GoldenSound and Hi-Fi+ on Rockna Wavedream | part (b)(c) | high-tap filters, "hybrid" setting |
| totaldac-*, 6moons-totaldac3 | Totaldac pages; 6moons review | part (c) | FPGA FIFO, R-2R |
| 6moons-nagra-hd* | 6moons Nagra HD DAC review | part (c) | DSD front end |
| benchmark-* | Benchmark Media application notes (interpolator overload; DAC3/ES9028PRO) | part (c)(b) | interpolator headroom |
| denon-al32-manual | Denon DNP-800NE manual, "AL32 Processing Plus" | part (c) | marketing description only |

## Patents 

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| gp-laako | Google Patents queries, inventor "Jussi Laako" and variants | https://patents.google.com/xhr/query | full (result lists) | no patents by him |
| gp-signalyst | Google Patents, assignee/free text Signalyst | same | full | none relevant |
| justia-laako | Justia, inventor/jussi-laako | https://patents.justia.com/inventor/jussi-laako | full | 0 |
| gp-watts | Google Patents, inventor Robert Watts / John Westlake | same | full | US7286008B2, US20050054307A1 |
| gp-chord | Google Patents, assignee Chord Electronics | same | full | 2 mechanical filings |
| gp-craven | Google Patents, inventor Peter Graham Craven | same | result list | 36 results, titles and priorities |
| gp-stuart | Google Patents, inventor John Robert Stuart | same | result list | 20 results |
| gp-dcs | Google Patents, assignee Data Conversion Systems | same | result list | 6 results |
| watts-us7046080 | R. Watts, J. Westlake, US 2005/0054307 A1 / US 7,046,080 B2, "Signal processing circuit" | https://patents.google.com/patent/US20050054307A1/en | abstract, claim 1, legal events (a) | PWM feedback modulator; lapsed 2014 |
| justia-7286008 | R. Watts, US 7,286,008, "Digital amplifier" (Zetex) | https://patents.justia.com/patent/7286008 | claims (a) | digital PWM amplifier with feedback |
| pat-US5986595 | C. Lyden, A. Keady, US 5,986,595, "Reduction of mismatch errors for multibit oversampled data converters" (UCC, filed 1997-02-27) | patentimages | front page (a) | DEM prior art |

## Jussi Laako ("Miska") on Audiophile Style, "HQ Player" thread 

| Key | Date | Where | What |
| --- | --- | --- | --- |
| laako-as-2022-02-18 | 2022-02-18 | page 974, quoted by user MemoryPlayer 2022-02-21 (d, secondary quote) | sinc-Ls/Lm/Ll ≈ Chord Mojo-Hugo / DAVE / M Scaler; sinc-L = "MScaler x2" |
| laako-as-2023-05-02 | 2023-05-02 | page 1114 | L/R delay by speaker setup or matrix `delay:t=1e-3` |
| laako-as-2026-01-27 | 2026-01-27 | featured reply on pages 974/1114/1115 | "tens to hundreds of threads", each with designed priority |

## Further sources, read 2026-12-21

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| laako-as-2019-07-09 | Laako ("Miska"), Audiophile Style "HQ Player" thread p.603, 2019-07-09 | https://audiophilestyle.com/forums/topic/19715-hq-player/page/603/ | part (c) | "Extended Compensation, didn't want to start writing a book in the modulator name"; ASDM7EC load |
| as-dsc1-2017 | jabbr, "The DSC1 DAC as a way to understand how a simple DSD DAC actually works", Audiophile Style, 2017-05-31 | https://audiophilestyle.com/forums/topic/31973-the-dsc1-dac-as-a-way-to-understand-how-a-simple-dsd-dac-actually-works/ | page 1 (d) | DSC1 structure: 4×8-bit shift registers, 32-tap analogue FIR, 4-pole Sallen-Key |
| laako-as-2017-05-31 | Laako replies in the same thread, 2017-05-31 | same | (c) | 33 levels, thermometer code, DEM, equal weighting vs filtering |
| sig-dsc1-2014 | Signalyst, "Signalyst DSC1 DAC Rev A released", 2014-04-18 | https://signalyst.com/signalyst-dsc1-dac-rev-a-released/ | search snippet (c) | release date, purpose |
| dsc1-search | Google results for "Signalyst DSC1 discrete DSD DAC" (DIYAudio thread 2014, Euphonic Review DSC1/DSC2 2023–2024, DIYAudio DSC3 notes 2024, ASR 2019 thread) | — | snippets only | existence and dates of DSC2/DSC3 and discussions |
| laako-vienna-2026 | Linkwitz Parlor Talk Vienna 2026: Jussi Laako (32:19), uploaded 2026-06-23 | https://www.youtube.com/watch?v=F8dzS1dVZWM | full (c) | ADC chip aliasing/ripple; DAC chips: 8x then zero-order hold, half-bands; HQPlayer filter runs at the final rate |
| gp-US5388221A | E. Meitner, R. P. Gendron, US 5,388,221 A, "Adaptive digital audio interpolation system", filed 1992-05-05, granted 1995-02-07 | https://patents.google.com/patent/US5388221A/en | abstract, claim 1, status (a) | transition detector switching filters; expired |
| gp-meitner | Google Patents, inventor Meitner + audio terms | https://patents.google.com/?inventor=Meitner&q=(audio+OR+digital+OR+converter+OR+DSD) | list | Edmund Meitner's six patents |
| gp-koch | Google Patents, inventor Andreas Koch + audio terms | https://patents.google.com/?inventor=Andreas+Koch&q=(sigma+delta+OR+DSD+OR+audio) | list | no Playback Designs patents found |
| gp-pulsearray | Google Patents, "pulse array" inventor Watts | https://patents.google.com/?q=(%22pulse+array%22)&inventor=Watts |  | no results |
| gp-apod | Google Patents, apodising/apodizing + interpolation + audio, priority < 2012 | https://patents.google.com/?q=(apodising+OR+apodizing)+(interpolation+OR+%22sample+rate%22)+audio&before=priority:20120101 |  | medical imaging only |
| laako-as-2024-05-04 | Laako and Zaphod Beeblebrox (PGGB), "PGGB and HQPlayer Discussion" p.5, Audiophile Style, 2024-05-04 | https://audiophilestyle.com/forums/topic/69147-pggb-and-hqplayer-discussion/page/5/ | page read (c)(d) | ADC filter figures 0.47/0.58 fs, aliasing to 18,522 Hz; "three classes" of errors; the apodizing debate |
| sig-store | Signalyst store page | https://signalyst.com/store/ | full (c) | HQPlayer 6 Desktop 319 €, Embedded 319 €, USB key 150 € |
| sf-libdsp | SourceForge project "libdsp", Files: root, libdsp-stable-src, libdsp-devel-src | https://sourceforge.net/projects/libdsp/files/ | full lists | release folders with dates; status inactive; maintainer sonarnerd |
| laako-diy-2014-11-02 | "Signalyst" (Laako) posts #14, #16 in "Signalyst DSC1", DIYAudio, 2014-10-29 and 2014-11-02 (thread from 2014-04-19, 127 pages) | https://www.diyaudio.com/community/threads/signalyst-dsc1.254935/ | page 1 of 127 (c) | board fixes; modulators/filter he used; DSD64 roll-off |
| denon-ultra-al32 | Denon DCD-3000NE manual, "Explanation of terms: Ultra AL32 Processing" | https://manuals.denon.com/DCD3000NE/NA/en/YRWWSYrwuhorzf.php | (c) | vendor wording only |
| wiki-dsee | Wikipedia, "DSEE" (article flagged for primary sources), read 2026-12-21 | https://en.wikipedia.org/wiki/DSEE | (secondary) | DSEE 2006, HX, Extreme 2020, Ultimate 2020; 192 kHz, 24/32-bit |
| sony-dsee | Sony support articles 00230269 (2024) and 00246257 (2026) | https://www.sony.com/electronics/support/articles/00230269 |  snippets (c) | "predictions to make low-resolution files sound almost like High-Resolution Audio" |
| weiss-dac502-reviews | Stereophile and Australian Hi-Fi (issue 520) reviews of the Weiss DAC502, reprinted as PDFs on weiss.ch (2022) | https://weiss.ch/wp-content/uploads/2022/06/Stereophile-502-Review.pdf ; https://weiss.ch/wp-content/uploads/2022/06/Weiss_DAC502_Review_Australian_Hi-Fi_Magazine_520.pdf | (b)(d) | single linear-phase filter, no filter choice |
| weiss-helios-2026 | Future Audiophile, "Weiss Engineering Helios DAC reviewed", 2026-10-21; Weiss Helios user manual (2023, no upsampling-filter section) | https://futureaudiophile.com/weiss-engineering-helios-dac-reviewed/ ; https://weiss.ch/wp-content/uploads/2023/01/helios_userman.pdf | search snippet; manual (d)(c) | "two basic filters, a minimum phase, and a linear phase" |
| jriver-search | Google results on JRiver's resampler: yabb.jriver.com topics 85365 (2013), 105946 (2016), 144394 (2026-10-01); Audiophile Style topic 28492 (2016-07-13) | — | snippets only (d)(c) | SSRC then optional SoX (2016) |
| jriver-wiki | JRiver wiki, "Output Format", last edited 2018-02-24 | https://wiki.jriver.com/index.php/Output_Format | read in full (2026-12-22) | |
| archimago-2021-sox-dsd | Archimago, "Measurements: a look at DSD and using SoX…", 2021-10-02 | http://archimago.blogspot.com/2021/10/measurements-look-at-dsd-and-using-sox.html |  snippet (b) | JRiver 24 PCM-to-DSD "quite good" |

## Added in the second reading (2026-12-21)

Signalyst primary (first party, (c)):

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| hqp-man-6.3.0 | Signalyst, *HQPlayer Desktop User Manual* 6.3.0, © 2008–2026, 66 pages, file dated 2026-12-02 | ships with the program | **full**, all 66 pages (2026-12-21) (c) | the newest first-party text: filter table, modulator "Generation" column, ten cleanup filters, DAC bits, apodizing counter, every "adaptive". Replaces hqp-man-6.1-via-sautium |
| hqp-help-6.2.1 | Signalyst, HQPlayer Embedded 6.2.1, configuration help page served by the program (title still "HQPlayer 5 Embedded", © 2018–2026) | shipped in the package (`var/lib/hqplayer/web/config.html`) | full | quality 1–5, focus, genre, ratio, apodizing flag and lineage of all 69 filters; 36 modulators; 8 integrators; 13 noise filters; level settings. Replaces hqp-man-6.1-via-sautium |
| hqp-man-old | HQPlayer Desktop manuals 3.7.1, 4.9.0 and 5.16.2, and the help pages of Embedded 5.1.1 and 5.12.1 | Internet Archive captures of signalyst.com/bins/ | filter, shaper, modulator tables | which filters existed in which version |
| hqp-deb-changelogs | Debian change logs inside Desktop 3.7.1, 4.9.0, 5.16.2 and Embedded 5.12.1 | same packages | full | build dates; hb two-stage 5.14.0; ext2 group 5.15.0; ext2-hires 5.15.1; gauss-halfband-s 5.2.0 |
| laako-roon-index | Roon Community, posts by user jussi_laako, Dec 2015 to 2026-12-21 | https://community.roonlabs.com/u/jussi_laako (index built by `scripts/roon_harvest.py`) | 8,315 excerpts, searched by term, not read one by one | counts and leads; posts quoted were opened in full, below |

Laako posts opened in full (`https://community.roonlabs.com/raw/<topic>/<post>`):

| Key | Topic/post | Key | Topic/post |
| --- | --- | --- | --- |
| laako-roon-2017-11-21 | 25687/72 | laako-roon-2017-01-24 | 18636/16 |
| laako-roon-2020-05-18 | 92296/95 | laako-roon-2020-12-25 | 6061/1078 |
| laako-roon-2021-05-25 | 147212/14 | laako-roon-2021-09-26 | 165370/69 |
| laako-roon-2022-09-06 | 6061/2894 | laako-roon-2023-01-28 | 199027/47 |
| laako-roon-2023-03-28 | 244185/234 | laako-roon-2023-05-13 | 244185/437 |
| laako-roon-2024-04-16 | 132298/1580 | laako-roon-2025-01-01 | 289917/4 |
| laako-roon-2025-01-07 | 289922/92 | laako-roon-2025-01-14 | 290719/7 |
| laako-roon-2025-03-22 | 261032/855 | laako-roon-2025-12-12 | 311401/48 |
| laako-roon-2026-01-13 | 166213/2099 | laako-roon-2026-08-13 | 261032/1397 |
| laako-roon-2026-09-17 | 261032/1430 | laako-roon-2026-09-23 | 261032/1435 |
| laako-roon-2026-10-16 | 132298/3225 | laako-roon-2026-11-07 | 261032/1440 |
| laako-roon-2026-11-09 | 166213/2206 | laako-roon-2026-11-14 | 261032/1447 |
| laako-roon-2026-11-26 | 244327/2873 | laako-roon-2026-12-19 | 132298/3258 |
| laako-roon-2026-12-03 | 166213/2217 (index excerpt only) | | |

Other vendors:

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| weiss-saracon-manual | Weiss Engineering, *Saracon Manual (Windows)*, 2023 upload | https://weiss.ch/wp-content/uploads/2023/02/saracon-manual-win.pdf | settings §3, appendix (technical data) (c) | modulators, filter modes, THD+N tables |
| weiss-saracon-page | Weiss, Saracon product page | https://weiss.ch/products/pro-audio/saracon/ | full (c) | dithers, claimed THD+N |
| psaudio-ds2 | PS Audio, DirectStream DAC MK2 product page | https://www.psaudio.com/products/directstream-dac-mk2 | full (c) | rates and claimed S/N of each stage |
| as-schiit-yggy-2025 | Audiophile Style, "Schiit Yggdrasil LIM vs MIB, with Byggy on the horizon", 2025-08-04 | https://audiophilestyle.com/ca/reviews/review-schiit-yggdrasil-lim-vs-mib-with-byggy-on-the-horizon-r1370/ | full (d, quoting Schiit) | closed-form filter claim; Byggy modulator |
| 6moons-xxhighend | 6moons, "XXHighEnd & Phasure NOS-1 DAC" | https://6moons.com/audioreviews/xxhighend/2.html, …/3.html | pages 2–3 (d) | signal path incl. Arc Prediction |
| as-nos1 | Audiophile Style, "Phasure NOS1 vs. Pacific Microsonics Model Two", from 2011-01 | https://audiophilestyle.com/forums/topic/6287-phasure-nos1-vs-pacific-microsonics-model-two/ | page 1 | Stordiau's own words |
| euphony-guide-4 | Euphony Audio, *Euphony 4.0 Guide*, 2022 | https://audiokernel.com/EuphonyGuide4.pdf | §4.3.1.1.2.1 (pp. 57–58) (c) | upsampling engines and options of Stylus |
| foobar-components | foobar2000 component repository, SoX Resampler (search-result text) and SRC Resampler (page) | https://www.foobar2000.org/components/view/foo_dsp_sox_resampler, …/foo_dsp_src_resampler | SRC page full; SoX page from the search extract (c) | which libraries foobar uses |

AuraEngine's present state, the DIY world and the HQPlayer alternatives (READMEs read 2026-12-21):

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| aura-readme | ToxaDev, AuraEngine README, version 2.4.4 | https://github.com/ToxaDev/aura-engine | filters, apodizer, DSD and release notes (c) | Kaiser β 14, 30M taps, modulator table, real-time player |
| aura-auto | ToxaDev, "Auto — a filter made for each track" (`docs/24-auto-filter.md`) | same repository | §1–4 (c)(a) | `2·K·L` taps argument; the two grids |
| headmania | HeadMania.org UpSampler, product page | https://upsampler.headmania.org/ | filter, DSD and FAQ parts (c) | tap counts, edge widths, EC modulators |
| aurallis-readme, aurallis-ref | hamu-Aurallis, AurallisCore README and `REFERENCE_DSP.md` | https://github.com/hamu-Aurallis/AurallisCore | full (c) | Remez and DPSS filters, trellis parameters |
| foo-dsd-trellis | mann1x, foo_dsd_trellis README | https://github.com/mann1x/foo_dsd_trellis | first third (c) | the two modulator modes |
| dsd-roon | ktamiola, dsd-roon-processor README | https://github.com/ktamiola/dsd-roon-processor | filters, results (c) | default apodizing minimum phase; SNR figures |
| daphne | cychang-ykc, Daphne README | https://github.com/cychang-ykc/Daphne | nodes, licence (c) | Kaiser sinc, CIFF modulator |
| bitspring | crash2bash, BitSpring README | https://github.com/crash2bash/bitspring | upsampling and DSD parts (c) | filter lengths, S/N figures |
| rooplayer | tzungli, roop2 README | https://github.com/tzungli/roop2 | DSP part (c) | HQPlayer-like filter names |
| foo-pggb-rt | Audiophile Style, "foo_pggb_rt", page 4, 2023-04-03 | https://audiophilestyle.com/forums/topic/67879-…/page/4/ | search excerpt only (d) | "1M speed option" |

More patents (read 2026-12-21):

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| pat-US5532950 | D. W. Moses et al. (Wadia Digital), "Dynamic digital filter using neural networks", US 5,532,950 A, 1996-07-02 | https://patents.google.com/patent/US5532950A/en | abstract, background, claims 1–3 (a) | signal-adaptive reconstruction filter, 1994 |
| gp-wadia, gp-ess | Google Patents lists, assignees Wadia Digital and ESS Technology | https://patents.google.com/?assignee=Wadia+Digital, …?assignee=ESS+Technology | lists | titles, dates |
| gp-playback, gp-roon, gp-purifi, gp-pioneer, gp-dsee, gp-denon, gp-ted, gp-schiit | Google Patents result pages for those assignees | https://patents.google.com/?assignee=… | first result page each | counts, titles, abstracts |
| ep-laako, ep-signalyst, ep-chord | Espacenet result pages | https://worldwide.espacenet.com/patent/search?q=… | full | 0; 0; list |

Last additions (read 2026-12-21):

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| laako-as-2012-09-10 | J. Laako, two posts in "hqplayer resampling filter setup guide for ordinary person", Audiophile Style, 2012-09-10 | https://audiophilestyle.com/forums/topic/13071-hqplayer-resampling-filter-setup-guide-for-ordinary-person/ | page 1 (c) | what each filter and shaper is, 2012 |
| laako-as-2025-02-05 | J. Laako in "BK's HQP Filter Discussion", page 5, 2025-02-05 and -06 | https://audiophilestyle.com/forums/topic/70670-bks-hqp-filter-discussion/page/5/ | page (c) | one goal per filter; phase |
| laako-as-2025-09-15 | J. Laako in "HQ Player", page 1486, 2025-09-14 and -15 | https://audiophilestyle.com/forums/topic/19715-hq-player/page/1486/ | page (c) | ext3 renamed; ext2 against ext2-long |
| as-dacc-2026 | The Computer Audiophile, "Interview: Jussi Laako on HQPlayer DAC Correction", 2026-11-11 | https://audiophilestyle.com/ca/bits-and-bytes/interview-jussi-laako-on-hqplayer-dac-correction-you-may-need-this-r1457/ | full (c) | how corrections are made |
| watts-soundnews-2026-10 | SoundNews, "Rob Watts - in conversation with the designer of the Chord Quartet", 2026-10-17 | https://soundnews.net/interviews/rob-watts-in-conversation-with-the-designer-of-the-chord-quartet/ | WTA and Blackbird parts (c) | five variables; two opposed errors; 4·10²⁸ taps |
| diy-fpga-2026 | headache7504, "Building a sinc FIR filter FPGA DAC from scratch", diyAudio, 2026-02-24 | https://www.diyaudio.com/community/threads/building-a-sinc-fir-filter-fpga-dac-from-scratch-trying-to-get-beyond-dave-territory.437814/ | page 1 (d) | 114k-tap Kaiser sinc on an Artix |
| sph-hapz1es-meas | J. Atkinson, Sony HAP-Z1ES measurements, Stereophile, 2014-05 | https://www.stereophile.com/content/sony-hap-z1es-high-resolution-file-player-measurements | digital filter part (b) | behaviour with the DSD Remastering Engine on |
| sony-dsdre | Sony, TA-ZH1ES specifications (search extract; the page returns 403) | https://www.sony.com.tw/en/electronics/audio-components/ta-zh1es/specifications | extract (c) | all PCM to DSD 11.2 MHz |
