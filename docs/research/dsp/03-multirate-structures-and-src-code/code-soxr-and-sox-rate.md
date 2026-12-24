# libsoxr and SoX `rate`: a source-level dissection

**Summary.** libsoxr (Rob Sykes, LGPL, last release 0.1.3 in 2018) is the reference open-source high-quality SRC.
It is a *planner* that turns one quality recipe into a cascade of at most three kinds of stage: half-band
decimators for power-of-2 reductions, FFT ("DFT") stages that do integer up/down-sampling by 2 or 4 in the frequency
domain, and one polyphase stage for the rational or irrational remainder (with linear, quadratic or cubic
interpolation *of the coefficients* when the ratio is irrational). Every filter is a Kaiser-windowed sinc whose
β and length come from fitted polynomials, the stopband starts exactly at the source Nyquist by default (no
aliasing, no imaging), and the attenuation is `(bits+1)·6.02 dB` plus a budget per stage. At 44.1k→705.6k "VHQ"
it is ×4 (1105 taps at 176.4k) then ×4 (73 taps at 705.6k): a 20.1 kHz passband, 180 dB images, about 5.6 ms of
impulse, against HQPlayer's single million-tap stage. All numbers here are from the source or computed here.

## Contents
1. What was read and how it was measured
2. The quality recipes (`soxr_quality_spec`)
3. The filter designer (`filter.c`): Kaiser β, length, cutoff, the `rho` trick
4. The stage planner (`_soxr_init` in `cr.c`)
5. The DFT stage: frequency-domain ×2/×4 up- and down-sampling
6. The polyphase stage and coefficient interpolation (`poly-fir.h`)
7. The half-band decimators (`half-coefs.h`)
8. Phase response: minimum and intermediate phase (`lsx_fir_to_phase`)
9. Arithmetic precision (`cr32`, `cr64`, SIMD) and the variable-rate engine
10. Stage plans for the rate pairs that matter (traced here)
11. Measured composite responses at ×16 and ×2
12. SoX's `rate` effect and its options
13. What it means for us

---

## 1. What was read and how it was measured

Source: libsoxr 0.1.3, commit 945b592b [soxr-src], files `src/soxr.c`, `soxr.h`, `cr.c`, `cr-core.c`, `filter.c`,
`half-coefs.h`, `poly-fir.h`, `poly-fir0.h`, `soxr-lsr.c`, `vr32.c`; SoX 14.4.2+git `src/rate.c` [sox-src].
The README states the lineage: "inspired by Laurent De Soras' paper 'The Quest For The Perfect Resampler' … in
essence, it combines Julius O. Smith's 'Bandlimited Interpolation' technique … with FFT-based over-sampling"
[soxr-src README; desoras2005; jos-resample].

Two instruments were used (computed here):
- **Stage trace.** libsoxr was rebuilt with `WITH_DEV_TRACE=1` and driven by `scripts/soxr_trace.py` and
  `scripts/soxr_trace_irr.py` (`SOXR_TRACE=1`). Each `lsx_debug` line in `cr.c`/`filter.c` prints the plan
  `>>shr preL/preM arbL/arbM postL/postM`, every `make_lpf(n, Fc, beta, rho, scale)` and every stage's length, DFT
  size, `Fp/Fs/Fn` and attenuation. Outputs: `scripts/soxr_trace.out`, `scripts/soxr_trace_irr.out`.
- **Impulse response.** For an integer up-ratio the whole chain is LTI at the output rate, so an input impulse returns
  the composite prototype. `scripts/measure_src.py` drives the stock Ubuntu libsoxr 0.1.3 through `soxr_oneshot`
  in float64 I/O and analyses the full (untruncated) response with a 2^22-point FFT. Outputs
  `scripts/measure_x16.out`, `measure_x2.out`, `measure_alias.out`.

## 2. The quality recipes

`soxr_quality_spec(recipe, flags)` (`soxr.c`, lines 103-143) fills four numbers: `precision` (bits),
`phase_response` (0-100), `passband_end` and `stopband_begin` (fractions of the lower Nyquist).

| Recipe | `#define` | precision (bits) | passband_end | Notes |
|---|---|---|---|---|
| QQ | 0 | 0 | — | "quick": a cubic (4-point) interpolator only, no filter |
| LQ | 1 | 16 | 1385/2048 = 0.67627 | "rolloff medium" (≤ 0.35 dB) |
| MQ | 2 | 16 | 1 − 0.05/to3dB(rej) = 0.9159 | rolloff medium |
| 16_BITQ | 3 | 16 | 0.9159 | |
| HQ = 20_BITQ | 4 | 20 | 0.91374 | the default when no spec is given |
| 24_BITQ | 5 | 24 | 0.91232 | |
| VHQ = 28_BITQ | 6 | 28 | 0.91133 | |
| 32_BITQ | 7 | 32 | 0.91050 | |
| LSR0Q/1Q/2Q | 8/9/10 | 28/24/20-ish (`55 − 4q`) | 0.931/0.832/0.663 | emulate libsamplerate's three sinc grades |

Here `rej = precision·20·log10 2` and `to3dB` is `lsx_to_3dB(a) = 1 − lsx_inv_f_resp(−3, a)`, the fraction of the
transition band that lies below the −3 dB point for a Kaiser design of attenuation `a` (a fitted closed form in
`filter.c`). The rule therefore fixes the **−3 dB point** at about 95 % of Nyquist and lets the 0 dB passband edge
float with the attenuation. `SOXR_STEEP_FILTER` (0x40) replaces 0.05 by 0.01: the −3 dB point moves to ~99 %
and the passband edge to 0.9823 (21.66 kHz at 44.1k). `stopband_begin = 1`: the stopband starts exactly at the
lower Nyquist, so the default is **alias- and image-free** by design. Phase: `"\62\31\144"[(recipe & 0x30)>>4]`, i.e.
50 (linear, 0x00), 25 (intermediate, 0x10), 100 (maximum, 0x20) and 0 (minimum, 0x30) (octal 62 = 50, 31 = 25, 144 = 100).
Flags: `SOXR_ROLLOFF_SMALL/MEDIUM/NONE` (≤ 0.01 dB, ≤ 0.35 dB, Chebyshev-like), `SOXR_HI_PREC_CLOCK`,
`SOXR_DOUBLE_PRECISION`, `SOXR_VR` (variable rate) [soxr-src `soxr.h` 245-304].

At 44.1k: VHQ passband_end 0.91133 = **20.095 kHz**, measured −3 dB at **20.95 kHz**, stopband from **22.05 kHz**
(computed here, §11).

## 3. The filter designer (`filter.c`)

Every FIR in libsoxr is a Kaiser-windowed sinc, `lsx_make_lpf(num_taps, Fc, beta, rho, scale)`:

```
m = N − 1,  z_i = i − m/2,  x = π z_i,  y = z_i / (m/2 + rho)
h[i] = scale · sin(Fc·x)/x · I0(β·sqrt(1 − y²)) / I0(β)          (symmetric, computed for i ≤ m/2 and mirrored)
```

- **`rho`**: the window is stretched to half-width `m/2 + rho` instead of `m/2`, so the outermost taps are not
  forced towards the window's edge value. `rho = 0.5` for single-phase filters, `0.63` (att < 120 dB) or `0.75` for
  the polyphase prototypes (`lsx_design_lpf`). This is a small, deliberate change of the window's effective
  length; it is not described anywhere outside the code (inference: it compensates for the prototype being sampled
  at `phases` times the rate, where the last real tap sits half a coarse sample inside the window's end).
- **Kaiser β (`lsx_kaiser_beta`)**: for att ≥ 60 dB, a cubic in `att` whose four coefficients are interpolated
  between ten rows indexed by `log2(tr_bw/0.0005)`; i.e. β depends weakly on the transition width as well as the
  attenuation. Kaiser's own formula `0.1102(A − 8.7)` is used only for 50 < A < 60. (Kaiser 1974's formula ignores
  the transition width; the fitted table corrects it for very narrow and very wide transitions; topic 02 covers the
  window's theory.)
- **Length (`lsx_kaiser_params`)**: `N = ceil(D/tr_bw + 1)` with `D = ((0.0007528358 − 1.577737e-05·β)·β + 0.6248022)·β + 0.06186902`
  for A ≥ 60 dB (a fit of D(β)), or Kaiser's `(A − 7.95)/(2.285·2π)` below 60 dB.
- **Cutoff**: `tr_bw = 0.5(Fs − Fp)` (half the 0-to-stop transition, so it is the 6 dB-to-stop distance),
  `Fc = Fs − tr_bw`, i.e. the sinc's cutoff is the middle of the transition band, normalised to the stage's own
  Nyquist and divided by the number of phases for a polyphase prototype.
- Polyphase prototypes get `N ≡ phases − 1 (mod phases)` taps so that each phase has `N/phases + 1` taps; single
  phase filters are forced to `N ≡ 1 (mod k)` (`k = 4`, or `2L` for a power-of-2 linear-phase DFT stage, so that
  the impulse peak lands on an output sample).

Design arithmetic is double throughout; coefficients are rounded to float only for the `cr32` engines (§9).

## 4. The stage planner (`_soxr_init`, `cr.c` 254-470)

Input: `io_ratio = Fin/Fout`, bits, Fp0, Fs0, phase. Output: up to `shr` half-band ÷2 stages, then an optional
"pre" DFT stage `preL/preM`, an optional "arb" polyphase stage `arbL/arbM`, and an optional "post" DFT stage
`postL/postM`. The logic, rewritten as steps:

1. **Power-of-2 decimation first.** While the remaining ratio ≥ 4 (i.e. downsampling by more than 2), peel off a
   ÷2 half-band stage (`shr` counts them).
2. **Pre stage.** The code sets `preM = upsample || (1.5 < arbM < 2)`, `postM = 1 + (arbM > 1 && preM)` and
   `preL = 1 + (!preM && arbM < 2) + (upsample && mode)`. For any upsampling at medium quality or better this gives
   `preL = 2`: the input is first upsampled ×2 by a DFT stage carrying the *sharp* filter. For a mild downsampling
   (48k→44.1k) it gives `preL = 2, preM = 0` ("2/0" in the trace): ×2 up with the sharp filter placed at the
   *output's* Nyquist, then a decimating polyphase stage. For 96k→44.1k it gives "1/0": a plain DFT low-pass at the
   input rate, then the polyphase stage. So **the steep transition is always realised by a DFT stage at the lowest
   rate where it can be**, exactly the Crochiere–Rabiner rule (see `multirate-theory.md` §4).
3. **Rational detection.** The fractional part of the remaining ratio is tested against `i = 1 … maxL`
   (`maxL = 2048`, or the coefficient-memory budget) for an exact `try/i` with relative error ≤ the 32-bit fixed-point
   step's error. If found, the arb stage becomes an exact `arbL`-phase polyphase filter; otherwise it uses
   2^phase_bits phases with coefficient interpolation.
4. **Small-integer optimisation (`iOpt`).** If the overall up-ratio `d = preL·arbL/arbM > 4` (and ≠ 5), the planner
   inserts a *post* DFT stage with `postL = 4·2^k` (≤ 256) and redoes the plan: the arb stage then works at a lower
   rate and the final ×4… is a cheap wide-transition DFT stage. For a small rational ratio (`max(L, M) < 5` or
   `L·M < 6`) everything collapses into one DFT stage.
5. **Attenuation budget.** With n stages, `att = (bits+1)·6.02 + 20·log10(n)` (each stage's error adds), plus
   another 6.02 dB if there is an arb stage (`attArb`). This is why the traced attenuation is 180.6 dB for VHQ with
   two stages (174.6 + 6.0) and 186.6 dB with three.
6. **Transition placement per stage.** Pre stage: passband to Fp0, stopband at Fs0 (= the source Nyquist), at
   `Fn = max(preL, preM)`. Arb stage: when upsampling, its stopband is put at `2 − Fs1` (in units of the stage
   input's Nyquist) or, at higher modes, `2 − (Fp1 + 0.7(Fs1 − Fp1))`: images of the already-filtered band may fall
   into the arb stage's transition band but not into the audio band. Post stage: passband `Fp0/alpha`, stopband
   `max(2 − Fs0/alpha, 1)` (relative), i.e. a very wide transition (traced: Fp = 0.228, Fs = 1.75 at Fn = 4).
7. **Optional `SOXR_MAINTAIN_3DB_PT`**: if the pre and post transitions overlap, `tbw_tighten` (a fitted cubic)
   narrows the pre stage's transition so that the composite −3 dB point stays put.

## 5. The DFT stage (`dft_stage_fn`, `dft_stage_init`)

A DFT stage is one FIR applied by overlap-save FFT convolution with `dft_length = 2^range_limit(⌊log2 N + 2.77⌋, min, …)`,
i.e. about **4–8× the filter length** ("4 x nearest power of 2 or half of that if danger of causing too many cache
misses"), bounded by the runtime spec's `log2_min_dft_size`/`log2_large_dft_size` (defaults 10 and 17). Output per
block = `dft_length − (N − 1)`.

**Frequency-domain interpolation (power-of-2 L).** Instead of zero-stuffing in time, the stage reads
`portion = dft_length/L` input samples, takes their real FFT of size `portion`, then builds the length-`dft_length`
spectrum by *mirroring and repeating* it L times (`/* Mirror image. */`, then `memcpy` doublings), multiplies by the
filter's spectrum and inverse-transforms once at the output rate. This is the exact DFT identity "zero-stuffing by L
in time = L-fold periodic replication of the spectrum" that the [engineering page on FFT convolution](../../engineering/fft-convolution.md) lists as an inference; libsoxr is a
public, working implementation of it. Saving: one FFT of size K/L instead of K on the input side. **Frequency-domain
decimation (M = 2 or 4, `f_domain_m`)**: after the multiply, only `dft_length/M` bins are inverse-transformed
(`rdft_convolve_portion`, `rdft_obackward`), which aliases the spectrum by M in one step and so decimates for free.
Non-power-of-2 L falls back to explicit zero-stuffing into the FFT buffer.

The filter is stored pre-transformed with the `1/dft_length` scaling and `L` gain folded in
(`m = (1/dft_length)·rdft_multiplier()·L·multiplier`). FFTs: Ooura `fft4g` in double, or PFFFT (float SIMD) or
FFmpeg's avfft for the single-precision engines (`filter.c` macro block; `INSTALL`).

## 6. The polyphase ("arb") stage and coefficient interpolation

`poly-fir0.h` (exact phases, rational ratio) and `poly-fir.h` (interpolated, `COEF_INTERP` = 1, 2, 3). Time is kept
as a 64-bit fixed-point accumulator (`MULT32 = 2^32`, integer part = input index, fraction = position), or as a
`double` (`WITH_FLOAT_STD_PREC_CLOCK`), or with `SOXR_HI_PREC_CLOCK` as a 96-bit value for irrational ratios.
For each output: `phase = frac >> (32 − phase_bits)`, `x = remaining fraction` in [0, 1), and each tap is
evaluated as a polynomial in x:

```
order 1:  c = a + b·x
order 2:  c = a + (b + c2·x)·x
order 3:  c = a + (b + (c2 + d·x)·x)·x       (Horner; per tap per output)
```

`prepare_poly_fir_coefs` precomputes (a, b, c2, d) from neighbouring prototype samples f(−1), f0, f1, f2:
order 1 is linear interpolation (b = f1 − f0); order 2 is a 3-point parabola; order 3 is the 4-point cubic
`c2 = ½(f1 + f(−1)) − f0, d = (f2 − f1 + f(−1) − f0 − 4c2)/6, b = f1 − f0 − d − c2` (a Lagrange-type cubic through
the four prototype points). The number of phases is `2^phase_bits` with `phase_bits` taken from the table
`poly_firs[]` in `cr-core.c` (one row per quality mode × up/down × interpolation order; e.g. 9.4 bits for order 1 at
mode 1, 9.0 bits for order 3 at the highest mode), corrected by `−log2(mult)`. The planner chooses the **lowest order
whose table fits the coefficient budget** (`coef_size_kbytes`, default 400 kB in SoX, set by the runtime spec in
libsoxr), so a memory-rich run uses more phases and a lower order.

Traced examples (computed here, `soxr_trace_irr.out`): 44.1k→48.001k, irrational: HQ uses 2048 phases × 15 taps
with linear coefficient interpolation (246 kB, float); VHQ uses 256 phases × 20 taps with **cubic** interpolation
(164 kB, double); 32-bit uses 512 phases × 22 taps, cubic. For the exact rational 44.1k→48k the arb stage is
80 phases × 20 taps (VHQ) with no interpolation at all (147:160 is reduced by the ×2 pre-stage to 80/147).

The coefficient-interpolation error is the error of interpolating a smooth function (the windowed sinc) between
samples spaced 1/2^b: for order p it scales as `O((2^-b)^(p+1)·max|h^(p+1)|)`, so each added bit buys
`6.02(p+1)` dB. The table bits in `poly_firs` are chosen so that this error sits below the stage's attenuation
(inference from the table structure; no design note exists in the source).

## 7. The half-band decimators (`half-coefs.h`, `half-fir.h`)

Seven fixed odd-symmetric half-band kernels of 7 … 13 non-zero one-sided taps, tabulated with their attenuation:
120.65, 136.51, 152.32, 168.08, 183.79, 199.46, 215.12 dB (`cr-core.c` `half_firs[]`; the 10–13 tap ones only in the
double engines). `find_half_fir` takes the first one whose attenuation exceeds the budget. They are used **only for
the power-of-2 decimation prefix** (`shr` stages), never for upsampling: e.g. 192k→44.1k VHQ is one ÷2 half-band
(`>>1`), then a DFT stage, then 147/320 polyphase (traced). Because the following stages filter again, these
half-bands may alias into the band that later stages remove (the Crochiere–Rabiner allowance).

## 8. Phase response (`lsx_fir_to_phase`)

The linear-phase design is converted by the **cepstral (homomorphic) method**: zero-pad to a power of two ≥ 32·N/…,
real FFT, `log|H|` with a *phase-unwrapping record* (`pi_wraps`: counts of π jumps in the original phase, which mark
the stopband zeros), inverse FFT to the real cepstrum, fold it (double the causal part, zero the anti-causal part),
FFT back → minimum-phase log-spectrum. **Intermediate phase** is not a separate design: the new phase is a linear
blend, `phase1·(linear phase) + (1 − phase1)·(min-phase phase + pi_wraps) − pi_wraps`, with `phase1 = phase/50`
(so 25 → half-way); then `exp` and inverse FFT. The output is windowed back to a length that depends on `phase1`
(`begin/end` constants 0.997 and 0.22) and the peak is found from the running sum. Traced at 44.1k→705.6k VHQ: the
1101-tap ×4 filter becomes **1101 taps with 98 % of them after the peak** (minimum phase) or **1713 taps with 43 %
after the peak** (intermediate; the filter gets *longer*). Measured: the minimum-phase composite has 0.12 ms of
response before its peak (≥ −140 dB) against 2.79 ms for linear phase (§11). The phase/time-domain consequences
belong to topic 04.

## 9. Precision and engines

`soxr_create` picks an engine (`soxr.c` 425-470): **cr32/cr32s** (single precision, SIMD) when
`precision ≤ 20` and `SOXR_DOUBLE_PRECISION` is not set, **cr64/cr64s** (double, AVX) otherwise; **vr32** for
variable rate. So HQ (20 bits) runs in float and its measured image floor is about −130 dB, set by float rounding,
not by the design (−132 dB design, §11). VHQ and 32-bit run in double. The engine string is reported by
`soxr_engine()` (traced: `cr32` for QQ…HQ, `cr64` for 24/28/32-bit). Multi-channel conversion can run channels on
several threads (OpenMP, `num_threads`). Numerics belong to topic 10.

`vr32.c` (variable rate, float only): a separate engine with a fixed set of half-band FIR tables (`vr-coefs.c`)
for power-of-2 pre-decimation and a polyphase stage whose ratio can change smoothly over a given number of
samples (`soxr_set_io_ratio(ratio, slew_len)`). It is libsoxr's answer to asynchronous SRC (see
`arbitrary-ratio-and-asrc.md`). **The two rates given to `soxr_create` set the largest input/output ratio, not the starting one**: `vr_create`
builds its halving stages for that maximum and never adds one. The author says so, and that exceeding it can click [soxr-forum]. Checked on
the system library 0.1.3 (`scripts/lists_check.py`, class (e)): created at 1:1 and wandering ±100 ppm about 1, a 1 kHz sine breaks up in clicks of up to 39 % of
its amplitude; created at 1.001:1, 2:1 or 100:1 it has none. (A single slow rise from 1 to 1.0001 did not click either way.) A larger maximum costs only
memory. The mode has one quality, "good enough" in the author's words, and was "thrown together very quickly" [soxr-forum].

**16-bit output: the dither fails where `unsigned long` is 32 bits.** libsoxr adds triangular dither to 16-bit integer output unless `SOXR_NO_DITHER` is
set. `rint-clip.h` draws two random words per block of 16 samples and shifts each by 3 bits per sample, which needs 56 bits. With 32, samples 1–8 of every block are
dithered properly, the 9th hardly and the last seven not at all. Reported in 2023 with a patch; no answer from the author in the thread [soxr-forum]. Confirmed
here by compiling that file unmodified at both widths (`scripts/drivers/soxr_dither.c`, `lists_check.out`):

| 1 kHz sine, peak level | 64-bit: level error / 3rd harmonic | 32-bit: level error / 3rd harmonic |
|---|---|---|
| 0.4 LSB | −0.05 dB / in the noise | **−6.1 dB** / in the noise |
| 2.3 LSB | 0.00 / −67 dB, in the noise | −0.18 / **−32 dB** |
| 10.3 LSB | 0.00 / −78 dB, in the noise | −0.02 / **−53 dB** |

- **Affected**: Windows, 32- and 64-bit, and 32-bit Linux, when the output is 16-bit integer with dither left on. FFmpeg's soxr path (`soxr_resample.c`) and
  PulseAudio's leave it on in the code read here. python-soxr carries the patch, its maintainer says [soxr-forum].
- **Not affected**: 64-bit Linux and macOS; float, double and 32-bit integer output anywhere; SoX's own `rate`, which does not use libsoxr. **None of the
  measurements in this topic are**: they ran on 64-bit Linux with floating-point output.
- **Way round it**: ask for float or 32-bit output and dither outside libsoxr.

## 10. Stage plans that matter (traced here)

| Conversion | Recipe | Plan (`>>shr pre arb post`) | Stage filters (taps @ stage output rate; att) | Engine |
|---|---|---|---|---|
| 44.1k→705.6k | VHQ | `0 4/1 1/1 4/1` | ×4 DFT: 1105 taps, Fp 0.911, Fs 1 (@176.4k), 180.6 dB; ×4 DFT: 73 taps, Fp 0.228, Fs 1.75 (@705.6k) | cr64 |
| 44.1k→705.6k | VHQ -s | same | ×4: 5489 taps (Fp 0.982); ×4: 73 taps | cr64 |
| 44.1k→705.6k | 32b | same | 1249 taps, 204.7 dB; 81 taps | cr64 |
| 44.1k→705.6k | HQ | same | 817 taps, 132.5 dB; 49 taps | cr32 |
| 44.1k→88.2k | VHQ | `0 2/1 1/1 1/1` | ×2 DFT: 533 taps, 174.6 dB | cr64 |
| 44.1k→352.8k | VHQ | `0 2/1 1/1 4/1` | ×2: 553 taps; ×4: 97 taps | cr64 |
| 44.1k→48k | VHQ | `0 2/1 80/147 1/1` | ×2 DFT 553 taps; polyphase 80 phases × 20 taps, exact | cr64 |
| 48k→44.1k | VHQ | `0 2/0 147/320 1/1` | DFT 601 taps; polyphase 147 phases × 20 taps | cr64 |
| 44.1k→768k | VHQ | `0 2/1 320/147 4/1` | ×2 DFT 573 taps (186.6 dB); 320 phases × 20 taps; ×4 DFT 73 taps | cr64 |
| 48k→705.6k | VHQ | `0 2/1 147/80 4/1` | ×2 DFT 573 taps; 147 phases × 20 taps; ×4 DFT 73 taps | cr64 |
| 96k→44.1k | VHQ | `0 1/0 147/320 1/1` | DFT 601 taps; polyphase 147 × 20 | cr64 |
| 192k→44.1k | VHQ | `1 1/0 147/320 1/1` | one ÷2 half-band, DFT 621 taps, polyphase 147 × 20 | cr64 |

The power-of-2 upsampling plan is **two stages, ×4·×4**, not one ×16 and not ×2·×2·×2·×2: the ×4 first stage at
176.4k holds the sharp 20.1→22.05 kHz transition in 1105 taps (≈ 6.3 ms), the second ×4 at 705.6k only needs to
reject images above 154 kHz and costs 73 taps. Compare the [engineering page on multistage structures](../../engineering/polyphase-and-multistage.md), whose Kaiser-estimate optimum was
2×8 or 2×2×4 for a 20 kHz passband: libsoxr's planner prefers fewer FFT stages because an FFT stage's cost grows
only logarithmically with its length (`fast-convolution-and-staging.md` §5).

## 11. Measured composite responses (computed here, `measure_x16.out`, `measure_x2.out`)

44.1k→705.6k (×16), float64 I/O, FFT of the complete impulse response:

| Setting | Ripple 0–20 kHz | Gain 21 kHz | Gain 22.05 kHz | −3 dB | Worst image ≥ 22.05k | Worst ≥ 24.1k | Span ≥ −140 dB | Before peak |
|---|---|---|---|---|---|---|---|---|
| LQ | (passband 14.9k) | −45.5 | −121 | 17.9k | −109 | −111 | 1.02 ms | 0.51 ms |
| MQ | 5e-5 dB | −3.5 | −122 | 20.97k | −109 | −112 | 3.82 | 1.91 |
| HQ (float) | 1e-5 dB | −3.7 | −142 | 20.96k | −130 | −130 | 4.54 | 2.27 |
| VHQ | 2e-8 dB | −4.1 | −185 | 20.95k | **−180.7** | −185.7 | 5.59 | 2.79 |
| 32-bit | 1e-9 dB | −4.2 | −209 | 20.95k | −205 | −209 | 6.01 | 3.01 |
| VHQ steep | 8e-9 dB | 0.000 | −188 | 21.83k | −180.6 | −184 | 26.3 | 13.2 |
| VHQ minimum phase | 2e-4 dB | −4.1 | −192 | 20.95k | −180.4 | −185 | 5.24 | **0.12** |
| VHQ intermediate | 4e-5 dB | −4.1 | −193 | 20.95k | −176.5 | −176.5 | 6.43 | 2.49 |

FFmpeg's `aresample=resampler=soxr:precision=28` gave a response identical to VHQ to the printed digits (it calls
the same library). Every recipe meets its design: the stated attenuation is reached, the stopband begins at 22.05 kHz,
and VHQ's passband is flat to 2·10^-8 dB to 20 kHz. Two caveats: (1) **the default (non-steep) recipes give up the
20–22 kHz octave-fraction**: −4 dB at 21 kHz, −3 dB at 20.95 kHz; `-s` (steep) is needed for a response flat to
21.6 kHz and it multiplies the first stage's length by five; (2) HQ's float engine limits it to about −130 dB.

**At a ratio that needs the interpolating polyphase stage** (44,100→47,999, `measure_real_irr.out`, `exam_checks.out`; the full table is
in `code-libraries.md` §11): the error of a full-band sine is −134 dB (HQ), −187 to −189 dB (VHQ) and −208 to −214 dB
(32-bit), flat with frequency. The passband is no longer flat to 10⁻⁸ dB, though: VHQ loses 0.001 dB at 18 kHz and **0.006 dB at
20 kHz**. That is the default roll-off option at work (`SOXR_ROLLOFF_SMALL`, "≤ 0.01 dB"), which presumably buys a shorter polyphase stage (inference);
with `SOXR_ROLLOFF_NONE` (SoX's `rate -f`) the loss is below 10⁻⁶ dB. Harmless, but worth setting for a null test. The default
clock makes a constant ratio error of 0.058 parts per billion; `SOXR_HI_PREC_CLOCK` (`rate -t`) removes it.

## 12. SoX's `rate` effect

SoX 14.4.2 does not call libsoxr: `src/rate.c` is the in-tree ancestor of the same code (same author, same planner
and `lsx_design_lpf`/`lsx_fir_to_phase` in `effects_i_dsp.c`), with sample type `double` [sox-src]. Its options
(`create()` in `rate.c`, opts string `"+i:c:b:B:A:p:Q:R:d:MILafnost" "qlmghevu"`):

| Option | Meaning in the code |
|---|---|
| `-q` | quick: cubic interpolation, no filter (quality 0) |
| `-l` | low: 16 bits, bandwidth 67.625 % (LOW_Q_BW0_PC), medium rolloff |
| `-m` | medium: 16 bits, medium rolloff |
| `-g` (undocumented) | 16 bits |
| `-h` (default) | 20 bits (≈ 126 dB attenuation for one stage) |
| `-e` (undocumented) | 24 bits |
| `-v` | 28 bits (≈ 175 dB one stage, 180.6 dB two) |
| `-u` (undocumented) | 32 bits |
| `-M` / `-I` / `-L` | phase 0 / 25 / 50 |
| `-p 0-100` | any phase (100 = maximum phase) |
| `-s` | steep: 3 dB bandwidth 99 % |
| `-b 74-99.7` | 3 dB bandwidth in % of Nyquist |
| `-B 53-99.5` | 0 dB bandwidth in % |
| `-a` | allow aliasing/imaging above the passband (stopband may start beyond Nyquist) |
| `-A 85-100` | anti-aliasing (stopband start) in % |
| `-R 90-200` | rejection in dB (overrides the quality's bits: `bits = R/6.02`) |
| `-d 15-33` | precision in bits |
| `-i -1..2` | coefficient interpolation order override |
| `-c` | maximum coefficient table size, kB (default 400) |
| `-t` | high-precision clock |
| `-n` | no small-integer optimisation |
| `-f` | rolloff none (flat to the passband edge, Chebyshev-like) |

The usage text's "REJ dB 125 / 175" is the one-stage attenuation `(bits+1)·6.02` rounded. Note one more detail:
when SoX itself inserts `rate`, `start()` multiplies the signal's headroom estimate by 0.705, citing "De Soras 4.1.2"
(the worst-case overshoot of a band-limited interpolator for a full-scale input; see the [engineering page on headroom](../../engineering/headroom-and-true-peak.md) on
inter-sample overs).

## 13. What it means for us

- libsoxr VHQ at ×16 is a **~1,100-tap-equivalent design with 180 dB images and a passband that ends at 20.1 kHz**.
  Its quality is set by the design rule (stopband at Nyquist, −3 dB at 95 %), not by length. HQPlayer's sinc-Mx
  (a million taps by its manual) spends ~1000× more for a cutoff measured at 21.02 kHz with a far narrower transition (topic 09).
  libsoxr is the right *baseline* to compare our chain against: same input, output to −180 dB, at a tiny fraction of
  the cost.
- Its two architectural ideas are worth copying: (1) **frequency-domain integer interpolation** (one input FFT of
  size K/L, spectral replication, one output IFFT) and (2) **put the sharp transition in the first, lowest-rate
  stage, then a short wide-transition stage**. See `fast-convolution-and-staging.md` for the costs at million-tap
  lengths.
- Its weak points for our use: the steep mode is the only way past 20 kHz; the float engine at ≤ 20 bits; no
  option to make the stopband start above Nyquist with a controlled 20–22.05 kHz response other than `-a`; and the
  project has been dormant since 2018 (0.1.3).
