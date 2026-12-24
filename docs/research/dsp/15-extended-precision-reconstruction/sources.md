# Sources for topic 15

Read 2026-12-21. Read level: **full**, **part** (which), **snippet**, **secondary**. Evidence class: (a) established theory, (b) measured, (c) designer's or
vendor's claim, (d) forum, (e) our computation or derivation, (f) judgement. WA: read in its web.archive.org copy.

## The claim

| key | what | read | class | gave |
|---|---|---|---|---|
| salvage | Salvaged fragments of a deleted public repository on reconstruction filters: 12 verbatim snippets, 119 possibly paraphrased; compiled 2026-12-21 | full | (c), second-hand | everything in `the-salvaged-ladder.md`; no "−990 dB" in it |
| screens-items | An AI's summary of the project page; five screens, of his player (two EQ pages, audio settings) and of a "final numerical scorecard" with its error breakdown | full | (c), second-hand; the scorecard looks like an assistant's rendering of two result files not seen | the −665.30 dBFS run and its parts, with −900.56 as its design term; "Deep" shaper at 705.6/768 kHz, 32-bit output. The −990 dB figure is in none of them |

## Arithmetic: papers and books

| key | citation | URL | read | gave |
|---|---|---|---|---|
| shewchuk | J. R. Shewchuk, "Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric Predicates", Discrete Comput. Geom. 18, 1997 | cs.cmu.edu/~jrs | part (§2, theorems 6-13) | TwoSum, TwoProduct, expansion algorithms |
| priest1991 | D. M. Priest, "Algorithms for Arbitrary Precision Floating Point Arithmetic", ARITH-10, 1991 | author's PostScript | part (introduction, algorithms; text extraction poor) | expansions under weak assumptions |
| ogita-rump-oishi | T. Ogita, S. M. Rump, S. Oishi, "Accurate Sum and Dot Product", SIAM J. Sci. Comput. 26(6), 2005 | through dsp-10 | part (algorithms and theorems of §3-5) | Dot2, DotK and their bounds; operation counts |
| rump-accsum | S. M. Rump, T. Ogita, S. Oishi, "Accurate Floating-Point Summation Part I: Faithful Rounding", SIAM J. Sci. Comput. 31(1), 2008 | tuhh.de/ti3/rump | part (§1-2, 4) | AccSum |
| hida-arith15 | Y. Hida, X. S. Li, D. H. Bailey, "Algorithms for Quad-Double Precision Floating Point Arithmetic", ARITH-15, 2001 | davidhbailey.com | part (§2-5) | quad-double, its caveats |
| joldes-dw | M. Joldes, J.-M. Muller, V. Popescu, "Tight and Rigorous Error Bounds for Basic Building Blocks of Double-Word Arithmetic", ACM TOMS 44(2), 2017 | hal-01351529 (WA) | part (§1-5) | proven bounds; failure of the sloppy addition |
| fabiano-tw | N. Fabiano, J.-M. Muller, J. Picot, "Algorithms for Triple-Word Arithmetic", IEEE Trans. Comput. 68(11), 2019 | hal-01869009 (WA) | part (§1-2, tables 1-2) | triple-word bounds and operation counts |
| campary | M. Joldes, J.-M. Muller, V. Popescu, W. Tucker, "CAMPARY: Cuda Multiple Precision Arithmetic Library and Applications", ICMS 2016 | hal-01312858 (WA) | part | two-level GPU library |
| zhang-aiken | D. K. Zhang, A. Aiken, "High-Performance Branch-Free Algorithms for Extended-Precision Floating-Point Arithmetic", SC '25, doi 10.1145/3712285.3759876 | author's copy | part (abstract, algorithms, evaluation) | branch-free bounds; the speed table |
| kouya-2026 | T. Kouya, "Acceleration of multicomponent multiple-precision arithmetic with branch-free algorithms and SIMD vectorization", arXiv 2603.14926v2, 2026; and "Acceleration of multiple precision matrix multiplication based on multi-component floating-point arithmetic using AVX2", arXiv 2101.06584, 2021 | arxiv.org | part (algorithms, tables) | independent check of the branch-free gains |
| neal | R. M. Neal, "Fast Exact Summation Using Small and Large Superaccumulators", arXiv 1505.05571, 2015 | arxiv.org | part (§1-4, results) | superaccumulators |
| collange | S. Collange, D. Defour, S. Graillat, R. Iakymchuk, "Numerical Reproducibility for the Parallel Reduction on Multi- and Many-Core Architectures", 2015 | hal-00949355v4 (WA) | part (§1-3, results) | ExBLAS, 4,288 bits, overheads |
| mca | R. P. Brent, P. Zimmermann, *Modern Computer Arithmetic*, 2010 | author's PDF | part (§1.3, 2.3-2.4, 3.3, Thm 3.6) | FFT convolution bound; Kronecker substitution |
| arb | F. Johansson, "Arb: Efficient Arbitrary-Precision Midpoint-Radius Interval Arithmetic", IEEE Trans. Comput. 66(8), 2017 | arXiv 1611.02831 | part | ball arithmetic, 30-bit radius |
| bailey-borwein | D. H. Bailey, J. M. Borwein, "High-Precision Arithmetic in Mathematical Physics", Mathematics 3(2), 2015 | mdpi.com | part (§1-2) | rules of thumb for DD and QD cost |
| harvey-ntt | D. Harvey, "Faster arithmetic for number-theoretic transforms", arXiv 1205.2926, 2012-13 | arxiv.org | part (§1-3) | lazy butterflies, Shoup's trick |
| harvey-vdh | D. Harvey, J. van der Hoeven, "Integer multiplication in time O(n log n)", Annals of Math. 193(2), 2021 | hal-02070778 (WA) | part (introduction, §5) | the asymptotic result; d = 1729 |
| vdh-simd | J. van der Hoeven, G. Lecerf, G. Quintin, "Modular SIMD arithmetic in Mathemagix", 2014 | hal-01022383 (WA), arXiv 1407.3383 | part (§3) | modular products in floating point |
| vdh-amx | J. van der Hoeven, M. Mezzarobba, multi-precision integer matrix multiplication with IFMA and AMX | author's page | part (§1-3, 6) | IFMA and AMX limb formats |
| hexl | F. Boemer et al., "Intel HEXL: Accelerating Homomorphic Encryption with Intel AVX512-IFMA52", arXiv 2103.16400, 2021 | arxiv.org | part (abstract, results) | NTT speed-ups |
| intel-adx | E. Ozturk, J. Guilford, V. Gopal, "Large Integer Squaring on Intel Architecture Processors", Intel white paper, 2013 | intel.com (WA) | part (instructions, method) | MULX, ADCX, ADOX |
| zhou-amx | J. Zhou, "Performance Analysis of the Apple AMX Matrix Accelerator", MEng thesis, MIT, 2025 | dspace.mit.edu | part (ch. 4) | 417 GFLOP/s in binary64, one unit, M2 Pro |
| ozaki2013 | K. Ozaki, T. Ogita, S. Oishi, S. M. Rump, "Generalization of error-free transformation for matrix multiplication and its application", NOLTA 4(1), 2013, doi 10.1587/nolta.4.2 | jstage.jst.go.jp (open) | full | the split and its condition; restates their 2012 paper (Numer. Algorithms 59, paywall, itself not read) |
| fflas | J.-G. Dumas, P. Giorgi, C. Pernet, "Dense Linear Algebra over Word-Size Prime Fields: the FFLAS and FFPACK packages", ACM TOMS 35(3), 2008 | arXiv cs/0601133 | part (§2.1.2) | exact products in doubles; the 2^53 condition; centred digits |
| boldo-acta | S. Boldo, C.-P. Jeannerod, G. Melquiond, J.-M. Muller, "Floating-point arithmetic", Acta Numerica 32, 2023 | author's PDF | part (§4.2, 4.6, 5.1-5.4) | history and conditions of the transformations; double-word bounds; IEEE 754-2019 augmented operations |
| dekker1971 | T. J. Dekker, "A Floating-Point Technique for Extending the Available Precision", Numer. Math. 18, 1971 | gdz.sub.uni-goettingen.de (scans) | part (pp. 230-248) | Fast2Sum theorem and its conditions; credits |
| kulisch-snyder | U. Kulisch, V. Snyder, "The exact dot product as basic tool for long interval arithmetic", preprint | KIT, doi 10.5445/IR/1000018822 | full | 4,288-bit register, 2^88 accumulations |
| mpfr-rr | L. Fousse et al., MPFR, INRIA report RR-5753, 2005, preprint of the 2007 ACM TOMS paper | WA | part | correct rounding as MPFR's contract |
| drucker-gueron | N. Drucker, S. Gueron, "Fast modular squaring with AVX512IFMA", eprint 2018/335 | WA | part | instruction counts, no timings |
| jenkins | W. K. Jenkins, M. A. Soderstrand, C. Radhakrishnan, "Historical Patterns of Emerging Residue Number System Technologies During the Evolution of Computer Engineering and Digital Signal Processing", ISCAS 2018 | open copy | part | Cheney's correlator; Jenkins and Leon 1977 |
| adi-ee270 | Analog Devices, EE-270, "Extended-Precision Fixed-Point Arithmetic on SIMD SHARC Processors", 2005 | WA | part | 64-bit FIR at 4 cycles per tap |

## Software read or used

| key | what | read | gave |
|---|---|---|---|
| mpfr-src | MPFR 4.2.2 source, and the MPFR team's "The MPFR Library: Algorithms and Proofs" | part (`mul.c`, `dot.c`; multiplication sections) | short products, `mpfr_dot` |
| gmp-manual | GMP 6.2.1 manual §15.1, 15.1.6 | those sections | algorithm ladder, FFT threshold |
| firpm-src | S. Filip, firpm, README and headers | part | default precision 165 bits |
| boost-src | Boost.Multiprecision `cpp_bin_float.hpp`, develop branch | part | digits to bits rule: 50 digits = 168 bits |
| mpmath-src | mpmath `libmpf.py` | one function | `dps_to_prec(50)` = 169 |
| flint-fft | FLINT developers' blog on `fft_small`, and its small-prime FFT page | part | 50-bit primes in doubles; 3 to 10 times GMP |
| flint-choosing | page on how FLINT chooses a multiplication algorithm | part | up to eight 50-bit primes for polynomials |
| ycruncher | A. J. Yee, y-cruncher pages on multiplication and the hybrid NTT | part | FFT against NTT in practice (c) |

## Audio claims

| key | what | read | class | gave |
|---|---|---|---|---|
| pggb-pages | PGGB's pages on precision and reconstruction accuracy | part | (c) | −320 and −690 dB limits; band-limited sawtooth test; in-band floors of shaped output |
| headfi-watts | R. Watts, Head-Fi, post 499 of a thread begun in 2016, 2017-12-24, page 34 | one post | (c) | "−301 dB signal" |
| remastero-how | PGGB's page on how it chooses filters and precision | part | (c) | filter length set by arithmetic error; precision adds no information |
| poikosoft | Version history of a converter program | part | (c) | "64-bit filters and extended Double-Double arithmetic" |
| roon-extreme | Forum thread on extreme precision; post by a player's author | part | (d) | "−350 dB is pretty pointless" |

## This repository

dsp-01 (windows), dsp-02 (length law, tap accuracy, candidate C1, Remez limits; as examined), dsp-03 (SoX VHQ), dsp-05 (pre-echo), dsp-06 (shaper floors), dsp-09 (PGGB), dsp-10 (all numerics; exact convolver; its examination), the engineering notes Part D (bit-exact rules): read in part, cited where used.

## Computed here (`scripts/`)

| program | output | shows |
|---|---|---|
| number_map.py | number_map.out | floors by format, bits needed for −990, filter sizes |
| ladder_replica.py | ladder_replica.out | the salvaged project's ladder and the 168-bit rung |
| fragment_tests.py | fragment_tests.out | eight tests of the salvaged claims: design numbers, kernel construction, digit bound, displacement formulas, music, pre-echo |
| floor_demos.py | floor_demos.out | cases b to f |
| words_as_given.py | words_as_given.out | limit set by the file's own noise |
| bench_arith.c | bench_arith.out, bench_arith_fastmath.out | speed and error of each arithmetic; `-ffast-math` damage; exact-digit check |
| kronecker_conv.c | kronecker_conv.out | an exact ×16 filter by one big product |
| shaped_floor.py | shaped_floor.out | in-band floor of a shaped 24-bit output against order and loop precision |
| ntt_primes.py | ntt_primes.out | primes needed by word length |
| drift.c | drift.out | what accumulates over an hour |

Added by the examination (2026-12-21 and 22):

| program | output | shows |
|---|---|---|
| scorecard_check.py | scorecard_check.out | the scorecard term by term: formats, design law, feasibility, a small-scale build; the all-double kernel limit again |
| words_ladder.py | words_ladder.out | one to four binary64 words per sample: −337, −664, −993, −1321 dBFS; the scorecard's sums |
| ladder_check.c | ladder_check.out | the ladder again with separate code (MPFR, GMP), 14 signals, 1,024 outputs; recorded words |
| fragments_check.py | fragments_check.out | some thirty figures of the fragments against theory |
| tap_rounding.py | tap_rounding.out | his filters with exact and rounded taps, at his β and the best one |
| words_limits.py | words_limits.out | what recorded words limit, by filter, format and level; dither and averaging |
| decimal50.py | decimal50.out | the −990 dB filter in 50-digit decimal arithmetic |
| order_1m.py | order_1m.out | summation order at 65,537 and 1,048,577 taps |
| timing_check.py | timing_check.out | crest and slope displacement of rounded waveforms |
| shaper_check.c | shaper_check.out | shapers of order 16, 44, 84: theory, direct form, cascade |
| kronecker_full.c | kronecker_full.out | the exact ×16 filter with rounding and interleaving |
| contract.c | contract.out | which compiler options break the transformations |
| drift_check.py | drift_check.out | the phase drift in exact rationals |
