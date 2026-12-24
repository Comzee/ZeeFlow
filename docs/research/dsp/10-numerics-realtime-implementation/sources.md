# Sources for dsp-10 (numerics and real-time implementation)

Read level: **full**, **part** (which part), **abstract**, **secondary** (described by another
source). Evidence class in the docs: (a) established theory, (b) measured, (c) designer or vendor claim, (d) forum
opinion, (e) our derivation or computation, (f) our judgement.

## Internal (this repository)

| Key | What | Read | One line |
|---|---|---|---|
| paper-A2 | the [engineering notes](../../engineering/README.md) Part A2 §4 "FFT-based convolution for long FIRs, FFT libraries and numerical accuracy" | full | Wefers' cost formulas, Ooura/FFTW/pocketfft/PFFFT/KISS facts, Table 4.2 (FFT vs direct error to 131k taps), quiet-passage test, Ooura twiddle accuracy |
| paper-D | the [engineering notes](../../engineering/README.md) Part D §10-12 (bit-exact reproducibility) | part (§10 numbers, implications; §11-12 headings) | FMA contraction, FTZ/DAZ, x87 double rounding, subnormal penalty ~100x on this CPU, libm, reduction order |
| paper-F | the [engineering notes](../../engineering/README.md) Part F §17-18 (real-time Linux, KVM) | part (headings, §17.6-17.7) | PREEMPT_RT, isolation, mlock, huge pages, vCPU pinning on the hybrid 12900K |
| dsp02 | `../02-fir-design-long-filters/README.md`, `design-numerics.md` §1-2 | part | design floor of a double million-tap table ≈ −265 dB; float32 taps cap a design near −157 dB |
| dsp03 | `../03-multirate-structures-and-src-code/README.md`, `fast-convolution-and-staging.md` §1-2, `open-questions-and-ideas.md` §2 | part | flop model (92 GFLOP/s direct, 0.15 OLS, 0.08 replication per channel at 1M taps x16), the request to measure 2^21-2^25 FFT throughput, libDSP's −97 dB wrap-around |
| dsp06 | `../06-dither-noise-shaping/README.md` | full | in-band floors at 705.6k: flat TPDF 24-bit −154 dBFS, a strong shaper −202 dBFS |
| dsp07 | `../07-delta-sigma-dsd/look-ahead-and-trellis-modulators.md` §5, `own-modulator-path.md` §5, `scripts/sdmcore.c` | part | plain loop 11 ns/sample scalar, pruned tree 0.19-6.3 µs/sample; EF-form equivalence of loop structures |
| dsp09 | `../09-hqplayer-and-commercial-upsamplers/hqplayer-modulators-shapers-and-pipeline.md` §4, §10; `chord-pggb-and-megatap-upsamplers.md` table and §3 | part | HQPlayer CUDA history and requirements, "GPU can offload filters and convolution, but not modulators", ASDM7EC 3x load; M Scaler XC7A200T 528 DSP cores; PGGB precision claims |

## Numerical analysis

| Key | Citation | URL | Read | Gave |
|---|---|---|---|---|
| fftw-acc | M. Frigo, S. G. Johnson, benchFFT accuracy results: method, comments, per-machine data (Ryzen 7 1800X 2017; Pentium 4 3.06 GHz 2004) | https://www.fftw.org/accuracy/ (+ `method.html`, `comments.html`, ftp raw `ryzen.tar.gz`, `arlx041.tar.gz`) | full (pages); raw data parsed | relative L2 errors per library and size; twiddle recurrences as the main error source |
| frigo2005 | M. Frigo, S. G. Johnson, "The design and implementation of FFTW3", Proc. IEEE 93(2):216-231, 2005 | https://www.fftw.org/fftw-paper-ieee.pdf | part (searched in full for accuracy; §VIII-B; planner, codelet sections) | O(√log n) error of all FFTW algorithms; planner, codelets, SIMD |
| johnson-frigo2008 | S. G. Johnson, M. Frigo, "Implementing FFTs in practice", ch. 11 of C. S. Burrus (ed.), *Fast Fourier Transforms*, Connexions 2008 | https://math.mit.edu/~stevenj/papers/JohnsonFr08-burrus.pdf | part (§6 accuracy full; memory-hierarchy sections) | worst O(log n), mean O(√log n); twiddle tables; two √n tables; cache-oblivious recursion |
| higham-mary2019 | N. J. Higham, T. Mary, "A new approach to probabilistic rounding error analysis", SIAM J. Sci. Comput. 41(5):A2815-A2835, 2019 | https://eprints.maths.manchester.ac.uk/2731/1/paper.pdf | part (§1-3 full, §4.1-4.2) | λ√n u constant; failure modes (constant data, large nonnegative sums) |
| bhm2020 | P. Blanchard, N. J. Higham, T. Mary, "A class of fast and accurate summation algorithms", SIAM J. Sci. Comput. 42(3):A1541-A1557, 2020 | https://eprints.maths.manchester.ac.uk/2748/1/paper.pdf | part (§1-4 full, §5.1) | bounds for recursive, blocked, pairwise, compensated, FABsum; costs |
| oro2005 | T. Ogita, S. M. Rump, S. Oishi, "Accurate sum and dot product", SIAM J. Sci. Comput. 26(6):1955-1988, 2005 | https://www.tuhh.de/ti3/paper/rump/OgRuOi05.pdf | part (§1-6 statements and tables; proofs skimmed) | TwoSum, TwoProductFMA, Sum2, Dot2 (Prop. 5.5), DotK; timings |
| kahan1965 | W. Kahan, "Pracniques: further remarks on reducing truncation errors", Comm. ACM 8(1):40, 1965 | doi 10.1145/363707.363723 | secondary (via oro2005, bhm2020) | compensated summation, bound 2u + O(nu²) |
| neumaier1974 | A. Neumaier, "Rundungsfehleranalyse einiger Verfahren zur Summation endlicher Summen", ZAMM 54(1):39-51, 1974 | doi 10.1002/zamm.19740540106 | secondary (via oro2005) | improved compensated summation |
| weinstein1969 | C. J. Weinstein, "Quantization effects in digital filters", MIT Lincoln Lab TR-468 (PhD thesis), 1969 | https://www.ll.mit.edu/sites/default/files/publication/doc/quantization-effects-digital-filters-weinstein-tr-468.pdf | part (I-B, I-C-2, III-D full) | floating-point FFT noise σ_E²/σ_X² = 2σ_ε²ν; tie-rounding bias effect; FFT vs tree-summed DFT |
| brenner-fourt | N. M. Brenner, FOURT Fortran FFT source header (MIT Lincoln Lab, 1967-68) | https://topex.ucsd.edu/pub/save/luttrell/SLSTRESScodes/lib/fourt.f | part (header) | Gentleman-Sande bound 3·2^-b Σ f^1.5 quoted |
| gentleman-sande1966 | W. M. Gentleman, G. Sande, "Fast Fourier transforms: for fun and profit", Proc. AFIPS FJCC 29:563-578, 1966 | ACM DL | secondary (via weinstein1969, brenner-fourt, fftw-acc) | the first FFT error bounds, O(log N) |
| schatzman1996 | J. C. Schatzman, "Accuracy of the discrete Fourier transform and the fast Fourier transform", SIAM J. Sci. Comput. 17(5):1150-1166, 1996 | https://epubs.siam.org/doi/10.1137/S1064827593247023 | abstract (and as described in fftw-acc, frigo2005, potts2003) | rms O(√log n); twiddle recurrences dominate; FFT convolution more accurate than direct |
| potts2003 | D. Potts, G. Steidl, M. Tasche, "Numerical stability of fast trigonometric transforms - a worst case study", J. Concrete Appl. Math. 1(1), 2003 (venue unverified) | https://www.tu-chemnitz.de/~potts/paper/stabfinal.pdf | part (§1-3 full) | twiddle methods with worst-case constants; radix-2 stability constant (eq. 3.6) |
| plonka2004 | G. Plonka, M. Tasche, "Numerical stability of fast trigonometric and orthogonal wavelet transforms", in *Advances in Constructive Approximation*, Nashboro 2004 | https://na.math.uni-goettingen.de/pdf/numstab.pdf | part (§1-4 full) | inner-product lemma, complex multiply constant 4/√3, radix-p bound |
| pollard1971 | J. M. Pollard, "The fast Fourier transform in a finite field", Math. Comp. 25(114):365-374, 1971 | https://luca-giuzzi.unibs.it/corsi/Support/papers-cryptography/2004932.pdf | part (§1-5, 7) | exact integer convolution by NTT; modulus bound p > 2L; CRT with several primes |
| ahrens2015 | W. Ahrens, H. D. Nguyen, J. Demmel, "Efficient reproducible floating point summation and BLAS", UCB/EECS-2015-229, 2015 | http://www.eecs.berkeley.edu/Pubs/TechRpts/2015/EECS-2015-229.html | part (abstract, §1, performance section) | order-independent summation, 7n additions with 6-word accumulator, 3.3-4.2x slower than MKL ddot |
| hida2008 | Y. Hida, X. S. Li, D. H. Bailey, "Library for double-double and quad-double arithmetic", 2008 (orig. 2001) | https://www.davidhbailey.com/dhbpapers/qd.pdf (copy as downloaded) | part (§2-3) | double-double (≥106 bits) and quad-double algorithms; accurate vs sloppy addition 2-3.5x |
| bergach2026 | M. A. Bergach, "Dual-select FMA butterfly for FFT: eliminating twiddle factor singularities with bounded precomputed ratios", arXiv:2604.00567, 2026 | https://arxiv.org/abs/2604.00567 | abstract | 6-FMA radix-2 butterfly (Linzer-Feig) and its precomputed-ratio error |
| goldilocks | "The Goldilocks prime", blog post on the site 2π.com (Math & Engineering), 2022-12-19 (author's name not on the page) | https://2π.com | part (first half) | p = φ² − φ + 1 with φ = 2^32, i.e. 2^64 − 2^32 + 1; reduction with no multiplications; as used by the plonky2 project |
| percival2003 | C. Percival, "Rapid multiplication modulo the sum and difference of highly composite numbers", Math. Comp. 72(241):387-395, 2003 | http://www.daemonology.net/papers/fft.pdf (author's copy) | part (§4-5 Thm 5.1 full, §7) | rigorous ∞-norm bound for FFT cyclic convolution; random-input errors ≈ √N below it; single-bin "unlucky" input |

## Engineering: FFT libraries, convolution engines, real-time practice

| Key | Citation | URL | Read | Gave |
|---|---|---|---|---|
| gardner1995 | W. G. Gardner, "Efficient convolution without input-output delay", J. Audio Eng. Soc. 43(3):127-136, 1995 | AES e-library | part (§1-3.1, §5.2; read in full for topic 03) | blocks double every two; a block of M starts ≥ 2M into the response; direct head of 2N taps; delay up to twice the block at full load |
| battenberg2011 | E. Battenberg, R. Avizienis, "Implementing real-time partitioned convolution algorithms on conventional operating systems", Proc. DAFx-11, Paris, 2011 | https://www.dafx.de/paper-archive/2011/Papers/27_e.pdf (also https://ericbattenberg.com/pdf/partconvDAFx2011.pdf) | full | preemptive FDL threads vs time-distributed; condvar costs 3-40 µs; memory bandwidth the final limit; pin by FDL; partitions from measured worst case |
| bailey1990 | D. H. Bailey, "FFTs in external or hierarchical memory", J. Supercomputing 4(1):23-35, 1990 | https://www.davidhbailey.com/dhbpapers/fftq.pdf | part (§1-3: four-step and six-step) | four-step/six-step FFT for transforms larger than the fast memory |
| bencina2011 | R. Bencina, "Real-time audio programming 101: time waits for nothing", blog, 2011-08-13 | http://www.rossbencina.com/code/real-time-audio-programming-101-time-waits-for-nothing | full | no malloc/free/locks/I/O/blocking calls on the audio thread; priority inversion; lock-free FIFOs |
| pffft-marton78 | J. Pommier (original library); the marton78 fork on GitHub (maintainers not named in the README), PFFFT README | https://github.com/marton78/pffft | full (README) | SIMD single-file FFT, float and double (fork), sizes 2^a3^b5^c |
| kissfft | M. Borgerding, KISS FFT README | https://github.com/mborgerding/kissfft | full (README) | small portable mixed-radix FFT, any datatype, no SIMD focus |
| pocketfft | M. Reinecke, pocketfft (C++ header-only) README | https://github.com/mreineck/pocketfft | full (README) | accurate twiddles, Bluestein for large primes, used by NumPy/SciPy |
| xu2023 | W. Xu, Z. Luo, M. Deng, X. Huang, D. Luo, F. Li, "Parallel implement of real-time delta-sigma modulation for digital mobile fronthaul", Opt. Express 31(26):44401-44409, 2023, doi 10.1364/OE.501494 | https://opg.optica.org/oe/fulltext.cfm?uri=oe-31-26-44401 | abstract + §1-2 | speculative "bit-by-bit"/"bit-reduction" parallel DSM on FPGA; time-interleaved DSMs from multirate theory |
| belloch2014 | J. A. Belloch, B. Bank, L. Savioja, A. González, V. Välimäki, "Multi-channel IIR filtering of audio signals using a GPU", Proc. IEEE ICASSP 2014 | https://dsp.mit.bme.hu/userfiles/publikaciok/belloch_icassp14.pdf | part (abstract, §1-2) | 1,256 parallel-form IIR filters of order 256 in real time on a GPU at 0.72 ms latency |
| carvalho2024 | A. F. Carvalho, "Real-time digital audio signal convolution in heterogeneous computing systems", MSc thesis, IST Lisbon, 2024 | https://fenix.tecnico.ulisboa.pt/downloadFile/563345090421950/Dissertation-Andre-Carvalho.pdf | part (§2.2, §3 related work, §5.1.2) | kernel overheads 0.009-0.05 ms; transfer costs beyond 2^14 samples; survey of GPU convolvers (200 ch x 40k taps < 6 ms) |
| wefers-berg2010 | F. Wefers, J. Berg, "High-performance real-time FIR-filtering using fast convolution on graphics hardware", Proc. DAFx-10, Graz, 2010 | https://www.semanticscholar.org/paper/4db61c22fa995bcdb45b3823a5966ba3b0c740de | abstract (search snippet) | uniformly partitioned convolution on GPUs |

## Vendors, players and forums

| Key | Citation | URL | Read | Gave |
|---|---|---|---|---|
| laako-roon-2022-04-13 | J. Laako (HQPlayer's designer), post 2515 in Roon Community thread "Which HQP Filter are you using? [2015-2023]", 2022-04-13 | https://community.roonlabs.com/t/which-hqp-filter-are-you-using-2015-2023/6061 (post 2515) | full (post) | "HQPlayer uses double precision floating point"; consumer NVIDIA FP64 "1/32"; unified memory over PCIe; 20-50 % per GPU generation |
| laako-roon-2022-04-14 | J. Laako, post 2518 in the same thread, 2022-04-14 | as above (post 2518) | full (post) | "look at load of DSD256 and double that, you get the level DSD512 would take" |
| roon-198970-p3 | Roon Community thread "Suggestions for current hardware DSD512 ECv2", page 3 (user reports), 2022 | https://community.roonlabs.com/t/suggestions-for-current-hardware-dsd512-ecv2/198970?page=3 | search snippet only | an i5-11600 "on the edge for DSD512 with EC modulators" (d) |
| roon-help-conv | Roon Labs, help article on the convolution engine | https://help.roonlabs.com/portal/en/kb/articles/dsp-engine-convolution  | full | 64-bit overlap-add convolution engine |
| cuda-guide-12.4 | NVIDIA, CUDA C++ Programming Guide v12.4, §"Arithmetic Instructions", Table 4 | https://docs.nvidia.com/cuda/archive/12.4.0/cuda-c-programming-guide/ | part (Table 4, compute-capability table) | FP32/FP64 results per clock per SM by compute capability |
| stereophile-mscaler | Stereophile, "Chord Electronics Hugo M Scaler upsampling digital processor" (review and measurements), 2020 | https://www.stereophile.com/content/chord-electronics-hugo-m-scaler-upsampling-digital-processor | part (technical description) | XC7A200T, 740 DSP cores, 528 used at 16Fs and 56 bits, 1,015,808 taps; DAVE 164,000 taps in 166 cores |
| watts-headfi-quartet | R. Watts (Chord's designer), opening post of the Head-Fi Chord Quartet thread, 2024-05 | https://www.head-fi.org/threads/chord-electronics-quartet-m-scaler.980480/ | part (opening post) | 4M taps, five 200T FPGAs, 3,700 DSP cores, direct implementation, coefficients noise-shaped, four stages |
| remastero-pggbrt | Remastero, "foo_pggb_rt guide" | https://www.remastero.com/foo-pggb-rt-guide.html | part | "107 and 64 bit precision" processing |
| fb2k-soxr | foobar2000 component page, SoX resampler (foo_dsp_sox_resampler) | https://www.foobar2000.org/components/view/foo_dsp_sox_resampler | search snippet | "Extreme 64" mode; "Maximum non double-double processing quality mode is now Ultra 52" |
| reddit-fb2k-64 | Reddit r/foobar2000 thread on the 2.0 upgrade, comment, 2023 | https://www.reddit.com/r/foobar2000/comments/13t3ghm/ | part (one comment) | "all of the audio in 64-bit is processed in 64-bit float" (d) |

## Added by the examination

"IA" = read in the Internet Archive's copy of the publisher's or repository's own open file, because the live site refuses scripted clients.

| Key | Citation | URL | Read | Gave |
|---|---|---|---|---|
| ramos1971 | G. U. Ramos, "Roundoff error analysis of the fast Fourier transform", Math. Comp. 25(116):757-768, 1971 | https://www.ams.org/mcom/1971-25-116/S0025-5718-1971-0300488-0/ (IA) | part | worst-case and rms FFT bounds |
| calvetti1992 | D. Calvetti, "A stochastic roundoff error analysis for the convolution", Math. Comp. 59(200):569-582, 1992 | https://www.ams.org/mcom/1992-59-200/S0025-5718-1992-1134719-8/ (IA) | part (model, §5) | FFT convolution variance ~ log2 n; as accurate as cascade summation |
| kaneko-liu1970 | T. Kaneko, B. Liu, "Accumulation of round-off error in fast Fourier transforms", J. ACM 17(4):637-654, 1970 | ACM DL (IA) | part (eq. 18, 22) | mean-square error limits for any data; white-data constant |
| brisebarre2020 | N. Brisebarre, M. Joldes, J.-M. Muller, A.-M. Nanes, J. Picot, "Error analysis of some operations involved in the Cooley-Tukey fast Fourier transform", ACM TOMS 46(2), 2020 | https://hal.science/hal-01949458 (IA) | part (§1, Thm 3-8, tables) | the sharpest radix-2 bounds; comparison with Ramos, Higham, Percival |
| bpz2007 | R. Brent, C. Percival, P. Zimmermann, "Error bounds on complex floating-point multiplication", Math. Comp. 76:1469-1481, 2007 | https://maths-people.anu.edu.au/~brent/pd/rpb221.pdf | abstract | the √5 u bound, proved and tight |
| wefers2015 | F. Wefers, *Partitioned convolution algorithms for real-time auralization*, PhD thesis, RWTH Aachen, 2015 | https://publications.rwth-aachen.de/record/466561 (IA) | part (§2.5.7, ch. 5-6) | optimal non-uniform partitions and their cost; NTT length limits |
| podsiadlik2014 | T. Podsiadlik, R. Farrell, "Time-interleaved ΣΔ modulators for FPGAs", IEEE TCAS-II 61(10):808-812, 2014 | https://mural.maynoothuniversity.ie/10288/1/RF-Time-Interleaved-2014.pdf | part (§I-V) | exact time-interleaving; its critical path; 3 dB per doubling otherwise |
| ebrahimi2011 | M. M. Ebrahimi, M. Helaoui, F. M. Ghannouchi, "Time-interleaved delta-sigma modulator for wideband digital GHz transmitters design and SDR applications", PIER B 34:263-281, 2011 | https://www.jpier.org/ac_api/download.php?id=11071205 | part (abstract, §1) | 8x bandwidth, ~60 dB SNDR on an FPGA |
| wang2018 | J. Wang, Z. Jia, L. A. Campos, C. Knittle, delta-sigma digitised fronthaul, SCTE/ISBE Cable-Tec Expo 2018 | https://account.scte.org/documents/4040/ | part | 32 segments of 20k samples with 2k margin; the stated segmentation penalty |
| dinis2018 | D. C. Dinis et al., parallel delta-sigma transmitter, IEEE IMS 2018, MERL TR2018-075 | https://merl.com/publications/docs/TR2018-075.pdf | part | state propagation between parallel modulators; ~30 dB SNR |
| dinis-thesis | D. C. Dinis, doctoral thesis on parallel all-digital transmitters | — | part (§6.1) | covers the 2017 paper's method |
| parhi1991 | K. K. Parhi, "Pipelining in algorithms with quantizer loops", IEEE TCAS 38(7):745-754, 1991 | https://ieeexplore.ieee.org/document/135746/ | abstract | look-ahead through a finite-level quantiser |
| thao-gunturk2003 | N. T. Thao, C. S. Güntürk, "Ergodic dynamics in sigma-delta quantization: tiling invariant sets and spectral analysis of error", arXiv:math/0308223, 2003 (Adv. Appl. Math. 34, 2005) | https://arxiv.org/abs/math/0308223 | part (§1-2, §4-6 statements) | invariant sets tile the state space; single-tile case |
| as-30983-p321 | AudiophileStyle, HQPlayer Linux thread, page 321, 2024-03-22 | https://audiophilestyle.com/forums/topic/30983-hqplayer-linux-desktop-and-hqplayer-embedded/page/321/ | part (one exchange) | "always on CPU, 1 core per channel" (d) |
| roon-303861 | Roon Community, "Why doesn't the Parallelize Sigma-Delta Modulator setting improve processing speed?", 2025-07 | https://community.roonlabs.com/t/303861 | full | Roon support: distributes over cores for stereo content |
| fb2k-changelog | foobar2000 change log | https://www.foobar2000.org/changelog | part (around 2.0) | lists the x86-64 build; no statement on float64 |
| ug479 | Xilinx/AMD, 7 Series DSP48E1 Slice User Guide UG479 v1.10, 2018 | https://docs.amd.com/v/u/en-US/ug479_7Series_DSP48E1 (read in a university copy) | part (overview) | 25 x 18 multiplier, 48-bit accumulator |
| cuda-guide-2026 | NVIDIA CUDA Programming Guide, compute-capability appendix, current version | https://docs.nvidia.com/cuda/cuda-programming-guide/05-appendices/compute-capabilities.html | part (Table 33) | FP32:FP64 ratio by family (merged cells) |
| sox-vulkan | simonefil, sox-vulkan (SoX with Vulkan compute), commit c2a06af2 | https://github.com/simonefil/sox-vulkan | code read (`src/vulkan/sdm_mash2_fsm.comp`, `src/sdm_vulkan.c`), README | parallel 2nd-order modulator; GPU convolution accuracy and speed |

## Computed here (scripts/)

Each script's output file is the source; `benchmarks-measured-here.md` §3 indexes them (`dot_error`, `fft_conv_error`,
`upols_error`, `coef_quant`, `bench_fft`, `bench_kernels`, `modsplit`, `modblock`, `ntt_conv`; added by the examination: `percival_bound`,
`fft_error_inputs`, `ntt_conv_avx2`, `bench_partition`, `splice_theory`, `timesplit`). Machine and method:
`benchmarks-measured-here.md` §1.
