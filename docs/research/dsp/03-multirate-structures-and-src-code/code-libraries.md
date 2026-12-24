# The other open-source resamplers, read from source

**Summary.** Nine libraries read at source level, each with its filter design, structure, defaults, precision and a
composite response measured on the real library at 44.1k→705.6k (resampy alone is only rebuilt from its formulas), and
most of them also at a ratio that needs coefficient interpolation (44,100→47,999, §11): libsamplerate (one long
Kaiser-sinc table, Smith–Gossett lookup with linear interpolation between table points, float), r8brain-free-src
(a sharp 2× FFT stage, fixed half-band FIRs, a polynomial-interpolated fractional-delay bank; double), zita-resampler
(short polyphase, a 3-term cosine window, 60 dB at Nyquist by design; float), the Speex resampler (Kaiser-sinc
tables, cutoff below Nyquist with imaging allowed near it; float), FFmpeg's swresample (32-tap Kaiser β = 9 by
default, centred *on* Nyquist when upsampling; its `cutoff` is ignored then), rubato and CamillaDSP (Rust; sinc
tables with linear/quadratic/cubic interpolation and an FFT synchronous resampler), resampy (fixed Kaiser tables) and
SSRC (polyphase plus a long, optionally minimum-phase FFT stage), and KFR 7 (exact-ratio polyphase Kaiser sinc whose
"perfect" quality is 8192 taps per phase). Four findings stand out. The two steepest open designs are SSRC "insane" and
KFR "perfect", both flat to 21 kHz and −3 dB at 22.01 kHz; SSRC's has the deeper stopband (−239 dB against −215) and does
it by FFT. r8brain's third half-band at ×16 delivers 25–35 dB less image rejection than requested, because the planner
picks it from the wrong table; one condition repairs it. SSRC's cheap profiles have a fixed tap count at the *output*
rate, so at ×16 they lose the treble (lightning is −3 dB at 3.8 kHz). And swresample's default leaves a −25 dB image at
24.1 kHz.

## Contents
1. Method and the common yardstick
2. libsamplerate (Secret Rabbit Code)
3. r8brain-free-src
4. zita-resampler
5. Speex resampler (speexdsp)
6. FFmpeg libswresample
7. rubato and CamillaDSP
8. resampy
9. SSRC (Shibata)
10. KFR 7 (`samplerate_converter`)
11. Ratios that need coefficient interpolation, measured
12. What each teaches

---

## 1. Method and the common yardstick

Every number below marked *measured* is from `scripts/measure_src.py` (`measure_x16.out`, `measure_x2.out`,
`measure_alias.out`): the system build of the library (Ubuntu: libsamplerate 0.2.2, libspeexdsp 1.2.x, libswresample
6.1 via the `ffmpeg` CLI with `internal_sample_fmt=dblp`) or a driver compiled here from the cloned source
(r8brain 7.7, zita-resampler 1.8; `scripts/drivers/`). An input impulse at 44.1k is converted to 705.6k (×16) and
the complete response is analysed by FFT. The real rubato 5.1.1, SSRC, KFR 7, PipeWire,
WebRTC, Android and libDSP resamplers were then built and measured the same way (`scripts/measure_real.py`,
`measure_real_x16.out`, `measure_real_irr.out`; how each was built: `scripts/drivers/BUILD.md`). The earlier prototypes
recomputed from the source formulas (`scripts/compute_protos.py`, `kfr_proto.py`) agree with the real libraries to
0.4 dB or better wherever both exist (PipeWire, rubato, KFR, WebRTC); only resampy's row is still *rebuilt*. The yardstick columns: ripple to
20 kHz, gain at 20/21/22.05 kHz, the −3 dB point, the worst image above 22.05 kHz (images of content in the
transition band) and above 24.1 kHz (images of content up to 20 kHz), and the impulse span above −140 dB.

## 2. libsamplerate (Secret Rabbit Code), 0.2.2, BSD-2 [lsr-src]

**Structure.** Smith–Gossett bandlimited interpolation [jos-resample]: one *half* windowed-sinc stored at
`increment` table points per zero crossing; for each output sample, `calc_output_single` (`src_sinc.c` 371-430) walks
the left and right wings of the table at a stride of `increment·min(1, ratio)` table points, **linearly
interpolating each coefficient between adjacent table entries** (`icoeff = c[i] + frac·(c[i+1] − c[i])`). The
position is a 32-bit fixed-point number with **12 fraction bits** (`SHIFT_BITS 12`), so the coefficient position is
quantised to 1/4096 of a table step. Coefficients are `float` (`coeff_t`), the data buffer is float, the
accumulators `left`/`right` are double. For downsampling the stride shrinks by the ratio, which widens the filter
in time and moves the cutoff down (the JOS scheme).

**Design (the `Octave/` scripts).** `generate_filter(cycles, fudge, increment, atten)`: `N = 4·cycles·fudge·increment`,
`f = sinc(m/fudge/increment)·kaiser(N, (atten + 0.5)/10)`, normalised to unit sum; `make_filter` bisects `fudge`
until the measured stopband start equals `0.5/increment` (the Nyquist). Stored tables (header comments):

| Converter | cycles | increment (points per zero crossing) | half length | design stopband | −3 dB "band width" |
|---|---|---|---|---|---|
| SINC_BEST | 69 | 2381 | 340,239 | 154.67 dB (atten 160) | 1.922 |
| SINC_MEDIUM | 21 | 491 | 22,437 | 120.61 dB (atten 122) | 1.811 |
| SINC_FASTEST | 8 | 128 | 2,464 | 100.71 dB (atten 100.3) | 1.605 (computed; the header's 0.484 is wrong) |

The band width's unit is 2 = Nyquist. Computed from the shipped coefficients (`scripts/lists_check.py`), BEST and MEDIUM match their headers and
FASTEST is 1.605, which is 17.69 kHz at 44.1 kHz, as measured below and as the documentation's "80 %" says. The design script's −3 dB line has a copying error
(`measure_filter.m` line 59 [lsr-tracker]), but it does not explain the 0.484: applied to the shipped table it gives 4.06. A user who re-ran the script for FASTEST got a worse
filter than the shipped one [lsr-tracker], so do not assume the tables can be regenerated from it.

**Measured at ×16.** SINC_BEST: flat to 1·10^-6 dB to 20 kHz, −0.59 dB at 21 kHz, −3 dB at 21.19 kHz, −119.6 dB
at 22.05 kHz, images above 24.1 kHz ≤ −147.5 dB (the float floor), span 6.1 ms. SINC_MEDIUM: −3.25 dB at 20 kHz,
−3 dB at 19.97 kHz, −91 dB at 22.05 kHz. SINC_FASTEST: −3 dB at 17.7 kHz. **So only SINC_BEST is a full-band
converter at 44.1k**; MEDIUM and FASTEST give up the top 2–4 kHz. The 154 dB design is not reached in use. At ×16, where the
table is hit at the same few positions, the floor is −147.5 dB, the float coefficients'. At a ratio that visits every
position (44,100→47,999, §11) the error is −149 dB at 1 kHz but −139.6 dB at 20 kHz, rising with frequency: the mark of
an error in *position*, i.e. of the 12-bit fraction and the linear interpolation, not of the float floor.

## 3. r8brain-free-src 7.7 (Aleksey Vaneev, MIT) [r8b-src]

**Version.** Every r8brain figure in this topic is for 7.7. The output is not bit-identical between versions: 7.6 brought new `log` and `exp` approximations, 7.7 a
new filter formula (change log), and a user found 7.6 to differ from 7.5 at noise level. The author's position is that the library "does not guarantee over 218 dB stop-band rejection"
[r8b-tracker]; 218 dB is also the largest attenuation the code accepts. That does not cover the ×16 shortfall described below, −174.8 dB at a setting of 206.91.

**Structure (`CDSPResampler` constructor).** A planner over four building blocks:
- `CDSPBlockConvolver`: an FFT overlap-save convolver (Ooura FFT by default, or PFFFT/PFFFT-double/IPP) that applies
  one sharp LPF and can up- or down-sample by 2 or 3 in the same step.
- `CDSPHBUpsampler`/`CDSPHBDownsampler`: fixed **sparse symmetric half-band FIRs**, tabulated by attenuation and
  "steepness index" (index 0 for the first ×2 after the sharp stage, 1 for the next…); e.g. the "A" family has
  4…14 non-zero one-sided taps for 54.5…230.8 dB; the "B" family 2…8 taps for 56.6…238.6 dB (`CDSPHBUpsampler.h`).
- `CDSPFracInterpolator`: a **bank of fractional-delay windowed-sinc filters**, `FilterFracs = ceil(6.4^(att/50))`
  fractional positions (≈ 800 at 180 dB), each 8…30 taps (`getWinParams`: length `8 + 2i` with i chosen by the
  required attenuation, 55…222 dB), interpolated between bank entries by a **2nd-order spline fitted over 8 points**
  (`calcSpline2p8Coeffs`). If the ratio is rational with a small denominator ("whole stepping",
  `getWholeStepping`), it instead uses exact phases.
- Plans: ratios 2:1, 3:1, 3:2, 2:3, 4:3 → one block convolver; **power-of-2 or 3·2^k upsampling → one sharp ×2 (or
  ×3) block convolver, then ×2 half-band stages**; other upsampling → sharp ×2 block convolver then the fractional
  interpolator (with extra ×2 stages if the ratio is large); downsampling → relaxed ÷2 half-bands ("only guarantee
  stop-band between 0.75 and 1.0 of Nyquist", aliasing allowed into a band the final filter removes), a sharp
  block-convolver LPF, then the interpolator.

**Design (`CDSPFIRFilter::buildLPFilter`, `calcDesignParams`).** A windowed sinc whose window is a **Kaiser window
with β = 125 raised to a power `pwr`**: `w(x) = [I0(125·√(1−x²))/I0(125)]^pwr`, `pwr = b/125 ∈ [0.036, 0.198]`, so
the window behaves like a Kaiser of effective β = b. For large arguments `I0(z) ≈ e^z/√(2πz)`, so the power window
is ≈ `exp(b(√(1−x²) − 1))·(1−x²)^(−pwr/4)`, i.e. close to the "exponential" window used by PipeWire (§ PipeWire in
`code-system-and-voice-resamplers.md`) with a mild edge correction (derivation here). `b`, the half-length `hl` and the
cutoff offset `fo1` come from fitted polynomials in the attenuation A ∈ [49, 218] dB and transition T ∈ [0.5, 45] %
(version 7.7 replaced lookup tables with this closed form, "provably singularity-free"). The transition T is defined
from the **−3 dB point to Nyquist**, and the stopband begins *at* Nyquist; "transition frequency range spans 175 % of
the specified transition band" (README). Defaults: `ReqTransBand = 2` (%), `ReqAtten = 206.91` dB; subclasses
`CDSPResampler16` (136.45 dB), `CDSPResampler16IR` (109.56 dB), `CDSPResampler24` (180.15 dB). README's rule:
`ReqAtten = 6.02·Bits + 40`. Minimum phase: `calcMinPhaseTransform` (cepstral, 16× oversampled FFT), with its DC
group delay reported as a fractional latency.

**Measured.** ×2 (44.1→88.2k), defaults: flat to 4·10^-11 dB to 20 kHz, 0.000 dB at 21 kHz, −3 dB at 21.61 kHz,
**−206.7 dB at 22.05 kHz** and below −236 dB above 24.1 kHz, 14.7 ms span. The design meets its specification
exactly. ×16 (44.1→705.6k), defaults: the composite worst image is **−174.8 dB at ≈ 331 kHz**; with
`CDSPResampler24`'s 180.15 dB it is **−142.6 dB**, and with 136.45 dB −110.2 dB. `scripts/r8b_hb_check.py`
(`r8b_hb_check.out`) locates it: images of 20–21 kHz content around 352.8 kHz (the third ×2 half-band stage,
352.8k→705.6k) are attenuated only −177…−183 dB at the default setting and −145…−150 dB at 180.15 dB, while the
88.2k and 176.4k image regions are below −184 dB. **The third half-band stage is 25–35 dB short of ReqAtten at the
image of the band edge** (computed here).

**Cause, proved by a patch.** `CDSPResampler.h:218–219` builds stage i of the cascade with the flag
`IsThirdFirst || i > 1`, which selects the half-band from the tables meant for chains that begin with ×3
(`getHBFilterThird`). For the 352.8→705.6 kHz stage that table's stopband covers the images of content up to 14.7 kHz,
not up to 22.05 kHz. With the flag reduced to `IsThirdFirst` and nothing else changed, the worst image falls from
−174.8 / −142.6 / −110.2 dB to **−206.7 / −180.0 / −136.3 dB** at the 206.91 / 180.15 / 136.45 dB settings, i.e. to the
specification (`measure_real_x16.out`, rows PATCHED). The cost is nil at 206.91 dB (5 taps per side either way) and one
tap per side at 180.15 dB. It is a deliberate choice of the author's: the change log for 7.4 reads "Added preferential
utilization of `third` HB filters yielding 3% performance improvement in some cases"; upstream master still had it on
2026-12-21. The downsampling planner uses the same pattern (line 361, `IsThirdFirst || i < c - 2`), with the same shortfall at
16:1 and 32:1 (measured, `scripts/r8b_x16.out`). It began with 7.4: 7.3 meets the setting at 16x and 32x. At ×2, ×4 and ×8 the shortfall does not occur (the flag is only set from the third half-band on).

The README's own definition ("the minimal difference between the loudest
input signal component and the produced aliasing artifacts") makes this a specification shortfall, though for
music it concerns only content at 20–22 kHz imaged near 331 kHz. Minimum phase at ×16: 0.13 ms before the peak.

## 4. zita-resampler 1.8 (Fons Adriaensen, GPL-3) [zita-src]

**Structure.** `Resampler`: fixed ratio `b/a` with `b ≤ 1000`, a polyphase filter of `b` phases computed directly
(no coefficient interpolation), `hlen` = half the filter length in samples at the lower rate (8…96; docs say 16…96).
`VResampler`: arbitrary, slowly variable ratio (0.95–16 × the nominal), fixed 256-phase table with linear
interpolation of coefficients. Float only (SSE2 optional).

**Design (`resampler-table.cc`).** `h = fr·sinc(t·fr)·w(t/hl)` with the 3-term window
`w(x) = 0.384 + 0.500·cos(πx) + 0.116·cos(2πx)` and `fr = 1 − 2.6/hlen` (`Resampler::setup`). The author's
documentation: "dimensioned to reach an attenuation of 60 dB at the Nyquist frequency", i.e. **aliasing/imaging is
allowed right at Nyquist by design**, on the argument that conversion is between standard rates where the band edge
lies above 20 kHz [zita-doc].

**Measured at ×16.** hlen 32: −3.86 dB at 20 kHz; hlen 48: −0.24 dB; hlen 96: flat to 5·10^-5 dB, −0.18 dB at
21 kHz, −3 dB at 21.32 kHz. All settings: −61.7 dB at 22.05 kHz, images above 24.1 kHz −110 to −116 dB, above 26 kHz
−112 to −128 dB. A good real-time design for its cost, but not a 24-bit-transparent interpolator.

## 5. Speex resampler (libspeexdsp `resample.c`, BSD) [speex-src]

**Structure.** One polyphase sinc table. If `filt_len·den_rate ≤ filt_len·oversample + 8` it stores every phase
exactly ("direct"); otherwise it stores the sinc at `oversample` points per zero crossing and **cubic-interpolates
between four neighbouring table outputs** (`interpolate_product_*`). Fixed-point (Q15) or float builds; for quality
> 8 the float build accumulates in double.

**Design (`quality_map`).** Quality 0–10 → `{base_length, oversample, downsample_bandwidth, upsample_bandwidth,
window}`; q10 = 256 taps, oversample 32, cutoff 0.975 (up) with a "Kaiser 12" window; q5 (the usual default in
applications) = 80 taps, cutoff 0.940, "Kaiser 10". The Kaiser windows are not computed: they are 36- or 68-point
tables (`kaiser12_table` …) evaluated by cubic interpolation (`compute_func`). The sinc is computed in `float`.
For downsampling the cutoff scales with the ratio and the length grows.

**Measured at ×16.** q10: flat to 1·10^-5 dB, −0.02 dB at 21 kHz, −3 dB at 21.40 kHz, **−65 dB at 22.05 kHz**,
images above 24.1 kHz −127 dB. q8: −2.8 dB at 21 kHz, −102.5 dB at 22.05 kHz, −107 dB images. q5: −0.85 dB at
20 kHz, −46 dB at 22.05 kHz. So high qualities trade aliasing near Nyquist for bandwidth; mid qualities trade the
reverse. PulseAudio's default resampler is `speex-float-1` (§ PulseAudio in the next doc).

## 6. FFmpeg libswresample (LGPL) [ffmpeg-src]

**Structure.** A polyphase table of `1 << phase_shift` phases (default 10 → 1024) with optional **linear
interpolation between adjacent phases** (`linear_interp`, default on) and `exact_rational` (default on: if the
reduced output/input ratio's numerator fits in the phase count, use exactly that many phases). Internal sample
format follows the input (s16p, s32p, fltp, dblp), so precision is the caller's choice.

**Design (`build_filter` in `resample.c`).** `factor = min(out_rate·cutoff/in_rate, 1)`, `filter_length =
ceil(filter_size/factor)`; windows: Kaiser (β default 9), Blackman–Nuttall, or a cubic kernel. Defaults:
`filter_size = 32`, `cutoff = 0.97`, `kaiser_beta = 9`. **When upsampling, `factor` clamps to 1 and the sinc's zero
crossings fall on the input samples: the transition is centred on the input Nyquist and `cutoff` has no effect**
(code: `if (factor > 1.0) factor = 1.0`; measured: exactly −6.02 dB at 22.05 kHz for every `cutoff`).

**Version.** The figures are for FFmpeg 6.1. `linear_interp` and `exact_rational` became defaults with a patch of March 2017 [ffmpeg-lists]; older builds pick the
nearest of 1024 phases, so the interpolated-ratio row of §11 does not hold for them. The ×16 figures should (16 phases divide 1024; inference).

**Measured at ×16.** Default: −0.50 dB at 20 kHz, **−6.0 dB at 22.05 kHz, −25 dB at 24.1 kHz**, −90 dB above 26 kHz.
`filter_size=64:kaiser_beta=12`: −0.014 dB at 20 kHz, −56 dB at 24.1 kHz, −121 dB above 26 kHz. The alias test
(96k→44.1k) shows the same weakness for decimation: a 23 kHz tone aliases to 21.1 kHz at −19.9 dB. FFmpeg's
`resampler=soxr` path (`soxr_resample.c`) maps `precision` (default 20) to a libsoxr recipe `(precision−2)/4` and
`cheby` to `SOXR_ROLLOFF_NONE|SOXR_HI_PREC_CLOCK`; measured identical to libsoxr VHQ at `precision=28`. **For audio
quality, FFmpeg users should select `resampler=soxr`** (or raise filter_size and β substantially).

## 7. rubato 5.1 (Henrik Enquist, MIT/Apache) and CamillaDSP [rubato-src, camilla-src]

**Asynchronous sinc (`asynchro_sinc.rs`, `sinc.rs`).** A windowed sinc of `sinc_len` taps tabulated at
`oversampling_factor` sub-sample positions (`make_sincs`), windows Hann, Blackman, Blackman–Harris (4-term) and their
squares (`windows.rs`; periodic), cutoff by default from `calculate_cutoff(n, window) = 1/(k1/n + k2/n² + k3/n³ + 1)`,
a cubic fit per window "which picks the highest cutoff that keeps aliasing below the window's sidelobe level". For
each output it computes 1–4 dot products at the neighbouring table positions and interpolates the *results*
(Nearest, Linear, Quadratic, Cubic; with ≥ 2–3 channels it combines the sincs first). The ratio may change at any
time (asynchronous). **Synchronous FFT (`synchro.rs`)**: overlap-add with real FFTs of `2·fft_size_in` and
`2·fft_size_out`; the spectrum of each input chunk, multiplied by a windowed-sinc filter's spectrum, is truncated or
zero-padded to the output size and inverse-transformed: exact rational resampling by spectral resizing.

**CamillaDSP profiles (`src/utils/resampling.rs`).** VeryFast: 64 taps, ×1024 table, linear, Hann²; Fast: 128, ×1024,
linear, Blackman²; Balanced: 192, ×512, quadratic, Blackman–Harris²; Accurate: 256, ×256, cubic,
Blackman–Harris². Also `AsyncPoly` (polynomial interpolation without anti-aliasing) and `Synchronous` (rubato's FFT
resampler). CamillaDSP adjusts an async resampler's ratio to track clock drift (rate-matching).

**Measured at ×16 on the real library (`measure_real_x16.out`).** Accurate in f64 (BH², cutoff 0.9471): −0.002 dB at
20 kHz, −9.7 dB at 21 kHz, −3 dB at 20.74 kHz, −156.5 dB at 22.05 kHz, images above 24.1 kHz **−199.6 dB**; the same in
f32: −134.6 dB, the float floor. Balanced: −0.71 dB at 20 kHz, −3 dB at 20.30 kHz, −193 dB; Fast: −1.7 dB at 20 kHz,
−140 dB; VeryFast: −4.4 dB at 20 kHz, −94 dB. The FFT resampler: the same passband as Accurate, images −176 dB,
−150.5 dB at 22.05 kHz. At an irrational ratio the table interpolation costs nothing audible at the Accurate setting
(−231 dB at 1 kHz to −198 dB at 20 kHz) and more below it: Balanced −226 to −170, Fast −183 to −131, VeryFast −169 to
−98 dB (§11). The squared windows buy stopband at the cost of a cutoff near 0.93–0.95: rubato
"Accurate" gives up 20–22 kHz like libsoxr's non-steep recipes.

## 8. resampy 0.4.3 (ISC) [resampy-src]

One table per filter, stored in `resampy/data/*.npz` and built offline (`create_filters.py`): `kaiser_best` =
Kaiser β 12.9846, roll-off 0.917347, 50 zero crossings per side, 2^13 table points per crossing, "attenuation −120";
`kaiser_fast` = β 9.90322, roll-off 0.868212, 24 zeros, 2^9 points, −93 dB (`filters.py`). Linear interpolation
between table points (`interpn.py`). Rebuilt at ×16: kaiser_best −3.45 dB at 20 kHz, −3 dB at 19.95 kHz, −126 dB at
22.05 kHz, −132 dB above 24.1 kHz; kaiser_fast −15 dB at 20 kHz. A research tool (librosa's default once), not an
audio-grade 44.1k interpolator.

## 9. SSRC (Naoki Shibata), current C++17 rewrite [ssrc-src]

Two stages by design (`ALGORITHM.md`): for upsampling, a **polyphase** stage from `lfs` to `fsos = hfs·osm` (with
`osm ≤ 3` the smallest integer making the LCM grid integral), then a **long FFT-convolved Kaiser FIR** at `fsos`
whose passband edge is `lfs/2 − df` (the transition ends at the source Nyquist), then decimation by `osm`; for
downsampling the order is reversed. The long filter can be **minimum-phase** and is applied by **non-uniformly
partitioned convolution** ("exponentially increasing the lengths"; class `PartDFTFilter`, SleefDFT). Profiles
(README): lightning 256 taps / 96 dB / single, fast 1024 / 96 / single, short 4096 / 96, standard 16,384 / 145 dB /
single (default), long 32,768 / 145 / double, high 65,536 / 170 / double, insane 262,144 / 200 dB / double. SSRC is
the closest open-source relative of the "very long single sharp filter" philosophy; its "insane" profile is a
262k-tap FIR (at `fsos`, i.e. ×1–3 of the output rate).

**Measured at ×16 (built here, `measure_real_x16.out`, float64 files in and out):**

| Profile | −3 dB | at 22.05k | Worst image above 24.1k | above 22.05k | Span above −140 dB |
|---|---|---|---|---|---|
| lightning | 3.82k | −114 | −109 | −109 | 0.6 ms |
| fast | 17.44k | −105 | −107 | −103 | 1.5 ms |
| short | 20.90k | −106 | −112 | −103 | 5.8 ms |
| standard (default) | 21.61k | −146 | −137 | −137 | 21 ms |
| long | 21.83k | −153 | −171 | −151 | 42 ms |
| high | 21.92k | −178 | −200 | −175 | 77 ms |
| insane | 22.01k | −219 | **−239** | −205 | 268 ms |
| insane, minimum phase | 22.00k | −151 | −252 | −151 | 0.18 ms before the peak |

The tap count is fixed at the high rate, so the transition in hertz widens with the output rate: lightning and fast are
usable near ×1–2 and lose the treble at ×16. "standard" is limited by single precision. The minimum-phase version of
"insane" keeps the stopband but ripples by 0.005 dB in the passband and rises 0.007 dB at 21 kHz: small, but a million
times the linear-phase ripple (3·10⁻¹⁰ dB), i.e. the price of the phase conversion.

## 10. KFR 7 (Dan Casarin / kfrlib, GPL-2+ or commercial) [kfr-src]

`samplerate_converter` (`src/dsp/sample_rate_conversion.cpp`,
`include/kfr/dsp/sample_rate_conversion.hpp`): an **exact rational polyphase** converter (L/gcd phases, no
coefficient interpolation) with a Kaiser-windowed sinc. Quality q ∈ {draft 4, low 6, normal 8, high 10, perfect 12}
sets `depth = 2^(q+1)` taps per phase (32…8192), sidelobe attenuation `(q − 3)·20` dB (20…180 dB), β from Kaiser's
formula, transition `tw = (A − 8)/(2.285·(depth − 1))` rad at the lower rate, and the cutoff `0.5 − tw/4π` of the lower
rate, i.e. **the stopband starts at Nyquist**. Arithmetic in the template type (float or double).

At ×16 in double (rebuilt in `scripts/kfr_proto.py`, then measured on the built library in `measure_real_x16.out`:
the two agree to 0.4 dB; the table gives the measured values, "low" −3 dB at 21.28k and −72 dB):

| Quality | Taps per phase (total at ×16) | Design | Transition | −3 dB | at 22.05k | Worst image of 0–20 kHz |
|---|---|---|---|---|---|---|
| normal | 512 (8192) | 100 dB | 553 Hz | 21.73k | −101.5 | −118.4 |
| high | 2048 (32,768) | 140 dB | 198 Hz | 21.94k | −136.9 | −165.7 |
| perfect | 8192 (131,072) | 180 dB | 64.5 Hz | 22.01k | −171.6 | −215.3 |

"perfect" shares the steepest place with SSRC "insane" (a 0.19 s filter at ×16, flat to 3·10⁻¹⁰ dB to 20 kHz), but it
is applied directly: 8192 MACs per output sample, ≈ 5.8 G MAC/s per channel at 705.6k, where an FFT would cost
≈ 0.05–0.1 GFLOP/s (`fast-convolution-and-staging.md` §2). Because it stores every phase, a ratio such as
44,100→47,999 needs 47,999 phases; "normal" then measures −120 to −139 dB.

## 11. Ratios that need coefficient interpolation, measured

Everything above is at ×16, where a library uses only a few exact phases. At 44,100→47,999 Hz (coprime, 47,999 phases)
each library must interpolate its table or compute the position to full precision, and that error appears for the first
time. Computed here (`scripts/measure_real.py`, `measure_real_irr.out`): a sine is converted, the best-fitting sine and
a constant ratio error are removed, and the rms of what is left is given relative to the tone.

| Library and setting | 1 kHz | 6 kHz | 15 kHz | 20 kHz | What limits it |
|---|---|---|---|---|---|
| rubato Accurate f64 | −231 | −227 | −209 | −198 | table interpolation (cubic) |
| soxr 32-bit | −213 | −214 | −212 | −213 | design |
| r8brain 206.91 (default) | −208 | −211 | −210 | −207 | design |
| soxr VHQ (28-bit) | −187 | −189 | −188 | −189 | design (256 phases, cubic) |
| r8brain 180.15 | −181 | −184 | −187 | −182 | design |
| rubato Balanced f64 | −226 | −201 | −177 | −170 | table (quadratic) |
| rubato Fast f64 | −183 | −152 | −136 | −131 | table (linear) |
| libsamplerate BEST | −149 | −148 | −142 | −140 | position (12-bit) and linear table |
| swr 256 taps, phase_shift 12, β = 12 | −150 | −147 | −142 | −130 | table (linear) |
| PipeWire q14 | −146 | −145 | −135 | −131 | float and linear table |
| rubato Accurate f32 | −136 | −136 | −135 | −137 | float |
| KFR normal | −136 | −137 | −128 | −120 | design |
| Speex q10 | −137 | −133 | −130 | −127 | float and cubic table |
| soxr HQ (20-bit) | −134 | −134 | −135 | −135 | design and float |
| soxr variable-rate engine | −116 | −115 | −118 | −116 | design |
| libsamplerate MEDIUM | −142 | −135 | −122 | −116 | linear table |
| swr default | −107 | −104 | −96 | −25 | image at 24.1 kHz |
| WebRTC | −90 | −87 | −75 | −68 | 32-phase linear table |

Reading it: a residual that rises 6 dB per octave of signal frequency is a position or table error; a flat one is the
filter design or the word length. Only soxr 28- and 32-bit, r8brain at 180 dB or more and rubato Accurate and Balanced in
f64 stay below −144 dB up to 20 kHz. Two side results. libsoxr's default clock makes a constant ratio error of
0.058 parts per billion here (a pitch error far below any clock's; `SOXR_HI_PREC_CLOCK` removes it, and costs the 32-bit
recipe up to 12 dB at 20 kHz). And soxr VHQ droops by 0.006 dB at 20 kHz on this ratio where its ×16 response is flat to
2·10⁻⁸ dB: see `code-soxr-and-sox-rate.md` §11.

## 12. What each teaches

| Library | Lesson for an upsampling player |
|---|---|
| libsamplerate | The Smith–Gossett table is elegant for arbitrary ratios but its precision is capped by the table (float, 12-bit position, linear interpolation): −140 dB at 20 kHz, just short of 24-bit transparency. |
| r8brain | A sharp low-rate FFT stage plus cheap half-bands is the efficient structure; but every half-band must cover the *image of the whole passband* at its own stage, or the composite falls short. A 3 % speed-up cost 30 dB. |
| zita | A deliberately relaxed design (60 dB at Nyquist) that is cheap; shows how much quality "standard rates only" assumptions remove. |
| Speex | Fixed-cutoff tables with imaging near Nyquist at high qualities; the quality number trades bandwidth against aliasing, not length alone. |
| swresample | A default that centres the transition on Nyquist when upsampling (−6 dB at 22.05 kHz, −25 dB at 24.1 kHz); `cutoff` silently ignored. |
| rubato | Clean Rust implementation of both table-interpolated async sinc and exact FFT synchronous resampling; window-fitted automatic cutoff. |
| KFR | A plain exact-phase Kaiser design can be made very steep (64 Hz transition at 180 dB) just by length; without FFT convolution it is expensive. |
| SSRC | Long FFT FIR, minimum phase, non-uniform partitioned convolution in an open codebase: the nearest open counterpart of a single very long filter, and it measures as designed (−239 dB). Specify a filter in seconds, not in taps at the output rate. |

Cross-library table: `comparison.md`. Libsoxr: `code-soxr-and-sox-rate.md`. System and voice resamplers:
`code-system-and-voice-resamplers.md`.
