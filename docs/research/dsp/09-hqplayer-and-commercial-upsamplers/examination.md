# Examination of topic 09 (HQPlayer and the commercial upsamplers)

A second reader's check, 2026-12-21. Every doc of the folder was read in full.

Contents
1. Errors found in the docs, and the corrections
2. Missing or thin, and what was added
3. Chord's WTA window
4. The published words against the measurements
5. Quotations and scripts re-checked
6. What could not be settled
7. Every vendor and product covered
8. The Desktop 6.3.0 manual (added 2026-12-22)

## 1. Errors found, and the corrections

| # | Where | What was wrong | Evidence | Fix |
| --- | --- | --- | --- | --- |
| E1 | catalogue §4.11 | pointed to `chord-watts-wta.md`, which does not exist | folder listing | points to the Chord doc §2 |
| E2 | README, comparison §1/§2/§4, Chord doc §6, hardware §4, catalogue §4.12 | said HQPlayer's aclean filters adapt to the signal, and built "three products converged in 2026" on it | no public text says so; the designer says "adapt to the source content" [laako-roon-2026-11-14] | corrected; "three products" reduced to two |
| E3 | comparison §2, hardware §4 | minringFIR named as the first apodizing filter | manual flag N, 13 dB at Nyquist (atlas); Laako lists it as non-apodizing [laako-roon-2017-11-21] | corrected |
| E5 | catalogue §4.5 | gauss described as a Gaussian response with a monotone step | atlas: flat to near the corner, and it rings | corrected |
| E7 | catalogue, README, comparison | "71 filters (Signalyst's own count)" | the page's own list adds to 74 (51 + 4 + 12 + 4 + 3); the 6.2.1 help names 69 | "about 70", both counts given |
| E8 | modulators §7 | 3.01 dB of limiting on an intersample tone read as proof of a −3 dBFS default | the reverse: the tone's true peak is +3.01 dB, so the test ran at 0 dBFS | corrected |
| E9 | modulators summary, §5, §6 | six integrators, twelve noise filters; DirectSDM volume −3 dBFS | 6.2.1 help: eight, thirteen, −3.5 dB | corrected |
| E10 | modulators §2 | the 5-level AHM pair listed as current | absent from 6.2.1 | corrected |
| E11 | modulators §11 | what DAC correction corrects "is not stated publicly" | Laako 2026-11-09 | added |
| E12 | Chord §2, comparison, third-party §3 | M Scaler output called TPDF-dithered | the source's own update: Gaussian at lower rates, noise-shaped at 16x | corrected; 719 ms / 139 ms latency and −2.781 dB level added |
| E13 | comparison §1 | sinc-L "16M+ taps at 256x" | 131,071 × 256 = 33.5M; Laako: 32M | corrected |
| E14 | hardware table, §3 | T+A row mixed three filters (7.5 dB image rejection and −3.5 dB at 20 kHz given to Bézier; FIR Long −1 dB at 20 kHz) | Hi-Fi News: 7.5 dB is FIR Short; −3.5 dB is NOS; Bézier −4.4 dB; FIR Long −0.1 dB | corrected |
| E15 | hardware §3 | Auralic "Smooth 14 dB" | 14 dB is Balance; Smooth 18 dB | corrected |
| E16 | hardware table | Rockna "intermediate" setting | the review says "hybrid" | corrected |
| E17 | hardware table | MSB "sign-magnitude" | the review uses the words of Burr-Brown chips, not of MSB | removed |
| E18 | hardware table | Benchmark "3.01 dB headroom" | specification table: 3.5 dB | corrected |
| E19 | hardware §1/§2 | Wadia "founders Moses, Kinne"; US 5,226,000 a "continuation" | founder Don Moses, Kinne was engineering manager; continuation-in-part | corrected |
| E20 | software §2 | rubato quotation not verbatim | README text | corrected |
| E21 | Laako §8 | "no statement" that design details are withheld | 2025-12-12 post | §10 added |
| E22 | Chord doc §4, comparison §1, §3 | AuraEngine described as an offline 1.2.2 tool, "open source" | README of 2.4.4: real-time player, per-track unwindowed sinc, DSD modulators; PolyForm Noncommercial | rewritten |
| E23 | comparison summary, §2 | HQPlayer "the only product that spans all six in real time" and alone with high-rate modulators in software | free players of 2026 (software doc §4) | corrected; the multi-level modulators remain unmatched |
| E24 | Chord doc §2, summary | WTA read as a cosine-tapered (Tukey) window | fit to the measured edge (§3) | replaced |
| E25 | patents §1, §4 | Espacenet, ESS, Wadia and seven other assignees unsearched; signal-adaptive filtering dated from Meitner alone | the searches, incl. US 5,532,950 (1994) | added |
| E26 | software §1, README item 8, comparison §3 | r8brain depth given without its 16x weakness | topic 03 | caveat added |
| E27 | catalogue §2 | apodizing flag explained by corner position | contradicted by ext2-xl, gauss-xl, sinc-MG, xtr-lp, FIR | corrected |

A rating of dates: "?" entries of the master table were replaced by first evidence (old manuals, help pages, change logs,
or the earliest forum mention).

## 2. Missing or thin, and what was added

- Weiss **Saracon**, **PS Audio**, **Schiit**, **Phasure/XXHighEnd**: absent; added to `hardware-vendors.md` §1.
- Euphony/Stylus and foobar2000 components: filled from their own documentation (`software-players-and-resamplers.md` §3).
- First-party version-6 filter table: read from the 6.2.1 help page.
- The 2012 filter guide, the 2025 filter threads and the 2026-11 interview on DAC correction: found and added (Laako doc §10).
- Watts's October 2026 interview on why the Quartet's filter is a two-part structure (Chord doc §1).
- Sony's DSD Remastering Engine; a home-built 114k-tap FPGA sinc; Espacenet and ten more patent searches.
- The DIY world and the HQPlayer alternatives: absent; a survey of eight projects is `software-players-and-resamplers.md` §4.
- Laako's posts: the first reading used 860; the second indexed all 8,315 on Roon and opened 41 in full
  (`laako-in-his-own-words.md` §10).

## 3. Chord's WTA window

**Settled by the evidence:** a windowed sinc whose window is flat in the middle and falls to zero through a taper *much smoother
than a cosine*. At 1,015,808 taps, 30 to 70 % of the coefficients equal the ideal sinc to one part in a thousand. **Not settled:** the formula
and the flat share inside that range. **Refuted for the M Scaler:** Hann, Kaiser, rectangle, and the 91 %-flat forum
reconstruction; a plain cosine-tapered (Tukey) window does not fit either.

Computed here: `scripts/wta_digitise.py` reads GoldenSound's plot of the M Scaler's edge; `scripts/wta_fit.py` (output
`wta_fit.out`) builds each window at T = 1,015,808 / 705,600 = 1.440 s, applies the analyser's 0.673 Hz resolution, and compares
the frequency at which each level from −6 to −93 dB is crossed. Half of T is 719.8 ms; GoldenSound measured 719 ms of latency, which
supports the length.

Published figures to satisfy: **A** measured edge, ">100dB attenuation in less than 15hz" [goldensound-mscaler]; **B** Watts, corner to
−100 dB at 1M taps: rectangle about 6 kHz, WTA about 12 Hz, Kaiser 3 Hz; **C** a Kaiser has "around 50 times less" coefficients
almost equal to sinc [watts-headfi-2020-11-11]; **D** "my algorithm of the TT algorithm half the coefficients are identical to an
ideal sinc function" [watts-nintronics-2018]: said in 2018 of the **TT's** filter, so it bears on the M Scaler only if the window
keeps its shape across lengths.

| Window | misfit to A (Hz rms) | −100 dB at (Hz) | equal to sinc within 0.1 % | Result |
| --- | --- | --- | --- | --- |
| rectangle | 21.2 | about 7,000 (envelope), 5,000 (rms) (a) | 100 % | matches Watts's 6 kHz for the rectangle; not the WTA |
| Kaiser, β 10 to 20 | 2.2 to 2.5 | 2.3 to 3.7 | 1.0 to 1.5 % | matches his 3 Hz for the Kaiser; not the WTA |
| Hann (topic 02's match) | 2.26 | 11.9 | 2.0 % | meets B only; fails A, C, D |
| Tukey, half flat | 1.25 | 25.2 | 51 % | meets C, D; twice too wide for A and B |
| Planck, best (46 % flat) | 0.87 | 18.3 | 52 % | nearer; too wide for B |
| forum reconstruction (made for the DAVE, stretched to this length), 91 % flat | 11.4 | > 60 | 90 % | fails A and B by far |
| **flat centre + integrated Kaiser or cos^n taper, best** | **0.74** | **11.3 to 11.9** | **62 %** | **meets A, B, C and D** |

- **C is met too:** 62 % against the Kaiser's 1.0 to 1.5 % is 41 to 62 times.
- **How flat can it be?** With the best taper of this family the misfit stays at 0.74 to 0.78 Hz from 0 to 75 % nominal flat top,
  then rises: 1.2 at 80 %, 2.5 at 85 %, 5.2 at 90 %. Independently of the plot, the narrowest possible −100 dB width is 11.9 Hz at
  70 % flat, 13.9 at 75 %, 16.6 at 80 % and 30.9 at 90 %. So B caps the flat top at about 70 % (for this family of tapers).
  Below that the plot cannot tell a short smooth taper from a long, very smooth one; only D ("half") points to the middle.
- **Watts's own words fit the shape** [watts-headfi-2020-11-11]: as many coefficients as possible are sinc, while avoiding "a rapid
  change in coefficients going from zero … up to full sinc"; five variables: tap length, two independent ones, and two for "the
  shape of the function at the beginning (start at zero) and another controls the end (hitting 1 for the window function)". That is a
  flat centre with a shaped taper. One variable needs "10 parts per million accuracy"; (f) the corner is the natural
  candidate, 10 ppm being 0.22 Hz.
- **Corner:** the fits place −6 dB at about 22,044.3 Hz, 5.7 Hz below Nyquist, so the filter is some 45 to 65 dB down at 22,050 Hz in the
  model and about 37 to 40 dB in the plot. It is not a half-band. The absolute position depends on the plot's axis and the two clocks
  (1 Hz is 45 ppm).
- **Doubling the taps halves the width** holds for every window; it discriminates nothing.
- **The forum window** spans about 164,000 samples, which is DAVE's tap count, and its thread is titled "How is Chord DAVE": it probably
  describes DAVE, not the M Scaler, although GoldenSound shows it in the M Scaler article. The thread is unread.

Limits: one plot, digitised (0.7 Hz bins; the floor hides everything below about −100 dB), one unit at 44.1 kHz. The integrated
Kaiser is a stand-in that fits, not Chord's formula ("five variables"). The taper question stays open.

## 4. The published words against the measurements

The atlas figures extracted here, set beside what the manuals say:

| Published | What the measurements show | Result for the public word |
| --- | --- | --- |
| "Apodizing" flags (Y, ½, N) | no single number predicts them: ½ filters are 21 to 47 dB down at Nyquist, but FIR (41 dB) is Y; ext2-xl, gauss-xl and sinc-MG are N although at least 149 dB down there, while xtr-lp, at nearly the same corner and only 34 dB down, is ½ | the author's judgement of use, not a computed property; use corner and attenuation instead |
| "gauss" = "like Bessel", "ext2" = "like Butterworth" | paired members have the same corners, and both kinds are flat to near the corner and ring | analogies about ringing, not design methods |
| "sinc-M … variant of ext2-xla" | −3 dB at 21.024 kHz against 20.497 kHz | not the same corner today |
| "adaptive number of taps" (sinc-short/medium/long) | the twin entries give a count × the conversion ratio | "adaptive" here means ratio |
| sinc-L group, "average attenuation" | 13 dB down at Nyquist | as described |

The product page counts 74 and 78 filters, which no list read here matches.

## 5. Quotations and scripts re-checked

- **Quotations:** `scripts/check_quotes.pl` compares every quoted fragment of the folder with the text of the sources, ignoring spacing
  and typographic marks. 764 fragments in the nine docs and the README after the repairs: 730 verbatim, 34 not matched mechanically. Each of the 34 was traced by
  hand: line breaks and page furniture in PDFs, caption errors in talk transcripts, our own headings. The real defects found on the
  way (rubato, PGGB, a Chord product text, Rockna) are corrected in the docs.
- **Scripts, run again here:** `atlas_extract.py` gives `filters.tsv` and `modulators.tsv` byte for byte; `wta_digitise.py` and
  `wta_fit.py` ran (§3); `libdsp_fft_filter.py` and `sw_measure_src.py` give their saved outputs unchanged (the r8brain rows
  are saved in `sw_measure_r8b.out`).
- **Not run again:** `roon_harvest.py` (it would fetch thousands of pages again), `r8b_imp.cpp` (its saved impulse files were re-read, not regenerated;
  topic 03 measured the same library independently).

## 6. What could not be settled

- **What "EC" compensates.** No statement in the 8,315 indexed Roon posts, the manuals or the change logs.
- **What the aclean filters adapt to.** The 6.2.1 help and the 6.3.0 manual describe them in the same words and claim no signal
  dependence (§8); the designer's sentence ("adapt to the source content", November 2026) can be read either way.
- **The exact WTA window** (§3): its class and flat share are bounded, its formula is not public.
- **The 4M-tap Blackbird filter**: no independent measurement found.
- **Any blind test** of an HQPlayer filter or modulator, or of tap count above a few thousand: none found, and none is reported by the
  designer.
- **HQPlayer's DSD through a DAC, measured at the analogue output:** the likely source could not be opened.
- **Introduction dates** of six filters are "present by" dates (master table).

## 7. Every vendor and product covered

| Item | Where | State |
| --- | --- | --- |
| HQPlayer filters, every name and -2s variants | catalogue §3–4; `hqplayer-desktop-manual-6.3.0.md` §5 | complete against the 6.2.1 help page and the 6.3.0 manual; -2s and closed-form-16M unmeasured by anyone |
| Dithers, noise shapers | modulators doc §1 | complete |
| Delta-sigma modulators, integrators, conversions, noise filters | modulators doc §2, §5, §6 | complete against 6.2.1 and the 6.3.0 manual |
| Convolution, matrix, speaker setup; volume, limiter | modulators doc §9; §7 | covered |
| Adaptive output rate, auto rate family, 20 kHz filter, DAC bits, direct SDM | modulators doc §5, §7, §8, §11 | covered |
| CUDA offload; NAA; licensing | modulators doc §10; §12; §13 | covered |
| Laako: posts, talks, background, DSC1, libDSP | `laako-in-his-own-words.md`; `laako-libdsp.md` | Roon indexed in full; Audiophile Style, Head-Fi, DIYAudio sampled |
| Measurements of HQPlayer | `third-party-measurements.md` | atlas, Archimago, GoldenSound, Purifi read; Audio Science Review not read |
| Chord (WTA, M Scaler, Hugo, DAVE, TT2, Quartet) | Chord doc §1–2; §3 here | covered |
| PGGB | Chord doc §3 | covered, incl. the move away from long windowed sincs |
| AuraEngine | Chord doc §4 | brought up to 2.4.4 |
| Audirvana, Roon, JRiver, foobar2000, Euphony/Stylus | software doc §3 | covered; JRiver's own resampler undescribed, its wiki included |
| Mola Mola, dCS, MSB, Esoteric, Denon AL32, Marantz MMM, Accuphase, Wadia, Theta, Meitner/EMM, Playback Designs, Lumin, Auralic, T+A, Ayre, Meridian/MQA, Benchmark | hardware doc §1–3 | covered, vendor claims unless marked (b) |
| Weiss DAC50x and Saracon | hardware doc §1 | Saracon added |
| Sony DSEE; DSD Remastering Engine | hardware doc §1 | DSEE covered; DSD Remastering Engine added, from one measurement and one Sony extract |
| CamillaDSP, "Goldilocks" | software doc §2; §3 | covered |
| "MScaler emulation" threads, million-tap SoX, HQPlayer alternatives, FPGA DSP | software doc §4 | added; no measured SoX recipe and no open FPGA project of that length found |
| Patents | `patents.md` | Google Patents and Espacenet done; Hypex and a narrowed Sony search left |
| Closing comparison | `comparison-and-novelty.md` | corrected (E2, E3, E13, E22, E23) |
| Also: PS Audio, Schiit, Phasure/XXHighEnd, Bricasti, Linn, Holo, Rockna, Totaldac, Nagra | hardware doc §1 | covered |

## 8. The Desktop 6.3.0 manual (added 2026-12-22)

All 66 pages of the manual of 2 December 2026 were read, and its filter table was cut out by word position and compared cell by
cell with the 6.2.1 help table (`scripts/manual_filter_table.pl`). The content is in `hqplayer-desktop-manual-6.3.0.md`; here is what it did to the docs.

| # | Where | What changed | Evidence |
| --- | --- | --- | --- |
| E28 | modulators §2.2 | generations are now first-party. **No correction was needed:** 36 of 36 agree with the second-hand table | §4.5 of the manual |
| E29 | catalogue §3 notes | ratio class of the sinc-S/M/L groups was "Integer" and of sinc-short/-medium/-long "Any", from the 6.2.1 help; both are upward only ("2x up", "Any up") | manual §4.6 |
| E30 | catalogue §3 | closed-form-16M had no flag or rating: N, 3 of 5 | manual §4.6 |
| E31 | catalogue §4.12, modulators §11 | the ten cleanup filters of 6.3.0 are named | manual §8 |
| E32 | modulators §1, §7, §10 | Denafrips 19 bits (was 20), LAiV 18; CUDA needs 4 GB; ROHM gain figure; the 50 % modulation limit | manual §2.14, §4.2, §4.4, §4.7 |

**Conclusion.** By the manual, the filters and modulators have the same names, ratings and
flags as in 6.2.1. The additions are the 18k lp, 18k mp and 20k mp cleanup filters, the listed 40k, limits on linear-phase EQ conversion,
and DAC-correction transport. A manual cannot show a design changed under an old name, which has happened before (the EC-ul/light/super modulators
were "reworked" in 5.11.0 [sig-changelog]).
