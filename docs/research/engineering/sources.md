# Sources of the engineering notes

The keys in square brackets on the pages of this folder, by group. A key starts with the letter of its group. Where a remark says that a source was not read, the page cites it second hand.

## Windowed sinc and long filters

| Key | Full citation | URL |
| --- | --- | --- |
| A1-heinzel2002 | G. Heinzel, A. Rüdiger, R. Schilling, "Spectrum and spectral density estimation by the Discrete Fourier transform (DFT), including a comprehensive list of window functions and some new flat-top windows", MPI für Gravitationsphysik, 15 Feb 2002 | https://pure.mpg.de/rest/items/item_152164_1/component/file_152163/content |
| A1-jos-resample | J. O. Smith III, "The Digital Audio Resampling Home Page" / "Digital Audio Resampling" (PDF), CCRMA, 2020-09-17 | https://ccrma.stanford.edu/~jos/resample/resample.pdf |
| A1-jos-resample-impl | J. O. Smith III, "Implementation" (resample) | https://ccrma.stanford.edu/~jos/resample/Implementation.html |
| A1-scipy-minimum_phase | SciPy 1.18 docs, `scipy.signal.minimum_phase` | https://docs.scipy.org/doc/scipy/reference/generated/scipy.signal.minimum_phase.html |
| A1-scipy-kaiserord | SciPy docs, `scipy.signal.kaiserord` (cites Oppenheim & Schafer pp. 475–476) | https://docs.scipy.org/doc/scipy/reference/generated/scipy.signal.kaiserord.html |
| A1-scipy-kaiser_beta | SciPy docs, `scipy.signal.kaiser_beta` | https://docs.scipy.org/doc/scipy/reference/generated/scipy.signal.kaiser_beta.html |
| A1-selesnick-remez | I. Selesnick, "Linear-phase FIR filter design by Parks–McClellan / Remez", EL713 lecture notes, NYU | https://web.archive.org/web/2024/https://eeweb.engineering.nyu.edu/iselesni/EL713/remez/remez.pdf |
| A1-filip2015-slides | S.-I. Filip (with N. Brisebarre, G. Hanrot), "The Parks McClellan algorithm: a scalable approach for designing FIR filters", PEQUAN seminar, 26 Feb 2015 (journal version: ACM TOMS 2016, HAL hal-01136005) | https://www.lip6.fr/public/2015-03-02_Filip.pdf |
| A1-weckesser2016 | W. Weckesser, "Signal processing with SciPy: linear filters", 2016 (gives Bellanger's formula) | https://warrenweckesser.github.io/papers/weckesser-scipy-linear-filters.pdf |
| A1-ogita2005 | T. Ogita, S. M. Rump, S. Oishi, "Accurate sum and dot product", SIAM J. Sci. Comput. 26(6):1955–1988, 2005 | https://www.tuhh.de/ti3/paper/rump/OgRuOi05.pdf |
| A1-glibc241-news | GNU C Library 2.41 release announcement (NEWS), info-gnu, 2025-01-30 | https://lists.gnu.org/archive/html/info-gnu/2025-01/msg00014.html |
| A1-glibc-coremath | A. Zanella, glibc patch series "Use CORE-MATH sin, cos, and sincos" v2, 2026-11-18 (patchwork) | https://patchwork.sourceware.org/project/glibc/patch/20261118181935.1115285-12-adhemerval.zanella@linaro.org/ |
| A1-sox-manpage | SoX manual page source `sox.1` (`rate`, `sinc` effects), GitHub mirror chirlu/sox | https://raw.githubusercontent.com/chirlu/sox/master/sox.1 |
| A1-sox-dsp | SoX source `src/effects_i_dsp.c`, `lsx_fir_to_phase` | https://raw.githubusercontent.com/chirlu/sox/master/src/effects_i_dsp.c |
| A1-dunn1998 | J. Dunn, "Anti-alias and anti-image filtering: the benefits of 96kHz sampling rate formats for those who cannot hear above 20kHz", AES 104th Conv., preprint 4734, 1998 | https://www.nanophon.com/audio/antialia.pdf |
| A1-story1997 | M. Story, "A suggested explanation for (some of) the audible differences between high sample rate and conventional sample rate audio material", dCS, 1997 | http://www.cirlinca.com/include/aes97ny.pdf |
| A1-lavry2004 | D. Lavry, "Sampling Theory for Digital Audio", Lavry Engineering, 2004 | https://web.archive.org/web/2024/https://educypedia.karadimov.info/library/Sampling_Theory.pdf |
| A1-melchior2019 | V. R. Melchior, "High Resolution Audio: A History and Perspective", JAES 67(5):246–257, 2019, doi 10.17743/jaes.2018.0056 | https://www.avcontractor.com.mx/pdf/20455.pdf |
| A1-nittono2020 | H. Nittono, "High-frequency sound components of high-resolution audio are not detected in auditory sensory memory", Sci. Rep. 10:21740, 2020 | https://pmc.ncbi.nlm.nih.gov/articles/PMC7730382/ |
| A1-reiss2016 | J. D. Reiss, "A Meta-Analysis of High Resolution Audio Perceptual Evaluation", JAES 64(6):364–379, 2016, doi 10.17743/JAES.2016.0015 | https://aes.org/publications/elibrary/elibrary-page/?id=18296 |
| A1-jackson2014 | H. M. Jackson, M. D. Capp, J. R. Stuart, "The audibility of typical digital audio filters in a high-fidelity playback system", AES 137th Conv., paper 9174, 2014 | https://aes.org/publications/elibrary/elibrary-page/?id=17497 |
| A1-craven2004 | P. G. Craven, "Antialias filters and system transient response at high sample rates", JAES 52(3):216–242, 2004 | https://aes.org/publications/elibrary-page/?id=12992 |
| A1-preis1984 | D. Preis, P. J. Bloom, "Perception of phase distortion in anti-alias filters", JAES 32(11):842–848, 1984 | https://aes.org/publications/elibrary-page/?id=4476 (abstract) |
| A1-kaiser1974 | J. F. Kaiser, "Nonrecursive digital filter design using the I0-sinh window function", Proc. IEEE ISCAS 1974, pp. 20–23 | not online; cited and explained at https://ccrma.stanford.edu/~jos/sasp/Kaiser_Window.html |
| A1-harris1978 | F. J. Harris, "On the use of windows for harmonic analysis with the discrete Fourier transform", Proc. IEEE 66(1):51–83, 1978 | https://doi.org/10.1109/PROC.1978.10837 |
| A1-nuttall1981 | A. H. Nuttall, "Some windows with very good sidelobe behavior", IEEE TASSP 29(1):84–91, 1981 | https://doi.org/10.1109/TASSP.1981.1163506 |
| A1-higham1993 | N. J. Higham, "The accuracy of floating point summation", SIAM J. Sci. Comput. 14(4):783–799, 1993 | https://epubs.siam.org/doi/10.1137/0914050 |

## Polyphase, FFT convolution, apodizing, NOS

| Key | Full citation | URL |
| --- | --- | --- |
| A2-crochiere1981 | R. E. Crochiere, L. R. Rabiner, "Interpolation and decimation of digital signals—A tutorial review", Proc. IEEE 69(3):300–331, March 1981 | https://firmware-developments.com/WEB/DOC/REF/SRC%20CROCHIERE%2001456237.pdf (IEEE: https://ieeexplore.ieee.org/document/1456237/) |
| A2-crochiere1975 | R. E. Crochiere, L. R. Rabiner, "Optimum FIR digital filter implementations for decimation, interpolation, and narrow-band filtering", IEEE Trans. ASSP 23(5), Oct 1975 (pages 444–456 from memory, not verified) | http://ieeexplore.ieee.org/abstract/document/1162719/ |
| A2-hogenauer1981 | E. B. Hogenauer, "An economical class of digital filters for decimation and interpolation", IEEE Trans. ASSP 29(2):155–162, April 1981 | https://radiosystemdesign.com/assets/pdf/downloads/HogenauerCIC.pdf |
| A2-wefers2015 | F. Wefers, "Partitioned convolution algorithms for real-time auralization", Dr. thesis, RWTH Aachen (Logos, 2015), doi:10.18154/rwth-2015-02185 | https://publications.rwth-aachen.de/record/466561/files/466561.pdf |
| A2-gardner1995 | W. G. Gardner, "Efficient convolution without input-output delay", J. Audio Eng. Soc. 43(3):127–136, March 1995 | https://aes.org/publications/elibrary-page/?id=7957 |
| A2-garcia2002 | G. García, "Optimal filter partition for efficient convolution with short input/output delay", AES 113th Convention, Los Angeles, 2002, paper 5660 | https://aes.org/publications/elibrary-page/?id=11275 (abstract; content via A2-wefers2015) |
| A2-ooura-fft-page | T. Ooura, "General Purpose FFT (Fast Fourier/Cosine/Sine Transform) Package" web page (package 2006/12/28) | https://www.kurims.kyoto-u.ac.jp/~ooura/fft.html |
| A2-ooura-readme | T. Ooura, readme.txt and fftsg.c/fft4g.c header comments of the package | https://github.com/sinshu/ooura-fft (raw fft/readme.txt, fft/fftsg.c, fft/fft4g.c) |
| A2-ooura-fftbmk | T. Ooura, "Performance of the FFT Routines" | https://www.kurims.kyoto-u.ac.jp/~ooura/fftbmk.html |
| A2-fftw-faq3 | FFTW FAQ, Section 3 (Q3.7, Q3.8) | https://www.fftw.org/faq/section3.html |
| A2-fftw-planner-flags | FFTW 3.3.11 manual §4.3.2 "Planner Flags" | https://www.fftw.org/fftw3_doc/Planner-Flags.html |
| A2-fftw-license | FFTW 3.3.11 manual §12 "License and Copyright" | https://www.fftw.org/fftw3_doc/License-and-Copyright.html |
| A2-frigo2005 | M. Frigo, S. G. Johnson, "The design and implementation of FFTW3", Proc. IEEE 93(2):216–231, 2005 | https://www.fftw.org/fftw-paper-ieee.pdf |
| A2-pffft-readme | J. Pommier, PFFFT README | https://bitbucket.org/jpommier/pffft/src/master/ |
| A2-kissfft-readme | M. Borgerding et al., KISS FFT README / repository | https://github.com/mborgerding/kissfft |
| A2-pocketfft-readme | M. Reinecke, PocketFFT for C++ README | https://github.com/mreineck/pocketfft |
| A2-schatzman1996 | J. C. Schatzman, "Accuracy of the discrete Fourier transform and the fast Fourier transform", SIAM J. Sci. Comput. 17(5):1150–1166, 1996 (abstract read on the ACM DL page) | https://dl.acm.org/doi/10.1137/S1064827593247023 |
| A2-craven2004 | P. G. Craven, "Antialias Filters and System Transient Response at High Sample Rates", J. Audio Eng. Soc. 52(3):216–242, March 2004 | https://aes.org/publications/elibrary-page/?id=12992 |
| A2-craven2003 | P. G. Craven, "Controlled Pre-response Antialias Filters for Use at 96 kHz and 192 kHz", AES 114th Convention, 2003, preprint 5822 | https://aes.org/publications/elibrary-page/?id=12588 |
| A2-pohlmann | K. C. Pohlmann, "Measurement and Evaluation of Analog-to-Digital Converters" (Library of Congress NRPB report), used only for the Craven 2003 citation | https://www.loc.gov/static/programs/national-recording-preservation-board/documents/Pohlmann.pdf |
| A2-wo2014108677 | P. G. Craven, J. R. Stuart, WO 2014/108677 A1, "Digital encapsulation of audio signals" (Meridian Audio) | https://patents.google.com/patent/WO2014108677A1/en |
| A2-colloms-hificritic | M. Colloms, "Apodising Meridian" (HiFi Critic vol. 3 no. 1), a review: **lead only** | https://www.enjoythemusic.com/hificritic/vol3_no1/meridian_808i2.htm |
| A2-niemitalo2001 | O. Niemitalo, "Polynomial Interpolators for High-Quality Resampling of Oversampled Audio", revised Oct 2001 (self-published; "Distribute, host and use this paper freely") | https://yehar.com/blog/wp-content/uploads/2009/08/deip.pdf |
| A2-laakso1996 | T. I. Laakso, V. Välimäki, M. Karjalainen, U. K. Laine, "Splitting the unit delay", IEEE Signal Processing Magazine 13(1):30–60, Jan 1996 (scanned copy, OCR'd) | http://blog.dzl.dk/wp-content/uploads/2024/01/splitUnitDelay.pdf (IEEE: https://ieeexplore.ieee.org/document/482137/) |
| A2-farrow1988 | C. W. Farrow, "A continuously variable digital delay element", Proc. IEEE ISCAS 1988, pp. 2641–2645 | https://doi.org/10.1109/ISCAS.1988.15483 (not read) |
| A2-jos-sinc | J. O. Smith III, "The Sinc Function", Mathematics of the DFT (CCRMA) | https://ccrma.stanford.edu/~jos/st/Sinc_Function.html |
| A2-intel-12900k | Intel, Core i9-12900K specifications ("30 MB Intel Smart Cache", "Total L2 Cache 14 MB") | https://www.intel.com/content/www/us/en/products/sku/134599/intel-core-i912900k-processor-30m-cache-up-to-5-20-ghz/specifications.html |

## Dither, noise shaping, random numbers

| Key | Full citation | URL |
| --- | --- | --- |
| B-LWV92 | S. P. Lipshitz, R. A. Wannamaker, J. Vanderkooy, "Quantization and Dither: A Theoretical Survey", J. Audio Eng. Soc. 40(5):355-375, May 1992 | https://www.convexoptimization.com/TOOLS/dither.pdf (AES: https://aes.org/publications/elibrary/elibrary-page/?id=7047) |
| B-W97 | R. A. Wannamaker, *The Theory of Dithered Quantization*, PhD thesis, Univ. of Waterloo, 1997 | https://uwspace.uwaterloo.ca/items/3e8336cc-a6ea-43c9-bdbc-7256bfdbcca8 |
| B-LV01 | S. P. Lipshitz, J. Vanderkooy, "Why 1-Bit Sigma-Delta Conversion is Unsuitable for High-Quality Applications", AES 110th Conv., Amsterdam, 2001, preprint 5395 | https://sjeng.org/ftp/SACD.pdf |
| B-GC89 | M. A. Gerzon, P. G. Craven, "Optimal Noise Shaping and Dither of Digital Signals", AES 87th Conv., New York, 1989, preprint 2822 | https://intothesoundfield.music.ox.ac.uk/technical-papers (citation only) |
| B-M96 | A. J. Magrath, *Algorithms and Architectures for High Resolution Sigma-Delta Converters*, PhD thesis, King's College London, 1996 | https://kclpure.kcl.ac.uk/ws/portalfiles/portal/2925464/387587.pdf |
| B-Stuart | J. R. Stuart, "Coding High Quality Digital Audio" (Meridian / ARA) | http://decoy.iki.fi/dsound/ambisonic/motherlode/source/coding2.pdf |
| B-Schreier-slides | R. Schreier, "Higher-Order ΔΣ Modulators and the ΔΣ Toolbox", ECE1371 lecture slides (Univ. of Toronto) | https://www.eecg.utoronto.ca/~johns/ece1371/slides/Modn+DSToolbox-2.pdf |
| B-DSToolbox | R. Schreier, *The Delta-Sigma Toolbox Version 7.3* (documentation), 2009 | https://www.eecis.udel.edu/~vsaxena/courses/ece697A/docs/DSToolbox.pdf |
| B-pyDS-synth | G. Venturini, python-deltasigma 0.2.2, `_synthesizeNTF.py` source (port of Schreier's toolbox) | http://python-deltasigma.readthedocs.io/en/latest/_modules/deltasigma/_synthesizeNTF.html |
| B-pyDS-optzeros | same, `_ds_optzeros.py` | http://python-deltasigma.readthedocs.io/en/latest/_modules/deltasigma/_ds_optzeros.html |
| B-J10 | E. Janssen, *Look-ahead sigma-delta modulation and its application to super audio CD*, PhD thesis, TU Eindhoven, 2010, doi:10.6100/IR691188 | https://pure.tue.nl/ws/files/3360257/691188.pdf |
| B-SoX | SoX (libsox) source: `src/dither.c`, `src/dither.h`, `src/util.h` (`ranqd1`), GitHub mirror | https://github.com/chirlu/sox/tree/master/src |
| B-Faust | GRAME Faust libraries, `misceffects.lib` (`dither`, `dither_shaped`) | https://github.com/grame-cncm/faustlibraries/blob/master/misceffects.lib |
| B-SLAA313 | Texas Instruments, "Out-of-Band Noise Measurement Issues for Audio Devices", SLAA313A, 2006 (rev. 2020) | https://www.ti.com/lit/pdf/slaa313 |
| B-PCM1792A | Texas Instruments, PCM1792A datasheet | https://www.ti.com/lit/ds/symlink/pcm1792a.pdf |
| B-BV-xoshiro | D. Blackman, S. Vigna, "Scrambled Linear Pseudorandom Number Generators", ACM TOMS 2021; arXiv:1805.01407 (v4) | https://arxiv.org/abs/1805.01407 |
| B-Vigna-page | S. Vigna, "xoshiro / xoroshiro generators and the PRNG shootout" (web page) | https://prng.di.unimi.it/ |
| B-Vigna19 | S. Vigna, "It Is High Time We Let Go Of The Mersenne Twister", arXiv:1910.06437 (v3, 2025) | https://arxiv.org/abs/1910.06437 |
| B-PCG | M. E. O'Neill, "PCG: A Family of Simple Fast Space-Efficient Statistically Good Algorithms for Random Number Generation", HMC-CS-2014-0905, 2014 | https://www.pcg-random.org/pdf/hmc-cs-2014-0905.pdf |
| B-CXX-predef | ISO C++ working draft, [rand.predef] | https://eel.is/c++draft/rand.predef |
| B-CXX-dist | ISO C++ working draft, [rand.dist.general] p3 | https://eel.is/c++draft/rand.dist.general |
| B-TestU01 | P. L'Ecuyer, R. Simard, "TestU01: A C library for empirical testing of random number generators", ACM TOMS 33(4), Art. 22, 2007 | https://doi.org/10.1145/1268776.1268777 (cited via B-Vigna-page and B-PCG) |

## Volume, headroom, limiting

| Key | Full citation | URL |
| --- | --- | --- |
| C-itu-bs1770-5 | ITU-R Rec. BS.1770-5 (11/2023), *Algorithms to measure audio programme loudness and true-peak audio level*, Annex 2 and Attachment 1 | https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1770-5-202311-I!!PDF-E.pdf |
| C-ebu-tech3341 | EBU Tech 3341 (V4, Nov 2023), *Loudness Metering: 'EBU Mode' metering to supplement loudness normalisation in accordance with EBU R 128*, §2.6, Table 1 signals 15–23 | https://tech.ebu.ch/docs/tech/tech3341.pdf |
| C-ebu-tech3342 | EBU Tech 3342 (2023), *Loudness Range: A measure to supplement EBU R 128 loudness normalisation* | https://tech.ebu.ch/docs/tech/tech3342.pdf |
| C-ebu-r128 | EBU R 128-2023, *Loudness normalisation and permitted maximum level of audio signals* | https://tech.ebu.ch/docs/r/r128.pdf |
| C-nielsen-lund-2003 | S. H. Nielsen, T. Lund, "Overload in Signal Conversion", Proc. AES 23rd Int. Conf., Copenhagen, 2003 May 23–25 (text read from a public mirror of the author PDF) | https://manuals.plus/m/d2a43a3a04d3a5db76e57b059a74794ca5ad2692509c8fa58e68cf6325998f45 |
| C-lund-2006 | T. Lund, "Stop Counting Samples", AES 121st Convention, San Francisco, 2006 (presentation slides; the convention paper PDF returned HTTP 500) | http://magnetic.beep.pl/Loudness/LUND_ppt_Stop_Counting_Samples.pdf |
| C-benchmark-siau | J. Siau, "Intersample Overs in CD Recordings", Benchmark Media Systems application note (updated 2017-02-10). Vendor source | https://benchmarkmedia.com/blogs/application_notes/intersample-overs-in-cd-recordings |
| C-giannoulis-2013 | D. Giannoulis, M. Massberg, J. D. Reiss, "Parameter Automation in a Dynamic Range Compressor", J. Audio Eng. Soc. 61(10):716–726, 2013 | https://joshreiss.github.io/documents/2013/Giannoulis%20Massberg%20Reiss%20-%20dynamic%20range%20compression%20automation%20-%20JAES%202013.pdf |
| C-giannoulis-2012 | D. Giannoulis, M. Massberg, J. D. Reiss, "Digital Dynamic Range Compressor Design—A Tutorial and Analysis", J. Audio Eng. Soc. 60(6):399–408, 2012 | https://aes.org/publications/elibrary-page/?id=16354 |
| C-mcnally-1984 | G. W. McNally, "Dynamic Range Control of Digital Audio Signals", J. Audio Eng. Soc. 32(5):316–327, 1984 | https://aes.org/publications/elibrary-page/?id=4505 |
| C-signalsmith-2022 | G. Luff, "Designing a straightforward limiter", Signalsmith Audio blog, 2022-04-08. Vendor blog, used as a design lead; its guarantee was verified by computation here | https://signalsmith-audio.co.uk/writing/2022/limiter/ |
| C-sanfilippo-2022 | D. Sanfilippo, "Envelope Following via Cascaded Exponential Smoothers for Low-Distortion Peak Limiting and Maximisation", Proc. Int. Faust Conf. (IFC-22), 2022 | https://zenodo.org/records/6769570/files/i3.pdf?download=1 |
| C-x42-dpl | R. Gareus, x42 Digital Peak Limiter (dpl.lv2, based on F. Adriaensen's DPL-1), documentation page, v7.3 | https://x42-plugins.com/x42/x42-limiter |
| C-libebur128 | libebur128 contributors (GitHub jiixyj/libebur128), `ebur128/ebur128.c` (master): `interp_create` (49-tap Hann-windowed sinc), `ebur128_init_resampler` (4×/2×/none) | https://github.com/jiixyj/libebur128/blob/master/ebur128/ebur128.c |
| C-usb-uac2 | USB-IF, *Universal Serial Bus Device Class Definition for Audio Devices*, Release 2.0 (with errata and ECNs through Apr 2, 2025), §5.2.5.5.1, §5.2.5.7.2 | https://www.usb.org/sites/default/files/Audio2_with_Errata_and_ECN_through_Apr_2_2025.pdf |
| C-glibc-errors | GNU C Library manual 2.43, §19.7 "Errors in Math Functions" | https://sourceware.org/glibc/manual/2.43/html_node/Errors-in-Math-Functions.html |
| C-gladman-2026 | B. Gladman, V. Innocente, J. Mather, K. Ozaki, P. Zimmermann, "Accuracy of Mathematical Functions in Single, Double, Double Extended, and Quadruple Precision", Aug 2026 (HAL hal-03141101) | https://members.loria.fr/PZimmermann/papers/accuracy.pdf |
| C-gcc-fpcontract | GCC manual, "Options That Control Optimization", `-ffp-contract` | https://gcc.gnu.org/onlinedocs/gcc/Optimize-Options.html |
| C-sox-ng-man | sox_ng 14.7 manual page: `-G/--guard`, `gain -h/-r` | https://codeberg.org/sox_ng/sox_ng (the manual page comes with the program) |
| C-vickers-2010 | E. Vickers, "The Loudness War: Background, Speculation and Recommendations", AES 129th Convention, 2010 | https://www.sfxmachine.com/docs/loudnesswar/loudness_war.pdf |

## Reproducible arithmetic

| Key | Full citation | URL |
| --- | --- | --- |
| D-exp | Small C, Rust and Go programs written and run for this survey on a virtual machine (KVM guest on an i9-12900K class processor) | computed here |
| D-n1570 | ISO/IEC JTC1/SC22/WG14 N1570, Committee Draft of C11 (2011-04-12): §5.2.4.2.2, §6.5 ¶8, §7.12.2, §7.12.9, §7.12.13 | https://www.open-std.org/jtc1/sc22/wg14/www/docs/n1570.pdf |
| D-gcc-opt | GCC Online Manual (current), "Options That Control Optimization": -ffp-contract, -fexcess-precision, -ffast-math and components | https://gcc.gnu.org/onlinedocs/gcc/Optimize-Options.html |
| D-gcc14-opt | GCC 14.3.0 / 15.2.0 Manual, Optimize Options (-ffp-contract text) | https://gcc.gnu.org/onlinedocs/gcc-14.3.0/gcc/Optimize-Options.html |
| D-gcc13-opt | GCC 13.4.0 (also 9.5.0, 12.4.0) Manual, Optimize Options (-ffp-contract=on "not implemented") | https://gcc.gnu.org/onlinedocs/gcc-13.4.0/gcc/Optimize-Options.html |
| D-gcc-x86 | GCC Manual, x86 Options: -mfpmath, -mdaz-ftz | https://gcc.gnu.org/onlinedocs/gcc/x86-Options.html |
| D-gcc13 | GCC 13 Release Series, Changes (crtfastmath with -shared; C++ -fexcess-precision) | https://gcc.gnu.org/gcc-13/changes.html |
| D-clang14 | Clang 14.0.0 Release Notes, "Floating Point Support in Clang" | https://releases.llvm.org/14.0.0/tools/clang/docs/ReleaseNotes.html |
| D-clang-um | Clang Compiler User's Manual (current): -ffp-contract, -ffast-math, "A note about crtfastmath.o" | https://clang.llvm.org/docs/UsersManual.html |
| D-go-spec | The Go Programming Language Specification, language version go1.27, "Floating-point operators" | https://go.dev/ref/spec |
| D-go-src | Go 1.26.8 standard library sources `src/math/exp_amd64.go`, `exp_amd64.s`, `sin.go` (local GOROOT) | https://go.dev/src/math/ |
| D-rfc3514 | R. Jung et al., Rust RFC 3514 "Float semantics" | https://rust-lang.github.io/rfcs/3514-float-semantics.html |
| D-rust-f64 | Rust standard library documentation, primitive `f64` (rustdoc 1.100.1) | https://doc.rust-lang.org/std/primitive.f64.html |
| D-rust-ref | The Rust Reference, Operator expressions, numeric casts (float-as-int) | https://doc.rust-lang.org/reference/expressions/operator-expr.html |
| D-rust-libm-readme | rust-lang/compiler-builtins, `libm/README.md` | https://github.com/rust-lang/compiler-builtins/tree/master/libm |
| D-rust-libm-src | rust-lang/compiler-builtins `libm/src/math/{exp,sin,pow,log}.rs` header comments | https://github.com/rust-lang/compiler-builtins/tree/master/libm/src/math |
| D-glibc-news | GNU C Library NEWS, versions 2.27 to 2.43 (GitHub mirror bminor/glibc master, snapshot of 2026-01-20; 2.43 section pre-release) | https://raw.githubusercontent.com/bminor/glibc/master/NEWS |
| D-glibc-news-244 | GNU C Library NEWS, release/2.44/master (2.44.1, 2.44, 2.43 final) | https://sourceware.org/git/?p=glibc.git;a=blob_plain;f=NEWS;hb= |
| D-glibc-manual-errors | The GNU C Library manual, §19.7 "Errors in Math Functions" (latest) | https://sourceware.org/glibc/manual/latest/html_node/Errors-in-Math-Functions.html |
| D-glibc-commit-ulps | glibc commit 3e8814903c "math: Refactor how to use libm-test-ulps" (2025-03-12) | https://github.com/bminor/glibc/commit/3e8814903c584b582740b42fa5fb0ad4e0e480bf |
| D-glibc-ulps-dbl64 | glibc `sysdeps/ieee754/dbl-64/libm-test-ulps` and `flt-32/libm-test-ulps` (master) | https://github.com/bminor/glibc/blob/master/sysdeps/ieee754/dbl-64/libm-test-ulps |
| D-glibc-ulps-241 | glibc 2.41 `sysdeps/x86_64/fpu/libm-test-ulps` and `sysdeps/aarch64/libm-test-ulps` | https://github.com/bminor/glibc/blob/glibc-2.41/sysdeps/x86_64/fpu/libm-test-ulps |
| D-glibc-commits | glibc commits e70c176825 "Add new exp and exp2 implementations", 424c4f60ed "Add new pow implementation", 19a8b9a300 "sin/cos slow paths ..." (S. Nagy, W. Dijkstra, 2018) plus commit dates from the GitHub API | https://github.com/bminor/glibc/commits/master/sysdeps/ieee754/dbl-64 |
| D-glibc-multiarch | glibc `sysdeps/x86_64/fpu/multiarch/` FMA variant file list | https://github.com/bminor/glibc/tree/master/sysdeps/x86_64/fpu/multiarch |
| D-glibc-bz34183 | Sourceware Bugzilla 34183 "fma produces wrong results" (glibc 2.43) | https://sourceware.org/bugzilla/show_bug.cgi?id=34183 |
| D-zimmermann2026 | B. Gladman, V. Innocente, J. Mather, K. Ozaki, P. Zimmermann, "Accuracy of Mathematical Functions in Single, Double, Double Extended, and Quadruple Precision", August 2026 edition (glibc 2.44 etc.); HAL hal-03141101 | https://members.loria.fr/PZimmermann/papers/accuracy.pdf |
| D-coremath-home | The CORE-MATH project home page (integration status, licence) | https://core-math.gitlabpages.inria.fr/ |
| D-coremath-faq | CORE-MATH FAQ | https://core-math.gitlabpages.inria.fr/faq.html |
| D-coremath2022 | A. Sibidanov, P. Zimmermann, S. Glondu, "The CORE-MATH Project", ARITH 2022, pp. 26-34 | https://hal.inria.fr/hal-03721525 |
| D-crlibm-freshports | FreeBSD port math/crlibm (licence LGPL21, version 1.0.b4) | https://www.freshports.org/math/crlibm/ |
| D-musl-copyright | musl COPYRIGHT file | https://git.musl-libc.org/cgit/musl/plain/COPYRIGHT |
| D-openlibm-license | OpenLibm LICENSE.md | https://github.com/JuliaMath/openlibm/blob/master/LICENSE.md |
| D-armor-license | Arm Optimized Routines LICENSE | https://github.com/ARM-software/optimized-routines/blob/master/LICENSE |
| D-armor-math-readme | Arm Optimized Routines `math/README.md` | https://github.com/ARM-software/optimized-routines/blob/master/math/README.md |
| D-arm-fpcr | Arm, AArch64 System Registers, FPCR (official: support.arm.com DDI0595); text read from an XML-derived mirror | https://support.arm.com/documentation/ddi0595/2021-03/AArch64-Registers/FPCR--Floating-point-Control-Register |
| D-intel-sdm | Intel 64 and IA-32 Architectures Software Developer's Manual, Vol. 1, §10.2.3 MXCSR | https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html |
| D-agner | A. Fog, "The microarchitecture of Intel, AMD and VIA CPUs", last updated 2026-05-23 | https://www.agner.org/optimize/microarchitecture.pdf |
| D-monniaux2008 | D. Monniaux, "The pitfalls of verifying floating-point computations", ACM TOPLAS 30(3), 2008; arXiv cs/0701192 | https://arxiv.org/abs/cs/0701192 |
| D-valgrind | Valgrind User Manual, §2 "Limitations" (x86/AMD64 FP and SSE2) | https://valgrind.org/docs/manual/manual-core.html#manual-core.limits |
| D-fftw-faq | FFTW FAQ, Section 3, Q3.8 "FFTW gives different results between runs" | https://www.fftw.org/faq/section3.html |
| D-fftw-planner | FFTW 3.3.11 manual §4.3.2 Planner Flags | https://www.fftw.org/fftw3_doc/Planner-Flags.html |
| D-fpdiff | J. Vanover, X. Deng, C. Rubio-González, "Discovering Discrepancies in Numerical Libraries", ISSTA 2020, doi:10.1145/3395363.3397380 | https://web.cs.ucdavis.edu/~rubio/includes/issta20.pdf |
| D-varity | I. Laguna, "Varity: Quantifying Floating-Point Variations in HPC Systems Through Randomized Testing", IPDPS 2020 (LLNL-CONF-793958) | https://www.osti.gov/servlets/purl/1664653 |
| D-flit2017 | G. Sawaya, M. Bentley, I. Briggs, G. Gopalakrishnan, D. H. Ahn, "FLiT: Cross-Platform Floating-Point Result-Consistency Tester and Workload", IISWC 2017 | https://pruners.github.io/pdf/sawaya_flit_2017.pdf |
| D-flit2019 | M. Bentley, I. Briggs, G. Gopalakrishnan, D. H. Ahn, I. Laguna, G. L. Lee, H. E. Jones, "Multi-Level Analysis of Compiler-Induced Variability and Performance Tradeoffs", HPDC 2019 | https://pruners.github.io/pdf/bentley_flit_2019.pdf |
| D-hypothesis | D. R. MacIver, Z. Hatfield-Dodds et al., "Hypothesis: A new approach to property-based testing", JOSS 4(43):1891, 2019 (cites Claessen & Hughes, QuickCheck, ICFP 2000) | https://doi.org/10.21105/joss.01891 |
| D-brain2015 | M. Brain, C. Tinelli, P. Rümmer, T. Wahl, "An Automatable Formal Semantics for IEEE-754 Floating-Point Arithmetic", ARITH 2015 | https://smt-lib.org/papers/BTRW15.pdf |
| D-smtlib-fp | SMT-LIB, Theory FloatingPoint (version updated 2024-07-21) | https://smt-lib.org/theories-FloatingPoint.shtml |
| D-kleefloat | D. Liew, D. Schemmel, C. Cadar, A. F. Donaldson, R. Zähl, K. Wehrle, "Floating-Point Symbolic Execution: A Case Study in N-Version Programming", ASE 2017 | https://srg.doc.ic.ac.uk/files/papers/klee-n-version-fp-ase-17.pdf |
| D-jfs | D. Liew, C. Cadar, A. F. Donaldson, J. R. Stinnett, "Just Fuzz It: Solving Floating-Point Constraints Using Coverage-Guided Fuzzing", ESEC/FSE 2019, doi:10.1145/3338906.3338921 | https://srg.doc.ic.ac.uk/publications/19-jfs-esecfse.html |
| D-alive2 | N. P. Lopes, J. Lee, C.-K. Hur, Z. Liu, J. Regehr, "Alive2: Bounded Translation Validation for LLVM", PLDI 2021 | https://web.ist.utl.pt/nuno.lopes/pubs/alive2-pldi21.pdf |
| D-alivefp | D. Menendez, S. Nagarakatte, A. Gupta, "Alive-FP: Automated Verification of Floating Point Based Peephole Optimizations in LLVM", SAS 2016 | https://www.cs.rutgers.edu/~santosh.nagarakatte/papers/alive-fp-sas16.pdf |
| D-vellvm-fma | M. Tekriwal, J. Sarracino, "Towards Verified Compilation of Floating-point Optimization in Scientific Computing Programs", arXiv:2509.09019, 2025 | https://arxiv.org/abs/2509.09019 |
| D-claripy | angr documentation, "Solver Engine / claripy" (FPS, FPV, Z3 backend) | https://docs.angr.io/en/latest/advanced-topics/claripy.html |

## Clocking and network transport

| Key | Full citation | URL |
| --- | --- | --- |
| E1-adriaensen2005-dll | F. Adriaensen, "Using a DLL to filter time", Linux Audio Conference 2005 | https://kokkinizita.linuxaudio.org/papers/usingdll.pdf |
| E1-adriaensen2012-adaptresamp | F. Adriaensen, "Controlling adaptive resampling", LAC 2012 (paper and slides) | https://kokkinizita.linuxaudio.org/papers/adapt-resamp.pdf; …/adapt-resamp-pres.pdf |
| E1-linux-usb-endpoint | Linux kernel, `sound/usb/endpoint.c` (USB audio feedback handling) | https://raw.githubusercontent.com/torvalds/linux/master/sound/usb/endpoint.c |
| E1-snapcast-readme | Snapcast README (multiroom sync method) | https://raw.githubusercontent.com/badaix/snapcast/develop/README.md |
| E1-shairport-sync-conf | Shairport Sync sample configuration (interpolation, drift tolerance) | https://raw.githubusercontent.com/mikebrady/shairport-sync/master/scripts/shairport-sync.conf |
| E1-avnu-milan-formats-2.1 | Avnu Alliance, Milan Media Formats interoperability spec rev 2.1 | https://avnu.org/wp-content/uploads/2014/05/Milan-InteropSpec-Formats-2.1.pdf |
| E1-avnu-milan-mediaclocking-2.0 | Avnu Alliance, Milan Media Clocking spec rev 2.0 | https://avnu.org/wp-content/uploads/2014/05/Milan-InteropSpec-MediaClocking-2.0-1.pdf |
| E1-ravenna-aoip-transport-sync | ALC NetworX, "AES67 & SMPTE ST 2110: Transport & Synchronization fundamentals in a nutshell" (2021) | https://www.ravenna-network.com/wp-content/uploads/2021/11/AoIP-Transport-Synchronization-Fundamentals-in-a-Nutshell.pdf |
| E1-aims-aes67-101 | AIMS Alliance, "AES67-101: the basics of AES67" (SMPTE TTC 2018) | https://www.aimsalliance.org/wp-content/uploads/2018/11/AES67-101-the-basics-of-AES67.pdf |
| E1-aes67-practical-guide | ALC NetworX, "AES67 Practical Guide" | https://www.sound4helpdesk.com/downloads/others/AES67_Practical_Guide.pdf |
| E1-aes67-2018-pics | AES, AES67-2018 PICS summary (example vendor filing; form fields) | https://aes.org/wp-content/uploads/2024/05/AES67-2018-PICS-Summary_SOUND4_PULSE_All_3-bands-FMHD-processor.pdf |
| E1-audinate-dante-aes67-st2110 | Audinate, "Interoperability AES67/ST2110 technical dive" (2024) | https://www.getdante.com/wp-content/uploads/2025/02/DanteInteroperabilityAES67ST2110-TechnicalDive-20240212.pdf |
| E1-fosdem2017-aes67-slides | "Open Standards in Pro Audio: AES67", FOSDEM 2017 slides | https://archive.fosdem.org/2017/schedule/event/om_aes67/attachments/slides/1399/export/events/attachments/om_aes67/slides/1399/AES67_Slides.pdf |
| E1-linuxptp-gPTP | linuxptp, `configs/gPTP.cfg` (802.1AS profile) | https://raw.githubusercontent.com/richardcochran/linuxptp/master/configs/gPTP.cfg |
| E1-ieee802-avb-assumptions-2007 | D. Pannell, "Audio Video Bridging (AVB) Assumptions", IEEE 802.1 contribution, 2007 | https://www.ieee802.org/1/files/public/docs2007/avb-pannell-assumptions-0907-v8.pdf |
| E1-ti-src4392 | Texas Instruments, SRC4392 ASRC/transceiver datasheet | https://www.ti.com/lit/ds/symlink/src4392.pdf |
| E1-skyworks-an491-psr | Skyworks (ex-Silicon Labs), AN491 "Power Supply Rejection for Low-Jitter Clocks", rev 0.2, 2021 | https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/application-notes/AN491.pdf |
| E1-dunn-ap-measurement-techniques | J. Dunn, "Measurement Techniques for Digital Audio", Audio Precision App Note 5 (2001–2004), excerpt (6 pp.) | https://www.collinsaudio.com/Prosound_Workshop/Julian%20Dunn_Jitter.pdf |
| E1-archimago2015-lead | Archimago's Musings, "MEASUREMENTS: Computer USB port noise, USB hubs and the 8kHz PHY Microframe Packet Noise", May 2015. **Blog: lead only** | http://archimago.blogspot.com/2015/05/measurements-usb-hubs-and-8khz-phy.html |
| E1-guri2021-lantenna | M. Guri, "LANTENNA: Exfiltrating Data from Air-Gapped Networks via Ethernet Cables Emission", arXiv:2110.00104, 2021 | https://arxiv.org/abs/2110.00104 |
| E1-ti-snla328-eee | Texas Instruments SNLA328, "How to Use Energy Efficient Ethernet (IEEE 802.3az) With TI Ethernet PHYs", 2019 | https://www.ti.com/lit/pdf/snla328 |
| E1-iana-ieee-802-numbers | IANA, IEEE 802 Numbers registry (EtherTypes) | https://www.iana.org/assignments/ieee-802-numbers/ieee-802-numbers.txt |
| E1-rfc9542 | RFC 9542, "IANA Considerations and IETF Protocol and Documentation Usage for IEEE 802 Parameters", 2024 | https://www.rfc-editor.org/rfc/rfc9542.txt |
| E1-linux-if_ether | Linux `include/uapi/linux/if_ether.h` | https://raw.githubusercontent.com/torvalds/linux/master/include/uapi/linux/if_ether.h |
| E1-man-packet7 | Linux man-pages, packet(7) | https://man7.org/linux/man-pages/man7/packet.7.html |
| E1-kernel-packet_mmap | Linux kernel docs, `Documentation/networking/packet_mmap.rst` | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/packet_mmap.rst |
| E1-linux-if_packet | Linux `include/uapi/linux/if_packet.h` | https://raw.githubusercontent.com/torvalds/linux/master/include/uapi/linux/if_packet.h |
| E1-kernel-af_xdp | Linux kernel docs, `Documentation/networking/af_xdp.rst` | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/af_xdp.rst |
| E1-kernel-xsk-tx-metadata | Linux kernel docs, `Documentation/networking/xsk-tx-metadata.rst` | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/xsk-tx-metadata.rst |
| E1-man-tc-etf | Linux man-pages, tc-etf(8) | https://man7.org/linux/man-pages/man8/tc-etf.8.html |
| E1-man-tc-cbs | Linux man-pages, tc-cbs(8) | https://man7.org/linux/man-pages/man8/tc-cbs.8.html |
| E1-tsn-docs-qdiscs | Linux TSN documentation project, "Configuring TSN Qdiscs" | https://tsn.readthedocs.io/qdiscs.html |
| E1-libavtp-avtp-h, E1-libavtp-aaf-src | Avnu libavtp: `include/avtp.h`, `include/avtp_aaf.h`, `src/avtp_aaf.c`, `src/avtp_stream.c` | https://github.com/Avnu/libavtp |
| E1-man-ipv6-7 | Linux man-pages, ipv6(7) | https://man7.org/linux/man-pages/man7/ipv6.7.html |
| E1-man-send2 | Linux man-pages, send(2) | https://man7.org/linux/man-pages/man2/send.2.html |
| E1-rfc4291 | RFC 4291, IPv6 Addressing Architecture | https://www.rfc-editor.org/rfc/rfc4291.txt |
| E1-rfc4007 | RFC 4007, IPv6 Scoped Address Architecture | https://www.rfc-editor.org/rfc/rfc4007.txt |
| E1-rfc3493 | RFC 3493, Basic Socket Interface Extensions for IPv6 | https://www.rfc-editor.org/rfc/rfc3493.txt |
| E1-rfc4861 | RFC 4861, Neighbor Discovery for IPv6 | https://www.rfc-editor.org/rfc/rfc4861.txt |
| E1-rfc4862 | RFC 4862, IPv6 Stateless Address Autoconfiguration | https://www.rfc-editor.org/rfc/rfc4862.txt |
| E1-rfc8200 | RFC 8200, IPv6 Specification | https://www.rfc-editor.org/rfc/rfc8200.txt |
| E1-rfc2675 | RFC 2675, IPv6 Jumbograms | https://www.rfc-editor.org/rfc/rfc2675.txt |
| E1-rfc3550 | RFC 3550, RTP | https://www.rfc-editor.org/rfc/rfc3550.txt |
| E1-rfc4585 | RFC 4585, RTP/AVPF (Generic NACK) | https://www.rfc-editor.org/rfc/rfc4585.txt |
| E1-rfc4588 | RFC 4588, RTP Retransmission Payload Format | https://www.rfc-editor.org/rfc/rfc4588.txt |
| E1-rfc7273 | RFC 7273, RTP Clock Source Signalling | https://www.rfc-editor.org/rfc/rfc7273.txt |
| E1-rpi-cm4-datasheet | Raspberry Pi Ltd, Compute Module 4 datasheet | https://datasheets.raspberrypi.com/cm4/cm4-datasheet.pdf |
| E1-rpi-cm3plus-datasheet | Raspberry Pi Ltd, Compute Module 3+ datasheet | https://datasheets.raspberrypi.com/cm/cm3-plus-datasheet.pdf |
| E1-linux-bcmgenet-h, E1-linux-bcmgenet-c | Linux `drivers/net/ethernet/broadcom/genet/bcmgenet.{h,c}` (mainline) | https://github.com/torvalds/linux/tree/master/drivers/net/ethernet/broadcom/genet |
| E1-rpi-linux-6.18-bcmgenet | Raspberry Pi kernel `rpi-6.18.y` bcmgenet.c (rpi-6.12.y checked too, same result) | https://github.com/raspberrypi/linux/blob/rpi-6.18.y/drivers/net/ethernet/broadcom/genet/bcmgenet.c |
| E1-linux-lan78xx | Linux `drivers/net/usb/lan78xx.c` (MTU 68–9000) | https://raw.githubusercontent.com/torvalds/linux/master/drivers/net/usb/lan78xx.c |
| E1-linux-bcm-phy-ptp | Linux `drivers/net/phy/bcm-phy-ptp.c` | https://raw.githubusercontent.com/torvalds/linux/master/drivers/net/phy/bcm-phy-ptp.c |

## Packet pacing and receiver driver

| Key | Citation | URL |
| --- | --- | --- |
| E2-kdoc-hrtimers | Linux kernel docs, "hrtimers - subsystem for high-resolution kernel timers" (Documentation/timers/hrtimers.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/timers/hrtimers.rst |
| E2-kdoc-highres | Linux kernel docs, "High resolution timers and dynamic ticks design notes" (timers/highres.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/timers/highres.rst |
| E2-kdoc-no_hz | Linux kernel docs, "NO_HZ: Reducing Scheduling-Clock Ticks" (timers/no_hz.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/timers/no_hz.rst |
| E2-kdoc-kernel-parameters | Linux kernel docs, admin-guide/kernel-parameters.txt (tsc=, tsc_early_khz=, idle=, isolcpus=, nohz_full=, rcu_nocbs=, irqaffinity=, threadirqs) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/admin-guide/kernel-parameters.txt |
| E2-man-clock-nanosleep | Linux man-pages, clock_nanosleep(2) | https://man7.org/linux/man-pages/man2/clock_nanosleep.2.html |
| E2-man-pr-set-timerslack | Linux man-pages, PR_SET_TIMERSLACK(2const) | https://man7.org/linux/man-pages/man2/PR_SET_TIMERSLACK.2const.html |
| E2-src-hrtimer | Linux source, kernel/time/hrtimer.c (`__hrtimer_setup`, `__hrtimer_setup_sleeper`, `hrtimer_nanosleep`) | https://raw.githubusercontent.com/torvalds/linux/master/kernel/time/hrtimer.c |
| E2-kdoc-kvm-timekeeping | Linux kernel docs, "Timekeeping Virtualization for X86-Based Architectures" (virt/kvm/x86/timekeeping.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/virt/kvm/x86/timekeeping.rst |
| E2-kdoc-kvm-msr | Linux kernel docs, "KVM-specific MSRs" (virt/kvm/x86/msr.rst, pvclock_vcpu_time_info) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/virt/kvm/x86/msr.rst |
| E2-kdoc-kvm-cpuid | Linux kernel docs, "KVM CPUID bits" (virt/kvm/x86/cpuid.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/virt/kvm/x86/cpuid.rst |
| E2-src-kvmclock | Linux source, arch/x86/kernel/kvmclock.c (rating 400, lowered to 299 with invariant TSC); arch/x86/kernel/tsc.c (TSC rating 300) | https://raw.githubusercontent.com/torvalds/linux/master/arch/x86/kernel/kvmclock.c |
| E2-src-x86-vdso | Linux source, arch/x86/include/asm/vdso/clocksource.h and gettimeofday.h (`vread_pvclock`), kernel 7.0 headers | https://github.com/torvalds/linux/blob/master/arch/x86/include/asm/vdso/gettimeofday.h |
| E2-lwn1033783 | D. Woodhouse, "[PATCH 0/3] Support 'generic' CPUID timing leaf as KVM guest and host", LWN announcement, 2025-08-14 | https://lwn.net/Articles/1033783/ |
| E2-kdoc-abi-sysfs-cpu | Linux kernel docs, ABI sysfs-devices-system-cpu (umwait_control) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/ABI/testing/sysfs-devices-system-cpu |
| E2-kdoc-kvm-halt-polling | Linux kernel docs, "The KVM halt polling system" (virt/kvm/halt-polling.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/virt/kvm/halt-polling.rst |
| E2-kdoc-guest-halt-polling | Linux kernel docs, "Guest halt polling" (virt/guest-halt-polling.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/virt/guest-halt-polling.rst |
| E2-uapi-net-tstamp | Linux UAPI header include/uapi/linux/net_tstamp.h (struct sock_txtime) | https://github.com/torvalds/linux/blob/master/include/uapi/linux/net_tstamp.h |
| E2-man-tc-etf | iproute2 man page tc-etf(8) | https://man7.org/linux/man-pages/man8/tc-etf.8.html |
| E2-man-tc-taprio | iproute2 man page tc-taprio(8) | https://man7.org/linux/man-pages/man8/tc-taprio.8.html |
| E2-man-tc-fq | iproute2 man page tc-fq(8) | https://man7.org/linux/man-pages/man8/tc-fq.8.html |
| E2-src-sch-etf | Linux source, net/sched/sch_etf.c (`validate_input_params`) | https://raw.githubusercontent.com/torvalds/linux/master/net/sched/sch_etf.c |
| E2-src-sch-fq | Linux source, net/sched/sch_fq.c (timer_slack 10 µs, horizon 10 s, tstamp conversion) | https://raw.githubusercontent.com/torvalds/linux/master/net/sched/sch_fq.c |
| E2-tsn-docs-qdiscs | TSN Documentation Project for Linux, "Configuring TSN Qdiscs" | https://tsn.readthedocs.io/qdiscs.html |
| E2-src-igb | Linux source, drivers/net/ethernet/intel/igb/igb_main.c (`igb_offload_txtime`, SR-IOV mac types) | https://raw.githubusercontent.com/torvalds/linux/master/drivers/net/ethernet/intel/igb/igb_main.c |
| E2-src-igc | Linux source, drivers/net/ethernet/intel/igc/igc_main.c (`igc_tx_launchtime`) | https://raw.githubusercontent.com/torvalds/linux/master/drivers/net/ethernet/intel/igc/igc_main.c |
| E2-kempf2025quicpacing | M. Kempf, S. Tietz, B. Jaeger, J. Späth, G. Carle, J. Zirngibl, "QUIC Steps: Evaluating Pacing Strategies in QUIC Implementations", Proc. ACM Netw. 3 (CoNEXT2), Art. 13, June 2025, doi:10.1145/3730985 | https://www.net.in.tum.de/fileadmin/bibtex/publications/papers/kempf2025quicpacing.pdf |
| E2-xue2026keepon | C. Xue et al., "KeepON: Supporting Deterministic Traffic on Standard NICs", USENIX NSDI 2026 | https://www.usenix.org/system/files/nsdi26-xue-chuanyu.pdf |
| E2-kdoc-napi | Linux kernel docs, "NAPI" (networking/napi.rst: busy polling, IRQ suspension, threaded busy poll) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/napi.rst |
| E2-kdoc-sysctl-net | Linux kernel docs, admin-guide/sysctl/net.rst (busy_read, busy_poll) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/admin-guide/sysctl/net.rst |
| E2-kdoc-net-dim | Linux kernel docs, "Net DIM - Generic Network Dynamic Interrupt Moderation" (networking/net_dim.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/net_dim.rst |
| E2-src-bcmgenet | Linux source, drivers/net/ethernet/broadcom/genet/bcmgenet.c (coalescing, timestamps, absence of XDP) | https://raw.githubusercontent.com/torvalds/linux/master/drivers/net/ethernet/broadcom/genet/bcmgenet.c |
| E2-src-bcm-phy-ptp | Linux source, drivers/net/phy/bcm-phy-ptp.c (BCM54210E PTP, PTPv2-only RX stamps) | https://raw.githubusercontent.com/torvalds/linux/master/drivers/net/phy/bcm-phy-ptp.c |
| E2-linaro2023-tsn-vm | T. Akashi, "Network Latency with Time Sensitive Networking on Virtual Machine", Linaro blog, 2023-05-15 (engineering blog; own measurements) | https://www.linaro.org/blog/network-latency-with-time-sensitive-networking-on-virtual-machine/ |
| E2-lpc2024-netvirt-overhead | "Reducing the Overhead of Network Virtualization: Software and Hardware Solutions", Linux Plumbers Conference 2024 slides | https://lpc.events/event/18/contributions/1963/attachments/1477/3127/Reducing%20the%20Overhead%20of%20Network%20Virtualization_%20Software%20and%20Hardware%20Solutions.pdf |
| E2-vanriel2016-rtkvm | R. van Riel, "Real-time KVM from the ground up", LinuxCon NA 2016 slides | http://events17.linuxfoundation.org/sites/events/files/slides/realtimekvm2016_0.pdf |
| E2-eoss2023-rt-virt | J. Altenberg (OSADL), "Evaluation of PREEMPT_RT in virtualized environments", Embedded Open Source Summit 2023 slides | https://web.archive.org/web/2024/https://static.sched.com/hosted_files/eoss2023/51/preempt_rt_virtualization.pdf |
| E2-kiszka2011-rtkvm | J. Kiszka, "Using KVM as a Real-Time Hypervisor", KVM Forum 2011 slides | https://www.linux-kvm.org/images/0/03/KVM-Forum-2011-RT-KVM.pdf |
| E2-wang2020-pasj-rpi-rt | D. Wang et al., "Real time capability test on the Raspberry Pi ...", PASJ 2020 (KEK) | http://www-linac.kek.jp/linac-paper/2020/pasj2020/pasj20-wang-thpp21.pdf |
| E2-dewit2024-ospert | W. Dewit, A. Paolillo, J. Goossens, "A Preliminary Assessment of the real-time capabilities of Real-Time Linux on Raspberry Pi 5", OSPERT 2024 | https://antonio.paolillo.be/publications/workshops/ecrtsOspert2024_dewit_rtlinux_paper.pdf |
| E2-src-netdevice-h | Linux header include/linux/netdevice.h (struct packet_type), kernel 7.0 | https://github.com/torvalds/linux/blob/master/include/linux/netdevice.h |
| E2-src-net-core-dev | Linux source, net/core/dev.c (`dev_add_pack`, `dev_remove_pack`, `ptype_head`, `deliver_skb`) | https://raw.githubusercontent.com/torvalds/linux/master/net/core/dev.c |
| E2-src-skbuff-h | Linux header include/linux/skbuff.h (`pskb_may_pull`, `skb_shared`, `skb_share_check`, `consume_skb`), kernel 7.0 | https://github.com/torvalds/linux/blob/master/include/linux/skbuff.h |
| E2-src-net-core-skbuff | Linux source, net/core/skbuff.c (`consume_skb` kernel-doc) | https://raw.githubusercontent.com/torvalds/linux/master/net/core/skbuff.c |
| E2-kdoc-skbuff | Linux kernel docs, networking/skbuff.rst (index into sk_buff kernel-doc) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/skbuff.rst |
| E2-kdoc-hacking | Linux kernel docs, "Unreliable Guide To Hacking The Linux Kernel" (kernel-hacking/hacking.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/kernel-hacking/hacking.rst |
| E2-kdoc-locking | Linux kernel docs, "Unreliable Guide To Locking" (kernel-hacking/locking.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/kernel-hacking/locking.rst |
| E2-kdoc-whatisRCU | Linux kernel docs, "What is RCU?" (RCU/whatisRCU.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/RCU/whatisRCU.rst |
| E2-src-kfifo-h | Linux header include/linux/kfifo.h, kernel 7.0 | https://github.com/torvalds/linux/blob/master/include/linux/kfifo.h |
| E2-kdoc-circular-buffers | Linux kernel docs, "Circular Buffers" (core-api/circular-buffers.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/core-api/circular-buffers.rst |
| E2-kdoc-memory-barriers | Linux kernel docs, memory-barriers.txt | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/memory-barriers.txt |
| E2-kdoc-packet-mmap | Linux kernel docs, "Packet MMAP" (networking/packet_mmap.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/packet_mmap.rst |
| E2-kdoc-af-xdp | Linux kernel docs, "AF_XDP" (networking/af_xdp.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/af_xdp.rst |
| E2-lkml-bcmgenet-xdp-v1 | J. Kicinski reply quoting N. Buchwitz, "[PATCH net-next 0/6] net: bcmgenet: add XDP support", LKML, 2026-03-14 | https://lkml.iu.edu/2603.1/13392.html |
| E2-netdev-bcmgenet-xdp-v7 | N. Buchwitz, "[PATCH net-next v7 5/7] net: bcmgenet: add XDP_REDIRECT and ndo_xdp_xmit support", netdev, 2026-04-16 | https://lists.openwall.net/netdev/2026/04/16/54 |
| E2-kdoc-io_uring-zcrx | Linux kernel docs, "io_uring zero copy Rx" (networking/iou-zcrx.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/iou-zcrx.rst |
| E2-kdoc-ioctl | Linux kernel docs, "ioctl based interfaces" (driver-api/ioctl.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/driver-api/ioctl.rst |
| E2-src-ioctl-h | Linux UAPI header include/uapi/asm-generic/ioctl.h, kernel 7.0 | https://github.com/torvalds/linux/blob/master/include/uapi/asm-generic/ioctl.h |
| E2-kdoc-ioctl-number | Linux kernel docs, "Ioctl Numbers" (userspace-api/ioctl/ioctl-number.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/userspace-api/ioctl/ioctl-number.rst |
| E2-kdoc-netlink-intro | Linux kernel docs, "Introduction to Netlink" (userspace-api/netlink/intro.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/userspace-api/netlink/intro.rst |
| E2-kdoc-sysfs | Linux kernel docs, "sysfs - The filesystem for exporting kernel objects" (filesystems/sysfs.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/filesystems/sysfs.rst |
| E2-kdoc-writing-alsa-driver | Linux kernel docs, "Writing an ALSA Driver" (sound/kernel-api/writing-an-alsa-driver.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/sound/kernel-api/writing-an-alsa-driver.rst |
| E2-src-sound-pcm-h | Linux header include/sound/pcm.h (`snd_pcm_kernel_ioctl`, `snd_pcm_kernel_write`), kernel 7.0 | https://github.com/torvalds/linux/blob/master/include/sound/pcm.h |
| E2-kdoc-deprecated | Linux kernel docs, "Deprecated Interfaces, Language Features, Attributes, and Conventions" (process/deprecated.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/process/deprecated.rst |
| E2-kdoc-kbuild-modules | Linux kernel docs, "Building External Modules" (kbuild/modules.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/kbuild/modules.rst |
| E2-kdoc-module-signing | Linux kernel docs, "Kernel module signing facility" (admin-guide/module-signing.rst) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/admin-guide/module-signing.rst |
| E2-yocto-kernel-dev-common | Yocto Project Linux Kernel Development Manual, "Common Tasks" §2.10 Working with Out-of-Tree Modules | https://docs.yoctoproject.org/kernel-dev/common.html |
| E2-oe-core-patch-modsign-resign | M. Yang, "[v2] kernel-module-split: fix re-signing of modules built in a subdirectory", OE-Core patchwork, 2026-11-27 (under review) | https://patchwork.yoctoproject.org/project/oe-core/patch/20261127084231.1188128-1-mark.yang@lge.com/ |

## Real-time Linux and virtual machines

| Key | Citation | URL |
| --- | --- | --- |
| F-kdoc-rt-theory | Siewior, S. A., "Theory of operation", Linux kernel docs, core-api/real-time (v7.4-rc5) | https://github.com/torvalds/linux/blob/master/Documentation/core-api/real-time/theory.rst |
| F-kdoc-rt-differences | Siewior, "How realtime kernels differ" | https://github.com/torvalds/linux/blob/master/Documentation/core-api/real-time/differences.rst |
| F-kdoc-rt-hardware | Siewior, "Considering hardware" | https://github.com/torvalds/linux/blob/master/Documentation/core-api/real-time/hardware.rst |
| F-kdoc-rt-kconfig | "Real-Time Kernel configuration", kernel docs | https://github.com/torvalds/linux/blob/master/Documentation/core-api/real-time/kernel-configuration.rst |
| F-kconfig-preempt | kernel/Kconfig.preempt (v7.4-rc5) | https://github.com/torvalds/linux/blob/master/kernel/Kconfig.preempt |
| F-src-kconfig-arch | arch/{x86,arm64,riscv,loongarch,arm,powerpc,s390}/Kconfig, grep ARCH_SUPPORTS_RT | https://github.com/torvalds/linux/tree/master/arch |
| F-lwn-989212 | Corbet, J., "The realtime preemption end game — for real this time", LWN, 2024-09-06 | https://lwn.net/Articles/989212/ |
| F-kn612 | Kernelnewbies, "Linux 6.12" | https://kernelnewbies.org/Linux_6.12 |
| F-commit-5f6bd380 | Zijlstra, P., "sched/rt: Remove default bandwidth control", commit 5f6bd380c7bd | https://github.com/torvalds/linux/commit/5f6bd380c7bdbe10f7b4e8ddcceed60ce0714c6d |
| F-src-deadline | kernel/sched/deadline.c (v7.4-rc5), sched_init_dl_servers() | https://github.com/torvalds/linux/blob/master/kernel/sched/deadline.c |
| F-src-debug | kernel/sched/debug.c (fair_server debugfs) | https://github.com/torvalds/linux/blob/master/kernel/sched/debug.c |
| F-kdoc-sched-rt-group | "Real-Time group scheduling", kernel docs | https://github.com/torvalds/linux/blob/master/Documentation/scheduler/sched-rt-group.rst |
| F-kdoc-sched-deadline | "Deadline Task Scheduling", kernel docs | https://github.com/torvalds/linux/blob/master/Documentation/scheduler/sched-deadline.rst |
| F-man-sched7 | sched(7), Linux man-pages | https://man7.org/linux/man-pages/man7/sched.7.html |
| F-kdoc-kparams | admin-guide/kernel-parameters.txt (v7.4-rc5) | https://github.com/torvalds/linux/blob/master/Documentation/admin-guide/kernel-parameters.txt |
| F-kdoc-cpu-isolation | "CPU Isolation", admin-guide | https://github.com/torvalds/linux/blob/master/Documentation/admin-guide/cpu-isolation.rst |
| F-src-isolation | kernel/sched/isolation.c and include/linux/sched/isolation.h | https://github.com/torvalds/linux/blob/master/kernel/sched/isolation.c |
| F-kdoc-cgroup-v2 | "Control Group v2", cpuset section | https://github.com/torvalds/linux/blob/master/Documentation/admin-guide/cgroup-v2.rst |
| F-kdoc-nohz | "NO_HZ: Reducing Scheduling-Clock Ticks" | https://github.com/torvalds/linux/blob/master/Documentation/timers/no_hz.rst |
| F-kdoc-irq-affinity | "SMP IRQ affinity" | https://github.com/torvalds/linux/blob/master/Documentation/core-api/irq/irq-affinity.rst |
| F-kdoc-timerlat | "Timerlat tracer" | https://github.com/torvalds/linux/blob/master/Documentation/trace/timerlat-tracer.rst |
| F-kdoc-osnoise | "OSNOISE Tracer" | https://github.com/torvalds/linux/blob/master/Documentation/trace/osnoise-tracer.rst |
| F-kdoc-rtla-timerlat | rtla-timerlat-top(1) and common_timerlat_options | https://github.com/torvalds/linux/blob/master/Documentation/tools/rtla/rtla-timerlat-top.rst |
| F-rowand2013 | Rowand, F., "Using and Understanding the Real-Time Cyclictest Benchmark", ELC 2013 slides | https://events.static.linuxfound.org/sites/events/files/slides/cyclictest.pdf |
| F-osadl-plots | OSADL, "Latency plots", QA Farm Real-time | https://www.osadl.org/Latency-plots.latency-plots.0.html |
| F-rhel10-host | Red Hat, RHEL for Real Time 10, "Prepare a real-time virtualization host" | https://docs.redhat.com/documentation/red_hat_enterprise_linux_for_real_time/10/deploy-prepare_host_rt_virtualization |
| F-rhel10-verify | Red Hat, RHEL for Real Time 10, "Verify and stress-test the host environment" | https://docs.redhat.com/documentation/red_hat_enterprise_linux_for_real_time/10/deploy-verify_stress_test_host |
| F-rhel10-guest | Red Hat, RHEL for Real Time 10, "Configure real-time virtual machines" | https://docs.redhat.com/en/documentation/red_hat_enterprise_linux_for_real_time/10/deploy-configure_rt_guest |
| F-man-mlock | mlock(2), Linux man-pages | https://man7.org/linux/man-pages/man2/mlock.2.html |
| F-man-mallopt | mallopt(3), Linux man-pages | https://man7.org/linux/man-pages/man3/mallopt.3.html |
| F-bootlin-rt | Bootlin, "Understanding Linux real-time with PREEMPT_RT" training slides (pre-faulting, memory management) | https://bootlin.com/doc/training/preempt-rt/preempt-rt-slides.pdf |
| F-kdoc-sysctl-vm | admin-guide/sysctl/vm.rst (compact_unevictable_allowed) | https://github.com/torvalds/linux/blob/master/Documentation/admin-guide/sysctl/vm.rst |
| F-kdoc-hugetlb | "HugeTLB Pages", admin-guide/mm | https://github.com/torvalds/linux/blob/master/Documentation/admin-guide/mm/hugetlbpage.rst |
| F-kdoc-thp | "Transparent Hugepage Support", admin-guide/mm | https://github.com/torvalds/linux/blob/master/Documentation/admin-guide/mm/transhuge.rst |
| F-intel-optref | Intel, "Intel 64 and IA-32 Architectures Optimization Reference Manual", 248966-048 (Golden Cove §2.3.1.1; Ice Lake TLB Table 2-8) | https://cdrdv2-public.intel.com/779559/355308-Software-Optimization-Manual-048-Changes-Doc-2.pdf |
| F-bhargava2008 | Bhargava, R., Serebrin, B., Spadini, F., Manne, S., "Accelerating two-dimensional page walks for virtualized systems", ASPLOS 2008, doi:10.1145/1346281.1346286 | https://pages.cs.wisc.edu/~remzi/Classes/838/Spring2013/Papers/p26-bhargava.pdf |
| F-kdoc-initramfs | "Ramfs, rootfs and initramfs", filesystems docs | https://github.com/torvalds/linux/blob/master/Documentation/filesystems/ramfs-rootfs-initramfs.rst |
| F-intel-ark | Intel, "Intel Core i9-12900K Processor – Specifications" (ark) | https://www.intel.com/content/www/us/en/products/sku/134599/intel-core-i912900k-processor-30m-cache-up-to-5-20-ghz/specifications.html |
| F-kdoc-hfi | "Hardware-Feedback Interface for scheduling on Intel Hardware" | https://github.com/torvalds/linux/blob/master/Documentation/arch/x86/intel-hfi.rst |
| F-src-intel-hfi | drivers/thermal/intel/intel_hfi.c (v7.4-rc5) | https://github.com/torvalds/linux/blob/master/drivers/thermal/intel/intel_hfi.c |
| F-src-kvm-pmu | arch/x86/kvm/pmu.c (hybrid vPMU disable) | https://github.com/torvalds/linux/blob/master/arch/x86/kvm/pmu.c |
| F-kdoc-abi-cpu | Documentation/ABI/stable/sysfs-devices-system-cpu (topology/core_cpus_list) | https://github.com/torvalds/linux/blob/master/Documentation/ABI/stable/sysfs-devices-system-cpu |
| F-kdoc-halt-polling | "The KVM halt polling system" | https://github.com/torvalds/linux/blob/master/Documentation/virt/kvm/halt-polling.rst |
| F-src-kvm-host-h | arch/x86/include/asm/kvm_host.h (KVM_HALT_POLL_NS_DEFAULT 200000) | https://github.com/torvalds/linux/blob/master/arch/x86/include/asm/kvm_host.h |
| F-kdoc-guest-haltpoll | "Guest halt polling" | https://github.com/torvalds/linux/blob/master/Documentation/virt/guest-halt-polling.rst |
| F-src-cpuidle-haltpoll | drivers/cpuidle/cpuidle-haltpoll.c | https://github.com/torvalds/linux/blob/master/drivers/cpuidle/cpuidle-haltpoll.c |
| F-src-guest-kvm | arch/x86/kernel/kvm.c (guest side: hints, PV spinlocks, poll control) | https://github.com/torvalds/linux/blob/master/arch/x86/kernel/kvm.c |
| F-src-kvmclock | arch/x86/kernel/kvmclock.c (rating 299 with invariant TSC) | https://github.com/torvalds/linux/blob/master/arch/x86/kernel/kvmclock.c |
| F-kdoc-kvm-cpuid | "KVM CPUID bits" | https://github.com/torvalds/linux/blob/master/Documentation/virt/kvm/x86/cpuid.rst |
| F-kdoc-kvm-msr | "KVM-specific MSRs" | https://github.com/torvalds/linux/blob/master/Documentation/virt/kvm/x86/msr.rst |
| F-src-vmx | arch/x86/kvm/vmx/vmx.c (module params enable_apicv, enable_ipiv, enable_device_posted_irqs, preemption_timer, ple_gap) | https://github.com/torvalds/linux/blob/master/arch/x86/kvm/vmx/vmx.c |
| F-qemu-cpu | QEMU target/i386/cpu.c (feature names, invtsc unmigratable) | https://github.com/qemu/qemu/blob/master/target/i386/cpu.c |
| F-qemu-kvm | QEMU target/i386/kvm/kvm.c (invtsc migration blocker) | https://github.com/qemu/qemu/blob/master/target/i386/kvm/kvm.c |
| F-qemu-qapi-machine | QEMU qapi/machine.json (query-cpus-fast thread-id) | https://github.com/qemu/qemu/blob/master/qapi/machine.json |
| F-pve-qm | Proxmox VE docs, qm.adoc (affinity, CPU types) | https://git.proxmox.com/?p=pve-docs.git;a=blob_plain;f=qm.adoc;hb=HEAD |
| F-pve-qemuserver | Proxmox qemu-server src/PVE/QemuServer.pm (affinity via taskset; hugepages; hookscript) | https://git.proxmox.com/?p=qemu-server.git;a=blob_plain;f=src/PVE/QemuServer.pm;hb=HEAD |
| F-pve-cpuconfig | Proxmox qemu-server src/PVE/QemuServer/CPUConfig.pm | https://git.proxmox.com/?p=qemu-server.git;a=blob_plain;f=src/PVE/QemuServer/CPUConfig.pm;hb=HEAD |
| F-pve-cpuflags | Proxmox qemu-server src/PVE/QemuServer/CPUFlags.pm | https://git.proxmox.com/?p=qemu-server.git;a=blob_plain;f=src/PVE/QemuServer/CPUFlags.pm;hb=HEAD |
| F-pve-cpu-models | Proxmox VE docs, cpu-models.conf(5) | https://git.proxmox.com/?p=pve-docs.git;a=blob_plain;f=cpu-models.conf.adoc;hb=HEAD |
| F-tuned-realtime | tuned profile `realtime` | https://github.com/redhat-performance/tuned/blob/master/profiles/realtime/tuned.conf |
| F-tuned-rvh | tuned profiles `realtime-virtual-host` (tuned.conf, script.sh) and `realtime-virtual-guest`, plus tuned `functions` (setup_kvm_mod_low_latency) | https://github.com/redhat-performance/tuned/tree/master/profiles/realtime-virtual-host |
| F-tuned-netlat | tuned profiles `network-latency` and `latency-performance` | https://github.com/redhat-performance/tuned/blob/master/profiles/network-latency/tuned.conf |
| F-vtd-spec | Intel, "Intel Virtualization Technology for Directed I/O Architecture Specification", rev 4.1, 2023 (§2.5.3, §5.2) | https://cdrdv2-public.intel.com/774206/vt-directed-io-spec%20.pdf |
| F-kiszka2009 | Kiszka, J., "Towards Linux as a Real-Time Hypervisor", 11th Real-Time Linux Workshop (RTLWS11), 2009 | https://lwn.net/lwn/images/conf/rtlws11/papers/proc/p18.pdf |
| F-vanriel2016 | van Riel, R., "Real-time KVM from the ground up", LinuxCon NA 2016 slides | http://events17.linuxfoundation.org/sites/events/files/slides/realtimekvm2016_0.pdf |
| F-altenberg2023 | Altenberg, J. (OSADL), "Evaluation of PREEMPT_RT in virtualized environments", Embedded Open Source Summit 2023 slides | https://web.archive.org/web/2024/https://static.sched.com/hosted_files/eoss2023/51/preempt_rt_virtualization.pdf |
| F-intel-eci-rt-vms | Intel, ECI 3.3 docs, "Real-Time VMs using KVM" | https://eci.intel.com/docs/3.3/development/tutorials/enable-rt-vms.html |

## USB audio, ALSA, Raspberry Pi

| Key | Full citation | URL |
| --- | --- | --- |
| G-usb20 | Universal Serial Bus Specification, Revision 2.0, USB-IF, 27 Apr 2000 (§5.6.4, §5.12.4.2–3, §9.6.6, Tables 5-5, 9-14) | https://www.usb.org/document-library/usb-20-specification (copy read: https://eater.net/downloads/usb_20.pdf) |
| G-uac2 | USB Device Class Definition for Audio Devices, Release 2.0, with Errata and ECN through April 2, 2025, USB-IF | https://www.usb.org/sites/default/files/Audio2_with_Errata_and_ECN_through_Apr_2_2025.pdf |
| G-dop11 | A. Koch, A. McHarg, G. Rankin, M. Jurewicz et al., "DoP open Standard: Method for transferring DSD Audio over PCM Frames", v1.1, 2012-03-30 | https://dsd-guide.com/sites/default/files/white-papers/DoP_openStandard_1v1.pdf |
| G-xua-sync | XMOS, lib_xua v5.5.0 user guide, "Synchronisation" | https://www.xmos.com/documentation/XM-012296-UG/html/doc/rst/opt_sync.html |
| G-xua-dsd | XMOS, lib_xua v5.5.0, "Direct Stream Digital (DSD)" | https://www.xmos.com/documentation/XM-012296-UG/html/doc/rst/opt_dsd.html |
| G-xua-formats | XMOS, lib_xua v5.5.0, "Audio stream formats" | https://www.xmos.com/documentation/XM-012296-UG/html/doc/rst/opt_audio_formats.html |
| G-xua-ep | XMOS, lib_xua v5.5.0, "Audio endpoints (Endpoint Buffer and Decoupler)" incl. "Asynchronous feedback", "USB rate control" | https://www.xmos.com/documentation/XM-012296-UG/html/doc/rst/sw_ep0.html |
| G-xua-clk | XMOS, lib_xua v5.5.0, "External clock recovery (Clock Gen)" | https://www.xmos.com/documentation/XM-012296-UG/html/doc/rst/sw_clocking.html |
| G-xua-chan | XMOS, lib_xua v5.5.0, "Channel counts and sample rates" | https://www.xmos.com/documentation/XM-012296-UG/html/doc/rst/opt_channels.html |
| G-xmos-drv | XMOS, "USB Audio Driver Support" | https://www.xmos.com/software/usb-audio/driver-support/ |
| G-thesycon | Thesycon, "USB Audio 2.0 Class Driver for Windows 10 and 11" (TUSBAudio) | https://www.thesycon.de/eng/usb_audiodriver.shtml |
| G-lx-endpoint | Linux kernel, sound/usb/endpoint.c (torvalds/linux master) | https://github.com/torvalds/linux/blob/master/sound/usb/endpoint.c |
| G-lx-pcm | Linux kernel, sound/usb/pcm.c | https://github.com/torvalds/linux/blob/master/sound/usb/pcm.c |
| G-lx-implicit | Linux kernel, sound/usb/implicit.c | https://github.com/torvalds/linux/blob/master/sound/usb/implicit.c |
| G-lx-card | Linux kernel, sound/usb/card.c (module parameters) | https://github.com/torvalds/linux/blob/master/sound/usb/card.c |
| G-lx-cardh | Linux kernel, sound/usb/card.h (MAX_PACKS, MAX_URBS, MAX_QUEUE) | https://github.com/torvalds/linux/blob/master/sound/usb/card.h |
| G-lx-format | Linux kernel, sound/usb/format.c | https://github.com/torvalds/linux/blob/master/sound/usb/format.c |
| G-lx-proc | Linux kernel, sound/usb/proc.c | https://github.com/torvalds/linux/blob/master/sound/usb/proc.c |
| G-lx-stream | Linux kernel, sound/usb/stream.c | https://github.com/torvalds/linux/blob/master/sound/usb/stream.c |
| G-lx-usbcore | Linux kernel, drivers/usb/core/usb.c (`usb_endpoint_max_periodic_payload`) | https://github.com/torvalds/linux/blob/master/drivers/usb/core/usb.c |
| G-lx-asound | Linux kernel, include/uapi/sound/asound.h | https://github.com/torvalds/linux/blob/master/include/uapi/sound/asound.h |
| G-lx-corepcm | Linux kernel, sound/core/pcm.c (proc hw_params/sw_params/status) | https://github.com/torvalds/linux/blob/master/sound/core/pcm.c |
| G-lx-alsaconf | Linux kernel docs, Documentation/sound/alsa-configuration.rst ("Module snd-usb-audio") | https://github.com/torvalds/linux/blob/master/Documentation/sound/alsa-configuration.rst |
| G-lx-tstamp | Linux kernel docs, Documentation/sound/designs/timestamping.rst | https://github.com/torvalds/linux/blob/master/Documentation/sound/designs/timestamping.rst |
| G-lx-procfile | Linux kernel docs, Documentation/sound/designs/procfile.rst | https://github.com/torvalds/linux/blob/master/Documentation/sound/designs/procfile.rst |
| G-lx-initramfs | Linux kernel docs, Documentation/filesystems/ramfs-rootfs-initramfs.rst | https://github.com/torvalds/linux/blob/master/Documentation/filesystems/ramfs-rootfs-initramfs.rst |
| G-iwai2021 | T. Iwai, "[PATCH 8/9] ALSA: usb-audio: Improved lowlatency playback support", alsa-devel, 2021-09-29 | https://mailman.alsa-project.org/pipermail/alsa-devel/2021-September/190303.html |
| G-pull515 | T. Iwai, "[GIT PULL] sound updates for 5.15-rc1", LKML, 2021-09-01 | https://lkml.iu.edu/hypermail/linux/kernel/2109.0/00326.html |
| G-alsalib-pcm | ALSA project, alsa-lib documentation, "PCM (digital audio) interface" | https://www.alsa-project.org/alsa-doc/alsa-lib/pcm.html |
| G-alsalib-src | alsa-lib, src/pcm/pcm.c (doc comments for snd_pcm_delay, htimestamp, set_rate_resample, recover, set_params) | https://github.com/alsa-project/alsa-lib/blob/master/src/pcm/pcm.c |
| G-cm4-ds | Raspberry Pi Ltd, "Raspberry Pi Compute Module 4 Datasheet" | https://datasheets.raspberrypi.com/cm4/cm4-datasheet.pdf |
| G-cm3p-ds | Raspberry Pi Ltd, "Raspberry Pi Compute Module 3+ Datasheet" | https://datasheets.raspberrypi.com/cm/cm3-plus-datasheet.pdf |
| G-cm4io-ds | Raspberry Pi Ltd, "Raspberry Pi Compute Module 4 IO Board Datasheet" | https://datasheets.raspberrypi.com/cm4io/cm4io-datasheet.pdf |
| G-rpi-eeprom | Raspberry Pi documentation, "Raspberry Pi bootloader configuration" (eeprom-bootloader.adoc) | https://github.com/raspberrypi/documentation/blob/master/documentation/asciidoc/computers/raspberry-pi/eeprom-bootloader.adoc |
| G-rpi-booteeprom | Raspberry Pi documentation, boot-eeprom.adoc (A/B bootloader updates) | https://github.com/raspberrypi/documentation/blob/master/documentation/asciidoc/computers/raspberry-pi/boot-eeprom.adoc |
| G-rpi-bootflow | Raspberry Pi documentation, bootflow-eeprom.adoc ("Fail-safe OS updates (tryboot)") | https://github.com/raspberrypi/documentation/blob/master/documentation/asciidoc/computers/raspberry-pi/bootflow-eeprom.adoc |
| G-rpi-autoboot | Raspberry Pi documentation, config_txt/autoboot.adoc | https://github.com/raspberrypi/documentation/blob/master/documentation/asciidoc/computers/config_txt/autoboot.adoc |
| G-rpi-cfgboot | Raspberry Pi documentation, config_txt/boot.adoc (`otg_mode`) | https://github.com/raspberrypi/documentation/blob/master/documentation/asciidoc/computers/config_txt/boot.adoc |
| G-rpi-cmboot | Raspberry Pi documentation, compute-module/cm-bootloader.adoc | https://github.com/raspberrypi/documentation/blob/master/documentation/asciidoc/computers/compute-module/cm-bootloader.adoc |
| G-rpi-usb | Raspberry Pi documentation, usb-bus-on-raspberry-pi.adoc | https://github.com/raspberrypi/documentation/blob/master/documentation/asciidoc/computers/raspberry-pi/usb-bus-on-raspberry-pi.adoc |
| G-rpl-fiq | raspberrypi/linux rpi-6.12.y, drivers/usb/host/dwc_otg/dwc_otg_fiq_fsm.c (J. Bell, 2013) | https://github.com/raspberrypi/linux/blob/rpi-6.12.y/drivers/usb/host/dwc_otg/dwc_otg_fiq_fsm.c |
| G-rpl-dwcdrv | raspberrypi/linux rpi-6.12.y, drivers/usb/host/dwc_otg/dwc_otg_driver.c | https://github.com/raspberrypi/linux/blob/rpi-6.12.y/drivers/usb/host/dwc_otg/dwc_otg_driver.c |
| G-rpl-rtdefconfig | raspberrypi/linux rpi-6.12.y, arch/arm64/configs/bcm2711_rt_defconfig | https://github.com/raspberrypi/linux/blob/rpi-6.12.y/arch/arm64/configs/bcm2711_rt_defconfig |
| G-rpl-overlays | raspberrypi/linux rpi-6.12.y, arch/arm/boot/dts/overlays/README (dwc2, dwc-otg) | https://github.com/raspberrypi/linux/blob/rpi-6.12.y/arch/arm/boot/dts/overlays/README |
| G-lan9514 | Microchip, "LAN9514/LAN9514i USB 2.0 Hub and 10/100 Ethernet Controller", data brief | https://ww1.microchip.com/downloads/en/DeviceDoc/9514db.pdf |
| G-pcm1704 | Burr-Brown/Texas Instruments, "PCM1704: 24-Bit, 96kHz BiCMOS Sign-Magnitude Digital-to-Analog Converter", datasheet | https://datasheet.sisoog.com/PCM1704/file/zmedia/pdf/Data%20Sheets/Texas%20Instruments%20PDFs/PCM1704.pdf (original: https://www.ti.com/lit/ds/symlink/pcm1704.pdf, refused automated download) |
| G-ti-dacac | Texas Instruments Precision Labs, "AC Specifications" for precision DACs (settling, glitch, noise), slide transcript | https://www.ti.com/content/dam/videos/external-videos/en-us/1/3816841626001/4521609302001.mp4/subassets/Precision-DAC-AC-Specs.pdf |
| G-psaudio-pst | PS Audio, "PerfectWave SACD Transport" owner's manual, Rev B, 2020 (I2S over HDMI section) | https://audio-connexion.com/product_images/downloads/PS-AUDIO-SACD_edcec9d3-f4ff-487d-a3a0-aabd3e2140ed.pdf |
| G-pi2aes | Pi2Design, "PI2AES Pro Audio Shield" datasheet P3.2 | https://www.pi2design.com/uploads/4/8/5/3/48531975/visio-pi2aes_datasheet_p3.2_1.pdf |
| G-hifiexpress-lead | Hifi-express blog, "I2S via HDMI Explained: Pinouts, Setup & Why It Beats USB", 2026-07-28 (LEAD ONLY, retailer blog) | https://www.hifi-express.com/blogs/news/i2s-hdmi-audio-pinout-guide-vs-usb |
| G-rugix-lead | Rugix, "How Robust OTA Updates Work on Raspberry Pi", 2026-07-14 (LEAD ONLY, vendor blog) | https://rugix.org/blog/raspberry-pi-ota-updates/ |
| G-phoronix-lead | Phoronix, "Real-Time PREEMPT_RT Support Merged For Linux 6.12", 2024-09-20 (LEAD ONLY; search snippet, page not read) | https://www.phoronix.com/news/Linux-6.12-Does-Real-Time |
| G-r2rcomp-lead | Secrets of Home Theater and High Fidelity, "Digital-to-Analog Converters (DACs) and How they Work" (LEAD ONLY; search snippet quoting a compensating R-2R ladder) | https://hometheaterhifi.com/30th-anniversary/looking-back/introduction-to-dac-boxes/ |

## System images and measurement

| Key | Full citation | URL |
| --- | --- | --- |
| H-kernel-repro | Linux kernel documentation, "Reproducible builds" (Kbuild), docs for 7.4.0-rc5 | https://docs.kernel.org/kbuild/reproducible-builds.html |
| H-yocto-repro | Yocto Project Test Environment Manual, §6 "Reproducible Builds" (6.1-tip) | https://docs.yoctoproject.org/test-manual/reproducible-builds.html |
| H-yocto-repro-results | Yocto Project, "Reproducible Build Results" (OE-Core summary, run 20261130) | https://www.yoctoproject.org/reproducible-build-results/ |
| H-yocto-mig40 | Yocto Project migration guide 4.0, "Reproducible as standard" | https://git.yoctoproject.org/yocto-docs/plain/documentation/migration-guides/migration-4.0.rst |
| H-oe-reproducible-py | openembedded-core master, meta/lib/oe/reproducible.py | https://raw.githubusercontent.com/openembedded/openembedded-core/master/meta/lib/oe/reproducible.py |
| H-oecore-excerpts | openembedded-core master: bitbake.conf, kernel.bbclass, kernel-arch.bbclass, create-spdx.bbclass (grep excerpts) | https://github.com/openembedded/openembedded-core/tree/master/meta |
| H-oecore-linux-yocto-rt | openembedded-core master, meta/recipes-kernel/linux/linux-yocto-rt_7.2.bb | https://raw.githubusercontent.com/openembedded/openembedded-core/master/meta/recipes-kernel/linux/linux-yocto-rt_7.2.bb |
| H-yocto-sbom | Yocto Project Development Tasks Manual, §37 "Creating a Software Bill of Materials" | https://docs.yoctoproject.org/dev-manual/sbom.html |
| H-yocto-rorootfs | Yocto Project Security Manual, §5 "Creating a Read-Only Root Filesystem" | https://docs.yoctoproject.org/security-manual/read-only-rootfs.html |
| H-yocto-classes | Yocto Project Reference Manual, Classes (§6.27 create-spdx, §6.95 overlayfs-etc) | https://docs.yoctoproject.org/ref-manual/classes.html |
| H-yocto-features | Yocto Project Reference Manual, Features (image features) | https://docs.yoctoproject.org/ref-manual/features.html |
| H-yocto-variables | Yocto Project Reference Manual, Variables glossary (INITRAMFS_IMAGE_BUNDLE, LINUX_KERNEL_TYPE, SOURCE_DATE_EPOCH, SPDX_*) | https://docs.yoctoproject.org/ref-manual/variables.html |
| H-yocto-initramfs | Yocto Project Development Tasks Manual, §14.3 "Building an Initial RAM Filesystem (Initramfs) Image" | https://docs.yoctoproject.org/dev-manual/building.html |
| H-rpi-extra | meta-raspberrypi docs, "Optional build configuration" | https://meta-raspberrypi.readthedocs.io/en/latest/extra-build-config.html |
| H-rpi-layer | meta-raspberrypi docs, "Layer Contents" (supported machines) | https://meta-raspberrypi.readthedocs.io/en/latest/layer-contents.html |
| H-metarpi-src | meta-raspberrypi master: conf/machine/*.conf, rpi-default-*.inc, linux-raspberrypi.inc, linux-raspberrypi_6.12.bb, initramfs-image-bundle.cfg | https://github.com/agherzan/meta-raspberrypi |
| H-rauc-integration | RAUC documentation 1.15.x, "Integration" | https://rauc.readthedocs.io/en/latest/integration.html |
| H-meta-rauc-rpi | rauc/meta-rauc-community, meta-rauc-raspberrypi (README, system.conf, wks, boot.cmd.in) | https://github.com/rauc/meta-rauc-community/tree/master/meta-rauc-raspberrypi |
| H-rpi-configtxt | Raspberry Pi documentation, "config.txt" (autoboot.txt, tryboot_a_b, [tryboot], [boot_partition=N], initramfs) | https://www.raspberrypi.com/documentation/computers/config_txt.html |
| H-rauc-rpi-fw-backend | Rtone (G. Portay), "raspberrypi-firmware-rauc-bootloader-backend", README | https://github.com/gportay/raspberrypi-firmware-rauc-bootloader-backend |
| H-bootlin-rauc-rpi5 | O. Benjamin, "Safe updates using RAUC on Raspberry Pi 5", Bootlin blog, 2025-05-13 (secondary) | https://bootlin.com/blog/safe-updates-using-rauc-on-raspberry-pi-5/ |
| H-swupdate | SWUpdate documentation, "Overview" | https://sbabic.github.io/swupdate/overview.html |
| H-mender-bootloader | Mender docs, "Bootloader support" (Yocto board integration) | https://docs.mender.io/operating-system-updates-yocto-project/board-integration/bootloader-support |
| H-kvm-guest-config | Linux master, kernel/configs/kvm_guest.config | https://raw.githubusercontent.com/torvalds/linux/master/kernel/configs/kvm_guest.config |
| H-tiny-config | Linux master, kernel/configs/tiny.config | https://raw.githubusercontent.com/torvalds/linux/master/kernel/configs/tiny.config |
| H-kconfig-preempt | Linux master, kernel/Kconfig.preempt (PREEMPT_RT) | https://raw.githubusercontent.com/torvalds/linux/master/kernel/Kconfig.preempt |
| H-kconfig-mm | Linux master, mm/Kconfig (SLUB_TINY) | https://raw.githubusercontent.com/torvalds/linux/master/mm/Kconfig |
| H-kconfig-usr | Linux master, usr/Kconfig (INITRAMFS_SOURCE) and usr/Makefile (`-d $(KBUILD_BUILD_TIMESTAMP)`) | https://raw.githubusercontent.com/torvalds/linux/master/usr/Kconfig |
| H-kconfig-x86 | Linux master, arch/x86/Kconfig (PVH, ARCH_SUPPORTS_RT) | https://raw.githubusercontent.com/torvalds/linux/master/arch/x86/Kconfig |
| H-arm-rt-commit | Linux commit c6e61c06d606 "ARM: 9463/1: Allow to enable RT" (2026-04-24), merged by 129d6eb266e0 (2026-04-25) | https://github.com/torvalds/linux/commit/c6e61c06d606 |
| H-kernelinternals-lead | "PREEMPT_RT: Twenty Years to Mainline", kernel-internals.org (lead only; search snippet) | https://kernel-internals.org/locking/preempt-rt/ |
| H-firecracker-spec | Firecracker, SPECIFICATION.md | https://github.com/firecracker-microvm/firecracker/blob/main/SPECIFICATION.md |
| H-qemu-microvm | QEMU documentation, "'microvm' virtual platform" | https://www.qemu.org/docs/master/system/i386/microvm.html |
| H-dunn-an5 | J. Dunn, *Measurement Techniques for Digital Audio*, Audio Precision Application Note #5, 2001–2004 | https://www.collinsaudio.com/Prosound_Workshop/Julian%20Dunn_Jitter.pdf |
| H-dunn-tn23 | J. Dunn, "Jitter Theory", Audio Precision Technote TN-23 | http://www.audiophilleo.com/zh_hk/docs/Dunn-AP-tn23.pdf |
| H-dunn-1994 | J. Dunn, "Interface jitter / diagnosing …" (1994), author's site | https://www.nanophon.com/audio/diagnose.pdf |
| H-ashihara2005 | K. Ashihara, S. Kiryu, N. Koizumi, A. Nishimura, J. Ohga, M. Sawaguchi, S. Yoshikawa, "Detection threshold for distortions due to jitter on digital audio", Acoust. Sci. & Tech. 26(1):50–54 (2005), doi:10.1250/ast.26.50 | https://www.jstage.jst.go.jp/article/ast/26/1/26_1_50/_pdf |
| H-benjamin-gannon1998 | E. Benjamin, B. Gannon, "Theoretical and Audible Effects of Jitter on Digital Audio Quality", AES 105th Convention, preprint 4826 (1998) | https://aes.org/publications/elibrary-page/?id=8354 |
| H-meyer-moran2007 | E. B. Meyer, D. R. Moran, "Audibility of a CD-Standard A/D/A Loop Inserted into High-Resolution Audio Playback", J. Audio Eng. Soc. 55(9):775–779 (2007) | https://cdn2.imagearchive.com/quadraphonicquad/data/attach/105/105288-Audibility-of-a-CD-Standard-v-High-Resolution.pdf |
| H-reiss2016 | J. D. Reiss, "A Meta-Analysis of High Resolution Audio Perceptual Evaluation", J. Audio Eng. Soc. 64(6):364–379 (2016), doi:10.17743/jaes.2016.0015 (abstract via OpenAlex) | https://doi.org/10.17743/jaes.2016.0015 |
| H-itu-bs1116-3 | ITU-R BS.1116-3 (02/2015), "Methods for the subjective assessment of small impairments in audio systems" | https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1116-3-201502-I!!PDF-E.pdf |
| H-kernel-timestamping | Linux kernel documentation, "Timestamping" (SO_TIMESTAMPING) | https://docs.kernel.org/networking/timestamping.html |
| H-pcap-tstamp | tcpdump.org, pcap-tstamp(7) | https://www.tcpdump.org/manpages/pcap-tstamp.7.html |
| H-jclark-cm4-ptp | J. Clark, "rpi-cm4-ptp-guide" README (secondary) | https://github.com/jclark/rpi-cm4-ptp-guide |
| H-ni-aes17 | NI Community example code, "Class D Amplifier Testing - AES17 Filters" (vendor example) | https://forums.ni.com/t5/Example-Code/Class-D-Amplifier-Testing-AES17-Filters/ta-p/3996078 |
| H-virtins-imd | W. Hongwei, "Measurements of Various Intermodulation Distortions (IMD, TD+N, DIM) using Multi-Instrument", Virtins Technology app note (2024) | https://www.virtins.com/doc/Measurements-of-Various-Intermodulation-Distortions-IMD-TD+N-DIM-using-Multi-Instrument.pdf |
| H-prism-multitone | Prism Sound, "Audio Multi-tone testing using FFT analysis" (vendor note) | http://www.prismsound.com/test_measure/support_subs/apps/multi-tone.php |
| H-deltawave-lead | DeltaWave Audio Null Comparator docs (home, "Supported features", "PK Error Metric") — lead only | https://deltaw.org/ |

## FLAC, gapless, loudness, licences, patents

| Key | Full citation | URL |
| --- | --- | --- |
| I-rfc9639 | van Beurden, M.Q.C., Weaver, A., "Free Lossless Audio Codec (FLAC)", RFC 9639, Standards Track, Dec. 2024 | https://www.rfc-editor.org/rfc/rfc9639.txt |
| I-libflac-changelog | Xiph.Org, FLAC CHANGELOG.md (1.4.0 2022-09-09, 1.5.0 2025-02-11) | https://raw.githubusercontent.com/xiph/flac/master/CHANGELOG.md |
| I-libflac-readme | Xiph.Org, FLAC README.md (licensing paragraph) | https://raw.githubusercontent.com/xiph/flac/master/README.md |
| I-libflac-copying | Xiph.Org, COPYING.Xiph | https://raw.githubusercontent.com/xiph/flac/master/COPYING.Xiph |
| I-libflac-md5-excerpts | libFLAC `include/FLAC/stream_decoder.h` (md5_checking docs), `src/libFLAC/stream_decoder.c` (MD5Accumulate call), `src/libFLAC/md5.c` header | https://github.com/xiph/flac/tree/master/src/libFLAC |
| I-flac-test-files | van Beurden, M., "FLAC decoder testbench", IETF CELLAR, CC0 (README.txt of root, subset, uncommon, faulty) | https://github.com/ietf-wg-cellar/flac-test-files |
| I-ha-testbench | Hydrogenaudio Knowledgebase, "FLAC decoder testbench" (results table; lead, community-maintained), Wayback 2025 snapshot | https://web.archive.org/web/2025/https://wiki.hydrogenaud.io/index.php?title=FLAC_decoder_testbench |
| I-claxon | Ruud van Asseldonk, claxon README (and changelog 0.4.3; src/subframe.rs, src/frame.rs read) | https://github.com/ruuda/claxon |
| I-dr_flac | David Reid, dr_flac.h v0.13.5 (notes and licence section) | https://raw.githubusercontent.com/mackron/dr_libs/master/dr_flac.h |
| I-ffmpeg-flacdec-excerpt | FFmpeg, libavcodec/flacdec.c (licence header, sample_shift) | https://raw.githubusercontent.com/FFmpeg/FFmpeg/master/libavcodec/flacdec.c |
| I-ffmpeg-flacdec-commits-2022 | GitHub commit list for libavcodec/flacdec.c, 2022 (incl. 909cfdc205, 2022-10-11) | https://api.github.com/repos/FFmpeg/FFmpeg/commits?path=libavcodec/flacdec.c |
| I-jos-linphase | Smith, J.O. III, "Linear-Phase Filters (Symmetric Impulse Responses)", Introduction to Digital Filters with Audio Applications, CCRMA | https://ccrma.stanford.edu/~jos/fp/Linear_Phase_Filters_Symmetric_Impulse.html |
| I-lsr-api | libsamplerate, docs/api_full.md (SRC_DATA.end_of_input) | https://raw.githubusercontent.com/libsndfile/libsamplerate/master/docs/api_full.md |
| I-soxr-h | libsoxr, src/soxr.h (GitHub mirror chirlu/soxr of the SourceForge project) | https://raw.githubusercontent.com/chirlu/soxr/master/src/soxr.h |
| I-r8brain-readme | Vaneev, A., r8brain-free-src README.md | https://raw.githubusercontent.com/avaneev/r8brain-free-src/master/README.md |
| I-ti-pcm5102a | Texas Instruments, PCM510xA datasheet, SLAS859C (rev. May 2015) | https://www.ti.com/lit/ds/symlink/pcm5102a.pdf |
| I-kernel-usb-clock | Linux mainline, sound/usb/clock.c (UAC2 clock validity, MOTU quirk) | https://raw.githubusercontent.com/torvalds/linux/master/sound/usb/clock.c |
| I-kdoc-alsa-config | Linux kernel docs, Documentation/sound/alsa-configuration.rst (snd-usb-audio quirk_flags) | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/sound/alsa-configuration.rst |
| I-bs1770 | ITU-R BS.1770-5 (11/2023), Algorithms to measure audio programme loudness and true-peak audio level | https://www.itu.int/rec/R-REC-BS.1770 |
| I-ebu-r128 | EBU R 128-2023 (v5, Nov. 2023), Loudness normalisation and permitted maximum level of audio signals | https://tech.ebu.ch/docs/r/r128.pdf |
| I-rg2 | Hydrogenaudio Knowledgebase, "ReplayGain 2.0 specification" (proposal; lead-grade but the de-facto spec), Wayback 2025 snapshot | https://web.archive.org/web/2025/https://wiki.hydrogenaud.io/index.php?title=ReplayGain_2.0_specification |
| I-rfc7845 | Terriberry, T., Lee, R., Giles, R., "Ogg Encapsulation for the Opus Audio Codec", RFC 7845, Apr. 2016 (§5.2 R128 tags) | https://www.rfc-editor.org/rfc/rfc7845.txt |
| I-ooura | Ooura, T., General Purpose FFT Package readme and web page | https://www.kurims.kyoto-u.ac.jp/~ooura/fft.html |
| I-fftw | FFTW 3.3.11 manual §12 "License and Copyright" | https://www.fftw.org/doc/License-and-Copyright.html |
| I-pffft | PFFFT LICENSE.txt (marton78/pffft fork, incl. Pommier 2013 and UCAR 2004 notices) | https://raw.githubusercontent.com/marton78/pffft/master/LICENSE.txt |
| I-kissfft | KISS FFT COPYING (BSD-3-Clause) | https://raw.githubusercontent.com/mborgerding/kissfft/master/COPYING |
| I-pocketfft | pocketfft LICENSE.md (BSD-3-Clause) | https://raw.githubusercontent.com/mreineck/pocketfft/cpp/LICENSE.md |
| I-libsamplerate-license | libsamplerate COPYING and docs/license.md | https://raw.githubusercontent.com/libsndfile/libsamplerate/master/COPYING |
| I-soxr-licence | libsoxr LICENCE | https://raw.githubusercontent.com/chirlu/soxr/master/LICENCE |
| I-r8brain-license | r8brain-free-src LICENSE (MIT) | https://raw.githubusercontent.com/avaneev/r8brain-free-src/master/LICENSE |
| I-zita | Debian machine-readable copyright for zita-resampler (GPL-3+) | https://metadata.ftp-master.debian.org/changelogs//main/z/zita-resampler/unstable_copyright |
| I-speexdsp | speexdsp COPYING (BSD-3) | https://raw.githubusercontent.com/xiph/speexdsp/master/COPYING |
| I-coremath | CORE-MATH LICENSE (MIT) | https://gitlab.inria.fr/core-math/core-math/-/blob/master/LICENSE |
| I-crlibm | CRlibm crlibm.h header licence (unofficial mirror taschini/crlibm) | https://github.com/taschini/crlibm |
| I-musl | musl COPYRIGHT | https://git.musl-libc.org/cgit/musl/plain/COPYRIGHT |
| I-openlibm | OpenLibm LICENSE.md | https://raw.githubusercontent.com/JuliaMath/openlibm/master/LICENSE.md |
| I-arm-or | Arm optimized-routines LICENSE | https://raw.githubusercontent.com/ARM-software/optimized-routines/master/LICENSE |
| I-glibc-licenses | glibc LICENSES (bminor/glibc mirror; sourceware refused automated fetch) | https://raw.githubusercontent.com/bminor/glibc/master/LICENSES |
| I-kernel-license-rules | Linux, Documentation/process/license-rules.rst (MODULE_LICENSE) and COPYING | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/process/license-rules.rst |
| I-kernel-hacking | Linux, Documentation/kernel-hacking/hacking.rst (EXPORT_SYMBOL_GPL) | https://docs.kernel.org/kernel-hacking/hacking.html |
| I-kernel-exports | Linux mainline kernel/time/hrtimer.c, sound/core/pcm_lib.c, pcm_native.c, net/core/dev.c, skbuff.c, kernel/kthread.c, include/linux/export.h (EXPORT_SYMBOL[_GPL] lines) | https://github.com/torvalds/linux |
| I-patents | Google Patents pages (bibliographic data, events, claim 1) for all numbers in I6 | https://patents.google.com/patent/US12183356B2/en (and likewise for each number: US20250061907A1, US11095304B2, US9548055B2, GB2613064A, US7747725B2, US8005939B2, US8478856B2, US10097296B2, US11271666B2, US11019381B2, US8369973B2, US8782109B2, US8849883B2, US8405532B1, US7876247B1, US12003247B2, US8194889B2, US9515626B2, US5475628A, WO2014108677A1, WO2016193677A1, EP3304745A1) |
| I-craven2004-lead | Craven, P.G., "Antialias Filters and System Transient Response at High Sample Rates", J. Audio Eng. Soc. 52(3), 2004 (bibliographic lead via search result; paper not read) | https://www.researchgate.net/publication/290561429_Antialias_Filters_and_System_Transient_Response_at_High_Sample_Rates |

## USB host controller page

| Key | Full citation | URL |
| --- | --- | --- |
| R-popcornmix-2012 | popcornmix, linux-rpi-kernel mailing list, June 2012 (SOF at 8000/s, 20 % idle CPU) | https://lists.infradead.org/pipermail/linux-rpi-kernel/2012-June/000041.html |
| R-pi-193 | raspberrypi/linux issue #193 (FIQ on: ~320 IRQ/s vs ~25k FIQ/s; off: 8000 IRQ/s idle) | https://github.com/raspberrypi/linux/issues/193 |
| R-pi-arm64-commit | raspberrypi/linux commit d609ee3c and the dwc_otg history it carries (arm64 "reqular IRQ is used instead of FIQ"; fiq_fsm rewrite, strided HS isoc, FS isoc 1.1k vs 2.1k IRQ/s) | https://github.com/raspberrypi/linux/commit/d609ee3c522d5bed771b41d4752757d838ed1c1d |
| R-pi-fiq-commit | the same history, "Add FIQ patch ... Should give about 10% more ARM performance" | https://github.com/raspberrypi/linux/commit/d609ee3c522d5bed771b41d4752757d838ed1c1d |
| R-pi-7119 | raspberrypi/linux issue #7119 (Pi 3 audio dropouts on arm64; P33M: no FIQ benefit on 64-bit; dwc2 reported worse) | https://github.com/raspberrypi/linux/issues/7119 |
| R-pi-6883 | raspberrypi/linux PR #6883 (pelwell: dwc-otg "does not work in 64-bit mode"; reverted in #6886) | https://github.com/raspberrypi/linux/pull/6883 |
| R-pi-2380 | raspberrypi/linux PR #2380 (FIQ-accelerated isoc dequeue fix) | https://github.com/raspberrypi/linux/pull/2380 |
| R-lore-fiq | linux-usb thread, "you really are getting 8000 FIQs per second still" | https://lore.kernel.org/all/1554890928.21725.6.camel@suse.com/T/ |
| R-dwc2-hcd | Linux mainline `drivers/usb/dwc2/hcd.c` (descriptor DMA needs core 2.90a) | https://raw.githubusercontent.com/torvalds/linux/master/drivers/usb/dwc2/hcd.c |
| R-dwc2-rockchip-2018 | linux-rockchip list, Feb 2018, M. Harutyunyan (Synopsys) on dwc2 SOF rate | https://lists.infradead.org/pipermail/linux-rockchip/2018-February/019504.html |
| R-xmos-ep0 | XMOS, USB Audio user guide XM-012296-UG, feedback from SOF timestamps over 128 SOFs | https://www.xmos.com/documentation/XM-012296-UG/html/doc/rst/sw_ep0.html |
| R-xmos-epbuffer | xmos/lib_xua `lib_xua/src/core/buffer/ep/ep_buffer.xc` (develop) | https://raw.githubusercontent.com/xmos/lib_xua/develop/lib_xua/src/core/buffer/ep/ep_buffer.xc |
| R-xmos-decouple | xmos/lib_xua `lib_xua/src/core/buffer/decouple/decouple.xc` (develop): underflow outputs zero until prefill | https://raw.githubusercontent.com/xmos/lib_xua/develop/lib_xua/src/core/buffer/decouple/decouple.xc |
| R-pi-3bplus | Raspberry Pi 3 Model B+ product page, "Gigabit Ethernet over USB 2.0 (maximum throughput 300 Mbps)" | https://www.raspberrypi.com/products/raspberry-pi-3-model-b-plus/ |
