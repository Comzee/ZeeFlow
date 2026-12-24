# The precision budget: what 24-bit and 32-bit output need, single against double, 80-bit and quad, denormals

**Summary.** The deepest floor an upsampler must respect is the noise-shaped in-band floor at 16x (a strong shaper at 24 bits) or a
hypothetical 32-bit output in band: both about −205 dBFS re amplitude 1 (−202 re a full-scale sine). Every binary64 stage
measured here sits 50-100 dB below that (FFT convolution −310 dBFS, any direct sum ≤ −256). binary32 fails in the
convolver (−105 to −152 dBFS in FIR sums, −136 in FFT convolution). In a modulator loop the binary32 penalty depends on the
**structure**: 74 dB for the same NTF as second-order sections in error-feedback form, 39 dB as an integrator chain, under 3 dB as an
integrator chain whose first integrator alone is a float-float pair. The convolver needs 37-39 bits of mantissa. 80-bit
and binary128 buy nothing at run time; they belong in filter design.

## Contents
1. The floors
2. The error sources, measured
3. Deriving the mantissa the convolver needs
4. Inside a noise shaper or modulator loop (computed here)
5. Single and double pipelines in practice: who uses what
6. 80-bit, double-double, binary128
7. Denormals
8. Limits

---

## 1. The floors

Two references are in use and they differ by 3.01 dB: this topic's errors are dB re **amplitude 1.0**; dsp-06 and dsp-07 quote in-band
noise re a **full-scale sine** (rms 0.707), which reads 3 dB higher. (An earlier version of this table mixed the two.)

| floor | re amplitude 1 | re full-scale sine | source |
|---|---|---|---|
| 24-bit LSB (2^-23) | −138.5 | | (e) |
| flat TPDF dither + quantisation at 24 bits, full band, rms | −144.5 | −141.5 | (e): variance LSB²/4 |
| same, in 0-20 kHz at 705.6 kHz | −157 | −154 | [dsp06] |
| strongly shaped 24 bits (48 dB of in-band gain), in band at 705.6 kHz | −205 | −202 | [dsp06] |
| hypothetical 32-bit output, flat TPDF full band | −192.7 | −189.7 | (e) |
| same in 20 kHz at 705.6 kHz | −205 | −202 | (e) |
| best delta-sigma DAC chips' own floor | | about −127 to −132 | [dsp06] |
| a double-precision million-tap design (structured tap error) | about −265 dB re passband | | [dsp02] |

A design rule (f): **every arithmetic error term should be at least 20 dB below the deepest floor it can reach**, in
the band where that floor is defined. For 24 bits with a 16x shaper that means about −225 dBFS in band (re amplitude 1).

## 2. The error sources, measured

| stage and arithmetic | error | where measured |
|---|---|---|
| FFT convolution, 2^20 taps x16, binary64 | −309.8 dBFS rms full band (in 20 kHz: a few dB less) | `fft-and-convolution-error.md` §4 |
| same, binary32 | −135.8 dBFS | same |
| binary64 FFTs, filter spectrum stored in binary32 | −158.3 dBFS | same |
| direct sum, 2^20 taps per branch, binary64 naive / pairwise / outside-in | −273.6 / −318.0 / −324.6 dBFS (DC: −256.4) | `summation-and-dot-product-error.md` §4 |
| direct sum, binary32 naive / pairwise | −105.1 / −141.9 dBFS | same |
| taps and data merely stored in binary32 | −152 dBFS (stopband floor of the taps −157 to −167 dB) | same §5, `scripts/coef_quant.out` |
| taps in fixed point with B fraction bits, N taps | stopband rms `2^-B √N/√12` re passband (law confirmed to 0.1 dB, B = 20-40) | `exact-and-extended-arithmetic.md` §4 |
| 7th-order 1-bit modulator loop at DSD256, binary64 (this row and the next three re full-scale sine) | −210 dB in 20 kHz (the modulator's own noise; arithmetic not visible) | §4 below |
| same NTF in binary32: error-feedback SOS / integrator chain / chain with one float-float integrator | −136 / −172 / −208 dB in 20 kHz | §4 below |
| binary64 loop fed with binary32-rounded input | −190 dB in 20 kHz | §4 below |

## 3. Deriving the mantissa the convolver needs

For FFT convolution with p-bit significand (u = 2^-p) and the measured law (e):
```
e_rms(full band) ≈ C · 2^-p · √(log2 K) · rms(y),   C ≈ 1
e_inband = e_rms · √(2 B_audio / f_s)          (white error; 20 kHz at 705.6 kHz → −12.5 dB; see the note)
```
Requiring `e_inband ≤ T`:
```
p ≥ −log2( T / (C √(log2 K) · rms(y) · √(2·20k/f_s)) )
```
With K = 2^22, rms(y) = 0.58 (−4.8 dBFS), f_s = 705.6 kHz:
- T = −225 dBFS (strong-shaper floor − 20 dB): p ≥ 36.7 bits.
- T = −177 dBFS (flat 24-bit in band − 20 dB): p ≥ 28.7 bits; the full-band −144.5 dBFS floor with 20 dB margin
  (T = −164.5 full band, no in-band factor) needs p ≥ 28.8.
- A 32-bit output in band has the same floor (−205) and the same need.
Note: the measured error is not white; it is shaped by the filter, and the part inside the audio band is only 2-8 dB below the total
(`fft-and-convolution-error.md` §4). Taking no in-band credit at all adds 2.1 bits, so **38-39 bits** is the safe reading of the first line.
binary64 (p = 53) leaves 14-16 bits (85-100 dB) of margin; binary32 (p = 24) is 13 bits short of the shaped 24-bit
target and about 5 bits short of even the flat full-band one. A "float-float" pair (two binary32, about 44-48 bits)
would satisfy the convolver (relevant on GPUs: `gpu-and-fpga.md` §2). The same algebra for a direct sum uses
√(N/2)/√3 instead of √log K (`summation-and-dot-product-error.md` §3): at N = 65,536 per branch p ≥ 41 bits for the
naive loop, about 36 for pairwise.

## 4. Inside a noise shaper or modulator loop (computed here)

Errors committed inside a feedback loop are not just added once: they enter at internal nodes whose transfer to the
output is not the NTF. In a high-order loop the internal states are large (poles near z = 1 make the filter's DC gain
large), so a relative error of the state becomes a large absolute error, and its transfer from an internal node to
the output can have a gain at low frequency that the NTF does not suppress (e, standard state-space reasoning; dsp-07
covers loop structures [dsp07]).

Experiment (`scripts/modsplit.py` + `modsplit.c`, `modsplit.out`): a 7th-order 1-bit modulator (NTF = monic
Butterworth highpass, H∞ = 1.5, error-feedback form with 4 second-order sections), DSD256 (11.2896 MHz), 0.25-amplitude
1 kHz sine, 2^23 samples, in-band = power of y − u in 20 Hz-20 kHz from a Kaiser(β = 38) windowed FFT, dB re a
full-scale sine:

| arithmetic | in-band noise | with ±0.15 RPDF dither in the loop |
|---|---|---|
| binary64 loop | −210.2 dB | −210.0 dB |
| binary32 loop (states, coefficients, sums in binary32) | −136.0 dB | −135.8 dB |
| binary64 loop, input rounded to binary32 first | −190.4 dB | −190.4 dB |

In this structure the binary32 loop raises the in-band floor by **74 dB**; even only rounding the *input* to binary32 costs 20 dB (the
input's own rounding error is in band and nothing shapes it).

**The penalty belongs to the structure, not to the modulator** (b, `scripts/splice_theory.py` Part 2, `.out`; added in the examination).
The same NTF realised as a chain of integrators with feed-forward (CIFF, STF = 1), same signal, 2^22 samples:

| arithmetic of the integrator chain | in-band noise |
|---|---|
| binary64 | −210.5 dB |
| binary32 | −171.6 dB |
| binary32, first integrator a float-float pair | −207.8 dB |
| binary32, first two float-float | −210.2 dB |
| binary32, all seven float-float | −211.0 dB |

Why (e): an error made in the first integrator is indistinguishable from an input error, so it is not shaped at all; one made in
the i-th integrator is shaped to order i − 1. Only the first one or two need more than 24 bits. In the SOS error-feedback form every
state carries large, nearly cancelling low-frequency content, so every rounding reaches the band. For integer arithmetic the same
argument says: a wide first accumulator, narrower ones after it.

So **binary64 is the simple and safe choice on a CPU, where it costs nothing** (`modulator-computation.md` §2), but "a modulator needs binary64,
hence no GPU" is not a valid argument, and an earlier version of this document made it. What keeps a single modulator off a GPU
is its serial dependency chain (`modulator-computation.md` §3, `gpu-and-fpga.md` §5). PCM noise shapers were not tested in
binary32.

## 5. Single and double pipelines in practice: who uses what

| product | arithmetic (stated) | class | source |
|---|---|---|---|
| HQPlayer | "HQPlayer uses double precision floating point" (said in the context of GPU FP64 rates) | (c) | Laako, Roon forum 2022-04-13 [laako-roon-2022-04-13] |
| Roon DSP engine (incl. convolution) | "64-bit floating-point processing throughout"; convolution by FFT overlap-add | (c) | Roon help, convolution article [roon-help-conv] |
| PGGB / PGGB-RT (foobar2000 component) | "107 and 64 bit precision" (107 bits suggests double-double); offline PGGB claims 64- to 256-bit floors | (c) | [remastero-pggbrt; dsp09] |
| foobar2000 SoX resampler component | "Extreme 64" mode; "Maximum non double-double processing quality mode is now Ultra 52" (i.e. a double-double mode exists) | (c) | foobar2000 component page, search snippet only [fb2k-soxr] |
| foobar2000 2.x x64 | "all of the audio in 64-bit is processed in 64-bit float" | (d), unverified | Reddit comment [reddit-fb2k-64]; the official changelog, read since, lists the x86-64 build but says nothing about 64-bit float processing [fb2k-changelog] |
| libsoxr | double-precision engine above 20 bits, float below | (b, code read) | [dsp03] |
| libsamplerate | float floor −147.5 dB at BEST | (b) | [dsp03] |
| Chord M Scaler (FPGA) | fixed point, "a bit depth of 56", 528 of 740 DSP cores | (c) | Stereophile 2020 [stereophile-mscaler] |
| Chord Quartet (FPGA) | "Coefficients ... calculated to 64 digits accuracy, then aggressively noise shaped" | (c) | Watts, head-fi 2024 [watts-headfi-quartet] |
| operating-system mixers (CoreAudio, Windows audio engine, PipeWire) | binary32 float internally (general knowledge, not re-verified here) | unverified | — |

Reading (f): the upsamplers in this table are binary64 or wider in software, and wide fixed point on FPGAs; binary32
survives in system mixers and real-time convolvers for room correction, where −136 dBFS is below the analogue chain.
The 128- and 256-bit floors that PGGB names concern quantities 200+ dB below any DAC; such precision is used at design time (§6).

## 6. 80-bit, double-double, binary128

- **Run time.** The output is rounded to binary64 (or to 24 bits) anyway; Dot2, double-double and the x87 accumulator
  all land on the binary64 rounding floor (−330 dBFS) in `summation-and-dot-product-error.md` Table 1. Since the
  binary64 FFT convolver is already 45 dB below the tap design floor, extended precision at run time cannot improve
  the output measurably. Costs: x87 is scalar and slow (no SIMD), double-double addition is ~20 flops (Hida-Li-Bailey's
  accurate addition is 2-3.5x slower than the sloppy one [hida2008]), binary128 is software (tens of ns per operation;
  the reference in `dot_error.c` ran at ≈ 30 ns per multiply-add, measured indirectly).
- **x87 hazard.** 80-bit intermediates rounded to binary64 later produce double rounding at a rate of about 2^-12 per
  operation and make results depend on register allocation [paper-D §10]. Not a quality issue, a reproducibility one.
- **Design time.** Extended precision matters where large cancellations occur: Remez and least-squares solvers for
  200+ dB designs (double fails near 150-185 dB, dsp-02 [dsp02]), window functions near their edges, tap tables meant
  to be accurate below −265 dB. Compute the table in extended precision, round once to binary64, ship the table.

## 7. Denormals

Subnormal operands cost about 100x per operation on this CPU (measured in PAPER Part D [paper-D §10]: Agner Fog gives
~120-150 cycles on Intel big cores). Where they arise in an upsampler (e): (1) decaying recursive states after digital
silence: IIR filters, noise shapers and modulators without dither; (2) the tails of a direct FIR on a decaying
input (products of small taps and small samples); (3) never in an FFT of exact zeros (0 is not subnormal), but yes in an
FFT of a fade to −300 dB. Remedies, in order of preference for a bit-exact project: keep dither running in every loop
(a dithered loop never decays into the subnormal range); flush explicitly with a documented threshold; set FTZ/DAZ only
if the reference does, since it changes libm results too [paper-D §10 implications]. Under binary64 the subnormal
range starts at 2.2e-308 (−6153 dBFS): only pathological decays reach it, whereas binary32's starts at 1.2e-38
(−758 dBFS), which a decaying recursive state reaches quickly: a pole of radius 0.96 at DSD256 loses 0.35 dB per
sample and gets there in about 0.2 ms of undithered silence (e). (A 1-bit modulator does not decay, it limit-cycles;
PCM IIR filters and undithered shapers do.)

## 8. Limits

- One NTF, one rate, one signal for §4, in two structures; CIFB/CRFB and optimised-zero NTFs (resonators) were not measured.
- The players table records what vendors say; none of it was verified.
