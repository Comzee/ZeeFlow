# HQPlayer's resampling filters: the complete public catalogue

**Summary.** HQPlayer 6 offers about 70 PCM resampling filters: the 6.2.1 help page lists 69 by name besides "none"
[hqp-help-6.2.1], the Desktop 6.3.0 manual the same 69 plus closed-form-16M, with nothing new [hqp-man-6.3.0], Signalyst's product page counts 51 linear-phase, 4 intermediate-phase, 12 minimum-phase, 4 "impulse
optimal" and 3 closed-form, which adds to 74 [sig-desktop-page]. This file lists every one
that the public record names, with the manual's words, its stated length, its phase, its apodizing flag, the version
that introduced it, and the third-party measurement of its corner, stopband and ringing [sautium-atlas]. Read it to pick
a filter to compare against, or to see which HQPlayer family a design of ours corresponds to. The families are few:
plain FIR/IIR, polyphase sinc filters (poly-sinc, ext2, xtr, gauss), half-bands, polynomial and
"minimum ringing", closed-form, the very long sinc-S/M/Mx/MG/MGa (apodizing) and sinc-L* (non-apodizing) groups, and
since 2026 the "adaptive clean" filters.

Contents
1. Where the facts come from, and how far to trust each
2. Vocabulary: 1x/Nx, ratio classes, "Apod", "apodizing", ratings
3. The master table (every filter, one row)
4. Family by family: what the manual, the measurements and the author say
5. Version history of the filters
6. What is not public
7. Observations (our own reading)

---

## 1. Where the facts come from, and how far to trust each

| Source | Kind | What it gives | Key |
| --- | --- | --- | --- |
| HQPlayer Desktop User Manual 5.7.3 (2024), §4.5 table | (c) vendor | description, "Special focus", "Genre", ratio, "Apod" X, stated tap counts | [hqp-man-5.7.3] |
| HQPlayer Desktop User Manual 3.14.0 (2016) | (c) vendor | the 2016 filter set and wording | [hqp-man-3.14] |
| HQPlayer Embedded 6.2.1 configuration help page (2026) | (c) vendor, **first party, read in full** | the whole filter table: 1–5 quality, focus, genre, ratio, Apodizing Y/½/N, "variant of" lineage | [hqp-help-6.2.1] |
| HQPlayer Desktop User Manual 6.3.0 (2026-12-02) | (c) vendor, **first party, read in full** | the same columns, one minor release later; every entry in short is in `hqplayer-desktop-manual-6.3.0.md` §5 | [hqp-man-6.3.0] |
| HQPlayer Desktop User Manual 6.1.0 (2026) | (c) vendor, secondary: quoted by Sautium only | the same columns; superseded by the two rows above | [hqp-man-6.1-via-sautium] |
| HQPlayer Desktop manuals 3.7.1, 4.9.0, 5.16.2; Embedded 5.1.1 and 5.12.1 help pages; Debian change logs | (c) vendor | which filters existed in which version | [hqp-man-old; hqp-deb-changelogs] |
| Signalyst release posts 2009–2026 (543 posts, WordPress API) | (c) vendor | when each filter appeared | [sig-changelog] |
| Signalyst product page (HQPlayer 6 Desktop) | (c) vendor | filter/modulator counts | [sig-desktop-page] |
| Sautium "HQPlayer atlas", engines 6.2.3 and 6.3.3, published 2026-11-19 | (b) measured, third party, CC BY 4.0 | −0.1/−3 dB points, transition, stopband, ringing lengths, HQPlayer's internal design name from its log | [sautium-atlas] |
| Jussi Laako's forum posts (Roon Community, Audiophile Style) | (c) designer's statements | lineage, intent, numbers | [laako-*] (see `laako-in-his-own-words.md`) |

The atlas measured each filter by playing test signals through HQPlayer's real engine and capturing the output
[sautium-method]. Its numbers are measured facts about the shipped engine at 44.1k→705.6k (1x) and 96k→768k (Nx).
Where a reading is at the measurement's noise floor it is printed as a bound (≥, ≤). Its "HQPlayer's label" column is
the design name HQPlayer writes to its own log, which includes the word "apodizing" for some designs; that is a
different thing from the manual's "Apod" column (section 2).

## 2. Vocabulary

- **1x / Nx.** Since HQPlayer 4.0.0 (2019-04-26) one filter is chosen for "1x" sources (below 50 kHz: 44.1k, 48k) and
  another for "Nx" sources (88.2k and up) [sig-changelog 2019-04-26; hqp-man-5.7.3 §4.5]. Laako: "Nx filter is then
  used for source rates above 50 kHz" [laako-roon-2026-07-19].
- **Ratio class** (the manual's "Ratio" column): *Integer* (integer ratios only, so no 44.1k↔48k family change),
  *Any* (any ratio including fractional and downsampling), *2x* (powers of two), *Integer up* / *2x up* / *Any up*
  (upsampling only). Laako: such a filter "can be used only for integer ratio upsampling. Hence no conversion between
  rate families and no downsampling" [laako-roon-2026-07-19].
- **"Apod" (manual column).** An X in 5.7.3; Y / ½ / N since [hqp-man-5.7.3; hqp-help-6.2.1; hqp-man-6.3.0]. It marks
  filters that cut off before the source's Nyquist enough to remove what the recording's own decimation filter left at
  the band edge (Craven's "apodizing", JAES 2004; theory in `../04-phase-time-domain-apodizing/`). The manual's
  rule: "Apodizing filter should be used at least when "Apod" counter increments to higher than 10 during any single
  track" [hqp-man-5.7.3 §4.5]. The counter is the "apodization detector" added in 4.11.0 (2021-05-10) [sig-changelog].
- **"HQPlayer's label" apodizing (log name).** Only the *-xla, *-hires and sinc-MGa designs carry "apodizing" in
  their internal name [sautium-atlas]. sinc-S, sinc-M and sinc-Mx have Apod = Y in the manual and are called apodizing
  by Laako ("sinc-S and sinc-M(x) are apodizing" [laako-roon-2026-10-19]) but their log names do not say so.
  (f) My reading: the log word marks filters *designed* as apodizing variants of a pair; the manual's flag is the
  author's judgement of use. It follows neither corner nor attenuation strictly. FIR is Y at
  41 dB down at Nyquist, poly-sinc-ext ½ at 47 dB; ext2-xl, gauss-xl and sinc-MG (−3 dB near 21.78 kHz) are N at 149 dB or
  more, xtr-lp at nearly the same corner is ½ at 34 dB. Read the measured columns, not the flag.
- **Quality 1/5…5/5**: "Quality ratings are not absolute, but a relative guidance regarding technical quality of
  filter's output vs other filters in the table" [hqp-help-6.2.1]. **Focus** ("space", "timbre", "transients") and **Genre** are the author's listening
  suggestions; the atlas prints them and never applies them.
- **"-2s"**: "Two stage oversampling. First stage rate conversion is performed by at least by factor of 8 using the
  selected algorithm. And further converted to the final rate using algorithm optimized for conversion of content that
  has already been processed to at least 8x rate. This lowers the overall CPU load, while preserving the same
  conversion quality" [hqp-man-5.7.3 §4.5]. Redesigned in 3.4.0 (2014-09-04) "now offering equivalent technical
  performance" [sig-changelog].
- **"For SDM outputs, processing is two stages with 16x intermediate rate"**: stated for ext2, gauss, sinc-short/
  medium/long [hqp-man-5.7.3]. Made two-stage for sinc-short/medium/long in 5.2.0 (2023-09-30) [sig-changelog].

## 3. The master table

Columns: **Intro** = first release that names it (change log; "≤v" = present in that manual, earlier date unknown).
**Taps** = the manual's stated count ("×R" = times the conversion ratio).
"by … (forum)" = earliest dated mention found in the author's own posts. **Ph** = phase (L linear, M minimum, I
intermediate). **Ap 5.7/6.x** = manual flag. **Rt** = 6.x rating (flag and rating are equal in the 6.2.1 help and the 6.3.0 manual for every filter). Measured columns are the atlas at 44.1k→705.6k:
**−3 dB** (kHz), **@Nyq** = attenuation at 22.05 kHz (dB), **Stop** = stopband minimum (dB; "≥" = at the measuring
floor), **Ring** = pre/post ringing above −100 dB (ms; one figure = symmetric ±). All measured values from
[sautium-atlas], extracted by `scripts/atlas_extract.py` (computed here: parse only).

| Filter | Intro | Taps (manual) | Ph | Ap 5.7/6.x | Rt | −3 dB | @Nyq | Stop | Ring ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| none | — | — | — | — | — | — | — | — | — |
| IIR | ≤3.14; redesigned 5.2.0 | — | M | X / Y | 2 | 20.282 | 120.2 | 120.1 | 0 / 8.4 |
| IIR2 | 5.2.0 (2023-09) | — | M | X / Y | 4 | 20.472 | 120.6 | 119.5 | 0 / 4.9 |
| FIR | ≤3.14 (1.1.0, 2009?) | — | L | X / Y | 3 | 20.779 | 41.2 | 41.2 | ±1.1 |
| asymFIR | ≤3.14 | — | I | X / Y | 3 | 20.779 | 41.2 | 41.2 | 1.0 / 1.3 |
| minphaseFIR | ≤3.14 (1.1.1, 2009?) | — | M | X / Y | 3 | 20.779 | 41.3 | 41.3 | 0 / 2.1 |
| FFT | ≤3.14 | "length 512" per 2x stage (setting) | L | X / Y | 4 | 20.567 | 43.4 | 43.4 | ±1.0 |
| poly-sinc-lp | 2.x (2012) | — | L | X / ½ | 4 | 20.717 | 29.9 | 29.9 | ±0.9 |
| poly-sinc-mp | ≤3.7.1 | — | M | X / ½ | 4 | 20.717 | 29.9 | 29.9 | 0 / 1.8 |
| poly-sinc-short-lp ("shrt") | ≤3.7.1 | — | L | X / ½ | 3 | 20.004 | 26.6 | 26.6 | ±0.6 |
| poly-sinc-short-mp | ≤3.7.1 | — | M | X / ½ | 3 | 20.004 | 26.6 | 26.6 | 0 / 1.0 |
| poly-sinc-long-lp | 4.3 Pro / 4.2 Desktop (2019) | — | L | X / Y | 4 | 20.338 | ≥174.8 | ≥166.9 | ±1.6 |
| poly-sinc-long-ip | 4.12 Embedded (2019-10) | — | I | X / Y | 4 | 20.338 | ≥167.7 | ≥165.6 | 1.3 / 2.0 |
| poly-sinc-long-mp | 2019 | — | M | X / Y | 4 | 20.338 | ≥171.5 | ≥167.8 | 0 / 3.1 |
| poly-sinc-hb | 2.8.4 (2012-10) | — | L | — / N | 4 | 21.908 | 6.0 | 6.0 | ±2.0 |
| poly-sinc-hb-xs / -s / -m / -l | 5.2.0 (2023-09); two-stage 5.14.0 (2025-07) | — | L | — / N | 2/3/3/4 | 21.322 / 21.598 / 21.804 / 21.909 | 6.0 | 6.0 | ±0.4 / 0.6 / 1.1 / 2.0 |
| poly-sinc-ext | ≤3.14 | "roughly equal length to poly-sinc" | L | X / ½ | 3 | 20.794 | 47.2 | 47.2 | ±1.2 |
| poly-sinc-ext2 | 3.24.0 (2018-09-11) | — | L | X / Y | 5 | 20.898 | ≥169.4 | ≥165.4 | ±3.5 |
| poly-sinc-ext2-short | 5.15.0 (2025-09-11) | — | L | — / ½ | 4 | 20.564 | 21.2 | 21.2 | ±1.0 |
| poly-sinc-ext2-medium | 5.15.0 (2025-09-11) | — | L | — / Y | 4 | 20.283 | ≥170.7 | ≥165.5 | ±2.0 |
| poly-sinc-ext2-long | 5.15.0 (2025-09-11) | — | L | — / Y | 5 | 20.385 | ≥169.5 | ≥165.5 | ±3.5 |
| poly-sinc-ext2-xl | 5.15.0 (2025-09-11) | — | L | — / N | 5 | 21.778 | ≥154.8 | ≥164.7 | ±22.4 |
| poly-sinc-ext2-xla (= ext3) | ext3: 4.11.0 (2021-05-10); replaced 5.15.0 (2025-09) | "8 times longer version of poly-sinc-ext2" (ext3) | L | X / Y | 5 | 20.497 | ≥162.3 | ≥165.4 | ±22.7 |
| poly-sinc-ext2-hires-lp/-ip/-mp | 5.15.1 (2025-09-16) | — | L/I/M | — / Y | 5 | 18.350 | ≥171–172 | ≥165.8–166.6 | ±1.8; 1.5/2.2; 0/3.6 |
| poly-sinc-mqa/mp3-lp | 3.13.0 (2016-02) as poly-sinc-mqa | — | L | X / Y | 4 | 18.425 | 66.2 | 66.2 | ±0.5 |
| poly-sinc-mqa/mp3-mp | 3.14.0 (2016-10)? | — | M | X / Y | 4 | 18.425 | 66.2 | 66.2 | 0 / 0.8 |
| poly-sinc-xtr-lp | 3.15.0 (2017-01-24) | — | L | — / ½ | 5 | 21.722 | 34.0 | 34.0 | ±3.8 |
| poly-sinc-xtr-mp | 3.15.0 | — | M | — / ½ | 5 | 21.722 | 34.0 | 34.0 | 0 / 8.1 |
| poly-sinc-xtr-short-lp/-mp | 4.12.0 (2021-06-06) | — | L/M | X / Y | 5 | 20.565 | 145.5 | 145.5 | ±1.8; 0/3.6 |
| poly-sinc-gauss-short | by 2022-02 (forum) | — | L | — / ½ | 3 | 20.679 | 25.6 | 25.6 | ±0.9 |
| poly-sinc-gauss (-medium) | 4.12.0 (2021-06-06) | — | L | X / Y | 4 | 20.340 | 125.7 | 125.7 | ±1.7 |
| poly-sinc-gauss-long | by 2021-08 (forum) | — | L | X / Y | 5 | 20.392 | ≥165.6 | ≥165.6 | ±2.4 |
| poly-sinc-gauss-xl | by 2021-09 (forum) | — | L | — / N | 5 | 21.779 | ≥155.9 | ≥164.6 | ±16.0 |
| poly-sinc-gauss-xla | by 2022-02 (forum) | — | L | X / Y | 5 | 20.498 | ≥160.7 | ≥165.6 | ±16.1 |
| poly-sinc-gauss-hires-lp/-ip/-mp | 4.17.0 (2022-02-17) | — | L/I/M | X / Y | 5 | 18.369 | ≥170–171 | ≥167.0–167.1 | ±1.3; 1.0/1.6; 0/2.5 |
| poly-sinc-gauss-halfband | ≤5.1.1 Embedded (2023) | — | L | — / N | 4 | 21.914 | 6.0 | 6.0 | ±2.1 |
| poly-sinc-gauss-halfband-s | 5.2.0 (2023-09) | — | L | — / N | 3 | 21.849 | 6.0 | 6.0 | ±1.5 |
| poly-sinc-aclean-gauss / -ext2 / -xtr | 6.2.0 (2026-11-03) | — | L | — / Y | 5 | 19.097 / 19.034 / 19.173 | 118.5 / ≥175.7 / ≥169.2 | 118.5 / ≥167.8 / ≥167.9 | ±1.0 / 1.3 / 1.3 |
| ASRC (was "sinc") | ≤3.14 as "sinc"; renamed 3.24.0 | — | L | — / N | 2 | 21.816 | 6.0 | 6.0 | ±1.2 |
| polynomial-1 | 2.6.0 (2011-04-20) | — | L | — / N | 1 | 15.886 | 6.0 | 6.0 | 0 |
| polynomial-2 | 2.6.0 | — | L | — / N | 1 | 17.820 | 6.1 | 6.1 | 0 |
| minringFIR-lp | 2.7.3 (2011-11-08) | — | L | — / N | 2 | 21.237 | 13.0 | 13.0 | ±0.5 |
| minringFIR-mp | ≤4.9.0 (2021) | — | M | — / N | 2 | 21.237 | 13.0 | 13.0 | 0 / 1.0 |
| closed-form | ≤3.14 (2016) | "high number of taps" | L | — / N | 3 | 22.051 | 1.2 | 1.2 | 170.2 / 201.2 |
| closed-form-fast | 3.11.0 (2015-10-17) | "precision … about 24-bit PCM" | L | — / N | 2 | 22.051 | ~1.1 | ~1.1 | 77.3 / 108.4 |
| closed-form-M | 3.23.0 (2018-08-22) | "one million" | L | — / N | 3 | 22.050 | 1.2 | 1.2 | 541.7 / 572.8 |
| closed-form-16M | 3.23.0 | "16 million" (SDM) | L | — / N | 3 | not measured |  |  |  |
| sinc-S | 4.5.0 Desktop / 4.17 Embedded (2020-05) | 4096×R | L | X / Y | 4 | 21.009 | ≥158.3 | ≥164.7 | ±22.6 |
| sinc-M | 3.24.0 (2018-09-11) | "one million" | L | X / Y | 4 | 21.024 | ≥147.9 | ≥165.5 | ±160.2 |
| sinc-Mx | 4.11.0 (2021-05-10) | 65536×R ("million taps at 16x") | L | X / Y | 4 | 21.024 | ≥147.9 | ≥165.5 | ±160.2 |
| sinc-MG | ≤5.1.1 (2023-05, forum) | 65536×R | L | — / N | 4 | 21.793 | ≥149.6 | ≥164.9 | ±161.3 |
| sinc-MGa | ≤5.1.1 (2023-05, forum) | 65536×R | L | X / Y | 4 | 20.512 | ≥149.8 | ≥165.7 | ±163.7 |
| sinc-L | 4.6.0 (2020-05-20 Pro, -28 Desktop) | 131070×R | L | — / N | 3 | 22.050 | 13.0 | 13.0 | ±563.0 |
| sinc-Ls / -Lm / -Ll | 4.17.0 (2022-02-17) as "sinc-Lx" | 4096×R / 16384×R / 65536×R | L | — / N | 2 / 2 / 3 | 22.041 / 22.048 / 22.049 | 13.0 | 13.0 | ±43.7 / 151.8 / 409.8 |
| sinc-Lh | 5.11.0 (2025-02-03) | — | L | — / N | 4 | 22.049 | 6.0 | 6.0 | ±133.2 |
| sinc-short / -medium / -long | ≤5.1.1 (2023); two-stage for SDM 5.2.0 | "adaptive number of taps" | L | — / N | 2 / 2 / 3 | 22.013 / 22.041 / 22.048 | 13.0 | 13.0 | ±11.4 / 43.7 / 151.8 |
| sinc-long-h | 5.11.0 | — | L | — / N | 4 | 22.049 | 6.0 | 6.0 | ±133.2 |
| *-2s variants (hb-xs…xtr-short) | 2-stage since ≤3.14; redesign 3.4.0 | as base filter | as base |  |  | not measured |  |  |  |

Notes on the table.
- **ext2-xla and sinc-M do not share a corner.** The manual calls sinc-M a "Variant of poly-sinc-ext2-xla" [hqp-help-6.2.1], but
  the atlas measures ext2-xla's −3 dB at 20.497 kHz while sinc-S/M/Mx sit at 21.01–21.02 kHz.
- Quality, focus and Apodizing were re-read on the 6.2.1 help page. It also gives what the table omits: *Ratio*:
  Integer for IIR…minphaseFIR; Integer up for ext, ext2-short, gauss-short, mqa/mp3,
  polynomial and minringFIR; 2x for FFT; 2x up for closed-form; Any up for aclean; Any for the rest. In the 6.3.0
  manual the sinc-S/M/L groups are "2x up" (the help says "Integer") and
  sinc-short/-medium/-long "Any up" (the help says "Any") [hqp-man-6.3.0 §4.6].
  *Two-stage* on SDM output: ext2 and gauss run through 16x, single stage below 32x.
- The atlas found sinc-M and sinc-Mx bit-identical into 705.6k and 768k (16x, where sinc-Mx is by definition one
  million taps), and sinc-Ls = sinc-medium, sinc-Lm = sinc-long, sinc-Lh = sinc-long-h "within one step"
  [sautium-atlas]. So the "sinc-L*" names are the 2^x-only, adaptive-length members of the same designs whose  "sinc-short/medium/long" twins accept any upward ratio.
- The "@Nyq" of 6.0 dB for every half-band (hb*, gauss-halfband, sinc-Lh, ASRC) is the half-band signature
  (|H| = ½ at fs/2). (e) Any windowed sinc with an even window has exactly |H| = ½ (−6 dB) at its design cutoff,
  because the window's spectrum W(f) is even and the response at the edge is ∫_{−∞}^{0}W / ∫W = ½. The 13.0 dB that
  sinc-L/Ls/Lm/Ll/short/medium/long show at 22.05 kHz therefore means their −6 dB point lies a few Hz *below*
  22.05 kHz: with a transition only ≈20 Hz wide (sinc-L: 100 dB down by 1.0009 × Nyquist), the −3 dB and −13 dB points
  both round to 22.05 kHz.
- The "≥ 165 dB" stopband floor shared by every long design is the atlas's measuring floor (the test signal's own
  noise in a 64-bit-float capture), not the filters' limit. Laako quotes "about −240 dB" for sinc-S, sinc-M,
  poly-sinc-ext2 and poly-sinc-xtr [laako-as-2020-10-12] and "flat to 20 kHz and reaches −300 dB by 22.05 kHz" for
  poly-sinc-gauss-long [laako-roon-2024-04-18]. Those are (c) designer's figures; only the bound ≥ 165 dB is measured.
- poly-sinc-xtr-lp/mp's "34.0 dB at Nyquist" is not a weak stopband: the design is centred on Nyquist (−3 dB at
  21.722 kHz, 100 dB down by 1.0109 × Nyquist = 22.29 kHz [sautium-atlas]); "@Nyq" sits on its transition slope.

## 4. Family by family

### 4.1 Classic: IIR, IIR2, FIR, asymFIR, minphaseFIR, FFT
The oldest filters (all in the 2016 manual, the change log suggests 2009 [hqp-man-3.14; sig-changelog 2009-01-06,
2009-03-01]). The manual describes them by genre ("IIR … analog-sounding … Pop, rock, jazz, blues"; "FIR … best on
classical music recorded in a real world acoustic environment"; "asymFIR … shorter pre-echo and longer post-echo";
"minphaseFIR … No pre-echo, but somewhat long post-echo") [hqp-man-5.7.3]. In 2016 the IIR "performs better when
resampling with only factor of 2 or 3 and somewhat worse at factor of 4 and higher" [hqp-man-3.14]. IIR was redesigned
and IIR2 added in 5.2.0 (2023) [sig-changelog]; the atlas measures both as minimum phase with about 120 dB stopband
and a −3 dB corner near 20.3–20.5 kHz [sautium-atlas]. FIR/asymFIR/minphaseFIR are short (≈3 ms long) with only
≈41 dB at Nyquist: these are deliberately "ordinary hardware-like" filters. FFT: "applied in frequency-domain … rather
long impulse response"; its length setting (default 512, "per each 2x cascade filter") appeared in 5.2.0
[hqp-man-5.7.3 §4.6; sig-changelog 2023-09-30]; the atlas logged "FFT (256)" at default settings [sautium-atlas].

### 4.2 poly-sinc (lp, mp, short, long, ext)
The original polyphase sinc family, "the most recommended by the author" in both 2016 and 2024 manuals
[hqp-man-3.14; hqp-man-5.7.3]. In 2016 poly-sinc and poly-sinc-mp were labelled "better space" and "better
transients" [hqp-man-3.14]. These are short (≈2.5–5 ms total) and cut early (−3 dB 20.0–20.7 kHz). poly-sinc-lp/mp and
-short reach only 27–30 dB at Nyquist (their stopband starts above it); poly-sinc-long (2019, "to fill the gap between
poly-sinc and poly-sinc-xtr/ext2") is the first of this line to be ≥165 dB at Nyquist [sig-changelog 2019-11-07;
sautium-atlas]. poly-sinc-ext: "sharper roll-off and somewhat lower stop-band attenuation, while being roughly equal
length to poly-sinc" [hqp-man-5.7.3].

### 4.3 ext2 (the "harmonic construct" line) and its pairs
poly-sinc-ext2 (3.24.0, 2018): "sharp roll-off and high stop-band attenuation for extended frequency response while
completely cutting off by Nyquist frequency. Optimal frequency response and harmonic structure" [hqp-man-5.7.3].
poly-sinc-ext3 (4.11.0, 2021): "Very steep 8 times longer version of poly-sinc-ext2" [hqp-man-5.7.3]. In 2025 ext3 was
renamed: "It was renamed to poly-sinc-ext2-xla to align naming with the poly-sinc-gauss group … ext2 and gauss are now
offered in matching pairs with matching parameters" [laako-roon-2025-09-23]. The atlas confirms the pairing: each
ext2-X and gauss-X has nearly the same corner (ext2-xla 20.497 kHz vs gauss-xla 20.498; ext2-xl 21.778 vs gauss-xl
21.779; hires 18.350 vs 18.369) [sautium-atlas].
Laako's characterisations: "ext2 is specifically focusing on harmonic constructs" [laako-roon-2026-11-07]; "if you'd
look for analogous compare to the traditional analog filters, "gauss" would be like Bessel and "ext2" would be like
Butterworth" [laako-roon-2026-08-19]. "poly-sinc-ext3 is for poly-sinc-ext2, what poly-sinc-gauss-xla is for
poly-sinc-gauss-long" [laako-roon-2023-05-21].

### 4.4 xtr ("extreme")
poly-sinc-xtr-lp/mp (3.15.0, 2017): "extreme roll-off and attenuation" [hqp-man-5.7.3; sig-changelog]. Measured as
a near-Nyquist design: −3 dB at 21.722 kHz, ±3.8 ms ringing (lp) [sautium-atlas]. xtr-short (4.12.0, 2021) moves the
corner down to 20.565 kHz and is apodizing per the manual. Laako: "xtr is more like "best of traditional filter
approach", without any specific focus otherwise" [laako-roon-2026-11-07].

### 4.5 gauss ("optimal time-frequency response")
poly-sinc-gauss (4.12.0, 2021-06-06): "Gaussian polyphase sinc filter. Optimal time-frequency response"
[hqp-man-5.7.3]. Laako on its origin: "I've had prototype of this filter since 2015 … about 50 bits worth of
reconstruction accuracy" [laako-roon-2021-06]; "Gauss is particularly correct on transients, while keeping very good
correctness also on the harmonic constructs" [laako-roon-2026-11-07]; "like Bessel" [laako-roon-2026-08-19]. The family
now has short / medium (= original "gauss") / long / xl / xla / hires-lp/ip/mp / halfband / halfband-s. (e) The name
and the "Bessel" analogy point to a Gaussian-weighted design (minimum time–bandwidth product, monotone step response);
the public record gives no formula. As measured it is not a Gaussian response: the passband is flat to near the corner and the step response still rings (±2.4 ms above −100 dB
for gauss-long), so "monotone step response" does not apply.

### 4.6 half-bands
poly-sinc-hb (2.8.4, 2012) and the hb-xs/s/m/l set (5.2.0, 2023): "Only suitable for highest technical quality source
materials" [hqp-man-5.7.3]. All measure exactly 6.0 dB at Nyquist (half-band symmetry) and are not apodizing
[sautium-atlas]. The gauss-halfband: "Slightly leaky around Nyquist, but extremely high attenuation" [hqp-man-5.7.3].

### 4.7 MQA/MP3 and hires (early roll-off)
poly-sinc-mqa (3.13.0, 2016-02-08, "new filter for cleaning up MQA encoded content") became poly-sinc-mqa/mp3-lp/mp:
"optimized for playing back MQA or MP3 encoded content in order to clean up high frequency noise … Also suitable for
upsampling PCM sources of 88.2 kHz or higher … Very short ringing. Early slow roll-off" [hqp-man-5.7.3;
sig-changelog]. Measured −3 dB 18.425 kHz at 44.1k, 66 dB at Nyquist [sautium-atlas]. The *-hires designs (gauss 2022,
ext2 2025) are the high-attenuation version of the same idea: −3 dB near 18.35 kHz at 44.1k, ≥165 dB at Nyquist
[sautium-atlas]. Laako's own 2023 setting: "1x=poly-sinc-gauss-long Nx=poly-sinc-gauss-hires-lp" [laako-roon-2023-02-12c].

### 4.8 "Non-ringing": polynomial-1/2, minringFIR
polynomial interpolation came in 2.6.0 (2011) as "Experimental "non-ringing" polynomial interpolation"; minringFIR in
2.7.3 (2011) [sig-changelog]. The manual calls polynomial-1 "Not recommended … Poor stop-band rejection and will thus
leak fairly high amount of ultrasonic distortion. These type of filters are sometimes referred to as "non-ringing" by
some manufacturers" [hqp-man-5.7.3]. Measured: −0.1 dB at 3.1 kHz and −3 dB at 15.9 kHz (polynomial-1), 6 dB at
Nyquist [sautium-atlas]: an audible-band droop, as theory predicts for low-order polynomial (B-spline/Lagrange)
kernels (the [engineering notes](../../engineering/README.md) Part A2 §5). minringFIR: "linear-phase filter that minimizes amount of ringing while
providing better frequency-response and attenuation than polynomial … between polynomial and poly-sinc-short"
[hqp-man-5.7.3].

### 4.9 closed-form, closed-form-fast, -M, -16M
"Closed form interpolation with high number of taps"; "-fast … Output precision tuned to match about 24-bit PCM";
"-M … one million taps"; "-16M … 16 million taps" [hqp-man-5.7.3]. The "mega" variants came in 3.23.0 (2018-08-22),
"one million taps for PCM and 16 million taps for SDM, these filters work great on GPUs too" [sig-changelog]. The atlas
measures them as Nyquist-centred (−3 dB at 22.050 kHz), ~1 dB at Nyquist (so their −3 dB point is *above* fs/2,
i.e. leaky), with very long symmetric ringing (closed-form-M ±0.54–0.57 s) and a variable passband: −0.1 dB "22.002–
22.040 (median 22.023)" — the only filters whose response differed between plays [sautium-atlas]. (f) So the system is not strictly time-invariant.

### 4.10 The long sincs: sinc-S, sinc-M, sinc-Mx, sinc-MG, sinc-MGa (apodizing group)
- sinc-M (3.24.0, 2018-09-11): "sinc-filter with one million taps. Very sharp roll-off and high attenuation. Variant
  of poly-sinc-ext3" [hqp-man-5.7.3] (in 2018 ext3 did not yet exist; the "variant of" text is the 2024 manual's).
- sinc-S (2020): "Number of taps is 4096 x conversion ratio" [hqp-man-5.7.3].
- sinc-Mx (4.11.0, 2021-05-10): "Constant time version of sinc-M. Filter length is constant in time, with million taps
  at 16x PCM output rates … (65536 x conversion ratio)" [hqp-man-5.7.3].
- The 6.2.1 help says both are a variant of **poly-sinc-ext2-xla** [hqp-help-6.2.1], though the measured corners differ
  (notes to section 3). Laako: "sinc-M is practically a fixed length (million tap) version of
  poly-sinc-ext2-xla. While sinc-S and sinc-Mx are varying length version, where the number of taps changes as function
  of conversion ratio, so that it has same length in time regardless of the ratio (million taps at 16x factor), hence
  also steepness is always the same regardless of factor" [laako-roon-2026-10-19].
- sinc-MG / sinc-MGa: "Gaussian constant time filter with million taps at 16x PCM output rates. Extremely high
  attenuation. Variant of poly-sinc-gauss-xl / -xla" [hqp-man-5.7.3].
- Measured: sinc-M/Mx −3 dB at **21.024 kHz**, transition 0.9534→0.9538 of Nyquist (≈9 Hz from −3 dB to −100 dB),
  ringing ±160 ms above −100 dB, non-zero over 1.16 s [sautium-atlas]. sinc-S: 21.009 kHz, 0.9511→0.9575 (≈140 Hz),
  ±22.6 ms.
- Laako on the shape these long apodizing designs aim at, said of poly-sinc-gauss-xl: "If we take 44.1k input rate as
  an example, transition band is about 250 Hz wide and reaches maximum attenuation at Nyquist frequency fs/2 at
  22.05 kHz" [laako-roon-2023-02-16]; and in general: "You would generally want to have a filter that is fair bit down
  by 21.5 kHz, so that it can reach full attenuation by 22.05 kHz (Nyquist), thus not leaking any images. And not
  becoming too steep to ring like hell. By definition, filters like halfband-types, closed-form and sinc-L will have
  leak some amount of images, because they don't have full attenuation before or by 22.05 kHz. IOW, filter that
  preserves original samples will thus always produce some amount of images" [laako-roon-2024-04-18b].
  (The atlas measures gauss-xl's transition as 0.9855→0.9937 of Nyquist, ≈180 Hz from −3 dB to −100 dB, and 100 dB
  down at 21.91 kHz [sautium-atlas]: consistent with his "about 250 Hz".)
- The default on new installations (2025): "poly-sinc-gauss-long for 1x … poly-sinc-gauss-hires-lp for Nx … Very good
  general purpose choice for wide variety of music content. Hence also being the current default on new HQPlayer
  installations" [laako-roon-2025-07-20].

### 4.11 The long sincs without apodizing: sinc-L, sinc-Ls/Lm/Ll, sinc-Lh, sinc-short/medium/long, sinc-long-h
- sinc-L (4.6.0, 2020-05): "131070 x conversion ratio. Extremely sharp roll-off and average attenuation"
  [hqp-man-5.7.3]. Laako, introducing it: "It is one million taps already at 8x ratio and with 256x ratio this 32
  million taps. But the filter design algorithm is totally different than sinc-S and sinc-M, this one has much lower
  attenuation, is non-apodizing, but steepness is extreme" [laako-roon-2020-05-21]; "sinc-L is totally different
  filter than sinc-S or sinc-M, nothing in common" [laako-roon-2021-02-24]; attenuation about 120 dB "property of the
  filter in question" [laako-roon-2021-10-09]; "I personally don't use sinc-L. It is mostly for people who prefer type
  of filters Chord uses" [laako-roon-2025-03-27].
- sinc-Ls/Lm/Ll (2022, "sinc-Lx"): 4096/16384/65536 × ratio, "Average attenuation" [hqp-man-5.7.3; sig-changelog]. Sized against Chord by the author, the day after release: "sinc-Ls = Chord Mojo/Hugo sinc-Lm = Chord Dave
  sinc-Ll = Chord MScaler", and sinc-L = "MScaler x2" [laako-as-2022-02-18]. (e) Taps at 16x: 65,536 × 16 = 1,048,576
  for sinc-Ll against the M Scaler's 1,015,808; 16,384 × 16 = 262,144 for sinc-Lm against DAVE's 164,000 at its 16Fs stage.
- sinc-Lh and sinc-long-h (5.11.0, 2025): "improved quality and lower load" [sig-changelog]; measured as half-bands
  (6.0 dB at Nyquist) [sautium-atlas]; Laako: "sinc-L(h) is non-apodizing half-band filter" [laako-roon-2026-10-19].
- Measured sinc-L: −3 dB 22.050 kHz, 13 dB at Nyquist, 100 dB down by 1.0009 × Nyquist (≈20 Hz above), ringing
  ±563 ms, non-zero over 2.97 s [sautium-atlas]. The steepest transition measured in HQPlayer; Laako calls it
  "maybe closer to Chord WTA although being longer" [laako-roon-2021-09-26] (Chord's filter: `chord-pggb-and-megatap-upsamplers.md` §2).

### 4.12 Adaptive clean (2026) and the cleanup filters
6.0.0 (2026-05-25): "Extended set of source content cleanup filters for different cases"; 6.2.0 (2026-11-03): "After
continued extensive research of commonly used recording ADCs, introducing three new single stage adaptive clean
upsamplers. Designed to reduce errors and distortions from the recording ADC even further"; 6.3.0 (2026-12-03): "New
18k cleanup filter, and minimum-phase option for both 18k and 20k" [sig-changelog]. The 20 kHz cleanup filter itself
dates from 4.18.0 (2022-04): "20 kHz PCM source noise/distortion cleanup filter" [sig-changelog]; the client's switch
"will place a sharp roll-off filter at 20 kHz … useful for cleaning up fake high-res content" [hqp-man-5.7.3 §8].
The aclean filters measure −3 dB near 19.0–19.2 kHz at 44.1k with a deliberately slower transition (0.82→0.97 of
Nyquist) [sautium-atlas]. The atlas warns that their figures are answers to a synthetic signal and "whether and how
those answers change with a recording's content, such a signal cannot show" [sautium-atlas]. What "adaptive"
means is not explained. Laako: "aclean upsamplers adapt to the source
content and attempt to correct range of such ADC originated errors. More direct the source, better the result"
[laako-roon-2026-11-14]. The 6.3.0 manual repeats the help page's words and adds
nothing on what the filters adapt to [hqp-man-6.3.0 §4.6]; all its uses of "adaptive" are sorted in
`hqplayer-desktop-manual-6.3.0.md` §3. The words claim no more than this:
"Single stage adaptive cleanup … Designed specifically for maximal ADC error correction and distortion reduction.
Recommended for 1x and Nx" [hqp-help-6.2.1]. The product page also lists "Clipped/limited peak
recovery (declipping/delimiting)" and "Special ADC error and distortion correction filters" [sig-desktop-page].
Nothing public states what rule the filters follow.
**The ten cleanup options of 6.3.0** (applied to the source before upsampling) are 18k lp, 18k mp, 20k lp, 20k mp, 30k, 40k, 50k, 2x, 4x
and 8x [hqp-man-6.3.0 §8]. 18k lp/mp, 20k mp and a listed 40k are the newest (quotes:
`hqplayer-desktop-manual-6.3.0.md` §2).

### 4.13 ASRC
"slightly similar to FIR, but with a possibility of asynchronous operation for conversions from any rate to any other
rate. Computationally heavy and not recommended" [hqp-man-5.7.3]; called "sinc" until 3.24.0 [sig-changelog]. Measured
as a half-band-like design with a short (±1.2 ms) impulse [sautium-atlas].

## 5. Version history of the filters (from the change log)

| Date | Release | Filter change (quoted or close paraphrase) |
| --- | --- | --- |
| 2009-01-06 | 1.1.0 | convolution engine; "number of new upsampling filters" |
| 2009-03-01 | 1.1.1 | "two minimum-phase filters" |
| 2011-04-20 | Desktop 2.6.0 | "Experimental "non-ringing" polynomial interpolation"; product split Desktop/Embedded/Engine SDK |
| 2011-11-08 | 2.7.3 | "New upsampling filter "minringFIR"" |
| 2011-12-31 | 2.7.5.2 | "Quality improvements to minimum-phase filters" |
| 2012-10-01 | 2.8.4 | "New resampling / oversampling algorithm "poly-sinc-hb"" |
| 2012-12-09 | 2.9.0 | poly-sinc downsampling improved; poly-* DSD→PCM converters recommended |
| 2013-09-04 | 3.1.0 | "lighter weight oversampling filters for high oversampling ratios" |
| 2014-09-04 | 3.4.0 | "-2s" filters redesigned, "equivalent technical performance" |
| 2015-09-20 | 3.9.0 | "one new filter" (name not given; closed-form is the candidate, unverified) |
| 2015-10-17 | 3.11.0 | closed-form-fast |
| 2016-02-08 | 3.13.0 | filter "for cleaning up MQA encoded content" |
| 2016-10-03 | 3.14.0 | "minimum-phase variant for two filters" |
| 2017-01-24 | 3.15.0 | poly-sinc-xtr "extreme" |
| 2018-08-22 | 3.23.0 | closed-form "mega": 1M taps (PCM), 16M (SDM) |
| 2018-09-11 | 3.24.0 | poly-sinc-ext2 (two-stage for SDM) and sinc-M; "sinc" renamed ASRC |
| 2019-04-26 | 4.0.0 | separate filter for 1x and Nx source rates |
| 2019-09-18 / 11-07 | Pro 4.3 / Desktop 4.2 | poly-sinc-long ("fill the gap between poly-sinc and poly-sinc-xtr/ext2") |
| 2020-05-10 | Desktop 4.5.0 | sinc-S |
| 2020-05-20 / 28 | Pro 4.6.0 / Desktop 4.6.0 | sinc-L |
| 2021-05-10 | Desktop 4.11.0 | apodizing detector; poly-sinc-ext3; sinc-Mx |
| 2021-06-06 | 4.12.0 | poly-sinc-xtr-short; poly-sinc-gauss; "Improved apodization analysis" |
| 2022-02-17 | 4.17.0 | poly-sinc-gauss-hires; sinc-Lx (Ls/Lm/Ll) |
| 2022-04-15 | 4.18.0 | 20 kHz PCM source cleanup filter |
| 2023-05-01 (build) / 05-05 (post) | 5.0.0 | "Several new filters and modulators" (names not in the post; by elimination gauss-halfband, sinc-MG/MGa and sinc-short/medium/long, all in Embedded 5.1.1's help page) |
| 2023-09-30 | 5.2.0 | IIR redesigned, IIR2 new; "Extended set of halfband filters"; sinc-short/medium/long two-stage for SDM; FFT length setting; "Enable number of PCM filters for SDM oversampling" |
| 2024-02-26 | 5.5.0 | "Detection for apodizing errors in upsampled content" |
| 2024-10-09 | 5.8.0 | library analysis incl. "need for an apodizing filter" |
| 2025-02-03 | 5.11.0 | sinc-Lh, sinc-long-h |
| 2025-07-07 | 5.14.0 | poly-sinc-hb-* made two-stage [hqp-deb-changelogs] |
| 2025-09-11 | 5.15.0 | "Complete poly-sinc-ext2 group to match poly-sinc-gauss filters": short, medium, long, xl, xla (ext3 withdrawn) [hqp-deb-changelogs; laako-roon-2025-09-23] |
| 2025-09-16 | 5.15.1 | ext2-hires enabled [hqp-deb-changelogs] |
| 2026-05-25 | 6.0.0 | "Extended set of source content cleanup filters" |
| 2026-11-03 | 6.2.0 | poly-sinc-aclean-gauss/-ext2/-xtr ("single stage adaptive clean upsamplers") |
| 2026-12-03 | 6.3.0 | 18k cleanup filter; minimum-phase option for 18k and 20k; no new upsampling filter [hqp-man-6.3.0] |

Where the change log gives no name, the table says so; "≤" entries in section 3 mean "present by then". Post dates and
Debian build dates differ by up to a few days.

## 6. What is not public

Not in any public source found: the window or design method of any filter; any cutoff constant; the "closed-form"
mathematics; the Gaussian design; the "adaptive clean" rule; the IIR designs. Public: the lengths of the
sinc-S/M/Mx/MG/MGa/L/Ls/Lm/Ll group (manual), the corners and ringing lengths (atlas), and the lineage (manual 6.3.0 and
Laako).

## 7. Observations (our own reading, category f)

1. **Corner placement is the main axis of HQPlayer's catalogue, not length.** Measured −3 dB points at 44.1k cluster
   at four places: ~18.4 kHz (mqa, hires), ~19.0–19.2 (aclean), ~20.3–21.0 (the apodizing majority incl. sinc-M at
   21.02), ~21.7–22.05 (xtr, xl, half-bands, sinc-L). Every family exists at more than one corner.
2. **Two philosophies are both shipped.** Apodizing, sub-Nyquist, ≥165 dB designs (ext2/gauss/sinc-M) that Laako
   recommends; and Nyquist-centred, ultra-steep, lower-attenuation designs (sinc-L, Chord-like) that he ships but
   says he does not use.
3. **Length is decoupled from steepness by design.** "Constant time" filters (sinc-S, sinc-Mx, sinc-MG/MGa) keep the
   transition width in Hz fixed as the ratio changes; "fixed length" (sinc-M) does not. That is why the tap
   counts of the first group scale with the ratio ("65536 × conversion ratio" [hqp-man-5.7.3]).
4. **Any design is one point in a dense grid.** For our own, the public atlas gives every HQPlayer
   neighbour's corner, transition and ringing at the same two test conditions: a ready comparison table.
