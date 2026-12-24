# HQPlayer's dithers, noise shapers, delta-sigma modulators and the rest of its pipeline

**Summary.** HQPlayer 6 has 4 dithers and 5 PCM noise shapers (NS1, NS4, NS5, NS9, LNS15), 36 one-bit and multi-level
delta-sigma modulators in eight "generations" (DSD5 of before 2013 to AHMxEC4B of 2026), eight SDM integrators for
DSD→DSD conversion, three SDM rate converters, thirteen DSD→PCM noise filters and thirteen DSD→PCM conversion
algorithms besides "none" [sig-desktop-page; hqp-help-6.2.1, counted]. This file lists each with the manual's words, its release date and what
the Sautium atlas measured at HQPlayer's digital output, then covers volume, limiter, DAC bits, gain compensation,
rate selection, convolution, matrix, GPU offload, NAA, DAC corrections, products and licensing. The mathematics of
shapers and modulators is in `../06-dither-noise-shaping/` and `../07-delta-sigma-dsd/`; this is the record.

Contents
1. Dither and PCM noise shapers
2. Delta-sigma modulators: the list, the generations, the dates
3. What the atlas measured of the modulators
4. What the designer says about the modulators
5. SDM integrators, SDM rate conversion, DirectSDM
6. DSD→PCM: conversion algorithms and noise filters
7. Level: volume, soft limiter, headroom, PCM gain compensation, DAC bits
8. Rates: adaptive output rate, auto rate family, 1x/Nx, 48k DSD
9. Convolution engine, matrix, plugins, speaker setup
10. GPU (CUDA) offload, multicore, blocks
11. DAC corrections, source analysis, cleanup and declipping
12. Network Audio Adapter (NAA)
13. Products, platforms, licensing, prices
14. Observations

---

## 1. Dither and PCM noise shapers

The table is the 2024 manual's [hqp-man-5.7.3 §4.3]; dates are from the change log [sig-changelog].

| Name | Manual description (abridged quote) | Introduced / changed |
| --- | --- | --- |
| none | "only rounding … Not recommended" | — |
| NS1 | "Simple first order noise-shaping … Suitable mostly for 176.4/192 kHz upsampling"; "Use of "NS1" with equipment sensitive to ultrasonic noise is not recommended" | ≤3.14 |
| NS4 | "Fourth order noise-shaping. Similar in shape as "shaped" dither. Suitable for all rates equal or higher than 88.2 kHz" | tuned 2.5.4.4 (2011-01-18) |
| NS5 | "Fifth order … Fairly aggressive … designed for 8x and 16x rates (352.8/384/705.6/768 kHz) … Especially good for PCM1704" | new 2.6.1 (2011-05-21) |
| NS9 | "Ninth order … Very aggressive … designed especially for 4x rates (176.4/192 kHz) … Especially good for older 16-bit 4x rate capable multibit-DACs like TDA154x" | tuned 2.5.4.4; "Completely reimplemented" 2.6.1 (2011-05-21) |
| LNS15 | "15th order linear noise shaping. Smooth noise-shaping slope designed especially for 16x rates (705.6/768 kHz) … Can be also used at 8x rates" | Embedded 4.14.0 (2020-01-30), Pro 4.5.0 (2020-02-06) |
| RPDF | "White noise dither … only suitable for 24-bit or higher output hardware" | ≤3.14 |
| TPDF | "the industry standard simple dither … recommended if playback rate is 44.1/48 kHz. Recommended for general purpose use" | ≤3.14 |
| Gauss1 | "Gaussian Probability Density Function. High quality flat frequency dither recommended for rates at or below 96 kHz" | 2.7.5.2 (2011-12-31) |
| shaped | "Shaped dither … lower audibility of the dither noise. Suitable for … 88.2/96 kHz, or higher" | ≤3.14 |

The 2011 release note for NS5/NS9: "These noise shapers are very aggressive and can provide a lot of extra SNR in the
critical frequency band" [sig-changelog 2011-05-21]. The manual's R2R advice: "For Holo Audio and Denafrips R2R DACs,
setting Bits to 20 is recommended. Also when a suitable noise-shaper, such as LNS15, NS9 or NS5 is used in combination
with high output rates, linearity errors inherent to all R2R DACs can be corrected. This will lower distortion of
especially low level signals and reduce zero-crossing distortions" [hqp-man-5.7.3 §4.3]. The 6.3.0 manual keeps the advice and
refines the numbers: Holo (Cyan 2, Spring 1 to 3, May) 20, **Denafrips 19**, LAiV Harmony DAC and µDAC 18 [hqp-man-6.3.0 §4.4].

Laako on use: "R2R DACs very likely have at most 20 bits of linear region … Usually you can see where linearity begins
to go off from a straight line, then round it down to nearest bit. For example for Holo Audio May (and Spring) you can
see it starts to go off at −120 dB" [laako-roon-2021-06-02]; "For measurements, I use TPDF dither unless I'm testing
effect of noise-shaper. For 352.8/384k rates NS9 or NS5 may be better choice, but LNS15 should also work, although
designed for >= 705.6 rates" [laako-roon-2022-01-24]; for a 32-bit output "as long as you have something else than
"none", the effect is very small" [laako-roon-2020-01-29]; he demonstrated a Holo Spring 3 at −120 dBFS, 705.6k:
"TPDF 24b" versus "20-bit, through purpose built noise-shaper: … LNS15_20b" [laako-roon-2023-02-05]. If PCM goes to a
delta-sigma DAC instead: "you cannot fix it up the same way you do with R2R PCM ladders, you should be using HQPlayer
to output SDM instead" [laako-roon-2021-07-20].

**How to find the DAC-bits value** (his procedure, 2026): play a full-scale 32-bit TPDF or 64-bit float 1 kHz tone at 44.1k
to 705.6k with LNS15, turn HQPlayer's volume to −120 dB, and "do a binary search on the highest bits value where you still
don't have any distortion components" [laako-roon-2026-09-17]. His own results: Holo Spring 3 clean at 20 bits; LAiV µDAC
loses its harmonics at 19 bits and its level error only at 18 [laako-roon-2026-09-23]. Why it works: "it removes
non-linearity distortion from the output when combined with a suitable noise-shaper like LNS15 and high enough output rate
(352.8k or higher), on Holo Audio R2R DACs" [laako-roon-2025-01-01].

What is not public: the NTF of any shaper (zeros, poles, out-of-band gain), the meaning of "linear" in LNS15, and
whether NS5/NS9 are optimised against a hearing curve. Third parties have published plots of single settings only: Archimago of TPDF, Gauss1, NS5 and NS9,
GoldenSound of LNS15 (`third-party-measurements.md` §2, §3); the atlas measures filters and modulators only. (f) This is the cheapest gap to close with a digital capture.

## 2. Delta-sigma modulators

### 2.1 The list (manual 5.7.3, plus the later additions; complete against the 6.3.0 manual)
Manual wording [hqp-man-5.7.3 §4.4]: "DSD5 Rate adaptive fifth order one-bit delta-sigma modulator"; "DSD5v2 Revised
fifth order"; "DSD5EC … with extended compensation"; "ASDM5 Adaptive fifth order one-bit"; "ASDM5EC … with extended
compensation"; "ASDM5ECv2 Second generation of ASDM5EC with minor improvements"; "ASDM5ECv3 Third generation …";
"ASDM5EC-ul … Ultralight version"; "-light … Light version"; "-super … Super version"; "… 512+fs … Optimized for
512x and higher rates"; DSD7 / ASDM7 / ASDM7EC / v2 / v3 / -ul/-light/-super (512+fs) likewise at seventh order;
"AMSDM7 512+fs Special adaptive seventh order "pseudo-multi-bit" modulator optimized for rates above >= 20.48 MHz";
"AMSDM7EC 512+fs … with extended compensation"; "AHM5EC5L / AHM7EC5L Experimental fifth/seventh order five level hybrid
modulator with extended compensation. Optimized for rates >= 40.96 MHz. Note! Limited SNR compared to other
modulators, best suited for loudspeaker system and/or when digital volume control is not needed."

The 6.2.1 help lists 36 modulators and no longer has the 5L pair: AHM5EC4B/7EC4B ("Utilizes 1024x and higher output
rates for improved performance with most bit-perfect D/A conversions") and AHM5EC8B/7EC8B ("Bandwidth optimized to
provide enough flat noise floor bandwidth for practically all hires content") replace it, all "Optimized for rates ≥
40 MHz"; EC-fast is the "Transient and load optimized version" [hqp-help-6.2.1]. The 6.3.0 manual lists the same 36, none new, and gives the
rate limits exactly: 10.24 MHz for the 256+fs pair, 20.48 for AMSDM7, 40.96 for AHM [hqp-man-6.3.0 §4.5].

Guidance in the same section: "Fifth order modulators are more suitable for DACs that have simple analog
reconstruction filters. Seventh order modulators provide better technical performance, but also put more demands on
the DAC's analog reconstruction filter. Typically this means that fifth order modulators suit DACs that have one
switching element while seventh order modulators have potential for better performance on DACs that have
multi-element switching arrays. DSD* modulators are fixed configuration ones while ASDM* modulators are adaptive in
various ways based on source signal. For ESS Sabre based DACs, fifth order modulators are recommended. For most other
DACs, seventh order modulators are optimal" [hqp-man-5.7.3 §4.4; the same words in hqp-man-6.3.0 §4.5]. So "adaptive" in ASDM means the
signal, and "rate adaptive" in DSD5 means the output rate.

### 2.2 Generations (manual 6.3.0, first party) and dates (change log)

The "Generation" column runs from "1st" to "8th" [hqp-man-6.3.0 §4.5]; all 36 entries agree with Sautium's quotation of the 6.1.0 manual
[sautium-ec]. None of the manuals read from before version 6 has the column.

| Gen | Modulators [hqp-man-6.3.0 §4.5] | Release evidence [sig-changelog] |
| --- | --- | --- |
| Gen1 | DSD5 | DSD5 "now rate-adaptive" 3.2.0 (2013-12-17) |
| Gen2 | DSD5v2, DSD5v2 256+fs, DSD7, DSD7 256+fs | DSD7 "Redesigned" 2.10.0 (2013-03-19); "Two new delta-sigma modulators optimized for 256x and faster output rates" 3.2.0 (2013-12-17) |
| Gen3 | ASDM5, ASDM7, AMSDM7 512+fs | "New AdaptiveSDM(tm) modulator named "DSD5v3"" 3.5.0 (2014-11-03) (= ASDM5, our inference); "New adaptive seventh-order modulator" 3.7.0 (2015-04-02); "New modulator for DSD512+ rates" 3.14.0 (2016-10-03) (= AMSDM7, inference; Laako 2017-02: "new and different kind of beast, what I call "pseudo-multibit"" [laako-roon-2017-02-13]) |
| Gen4 | DSD5EC, ASDM5EC, ASDM7EC, AMSDM7EC 512+fs | "Three new very high accuracy modulator variants" 4.1.0 (2019-07-18), followed by "EC modulator optimizations" 4.1.1 (2019-09-02) (so the three = the EC trio, inference); AMSDM7EC 4.7.0 (2020-09-01) |
| Gen5 | ASDM5ECv2, ASDM7ECv2 | 4.14.0 Desktop (2021-11-04) |
| Gen6 | ASDM5ECv3, ASDM7ECv3 | not named in a post (5.0.0 "several new … modulators", 2023-05-05, is the candidate) |
| Gen7 | ASDM5EC/7EC -ul/-light/-fast/-super, each also 512+fs | -ul: "New ultralight EC modulators for low power hardware, such as Raspberry Pi 5" 5.4.0 (2024-01-24); "New breakthrough in modulator design, reworked EC-ul/light/super modulators for notably improved quality. New EC-fast modulators" 5.11.0 (2025-02-03) |
| Gen8 | AHM5EC4B, AHM7EC4B, AHM5EC8B, AHM7EC8B | "Two new experimental hybrid multi-level modulators for DSD1024+" 5.3.0 (2023-11-13) (the 5L pair); "8-bit AHM5EC8B/AHM7EC8B hybrid modulators designed for DSD1024+" 5.13.0 (2025-05-13); "New AHMxEC4B modulators to make most out of DSD1024+ output rates" 6.1.0 (2026-09-22) |

Signalyst's count: 36 modulators in HQPlayer 6 Desktop, "up to 98.304 MHz 1-bit SDM" (DSD2048 at 48k) [sig-desktop-page].
The term "AdaptiveSDM(tm)" (2014) is the only trademark-style claim on the modulators in the change log.

## 3. What the atlas measured (digital output, engine 6.2.3, idle and tones)

All figures from [sautium-atlas] (b), extracted by `scripts/atlas_extract.py`. "Idle" = in-band (20 Hz–20 kHz) noise
of the bit stream while digital silence plays, in dB re a full-scale PCM sine; at DSD256 from 44.1k unless stated.
HQPlayer writes 0 dBFS PCM at 50 % modulation, i.e. −6 dB re the stream's full height [sautium-noise-shaping].

| Modulator | Gen | Idle dB | A-wtd | −60 dBFS tone THD+N | Highest stable tone | 0 dBFS two-tone noise | NTF crosses −120 dB/Hz (kHz) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| DSD5 | 1 | −156.9 | −159.2 | −89.9 | −1 | −152.4 | 153 |
| DSD5v2 | 2 | −136.6 | −141.1 | −71.9 | −1 | −131.9 | 158 |
| DSD5v2 256+fs | 2 | −183.3 | −188.2 | −119.0 | −1 | −179.3 | 144 |
| DSD7 | 2 | −154.1 | −158.3 | −92.1 | −1 | unstable (both channels) | 151 |
| DSD7 256+fs | 2 | −189.4 | −197.5 | ≤ −126.0 | −1 | ≤ −184.9 | 155 |
| ASDM5 | 3 | −156.9 | −159.2 | −90.9 | −1 | −152.4 | 153 |
| ASDM7 | 3 | −166.7 | −170.0 | −104.1 | −1 | −163.8 | 147 |
| AMSDM7 512+fs | 3 | −163.3 | −167.0 | −101.0 | −1 | −160.2 | 73 |
| DSD5EC | 4 | −153.9 | −156.3 | −90.8 | −1 | −149.4 | 148 |
| ASDM5EC | 4 | −153.1 | −155.5 | −90.4 | −1 | −108.0 | 146 |
| ASDM7EC | 4 | −163.7 | −167.1 | −101.9 | −1 | −114.7 | 143 |
| AMSDM7EC 512+fs | 4 | −160.2 | −163.6 | −98.1 | −1 | −98.0 | 71 |
| ASDM5ECv2 / v3 | 5 / 6 | −153.4 / −153.3 | −155.7 | −90.5 | −1 | −112.7 / −109.8 | 144 / 143 |
| ASDM7ECv2 / v3 | 5 / 6 | −163.7 | −167.1 / −167.0 | −102.0 / −101.9 | −1 | −114.0 / −109.7 | 143 / 142 |
| ASDM5EC-ul/light/fast/super | 7 | −135.2 (DSD128 −118.9; DSD512 −139.4) | −137.9 | — | −1 | — | — |
| ASDM7EC-ul/light/fast/super | 7 | −156.0 (DSD128 −149.2; DSD512 −161.1) | −159.2 | — | −1 | — | — |
| ASDM5EC-… 512+fs | 7 | −157.5 (DSD512 −173.3) | −163.9 | — | — | — | — |
| ASDM7EC-… 512+fs | 7 | −191.1 (DSD512 −222.7) | −199.1 | — | −1 | ≤ −188.5 | — |
| AHM*EC4B / 8B | 8 | refused at every rate the atlas tried (≤ DSD512) | | | | | |

Facts the atlas states in words [sautium-ec; sautium-atlas]:
- Gen7's four members of one order and tuning "give the same figures within the measurement's precision" (largest
  spread 0.07 dB in idle noise).
- Pairs: ASDM5 vs ASDM7 "more noise in band with the fifth"; DSD7 vs ASDM7 "less noise in band with the adaptive one,
  and a two-tone that stays stable to 0 dBFS at more rates"; DSD7 vs DSD7 256+fs "far less noise in band and a
  two-tone that stays stable to 0 dBFS"; ASDM7 vs ASDM7EC "more noise in band with EC, and slower"; ASDM7ECv3 vs
  ASDM7EC-light "more noise in band with Gen7"; ASDM7EC-light vs its 512+fs "far less noise in band from DSD256 up";
  ASDM7EC-light 512+fs vs AMSDM7EC 512+fs "far more noise in band with the pseudo-multi-bit".
- AMSDM's captured streams have one bit per sample ("pseudo-multi-bit, as the manual calls it").
- Every SDM run starts from a fresh random state: "two plays of the same signal at DSD512 · from 44.1k shared no
  stretch of bits".
- The atlas measures "before any DAC" and quotes Laako: "But when you combine modulator with a real world D/A
  conversion hardware, the situation can change, depending on design of the DAC" [laako-roon-2025-12-01].

Reading the table (e, f):
- **In-band idle noise does not order the generations.** EC raised in-band idle noise by 3–4 dB against the non-EC
  modulator of the same order and gen (ASDM7 −166.7 vs ASDM7EC −163.7), and Gen7 raised it again by 7.7 dB at DSD256
  (ASDM7EC −163.7 → Gen7 −156.0). The designer calls Gen7 "a new breakthrough … notably improved quality" (5.11.0 note).
  The 0 dBFS two-tone noise is also higher with EC (−108…−115 against −152…−164). Laako: "the situation can change, depending on
  design of the DAC". **Open:** what "extended compensation" compensates for. The maker has not published it (see section 4).
  A DAC-output measurement of EC against non-EC on the same DAC would show whether it helps there.
- **"256+fs" and "512+fs" tunings trade bandwidth for in-band noise**: the 512+fs Gen7 7th-order at DSD512 reaches
  −222.7 dB idle (a level far below any analog circuit), while Laako explains the trade: "It uses different noise
  shaping curve to provide more headroom in 100 kHz band by trading some music bandwidth (from 200 kHz at DSD512 to
  100 kHz), it can afford this since the bandwidth doubles at every doubling of sampling rate" [laako-roon-2025-07-20].
- **All one-bit modulators are stable to −1 dBFS on tones** (re PCM full scale = 50 % modulation); DSD7 at 0 dBFS
  two-tone is not.
- **Fifth order is 10 dB noisier in band than seventh at DSD256** in Gen3 to Gen6, and 17 to 21 dB in Gen2 and Gen7; Signalyst still recommends
  fifth order for ESS chips and single-element DACs (section 2.1).

## 4. What the designer says about the modulators

All (c) [laako-*]; dates link to `sources.md`.
- EC load: "ASDM7EC is about 3x heavier than ASDM7" [laako-roon-2021-02-24c]; "Changing it to ASDM7EC is different
  thing, because it increases the modulator's CPU load by roughly 3x" [laako-roon-2021-02-16].
- GPU: "GPU can offload filters and convolution, but not modulators" [laako-roon-2022-08-05].
- Gen7: "From objective perspective all the -ul/-light/-fast/-super are very good. Each has a slightly different sonic
  character though" [laako-roon-2026-01-13]; EC-fast is "best of all worlds" [laako-roon-2025-02-05]; "I'm using mostly
  ASDM7EC-fast these days. It works fine also at DSD512" [laako-roon-2025-07-20].
- DAC dependence: "I've got better results with ASDM5EC-fast on some ES9038 based DACs, while on ES9039 based DACs,
  ASD…" (excerpt cut) [laako-roon-2025-12-01]; "AMSDM7(EC) is more demanding for the DAC's analog stages"
  [laako-roon-2023-02-15].
- AMSDM: "It is new and different kind of beast, what I call "pseudo-multibit"" [laako-roon-2017-02-13].
- AHM: "AHMxEC8B modulators require minimum DSD1024 output rate" [laako-roon-2026-01-17]; "For DSD1024 I recommend for
  example the new AHM7EC8B modulator" [laako-roon-2025-07-20]; AHM tuning in 5.11 "is some adjustments on the math"
  [laako-roon-2025-02-05].
- 512+fs at lower rates: "Recommended is DSD512 output or higher, but it is allowed for DSD256 (although not
  recommended). It is not allowed for lower output rates though" [laako-roon-2026-06-10].
- SDM quality split: "With any SDM, output quality essentially depends pretty much 50/50 on the modulator and the D/A
  conversion (analog reconstruction filter)"; DSD256 gives "over 24 PCM-bit worth of dynamic range for 100 kHz
  bandwidth. For DSD512 this is 200 kHz and for DSD1024 this is 400 kHz" [laako-roon-2021-09-08].
- Why SDM: "there are no commercial native PCM audio ADC's on the market. And only very few native PCM DAC's (R2R's).
  Converting to PCM introduces number of problems that are hard to overcome. PCM is mostly historical remnant from the
  days when available DSP proc[essing was limited]" [laako-roon-2023-04-13]; on R2R DACs, he uses the DSD side: "I
  don't use the R2R part, just the (separate) DSD converter section. I also run my T+A DACs through their separate
  bit-perfect DSD D/A section" [laako-roon-2023-02-05b].
- Direct-DSD chip advice: "avoid ESS chips and go with a chip that supports Direct DSD. Like TI/BB (always), ROHM
  (always), AKM (needs to be configured) or CL (needs to be configured, and max DSD128)" [laako-roon-2026-06-22].
- What EC is: **no public definition found** beyond the manual's "extended compensation". The name's origin, at the EC
  beta (2019-07-09), asked whether EC meant "Error Correction? Extended compensation?": "Extended Compensation, didn't
  want to start writing a book in the modulator name, so needed to come up with something short..."; ASDM7EC then ran
  RedBook→DSD256 on an i7-8086K but not DSD512 [laako-as-2019-07-09]. The atlas asked; Laako's
  reply by letter (2026-11-18) is quoted only as "Harmonic construct is sort of as you describe" [sautium-atlas quotes]
  without the question. What is compensated is not published. Recorded in [still to read](../still-to-read.md).

## 5. SDM integrators, SDM→SDM conversion, DirectSDM

Integrators "for different SDM → SDM remodulation schemes … mostly frequency and phase response at highest
frequencies. Stated frequencies apply for DSD64 source rate" [hqp-man-5.7.3 §4.4]:
IIR (50 kHz audio bandwidth re DSD64), IIR2 ("designed to minimize residual noise", 25 kHz), IIR3 ("High order", 30 kHz),
FIR ("Weighted FIR"), FIR2 (50 kHz), FIR-bl ("band-limiting. 24 kHz … complete cut by 45 kHz"), FIR-bw ("brickwall …
21.5 kHz … complete cut by 30 kHz"), CIC ("Cascade comb"). 2016 had IIR and FIR only [hqp-man-3.14]. Dates: CIC
optimisations 3.24.0 (2018); "two new SDM integrators" 4.9.0 (2021-01-23); "New SDM integrator" 4.18.0 (2022-04-15);
"Two new band-limiting SDM integrators" 4.19.0 (2022-05-08) [sig-changelog]. (e) "Integrator" here is the first stage
that turns a 1-bit input back into a multi-bit signal before re-modulation: a decimation-free lowpass at the DSD rate.

SDM conversion ("frequency aperture that is assumed to contain useful signal"): wide, narrow, XFi ("Extreme fidelity
medium bandwidth", default) [hqp-man-5.7.3]; XFi added 4.17.1 (2022-02-24); the first "SDM rate converter" 3.8.0
(2015-07-26) [sig-changelog].

DirectSDM: "disables all processing when source is DSD content and output format is SDM … Enabling DirectSDM will
disable volume control and set PCM volume to fixed −3 dBFS value" [hqp-man-5.7.3; the same in hqp-man-6.3.0 §4.5], but −3.5 dB in the 6.2.1 help
[hqp-help-6.2.1]: two first-party texts that disagree; introduced 2.8.0beta2 (2012-02-07)
together with "Non-decimating (performed at original rate) digital volume control for DSDIFF/DSF" [sig-changelog].
Speaker distance processing works in DirectSDM since 3.13.0 (2016) [sig-changelog].

## 6. DSD→PCM

Conversion [hqp-man-5.7.3 §4.3]: traditional ("recursive … slow roll-off filters"), single-steep, single-short,
sinc-S ("Number of taps is 65536"), sinc-M ("million-tap"), poly-lp, poly-mp, poly-short-lp ("Recommended"),
poly-short-mp, poly-xtr, poly-xtr-short, poly-ext2, poly-gauss-long ("Optimal time-frequency response"), none.
Noise filters: standard, low, high-order, sac ("Sliding average converter"), wec ("Weighted element converter"), wec2
("Optimized to closely match DSD/SACD specification. Non-ringing linear-phase. Recommended"), slow-lp, slow-mp, medium,
medium-high, fast-lp, fast-mp, brickwall ("Cut-off at 25 kHz for DSD64, 50 kHz for DSD128, 100 kHz for DSD256,
200 kHz for DSD512 and 400 kHz for DSD1024"). "6 dB gain" removes the usual DSD headroom [hqp-man-5.7.3]. Dates: "steep"
conversion and "secondary" noise filter 2.6.1 (2011); poly-* converters recommended 2.9.0 (2012); two new noise filters
3.1.0 (2013); new DSD→PCM converters Embedded 4.6.0 (2018); one new noise filter 4.9.0 (2021); three new 4.18.0 (2022)
[sig-changelog]. The 6.2.1 help lists 13 conversion types plus none and 13 noise filters (the product page says "14 / 12 options"
[sig-desktop-page]); output is "1/16th of the
original SDM rate"; `sac` is now described as "simulating behavior of the Signalyst DSC-1 DAC" [hqp-help-6.2.1]. DSD decimation theory:
`../12-decimation-adc-src-quality-mqa/`.

## 7. Level

- **Volume and soft limiter.** "Completely reworked volume control and soft limiter" in 2.6.0 (2011-04-20); a counter
  "to show when limiter is hit on clipped/too hot material. In order to avoid hitting the limiter, use low enough volume
  setting (usually −3 dB is enough)" in 2.6.1 [sig-changelog]. Laako 2026: "HQPlayer doesn't internally clip with any
  level, but the output has a soft-knee limiter to ensure output from HQPlayer doesn't exceed 0 dB and that the limit
  curve is smooth" [laako-roon-2026-06-22b]. The atlas measured the limiter acting: −3.01 dB "HQPlayer's limiter on the
  intersample tone" and on an impulse test, 0.00 dB on its IMD pair [sautium-atlas, sinc-S page]. The test tone's true peak is
  +3.01 dB over its samples, so 3.01 dB of limiting means the atlas ran at 0 dBFS; at −3 dBFS the limiter would have
  had almost nothing to do. The −3 dB figure stands as advice: "it is not recommended to set volume higher than
  -3 dBFS" and the "optimal ISO fixed volume" option [hqp-help-6.2.1]. Volume range min=max=0 bypasses volume entirely
  [hqp-man-5.7.3 §4.2].
- **PCM gain compensation** (4.14.0, 2021): per-DAC offset for the PCM/DSD level mismatch: AK4490 −3.5, AK4499 −4.1,
  Cirrus −3, ESS 0, Holo −6, Denafrips −3.2, Merging Hapi −0.6 dB [hqp-man-5.7.3 §4.2]; added since: AK4493 −1 to −3.5
  and AK4499EX −3 "depending on settings" [hqp-help-6.2.1], ROHM BD34352 −5.25 [hqp-man-6.3.0 §4.2].
- **Fixed volume and modulation depth** [hqp-man-6.3.0]: the fixed-volume box gives "roughly -3 dB" when checked and "roughly -6 dB" when grayed, the latter for
  "heavily clipped content" (§4.2); "Maximum modulation depth is monitored and when necessary limited to 50% to retain best possible output
  fidelity" (§2.14).
- **DAC bits**: needed "When DAC is connected to a unidirectional interface like S/PDIF, AES/EBU or I2S"; 20 for Holo
  and Denafrips R2R [hqp-man-5.7.3], in 6.3.0 19 for Denafrips and 18 for LAiV (section 1); introduced 2.6.0 (2011) [sig-changelog]. "If you use HQPlayer to produce SDM
  output, DAC Bits setting doesn't apply at all" [laako-roon-2021-07-20].
- Level theory: `../11-level-headroom-eq-convolution/` and the [engineering notes](../../engineering/README.md) Part C.

## 8. Rates

- **Adaptive output rate**: "grayed selects default or lower rate based on filter and DAC capabilities, while checked
  selects rate that is multiple of the same base sampling rate as the source" [hqp-man-5.7.3 §4.2].
- **Auto rate family / 48k DSD**: in Embedded 4.10.0 (2019-05-24): "If you use "Auto rate family", note the new "48k
  DSD" configuration" [sig-changelog]. Laako: "set "Sample rate" to "Auto" when using "Auto rate family""
  [laako-roon-2020-02-21]. (Desktop's equivalent is the checked "Adaptive rate".)
- **1x/Nx** filters: 4.0.0 (2019) (see the filter catalogue).
- Output range: PCM 32 kHz–1.536 MHz, 8 to 32 bits; SDM to 98.304 MHz (DSD2048 at 48k) [sig-desktop-page].

## 9. Convolution engine, matrix, plugins, speaker setup

- Convolution since 1.1.0 (2009-01-06) [sig-changelog]; "overlap-add consumes less CPU power and is recommended …
  "overlap-save" which consumes more"; mono WAV impulse responses; "Expand HF" extends a lower-rate IR's response;
  "use extended frequency response convolution filters with 352.8 kHz sampling rate" [hqp-man-5.7.3 §6]. HF expansion
  2.8.4 (2012); new HF-expansion and IR-gain algorithms 3.3.0 (2014) [sig-changelog].
- Matrix (3.8.0, 2015-07-26, 32 channels; now 128 pipelines): routing, gains (linear gains may be negative for M/S),
  convolution per pipeline, REW parametric-EQ text, AutoEq files, Bauer cross-feed, adaptive loudness, DAC correction
  as post-process; "IIR to FIR" converts parametric EQ to minimum-phase or linear-phase FIR, with the warning
  "Conversion to linear phase will introduce some amount of unnatural pre-ringing in the audio band" [hqp-man-5.7.3 §7;
  sig-changelog]. 6.3.0 adds a maximum pre-ringing time for IIR→FIR [sig-changelog].
- Plugins: `delay` (samples/time/distance, sound speed default 343.956 m/s), `iir` (lp, lp1, hp, hp1, bp, ap, notch,
  peak, lshelf, hshelf, raw biquad), `riaa` (with optional 20 Hz subsonic pole; "use input sampling rate of 192 kHz or
  higher") [hqp-man-5.7.3 §7.1–7.4].
- Speaker setup (2.0.0 beta 3, 2009): per-channel distance in cm and level; "Multichannel delay processing is done in
  target sampling rate" [hqp-man-5.7.3 §5; sig-changelog].

## 10. GPU (CUDA) offload and CPU use

CUDA offload since 3.12.0 (2015-12-24) ("offloading part of the processing to a GPU using NVIDIA CUDA"); closed-form
mega filters "work great on GPUs too" (3.23.0); CUDA dropped on macOS in 4.7.0 (2020); experimental multi-GPU 5.7.3
(2024); CUDA 13.5 in 6.3.0 [sig-changelog]. Requirements: "Compute Capability level 5.2, 2 GB of graphics RAM" (4 GB in 6.3.0 [hqp-man-6.3.0 §4.7]);
grayed checkbox offloads "only convolution algorithms" [hqp-man-5.7.3 §4.6]. Modulators run on the CPU only
[laako-roon-2022-08-05]. Memory: sinc-L at DSD256 needs "more than 8 GB" of GPU RAM ("RTX2080Ti (11 GB) can do it with
8.4 GB memory usage and 13% GPU load") [laako-roon-2020-05-21]; "those huge filters such as sinc-L or sinc-M which can
eat several gigabytes" of system RAM [laako-roon-2023-03-22]. Signalyst's marketing: "Nvidia GPUs offer from 2500 to
24000 additional DSP cores" [sig-desktop-page]. Atlas processing speed (CUDA off, its host): sinc-S 52–73× real time
at 44.1k→705.6k [sautium-atlas]. CPU recommendation 2021: "i9-10900K" for multichannel [laako-roon-2021-02-24d].

## 11. DAC corrections, source analysis, cleanup, declipping

- **DAC corrections** (5.6.0 Embedded / 5.7.0 Desktop, 2024-04-26: "DAC specific output signal corrections"): profiles
  per DAC model and output rate: Holo Cyan 2, Spring/Spring 2/Spring 3/May, Marantz SA-12SE, T+A DAC 200, TEAC
  UD-701N, Topping D900, Audalytic DR70, Denafrips Ares II, Gustard A26, iBasso DC-Elite, iFi GR2/NEO/xDSD Gryphon,
  LAIV Harmony µDAC, Marantz HD-DAC1, RME ADI-2 DAC/Pro, SMSL D-6/D200, TEAC UD-503/501, Accuphase DAC-60, Ferrum Wandla
  [sig-dac-corr]. What is corrected: "(some of) the errors caused by the mixed domain D/A section, and the
  following analog stages. It is based on vast amounts of measurements performed on actual DAC hardware output signal"
  [laako-roon-2026-11-09]; it adds "roughly 30%" load [laako-roon-2026-12-03].
  The 6.3.0 manual says the corrections "are specific to a DAC model and output rate" (§7) and that ASIO's lack of "full direct DAC communication" "limits DAC
  correction functionality"; on Windows it recommends WASAPI (§4) [hqp-man-6.3.0].
- **Apodizing analysis**: 4.11.0 (2021) detector; 5.5.0 (2024) "Detection for apodizing errors in upsampled content";
  5.8.0 (2024) library analysis "for true peak and RMS levels, loudness, and need for an apodizing filter"
  [sig-changelog]. Laako: "that analysis is run on source content to indicate need for apodizing filter … If it stays
  at 0, you don't necessarily need to use apodizing filter, but there's no harm at all still using such"
  [laako-roon-2021-06-07]. The detection method is not public.
  The 6.3.0 manual says what it counts, "detected errors that originate from the recording ADC or mastering tools", and what it is for: "This detection
  is not absolute, but can be used as guidance"; above 10 in one track an apodizing filter is advised. The user picks the filter [hqp-man-6.3.0 §2.6, §4.6].
- **Cleanup filters** (list and wording: `hqplayer-desktop-manual-6.3.0.md` §2): 20 kHz (2022), extended set (6.0.0), 18k and minimum-phase options (6.3.0),
  and a switch to skip them for DSD sources when the output is SDM [hqp-man-6.3.0 §4.5], "Special ADC error and
  distortion correction filters", "Clipped/limited peak recovery (declipping/delimiting)", 10 cleanup options in all
  [sig-changelog; sig-desktop-page].

## 12. Network Audio Adapter (NAA)

"Processing is performed by the player application and the processed data is then asynchronously streamed over network
to a very lightweight network audio adapter … Asynchronous FIFO provides maximum isolation" [sig-naa-page]. Network
Audio Daemon 2.0.0 (2013-05-31) "New improved protocol with special optimizations for streaming DSD content"; NAAv3
(3.6.0, 2015), v4 (2020, with inputs), v5 (5.5.0, 2024-02), "Updated NAA protocol support" (6.3.0) [sig-changelog].
Built into products by aqua, Eversolo, exaSound, Gustard, Holo Audio (Red), iFi, innuos, Matrix, Nuprime, Rockna, Silent
Angel, Sonore, SOtM, StackAudio, T+A, totaldac and others [sig-naa-page]. Protocol details: not public.

## 13. Products, platforms, licensing, prices

- Products: Desktop (player + Client, 2019 client-server split), Embedded (`hqplayerd`, Linux/Windows/macOS since 6.0,
  web UI on port 8088, HQPlayer OS images incl. Raspberry Pi 4/5), Pro ("only available for studio and production use
  … not available for consumers": converter/recorder, 61 filters, 30 modulators, 10 dither options), Engine SDK (2011),
  and an SDK with the control-API source [sig-pro-page; sig-embedded-page; sig-downloads; sig-changelog].
- History: HQPlayer 1.1.0 by 2009-01-06; "After 28 years of development … HQPlayer version 6" (2026-05-25), i.e.
  development counted from 1998 (the year libDSP's copyright begins, see `laako-libdsp.md`) [sig-changelog].
  HQPlayer 5 then entered "maintenance mode that lasts for two years" [sig-changelog].
- Licence: EULA under "Finnish copyright laws"; one computer at a time; "reverse engineer, disassemble, decompile …"
  prohibited "except solely for the purpose of using modified versions of the Qt library or other LGPL libraries";
  licence personal, not transferable [hqp-man-5.7.3 §11.1]. Trial: "operates in trial mode for 30 minutes at a time
  without a license key" [sig-downloads]. Licence keyed to hardware fingerprint, USB dongle alternative since 4.20.0 Pro
  / 4.31.0 Embedded (2022) [sig-changelog]. Prices (store, read 2026-12-21): HQPlayer 6 Desktop 319,00 €, HQPlayer 6 Embedded 319,00 €, optional USB hardware key
  150,00 € [sig-store]; a Roon user reports £300 for a v4 Desktop licence in 2021 (d). Pro is not in the store list.
- Component licences: Qt (LGPL) and others listed in manual §11 (not reproduced).

## 14. Observations (f)

1. By the manual's names the modulators differ in order (5 or 7), fixed or adaptive, EC or not, rate tuning, and number of
   levels (section 2). The maker has not published the loop filter, the adaptation or EC.
2. The one quantitative third-party study (the atlas, section 3) finds more in-band idle noise with EC and with Gen7; the
   release notes call each step an improvement (section 2.2). A DAC-output measurement could settle whether it is one there.
3. The change log names no change to the PCM side (dither, NS1–LNS15) since 2020, and third parties have published only a few plots of it (section 1).
