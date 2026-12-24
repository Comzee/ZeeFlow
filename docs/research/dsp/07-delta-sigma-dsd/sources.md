# Sources for 07-delta-sigma-dsd

Every key used in this folder's docs.
Read status: **full** (read in full), **part** (which part), **abstract**, **secondary** (someone describing it).
Dates read: 2026-12-21. Paywalled or unreachable items are in [still to read](../still-to-read.md).

## Added by the second reading (2026-12-22)

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| Risbo94 | L. Risbo, *Σ-Δ Modulators: Stability Analysis and Optimization*, PhD thesis, DTU, 1994 | https://orbit.dtu.dk/files/5274022/Binder1.pdf | part, most of it. In full: §2.6-3.5, 3.8-3.10, ch. 4-10, App. A, App. C from C.3.1. Skimmed: §3.7. Not read: ch. 1, §2.1-2.5, §3.6, App. C.1-C.2. App. B is a scan of Risbo93 without text | Gaussian stability criterion, table 6.2, S_min and F_max, reliability, escape rate, dither threshold, back-step, jitter and rise/fall error. Title page 16 June 1994; the DTU record says 1995 |
| Risbo95 | L. Risbo, "On the design of tone-free ΣΔ modulators", IEEE TCAS-II 42(1), 1995 | https://orbit.dtu.dk/files/4155765/Risbo.pdf | part: abstract, §I, §V-VI | dither 9 dB better than chaos |
| Risbo93 | L. Risbo, "Improved stability and performance from sigma-delta modulators using 1-bit vector quantization", ISCAS 1993 | doi 10.1109/ISCAS.1993.393985 (DTU Orbit copy) | abstract, introduction | the vector quantiser |
| Craven-US5784017 | P. G. Craven, US patent 5,784,017, granted 1998, priority 1991 (converter with a pulse-width modulator inside noise shaping) | Google Patents, US5784017A | part: description around figs 7-11, claims 1-6 | "moment analysis" of pulse errors, fed back through the shaper; found in topic 13 |
| Craven-US6232899 | P. G. Craven, US patent 6,232,899, priority 1991, granted 2001 | https://patents.google.com/patent/US6232899B1/en | part: the text around figs 4A-4C and 17 | symmetric (palindromic) words sent out serially |
| McCue15 | J. J. McCue, *An interleaved multi-mode ΔΣ RF-DAC…*, PhD dissertation, Ohio State, 2015 | – | secondary | independent even and odd modulators |
| Coleman99 | J. O. Coleman, D. P. Scholnik, "Vector switching…", MWSCAS 1999 | https://www.csee.umbc.edu/~dschol2/mwscas99sd/mwscas99sd.pdf | part: introduction, error model, quantiser | vector mismatch shaping with pulse-timing errors |
| Scholnik00 | D. P. Scholnik, J. O. Coleman, joint-shaping paper, 2000 | same site | part: introduction, model | error matrix, vector quantiser classes |
| Sanyal15 | A. Sanyal et al., "Dynamic element matching with signal-independent element transition rates for multibit ΔΣ modulators", IEEE TCAS-I 62(5), 2015 | author's laboratory copy | part: abstract, §I | constant transition rate against ISI |
| dsd-upsample | DSD Toolbox, `dsd-upsample-rs`, commit ccf1922, 2026-12-21 (MIT/Apache; docs CC BY 4.0) | https://github.com/dsd-toolbox/dsd-upsample-rs | docs: modulator-design (most), trellis note (part), DSD512/1024 design (part); code not read | independent stability limits, rejected ideas, trellis with state-energy cost |
| ASR-1bit | Audio Science Review thread "Signal Processing Techniques for 1-Bit Streams (e.g., DSD)", September to October 2026 | https://www.audiosciencereview.com/forum/index.php?threads/signal-processing-techniques-for-1-bit-streams-e-g-dsd.73177/ | full text of page 1, diagrams not | category (d): Sony and Philips 1-bit editing, reference list |
| foo-trellis | mann1x, `foo_dsd_trellis`, commit bea2d20, 2026-04-08 | https://github.com/mann1x/foo_dsd_trellis | README (part), `ntf.h`, `precorr.h` | SoX trellis port, PreCorr, time-split stitching |
| Poikosoft | J. Poikolainen, Poikosoft DSD Encoder v14, commit 310ee03, 2026-11-07 (LGPL) | https://github.com/jukkapoiko/Poikosoft-DSD-Encoder | README, coefficient table | 28-bit guard, 8th-order tables to DSD2048 |
| AS-20415 | Audiophile Style thread "on the DSD debate, and a couple of interesting papers" | https://audiophilestyle.com/forums/topic/20415-on-the-dsd-debate-and-a-couple-of-interesting-papers/ | search snippet only | DSD-wide working (category (d)) |
| PF66 | Positive Feedback, issue 66, DSD article | https://positive-feedback.com/Issue66/dsd.htm | DSD-wide passages | DSD-wide = 2.8 MHz, 8 bits (secondary) |
| MT-022 | W. Kester, Analog Devices tutorial MT-022 | https://www.analog.com/media/en/training-seminars/tutorials/MT-022.pdf | the history part | Cutler 1954, Inose et al. 1962 |
| Razavi16 | B. Razavi, "The Delta-Sigma Modulator", IEEE SSC Magazine, 2016 | https://www.seas.ucla.edu/brweb/papers/Journals/BRSpring16DeltaSigma.pdf | search snippet only | cites the 1962 paper |
| Philips-BS | S. S. Nethisinghe, *Bitstream Conversion*, Philips Components, 1988, 3rd update 1991 | DutchAudioClassics scan | opening pages | date and maker of the Bitstream chips |

Opened and not used for any claim: Kiss 2004, Yu 2013, Welz 2001/2002, Galton 1993 and 1997 (patent), Hamoui, Ausiello 2009, Aziz 1996, Soell 2008, Schreier's
lecture slides.

## Theses, papers, books, standards

| Key | Authors, title, venue, year | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| J10 | E. Janssen, *Look-ahead sigma-delta modulation and its application to Super Audio CD*, PhD thesis, TU Eindhoven, 2010, doi:10.6100/IR691188 | https://pure.tue.nl/ws/files/3360257/691188.pdf | part: ch. 5.1-5.4, 5.7, 7.7, 8.4-8.5, 9.1-9.3, 10.1, 11, 12, 13, app. A, B | look-ahead, trellis, efficient trellis, pruned tree; SDM1/SDM2 loop filters; stability corner; DST overview |
| LV01 | S. P. Lipshitz, J. Vanderkooy, "Why 1-bit sigma-delta conversion is unsuitable for high-quality applications", AES 110th Conv., Amsterdam, 2001, preprint 5395 | https://sjeng.org/ftp/SACD.pdf | full (pp. 1-8; reference list skimmed) | the case against 1-bit; Lip7ZP; dither and noise-modulation numbers; PCM alternatives |
| M96 | A. J. Magrath, *Algorithms and architectures for high resolution sigma-delta converters*, PhD thesis, King's College London, 1996 | https://kclpure.kcl.ac.uk/ws/portalfiles/portal/2925464/387587.pdf | part: contents, ch. 2 (§2.2-2.5), App. E.2 | quasi-linear models, limit cycles, adaptive/clipping/reset stabilisers, Risbo's VQ, jitter and rise/fall models |
| W97 | R. A. Wannamaker, *The theory of dithered quantization*, PhD thesis, U. Waterloo, 1997 | (the [engineering page on noise shaping](../../engineering/noise-shaping.md)) | part | dither in feedback quantisers (background) |
| Stuart | J. R. Stuart, "Coding for high-resolution audio systems", JAES 52(3), 2004 | – | part | DSD64 vs PCM noise floors (background) |
| DST | R. Schreier, *The Delta-Sigma Toolbox* v7.3 documentation, 2009 | https://www.eecis.udel.edu/~vsaxena/courses/ece697A/docs/DSToolbox.pdf | part: synthesizeNTF, synthesizeChebyshevNTF, clans, realizeNTF, stuffABCD, scaleABCD, findPIS | NTF synthesis, structures, scaling, invariant sets |
| Sch-slides | R. Schreier, "Higher-order ΔΣ modulators and the ΔΣ Toolbox", lecture slides (ECE1371, U. Toronto) | – | full | MODN law, optimal zeros, Lee rule, multibit stability, structures |
| pyDS | G. Venturini et al., python-deltasigma 0.2.2 | https://python-deltasigma.readthedocs.io | full (`synthesizeNTF`, `ds_optzeros` modules) | NTF synthesis code |
| NY12 | M. Nagahara, Y. Yamamoto, "Frequency-domain min-max optimization of noise-shaping delta-sigma modulators", IEEE Trans. Signal Processing 60(6), 2012 | https://arxiv.org/abs/1308.0650 | abstract + introduction | min-max FIR NTF via KYP/LMI; H∞ stability condition |
| RJ03 | D. Reefman, E. Janssen, "One-bit audio: an overview", Philips Research, 2003-10-31 (hosted by Sonic Studio) | https://www.sonicstudio.com/pdf/papers/1bitOverview.pdf | part: abstract, contents, §4.2.2, §6.1-6.2.1, §7 | dither numbers, SDPC, step-back family, Philips position in the debate |
| Hann18 | B. C. Hannigan, *On the Design of Stable, High Performance Sigma Delta Modulators*, MASc thesis, University of British Columbia, 2018 | https://open.library.ubc.ca/media/stream/pdf/24/1.0375830/4 | full (ch. 1-6; the appendix with matrix derivations not) | the Gaussian and one-norm criteria as design constraints; five designs with simulated stable ranges |
| Harpe03 | P. J. A. Harpe, *Trellis-type sigma delta modulators for Super Audio CD applications*, report, TU Eindhoven / Philips, 2003 | http://www.pieterharpe.nl/docs/report_trunc.pdf | part: summary, introduction, ch. 2 (overview, §1.5, §3), ch. 3 (§1, §2.2, §3), ch. 5 §1, conclusions; ch. 4 and the program listings skimmed | efficient trellis: M independent of N, better at fixed cost; noise-spectrum model |
| RRJS02 | J. D. Reiss, D. Reefman, E. Janssen, M. B. Sandler, "Improved compression of DSD for Super Audio CD", AES 112th Conv., Munich, 2002 | – | part: abstract, introduction, conclusion | DST context; lossy PGM compression judged unacceptable |
| SB2 | Philips/Sony, *Super Audio CD System Description, Part 2: Audio Specification* v2.0, 2004 (Scarlet Book) | https://archive.org/details/super-audio-cd-system-description | part: Annexes A, D, E, F; DST definitions | levels, modulation limits, ultrasonic limit, analog output, DST rules |
| Kato02 | H. Kato, "Trellis noise-shaping converters and 1-bit digital audio", AES 112th Conv., 2002, preprint 5615 | AES e-lib 11386 | full (reference list cut short) | trellis SDM; noise against peak gain and trellis order |
| HRJ03 | P. Harpe, D. Reefman, E. Janssen, "Efficient trellis-type sigma delta modulator", AES 114th Conv., 2003, preprint 5845 | AES e-lib 12575 | full | efficient trellis; odds that the n-th best path wins |
| RJ02 | D. Reefman, E. Janssen, "Enhanced sigma delta structures for Super Audio CD applications", AES 112th Conv., Munich, 2002, preprint 5616 | AES e-lib 11395 | full | introduces pre-correction (SDPC), with phase correction and cascading |
| RJ04 | D. Reefman, E. Janssen, "One-bit audio: an overview", JAES 52(3), March 2004, pp. 166-189 | JAES (print issue) | full except the reference list and the end of app. B | journal version of RJ03; stable-range table; limit cycles and where to dither |
| Angus03 | J. A. S. Angus, "Tree based lookahead sigma delta modulators", AES 114th Conv., 2003, preprint 5825 | AES e-lib 12487 | full | full tree, pruning, relation to the trellis |
| Angus06 | J. A. S. Angus, "A comparison of the 'pruned-tree' versus 'stack' algorithms for look-ahead sigma-delta modulators", JAES 54(6), 2006, pp. 477-494 | AES e-lib | part: abstract, §0, §3-6, start of §7, §9 (end)-11; skimmed §1-2, §8 | path counts by level, cost of the algorithms |
| Angus03-06 | J. A. S. Angus, the two papers in between: AES 115 (2003, 5950), AES 117 (2004, 6281) | AES e-lib | abstracts | tree and stack algorithms |
| Ang04 | J. A. S. Angus, "A new method of applying high levels of dither to sigma-delta modulators", AES 117th Conv., San Francisco, 2004, preprint 6296 | AES e-lib 12953 | full | overload point, overload control, two-level dither, sign-flipped dither |
| Nors95 | S. R. Norsworthy, "Dynamic dithering of delta-sigma modulators", AES 99th Conv., 1995, preprint 4103 | – | secondary (cited and summarised by Ang04) | signal-dependent dither |
| Haw88 | M. O. J. Hawksford, "Multi-level to 1-bit transformations for applications in digital-to-analogue converters using oversampling and noise shaping", Proc. Institute of Acoustics 10(7), 1988, pp. 129-150 | https://web.archive.org/web/2025id_/https://www.ioa.org.uk/system/files/publications/MO%20HAWKSFORD%20MULTI-LEVEL%20TO%201-BIT%20TRANSFORMATIONS%20FOR%20APPLICATIONS%20IN%20DIGITAL-TO-ANALOGUE%20CONVERTERS%20USING%20OVERSAMPLING.pdf | full (tables and plots from the page images; the text is OCR) | multi-level shaper, then a fixed table of selected symmetric words |
| Haw87 | M. O. J. Hawksford, "Oversampling and noise shaping for digital to analogue conversion", Reproduced Sound 3, Institute of Acoustics, 1987, pp. 151-175 | Internet Archive, as Haw88 | part: conclusion | DAC errors behind a high-order shaper; topic 06 |
| Ang01 | J. A. S. Angus, "Achieving effective dither in the Super Audio CD format", Proc. Institute of Acoustics 23(8), 2001, pp. 221-230 | Internet Archive, as Haw88 | full | dither of twice the effective in-band step; first-order evidence only |
| CA93 | N. M. Casey, J. A. S. Angus, "One bit digital processing of audio signals", Proc. Institute of Acoustics 15(7), 1993, pp. 255 ff. | Internet Archive, as Haw88 | full | filter section with 1-bit input, feedback and output |
| Haw04 | M. O. J. Hawksford, "Time-quantized frequency modulation, time-domain dither, dispersive codes, and parametrically controlled noise shaping in SDM", JAES 52(6), 2004, pp. 587-617 | AES e-lib 13009 | full | symmetric multi-level to two-level map, step-back in time, parametric shaping |
| Haw01 | M. O. J. Hawksford, JAES 49, 2001, pp. 480-497 (origin of the symmetric map) | – | secondary (ref. 13 of Haw04) | the map's first publication |
| Haw03 | M. O. J. Hawksford, "Parametrically controlled noise shaping in variable state-step-back pseudo-trellis SDM", AES 115th Conv., 2003, preprint 5877; also IEE Proc. Vision, Image and Signal Processing 152, 2005, pp. 87-96 | AES e-lib | abstract | step-back |
| NR01 | D. Reefman, P. Nuijten, "Why Direct Stream Digital is the best choice as a digital audio format", AES 110th Conv., 2001, preprint 5396 | AES e-lib 9902 | full except the end of the reference list | Philips' case; what "properly dithered" means there |
| VL01a | J. Vanderkooy, S. P. Lipshitz, "Towards a better understanding of 1-bit sigma-delta modulators" (part 1), AES 110th Conv., 2001, preprint 5398 | AES e-lib 9908 | full | idle-tone law, limit cycle, aggressive filter against dither |
| LV02a | S. P. Lipshitz, J. Vanderkooy, "… Part 2", AES 111th Conv., 2001, preprint 5477 | AES e-lib 9820 | full | three-level loops, two distortion mechanisms, chaos against dither |
| VL02 | J. Vanderkooy, S. P. Lipshitz, "… Part 3", AES 112th Conv., 2002, preprint 5620 | AES e-lib 11342 | full | no self-dither; subharmonics; dither on two and three levels |
| Grimm | Grimm Audio, "The DSD myth" (white paper, c. 2014) | https://www.grimmaudio.com/wp-content/uploads/dsd_myth.pdf | full | practitioner position: native DSD fine, PCM-sourced DSD not lossless; DXD history |
| Weiss | D. Weiss, "White paper on DSD – the SACD's audio coding", Weiss Engineering, 2014 | (weiss.ch white paper) | full | "would use a 6 bit format today"; processing needs PCM |
| vE99 | J. A. E. P. van Engelen, *Stability analysis and design of bandpass sigma delta modulators*, PhD thesis, TU Eindhoven, 1999, doi:10.6100/IR521243 | https://pure.tue.nl/ws/files/1546321/521243.pdf | part: §4.3 (chaos), §5.1 (stability definitions, Hein-Zakhor K-stability, idle patterns vs large-signal limit cycles), contents | practical meaning of stability; Risbo's chaotic loops |
| Camp07 | D. O. Campbell, *The sigma-delta modulator as a chaotic nonlinear dynamical system*, PhD thesis, U. Waterloo, 2007 | https://collectionscanada.ca/obj/thesescanada/vol2/OWTU/TC-OWTU-2700.pdf | abstract, contents | chaos for NTF zeros outside radius 2 (multi-bit, no overload); ∆²/6 error with RPDF |
| DS96 | C. Dunn, M. Sandler, "A comparison of dithered and chaotic sigma-delta modulators", JAES 44(4), 1996, pp. 227-244 (authors' copy) | http://www.scalatech.co.uk/papers/dunn_sandler_jaes_1996.pdf | part: abstract, §1, §4 (Table 3), §6 conclusions | minimum RPDF dither and 4-5 dB penalty per order; chaos costs 66 dB |
| CB13 | S. Callegari, F. Bizzarri, "Output filter aware optimization of the noise shaping properties of ΔΣ modulators via semi-definite programming", IEEE TCAS-I 60(9), 2013; arXiv 1302.3020v2 | https://arxiv.org/abs/1302.3020 | part: abstract, §I, §III-IV, examples | FIR NTF orders 30-50 optimised by SDP/KYP with a Lee constraint against the actual output filter, 2-6 dB gains |
| SZ95 | R. Schreier, B. Zhang, "Noise-shaped multibit D/A convertor employing unit elements", Electronics Letters 31(20), 1995, pp. 1712-1713 | https://analog-ic.com/Z_Assets/Reference/1995_%5BDEM%5D_Schreier_Noise-shapedmultbit_DA_convertor_employing_unit_elements.pdf | full (2 pages) | vector error-feedback mismatch shaping; basis of exp10 method C |
| Adams05 | R. Adams (Analog Devices), "Sigma-delta: new algorithms and techniques", slides, CSCAMM workshop, U. Maryland, 2005 | https://www.cscamm.umd.edu/programs/ocq05/adams/adams_ocq05.pdf | part: outline, multi-bit, noise-shaped segmentation | noise-shaped segmentation; dynamic hysteresis to cut transition rate |
| Knijff | H. Knijff, "Distortion mechanisms in 1-bit sigma-delta modulators", BSc report, U. Twente | https://essay.utwente.nl/fileshare/file/104677/Knijff_BA_EEMCS.pdf | abstract, §I-II | ADC-side, background only (not cited in the docs) |
| Aarts04 | R. M. Aarts et al., "Super audio CD" (overview, 2004) | https://www.sps.tue.nl/rmaarts/RMA_papers/aar04pu3.pdf | skimmed | background (not cited) |
| DGK10 | P. Deift, C. S. Güntürk, F. Krahmer, "An optimal family of exponentially accurate one-bit sigma-delta quantization schemes", arXiv 1001.5079, 2010 (journal version not checked) | https://arxiv.org/abs/1001.5079 | abstract | exponential accuracy `2^(-rλ)`, r < 1, best r ≈ 0.102 |
| Mel-US7187312 | J. L. Melanson (Cirrus Logic), US 7,187,312 B2, look-ahead delta-sigma modulator with natural and pattern responses (multiple-output IIR) | https://patents.google.com/patent/US7187312B2/en | part: abstract, background, summary | superposition split of look-ahead cost |
| McG-US6373416 | D. S. McGrath (Lake DSP), US 6,373,416 B1, "Lookahead sigma-delta modulator", priority 1998-03-31, granted 2002-04-16 | https://patents.google.com/patent/US6373416B1/en | full (text and claims; figures not seen) | block look-ahead before Kato; m-bit claim |
| Goodwin03 | G. C. Goodwin, D. E. Quevedo, D. McGrath, "Moving-horizon optimal quantizer for audio signals", JAES 51(3), March 2003, from p. 138 | see `../13-frontier-optimal-reconstruction/sources.md` | part: introduction, §1 start, cost function in §2, end of §8, references (topic 13 read it in full) | multi-bit look-ahead; cites the patent and UZ76 |
| UZ76 | J. Uddenfeldt, L. H. Zetterberg, "Algorithms for delayed encoding in delta modulation with speech-like signals", IEEE Trans. Commun. 24, June 1976, pp. 653-658 | – | secondary (one sentence in Goodwin03) | early delayed decision |
| Mel-US7148830 | J. L. Melanson (Cirrus Logic), US 7,148,830 B2, look-ahead modulator with pruning of output candidate vectors | https://patents.google.com/patent/US7148830B2/en | part: abstract, background | candidate pruning by natural/pattern match |
| Risbo-US8144043 | L. Risbo, R. Hezar, B. Kelleci, A. Bjoern-Josefsen (Texas Instruments), US 8,144,043 B2, "Shaping inter-symbol-interference in sigma delta converter" | https://patents.google.com/patent/US8144043B2/en | part: abstract, background, ISI loop description (Table 1) | per-element ISI shaping loops enforcing a constant average transition rate |
| ESS-US7116257 | D. D. Forman, A. M. Mallinson, S. Damphousse (ESS Technology), US 7,116,257 B1, multi-bit to PWM conversion with head and tail indicators | https://patents.google.com/patent/US7116257B1/en | abstract, summary, claim 1 | ESS's element-selection (head/tail) scheme; not slot-pattern shaping |
| Adams-US5977899 | R. W. Adams (Analog Devices), US 5,977,899 A, DAC using noise-shaped segmentation | https://patents.google.com/patent/US5977899A/en | abstract | splitter producing two noise-shaped sub-words |
| Mel-US20110050472 | J. L. Melanson, US 2011/0050472 A1, delta-sigma ADC with serialised quantiser output | https://patents.google.com/patent/US20110050472A1/en | abstract, claims skimmed | serialisation with redundant codes carrying side data (ADC link, not DSD shaping) |

## Vendors: HQPlayer / Signalyst, PGGB; forum posts (categories (c) and (d))

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| HQP3man | Signalyst, *HQPlayer 3 User Guide* (via Sonore) | – | part (§2.13-2.16) | DSD5/DSD7/ASDM list; "limited to 50% as per SACD specification" |
| HQP5man | Signalyst, *HQPlayer 5 Desktop User Guide* | signalyst.com downloads | part (SDM, DSD sections) | modulator list; headroom advice |
| HQP6man | Signalyst, *HQPlayer 6 Desktop User Guide* (2026) | signalyst.com downloads | part (§4.4 DSD sources, §4.5 SDM, modulator table) | generations 1-8, "extended compensation", "pseudo-multi-bit", AHM 4-bit/8-bit, DSD→PCM filters, SDM integrators |
| HQPd5-cl, HQPd6-cl | Signalyst, hqplayerd 5 and 6 Debian changelogs | signalyst.com downloads (packages) | full (modulator entries) | dates of EC, AHM, 4B/8B releases |
| Roon-JL | J. Laako's posts on the Roon community forum, found by the forum's search API | https://community.roonlabs.com/search.json?q=… | blurbs only | designer's remarks on AMSDM, AHM, limiters, dither, element counts |
| AS-1191 | Audiophile Style, "HQ Player" thread, page 1191 (2023-10-02/03, the designer's replies) | https://audiophilestyle.com/forums/topic/19715-hq-player/page/1191/ | dither-related posts | modulators dithered, output never bit-identical twice |
| AS-1212 | Audiophile Style, "HQ Player" thread, page 1212 (2023-11-29/30; posts by the designer, GoldenOne, bogi) | https://audiophilestyle.com/forums/topic/19715-hq-player/page/1212/ | full page | AMSDM/AHM lower SNR "but advantages" for DAC electronics; 512+fs vs regular EC |
| AS-1490 | Audiophile Style, "HQ Player" thread, page 1490 (user posts) | https://audiophilestyle.com/forums/topic/19715-hq-player/page/1490/ | AHM-related posts | AHM7EC8B lighter on CPU; one listener's preference (category (d)) |
| PGGB-how | Remastero, "How PGGB works: from decoding to PCM or DSD output" (vendor page, 2026) | https://www.remastero.com/how-it-works.html | full page text | 25th-order modulators, "about 133 bits", -800 dB at DSD2048, up to 256-bit precision (vendor claim) |
| DIYA-DSC2 | DIYAudio thread "Simple DSD modulator for DSC2" (olo111, PJotr25 and others, 2021-2026) | https://www.diyaudio.com/community/threads/simple-dsd-modulator-for-dsc2.370177/ | page 1 (opening post with its 2023-2025 updates) | FPGA modulator chain, orders chosen |
| DIYA-RTZ | DIYAudio thread "Return-to-zero shift register FIRDAC" (MarcelvdG, 2021-2026) | https://www.diyaudio.com/community/threads/return-to-zero-shift-register-firdac.379406/ | page 1 (opening post with its updates) | RTZ vs non-RTZ low-level distortion, about 20 dB (designer's report) |
| NDSD-noise | NativeDSD help centre, "DSD noise, bit rates, and what our conversions do", 2026-11-18 | https://help.nativedsd.com/en/articles/94836-dsd-noise-bit-rates-and-what-our-conversions-do | full | higher-rate editions from DSD masters keep the DSD64 ultrasonic noise (vendor statement) |
| Merging-guide | Merging Technologies, *Pyramix workflow guide: DSD and DXD production*, 2020 | https://www.merging.com/uploads/assets/Merging_pdfs/Merging_Technologies_DSD-DXD_Production_Guide.pdf | part: SDM types, HF-noise (Annex D) remedy, publishing formats | SDM B/D/E(Trellis)/Meco descriptions (vendor) |
| sautium-atlas | third-party atlas of HQPlayer 6.2.3 bitstream measurements | see `../09-hqplayer-and-commercial-upsamplers/sources.md` | secondary (topic 09's extraction) | idle in-band floors per modulator |


## Code

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| SoX-sdm | M. Rullgård, SoX fork `src/sdm.c`, `sdm.h`, `sdm_x86.h`, `dsdiff.c`, `dsf.c` (LGPL 2.1), 2015 | https://github.com/mansr/sox | full (`sdm.c`, `sdm.h`) | clans/sdm filter tables, loop structure, efficient trellis |
| soxng-wiki | sox_ng wiki, "DSD Encoding" (primer by a user, barstoolbluz), Codeberg | https://codeberg.org/sox_ng/sox_ng/wiki/DSD-Encoding | full | sox_ng carries SoX-DSD's sdm; per-rate CLANS advice, trellis options |
| dgmod | wcde, dgmod, commit ce3129b3, no licence stated (read only, not to be copied) | https://github.com/wcde/dgmod | code read (`src/dsp/FixedEdge.h`, `.cpp`) | fixed-edge 1-bit code |

## DACs, datasheets, measurements

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| AK4497 | AKM, AK4497EQ datasheet | akm.com | part (DSD mode, DSD filter, volume bypass) | DSD filter response, DSDD bypass, 25-75 % duty note |
| CS43198 | Cirrus Logic, CS43198 datasheet DS1156F2 | cirrus.com | part (features, Table 3-5) | DSD processor, Direct DSD performance |
| ES9039 | ESS, ES9039PRO/ES9039MPRO datasheet v0.3.2 | esstech.com | part (features, digital signal path) | DSD path through FIR, volume, ASRC, modulators |
| TI-1795 | Texas Instruments, PCM1795 datasheet SLES248A | ti.com | part (DSD mode, analog FIR, OS bits) | analog FIR responses and gains |
| DSC1-390 | J. Laako, "Open hardware DAC" (DSC1), Audiophile Style blog, 2014 | https://audiophilestyle.com/blogs/blog/83-miskas-blog/ | full | "direct 1-bit, 33-level", CIC + Sallen-Key, DSD128+ |
| DSC1-424, DSC1-425 | J. Laako, DSC1 measurement posts, 2014 | same blog | full | ultrasonic bump gone at DSD512; filter corner scales with rate |
| TA-HFN15 | Hi-Fi News review of T+A PDP 3000 HV (2015), with L. Wiemann quotes | hifinews.com | part (DSD section) | "weighted sum of delayed samples" 1-bit converter |
| Stph-DS | Stereophile, PS Audio PerfectWave DirectStream review and measurements | https://stereophile.com/content/ps-audio-perfectwave-directstream-da-processor | part | FPGA architecture (28.224 MHz → DSD128) |
| HFN-DS2 | Hi-Fi News, "PS Audio DirectStream DAC 2 … Bitstream Bonus" | hifinews.com | full | Mk2: 56.448 MHz 1-bit then 5.6 MHz output |
| Arch14 | Archimago, "A comparison of DSD encoders & decoders (KORG AudioGate, JRiver MC, Weiss Saracon)", 2014-04-11 | https://archimago.blogspot.com/2014/04/analysis-comparison-of-dsd-encoders.html | full | encoder comparison through a DAC |
| Arch19 | Archimago, "Measurements: a look at HQPlayer 3.25", 2019-02-17 | https://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html | part (SDM sections) | HQPlayer modulators through an Oppo UDP-205 |
| Arch21 | Archimago, "Measurements: a look at DSD and using SoX", 2021-10-02 | https://archimago.blogspot.com/2021/10/measurements-look-at-dsd-and-using-sox.html | full | SoX-DSD sdm/clans, instability of sdm-8 |
| Arch22 | Archimago, "Notes on DAC DSD (1-bit PDM) measurements", 2022-06-18 | https://archimago.blogspot.com/2022/06/notes-on-dac-dsd-1-bit-pdm-measurements.html | full incl. comments | DAC results at DSD64-512; SACD level rules; clans-5 robustness |
| Arch15 | Archimago, "DSD decoders 2015" | https://archimago.blogspot.com/2015/04/analysis-dsd-decoders-2015-windows-mac.html | not read | – |

Also consulted but not cited: Stereophile Sony SCD-1 and T+A DAC 8 DSD pages, T+A DAC 8 DSD manual,
other AKM/ESS/TI/Cirrus datasheets, Wikipedia DSD and SACD pages.

## Video

| Key | Source | URL | Read | What it gave |
| --- | --- | --- | --- | --- |
| PSA-Ted | "Ted explains DSD", Paul McGowan's PS Audio channel, Ted Smith (PS Audio DirectStream designer) | https://www.youtube.com/watch?v=xafLYw6EuZ4 | full transcript (auto subtitles) | vendor view: 1-bit output turns rail sag directly into distortion (04:02); DAC chips run "four bits with noise shaping" plus element matching (05:33) |
| Putzeys-T2 | "Tech Talk: Bruno Putzeys on low-level distortion in DACs (part 2)", Best of High End channel | https://www.youtube.com/watch?v=Z17K1YQSC3o | full transcript (auto subtitles) | low-level distortion nearly level-independent; DC + small-tone test (09:10, 10:45); SINAD notch hides close sidebands |
| Mallinson-RMAF11 | "RMAF 11 Noise-shaping sigma-delta based DACs", Martin Mallinson (CTO, ESS Technology), Rocky Mountain Audio Fest 2011, uploaded by h0ll0wm9n | https://www.youtube.com/watch?v=8Mn5PrnZV-k | full transcript (auto subtitles) | ESS's account of 1-bit loop problems and Hyperstream (vendor claim) |

Video searches: "DSD sigma delta modulator 1-bit audio talk" (lectures on ADC design, consumer explainers; PSA-Ted
kept), "Bruno Putzeys sigma delta DAC talk" (Putzeys-T2 and Mallinson-RMAF11 kept).

Read and not cited: euphonicreview.com, "Tiny quantizers, big impact: pseudo multi-bit delta sigma modulation"
(2024-06-07): a generic glossary with no sources or
numbers; it describes the ADC-side technique (parallel 1-bit quantisers), not HQPlayer's AMSDM.

