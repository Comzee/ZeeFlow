# Random numbers for dither

## What is established

**What dither needs from a PRNG.** Dither theory assumes iid uniform values, independent between the two uniforms
that make a TPDF sample, and (for uncorrelated stereo noise) independent between channels [B-W97 §5.4; B-LWV92].
Practical requirements, partly inference:

- (a) no detectable correlation at the lags a shaper and an ear could expose;
- (b) a period far longer than any track or session;
- (c) good *high* bits, since the top bits are used;
- (d) cheap: about 1.5-3 M values/s;
- (e) bit-exact reproducibility across compilers and CPUs.

Cryptographic strength is not needed.

**The generator families, as tested by TestU01 (BigCrush) and PractRand:**

- **LCG** (for example Numerical Recipes' `ranqd1`: `x = 1664525·x + 1013904223 mod 2^32`, which is SoX's dither
  PRNG [B-SoX util.h]). Its low bits are weak; the period is 2^32. O'Neill: generators "fail because [their]
  low-order bits are weak, whereas [variants that] only [return] the top 32 bits" pass [B-PCG §2].
- **xorshift (plain)** and **Mersenne Twister (MT19937)**: F₂-linear. TestU01's linear-complexity test "can
  actually find nonrandom behavior in the Mersenne Twister … and all sizes of the unaugmented XorShift generators in
  less than five seconds" [B-PCG]. Vigna's table lists MT19937-64 and SFMT19937 as failing "Binary rank, linear
  complexity" [B-Vigna-page]. Vigna 2019: MT "has, in fact, severe defects, and should never be used as a
  general-purpose pseudorandom number generator" [B-Vigna19]. For dither these linear-test failures are harmless in
  practice, since a dither stream is not a linear-algebra test. But MT has a 2.5 KB state, slow seeding and offers
  nothing over smaller generators.
- **xoshiro256++ / xoshiro256\*\*** (Blackman and Vigna). xoshiro256++ "passes all statistical tests we are aware
  of" [B-BV-xoshiro]. The `+` variants have weak *lowest* bits that "will fail linearity tests" but have "no impact
  at all if you generate floating-point numbers using the upper bits" [B-Vigna-page]. Jump functions give
  non-overlapping substreams of 2^128 steps. Vigna recommends SplitMix64 to expand a 64-bit seed into the state
  [B-Vigna-page].
- **PCG** (O'Neill): an LCG with a permutation output function. It passes BigCrush [B-PCG], is NumPy's default
  (PCG64) and has stream selection built in.
- Vigna's table [B-Vigna-page] reports no failures for xoshiro256++/\*\*, xoshiro256+ (upper 53 bits tested),
  SFC64, PCG (NumPy) and PCG (Go). SplitMix64 fails "Collision" and xoroshiro128+ fails Hamming-weight dependency at
  5 TB. As examples of weak generators, "XORWOW fails PractRand after 8 MB of output" [B-Vigna-page].

**Producing TPDF.**

- **Sum or difference of two independent uniforms**: d = (u₁ − u₂)·Δ, with u in [0, 1). This is 2RPDF, exact
  per-sample TPDF, iid, white [B-LWV92 §6]. SoX and Faust do this [B-SoX; B-Faust].
- **High-pass ("sloped") TPDF**: d[n] = (r[n] − r[n−1])·Δ, one uniform per sample. The per-sample marginal is TPDF
  and the variance is Δ²/6, but the PSD is `(Δ²/12)·|1 − e^{−jω}|²`: 0 at DC, +6 dB at fs/2. That puts the dither's
  own noise out of band. SoX uses it ("-S sloped TPDF") without shaping at rates ≥ 22.05 kHz [B-SoX]. Inside a
  noise shaper it is only guaranteed for integer-coefficient H(z) (Craven [B-W97 p. 122]).
- **Exact integer TPDF from one 64-bit draw** (inference): split one 64-bit output into two 32-bit halves a and b.
  Then `d = (int64)a − (int64)b` in units of 2^−32 LSB gives a discrete TPDF with 2^−32 LSB resolution. Discrete
  dithers keep the moment properties [B-LWV92 §5, ref 3].

**Per-channel decorrelation.** Wannamaker [B-W97 §5.4]: "interchannel sharing of random numbers for the purposes of
dither generation will introduce interchannel correlations between error signals … such correlations may affect the
spatial image of the noise". Gerzon's "diamond dither" (v₁ = η₁ + η₂, v₂ = η₁ − η₂) uses two uniforms for two
TPDF channels. Its rows are orthogonal, so the channels are *uncorrelated* but not independent. In general the
channels' error correlation is zero iff the mixing matrix rows are mutually orthogonal (Eq. 5.44). The simplest
correct choice is independent streams per channel.

**Bit-exact reproducibility.**

- *Integer* generators (xoshiro, PCG, SplitMix64, MT) are fully specified by fixed-width unsigned arithmetic, so
  they are bit-identical everywhere. The C++ standard even pins test vectors: "The 10000th consecutive invocation of
  a default-constructed object of type mt19937 produces the value 4123659995" (mt19937_64: 9981545732273789042)
  [B-CXX-predef].
- But **"The algorithms for producing each of the specified distributions are implementation-defined"**
  [B-CXX-dist]: `std::uniform_real_distribution` and `std::normal_distribution` differ between libstdc++, libc++ and
  MSVC.
- **Integer-to-float**: `(x >> 11) * 0x1.0p-53` gives a dyadic in [0, 1) that is exact, platform-independent and
  uses the upper bits [B-Vigna-page].

## Formulas

```
xoshiro256** next:  result = rotl(s1 * 5, 7) * 9;  t = s1 << 17;
                      s2 ^= s0; s3 ^= s1; s1 ^= s2; s0 ^= s3; s2 ^= t; s3 = rotl(s3, 45)     [B-BV-xoshiro Fig. 4]
SplitMix64 seeding:   z += 0x9e3779b97f4a7c15; z = (z ^ (z>>30)) * 0xbf58476d1ce4e5b9;
                      z = (z ^ (z>>27)) * 0x94d049bb133111eb; return z ^ (z>>31)                 (constants: Vigna's splitmix64.c; not re-checked here)
uniform double:       u = (x >> 11) · 2^−53                     ∈ [0,1), exact
TPDF (float):         d = (u1 − u2)·Δ        var Δ²/6, support (−Δ, Δ)
TPDF (int, 1 draw):   d = (int64)(x & 0xffffffff) − (int64)(x >> 32)  [units 2^−32 LSB]
High-pass TPDF:       d[n] = (r[n] − r[n−1])·Δ,  PSD_d(ω) = (Δ²/12)·4 sin²(ω/2)
```

## Numbers

Draw rates and wrap-around times, computed here. Two uniforms per sample per channel, stereo:

| fs | draws/s | 2^32 period (32-bit LCG/xorshift32, SoX `ranqd1`) | 2^48 (drand48) | 2^64 | xoshiro128 (2^128 − 1) |
|---|---|---|---|---|---|
| 705.6k | 2.82 M | **1520 s = 25 min** | 3.2 years | 2.1·10⁵ years | 3.8·10²⁴ years |
| 768k | 3.07 M | **1400 s = 23 min** | 2.9 years | 1.9·10⁵ years | 3.5·10²⁴ years |

A 32-bit-state generator repeats its whole dither sequence within one long album at these rates. A periodic dither of
about 23 minutes is not audible as such, but it breaks the iid assumption at that lag, and it is avoidable.

Speed: xoshiro256++ runs about 0.86 ns per 64-bit value on an i7-8700B [B-BV-xoshiro]. A stereo stream needs ≤ 3.07 M values/s
(≤ 1.5 M with one-draw integer TPDF), which is < 0.3 % of one core.

SoX's seeding is `p->ranqd1 = ranqd1(sox_globals.ranqd1) + effp->flow` [B-SoX]: per-channel seeds that differ by
the flow index in one 32-bit LCG. Inference: the streams are offset copies of the same short-period sequence, not
independent streams. Do not copy that.

## What it means for a build

- Use **xoshiro256++ (or \*\*) or PCG64**. Seed with SplitMix64 from a logged 64-bit seed. Give each channel its own
  stream (xoshiro `jump` per channel, or a PCG stream id). Never a 32-bit LCG (it wraps in 23-25 min) and never
  shared-and-offset seeds.
- Generate TPDF as an integer difference of two 32-bit halves of one 64-bit output, or as `u1 − u2` from two
  53-bit doubles. Never use `std::uniform_real_distribution` or `std::normal_distribution` (implementation-defined).
  Use only the *upper* bits.
- For bit-exactness: fixed PRNG, fixed seed per run, fixed channel and stream order, fixed draw order per sample.
  Include a known-answer test (first N outputs for seed S) in the test suite, like the C++ standard's
  10000th-value checks.
- One draw per channel per sample is plenty; no SIMD or GPU tricks are needed at about 3 M values/s.
