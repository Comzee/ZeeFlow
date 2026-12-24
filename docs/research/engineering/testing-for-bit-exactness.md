# Testing for bit-exact output

## What is established

**Differential testing practice.** Comparing two implementations of the same function on many inputs is the
standard answer to the missing-oracle problem in numerical code. FPDiff (Vanover, Deng, Rubio-González, ISSTA 2020)
automatically pairs synonymous functions across GSL, SciPy, mpmath and jmat, and found "655 instances in which an
input produces a set of disagreeing outputs ... 150 of which we found to represent 125 unique bugs". It also notes
that treating a higher-precision version F* as ground truth can fail and costs 167x to 1016x slowdown [D-fpdiff].
Varity (Laguna, IPDPS 2020) generates random FP programs and compares results across compilers and host/device,
finding programs that "produce significantly different results for a given input when different compilers or
architectures are used, even when a similar optimization level is used everywhere" [D-varity]. FLiT (Sawaya et al.
2017; Bentley et al. 2019) measures which compilations change results and **bisects to the file and function**:
"100% precision and recall in discovering the file and function locations of the injections all within an average of
only 15 program executions" [D-flit2017; D-flit2019]. FLiT's own flag table lists `-ffp-contract=on`, `-mavx2 -mfma`
and `--fmad` among the variability-inducing switches [D-flit2017]. This is the pattern to copy: when two builds
disagree, bisect the object files between a known-good build and the candidate.

**Metrics.**

- *Ordered-integer ulp distance* between two binary64 values: map each bit pattern to a monotone integer
  (`i < 0 ? INT64_MIN - i: i`) and take the absolute difference. It counts representable values between a and b and
  is the natural "how many ulps apart" for bit-exactness work (a lead from practitioners' writing, not a standard; it
  agrees with Muller's ulp within a binade). Zero means bit-identical, except that `+0` and `-0` map to 0 and
  `INT64_MIN` and need a rule.
- *ulp error against the exact value* (Zimmermann's `e`, see [math libraries](math-library-reproducibility.md)) for accuracy against mpmath/MPFR, as opposed to agreement
  between two builds.
- *Null test*: subtract one build's output from the other's, sample by sample, and report the residual's peak and
  RMS in dBFS (here a contraction difference was -313.8 dBFS RMS). It shows whether differences are audibly
  irrelevant; it does not show bit-exactness.
- For quantised output: count differing integer codes, the index of the first difference, and the longest run (examples
  in [Floating point that gives the same bits](floating-point-reproducibility.md)).

**Golden vectors and test signals.** A golden-vector suite records a known-good build's inputs and outputs at
*every stage boundary*: filter coefficients, polyphase outputs before the shaper, shaper input and state, dither
sequence, 24-bit output codes, and volume/limiter gain per sample. Every later build is then checked stage by stage, so one
divergence does not mask the rest (essential before a noise shaper, which amplifies the smallest difference). Stimuli should include: digital silence (all
zeros, then a single LSB) to expose denormal and FTZ behaviour in decaying tails; a unit impulse (reads the filter
taps out directly); full-scale and -0.1 dBFS sines at frequencies that do and do not fit the block length; a
log sweep; white and pink noise from a seeded PRNG; inter-sample-overs (alternating near-full-scale samples, to drive
the limiter); exact half-LSB values after gain (to exercise ties-to-even vs ties-away); and the format edge cases
(44.1 vs 48 kHz families, track start and end, discontinuities at ramp boundaries). The AES17 measurement standard
defines the instrument-grade versions of several of these signals (not read: paywalled).

**Property-based testing.** Property-based testing, "popularised by the QuickCheck family of libraries, first
in Haskell (Claessen & Hughes, 2000)", replaces fixed examples with properties checked over generated inputs and
shrinks failures to minimal cases [D-hypothesis]. Useful properties for DSP code: `optimised(x) == plain(x)`
bitwise over generated buffers (lengths, alignments, block splits); block-size invariance (processing in 1, 7, 64 or
4096-sample blocks gives identical bits); linearity and time-invariance of the filter stage up to a stated ulp bound;
idempotence and monotonicity of the limiter; and "no NaN, no Inf, no subnormal in any state variable". Generators should
favour edge values (±0, subnormals, powers of two, values just below a rounding boundary), which random uniform
sampling almost never hits. Zimmermann's interval-subdivision search is a good model for hunting worst cases
efficiently [D-zimmermann2026 §3.1].

**Formal and symbolic equivalence of small compiled functions.**

- *SMT floating-point theory.* SMT-LIB's FloatingPoint theory (Brain, Tinelli, Rümmer, Wahl) formalises IEEE 754-2008
  with five rounding modes, `fp.add/sub/mul/div/fma/sqrt/rem/roundToIntegral/min/max` and conversions [D-brain2015;
  D-smtlib-fp]. Its limits for audio code: "there is exactly one NaN ... There is no distinction in this theory between a
  'quiet' and a 'signaling' NaN" (so payload and bit-pattern questions are invisible); there are **no transcendental
  functions** (sin, exp, log must be uninterpreted or inlined as their implementation); no FTZ/DAZ mode; no x87 80-bit
  semantics beyond declaring a (15,64) sort. Solvers decide it by bit-blasting, so cost grows steeply with
  multiplications and divisions in sequence.
- *KLEE-Float* (Liew, Schemmel, Cadar, Donaldson, Zähl, Wehrle, ASE 2017): two independent FP extensions of KLEE, both
  on Z3's FP theory. Neither implemented IEEE exception flags, so "symbolically neither tool can distinguish between quiet
  and signaling NaNs". Interpreting libm implementations symbolically "suffers from path explosion", so `fabs`/`sqrt`
  became solver operations. On their benchmark suite each tool timed out on 24 to 28 % of benchmarks [D-kleefloat]. JFS
  ("Just fuzz it", FSE 2019) answers the solver bottleneck by solving FP constraints with coverage-guided fuzzing
  (the paper could not be fetched) [D-jfs].
- *Alive2* (Lopes, Lee, Hur, Liu, Regehr, PLDI 2021): bounded translation validation of LLVM optimisations; "LLVM's
  floating-point (IEEE-754) instructions trivially map to SMT's FPA theory. A notable exception is LLVM's remainder
  operation ... Additionally, we do not support non-IEEE-754" types. Loops are unrolled to a bound, so it proves
  refinement only up to that bound. It found real FP miscompilations (e.g. an `fadd %c, +0.0` simplification wrong under
  `nsz`) [D-alive2]. *Alive-FP* (Menendez, Nagarakatte, Gupta, SAS 2016) encodes fast-math flags (`nnan`, `ninf`,
  `nsz`, `arcp`) and reports when an optimisation is not bit-precise [D-alivefp]. Formal FMA work continues: a 2025
  Rocq/Vellvm paper proves the FMA rewrite of a single `a*b+c` basic block correct under a relaxed specification and lists
  fast-math rewrites as future work [D-vellvm-fma].
- *angr + claripy*: claripy exposes FP bit-vectors (`claripy.FPS('b', claripy.fp.FSORT_DOUBLE)`, `FPV(...)`) backed by
  Z3 [D-claripy]. angr lifts machine code through VEX. VEX's documented FP limits (from the Valgrind manual, whose IR angr
  reuses; that VEX behaves the same inside angr is an inference) are: no 80-bit arithmetic; the rounding mode is honoured
  only for conversions ("For all other FP operations, only the IEEE default mode (round to nearest) is supported");
  DAZ/FTZ settings are detected and **ignored** [D-valgrind]. So an angr equivalence proof of compiled x87 code, of code
  under FTZ, or of code under a non-default rounding mode is a proof about a different machine.
- *Translation validation* in general (Pnueli et al.; Necula) proves each compiled instance equal to its source instead
  of proving the compiler. For floating point, that is only meaningful if both sides are given exactly the same FP
  semantics: contraction, evaluation format and environment. Those are the very things [Floating point that gives the same bits](floating-point-reproducibility.md) shows compilers vary.

**Limits, in short.** Formal tools prove equivalence of the *arithmetic sequence* (useful: does the vectorised
kernel compute the same IEEE operations in the same order as the plain one?) but not of library
calls (unless inlined), not under non-IEEE environments (FTZ, x87, NEON AArch32), and not for unbounded loops. Solver
time grows quickly with chains of multiplications. A 512-tap FIR in one formula is far beyond bit-blasting; per-tap or
per-iteration lemmas, or structural arguments, are needed. In practice the strongest cheap check is *structural*:
compare the two builds' sequence of FP instructions per kernel (same ops, same operand order, same FMA
placement), then test exhaustively for small kernels (binary32 univariate functions can be exhausted, about 4e9 inputs),
and use solvers only for small straight-line pieces (one polyphase tap-sum, one shaper step).

## Formulas

```
ordered(i) = i                    if i >= 0     (i = bit pattern as int64)
           = INT64_MIN - i        if i < 0
ulpdist(a,b) = |ordered(bits(a)) - ordered(bits(b))|    (0 <=> identical, apart from +-0)

null-test residual, dBFS:  R_rms = 20 log10(sqrt(mean((y_new - y_ref)^2)) / FS)
                           (here -313.8 dBFS for a pure FMA-placement difference at 0.5 FS)

expected decision flips for plain rounding: N_flip ~= N * mean(|Δ|)/LSB
  (Δ in LSB units; ~1.4e-9 here => ~1 flip per 7e8 samples)

bisection cost (FLiT): ~ log2(#files) + log2(#functions) program runs per root cause (15 on average reported)
```

## Numbers

- FLiT: about 14 to 15 program executions to locate a variability-inducing function [D-flit2019].
- KLEE-Float: 24 to 28 % of FP benchmarks timed out per tool [D-kleefloat].
- FPDiff: 655 disagreements, 125 unique bugs, across four libraries [D-fpdiff].
- Exhaustive binary32 univariate test: 2^32 - 2^24 finite inputs [D-zimmermann2026], minutes per function on 16 cores
  (an estimate).
- binary64: no exhaustive check is possible; Zimmermann's search uses thresholds of t ≥ 1e6 samples per interval on
  ≥ 32 cores [D-zimmermann2026].

## What it means for a build

- Build a golden-vector harness at stage boundaries, with ordered-ulp and code-difference reports. Gate CI on "0 ulp" for
  every stage and on "0 differing codes" for the shaper given identical inputs.
- Keep a FLiT-style bisect script: same source, two builds (known-good flags against the candidate), swap object files and
  functions until the first divergent function is found.
- Add property tests for block-size invariance and "no subnormal/NaN in state", with generators biased to edge values.
- Use SMT (Z3 via claripy, or Alive2 on LLVM IR between optimisation levels) only for small straight-line
  kernels, and only after confirming the binary's FP environment is default IEEE (no FTZ, no x87, round-to-nearest).
  Otherwise the proof is about the wrong machine.
- Run the whole suite on two vCPU models (with and without FMA exposed) to catch hidden libm/ifunc and contraction
  dependence early.
