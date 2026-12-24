# Volume and gain

## dB laws and exact gain computation

### What is established

- A level in dB maps to a linear amplitude gain as g = 10^(dB/20). BS.1770-5 uses this convention
  for dB TP: "calculating '20log10' of the ... absolute value" [C-itu-bs1770-5, Annex 2 §3].
- IEEE 754-2019 **recommends** correctly rounded elementary functions but does not require them,
  "current mathematical libraries do not provide correct rounding", "thus, users might get different
  results with different libraries, or different versions of the same library"
  [C-gladman-2026, p. 1].
- glibc says outright that it "does not aim for correctly rounded results for functions in the math
  library". Its goal is a result "within a few ulp", and it "does not aim for functions to satisfy
  ... monotonicity" [C-glibc-errors].
- Measured worst-case errors (lower bounds from a search), glibc 2.44 on x86_64 [C-gladman-2026,
  Tables 1–2]:

  | function | binary32 (float) | binary64 (double) |
  |---|---|---|
  | exp   | 0.502 ulp | 0.511 ulp |
  | exp2  | 0.502 ulp | 0.511 ulp |
  | exp10 | 0.502 ulp | 0.513 ulp |
  | pow   | 0.817 ulp | 0.523 ulp |

  The same tables give 0.500 for LLVM's libc, which is correctly rounded. The paper also reports
  results that differ between AMD and Intel CPUs for the *same binary* (`expm1l`) [C-gladman-2026, p. 9].
- Fused multiply-add contraction changes results. GCC's default is `-ffp-contract=fast` ("forming
  of fused multiply-add operations if the target has native support") except in a strict ISO mode
  (`-std=c11`), where it is `off` [C-gcc-fpcontract].

### Formulas

The three usual forms, with the roundings that actually happen (RN = round to nearest double):

```
(a) g = pow(10, RN(x/20))            or exp10(RN(x/20))
(b) g = exp2(RN(x * K2)),            K2 = RN(log2(10)/20)  = 0x1.542a5a12e1c5bp-3 = 0.16609640474436813
(c) g = exp (RN(x * KE)),            KE = RN(ln(10)/20)    = 0x1.d791c5f888822p-4 = 0.11512925464970228
```

Error model *(inference, checked against the numbers below)*. If the exponent argument t picks up an
absolute error Δt, the relative error of the gain is:

```
(b) exp2: δg/g = ln2 · Δt      (c) exp: δg/g = Δt      (a) 10^y: δg/g = ln10 · Δy
Δt ≤ ulp(t)/2 (rounding of the product)  +  |x| · |ΔK| (rounding of the constant)
```

For |t| in [16, 32), for example x = −96 … −120 dB in form (b), ulp(t) = 2^−48. Rounding the
argument alone then gives δg/g ≤ ln2·2^−49 ≈ 1.2e−15, which is 5.5 to 11 ulp of the result (one
result ulp is 2^−53 to 2^−52 relative). The constant adds up to |x|·2^−56·ln2 ≈ 1.2e−15 more at
−120 dB. Every runtime gain law is therefore **several ulp** from the correctly rounded value at
large attenuations. The libm's own error is a small part of that.

In dB the error is negligible: 1e−15 relative is 1e−14 dB. **This is purely a bit-exactness problem,
not an audibility problem.**

### Numbers

Reference: 10^(x/20) correctly rounded (mpmath, 200 bits) for the machine input x. glibc was called
through ctypes.

**Double precision.** Share of results that are correctly rounded, and the worst error:

| method | 0.5 dB grid −127.5…+12 (n=280) | 0.01 dB grid −100…0 (n=10001) | 100k random x ∈ [−120,0] |
|---|---|---|---|
| `pow(10, x/20)` | 36.4 % exact, max 8 ulp | 33.3 %, 8 ulp | 30.4 %, 8 ulp |
| `exp10(x/20)` | 36.4 %, 8 ulp | 33.3 %, 8 ulp | 30.4 %, 8 ulp |
| `pow(10, x*0.05)` (0.05 is inexact) | 32.9 %, 15 ulp | 30.0 %, 15 ulp | 27.7 %, 15 ulp |
| `exp2(x*K2)`, K2 correctly rounded | 29.3 %, 14 ulp | 25.8 %, 16 ulp | 22.7 %, 17 ulp |
| `exp2(x*K2)`, K2 = `log2(10.)/20.` at run time | 8.9 %, 21 ulp | 7.3 %, 21 ulp | 6.4 %, 25 ulp |
| `exp2((x*log2_10)/20)` (two roundings) | 24.6 %, 15 ulp | 21.2 %, 20 ulp | 18.6 %, 23 ulp |
| `exp(x*KE)`, KE correctly rounded | 26.1 %, 12 ulp | 25.2 %, 13 ulp | 22.7 %, 14 ulp |
| `exp(x*KE)`, KE = `log(10.)/20.` at run time | 19.3 %, 16 ulp | 19.7 %, 15 ulp | 17.4 %, 16 ulp |
| `exp2(x*K2f)`, **float32 constant** in a double pipeline | 0.4 %, ~4e8 ulp | 0.01 % | 0.00 %, rel. err up to 4.6e−8 |

- **The constant alone is a trap.** `log2(10.0)/20.0` computed in double gives
  `0x1.542a5a12e1c5ap-3`, **1 ulp below** the correctly rounded `…5bp-3`. Likewise
  `log(10.0)/20.0` is 1 ulp above `RN(ln10/20)`. That 1-ulp change in K2 alone changes **90.2 %**
  of the gains (pairwise table below).
- **Most of the error is the argument, not the libm.** On already-rounded arguments, glibc 2.43 is
  correctly rounded in 99.88–99.95 % of cases and never more than 1 ulp off:

  | function | double, misrounded by 1 ulp | float, misrounded by 1 ulp |
  |---|---|---|
  | exp2 | 50 / 50,000 | 38 / 50,000 |
  | exp | 43 / 50,000 | 29 / 50,000 |
  | exp10 | 58 / 50,000 | 26 / 50,000 |
  | pow(10, ·) | 50 / 50,000 | 24 / 50,000 |

- **The laws disagree with each other most of the time.** Share of differing double results (same
  glibc), 1/256 dB grid −127.996…0 (n = 32,768; the 0.5 dB and random sets agree within ±1.5 points):

  | | pow | exp2, K2 RN | exp2, K2 runtime | exp, KE RN | exp10 |
  |---|---|---|---|---|---|
  | pow | 0 | 82.1 % | 90.8 % | 82.5 % | 0.1 % |
  | exp2, K2 RN | | 0 | 90.6 % | 88.4 % | 82.1 % |
  | exp2, K2 runtime | | | 0 | 84.2 % | 90.8 % |
  | exp, KE RN | | | | 0 | 82.5 % |

  glibc's `exp10(y)` and `pow(10, y)` agree on 99.9 % or more of inputs. The three families
  (10^y, 2^t, e^t) agree only 10–18 % of the time.
- **float32.** With float input, float maths and a float result: powf/exp10f 31–36 % exact, max
  7–8 ulp; exp2f(x·K2f) 25–30 %, max 11–12 ulp; expf(x·KEf) 25–34 %, max 7–8 ulp. **Computing in
  double and rounding once to float was correctly rounded in 100 % of 111,482 cases**, for both
  `(float)pow(10,(double)xf/20)` and `(float)exp2((double)xf*K2)`.
- **float32 versus double input.** Taking the same nominal dB as a float32 instead of a double
  changes the correctly rounded double gain for 960 of 1201 values on the 0.1 dB grid. The largest
  relative change is 3.5e−7 (−129 dB). On the 0.5 dB grid nothing changes, because k/2, and any
  k/2^m with small k, is exact in both formats.
- **NumPy against glibc**, same arguments: double `np.exp2/np.exp/np.power` matched glibc
  bit-for-bit (0 / 50,000). float32 `np.exp` differed from glibc `expf` in **39.1 %** of cases
  (NumPy's own SIMD float32 exp). float32 `np.exp2` and `np.power` matched. A NumPy float32
  reference model therefore cannot be used as the oracle for C code that calls `expf`.
- **FMA contraction** (`math.fma(a,b,c)` against `a*b+c`): a ramp `g0 + n*d` differs in **35.8 %**
  of samples, `x*g + e` (gain plus error feedback) in **25.0 %**, an FIR accumulate
  `acc + h*x` in 0.2 % (computed here).

### What it means for a build

- **Never call libm for gains at run time.** Hold volume as an integer code (next section). Turn codes into
  gains through a table of correctly rounded doubles made offline (MPFR or mpmath) and stored as
  hex-float literals. That is bit-exact on every libm, compiler and CPU, ARM included. 256 entries
  cover 0.5 dB × 128 dB. Every UAC2 1/256 dB code needs 32,768 entries (256 KiB of doubles).
- If a runtime formula is unavoidable, pin it as **form, constants (hex literal, correctly rounded)
  and libm version** together. Never compute K = log2(10)/20 at run time or in float.
- Build the gain/ramp code with `-ffp-contract=off`, and write any FMA you want with an explicit
  `fma`, so a compiler upgrade cannot move results by 25–36 % of samples.
- A float32 gain, if needed (for example on the ARM receiver), is computed in double and rounded
  once.

## Volume steps and their representation

### What is established

- USB Audio Class 2.0 sets the volume unit for Feature Units: CUR, MIN and MAX run from
  +127.9961 dB (0x7FFF) down to −127.9961 dB (0x8001) "in steps of 1/256 dB or 0.00390625 dB
  (0x0001)". Code **0x8000 means silence (−∞ dB)**, "must always be implemented" and must never
  be reported as MIN [C-usb-uac2, §5.2.5.7.2]. The Mixer Control uses the same Q8.8 dB format
  [C-usb-uac2, §5.2.5.5.1].
- BS.1770's listening tests adjusted level "in 0.25 dB steps" [C-itu-bs1770-5, Annex 1 test
  description]. This is context only.
- *(inference / common practice, not verified from a datasheet)* Many hardware volume ICs use
  8-bit codes in 0.5 dB steps (0 to −127.5 dB). The table below is built for that grid.

### Formulas

```
code c (integer, 1/256 dB units, UAC2):   dB = c / 256      (exact in float and double)
0.5 dB index i:                           dB = −i/2,  g_i = 10^(−i/40)
adjacent 0.5 dB ratio:                    10^(0.5/20) = 1.0592537251772889  (5.93 %)
Qm.n coefficient:                         q = round(g · 2^n);  realised dB = 20·log10(q / 2^n)
```

### Numbers

0.5 dB table, correctly rounded (excerpt):

| idx | dB | gain (double, correctly rounded) | double hex | float32 bits | Q1.23 code (2^23 = 1.0) | Q1.23 realised error |
|---|---|---|---|---|---|---|
| 0 | 0.0 | 1 | `0x1.0000000000000p+0` | `0x3f800000` | 8388608 | 0 |
| 1 | −0.5 | 0.94406087628592339 | `0x1.e35bf27a298b9p-1` | `0x3f71adf9` | 7919357 | <1e−5 dB |
| 2 | −1.0 | 0.89125093813374556 | `0x1.c8520affa0a4bp-1` | `0x3f642905` | 7476355 | <1e−5 |
| 3 | −1.5 | 0.84139514164519513 | `0x1.aecb5810c240dp-1` | `0x3f5765ac` | 7058134 | <1e−5 |
| 4 | −2.0 | 0.79432823472428149 | `0x1.96b230bcdc434p-1` | `0x3f4b5918` | 6663308 | <1e−5 |
| 6 | −3.0 | 0.70794578438413791 | `0x1.6a77deae8ab8ap-1` | `0x3f353bef` | 5938680 | <1e−5 |
| 7 | −3.5 | 0.66834391756861455 | `0x1.56312c88e01ccp-1` | `0x3f2b1896` | 5606475 | <1e−5 |
| 12 | −6.0 | 0.50118723362727224 | `0x1.009b9cf334252p-1` | `0x3f004dce` | 4204263 | <1e−5 |
| 20 | −10.0 | 0.31622776601683794 | `0x1.43d136248490fp-2` | `0x3ea1e89b` | 2652711 | <1e−5 |
| 24 | −12.0 | 0.25118864315095801 | `0x1.0137987dd704cp-2` | `0x3e809bcc` | 2107123 | <1e−5 |
| 40 | −20.0 | 0.1 (RN) | `0x1.999999999999ap-4` | `0x3dcccccd` | 838861 | <1e−5 |
| 60 | −30.0 | 0.031622776601683791 | `0x1.030dc4ea03a72p-5` | `0x3d0186e2` | 265271 | <1e−5 |
| 80 | −40.0 | 0.01 (RN) | `0x1.47ae147ae147bp-7` | `0x3c23d70a` | 83886 | −0.00001 |
| 96 | −48.0 | 0.0039810717055349725 | `0x1.04e74cc73ee87p-8` | `0x3b8273a6` | 33396 | +0.00009 |
| 120 | −60.0 | 0.001 (RN) | `0x1.0624dd2f1a9fcp-10` | `0x3a83126f` | 8389 | +0.00041 |
| 144 | −72.0 | 0.00025118864315095801 | `0x1.0763f01e8e5aep-12` | `0x3983b1f8` | 2107 | −0.00051 |
| 168 | −84.0 | 6.309573444801932e−05 | `0x1.08a4876c13120p-14` | `0x38845244` | 529 | −0.00468 |
| 180 | −90.0 | 3.1622776601683795e−05 | `0x1.09456549be1bdp-15` | `0x3804a2b3` | 265 | −0.00888 |
| 192 | −96.0 | 1.5848931924611134e−05 | `0x1.09e6a4f05e629p-16` | `0x3784f352` | 133 | +0.00323 |
| 216 | −108.0 | 3.9810717055349725e−06 | `0x1.0b2a4a8665482p-18` | `0x36859525` | 33 | −0.10352 |
| 240 | −120.0 | 9.9999999999999995e−07 | `0x1.0c6f7a0b5ed8dp-20` | `0x358637bd` | 8 | −0.41200 |
| 255 | −127.5 | 4.2169650342858225e−07 | `0x1.c4cb0d5ed14f5p-22` | `0x34e26587` | 4 | +1.06740 |

(RN: rounded to the nearest double.)

- **Fixed-point coefficients break the law at the bottom of the range.** With Q1.23 coefficients
  (a 24-bit DSP or DAC volume) the realised error first exceeds 0.01 dB at −89 dB. Steps go uneven
  below about −100 dB (−0.53 dB, then −0.67 dB) and **collapse below about −120 dB**: −120 and
  −120.5 dB share code 8, and −127 and −127.5 dB share code 4. With Q1.15 (16-bit), the 0.01 dB
  limit is passed at −38 dB, steps collapse from about −80 dB, and the worst error is +5.7 dB at −96 dB.
- In double the table is exact to about 1e−16 relative everywhere. No collapse happens above the
  denormal range (around −6000 dB).
- The UAC2 grid (−k/256) is exact in double, so the input side of the gain law adds no rounding.

### What it means for a build

- Use a **signed integer volume code in 1/256 dB (UAC2 Q8.8)** as the single representation from
  UI to engine. Map it through a correctly rounded table (section above). Treat code 0x8000, and anything
  below a floor such as −127.996 dB, as true mute (gain exactly 0.0, after a ramp).
- Never let a downstream fixed-point volume (USB interface, DAC chip) attenuate. Pin it at unity,
  because its own law falls apart below −90 to −120 dB.

## Ramps, smoothing and zipper noise

### What is established

- Applying a new gain instantly makes "zipper" noise. McNally (JAES 1984) names it in digital
  dynamic-range control, where it came from restricted-accuracy processing, and reports it removed
  by smoothing (AES e-library abstract, as shown in search results) [C-mcnally-1984]. Zölzer's
  *DAFX* covers parameter smoothing but was not accessed.
- The standard compressor ballistics are one-pole smoothers on the gain in dB. Peak-detector form
  [C-giannoulis-2013, Eq. 5–6, citing the 2012 tutorial C-giannoulis-2012]:

  ```
  y1[n] = max(xL[n], αR·y1[n−1] + (1−αR)·xL[n]);   yL[n] = αA·yL[n−1] + (1−αA)·y1[n]
  αA = e^(−1/(τA·fs)),  αR = e^(−1/(τR·fs));       c[n] = 10^((M − yL[n])/20)
  ```

  The paper notes that the measured release time is then about τA + τR [C-giannoulis-2013, §1.2].
  It also says that "very short attack and release times should be avoided because they introduce
  ... pumping, breathing, low frequency distortion" [C-giannoulis-2013, §2.1].
- Infinite-impulse-response (IIR) smoothers "never quite reach their target" [C-signalsmith-2022].
  Finite (FIR) smoothing, such as cascaded box filters, reaches the target exactly and keeps a
  smoothed gain below a bound [C-signalsmith-2022].

### Formulas

A gain change Δg applied over a normalised shape s(t) (s(0) = 0, s(T) = 1) on a carrier at f0
makes sidebands at f0 ± Δf with amplitude density

```
|G(Δf)| = |Δg| · |D(Δf)| / (2π Δf),     D(f) = ∫ s'(t) e^(−j2πft) dt
instantaneous step (zipper):  D = 1  -> sidebands fall only as 1/Δf (−6 dB/oct)
linear ramp:      D = sinc(Δf T)                       envelope 1/(π Δf T)        -> total −12 dB/oct
raised cosine:    D = cos(π Δf T) / (1 − (2 Δf T)^2)   envelope ~1/(4 (Δf T)^2)   -> total −18 dB/oct
quintic 6u^5−15u^4+10u^3: s' continuous to 2nd order    envelope ~1/(Δf T)^3      -> total −24 dB/oct
one-pole, time constant τ:  D = 1/(1 + j2π Δf τ)        -> total −12 dB/oct, never settles exactly
dB-linear ramp (constant dB/s): s' jumps at both ends    -> like linear, a little worse for big changes
```

These follow from the Fourier transform of s'; they are also checked numerically below.

### Numbers

Sideband suppression against an instantaneous step, envelope (worst value within ±0.5/T),
Δf in units of 1/T:

| shape | 1/T | 2/T | 5/T | 10/T | 20/T | 50/T | 100/T |
|---|---|---|---|---|---|---|---|
| linear | −3.9 | −13.5 | −23.0 | −29.5 | −35.7 | −43.8 | −49.9 dB |
| raised cosine (half-Hann) | −2.1 | −23.0 | −39.9 | −52.0 | −64.1 | −80.0 | −92.0 |
| cubic smoothstep | −2.2 | −21.3 | −38.2 | −50.3 | −62.4 | −78.3 | −90.3 |
| quintic smootherstep | −1.6 | −18.1 | −45.6 | −65.0 | −83.7 | −108.0 | −126.2 |
| Blackman-derivative ramp | −1.1 | −10.6 | −59.5 | −76.4 | −94.8 | −119.0 | −137.2 |
| one-pole, τ = T/5 | −4.1 | −8.6 | −16.1 | −22.0 | −28.0 | −36.0 | −42.0 |
| dB-linear, 20 dB change | −2.8 | −10.7 | −20.1 | −26.5 | −32.8 | −40.9 | −46.9 |
| dB-linear, 60 dB change | −0.8 | −4.5 | −12.5 | −18.8 | −25.0 | −33.1 | −39.1 |

For a **T = 10 ms** ramp, the offset at which splatter is 60 / 100 / 140 dB below a step's:

| shape | −60 dB | −100 dB | −140 dB |
|---|---|---|---|
| linear | 31 kHz | >50 kHz | >50 kHz |
| raised cosine | 1.5 kHz | 15.8 kHz | >50 kHz |
| quintic | 0.76 kHz | 3.5 kHz | 17 kHz |
| Blackman-derivative | 0.46 kHz | 2.5 kHz | 11 kHz |

Zipper size: an unsmoothed step that lands on the peak of a full-scale sine leaves a jump of

| step | 0.1 dB | 0.25 dB | 0.5 dB | 1 dB | 2 dB | 6 dB |
|---|---|---|---|---|---|---|
| jump (dBFS) | −38.8 | −30.9 | −25.0 | −19.3 | −13.7 | −6.0 |

Ramp lengths in samples (needed for integer-length FIR smoothers and for latency):

| ramp | 44.1 kHz | 48 kHz | 705.6 kHz | 768 kHz |
|---|---|---|---|---|
| 1 ms | 44.1 | 48 | 705.6 | 768 |
| 5 ms | 220.5 | 240 | 3528 | 3840 |
| 10 ms | 441 | 480 | 7056 | 7680 |
| 50 ms | 2205 | 2400 | 35280 | 38400 |

Denormals: a one-pole smoother aimed at gain 0 (mute) decays geometrically forever. It enters the
**float32 denormal range after 0.44 s (τ = 5 ms) or 4.4 s (τ = 50 ms)**, and the double denormal
range after 3.5 s or 35 s, at any sample rate. On x86 that is the slow microcode path unless
FTZ/DAZ is set.

Recursion drift (double), computed here:
- A multiplicative ramp `g *= r` from 0 to −20 dB ends **+73 ulp** off after 441 steps, **+2067 ulp**
  after 7056, −10,899 after 35,280 and −183,313 after 705,600. That is still only 2e−10 dB, but it
  is not bit-reproducible unless the order of operations is fixed.
- A linear ramp built by accumulation (`g += d`, 1.0 → 0.1) ends −630 to −918,055 ulp off. The
  direct form `g0 + (g1−g0)·(n/N)` ends **2 ulp** off. Neither lands exactly on the target.

### What it means for a build

- Smooth volume with a **finite ramp of fixed length**: raised-cosine at minimum, quintic or a
  Blackman-derivative shape for −100 dB splatter within a few kHz on a 10 ms ramp. Run it on a
  **dB-linear path** for perceptual evenness *(inference)*. Avoid a one-pole smoother as the final
  gain path: its splatter falls only at −12 dB/oct, it never settles, and it runs into denormals.
- Evaluate the ramp **directly per sample** (`t = n/N`, then a polynomial or table), never by
  recursion. **Snap to the exact table gain when the ramp ends.** Ramp to mute down to a floor
  (for example −144 dB), then set exactly 0.0.
- With FTZ/DAZ on, or a floor-then-zero snap, denormals in the gain path cannot happen.
