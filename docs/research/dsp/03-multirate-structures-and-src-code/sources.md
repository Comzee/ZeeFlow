# Sources for topic 03 (multirate structures and SRC code)

Every key used in this folder resolves here. "Read" levels: **read in full**, **read in part** (which part),
**abstract only**, **secondary** (someone describing it). Date read is 2026-12-21 for every entry unless stated. Code is a primary source: the commit read is given.

## Source code

| Key | What | Repository / URL | Commit / version | Read | What it gave |
|---|---|---|---|---|---|
| soxr-src | libsoxr 0.1.3 (Rob Sykes, LGPL-2.1): `src/soxr.c, soxr.h, cr.c, cr-core.c, filter.c, half-coefs.h, poly-fir.h, poly-fir0.h, soxr-lsr.c`, README, NEWS | https://git.code.sf.net/p/soxr/code (mirror) | 945b592b (2018-02-24) | read in full for those files; `rint-clip.h`, `rint.h` in full; `vr32.c`, `data-io.c` in part | recipes, planner, Kaiser design, half-band tables, coefficient interpolation, phase conversion |
| sox-src | SoX 14.4.2+git `src/rate.c` (and `effects_i_dsp.c` in part) | https://git.code.sf.net/p/sox/code | 42b3557e (2021-05-09) | `rate.c` create/usage read in full; rest in part | the `rate` effect's options |
| lsr-src | libsamplerate 0.2.2 (BSD-2): `src/src_sinc.c`, `*_coeffs.h` headers, `Octave/*.m`, `docs/quality.md` | https://github.com/libsndfile/libsamplerate | 0844c208 | read in part (design scripts and inner loop in full) | table design, Smith–Gossett loop, precision |
| r8b-src | r8brain-free-src 7.7 (Aleksey Vaneev, MIT): `CDSPResampler.h, CDSPFIRFilter.h, CDSPSincFilterGen.h, CDSPFracInterpolator.h, CDSPHBUpsampler.h`, README | https://github.com/avaneev/r8brain-free-src | 5792291a | read in part (constructor, design, window, fractional bank, HB tables) | structure, power-Kaiser window, defaults |
| zita-src | zita-resampler 1.8 (Fons Adriaensen, GPL-3): `source/resampler.cc, resampler-table.cc`, `docs/resampler.html` | https://github.com/digital-stage/zita-resampler (mirror of the author's release) | d64c37f7 | read in full for those files | window, cutoff rule, 60 dB-at-Nyquist design |
| zita-doc | F. Adriaensen, "Libzita-resampler" documentation page (in the source tree) | as above, `docs/resampler.html` | 1.8 | read in part (algorithm section) | design rationale |
| speex-src | speexdsp `libspeexdsp/resample.c` (Jean-Marc Valin, BSD) | https://github.com/xiph/speexdsp | 7a158783 | read in part (quality map, windows, filter update, inner loops) | quality table, direct vs interpolated table |
| ffmpeg-src | FFmpeg `libswresample/resample.c, options.c, soxr_resample.c` | https://github.com/FFmpeg/FFmpeg (sparse) | b9328a5b | read in part (build_filter, resample_init, options, soxr path) | swr design, cutoff clamp on upsampling |
| rubato-src | rubato 5.1.1 (Rust): `src/sinc.rs, windows.rs, asynchro_sinc.rs, synchro.rs`, README | https://github.com/HEnquist/rubato | f53bb005 | read in part; built and measured | sinc tables, interpolation modes, FFT resampler, cutoff fit |
| camilla-src | CamillaDSP `src/utils/resampling.rs`, README | https://github.com/HEnquist/camilladsp | 05e9cfcd | read in part | AsyncSinc profiles |
| resampy-src | resampy 0.4.3 `resampy/filters.py, interpn.py, data/*.npz` | https://github.com/bmcfee/resampy | 67263d6f | read in part; tables used | kaiser_best/fast parameters and tables |
| ssrc-src | SSRC (Naoki Shibata), `ALGORITHM.md`, `README.md` | https://github.com/shibatch/SSRC | d76e76d0 | read in full (those two files), code in part; built and measured | two-stage polyphase + long FFT FIR, profiles |
| pulse-src | PulseAudio `src/pulsecore/resampler.c, core.c, resampler/soxr.c` | https://gitlab.freedesktop.org/pulseaudio/pulseaudio | 5ec2aec5 | read in part | default method, soxr VR flag |
| pipewire-src | PipeWire `spa/plugins/audioconvert/resample-native.c, resample.h` | https://gitlab.freedesktop.org/pipewire/pipewire | f60c94c6 | read in part (windows, quality tables, init) | defaults, build rules |
| alsa-lib-src | alsa-lib `src/pcm/pcm_rate.c, pcm_rate_linear.c` | https://github.com/alsa-project/alsa-lib | 8b5f6c1a | read in part | default converter list, linear converter |
| alsa-plugins-src | alsa-plugins `rate/, rate-lav/, pph/rate_speexrate.c, doc/speexrate.txt` | https://github.com/alsa-project/alsa-plugins | 811c2ce6 | read in part | plugin converters and Speex qualities |
| opus-src | Opus `silk/resampler*.c, resampler_rom.*` | https://github.com/xiph/opus | 02ba31e1 | read in part (method matrix, tables) | allpass half-bands + FIR |
| webrtc-src | WebRTC `common_audio/resampler/sinc_resampler.{h,cc}` | https://webrtc.googlesource.com/src (mirror) | 8fd3fea9 | read in part | kernel size, window, cutoff |
| aosp-src | AOSP frameworks/av `media/libaudioprocessing/AudioResampler.cpp, AudioResamplerDyn.cpp` | https://android.googlesource.com/platform/frameworks/av | e2f09893 | read in part | default quality, Kaiser parameters |
| libdsp-src | libDSP 5.0.2 (Jussi Laako, GPL-2), tarball `libdsp-src.tar.gz` from the author's mirror; and ten SourceForge releases, 4.1.2 (2001-09) to 5.1.0 (2005-12-17) | http://www.sonarnerd.net/projects/dlbins/libdsp-src.tar.gz ; https://sourceforge.net/projects/libdsp/files/ | 5.0.2; 5.1.0 compared file by file | read in part (`Filter.cc`, `FFTMultiRate.cc`, `FFTInterpolator.cc`, `RecInterpolator.hh/.cc`, `dsp/DSPOp.hh`, `Dec2*.h` headers, CREDITS); built and measured | class family, windows, frequency-sampling FFT filter, dates |
| kfr-src | KFR 7 (Dan Casarin, GPL-2+/commercial): `include/kfr/dsp/sample_rate_conversion.hpp`, `src/dsp/sample_rate_conversion.cpp`; docs page "Sample Rate Conversion with KFR" | https://github.com/kfrlib/kfr (raw files, main branch 2026-12-21); https://kfr.dev/docs/latest/dsp/src/ | main @ 2026-12-21 | read in full (those two files) | quality table, exact-ratio polyphase design |
| hiir-src | HIIR 1.50 (Laurent de Soras, WTFPL): `readme.txt`, `oversampling.txt`, `hiir/PolyphaseIir2Designer.*` | http://ldesoras.free.fr/prod.html | 1.50 (2024) | read in part | polyphase IIR half-band design and table |

## Measurements and computations (own runs; "computed here")

| Key | What | Files |
|---|---|---|
| soxr-trace | libsoxr built with `WITH_DEV_TRACE=1`, stage plans traced | `scripts/soxr_trace.py`, `soxr_trace_irr.py`, `soxr_trace.out`, `soxr_trace_irr.out` |
| soxr-measure | impulse ×16/×2 and 96k→44.1k alias tests on system libsoxr 0.1.3, libsamplerate 0.2.2, libspeexdsp, ffmpeg swresample 6.1, and on r8brain 7.7 / zita 1.8 drivers compiled here | `scripts/measure_src.py`, `drivers/*.cpp`, `measure_x16.out`, `measure_x2.out`, `measure_alias.out`, `r8b_hb_check.py/.out`, `measure_soxr_vr.py/.out` |
| real | the real rubato, SSRC, KFR 7, PipeWire, WebRTC, Android filter generator, SILK, libDSP and a patched r8brain, at ×16 and (with soxr, libsamplerate, Speex, swr) at 44,100→47,999 | `scripts/measure_real.py`, `drivers/` with `BUILD.md`, `measure_real_x16.out`, `measure_real_irr.out`, `measure_real_silk_libdsp.out` |
| multistage | every factorisation of ×8…×256, and real ×16 designs | `scripts/multistage_opt.py`, `multistage_opt.out` |
| farrow-design | piecewise-polynomial kernels against Lagrange; its designed rows are superseded by franck-check, its Lagrange rows stand | `scripts/farrow_design.py`, `farrow_design.out` |
| franck-check | designed kernels with a free passband against Franck's figures, odd numbers of pieces, images of 20–22.05 kHz, cost split at 120, 144 and 170 dB | `scripts/franck_check.py`, `franck_check.out` |
| lists-check | libsoxr's dither at both widths of `unsigned long`, its variable-rate mode above the creation ratio, −3 dB points of libsamplerate's shipped tables | `scripts/lists_check.py`, `lists_check.out`, `drivers/soxr_dither.c` |
| nupols | optimal non-uniform partitions, checked against García 2002 | `scripts/nupols_cost.py`, `nupols_cost.out` |
| aes-papers-check | Gardner's cost table summed against his fit, his doubling and true zero delay in this project's cost model, giant FFT against the plain sinc sum | `scripts/aes_papers_check.py`, `aes_papers_check.out` |
| giantfft | whole-signal FFT conversion on signals with known answers | `scripts/giant_fft.py`, `giant_fft.out` |
| timing | error of a 2^b-phase position, three ways | `scripts/asrc_timing.py`, `asrc_timing.out` |
| examchecks | soxr roll-off on irrational ratios; libDSP gain fit | `scripts/exam_checks.py`, `exam_checks.out` |
| protos | prototypes rebuilt from source formulas (resampy, PipeWire, rubato/CamillaDSP, WebRTC) | `scripts/compute_protos.py`, `compute_protos.out` |
| theory | IIR half-band (HIIR formulas), table-interpolation error, Lagrange after oversampling, CIC/sharpened CIC, ASRC timing | `scripts/theory_calc.py`, `theory_calc.out` |
| valenzuela-check | the closed form against the 1983 paper's printed designs, its length estimate to 14 coefficients, coefficient word lengths | `scripts/valenzuela_check.py`, `valenzuela_check.out` |
| poly | 4-point cubic kernels (Lagrange, Hermite, B-spline ± prefilter) after oversampling | `scripts/poly_kernels.py`, `poly_kernels.out` |
| cost | flop and latency model: direct, OLS, spectral replication, UPOLS, one stage vs cascade, 256× | `scripts/cost_calc.py`, `cost_calc.out` |
| libdsp-sim | numpy re-implementation of libDSP 5.0.2's FFT low-pass and its overlap-save, error against exact convolution | `scripts/libdsp_sim.py`, `libdsp_sim.out` |
| twostage | single stage against "-2s"-style cascade, and an IIR half-band as the last ×2 | `scripts/twostage_check.py`, `twostage_check.out` |

## Documents, papers, pages

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| jos-resample | J. O. Smith III, P. Gossett, "A flexible sampling-rate conversion method", ICASSP 1984; and J. O. Smith, "Digital Audio Resampling Home Page" (CCRMA, rev. 2002-…) | https://ccrma.stanford.edu/~jos/resample/ | the home page/PDF read in full; the 1984 paper secondary (through it) | the table-lookup method, its error analysis |
| desoras2005 | L. de Soras, "The Quest For The Perfect Resampler", 2005-10-14 (self-published) | http://ldesoras.free.fr/doc/articles/resampler-en.pdf | read in part | oversampling + polynomial hybrid, MIP-mapping |
| ti-src4192 | Texas Instruments, SRC4192/SRC4193 and SRC4392 datasheets | ti.com product pages | read in part (functional description, specs) | ASRC architecture and performance claims |
| infinitewave | D. Horrocks, A. Lukin, "SRC Comparisons" (src.infinitewave.ca), Help and FAQ pages, index of tested converters | https://src.infinitewave.ca/ (Wayback copies 2009, 2023, 2026) | Help, FAQ read in full; index list read | test method, how to read the plots |
| brutefir-doc | A. Torger, "BruteFIR" documentation page | https://torger.se/anders/brutefir.html | read in part (features, filter_length, dither) | uniform partitioned convolution engine facts |
| android-src-doc | Android Open Source Project, "Sample rate conversion" | https://source.android.com/docs/core/audio/src | read in full | official resampler list |
| gnu-libdsp | GNU Free Software Directory, "libDSP" entry | https://ftp.gwdg.de/pub/gnu/www/directory/all/libDSP.html | read in full | versions, dates, mirror URL |
| fp-audioconverter | Free Pascal univint docs: `kAudioConverterSampleRateConverterComplexity_Mastering` ('bats'), `_MinimumPhase` ('minp') | https://www.freepascal.org/daily/packages/univint/macosall/kaudioconvertersamplerateconvertercomplexity_mastering.html | read in full (constant only) | CoreAudio SRC complexity constants |
| paper-a2 | the engineering notes on multistage structures and FFT convolution | [polyphase-and-multistage](../../engineering/polyphase-and-multistage.md), [fft-convolution](../../engineering/fft-convolution.md) | read in full | what is already covered |
| ad1890 | Analog Devices, "AD1890/AD1891 SamplePort Stereo Asynchronous Sample Rate Converters", data sheet Rev. 0 (c. 1994) | https://pccomponents.com/datasheets/ANAL-AD1890.PDF (mirror; analog.com lists the part as obsolete) | read in part (features, specs, Theory of Operation) | 65,536-phase polyphase ASRC, servo ratio loop, jitter rejection, specs |
| beckmann-patent | P. Beckmann, T. Stilson, "Multi-channel sample rate conversion method", US 7,890,563 B2 (Analog Devices), 2011 | https://patentimages.storage.googleapis.com/d8/48/cd/18296c576360eb/US7890563.pdf | read in part (description, claims) | shared cubic-interpolated FIR across channels |
| hqp-manual | Signalyst, HQPlayer Desktop User Manual 3.14.0 and 5.7.3 ("*-2s" and "two stages with 16x intermediate rate" entries) | see topic 09's `sources.md` | read in part (filter tables) | the -2s description |

## Literature cited but not read here (class (a) theory from the standard literature; marked unverified where used)

| Key | Citation | URL / identifier | Read | What it is cited for |
|---|---|---|---|---|
| crochiere-rabiner | R. E. Crochiere, L. R. Rabiner, *Multirate Digital Signal Processing*, Prentice-Hall 1983; and "Interpolation and decimation of digital signals — a tutorial review", Proc. IEEE 69(3), 1981 | — | secondary (through the [engineering page on multistage structures](../../engineering/polyphase-and-multistage.md), which read the 1981 tutorial) | noble identities, multistage optimum, ripple budgeting |
| vaidyanathan | P. P. Vaidyanathan, *Multirate Systems and Filter Banks*, Prentice-Hall 1993; P. P. Vaidyanathan, T. Q. Nguyen, "A 'trick' for the design of FIR half-band filters", IEEE TCAS 34(3), 1987 | — | not read (standard results) | polyphase types, Nyquist filters, the half-band trick |
| mintzer | F. Mintzer, "On half-band, third-band, and Nth-band FIR filters and their design", IEEE TASSP 30(5), 1982 | — | not read | L-th band (Nyquist) filters |
| bellanger | M. Bellanger, *Digital Processing of Signals*, Wiley 1984 (FIR length estimate) | — | not read; formula is standard | N ≈ (2/3)·log10(1/(10 δp δs))·fs/Δf |
| valenzuela-constantinides | R. A. Valenzuela, A. G. Constantinides, "Digital signal processing schemes for efficient interpolation and decimation", IEE Proc. G 130(6):225–235, December 1983 | doi:10.1049/ip-g-1.1983.0044 | **read in full** | N-branch allpass structure, closed-form elliptic design for N = 2, reviewer's length estimate, cost and word-length comparison, lattice equivalence; printed designs reproduced here |
| ansari-liu | R. Ansari, B. Liu, "Efficient sampling rate alteration using recursive (IIR) digital filters", IEEE TASSP 31, 1983 | https://www.academia.edu/36770195/ (abstract listed there) | abstract only | the parallel American work on IIR rate changers: savings over FIR when phase is ignored, and still with approximately linear phase; not cited elsewhere here |
| renfors-saramaki | M. Renfors, T. Saramäki, "Recursive Nth-band digital filters, Parts I and II", IEEE TCAS 34(1), 1987 | — | not read (paywall) | L-th band recursive filters |
| gazsi | L. Gazsi, "Explicit formulas for lattice wave digital filters", IEEE TCAS 32(1), 1985 | — | not read (paywall) | lattice WDF realisation of the two-path structure |
| kaiser-hamming | J. F. Kaiser, R. W. Hamming, "Sharpening the response of a symmetric nonrecursive filter by multiple use of the same filter", IEEE TASSP 25(5), 1977 | — | not read; the polynomial 3H²−2H³ is the paper's standard result, computed here | filter sharpening |
| kwentus | A. Y. Kwentus, Z. Jiang, A. N. Willson, "Application of filter sharpening to cascaded integrator-comb decimation filters", IEEE TSP 45(2), 1997 | — | not read (paywall) | sharpened CIC |
| farrow | C. W. Farrow, "A continuously variable digital delay element", Proc. IEEE ISCAS 1988, pp. 2641–2645 | — | not read (cited by the Beckmann–Stilson patent) | Farrow structure |
| erup-gardner-harris | L. Erup, F. M. Gardner, R. A. Harris, "Interpolation in digital modems — Part II: Implementation and performance", IEEE Trans. Comm. 41(6), 1993 | — | not read (paywall) | piecewise-parabolic Farrow interpolator |
| beckmann-stilson | P. Beckmann, T. Stilson, "An efficient asynchronous sampling-rate conversion algorithm for multi-channel audio applications", AES 119th Convention, paper 6553, 2005 | https://www.aes.org/e-lib/browse.cfm?elib=13343 | **read in full** | cubic-interpolated FIR shared by all channels; THD+N, MIPS and memory tables; interpolation order against distortion |

## More pages and papers

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| renfors-review | M. Renfors, "Realization of digital filters using allpass subfilters" (Tampere Univ. of Technology, c. 1986, review chapter; scanned) | https://homepages.tuni.fi/tapio.saramaki/Markku_allpass.pdf | read in part (Sections II–III, references) | half-band IIR multiplier count, approx. linear-phase allpass variant, Nth-band |
| harris-scott2002 | S. Scott, f. harris, "Flexibility, performance and implementation advantages of recursive, linear and non linear phase, polyphase filters in transmitters and receivers", SDR Forum Technical Conference 2002 | https://winnforum.org/wp-content/uploads/WInnForum/Proceedings/2002/2002-et1-03-harris.pdf | read in part (Sections 1–5) | ops/input of FIR vs recursive polyphase, linear and non-linear phase |
| as-66159 | "Miska" (J. Laako), Audiophile Style forum, topic 66159 "HQPlayer limited/apod", post of 2022-06-29 | https://audiophilestyle.com/forums/topic/66159-hqplayer-limitedapod/ | read in part | -2s structure in the author's words |
| roon-6061 | Roon community, "Which HQP filter are you using? (2015-2023)", page 2 (quote of the manual's poly-sinc-ext2 entry, 2019) | https://community.roonlabs.com/t/which-hqp-filter-are-you-using-2015-2023/6061?page=2 | read in part | ext2 16× minimum, single stage below 32× |
| signalyst-news | Signalyst, news page (release history 2008–2026) | https://www.signalyst.eu/ | read in part (2012–2014 entries) | 3.4.0 "redesigned -2s" |
| apple-src-doc | Apple Developer Documentation, "Sample Rate Conversion Complexity" constants | https://developer.apple.com/documentation/audiotoolbox/1559923-sample-rate-conversion-complexit | snippet only | Mastering described as highest quality, most expensive |
| apple-adm | Apple, "Apple Digital Masters" technology brief (mirror) | http://www.mikemarshmastering.co.uk/download/apple-digital-masters.pdf | read in full (8 pp.) | mastering-quality SRC to 32-bit float, `--src-complexity bats -r 127` |
| harris-talk | f. harris, "Recent interesting and useful enhancements of polyphase filter banks", IEEE Buenaventura Section (YouTube afU9f5MuXr8) | https://www.youtube.com/watch?v=afU9f5MuXr8 | transcript searched | noble identity / resampler sliding explanation (00:28–00:34); channelizer focus, little on SRC |
| pa-soxr-doc | P. Meerwald's review of A. Semashev, "[PATCH 4/4] Added documentation for soxr resampling methods", pulseaudio-discuss, 2015-01-13 (text now in pulse-daemon.conf(5)) | https://lists.freedesktop.org/archives/pulseaudio-discuss/2015-January/022969.html | read in full | documented soxr-mq/hq/vhq ladder |
| soxr-forum | libsoxr forum: "Bug in dithering" (dofu, 2023-01-16, 2024-08-15); replies by R. Sykes on the variable-rate mode (2014-07-08; 2017-05-28 to 06-10) | https://sourceforge.net/p/soxr/discussion/general/ (thread 5d68180432 and two others) | read in full (three threads) | dither defect; largest-ratio rule |
| lsr-tracker | libsamplerate issues 239 (2026-12-08) and 138 (2021-01-20), pull request 240 (open) | https://github.com/libsndfile/libsamplerate/issues/239 | read in part (opening texts) | error in the design script |
| r8b-tracker | r8brain-free-src issues 33 (2026-10-02) and 32 (2026-01), comments by A. Vaneev | https://github.com/avaneev/r8brain-free-src/issues/33 | comments read; issue 33's opening text only second-hand | 7.5 against 7.6, the 218 dB statement |
| ffmpeg-lists | M. Faiz, "[PATCH] swresample/options: enable linear_interp and exact_rational by default", ffmpeg-devel, 2017-03-10 | ffmpeg-devel archive, March 2017, message 208268 | read in part (message and option changes) | date of the present defaults |
| python-soxr-doc | python-soxr documentation, `soxr` module (ResampleStream, variable-rate option) | https://python-soxr.readthedocs.io/en/latest/soxr.html | snippet only | "In this mode, quality is ignored" |
| pipewire-props | PipeWire documentation, `pipewire-props(7)`, "resample.quality" | https://docs.pipewire.org/page_man_pipewire-props_7.html | read in part (sample converter options) | documented default (cutoff 0.87, 48 taps, "150 dB") |
| gardner1993 | F. M. Gardner, "Interpolation in digital modems — Part I: Fundamentals", IEEE Trans. Commun. 41(3):502–508, 1993 | http://ericjacobsen.org/Files/GardnerF_InterpolationInDigitalModems_pt1_IEEETransCommMar93.pdf (author-hosted copy by a third party) | read in full | basepoint index / fractional interval, NCO control, image folding |
| adc2024-src | C. (Christian) and M. (Mikel), "SRC — Sample Rate Converters in Digital Audio Processing — Theory and Practice", Audio Developer Conference 2024 (YouTube 0ED32_gSWPI, 17 min) | https://www.youtube.com/watch?v=0ED32_gSWPI | transcript read in full | introductory (polyphase, multistage, chirp spectrogram test); no new numbers; not cited elsewhere here |

## Added in the examination (2026-12-21)

| Key | Citation | URL | Read | What it gave |
|---|---|---|---|---|
| adams-kwan | R. Adams, T. Kwan, "A stereo asynchronous digital sample-rate converter for digital audio", IEEE J. Solid-State Circuits 29(4):481–488, 1994 | open copy | read in full | the AD1890 from its designers: why 2^16 phases, sparse ROM with linear interpolation, servo loop, measured THD+N |
| hentschel-fettweis | T. Hentschel, G. Fettweis, "Continuous-time digital filters for sample-rate conversion in reconfigurable radio terminals", European Wireless 2000, pp. 55–59 | open copy | read in full | one derivation of Farrow (anti-imaging) and transposed Farrow (anti-aliasing) |
| vesma-saramaki | J. Vesma, R. Hamila, T. Saramäki, M. Renfors, "Design of polynomial interpolation filters based on Taylor series", EUSIPCO 1998 | EURASIP open archive | read in full | modified Farrow in (2μ−1), sub-filters as differentiators |
| saramaki-part3 | T. Saramäki, J. Vesma, lecture notes Part III, polynomial-based interpolation filters | Tampere course page | read in part | design of piecewise-polynomial kernels; background only |
| vukotic-babic | S. Vukotic, D. Babic, "Estimation of length and order of polynomial-based filter implemented in the form of Farrow structure", ETASR 6(4):1099–1102, 2016 | ETASR (open access) | read in part | 4,320 minimax designs; attenuation saturates in order and in length |
| franck2011 | A. Franck, "Efficient Algorithms for Arbitrary Sample Rate Conversion with Application to Wave Field Synthesis", dissertation, TU Ilmenau 2011 (Universitätsverlag Ilmenau 2012) | urn:nbn:de:gbv:ilm1-2011000457 | **read in part**: §3.6.6 (first part), §3.7.2, §3.8.1, §3.8.3, §3.9 (most), §5.4–§5.7, ch. 6, ch. 7. Not read: ch. 1, 2 and 4 (wave field synthesis), the rest of ch. 3, §5.1–§5.3 (derivations) | oversampling + polynomial designs, joint optimisation and its bound, error against order and oversampling, costs |
| zeineddine-survey | A. Zeineddine, A. Nafkha, S. Paquelet, C. Moy, P. Y. Jezequel, "Comprehensive survey of FIR-based sample rate conversion", J. Signal Process. Syst. 93:113–125, 2021 | HAL, through the Wayback Machine | read in part (§5–8) | Newton against Farrow cost, CIC as B-spline, partition guide |
| chinaev2018 | A. Chinaev, P. Thüne, G. Enzner, "Low-rate Farrow structure with discrete-lowpass and polynomial support for audio resampling", EUSIPCO 2018 | EURASIP open archive | read in part (§III–V) | fused structure with rarely changing coefficients near unity ratio |
| zhu-multistage | X. Zhu, Y. Wang, W. Hu, J. D. Reiss, "Practical considerations on optimising multistage decimation and interpolation processes" | open copy | read in part | cost and storage formulas, ascending factors, transition bands of 15 converters, Coffey's method described |
| fettweis-wdf | A. Fettweis, "Wave digital filters: theory and practice", Proc. IEEE 74(2):270–327, 1986 | open copy | read in part (§VI-A3) | bireciprocal lattice filters are two-path allpass half-bands |
| laddomada-cp | M. Laddomada, "Design of multistage decimation filters using cyclotomic polynomials: optimization and design issues", arXiv 0707.2182, 2007 | https://arxiv.org/abs/0707.2182 | read in part | spreading a CIC's zeros |
| garcia2002 | G. García, "Optimal filter partition for efficient convolution with short input/output delay", AES 113th Convention, paper 5660, 2002 | https://angelofarina.it/Public/AES-113/Garcia-PrePrint5660.pdf | read in full | optimal partitions by dynamic programming; worked example reproduced exactly here |
| gardner1995 | W. G. Gardner, "Efficient convolution without input-output delay", JAES 43(3):127–136, March 1995; first given at the AES 97th Convention, November 1994 | https://aes.org/publications/elibrary-page/?id=7957 and ?id=6335 | **read in full** (journal version; the convention version compared from its algorithm section to its conclusions: same method, tables and figures) | zero-delay partition, scheduling condition, cost tables. The journal text prints the delay-for-cost variant as "N, N, 2N, 4N, 4N"; the convention text has the right "N, N, 2N, 2N, 4N, 4N" |
| valimaki-bilbao2023 | V. Välimäki, S. Bilbao, "Giant FFTs for sample-rate conversion", JAES 71(3):88–99, 2023 | Aaltodoc (https://aaltodoc.aalto.fi/) | read in full | whole-signal conversion, its accuracy and its Nyquist artefact |
| salmi2026 | R. Salmi, V. Välimäki, "Suppression of Nyquist ringing in FFT-based sample rate conversion", IEEE SPL 33:683–687, 2026, doi:10.1109/LSP.2026.3654546 (CC BY); code https://ollpu.github.io/fft-src-nyquist-suppression/ | IEEE / Aaltodoc | read in full | double Dolph–Chebyshev taper |
| brueckl2026 | S. Brückl, M. Schönle, "Sample-rate conversion by the giant FFT revisited — a theoretical and experimental investigation", JAES 74(11):852–867, November 2026 | doi:10.17743/jaes.2026.0307 | **read in full** | periodic-sinc kernel, wrap-around as the only error against the plain sinc, error bound, padding measured on music and noise |
| kahles2019 | J. Kahles, F. Esqueda, V. Välimäki, "Oversampling for nonlinear waveshaping: choosing the right filters", JAES 67(6):440–449, 2019 | https://aaltodoc.aalto.fi/items/3d3a2f3d-022a-4b48-98a5-a172c79dfb7a | read in part (abstract, table, conclusion) | how little suffices for effects (40 dB): linear interpolation up, a CIC down; not a playback criterion, not cited in the deep docs |
| portela-thesis | Portela, "Asynchronous audio sample rate converter", M.Sc. thesis, Técnico Lisboa | https://fenix.tecnico.ulisboa.pt/downloadFile/1689244997263263/Thesis_84172.pdf | skimmed | an FPGA ASRC at −136 to −143 dB THD+N over 121 tests; not cited elsewhere here |
| martinez-nuevo2021 | P. Martínez-Nuevo, "Nonuniform sampling rate conversion: an efficient approach", arXiv 2105.06700 | https://arxiv.org/abs/2105.06700 | abstract only | not cited in the deep docs |
