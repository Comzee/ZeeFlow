# Sources for topic 13 (frontier: optimal reconstruction)

Read levels: **full**, **part** (which part), **abstract**, **secondary** (known only through
another source). The arXiv papers were read in their LaTeX source.
Dates are 2026-12-21 unless marked.

## Sampled-data H∞ reconstruction

| key | source | read | what it gave |
|---|---|---|---|
| yy2012-tsp | Y. Yamamoto, M. Nagahara, P. P. Khargonekar, "Signal reconstruction via H∞ sampled-data control theory: beyond the Shannon paradigm", IEEE Trans. Signal Processing 60(2):613-625, 2012; arXiv:1308.2063 | part: §I, §IV (problem), §V (fast sample/hold), the orchestral example, §VI (comparison with Unser) | the formulation (1), the F(s) music model, the 32-tap Johnston comparison at m = 4, the Unser-Blu instability result, "thousands of steps" delay remark |
| nagahara-yy-paradigm | M. Nagahara, "YY filter: a paradigm of digital signal processing", arXiv:1308.3302 (2013; in *Perspectives in Mathematical System Theory, Control, and Signal Processing*, Springer LNCIS 398, 2010) | full | problem with H₁ and P, fast-sampling lifting, the LMI FIR route, robustness proposition, "implemented in commercial MD players, silicon-audio devices, and mobile phones" |
| nagahara2003-thesis | M. Nagahara, *Multirate digital signal processing via sampled-data H∞ optimization*, PhD thesis, Kyoto University, 2003; arXiv:1308.4268 | part: §2.2 (why fast sample/hold: non-causal filters allowed), audio examples located | the non-causal (delayed) reconstruction argument; CD→DAT converter example |
| nagahara-yamamoto-2014-fir | M. Nagahara, Y. Yamamoto, "FIR digital filter design by sampled-data H∞ discretization", IFAC 2014; arXiv:1407.2415 | abstract | FIR design reduced to an LMI via lifting and KYP |
| nagahara-yamamoto-2012-dsm | M. Nagahara, Y. Yamamoto, "Frequency domain min-max optimization of noise-shaping delta-sigma modulators", IEEE Trans. Signal Processing 60(6), 2012; arXiv:1308.0650 | abstract | min-max NTF design by generalised KYP; stability condition as an H∞ condition |
| nagahara-ogura-yamamoto | M. Nagahara, M. Ogura, Y. Yamamoto, "H∞ design of periodically nonuniform interpolation and decimation", arXiv:1308.2743 | abstract | BL ⊊ FL² (cited in yy2012-tsp); nonuniform case |
| yy2017-slides | Y. Yamamoto, "Hypertracking beyond the Nyquist frequency", slides, LindquistFest 75, KTH Stockholm, 2017-11-25 | part: slides 14-26 | Sanyo custom LSI, 65 million chips, MP3/phones/recorders since 2006; Sanyo's PEAQ table on 100 lossy files |
| sanyo-us7324024 | K. Fujiyama, N. Iwasaki, Y. Hirasawa, Y. Yamamoto (Sanyo Electric), "High frequency compensator and reproducing device", US 7,324,024 B2, filed 2006-02-28, granted 2008-01-29, expired | part: background, embodiments, claims 1-2 | the shipped mechanism: ½ down-sampling then ×2 up-sampling through an IIR low-pass designed by sampled-data H∞, to refill the 12-20 kHz band of MDLP4/MP3/DAB audio; cites JP2001127637A (Kansai TLO, the D/A filter design method) |
| yamamoto2001-santaclara | Y. Yamamoto, M. Nagahara, "Digital filter design with optimal analog performance", 2001 (nagahara-masaaki.github.io/assets/pdfs/PS_File/santa_clara2001.pdf) | not read; not cited for any claim | early overview |
| meinsma-mirkin2010 | G. Meinsma, L. Mirkin, "Sampling from a system-theoretic viewpoint: Part II, Noncausal solutions", IEEE Trans. Signal Processing 58(7):3591-3606, 2010 (ris.utwente.nl/ws/files/300283627/Sampling_From.pdf) | part: §I-III, the fixed-sampler and fixed-hold results | **prior art for "H∞ = Wiener"**: optimal free hold for a fixed sampler, eq. (10) |
| meinsma-mirkin2009-memo | the same authors, University of Twente memorandum 1907, 2009 (Parts I-III) (ris.utwente.nl/ws/files/5097315/memo1907.pdf) | part: §8-10, §17, Lemmas 9.2 and 10.4 | analog Wiener filter optimal in L² and L∞ when non-causal, not when causal; two-term bound for a fixed hold |
| yamamoto2012-overview | Y. Yamamoto, M. Nagahara et al., "A brief overview of signal reconstruction via sampled-data H∞ optimization", Appl. Comput. Math. 11(1), 2012 (nagahara-masaaki.github.io/assets/pdfs/PS_File/ACM2012.pdf) | part: §4-6 | F_a(s) in the diagram and the example; "For all m, the H∞ norm ... does not change" |
| mirkin-tadmor2003 | L. Mirkin, G. Tadmor, H∞ preview control and fixed-lag smoothing III (sampled-data), IEEE CDC 2003 | part: introduction | exact fixed-lag sampled-data H∞ solution exists |

## Learned and model-based reconstruction

| key | source | read | what it gave |
|---|---|---|---|
| yang2026-survey | N. Yang et al., "A survey of advancing audio super-resolution and bandwidth extension from discriminative to generative models", arXiv:2605.16681, 2026 | part: §2 problem, §4 datasets and metrics, §8 challenges | taxonomy (BWE/ASR/SSR), "ill-posed", metrics (LSD, MOS, ViSQOL), VCTK 48 kHz benchmark, open problems (phase, evaluation, cost) |
| kuleshov2017 | V. Kuleshov, S. Z. Enam, S. Ermon, "Audio super-resolution using neural nets", arXiv:1708.00853 (ICLR workshop 2017) | abstract | the first CNN SR, 2x-6x |
| birnbaum2019 | S. Birnbaum et al., "Temporal FiLM", arXiv:1909.06628 (NeurIPS 2019) | abstract | architecture component for SR |
| lee2021-nuwave | J. Lee, S. Han, "NU-Wave: a diffusion probabilistic model for neural audio upsampling", arXiv:2104.02321 (Interspeech 2021) | abstract | first diffusion SR, 16/24 → 48 kHz |
| han2022-nuwave2 | S. Han, J. Lee, "NU-Wave 2", arXiv:2206.08545 (Interspeech 2022) | abstract | any-rate → 48 kHz |
| liu2022-nvsr | H. Liu et al., "Neural vocoder is all you need for speech super-resolution", arXiv:2203.14941 | abstract | mel BWE + vocoder |
| mandel2022-aero | M. Mandel, O. Tal, Y. Adi, "AERO: audio super resolution in the spectral domain", arXiv:2211.12232 (ICASSP 2023) | part: experimental settings | 11.025 → 44.1 kHz music on MusDB; real-time as future work |
| moliner2022 | E. Moliner, J. Lehtinen, V. Välimäki, "Solving audio inverse problems with a diffusion model" (CQT-Diff), arXiv:2210.15228 (ICASSP 2023) | abstract | one diffusion prior for BWE, inpainting, declipping |
| liu2023-audiosr | H. Liu et al., "AudioSR: versatile audio super-resolution at scale", arXiv:2309.07314 (ICASSP 2024) | part: abstract, method (low-band replacement) | 2-16 kHz → 24 kHz bandwidth at 48 kHz; low band replaced by the input's |
| li2024-apollo | K. Li, Y. Luo, "Apollo: band-sequence modeling for high-quality audio restoration", arXiv:2409.08514 (ICASSP 2025) | part: setup, RTF | MP3 24-128 kbps restoration at 44.1 kHz; causal, streaming |
| im2025-flashsr | J. Im, J. Nam, "FlashSR: one-step versatile audio super-resolution via diffusion distillation", arXiv:2501.10807 | abstract and speed comparison | ~22x faster than AudioSR; AudioSR 8.19 s for 5.12 s on an A6000 |
| li2025-audiolbm | C. Li, Z. Chen, L. Wang, J. Zhu, "Audio super-resolution with latent bridge models" (AudioLBM), arXiv:2509.17609 (NeurIPS 2025) | part: introduction, "beyond 48 kHz" | first claimed any-to-192 kHz SR by cascade; motivated by post-production |
| liu2026-latentflowsr | F. Liu, Y. Ai, H.-P. Du, Y.-F. Shi et al., "LatentFlowSR: high-fidelity audio super-resolution via noise-robust latent flow matching", arXiv:2604.09188, 2026 | part: abstract, setup | flow matching in latent space; 8-24 → 44.1 kHz |
| silaev2026 | M. Silaev, K. Drossos, T. Virtanen, "Discriminating real and synthetic super-resolved audio samples using embedding-based classifiers", arXiv:2601.03443, 2026 | abstract | near-perfect separation of real and SR audio even at state-of-the-art scores |
| engel2020-ddsp | J. Engel et al., "DDSP: differentiable digital signal processing", arXiv:2001.04643 (ICLR 2020) | abstract | differentiable DSP elements |
| carson2025 | A. Carson, V. Välimäki, A. Wright, S. Bilbao, "Resampling filter design for multirate neural audio effect processing", arXiv:2501.18470 | abstract | classical resampling around neural effects |
| zaviska2020-dequant | P. Záviška, P. Rajmic, O. Mokrý, "Audio dequantization using (co)sparse (non)convex methods", arXiv:2010.16386 (ICASSP 2021) | part: introduction, consistency | consistent dequantisation; "at least 16 bits ... imperceptible" |
| kovanda2025-phadq | V. Kovanda, P. Rajmic, "PHADQ: phase-aware audio dequantizer", arXiv:2510.16813 (ICASSP 2026) | part: abstract, problem | phase-aware regulariser; SDR and PEMO-Q |
| zaviska2020-declipping | P. Záviška et al., "A survey and an extensive evaluation of popular audio declipping methods", IEEE JSTSP 15(1), 2021; arXiv:2007.07663 | abstract, conclusions located | the declipping landscape |
| delgado2022-peaq | P. M. Delgado et al., "Can we still use PEAQ? A performance analysis of the ITU standard for the objective assessment of perceived audio quality", arXiv:2212.01467 (venue not checked) | abstract | disturbance-loudness model still competitive; cognitive model and MOV mapping need updating; limits on BWE and parametric coding |
| chinen2020-visqol | M. Chinen, F. S. C. Lim, J. Skoglund, "ViSQOL v3: an open source production ready objective speech and audio metric", arXiv:2004.09584, 2020 | part: design, limitations | 48 kHz audio mode, bands to 24 kHz; training sets of 24 kbps and up; spurious bandwidth bump |
| benhaim2010-fri | Z. Ben-Haim, T. Michaeli, Y. C. Eldar, "Performance bounds and design criteria for estimating finite rate of innovation signals", arXiv:1009.2221 (IEEE Trans. IT 2012) | abstract | FRI recovery degrades sharply with slight noise for some signal families |
| zhang2023-phaserepair | Y. Zhang, G. Kolkman, H. Watanabe, "Phase repair for time-domain convolutional neural networks in music super-resolution", arXiv:2306.11282 | abstract | TD-CNN artefacts traced to phase distortion by a listening test |
| lemercier2024-overview | J.-M. Lemercier et al., "Diffusion models for audio restoration", arXiv:2402.09821 | abstract | overview |
| abreu2024-aeromamba | W. Abreu, L. W. P. Biscainho, "AEROMamba", arXiv:2411.07364 | abstract | MUSDB listening scores 38.2 degraded, 60.0 AERO, 66.7 AEROMamba |
| yun2025-flowhigh | J.-H. Yun, S.-B. Kim, S.-W. Lee, "FLowHigh", arXiv:2501.04926 | abstract | single-step flow matching, VCTK speech |
| kong2025-a2sb | Z. Kong, K. J. Shih, W. Nie et al., "A2SB: audio-to-audio Schrödinger bridges", arXiv:2501.11311 | abstract | 44.1 kHz music BWE and inpainting, no vocoder |
| choi2025-universr | W. Choi, S. Lee, H. Lim et al., "UniverSR", arXiv:2510.00771 | abstract | vocoder-free flow matching, 48 kHz |
| im2025-sagasr | J. Im, J. Nam, "SAGA-SR", arXiv:2509.24924 | abstract | 4-32 to 44.1 kHz, text conditioning |
| jin2025-inference-scaling | Y. Jin, Z. Ye, Z. Tian et al., "Inference-time scaling for diffusion-based audio super-resolution", arXiv:2508.02391 | abstract | "high-variance and quality-limited outputs" |
| kuznetsov2026-fastwave | N. Kuznetsov, M. Kaledin, "FastWave", arXiv:2603.04122 | abstract | about 50 GFLOPs, 1.3 M parameters |
| abreu2026-fipasr | W. Abreu, L. W. P. Biscainho, "FiPA-SR", arXiv:2605.30594 | abstract | over 60x faster than AudioSR |
| moliner2022-behmgan | E. Moliner, V. Välimäki, "BEHM-GAN", arXiv:2204.06478 | abstract | BWE of historical music |
| melechovsky2025-sonicmaster | J. Melechovsky, A. Mehrish, A. Roy et al., "SonicMaster", arXiv:2508.03448 | abstract | text-controlled restoration and mastering |
| svento2026-loudar | M. Švento, E. Moliner, V. Kallinen et al., "Music restoration via latent operator optimization and diffusion model priors" (LOUDAR), arXiv:2608.01972 | abstract | restoration with unknown degradation |
| cho2026-hmr | S. Cho, J. Koo, R. Lafargue et al., "End-to-end historical music restoration in latent space", arXiv:2610.00607 | abstract | orchestral benchmark |
| deng2026-mpascnet | X. Deng, Y. Xia, Q. Kong, "MPASCNet", arXiv:2610.16416 | abstract | claims to outperform Apollo on MP3, 6.49 M parameters |
| welker2025-streamfm | S. Welker, B. Lay, M. Hillemann et al., "Real-time streamable generative speech restoration with flow matching" (Stream.FM), arXiv:2512.19442 | abstract | 48 ms total latency |
| verdant2025-rcnet | A. Verdant, W. Guicquero, J. Chossat, "RCNet: ΔΣ IADCs as recurrent autoencoders", arXiv:2506.16903 | abstract | ΔΣ ADC trained as an RNN |
| mayr2014-snn | C. Mayr, R. Schüffny, "Applying spiking neural nets to noise shaping", arXiv:1408.1938 | abstract | spiking networks as noise shapers |
| sharma2026-vocos | Y. Sharma, "Fast and flexible audio bandwidth extension via Vocos", arXiv:2603.07285 | part | RTF 0.0001 (A100), 0.0053 (8-core CPU); crossover keeps the low band |
| koops2026-geometry | H. V. Koops, H. H. Tan, E. Quinton, "On the geometry of music bandwidth extension in latent spaces of audio codecs", arXiv:2608.03721 | part | one added latent vector competitive with large diffusion models |
| giovannelli-tracking | J.-F. Giovannelli, J. Idier, R. Boubertakh, A. Herment, "Unsupervised frequency tracking beyond the Nyquist frequency using Markov chains", IEEE Trans. Signal Processing; arXiv:0908.3258 | part: abstract, introduction | alias inversion from smoothness of a frequency track (Doppler) |
| fonte-us5815101 | G. C. A. Fonte, "Method and system for removing and/or measuring aliased signals", US 5,815,101, 1998 | first page | aliases found by sampling twice at two rates |
| gao2022-unfolding | Z. Gao, M. Tang, A. Li, Y. Chen, "An audio frequency unfolding framework for ultra-low sampling rate sensors", ISQED 2022, doi 10.1109/ISQED54688.2022.9806149 | abstract (search result) | learned unfolding of aliased speech, 2 → 16 kHz, judged by speech recognition |
| valimaki-huovilainen2007 | V. Välimäki, A. Huovilainen, "Antialiasing oscillators in subtractive synthesis", IEEE Signal Processing Magazine, 2007 | snippet (Scholar) | in vibrato or glissando some aliases move "in the opposite direction" |

## Quantisation, converters and prior art for the ladder and pattern ideas

| key | source | read | what it gave |
|---|---|---|---|
| quevedo-goodwin2005 | D. E. Quevedo, G. C. Goodwin, "Multistep optimal analog-to-digital conversion", IEEE Trans. Circuits Syst. I 52(3), 2005 | abstract (search snippet and landing page) | finite-alphabet MPC formulation of conversion |
| quevedo2007-naive | D. E. Quevedo, C. Müller, G. C. Goodwin, "Conditions for optimality of naïve quantized finite horizon control", Int. J. Control 80(5):706-720, 2007 | first page and abstract (figshare viewer) | the naive quantised law (ΣΔ's) is optimal for horizon 1; longer horizons only for first-order plants |
| derpich2008-sfq | M. S. Derpich, D. E. Quevedo, G. C. Goodwin, "Conditions for optimality of scalar feedback quantization", ICASSP 2008 | abstract | when scalar feedback quantisation is optimal |
| zamir2007-rdf | R. Zamir, Y. Kochman, U. Erez, "Achieving the Gaussian rate-distortion function by prediction", IEEE Trans. IT 54(7):3354-3364, 2008; arXiv:0711.1766 | part: abstract, introduction, ECDQ section | noise-feedback (DPCM) with a scalar quantiser reaches the RDF up to the scalar space-filling loss |
| craven1993-pwm | P. Craven, "Toward the 24-bit DAC: novel noise-shaping topologies incorporating correction for the nonlinearity in a PWM output stage", J. AES 41(5):291-313, 1993 | secondary (the patent `craven-us5784017` was read instead) | prior art for topic 07's moment-shaped placement |
| craven-us5784017 | P. G. Craven, "Analogue and digital convertors using pulse edge modulators with non-linearity error correction", US 5,784,017 (priority GB 1991; granted 1998; division of US 5,548,286), expired | part: background, summary, first embodiment (figures 7-11), claim 1 | moment analysis and least-squares impulse tables inside a noise-shaping loop; cites Larson 1988 and Cataltepe 1989 |
| frey-loeliger2007 | M. Frey, H.-A. Loeliger, "On the static resolution of digitally corrected analog-to-digital and digital-to-analog converters with low-precision components", IEEE Trans. Circuits Syst. I 54(1):229-237, 2007 | part: first pages | known mismatch costs little static resolution |
| ohno2016-rd | S. Ohno, T. Shiraki, M. R. Tariq, M. Nagahara, "Rate-distortion analysis of quantizers with error feedback", arXiv:1609.01383, 2016 | abstract | optimal error-feedback filter by one parameter; bits against error |
| cataltepe1989 | T. Cataltepe, A. R. Kramer, L. E. Larson, G. C. Temes, R. H. Walden, "Digitally corrected multi-bit ΣΔ data converters", ISCAS 1989, pp. 647-650 | secondary | measured DAC levels corrected digitally: the known-level principle, ADC side |
| dyer2016-isscc | K. Dyer, "Calibration and dynamic matching in data converters", ISSCC 2016 tutorial slides | part | calibration and DEM landscape |
| oko-odion2025 | E. Oko-Odion, I. Bruce, E. Nti Darko, M. Crabb, D. Chen, "Universal digital calibration of mismatched DACs ...", Signals (MDPI) 6(4):65, 2025 | abstract | predistortion calibration with redundancy, 14-bit silicon |
| adams2005-slides | R. Adams, "Sigma-delta: new algorithms and techniques", tutorial slides, Analog Devices / UMD CSCAMM workshop, 2005 | part: master/slave scrambling, PWM, mismatch shaping | many one-bit modulators forced to sum to a multi-bit modulator: prior art for pattern placement |
| isi-shaping | A. Sanyal et al., "An enhanced ISI shaping technique for multi-bit ΔΣ DACs" and "Dynamic element matching with signal-independent element transition rates", TCAS-I 2015; J. Remple, I. Galton, ISI scrambling, JSSC 2021 | search results (titles, snippets) | ISI-shaping pattern selection lineage (after Risbo et al.) |
| diyaudio-denafrips-p6 | diyAudio forum, "Denafrips discrete R2R multibit", page 6, posts #116 (Soekris) and #118 (user, 2020-07-15) | full (page) | (d) claim: FPGA-based models "do auto calibration through FPGA"; modules alone cannot |
| yoneya-us10892774 | A. Yoneya (Nagoya Institute of Technology), "Re-quantization device having noise shaping function ...", US 10,892,774 B2, filed 2018-09-26, granted 2021-01-12 (JP 2017-191237, 2018-093145) | full text; figures 3-9 seen | look-ahead choice of a bounded added signal; 10-bit example, 0.72 against 1.89 LSB rms total |
| sony-xm6-lookahead | Sony Japan, WH-1000XM6 developer interview, sony.jp/feature/products/music/250523 | part: the QN3 passage | (c) look-ahead noise shaper in QN3, guidance from Nagoya Institute of Technology |
| stereosound-xm6 | R. Asakura, interview with Sony engineers, Stereo Sound ONLINE, report 126 | part: the D/A passage | (c) few samples ahead; largest amplitude of the added noise is set |
| waseda-lookahead | Programme of a 1-bit audio meeting at Waseda; talk by Yoneya and a Sony engineer | the abstract | (c) the look-ahead method "was fitted to the WH-1000XM6" |
| goodwin2003-mhoq | G. C. Goodwin, D. E. Quevedo, D. McGrath, "Moving-horizon optimal quantizer for audio signals", J. AES 51(3):138-149, 2003 | full (12 pages) | F uses 0.664, the printed H 0.644; only 0.664 follows from F. The method, N = 1 equals the noise shaper for any level set, dithered cost, 3-5 bit test on full-range white noise |
| eielsen-fleming2017 | A. A. Eielsen, A. J. Fleming, "Existing methods for improving the accuracy of digital-to-analog converters", Rev. Sci. Instrum. 88, 094702, 2017 (author's version, University of Newcastle) | part: set-up, noise-shaping sections, Table I; read in full by topic 06 | known-level shaper on a real 16-bit ladder: +12 dB at 99 Hz, +3 dB at 999 Hz |
| adhikari2024-mpc-dac | B. Adhikari, R. van der Rots, J. Leth, A. A. Eielsen, "Linearisation of digital-to-analog converters by model predictive control", IFAC-PapersOnLine 58(18):92-98, 2024; preprint engrXiv DOI 10.31224/3551 | full | MHOQ with a level table, on a 16-bit DAC cut to 8 bits with an *emulated* INL: SINAD 41.5 → 67.0 dB (68.6 without INL); noise shaper only simulated |
| adhikari2025-mhoq-ns | B. Adhikari, J. Leth, A. A. Eielsen, "Noise-shaping filter synthesis for moving horizon optimal quantisation", engrXiv preprint 4416, 2025; by its abstract the same work as "Enhancing digital-to-analog converters' performance ...", IFAC-PapersOnLine 59, 2025 | full except the LMI derivation | simulation only; longer horizons bring "no significant improvement" |
| faza-leth-eielsen | A. Faza, J. Leth, A. A. Eielsen, "Optimised spectral density shaping of quantisation error using adaptive dithering", engrXiv preprint 4642 | abstract and references | feed-forward (dither) PSD shaping as an alternative to feedback; confirmed the Adhikari 2024 reference |
| sonobat-aliasing; prosig-orders | "Understanding aliasing", sonobat.com/understanding-aliasing; "Aliasing, orders and wagon wheels", Prosig blog | snippets | mirrored motion known in bat-call analysis and in order analysis of machines |
| vold-kalman | Vold-Kalman order-tracking literature (separates close and crossing orders below Nyquist) | snippets | the joint tracker suggested in `model-based-reconstruction.md` §3b |
| slym-aliasing | "What is aliasing in audio? Oversampling explained", soundslikeyoumusic.com, 2026 | snippet | (d) "when the note moves, some of the aliases move the opposite way": the mirrored motion is common knowledge |
| archimago2015 | already in topic 05's sources (linear vs minimum phase internet blind test) | not re-read | a fresh search found nothing beyond topic 05's set |

## Searches (Google)

g01 YY filter and Sanyo; g02 aliasing detection and mirrored FM; g03 alias removal and sinusoidal models; g04
Quevedo-Goodwin quantisation; g05 Derpich scalar feedback quantisation; g06 Craven PWM 24-bit; g07 R-2R calibration
and noise shaping; g08 Cataltepe digitally corrected converters; g09 audio R-2R bit-weight correction; g10 audio
forensics of anti-alias filters and resampling; g11 learned delta-sigma and noise shaping; g12 ISI shaping and
pattern selection; g13 noise-feedback rate-distortion; g14 listening tests of filter length and phase; g15 the
moving-horizon audio quantiser; g16 and g17 DAC linearisation by MPC (Adhikari et al.); g18 opposite motion of
aliased partials. Later searches: web and Google Scholar pages on the moving-horizon quantiser and mirrored alias motion, and three web searches on alias tracking and
unfolding of harmonics.

## Computed here
| key | script | output |
|---|---|---|
| sd-hinf | `scripts/sd_hinf.py`: per-alias-family H∞ (Parrott floor) and H2 for five designs, two music models, two ADCs, 16/24-bit | `scripts/out/sd_hinf.out` |
| sd-wiener | `scripts/sd_wiener.py`: analog error by band and term on a 2^22 grid, including finite FIR Wiener designs | `scripts/out/sd_wiener.out` |
| alias-separation | `scripts/alias_separation.py`: harmonic tone through a half-band ADC; pass, droop-corrected, oracle Wiener, harmonic model (f0; f0 and B), oracle, blind FM-sign tracker; four cases | `scripts/out/alias_separation.out` |
| mpc-ladder | `scripts/mpc_ladder.py`: look-ahead (horizon 1-3) against error-feedback shaping on uniform and mismatched 8-bit ladder levels, dithered and not | `scripts/out/mpc_ladder.out` |
| phase-switch-comb | `scripts/phase_switch_comb.py`: mid-fade gain of a linear/minimum-phase cross-fade for two 44.1k filters | `scripts/out/phase_switch_comb.out` |
| hinf-finite-delay | `scripts/hinf_finite_delay.py`: H∞ against H2 with a fixed zero-order hold, delays 0-8 and unlimited; treble response of the published configurations | `scripts/out/hinf_finite_delay.out` |
| cell-bound | `scripts/cell_bound_conditions.py`: the per-cell bound with correlated alias, plain baseline, and short bursts | `scripts/out/cell_bound_conditions.out` |
| alias-robustness | `scripts/alias_robustness.py`: the FM-sign tracker with a real FIR ADC, noise, weak partials, inharmonicity, glide, two notes | `scripts/out/alias_robustness.out` |
| lookahead-lattice | `scripts/lookahead_lattice.py`: look-ahead search with non-integer NTFs, and Adhikari's 4-bit case | `scripts/out/lookahead_lattice.out` |
| goodwin-mhoq | `scripts/goodwin_mhoq.py`: the 2003 test repeated, with and without headroom and dither; the 4-bit sine of Adhikari et al. at several amplitudes | `scripts/out/goodwin_mhoq.out` |
| yoneya-lookahead | `scripts/yoneya_lookahead.py`: the patent's example repeated; total, peak and weighted error; best ordinary shaper with limited total noise | `scripts/out/yoneya_lookahead.out` |
