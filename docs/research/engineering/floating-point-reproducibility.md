# Floating point that gives the same bits

## What is established

**What is and is not guaranteed.** IEEE 754 basic operations (+, -, *, /, sqrt, fma) are correctly rounded
in the current rounding mode, so two conforming machines that execute the *same sequence* of basic operations
on the same binary64 inputs produce identical bits. Every reproducibility failure below comes from the sequence of
operations being changed (by the compiler, the library, the CPU dispatch) or from the environment being changed
(rounding mode, FTZ/DAZ, evaluation precision). C11 gives the compiler two such licences explicitly:

- Contraction. C11 §6.5 ¶8: "A floating expression may be contracted, that is, evaluated as though it were a single
  operation, thereby omitting rounding errors implied by the source code and the expression evaluation method. The
  FP_CONTRACT pragma in <math.h> provides a way to disallow contracted expressions. Otherwise, whether and how
  expressions are contracted is implementation-defined." §7.12.2 adds that "the default state ('on' or 'off') for
  the pragma is implementation-defined" [D-n1570].
- Evaluation format. C11 §5.2.4.2.2 ¶9: values "are evaluated to a format whose range and precision may be greater
  than required by the type", characterised by `FLT_EVAL_METHOD` (0: each type's own precision; 1: float and
  double in double; 2: everything in long double; -1: indeterminable). Only assignment and cast "remove all extra
  range and precision" [D-n1570].

Monniaux's survey is still the best single account of how these licences, plus compiler choices, make the "same"
C program produce different values, and why analysers must model them [D-monniaux2008].

**FMA contraction, compiler by compiler.**

| Toolchain | Default | Source |
| --- | --- | --- |
| GCC 9 to 13 | `-ffp-contract=fast` (contraction across statements); `-ffp-contract=on` "is currently not implemented and treated equal to -ffp-contract=off" | GCC 9.5/12.4/13.4 manuals [D-gcc13-opt] |
| GCC 14 and later | `on` implemented "for C and C++, where it enables contraction within one expression, but not across different statements"; default "off for C in a standards compliant mode (-std=c11 or similar), -ffp-contract=fast otherwise" | GCC 14.3 and 15.2 manuals [D-gcc14-opt; D-gcc-opt] |
| Clang 14 and later | `-ffp-contract=on` by default "even when optimization is off"; earlier versions behaved like `off`; `-ffp-model=precise` now implies `on` | Clang 14 release notes [D-clang14] |
| Clang `-ffast-math` | sets `-ffp-contract=fast`; `-fno-fast-math` sets `on`; with `fast`, the FP_CONTRACT pragmas are ignored | Clang Users Manual [D-clang-um] |
| Go | "An implementation may combine multiple floating-point operations into a single fused operation, possibly across statements"; only an explicit conversion `float64(x*y)` prevents it | Go spec [D-go-spec] |
| Rust | `+ - * /`, `mul_add`, `sqrt` "produce results that exactly match IEEE 754-2008 (with roundTiesToEven ... without abruptUnderflow/flush-to-zero)"; providing strict IEEE "precludes many transformations, such as turning a*b + c into FMA operations" | RFC 3514 [D-rfc3514] |

Contraction only happens when the target has a fused instruction. On x86-64 the baseline ISA (SSE2) has none, so a
default `gcc -O2` build never fuses; any `-march` that includes FMA (x86-64-v3, `native` on Haswell or later) turns
on fusion silently, because GCC's GNU-dialect default is `fast`. On AArch64 the FMADD/FMSUB family is part of the
base ARMv8-A ISA, so a GNU-dialect GCC build fuses with no `-march` at all. That last statement is my inference from
the GCC rule plus the ISA; it agrees with glibc's own commit messages, which list "aarch64-linux-gnu
(TOINT_INTRINSICS, fma contraction)" against "x86_64-linux-gnu (... no fma contraction)" as test configurations
[D-glibc-commits].

Computed here (biquad on 2^20 samples of a 1 kHz sine, hash of the output bits) [D-exp]:

| Build | Output hash |
| --- | --- |
| `gcc -O2` (baseline x86-64) | `601425543ad81fcf` |
| `gcc -O2 -march=x86-64-v3` (gnu17 default) | `a1fd0b3317a26635` (contracted) |
| `... -ffp-contract=off` or `-std=c17` | `601425543ad81fcf` |
| `... -ffp-contract=on` | `a1fd0b3317a26635` (one expression, so `on` may fuse) |
| `g++ -std=c++17 -march=x86-64-v3` | `a1fd0b3317a26635` (**strict C++ mode still contracts**) |
| `rustc -O`, any `target-cpu` incl. `native` | `601425543ad81fcf` (never contracts) |
| Rust, same expression written as an explicit `mul_add` chain | `8c6f385421ff6a34` |

The last row matters: "uses FMA" is not one answer. GCC's contraction and a hand-written FMA chain put the fused
operations in different places and give different bits again. Two builds agree only if the *placement* of every FMA
is the same, not just "FMA on" or "FMA off". The baseline/v3 difference touched 89.7 % of samples, with a
maximum of 2802 ulp (near zero crossings, where the ulp is tiny) and an RMS difference of 2.05e-16 (-313.8 dBFS).

**x87 excess precision.** On x86-32, GCC's default is `-mfpmath=387`: "The temporary results are computed in
80-bit precision instead of the precision specified by the type" [D-gcc-x86]. `-fexcess-precision=fast` (the
default outside strict modes, and always under `-ffast-math`) makes it "unpredictable when rounding to the types
specified in the source code takes place"; `-fexcess-precision=standard` rounds on every assignment and cast, and "has
no effect if -mfpmath=sse" [D-gcc-opt]. GCC 13 brought the same option to C++, with `standard` the default in strict
modes like `-std=c++17` [D-gcc13]. On x86-64 the default is SSE2, `FLT_EVAL_METHOD` is 0 (computed here), and x87
arithmetic only appears through `long double`. The cost of x87 is double rounding. Computed here: over 1e8 random
operand pairs in [1,2), computing in 80-bit and then rounding to binary64 gave a different result from direct binary64
in 24,364 multiplications, 24,412 additions and 24,658 divisions, about 2.44e-4 = 2^-12 per operation, as predicted
below [D-exp]. Valgrind (and so the VEX IR also used by angr) has "no support for 80 bit arithmetic", so x87 code
cannot even be checked faithfully under those tools [D-valgrind].

**FTZ and DAZ.**

- x86: MXCSR bit 15 is FTZ (subnormal *results* flushed to zero) and bit 6 is DAZ (subnormal *inputs* read as zero).
  Computed here: the default MXCSR is `0x1f80`; a program linked with `-ffast-math` starts with `0x9fc0`, and
  `DBL_MIN*0.5` gives `0x0p+0` instead of `0x0.8p-1022` [D-exp]. Bit positions per the Intel SDM vol. 1 §10.2.3
  [D-intel-sdm; to be checked against the manual].
- How it gets set: "-ffast-math and -funsafe-math-optimizations without the -shared option cause crtfastmath.o to be
  automatically linked, which adds a static constructor that sets the FTZ/DAZ bits in MXCSR, affecting not only the
  current compilation unit but all static and shared libraries included in the program" [D-clang-um]. GCC says the same
  and adds `-mdaz-ftz` / `-mno-daz-ftz` to force either way "regardless of other options" [D-gcc-x86]. Since GCC 13,
  `-Ofast`, `-ffast-math` and `-funsafe-math-optimizations` "will no longer add startup code to alter the
  floating-point environment when producing a shared object with -shared" [D-gcc13]. Computed here: a `-ffast-math
  -shared` library leaves MXCSR at `0x1f80`; `-mno-daz-ftz -ffast-math` also leaves it alone [D-exp]. In other
  words, **one object file linked with `-ffast-math` into the main executable changes the arithmetic of every library in
  the process**, including libm.
- Rust "does not support executing floating-point operations with alternative rounding modes or otherwise changed
  floating-point control bits" [D-rfc3514], so a Rust engine that links a C library built with fast-math into its
  executable is outside the language's semantics, not just numerically different.
- AArch64: FPCR.FZ is bit 24. With FPCR.AH = 0, "denormalized single-precision and double-precision inputs to, and
  outputs from, floating-point instructions are flushed to zero"; with AH = 1 only outputs are flushed. Its reset value
  is UNKNOWN, so software (the C runtime) must set it [D-arm-fpcr]. The FEAT_AFP/AH bit does not exist on the CM4's
  Cortex-A72 or the CM3+'s Cortex-A53 (ARMv8.0); that is an inference from the architecture versions. On *32-bit* ARM,
  "NEON SIMD operations always flush-to-zero" [D-rfc3514]. That matters if any arithmetic runs in an armhf userland on
  the receiver.
- Cost. Agner Fog: Sandy/Ivy Bridge about 140 to 150 cycles, Haswell/Broadwell about 124, Skylake about 129, Ice/Tiger
  Lake about 120 cycles "in all cases where an operation on normal numbers gives a subnormal result" and for a
  multiplication or division with a subnormal operand; no penalty for adding a normal and a subnormal number; avoided
  when FTZ and DAZ are both set. AMD Zen 1 to 4: "may take a few clock cycles extra". The Alder Lake chapter gives no
  figure [D-agner]. Computed here on a virtual machine on an i9-12900K (one vCPU, 8 independent multiply chains): 0.28 ns per multiply with
  normal operands, 27.9 ns with a subnormal operand (about 100x, roughly 90 to 140 cycles depending on clock), 0.33 ns
  with FTZ+DAZ [D-exp].

**Rounding modes and float-to-integer conversion.** C11 §7.12.9: `lrint`/`llrint` round "according to the current
rounding direction"; `lround`/`llround` round "halfway cases away from zero, regardless of the current rounding
direction"; `nearbyint` uses the current direction "without raising the inexact floating-point exception"; `fma`
rounds once "according to the current rounding mode" [D-n1570]. On x86, `cvtsd2si` converts using MXCSR.RC (the
current mode) and `cvttsd2si` always truncates. A C cast `(long)x` is a truncation (cvttsd2si). Rust `as` casts round
toward zero and saturate (NaN gives 0, out-of-range values clamp) [D-rust-ref; D-rfc3514]. Computed here (glibc
2.43, round-to-nearest unless stated) [D-exp]:

| x | lrint / rint / nearbyint | llround / round | roundeven | (long)x, cvttsd2si | cvtsd2si | lrint in FE_DOWNWARD |
| --- | --- | --- | --- | --- | --- | --- |
| 0.5 | 0 | 1 | 0 | 0 | 0 | 0 |
| 1.5 | 2 | 2 | 2 | 1 | 2 | 1 |
| 2.5 | 2 | 3 | 2 | 2 | 2 | 2 |
| -0.5 | -0 (lrint 0) | -1 | -0 | 0 | 0 | -1 |
| -2.5 | -2 | -3 | -2 | -2 | -2 | -3 |
| 8388607.5 | 8388608 | 8388608 | 8388608 | 8388607 | 8388608 | 8388607 |
| -8388608.5 | -8388608 | -8388609 | -8388608 | -8388608 | -8388608 | -8388609 |

The classic `floor(x + 0.5)` is wrong at x = 0.49999999999999994 (the sum rounds to 1.0, computed here). The "magic
number" trick `(x + 1.5*2^52) - 1.5*2^52` is exactly the kind of code GCC's manual warns is broken by
`-fassociative-math` ("cannot be used on code that relies on rounding behavior like (x + 2**52) - 2**52") [D-gcc-opt].
The quantiser's rounding rule (ties-to-even or ties-away) and the rounding mode it assumes must be written down
and kept the same in every build. The two only disagree on exact halves, but after a gain stage,
exact halves at the 24-bit LSB are common for signals that come from 16- or 24-bit sources.

**`-ffast-math` and its parts.** GCC: `-ffast-math` sets `-fno-math-errno`, `-funsafe-math-optimizations`,
`-ffinite-math-only`, `-fno-rounding-math`, `-fno-signaling-nans`, `-fcx-limited-range` and
`-fexcess-precision=fast`. `-funsafe-math-optimizations` in turn enables `-fno-signed-zeros`, `-fno-trapping-math`,
`-fassociative-math` and `-freciprocal-math`, and "when used at link time ... may include libraries or startup
files that change the default FPU control word" [D-gcc-opt]. The hazards here:

- `-fassociative-math`: reorders sums (so reductions and FIR accumulations change; see the next paragraph) and "may ... inhibit or
  create underflow or overflow".
- `-freciprocal-math`: `x/y` becomes `x*(1/y)`. Computed here, by accident: the first libmvec test computed its
  inputs `-8.0 + 16.0*i/N` inside the fast-math binary, and that alone changed the inputs. **The arithmetic that feeds
  a function changes, not just the function** [D-exp].
- `-ffinite-math-only`: lets the compiler delete `isnan`/`isinf` checks, which defeats a limiter's NaN guard.
- Vector libm. glibc's `math.h` declares SIMD variants so that GCC replaces scalar calls in loops under
  `-ffast-math`. Computed here: a `sin` loop at `-O3 -march=x86-64-v3 -ffast-math` calls `_ZGVdN4v_sin@GLIBC_2.22`;
  63.6 % of 1e6 results differ from scalar `sin`, the vector version's maximum error is 2.86 ulp (median 0.94) against
  0.502 ulp for scalar [D-exp]. glibc 2.39 added the same auto-vectorisation annotations for AArch64 (`acos ... exp,
  exp2, log, ... sin, tan` under `-ffast-math`) [D-glibc-news].
- `-fno-math-errno` alone is usually harmless to bits. It lets `sqrt` become one instruction (`sqrtsd`, correctly
  rounded anyway) and allows other calls to be treated as pure. It is the one fast-math component that does not, by
  itself, change results on finite inputs. That is a reading of the GCC text; it was not tested here.

**Auto-vectorisation and reductions.** Without reassociation the vectoriser must keep the source order of a
sum. Computed here: GCC 15 at `-O3 -march=x86-64-v3` vectorised the multiplies of a 256-tap dot product (`vmulpd`)
but kept the additions as an in-order scalar chain, so the result was bit-identical to the scalar build. With
`-ffast-math`, or `-fassociative-math -fno-signed-zeros -fno-trapping-math`, the hash changed, and it **depended on
the vector width**: SSE2 or `-mprefer-vector-width=128` gave `34b0742f...`, 256-bit AVX2 gave `6fd8a051...` [D-exp].
The same mechanism makes AVX-512 builds differ from AVX2 builds under fast-math. (The 12900K has AVX-512 fused off,
so a reference built on an AVX-512 machine cannot be reproduced on it.) FFT libraries
add another source: "If you use FFTW_MEASURE or FFTW_PATIENT mode, then the algorithm FFTW employs is not deterministic:
it depends on runtime performance measurements ... If you use saved plans (wisdom) or FFTW_ESTIMATE mode, however,
then the algorithm is deterministic" [D-fftw-faq; D-fftw-planner]. FFTW_MEASURE is the default planning flag
[D-fftw-planner].

**Same binary, different CPU.** Zimmermann et al. note two hardware effects: libraries with a runtime
dispatcher "which invokes different source code for different cpus, for example using the fused multiply-add, or
extensions SSE, AVX, AVX2, or AVX512. This is the case for the GNU libc and for the Intel Math library", and
instructions implemented differently by vendors (`rsqrt`/`rcp` differ between Intel and AMD; glibc's x87 `long double`
`expm1l` differs between Intel and AMD because of `f2xm1`) [D-zimmermann2026]. Measured glibc dispatch effects are in
[math libraries](math-library-reproducibility.md).

## Formulas

```
FMA:              fma(a,b,c) = RN(a*b + c)            (one rounding)
unfused:          RN(RN(a*b) + c)                      (two roundings)
contraction gap:  |fma - unfused| <= 1/2 ulp(a*b)   + rounding of the sum; it changes the result whenever
                  RN(a*b) != a*b and the error crosses a rounding boundary of the sum (frequent: about 90 % of
                  biquad outputs here)

double rounding (x87 extended p1 = 64 bits, then binary64 p2 = 53 bits):
  P[wrong] ~ 2^-(p1-p2+1) = 2^-12 = 2.44e-4 per inexact operation with uniformly distributed low bits
  (computed here: 2.44e-4 for mul, add, div)

ulp (Muller/Zimmermann): for 2^(e-1) <= |x| < 2^e and precision p, ulp(x) = 2^(e-p); in the subnormal range,
  ulp = 2^-1074 for binary64 [D-zimmermann2026]

C rounding of halves:  lrint(2.5) = 2 (ties-even, FE_TONEAREST); llround(2.5) = 3 (ties away); (long)2.5 = 2
```

Error-feedback noise shaper sensitivity (a derivation, checked numerically below). With
`u[n] = s[n] - sum_k h_k e[n-k]`, `q[n] = round(u[n] + d[n])` and `e[n] = q[n] - u[n]`, two runs whose inputs differ
by `Δs[n]` (with identical dither) satisfy, while no quantiser decision differs,

```
Δe[n] = -Δu[n] = -Δs[n] + sum_k h_k Δe[n-k]
```

The difference therefore runs through the recursion `1/(1 - H(z))`. For the standard NTF `(1 - z^-1)^K` its poles
sit on the unit circle at z = 1 (K-fold), so the difference grows polynomially instead of decaying until a decision
`Δq` flips. After that, the integer-valued `Δq` keeps the two runs apart.

## Numbers

| Quantity | Value |
| --- | --- |
| Samples changed by GCC contraction in a biquad (x86-64-v3 vs baseline) | 89.7 %, max 2802 ulp, RMS -313.8 dBFS |
| 24-bit codes changed by that difference, plain rounding (TPDF, no shaping), 6.7e7 samples | 0 |
| ... NTF (1-z^-1)^1 | 0.30 % of codes, first difference at sample 74,933 |
| ... NTF (1-z^-1)^2 | 50.0 %, first at sample 2,722 |
| ... NTF (1-z^-1)^3 | 77.9 %, first at sample 688 |
| Double-rounding rate, x87 80-bit to binary64 | 2^-12 per operation |
| Subnormal penalty, Intel big cores | ~120 to 150 cycles per op [D-agner]; ~100x measured on an i9-12900K virtual machine |
| MXCSR default / with crtfastmath | 0x1f80 / 0x9fc0 |
| AArch64 FPCR.FZ | bit 24; FZ16 bit 19; RMode bits 23:22 [D-arm-fpcr] |

At 768 kHz, 2 channels (1.536e6 samples/s), a plain TPDF quantiser fed by a signal that differs by about 1.4e-9 LSB
on average flips a decision roughly every 1/(1.4e-9 x 1.536e6) s, about 8 minutes. That is an estimate from the
measured RMS difference, assuming the fractional position is uniform. A high-order shaper reaches its first
difference within about a thousand samples and then differs in most samples.

## What it means for a build

- Build every numeric translation unit with explicit `-ffp-contract=off` (or write the wanted FMAs explicitly with
  `fma`/`mul_add`), never rely on the language-mode default. G++ fuses even in `-std=c++17`. In Rust, plain
  arithmetic is already unfused; use `mul_add` where a fused operation is wanted.
- Never link `-ffast-math`, `-Ofast` or `-funsafe-math-optimizations` into the engine executable. Add `-mno-daz-ftz`
  defensively, and at startup assert `MXCSR == 0x1f80` (x86) / FPCR.FZ == 0 (ARM) and `fegetround == FE_TONEAREST`.
  If FTZ is wanted for speed, set it explicitly in code and treat it as part of the specification.
- Treat denormals as a performance issue: about 100x per affected operation on this CPU. Decaying filter tails and
  noise-shaper states after silence are the usual sources. Prefer explicit flushing with a documented threshold
  over a global FTZ that changes libm too.
- Pin the vector width and the reduction order in code (fixed-lane accumulators written explicitly), not by compiler
  choice. Never accept a reassociated reduction.
- FFT-based convolution: use a deterministic plan (FFTW_ESTIMATE or saved wisdom, or a fixed FFT of your own) and fixed
  buffer alignment.
- Compare builds *before* the noise shaper with ulp metrics, and test the shaper separately with
  identical inputs: a 1-ulp upstream difference makes most 24-bit output codes differ within about 700 samples (order 3).
