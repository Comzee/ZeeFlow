# Sources for topic 14 (measurement and experiments)

All read 2026-12-21. "Read" levels: **full**,
**part** (which part), **grep** (searched for named facts only), **secondary**. Class: (a) theory or standard, (b) measured by
an independent party, (c) vendor claim, (d) forum or hobby page.

## Standards and measurement method

| Key | Document | URL | Read | Class; what it gave |
|---|---|---|---|---|
| aes78id-draft | AES, draft AES78id-xxxx, information document on converter measurement, call for comment of 2025-11-21 | http://veezerdevass.com/aes/AES78id-xxxx-251121-cfc.pdf | nearly full | (a) the AES17-2020 and IEC 61606-3 settings as that draft restates them. **A draft: it will change, and it asks not to be quoted, so it is paraphrased here** |
| dunn-an5 | J. Dunn, *Measurement Techniques for Digital Audio*, Audio Precision Application Note 5, 2001-2004 | https://www.collinsaudio.com/Prosound_Workshop/Julian%20Dunn_Jitter.pdf | part: jitter theory, J-test, ADC and DAC measurements, windows appendix | (a) J-test definition, noise-modulation tests, averaging, jitter arithmetic |
| ap-fft-noise | Audio Precision, "FFT Scaling for Noise" | https://www.audioprecision.com/news/fft-scaling-for-noise | full | (a) window noise bandwidths, tone scaling against density scaling |
| ap-tn118 | A. Liberman, Audio Precision Technote 118, "Measuring Jitter with J-Test" | https://www.bramjacobse.nl/wordpress/wp-content/uploads/2021/04/TN-118_Measuring_Jitter_with_J-Test.pdf | full | (a) the J-test only provokes jitter on links that carry no clock (AES3, S/PDIF), not on I2S or HDMI |
| metzler1993 | B. Metzler, *Audio Measurement Handbook*, Audio Precision, 1993 | https://convexoptimization.com/TOOLS/Metzler.pdf | grep: multitone, THD+N | (a) multitone method: speed, noise between the tones, and its lack of correspondence with THD+N |
| jones2003 | W. Jones, M. Wolfe, T. Tanner, D. Dinu, "Testing Challenges in Personal Computer Audio Devices", AES 114th Convention, 2003 | https://www.cieri.net/Documenti/Misure%20audio/ (Audio Precision AES paper) | part: opening | (a) context only |
| apx-manual | Audio Precision, *APx500 User's Manual*, 2020 | https://convexoptimization.com/TOOLS/APx500UsersManual2020.pdf | part: chapter 48, Dynamic Range (AES17) | (a)(c) AES17 recommends CCIR-2k weighting for dynamic range; it is the analyser's default and is applied on top of other weighting |
| hofer2003 | B. Hofer, Audio Precision, "Testing High Performance Audio A-D and D-A Converters", slides, Dutch AES section, 2003 | http://aes-section.nl/lezingen/project-157/Audio%20Converter%20Testing.pdf | full | (a) weighting offsets and window noise factors for white noise |
| balestrieri2019 | E. Balestrieri et al., "DAC testing: recent research directions", IMEKO TC4, 2019 | https://www.imeko.info/publications/tc4-2019/IMEKO-TC4-2019-048.pdf | part: static linearity | (a), secondary for S. Chaganti et al., uSMILE-ROME, I2MTC 2018: a DAC's errors as a segmented model from few samples |
| gagnon2009 | G. Gagnon, "Continuous compensation of binary-weighted DAC nonlinearities in bandpass delta-sigma modulators", doctoral thesis, Carleton University, 2009; preceded by Gagnon and MacEachern, ISCAS 2007 | https://doi.org/10.22215/etd/2009-06310 | secondary: topic 08's reading (its `examination.md` section I); the 2007 paper is known only through it | (b) bit weights found from the running signal, one 5-bit chip at 1 MHz |
| howard2021 | S. Howard, A. Ramdas, J. McAuliffe, J. Sekhon, "Time-uniform, nonparametric, nonasymptotic confidence sequences", Annals of Statistics 49, 2021 | https://arxiv.org/abs/1810.08240 | abstract, opening | (a) limits that hold at any stopping time |
| ramdas2023 | A. Ramdas, P. Grünwald, V. Vovk, G. Shafer, "Game-Theoretic Statistics and Safe Anytime-Valid Inference", Statistical Science, 2023 | https://safestatistics.com/wp-content/uploads/2023/10/RamdasSAVIStatScience23.pdf | part: §1-2 | (a) Ville's inequality; tests under optional stopping |
| dmitrienko2010 | A. Dmitrienko, A. Tamhane, "Gatekeeping Procedures in Clinical Trials", book chapter | https://web.njit.edu/~wguo/Math654_2012/DTB_Chapter5.pdf | part: §5.1-5.3 | (a) ordered tests and the overall error rate |
| fadgi2012 | FADGI, *Audio Analog-to-Digital Converter Performance Specification and Test Method*, 2012 | http://www.digitizationguidelines.gov/audio-visual/ | part: contents, scope | (a) an open ADC test method |
| boyer2011 | W. Boyer, T. Linnenbrink, J. Blair, "New Features of IEEE Std 1057-2007", IMEKO IWADC 2011 | https://www.imeko.org/publications/iwadc-2011/IMEKO-IWADC-2011-40.pdf | part: abstract, opening | (a) the standard's scope |
| ti-coherent | A. Kay et al., "Coherent Sampling and Filtering to Improve SNR and THD", TI Precision Labs 4303 | https://www.ti.com/ (training PDF) | part | (a) coherent sampling rule |
| farina2000 | A. Farina, "Simultaneous measurement of impulse response and distortion with a swept-sine technique", AES 108th Convention, 2000 | https://www.melaudia.net/zdoc/sweepSine.PDF | part: method | (a) the exponential sweep |
| novak2015 | A. Novak, P. Lotton, L. Simon, "Synchronized Swept-Sine: Theory, Application, and Implementation", JAES 63, 2015 | https://imdea.ant-novak.com/_static/TM/biblio/ | part: §1-2 | (a) the condition that keeps harmonic phases right |
| rubiola2010 | E. Rubiola, F. Vernotte, "The cross-spectrum experimental method", arXiv 1003.0113 | https://arxiv.org/abs/1003.0113 | part: §1-3, contents | (a) two-instrument method, its statistics |
| hati2016 | A. Hati, C. Nelson, D. Howe, "Cross-spectrum measurement of thermal-noise limited oscillators", Rev. Sci. Instrum. 87, 034708, 2016 | https://tf.nist.gov/general/pdf/2828.pdf | part: §I | (b) the splitter's own anti-correlated noise can make the result read too low |
| zhinst-xcorr | Zurich Instruments, noise floor by cross-correlation, 2020 | https://www.zhinst.com/ (blog) | full | (c) worked example |
| nowak-sprt | R. Nowak, ECE 830 lecture 9, "Sequential Testing", 2011 | https://nowak.ece.wisc.edu/ece830/ece830_fall11_lecture9.pdf | part: opening | (a) Wald's test and thresholds |
| boley2009 | J. Boley, M. Lester, "Statistical Analysis of ABX Results Using Signal Detection Theory", AES 127th Convention, 2009 | AES e-library; copy obtained by hand | full | (a) d', lean and their reporting for ABX. Its Table 2 and its variance formula are wrong (`scripts/abx_sdt_check.py`) |
| cordell-dm | B. Cordell, "The Distortion Magnifier", 2008, updated 2009 | https://static.elitesecurity.org/uploads/3/6/3600011/Cordell%20Distortion%20Magnifier.PDF | most | (a)(c) subtracting the source before the analyser, floors past −140 dB |

## Instruments

| Key | Document | URL | Read | Class; what it gave |
|---|---|---|---|---|
| e1da-adc-dm | E1DA, Cosmos ADC DM | https://e1dashz.wixsite.com/index/cosmos-adc | full | (c) ranges, noise, response |
| e1da-adciso | E1DA, Cosmos ADC / ADCiso (obsolete model) | https://e1dashz.wixsite.com/index/copy-of-cosmos-adc | full | (c) older model's figures |
| e1da-apu | E1DA, Cosmos APU | https://e1dashz.wixsite.com/index/cosmos-apu | full | (c) notch and preamp |
| e1da-scaler | E1DA, Cosmos Scaler | https://e1dashz.wixsite.com/index/cosmos-scaler | full | (c) input buffer |
| audiophonics-dm | Audiophonics, Cosmos ADC DM product page | https://www.audiophonics.fr/en/devices-hifi-audio-adc/e1da-cosmos-adc-dm-p-22358.html | grep: price | (c) 499.05 euro with tax, on the day read |
| jordan-adciso | Ing.-Büro Dr. Jordan, Cosmos ADCiso against APx555 | https://www.akustik-messen.de/ | full | (b) THD near −130 dB at 4 V; slightly better than the APx555's bare ADC, worse than its notch path |
| archi-adclimits | Archimago, "A Look at ADC Noise Limits and Distortion", 2022-05-21 | http://archimago.blogspot.com/2022/05/a-look-at-adc-noise-limits-and.html | full | (b) usable limits of Cosmos and RME, with and without the notch |
| archi-scaler | Archimago, Cosmos Scaler, 2022-11-19 | http://archimago.blogspot.com/2022/11/early-look-e1da-cosmos-scaler-prototype.html | part | (b) use of the buffer |
| rme-man | RME, ADI-2 Pro FS R manual | https://rme-audio.de/downloads/adi2profsr_e.pdf | grep: technical data | (c) noise, distortion, response |
| ap-apx555 | Audio Precision, APx555B page | https://www.ap.com/analyzers-accessories/apx555 | part: specifications | (c) residuals, bandwidth |
| ap-hpsa | Audio Precision, "Introduction to the APx555", 2014 slides | https://convexoptimization.com/TOOLS/HPSA.pdf | part: slides 1-24 | (c) architecture |
| cordell-qa403 | B. Cordell, QA403 tutorial v4 | https://www.cordellaudio.com/instrumentation/QA403-Tutorial-V4.pdf | part: ranges, tables 1-4 | (b) noise and distortion against the input range |
| pico4262 | Pico Technology, PicoScope 4262 data sheet | https://www.picotech.com/download/datasheets/picoscope-4262-data-sheet.pdf | full | (c) 5 MHz, 16 bits, THD −95 dB |
| virtins-rtx | Virtins, RTX6001 page | https://virtins.com/audio-and-acoustic-analyzers/RTX6001.html | part: specifications | (c) loop-back distortion, bandwidth |
| dscope | Prism Sound, dScope Series III specifications | http://www.prismsound.com/test_measure/products_subs/dscope/dscope_spec.php | part: analogue analyser and generator | (c) residuals, bandwidth |
| timepod | Miles Design, TimePod 5330A manual | https://www.miles.io/TimePod_5330A_user_manual.pdf | grep: specifications | (c) phase-noise floor |
| cchd957 | Crystek, CCHD-957 data | https://www.crystek.com/Specification/CCHD-957 | grep: phase noise | (c) an audio oscillator's phase noise |
| rew-rta | REW help, RTA window | https://www.roomeqwizard.com/help/help_en-GB/html/spectrum.html | most | (c) windows, averaging, separate-clock warning |
| pkane-multitone | Multitone Analyzer 1.2.19 documentation | https://distortaudio.org/multitone.html | part | (c) what it does, 384 kHz limit |
| es9822pro | ESS Technology, ES9822 PRO data sheet, version 0.3 | https://mallimages.ofweek.com/Upload/guige/2022/12/16/3147/6216ef6b491a5.pdf | part: filters, performance, THD compensation | (c) the Cosmos's converter: stopbands, −117 dB THD+N, harmonic compensation |
| focusrite-2i2 | Focusrite, Scarlett 2i2 4th gen, specifications and product page | https://us.focusrite.com/products/scarlett-2i2 | specifications, price | (c) line input 115.5 dB(A), −100 dB, +22 dBu, 192 kHz; $224.99 on the day read |
| motu-m4 | MOTU, M4 specifications | https://motu.com/en-us/products/m-series/m4/specs/ | table | (c) line input 115 dB(A), −106 dB, +18 dBu |
| volt-1 | Universal Audio, Volt 1 and Volt 1 Gen 2 hardware manuals | https://help.uaudio.com/hc/en-us/articles/4409183823892-Volt-1-Hardware-Manual , https://help.uaudio.com/hc/en-us/articles/54017275934228-Volt-1-Gen-2-Hardware-Manual | specifications (2026-12-22) | (c) one line input, +22 dBu, 192 kHz; no independent measurement found |
| gtkc | gtkc.net, sound cards for measurement | https://gtkc.net/hardware-and-sound-cards-for-audio-measurement | full | (d) Focusrite-class and sound-card figures |

## Difference testing and reviewers

| Key | Document | URL | Read | Class; what it gave |
|---|---|---|---|---|
| waslo2008 | B. Waslo, "Detecting Changes in Audio Signals by Digital Differencing", AES 125th Convention, 2008 | http://libinst.com/AES%20Audio%20Differencing%20Paper.pdf | most | (a) Audio DiffMaker's method; the dummy test |
| deltawave | P. K., DeltaWave documentation 2.0.25: settings, quick start, PK metric | https://deltaw.org/ | full | (c) what it corrects, what the PK metric is |
| smirnoff2020 | S. Smirnoff, "Audio metric that makes a difference", 2020 | https://soundexpert.org/documents/10179/11017/se-audio-metric.pdf | part | (c) the df-metric |
| goldensound-trust | GoldenSound, "Why you can't trust audio measurements" (video) | https://www.youtube.com/watch?v=Fa1y9JRip68 | transcript, first two thirds | (b) settings that move a SINAD figure; J-test needs a sharp filter |
| atkinson2008 | J. Atkinson, "Measurements, Maps & Precision", Stereophile, 2008 | https://www.stereophile.com/content/measurements-maps-precision | full | (b) his equipment and view |
| l7-r26 | L7Audiolab, Gustard DAC-R26, 2022 | https://www.l7audiolab.com/f/gustard-r26/ | notes by topic 08; dynamic-range, dashboard, 20 kHz and multitone graphs read again for this topic | (b) the only independent measurement of our DAC in this research |
| kennedy2000 | M. Kennedy, "On the robustness of R-2R ladder DACs", 2000 | see topic 08's `sources.md` | secondary (topic 08) | (a) ladder error structure |

The behaviour of the host's own code was read in this repository on 2026-12-21.

Facts taken from other topics are cited by topic and file; their sources are in that topic's `sources.md`.
