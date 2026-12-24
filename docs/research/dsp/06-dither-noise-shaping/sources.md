# Sources: 06 dither and noise shaping

"Read" levels: **full**, **part** (which
part), **abstract**, **secondary** (someone else describing it). Keys are used as `[key]` in the pages.

## Primary theory

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| LWV92 | S. P. Lipshitz, R. A. Wannamaker, J. Vanderkooy, "Quantization and Dither: A Theoretical Survey", JAES 40(5):355-375, 1992 | https://www.convexoptimization.com/TOOLS/dither.pdf | full (2026-12-21) | Characteristic-function conditions for SD/NSD; nRPDF moment results; Gaussian dither; 8-bit listening notes |
| W97 | R. A. Wannamaker, *The Theory of Dithered Quantization*, PhD thesis, Univ. of Waterloo, 1997 | https://uwspace.uwaterloo.ca/items/3e8336cc-a6ea-43c9-bdbc-7256bfdbcca8 | part: Ch. 2-5 in full, Ch. 6 part (2026-12-21) | Theorems 4.x (NSD moments, time-joint moments), Ch. 5 (dither in noise shapers, Craven's integer-coefficient result, multichannel), proofs |
| M96 | A. J. Magrath, *Algorithms and Architectures for High Resolution Sigma-Delta Converters*, PhD thesis, King's College London, 1996 | https://kclpure.kcl.ac.uk/ws/portalfiles/portal/2925464/387587.pdf | part: Ch. 2 | Gerzon-Craven theorem restated (Thm 2.2), NTF families, multibit stability |
| LV01 | S. P. Lipshitz, J. Vanderkooy, "Why 1-Bit Sigma-Delta Conversion is Unsuitable for High-Quality Applications", AES 110th Conv., preprint 5395, 2001 | https://sjeng.org/ftp/SACD.pdf | full | Multibit perfectibility; levels needed for a fully dithered 7th-order shaper |
| LV04 | S. P. Lipshitz, J. Vanderkooy, "Pulse-Code Modulation: An Overview", JAES 52(3):200-215, 2004 | AES e-library | full (text; p. 212 also as page image) | Dither width not adjustable; uncorrelated, not independent; Gerzon-Craven theorem stated; 8-bit 176.4 kHz shaper |
| Risbo94 | L. Risbo, *Σ-Δ Modulators: Stability Analysis and Optimization*, PhD thesis, DTU, 1994 | https://orbit.dtu.dk/files/5274022/Binder1.pdf | part: §6.5, start of §7.6 (topic 07 read most of it) | Irreversible loss of stability in high-order loops; 1-bit only |
| Stuart | J. R. Stuart, "Coding High Quality Digital Audio" (Meridian) | http://decoy.iki.fi/dsound/ambisonic/motherlode/source/coding2.pdf | part | Noise-shaping theorem used for channel sizing |
| Schreier-slides | R. Schreier, "Higher-Order ΔΣ Modulators and the ΔΣ Toolbox", ECE1371 slides, Univ. of Toronto | https://www.eecg.utoronto.ca/~johns/ece1371/slides/Modn+DSToolbox-2.pdf | full | Multibit guaranteed-stability condition `u_max = nlev + 1 - ‖h‖₁` |
| DSToolbox | R. Schreier, *The Delta-Sigma Toolbox v7.3* documentation, 2009 | https://www.eecis.udel.edu/~vsaxena/courses/ece697A/docs/DSToolbox.pdf | part (synthesizeNTF, optzeros, stability) | synthesizeNTF algorithm, Lee rule wording |
| pyDS | G. Venturini, python-deltasigma 0.2.2 source, `_synthesizeNTF.py`, `_ds_optzeros.py` | https://python-deltasigma.readthedocs.io | full (both files) | Exact algorithm used to re-implement synthesizeNTF here |
| J10 | E. Janssen, *Look-ahead sigma-delta modulation and its application to SACD*, PhD thesis, TU Eindhoven, 2010 | https://pure.tue.nl/ws/files/3360257/691188.pdf | part (Ch. 1-2) | 1-bit context only (pointer to topic 07) |
| SoX | SoX source `src/dither.c`, `dither.h`, `util.h` | https://chromium.googlesource.com/vcbox/third_party/libsox/+/refs/heads/master/src/src/dither.c | full | Published psychoacoustic shaper coefficient sets (Lipshitz, F-weighted, E-weighted, Gesemann, Shibata), headroom and clip practice |
| SLAA313 | Texas Instruments, "Out-of-Band Noise Measurement Issues for Audio Devices", SLAA313A | https://www.ti.com/lit/pdf/slaa313 | full | Out-of-band noise effects on analysers, class-D, ADCs |
| PCM1792A | Texas Instruments, PCM1792A datasheet | https://www.ti.com/lit/ds/symlink/pcm1792a.pdf | part (specs) | DR/SNR of a top delta-sigma DAC chip |

## PRNGs

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| BV21 | D. Blackman, S. Vigna, "Scrambled Linear Pseudorandom Number Generators", ACM TOMS 2021, arXiv:1805.01407 | https://arxiv.org/abs/1805.01407 | part | xoshiro family properties |
| Vigna-page | S. Vigna, PRNG shootout page | https://prng.di.unimi.it/ | full | Test failures by generator |
| Vigna19 | S. Vigna, "It Is High Time We Let Go Of The Mersenne Twister", arXiv:1910.06437 | https://arxiv.org/abs/1910.06437 | part | MT defects |
| PCG14 | M. E. O'Neill, PCG tech report HMC-CS-2014-0905 | https://www.pcg-random.org/pdf/hmc-cs-2014-0905.pdf | part | LCG low-bit weakness; TestU01 results |

## HQPlayer (published)

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| HQP-man | Signalyst, *HQPlayer Desktop User Manual*, v5.7.3, 2024 | (PDF distributed with HQPlayer) | part: "Noise-shaping / dither", "Bits" | The official descriptions and recommended rates of none/NS1/NS4/NS5/NS9/LNS15/RPDF/TPDF/Gauss1/shaped; the R2R "linearity correction" claim |
| Golden-guide | "Golden's HQPlayer Oversampling Guide", The Headphone Community forum | https://forum.headphones.com/t/goldens-hqplayer-oversampling-guide | part (the noise-shaping item) | A reviewer's (d-class) recommendation of LNS15 for NOS R2R |

## More sources (2026-12-21)

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| Widrow96 | B. Widrow, I. Kollár, M.-C. Liu, "Statistical Theory of Quantization", IEEE Trans. Instrum. Meas. 45(2):353-361, 1996 | https://isl.stanford.edu/people/widrow/papers/j1996statisticaltheory.pdf | full (2026-12-21) | QT I, QT II, Sheppard corrections, PQN model, corrected Sripad-Snyder whiteness condition |
| WK08 | B. Widrow, I. Kollár, *Quantization Noise*, Cambridge Univ. Press, 2008: Ch. 19 "Dither", App. J "Digital Dither", the contents, the dither-cf addendum, Ch. "Spectrum" (free chapters on the author's site) | https://home.mit.bme.hu/~kollarzs/quantization/ | Ch. 19 §19.1-19.7 full; App. J part; others skimmed | QTD III/IV for NSD moments, Kollár's paradox examples, high-pass TPDF spectrum, QTDD for digital dither, Gaussian dither and converter nonlinearity |
| NY12 | M. Nagahara, Y. Yamamoto, "Frequency Domain Min-Max Optimization of Noise-Shaping Delta-Sigma Modulators", IEEE TSP 60(6):2828-2839, 2012; arXiv:1308.0650 | https://arxiv.org/abs/1308.0650 | full (2026-12-21) | NTF design as an LMI via the generalised KYP lemma, min-max in-band NTF |
| Miska-AS20 | "Miska" (Jussi Laako, Signalyst), post of 2020-06-14 in "Worlds Greatest DAC and what it does differently", Audiophile Style forum, page 4 | https://audiophilestyle.com/forums/topic/59581-worlds-greatest-dac-and-what-it-does-differently/page/4/ | full (the post and its five plots, 2026-12-22) | Developer's own measurement and claim (class c): Holo Spring 2 at -120 dBFS, shaped to 20 bits "at least 20 dB cleaner" than TPDF at 24 bits |
| LVW91 | S. P. Lipshitz, J. Vanderkooy, R. A. Wannamaker, "Minimally Audible Noise Shaping", JAES 39(11):836-852, 1991 | https://aes.org/publications/elibrary-page/?id=5956 | abstract only (via search result) | Weighting = inverse audibility curve; 2nd-order shaper gives 10.9 dB perceived gain with Fielder's modified E-weighting |
| DKV01 / DKV02 / DKV03 | W. Verhelst, D. De Koning, "Noise shaping filter design for minimally audible signal requantization", WASPAA 2001; "Least Squares Theory and Design of Optimal Noise Shaping Filters", AES 22nd Int. Conf., 2002; D. De Koning, W. Verhelst, "On psychoacoustic noise shaping for audio requantization", ICASSP 2003 | https://waspaa2019.signalprocessingsociety.org/www.waspaa.com/waspaa01/Abstracts/134.html ; https://aes.org/publications/elibrary-page/?id=11160 | abstracts only | Optimal coefficients by a least-squares problem from the masking curve; time-varying update; link to F-weighted and SBM |
| SBM92 | M. Akune, R. Heddle, K. Akagiri, "Super Bit Mapping: Psychoacoustically Optimized Digital Recording", AES 93rd Conv., preprint 3371, 1992 | https://aes.org/publications/elibrary-page/?id=6762 | abstract only (via search result) | Adaptive error-feedback filter from short-term masking and equal-loudness of the input, 20 to 16 bit |
| Wiki-468 | Wikipedia, "ITU-R 468 noise weighting" (offline dump 2026-06) | – | part (the formula) | The analytic 468 weighting used in weighted_shapers_44k.py |
| CB13 | S. Callegari, F. Bizzarri, "Output Filter Aware Optimization of the Noise Shaping Properties of ΔΣ Modulators via Semi-Definite Programming", IEEE TCAS-I 60(9):2352-2365, 2013; arXiv:1302.3020 (and the follow-up on noise weighting, arXiv:1309.6151) | https://arxiv.org/abs/1302.3020 | part (abstract, §I, problem statement) | Shape the NTF after the reconstruction filter; FIR NTF by KYP + SDP |
| EP0596663 | Sony (Akagiri, Akune), EP 0 596 663 A3, "A high efficiency encoding device and a noise spectrum modifying device and method", 1994 | https://data.epo.org/publication-server/rest/v1.2/patents/EP0596663NWA3/document.pdf | abstract and search report (2 pages) | Sony noise shaper using equal-loudness/masking characteristics (related to SBM; not confirmed to be SBM) |
| Apogee-AD1000 | Apogee, AD-1000 Operating Manual, Appendix I "UV22 Super CD Encoding" | https://www.manualslib.com/manual/209919/Apogee-Ad-1000.html?page=46 | full (the appendix page) | Vendor description of UV22 |
| Avid-POWr | Avid, Pro Tools First Help v12, "POW-r Dither: Noise Shaping" | https://apps.avid.com/proToolsFirstHelp/version12.0/enu/Pro%20Tools%20First%20Help/digirack-POWrDither.47.4.html | full | POW-r types 1-3 |
| iZ-Ozone9 | iZotope, Ozone 9 manual, "Dither" (MBIT+) | https://s3.amazonaws.com/izotopedownloads/docs/ozone9/en/dither/index.html | full | MBIT+ controls, ~14 dB claim, shaped-dither peaks, auto-blanking |
| Archimago19 | "Archimago", "MEASUREMENTS: A look at HQPlayer 3.25 …", Archimago's Musings blog, 2019-02 | https://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html | full text; plots not captured | Measured 16-bit dither/NS1-NS9 spectra on an ES9038Pro DAC |
| PCM1704 | Burr-Brown (TI), PCM1704 datasheet, "SoundPlus 24-Bit, 96kHz BiCMOS Sign-Magnitude Digital-to-Analog Converter" (SBAS097) | https://www.sowter.co.uk/dacinfo/PCM1704.pdf | full (specs, theory of operation) | 24-bit R-2R: DR 112 dB (K), SNR 120 dB, low-level linearity ±0.5 dB at −90 dB, fs to 768 kHz, settling 200 ns |

## Cited but not read first-hand (results taken from the secondary sources named)

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| DKV | short key for the DKV01 / DKV02 / DKV03 rows above | – | abstracts | – |
| GC89 | M. A. Gerzon, P. G. Craven, "Optimal Noise Shaping and Dither of Digital Signals", AES 87th Convention, 1989, preprint 2822 | AES e-library (paywalled) | not read ([still to read](../still-to-read.md)); via [M96 Thm 2.2] and [W97] | The noise-shaping theorem |
| W92 | R. A. Wannamaker, "Psychoacoustically Optimal Noise Shaping", JAES 40(7/8):611-620, 1992 | AES e-library (paywalled) | not read ([still to read](../still-to-read.md)); citation from W97 bibliography [45] | Optimal FIR shapers fitted to the threshold of hearing |
| GCSW93 | M. A. Gerzon, P. G. Craven, J. R. Stuart, R. J. Wilson, "Psychoacoustic Noise Shaped Improvements in CD and Other Linear Digital Media", AES 94th Conv., 1993, preprint 3501 | AES e-library (paywalled) | not read; via W97 §5.3-5.4 (Craven's integer-shaper result, diamond dither) | Integer-coefficient shapers; diamond dither |
| CG92 | P. G. Craven, M. A. Gerzon, "Compatible Improvement of 16-Bit Systems Using Subtractive Dither", AES 93rd Conv., 1992, preprint 3356 | AES e-library (paywalled) | not read ([still to read](../still-to-read.md)) | Subtractive dither on CD |
| engineering notes | the engineering notes on [dither](../../engineering/dither.md), [noise shaping](../../engineering/noise-shaping.md) and [levels](../../engineering/headroom-and-true-peak.md) | in this repository | full | The starting point this folder extends and corrects |
| DS97 | C. Dunn, M. Sandler, "Psychoacoustically Optimal Sigma-Delta Modulation", JAES 45(4):212-223, 1997 | https://www.aes.org/e-lib/browse.cfm?elib=7862 | abstract only (paywall, [still to read](../still-to-read.md)) | Threshold-following NTF zero placement for ΔΣ orders 1-8 |

## Measurements, datasheets and forum statements

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| Stereophile-May | J. Atkinson, "HoloAudio May (Level 3) D/A processor Measurements", Stereophile, 2020-08-28 | https://www.stereophile.com/content/holoaudio-may-level-3-da-processor-measurements | full text (figures not captured) | >22-bit resolution, linearity error negligible to below −120 dBFS (b). |
| Stereophile-Denafrips | J. Atkinson, "Gramophone Dreams #40: Denafrips Terminator & Ares II Measurements", Stereophile, 2020-10-12 | https://www.stereophile.com/content/gramophone-dreams-40-denafrips-terminator-ares-ii-measurements | full text | ~22 bits; ±1 dB toggling linearity error (b). |
| TDA1541A | Philips, TDA1541A "Stereo high performance 16-bit DAC" product specification, Feb 1991 | https://www.dutchaudioclassics.nl/img/info/tda1541/philips-TDA1541A-datasheet.pdf | full | DEM, INL/DNL 0.5 LSB typ, settling 0.5 µs, THD+N −42 dB at −60 dB. |
| ASR-May | "Review and Measurements of Holo Audio May", ASR forum thread 10161, WolfX-700 and others, 2019-2022 | https://www.audiosciencereview.com/forum/index.php?threads/review-and-measurements-of-holo-audio-may-probably-the-best-discrete-r2r-dac.10161/ | pages 1, 5, 12, 15 of 17, all text; images not seen | (d). No measured figure in the text; plots are images ([still to read](../still-to-read.md)). Unit: a prototype supplied by the maker |
| Roon-289917 | Roon community thread "DAC Bits for R/2R DACs", posts by jussi_laako (Signalyst), 2025-01-01 and 2025-01-04 | https://community.roonlabs.com/t/dac-bits-for-r-2r-dacs/289917 | full thread | 20 bits for Holo; "most other R2R DACs need lower values" (c). |
| Roon-261032 | Roon community thread "Which HQP Filter are you using? [2024]", page 68, post by jussi_laako, Sep 17 (2025, inferred from the thread) | https://community.roonlabs.com/t/which-hqp-filter-are-you-using-2024/261032?page=68 | the page | The developer's Bits measurement recipe (c). |
| AS-Miska21 | "Miska" (Signalyst), quoted post of 2021-04-21 in "A toast to PGGB …", Audiophile Style | https://audiophilestyle.com/profile/26449-johnseye/content/page/10/?type=forums_topic_post | the quoted post | "20-bit recommendation … is based on measurements" (c). |
| AS-Miska21b | "Miska" (Signalyst), post of 2021-04-14 in "HOLO Audio MAY DAC" page 30, Audiophile Style | https://audiophilestyle.com/forums/topic/58090-holo-audio-may-dac/page/30/ | the post | "further linearize … thanks to the analog filters" (c). |
| HeadFi-NOS | Head-Fi thread "NOS dacs and upsampling", page 1 (posts of 2025-03-24) | https://www.head-fi.org/threads/nos-dacs-and-upsampling.976278/ | page 1; its May linearity plot seen (it is Stereophile's Fig. 11) | Users' and PGGB developer's claims: May clean to 20 bits; nonlinearity rises with rate (settling) (d). |
| Golden-guide (re-read) | "GoldenSound", "Golden's HQPlayer Oversampling Guide", Headphones.com forum, first post | https://forum.headphones.com/t/goldens-hqplayer-oversampling-guide/25410 | first post | Bits = SINAD/6 rule; LNS15 for NOS R-2R (d). |
| LVW91-scan | Partial scan of LVW91 on Scribd (title page and abstract, first pages OCR) | https://www.scribd.com/document/1035572607/Minimally-Audible-Noise-Shaping | abstract in full, first pages partly | 10.9 dB with a 2nd-order shaper (modified E, 15 phon), within 0.6 dB of the theoretical minimum; ~20 dB with modest higher order. |
| IMEKO-03 | A. Fornasari, P. Malcovati, F. Maloberti, "On-line calibration and digital correction of multi-bit sigma-delta modulators", IMEKO IWADC 2003 | https://www.imeko.org/publications/iwadc-2003/IMEKO-IWADC-2003-13.pdf | abstract and §1 | Prior art for calibrating multibit DAC elements inside a ΔΣ loop. |
| Adams98 | R. Adams, K. Q. Nguyen, K. Sweetland, "A 113-dB SNR Oversampling DAC with Segmented Noise-Shaped Scrambling", IEEE JSSC 33(12):1871-1878, 1998 | https://www.eecg.toronto.edu/~johns/ece1371/papers/1998_adams.pdf | abstract and §1 | Mismatch shaping in a 6-bit audio ΔΣ DAC. |
| Cyan2-video | "The Holo Cyan 2 R2R DAC is fantastic....but....", The Headphone Show (GoldenSound), YouTube | https://www.youtube.com/watch?v=Zg4OP2-8EQU | auto-subtitles read | May ~118 dB, Cyan 2 ~110 dB DR (spoken, 03:50); no bit-depth detail. |

## Added in the second reading (2026-12-21)

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| EF17-RSI | A. A. Eielsen, A. J. Fleming, "Existing methods for improving the accuracy of digital-to-analog converters", Rev. Sci. Instrum. 88, 094702, 2017 (author's version) | https://openresearch.newcastle.edu.au/articles/journal_contribution/29009021 | method, results and conclusions in full | Known-level shaper on a real 16-bit ladder DAC: Table I, 99 and 999 Hz |
| EF17-TCAS | A. A. Eielsen, A. J. Fleming, "Improving Digital-to-Analog Converter Linearity by Large High-Frequency Dithering", IEEE TCAS-I 64(6), 2017 | (preprint, same repository) | part | Large dither theory; levels drift and need re-measuring |
| Ege25 | J. S. Ege, B. Adhikari, M. Faza, T. Ytterdal, A. A. Eielsen, "Improving the accuracy of digital-to-analogue converters", Measurement: Sensors, 2025, 10.1016/j.measen.2024.101419 | https://www.sciencedirect.com/science/article/pii/S2665917424003957 | full | Static against dynamic effective bits, five designs |
| PINACL-repo | A. A. Eielsen et al., "DAC-Linearisation", code and data (BSD 3-clause) | https://github.com/eielsen/DAC-Linearisation | README, results, the known-level routine; data used | Measured levels of a 16-bit DAC (two channels, two sets) |
| Adh24 | B. Adhikari, R. van der Rots, J. Leth, A. A. Eielsen, IFAC-PapersOnLine 58(18):92-98, 2024 (engrXiv 3551) | https://engrxiv.org/preprint/view/3551 | full | Known levels in a moving-horizon quantiser; INL emulated |
| Adh25 | B. Adhikari, J. Leth, A. A. Eielsen, SIMS 2025, 10.1016/j.ifacol.2025.12.177 (engrXiv 4416) | https://www.sciencedirect.com/science/article/pii/S2405896325028800 | full | With an optimal NTF, longer horizons gain little; simulation |
| And01 | O. Andersson, N. U. Andersson, J. J. Wikner, "Spectral shaping of DAC nonlinearity errors through modulation of expected errors", ISCAS 2001, III-417 | (academia.edu copy) | most | Feeding back the expected physical error, with memory; stability warning |
| Arias05 | J. Arias, P. Kiss et al., "Nonlinearity correction for multibit ΔΣ DACs", IEEE TCAS-I 52(6):1033, 2005 | (academia.edu copy) | part | INL table in the loop; estimation error not shaped; 6 dB rule |
| GQM03 | G. C. Goodwin, D. E. Quevedo, D. McGrath, "Moving-horizon optimal quantizer for audio signals", J. AES 51(3):138-149, 2003 | AES e-library | read in full by topic 13 (`goodwin2003-mhoq` in its `sources.md`; its `examination.md` finding 20); here only searched for the level set and horizon 1 | Horizon 1 = noise shaper, any finite level set |
| Gag09 | G. Gagnon, "Continuous compensation of binary-weighted DAC nonlinearities in bandpass delta-sigma modulators", thesis, Carleton Univ., 2009; earlier paper with L. MacEachern, ISCAS 2007 | https://doi.org/10.22215/etd/2009-06310 | thesis read by topic 08 (`gagnon2009` in its `sources.md`; its `examination.md` §I); not read here | Per-bit DAC weights found in operation, ADC side |
| LV02a | S. P. Lipshitz, J. Vanderkooy, "Towards a Better Understanding of 1-Bit Sigma-Delta Modulators, Part 2", AES 111th Conv., 2001, preprint 5477 | AES e-library 9820 | read in full by topic 07 (`LV02a` in its `sources.md`); §5 here | Zeros outside the unit circle against dither; the noise penalty |
| Haw87 | M. J. Hawksford, "Oversampling and noise shaping for digital to analogue conversion", Reproduced Sound 3, Institute of Acoustics, 1987, pp. 151-175 | IOA proceedings, via the Internet Archive | §1 (method), §2-2.4, §3 and references; Figs 0, 5, 8 on the page images; §2.5-2.6 (glitch, slew) skimmed | Wrong DAC levels behind an open-loop shaper become noise; saturation is irreversible, reset it |
| Cat89 | T. Cataltepe, A. R. Kramer, L. E. Larson, G. C. Temes, R. H. Walden, "Digitally corrected multi-bit sigma-delta data converters", ISCAS 1989 | http://ieeexplore.ieee.org/document/100434/ | secondary, via [And01; Arias05] ([still to read](../still-to-read.md)) | Priority |
| FL07 | M. Frey, H.-A. Loeliger, "On the static resolution of digitally corrected A/D and D/A converters with low-precision components", IEEE TCAS-I 54(1), 2007 | (author copy) | main text | Density of levels, largest gap |
| US6137430 | US 6,137,430, mismatch noise shaper for DAC sub-DACs | https://patents.google.com/patent/US6137430 | description | Mismatch shaping needs parallel ladders |
| LTC2641 | Linear Technology, LTC2641/LTC2642 datasheet | https://www.analog.com/media/en/knowledge-bundles/26412fd.md | architecture section | Four top bits drive 15 segments; code-dependent reference load |
| DIY-dam1021 | diyAudio thread "Implementing a true FIFO buffer … on the Soekris dam1021", page 17, posts of 2021-01-10/11 | https://www.diyaudio.com/community/threads/implementing-a-true-fifo-buffer-with-low-phase-noise-clock-on-the-soekris-dam1021-dac.364954/page-17 | the page | Plan for a per-bit measured correction (d) |
| Audio-gd-R2R1 | Audio-gd, R2R 1 product page | http://www.audio-gd.com/R2R/R2R1/R2R1EN.htm | the page | "FPGA … corrects the R2R ladder", no method (c) |
| Der08 | M. S. Derpich, E. I. Silva, D. E. Quevedo, G. C. Goodwin, "On Optimal Perfect Reconstruction Feedback Quantizers", IEEE TSP 56(8):3871-3890, 2008 | https://openresearch.newcastle.edu.au/articles/journal_contribution/28996376 | abstract, §I, theorem statements | One-parameter optimal filters including the fed-back noise |
| Ohno16 | S. Ohno, T. Shiraki, M. R. Tariq, M. Nagahara, "Rate-Distortion Analysis of Quantizers with Error Feedback", arXiv:1609.01383, 2016 | https://arxiv.org/abs/1609.01383 | §I-III, conclusions | Optimal \|NTF\|² = θ²/(p² + α) |
| Ohno17 | S. Ohno, Y. Ishihara, M. Nagahara, "Min-Max Design of Feedback Quantizers for Networked Control Systems", arXiv:1704.03998, 2017 | https://arxiv.org/abs/1704.03998 | abstract, introduction | ‖h‖₁-type no-overload constraint as a design input |
| SC19 | J. R. Stuart, P. G. Craven, "The Gentle Art of Dithering", JAES 67(5):278-299, 2019 (open access) | https://doi.org/10.17743/jaes.2019.0011 | §3-5, §9-11 | Cascaded requantisers, error settling time, a cheaper n+1 to n bit dither |
| Cut54 | C. C. Cutler, US 2,927,962, "Transmission systems employing quantization", filed 1954, granted 1960 | https://patents.google.com/patent/US2927962A/en | secondary (search abstract) | First error feedback around a quantiser |
| SS62 | H. A. Spang, P. M. Schultheiss, "Reduction of Quantizing Noise by Use of Feedback", IRE Trans. Commun. Syst. CS-10:373-380, 1962 | https://scilit.com/publications/31cdb702994ffac53ac1e0f84707e2dc | abstract | First optimisation of the feedback filter for in-band noise |
