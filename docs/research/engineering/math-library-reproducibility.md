# Math libraries and reproducible results

## What is established

**What libm promises.** IEEE 754-2019 recommends but does not require correctly rounded elementary functions,
and the C binding's Annex F says "Correct rounding, which IEC specifies for its operations, is not required for the
C functions in the table" (quoted in [D-coremath-faq]; [D-zimmermann2026]). The glibc manual (§19.7, current):
"Except for certain functions such as sqrt, fma and rint whose results are fully specified by reference to
corresponding IEEE 754 floating-point operations ... the GNU C Library does not aim for correctly rounded results";
the goal is "within a few ulp", and "the math testsuite only flags results larger than 9ulp ... as errors". The manual
now points to the Zimmermann et al. report instead of its own table [D-glibc-manual-errors]. The commit that made this
change (March 2025, so in 2.42) removed every architecture-specific `libm-test-ulps` file: "Regressions are only
reported if the implementation shows larger errors than 9 ulps ... The manual error table is also removed"
[D-glibc-commit-ulps]. The surviving generic files (`sysdeps/ieee754/dbl-64/libm-test-ulps`, `flt-32/...`) now list
only functions expected to be correctly rounded, with value 0: for double, `acosh asinh atanh erf erfc lgamma tgamma`
and their directed-rounding variants [D-glibc-ulps-dbl64]. The last per-architecture "known ulps" (glibc 2.41) were
[D-glibc-ulps-241]:

| Function (double) | x86_64 | aarch64 |
| --- | --- | --- |
| sin, cos, sincos | 1 | 1 |
| exp, exp2, log, pow | 1 | 1 |
| log2 | 2 | 1 |
| sinh, tanh | 2 | 2 |

(These are rounded-up integer maxima seen by the test suite, not proven bounds.)

**glibc history, 2.27 to 2.44, math changes only.** From the NEWS files [D-glibc-news; D-glibc-news-244], with
the underlying commits where they explain what changed [D-glibc-commits]:

| Release | Math change that can change bits | Notes |
| --- | --- | --- |
| 2.27 | "Optimized x86-64 asin, atan2, exp, expf, log, pow, atan, sin, cosf, sinf, sincosf and tan with FMA" (contributed by Intel engineers); "Optimized generic expf, exp2f, logf, log2f, powf, sinf, cosf and sincosf"; libm drops SVID error handling (`matherr`, `_LIB_VERSION`) for new binaries | The FMA variants chosen by CPU (below) start here. New symbol versions `expf@GLIBC_2.27`, `logf@GLIBC_2.27`, `powf@GLIBC_2.27` (computed here with objdump) |
| 2.28 | NEWS lists only narrowing functions (`fadd`, `fsub`, `fmul`, `fdiv` ...) | Commits in this cycle **removed the multi-precision slow paths** from `exp`, `pow`, `log` and `sin`/`cos`. sin/cos commit: "ULP is ~0.55 ... The number of incorrectly rounded results (ie. ULP >0.5) is at most ~2750 per million inputs between 0.125 and 0.5, the average is ~850 per million between 0 and PI". A 2020 commit removed "a comment claiming that sin/cos round correctly". **So glibc results for these functions changed between 2.27 and 2.28.** |
| 2.29 | "Optimized generic exp, exp2, log, log2, pow, sinf, cosf, sincosf and tanf" | New Arm-derived double code (committed Sep 2018): exp worst case 0.509 ulp, exp2 0.507, pow "about 0.54 ULP" with or without FMA. glibc builds `e_pow.c` with "Allow fma contraction". Error-handling wrappers removed, so new symbol versions `exp@GLIBC_2.29`, `exp2@`, `log@`, `log2@`, `pow@GLIBC_2.29`. The old `@GLIBC_2.2.5` versions stay as compat symbols (computed here) |
| 2.30 to 2.34 | No libm algorithm changes in NEWS (2.31: tgmath macros for narrowing functions; 2.32: IEEE128 long double redirects on POWER) | |
| 2.35 | Narrowing `fma` variants (`ffma`, `dfmal`, ...), C2X `fmaximum`/`fminimum` families, `M_*f` constants | |
| 2.38 / 2.39 / 2.40 | AArch64 libmvec added (2.38); `math.h` annotations let GCC auto-vectorise `exp, log, sin, cos, ...` under `-ffast-math` on AArch64 (2.39); more AArch64 vector functions incl. `pow` (2.40) | Matters only with `-ffast-math` |
| 2.41 | CORE-MATH correctly rounded binary32: `exp10m1f, exp2m1f, expm1f, log10f, log2p1f, log1pf, log10p1f, cbrtf, erff, erfcf, lgammaf, tgammaf, tanf, acosf, acoshf, asinf, asinhf, atanf, atan2f, atanhf, coshf, sinhf, tanhf` | |
| 2.42 | CORE-MATH `acospif, asinpif, atanpif, atan2pif, cospif, sinpif, tanpif`; libm-test-ulps refactor (above) | |
| 2.43 | CORE-MATH correctly rounded binary64 `acosh, asinh, atanh, erf, erfc, lgamma, tgamma`; "Optimized implementations for fma, fmaf, remainder ..."; SVID handling of several float functions moved to compat symbols | The new generic `fma` had a bug: bug 34183 "fma produces wrong results", version 2.43, found on a **KVM guest whose CPU model exposed AVX but not FMA**, so glibc dispatched to the software `__fma_sse2`; UB shift when the exponent difference is exactly 64; fixed for 2.44 and backported to the 2.43 branch (Nov 2026) [D-glibc-bz34183] |
| 2.44 | CORE-MATH `cosh, sinh, tanh`; "Many additional improvements to existing functions have been synchronized from the CORE-MATH project"; SVID handling of cosh/sinh to compat | 2.44.1 fixes bug 34441 "sinh returns wrong results for some inputs with \|x\| > 36.736801" and 34465 "x86_64 tanh ifunc selection wrong". Zimmermann et al. saw "huge errors for sinh, due to a bug in the integration from the CORE-MATH code in GNU libc 2.44" [D-zimmermann2026] |

Computed here, glibc 2.43 against mpmath at 300 bits, 20,000 random inputs each [D-exp]: `erf`, `acosh`, `tgamma`
were correctly rounded in every case, while `cosh` (3,181 not correctly rounded), `tanh` (540), `sin` (23) and `exp`
(10) were not. This confirms the NEWS split between 2.43 and 2.44. **Source disagreement:** the CORE-MATH home page says
the nine binary64 functions are "integrated into the GNU libc up from release 2.44" and the binary32 set "up from
release 2.42" [D-coremath-home]; glibc's NEWS and the measurement put seven of the binary64 functions in 2.43 and the
float set in 2.41/2.42.

**CPU dispatch inside glibc (x86_64).** `sysdeps/x86_64/fpu/multiarch/` has FMA variants (34 source files)
selected by ifunc at load time, among them `e_exp-fma.c, e_log-fma.c, e_pow-fma.c, e_log2-fma.c, s_sin-fma.c,
s_sincos-fma.c, s_tan-fma.c, e_atan2-fma.c, s_atan-fma.c, e_asin-fma.c, s_expm1-fma.c, s_log1p-fma.c, e_sinh-fma.c,
s_tanh-fma.c`, plus float `expf/logf/powf/sinf/cosf/exp2f/log2f` variants. There is no FMA variant of double `exp2`
[D-glibc-multiarch]. Computed here: running the same binary with
`GLIBC_TUNABLES=glibc.cpu.hwcaps=-AVX2,-FMA,-FMA4,-AVX` changed `sin` in 138, `cos` 143, `exp` 137, `log` 1 and
`pow` 137 out of 200,000 results, and `exp2` in 0 (consistent with the file list) [D-exp]. **So the libm output
depends on the CPU flags the VM exposes.** A virtual CPU type such as `x86-64-v2-AES` or `kvm64` and the `host` type give
different bits from the same binary and the same glibc. Bug 34183 shows that a restricted vCPU model also runs
less-tested code paths.

**Accuracy across libraries (binary64, round-to-nearest).** Zimmermann et al., August 2026 edition: largest
known error in ulps, a lower bound found by search, not a proof [D-zimmermann2026]:

| Function | glibc 2.44 | Intel IML 2026.1 | AMD LibM 5.3 | OpenLibm 0.8.7 | musl 1.2.6 | Apple 26.5 | LLVM libc 22.1.8 | MSVC 2026 | ArmPL 26.07 | CUDA 13.3 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| sin | 0.516 | 0.518 | 10.1 | 0.831 | 0.831 | 0.944 | 0.500 | 0.799 | - | 1.52 |
| cos | 0.516 | 0.518 | 10.1 | 0.834 | 0.834 | 0.948 | 0.500 | 0.897 | - | 1.52 |
| exp | 0.511 | 0.530 | 1.01 | 0.949 | 0.511 | 0.521 | 0.500 | 1.50 | 0.511 | 0.928 |
| exp2 | 0.511 | 0.535 | 1.05 | 0.751 | 0.511 | 0.521 | 0.500 | 0.505 | 0.509 | 0.948 |
| log | 0.520 | 0.518 | 0.611 | 0.946 | 0.520 | 0.508 | 0.500 | 0.577 | 0.520 | 0.564 |
| pow | 0.523 | 1.73 | 1.00 | 636. | 0.525 | 0.757 | Inf (bug) | 0.505 | 0.523 | 1.84 |
| sinh | 1.94e19 (bug) | 0.521 | 1.49 | 1.88 | 1.88 | 0.539 | - | 1.41 | 2.59 | 1.51 |

In double precision, glibc 2.44 has "ten functions [that] seem to be correctly rounded (acosh, asinh, atanh, cosh,
erf, erfc, lgamma, sqrt, tanh, tgamma)", and "All LLVM functions except atan, atan2, and pow seem to be correctly
rounded" [D-zimmermann2026]. The report uses identical worst-case inputs across libraries to reveal shared code; here glibc, musl and ArmPL have
near-identical largest errors for `exp`/`log`/`pow` (0.511/0.520/0.523 to 0.525), consistent with shared Arm-derived code
(a reading of the table, not the authors' statement). That fits musl's COPYRIGHT crediting "Copyright © 2017-2018 Arm Limited" for parts of
its math code [D-musl-copyright]. The report also warns that the MSVC `/MT` and `/MD` runtimes give different results
for the same source [D-zimmermann2026].

Computed here, on the 200,000-input set (sin, cos on [-8,8], exp on [-30,30], log log-uniform, pow(x,1.37), exp2(x/4))
[D-exp]:

- glibc 2.43 is not correctly rounded in about 0.1 % of cases (sin 24/20,000, cos 25, exp 17, log 3, pow 16, exp2 23;
  max 0.512 ulp).
- Rust `std` (`f64::sin` etc.) is **bit-identical to glibc**: the binary imports `sin@GLIBC_2.2.5`,
  `exp@GLIBC_2.29`, `pow@GLIBC_2.29` ...
- Go's own `math` differs from glibc in 23 to 38 % of sin/cos/pow results (Go is not correctly rounded in 23 % of sin
  cases, max error 1.37 ulp for sin and 2.64 ulp for pow). It also differs **from itself**: amd64 with FMA vs
  `GODEBUG=cpu.fma=off` changes 18,536 `exp` and 16,465 `pow` results (the source has `var useFMA = cpu.X86.HasAVX &&
  cpu.X86.HasFMA` and a VFMADD213SD path in `exp_amd64.s`), and amd64 vs arm64 (run under qemu-aarch64) changes 2,014
  sin, 31,805 exp and 28,365 pow results, because the Go compiler fuses on arm64 as its spec permits [D-go-src;
  D-go-spec].

**Pinnable alternatives.**

| Library | What it is | Accuracy (double) | Licence | Reproducibility notes |
| --- | --- | --- | --- | --- |
| CORE-MATH | Correctly rounded functions (`cr_*`), designed to drop into existing libms; float16 to binary128 | Correct rounding (proved for several functions; "code proof" links on the site) | MIT [D-coremath-home] | CR means the result is unique, so any correct CR implementation (CORE-MATH, glibc's CR functions, LLVM libc) gives the same bits on every CPU and in every build. No CR double `sin`/`cos`/`exp`/`log`/`pow` is in glibc yet. The CORE-MATH site lists binary64 `sin`, `cos`, `exp`, `log`, `pow` code |
| CRlibm (ENS Lyon) | Older correctly rounded libm with separate `exp_rn`, `exp_rd` ... per mode | CR | LGPL-2.1 (FreeBSD port metadata) [D-crlibm-freshports] | Last release 1.0beta4; superseded in practice by CORE-MATH. The CORE-MATH FAQ explains why it does not copy CRlibm's per-mode names [D-coremath-faq] |
| LLVM libc | Full libc in C++ | Most double functions seem CR (atan, atan2, pow not) [D-zimmermann2026] | Apache-2.0 WITH LLVM-exception (not verified) | Can be built as a static math library |
| musl | MIT libc; exp/log/pow from Arm, rest fdlibm/FreeBSD | sin/cos 0.831 ulp, exp 0.511, pow 0.525 | MIT [D-musl-copyright] | No ifunc dispatch, so results depend only on how musl itself was compiled (its own `-ffp-contract`/`-march`) |
| OpenLibm | FreeBSD msun / fdlibm derived, Julia project | sin 0.831, pow 636 ulp worst | BSD/ISC + MIT, public domain parts; tests LGPL [D-openlibm-license] | Notably bad `pow` worst case |
| ARM optimized-routines | Upstream of glibc/musl exp, log, pow, sinf ... and of AArch64 libmvec | "ha/": below 1 ulp; "la/": below 3.5 ulp; a "cr/" directory for correctly rounded AdvSIMD routines [D-armor-math-readme] | MIT OR Apache-2.0 WITH LLVM-exception [D-armor-license] | Source-level pinning of exactly the algorithms glibc uses, without glibc's ifunc. Results still depend on whether the build fuses (the code has FMA and non-FMA paths) |
| Rust `libm` crate | Pure-Rust libm, `no_std` fallback for `core` | fdlibm class | MIT [D-rust-libm-readme] | Source headers: "origin: FreeBSD /usr/src/lib/msun/src/e_exp.c" (also sin, pow, log) [D-rust-libm-src]. So **not** the Arm exp/log/pow that newer musl uses. Rust never contracts, so it is portable across CPUs if the `intrinsics_enabled` paths are off |
| Go `math` | Go's own pure-Go plus asm library; sin "from http://netlib.sandia.gov/cephes/cmath/sin.c" | ~1.4 to 2.6 ulp measured | BSD-3 (Go licence) | Not reproducible across CPUs or architectures (measured above) |

**Symbol versioning and linking.** A binary records the version it was linked against: `exp@GLIBC_2.29` (new
code, no SVID wrapper) or `exp@GLIBC_2.2.5` (compat symbol). Computed here: glibc 2.43 exports both, with the
2.2.5 version in parentheses (hidden, for old binaries only) [D-exp]. So a binary linked on an old glibc keeps
calling the compat entry point when run on a new one. Whether the compat entry runs different arithmetic or only a
different error-handling wrapper around the same core was not settled (the wrapper removal commits suggest the
latter). Static linking against `libm.a` copies the libm code into the engine binary and freezes the version; on
x86_64 the static libm still contains the FMA variants and selects among them at start-up through IRELATIVE
relocations. That last point is an understanding of glibc's static ifunc support, not verified. So
**static linking pins the glibc version but not the CPU dispatch**. Pinning both needs either a non-dispatching libm
(musl, CORE-MATH, ARM optimized-routines built from source) or a fixed vCPU model.

**Cross-language summary.** Rust's documentation says many `f64` functions (e.g. `tan`, `cbrt`, `asin`, `expm1`) "currently correspond to the
[function] from libc on Unix and Windows" (and `sin`/`exp`/`powf` call the same libm, computed here), and that "The precision of this function is non-deterministic. This means
it varies by platform, Rust version, and can even differ within the same execution from one invocation to the next"
(for example, compile-time constant folding against a runtime call) [D-rust-f64]. RFC 3514 likewise notes that "the
bit pattern produced at compile-time can differ from the bit pattern produced by the same operation at run-time" (for
NaNs) [D-rfc3514]. `mul_add`, by contrast, "is guaranteed to be the rounded infinite-precision result ... and guaranteed
not to change" [D-rust-f64]. On a target without FMA hardware it calls libm `fma`, which is exactly the routine bug
34183 broke in glibc 2.43; that path is an inference from Rust's lowering.

## Formulas

```
ulp error of a returned y w.r.t. exact z (Zimmermann et al.): e = |y - z| / ulp(z),
  ulp(z) = 2^(E-p) for 2^(E-1) <= |z| < 2^E (p = 53), 2^-1074 in the subnormal range
correctly rounded (CR): y = RN(z); implies e <= 0.5, but e = 0.5 can still be wrong for ties [D-zimmermann2026 fn. 3]
CR => reproducible: every CR implementation returns RN(z), a unique double, independent of algorithm, CPU and build
Table-maker's dilemma: deciding RN(z) needs z to precision 2p + O(1) bits in the worst case (hence slow paths or
  proven worst-case tables; CORE-MATH uses the latter)
```

## Numbers

- glibc ≥ 2.28 `sin`/`cos`: ~0.55 ulp design bound, 850 to 2750 incorrectly rounded results per million (commit
  message); measured 1,200 per million on [-8,8].
- glibc ≥ 2.29 `exp` 0.509 ulp, `exp2` 0.507, `pow` ~0.54 (commit messages); Zimmermann 2026: 0.511 / 0.511 / 0.523.
- FMA vs non-FMA glibc dispatch: about 0.07 % of sin/cos/exp/pow results differ (measured).
- libmvec (fast-math) sin: up to 2.86 ulp, 64 % of results differ from scalar (measured).
- Go math vs glibc: 0.7 % (log) to 38 % (pow) of results differ (measured).

## What it means for a build

- First choice: keep libm out of the per-sample path. Compute the filter coefficients once, store them
  as binary64 tables with a checksum, and load the same table everywhere.
- Where per-sample transcendentals are unavoidable (volume ramps in dB, limiter curves), either (a) use correctly rounded
  functions (CORE-MATH or LLVM libc, statically linked, MIT/Apache), which match any other CR implementation and are
  independent of CPU and version; or (b) pin one libm (same version and same dispatch target) and check it against golden vectors.
- Fix the vCPU model of a virtual machine (an explicit model with FMA and AVX2, not `host` and not a model without FMA) and record it
  with the reference vectors, because glibc's ifunc picks a different `sin/cos/exp/log/pow` by CPU flag.
- Go's `math` package is not reproducible across CPUs; avoid it for numerics. Rust is fine (it uses the platform libm and never contracts), but then
  Rust's libm *is* glibc's, with all the above.
- Pin glibc (or musl) versions in the images. A glibc bump is a numerics change, and 2.27/2.28/2.29/2.41 to 2.44 each
  changed results for some functions.
