# libDSP: Jussi Laako's GPL signal-processing library (1998–2005)

**Summary.** libDSP is a C++ class library of DSP routines that Jussi Laako wrote for his passive-sonar analysis
system HASAS and published under the GNU GPL (v2 or later) from 2000 to 2005; the last public tarball is 5.1.0
(assembled 2005-12-17) [libdsp-5.1.0; wb-libdsp-download; wb-libdsp-news]. Its filters are an overlap-save FFT block filter designed by Kaiser-windowing an ideal frequency response, fixed
FIR and IIR decimation tables, and a recursive half-band cascade. It has **no** dither or noise shaper
and no delta-sigma code.

Contents
1. History and versions
2. The author's purpose: HASAS, a passive-sonar system
3. Contents of 5.1.0, file by file
4. The filter designs, read from the source (with a computed check)
5. What this tells us (and does not)

---

## 1. History and versions

Sources: the archived libDSP pages on the author's site (Wayback Machine captures of 2004) [wb-libdsp-download;
wb-libdsp-news; wb-libdsp-overview; wb-libdsp-licensing], the 5.1.0 tarball and its RPM spec [libdsp-5.1.0], and the
prior-art search [prior-art-web]. SourceForge's file list: project "libdsp", "Status: Inactive", stable and devel folders dated 2001-09-26 to 2005-12-17 [sf-libdsp].

- **Origins.** File headers carry copyright years from 1998 ("DSP operations, Copyright (C) 1998-2005", `DSPOp.cc`);
  the decimation tables say 1999–2002 [libdsp-5.1.0]. The site's earliest page date is "Copyright (c) 1999-2003"
  [wb-projects]. HQPlayer 6's release note counts "28 years of development" in 2026, i.e. from 1998 [sig-changelog
  2026-05-25]: the same start year as libDSP's oldest copyright.
- **Split from HASAS.** News, 2000-12-03: "Started this page. 3.3.0.1 snapshot, better code split from HASAS and
  various cleanups" [wb-libdsp-news]. So libDSP versions 1.x–3.2 existed inside HASAS before the first public
  page (unverified: no earlier release list found).
- **Release list** (verbatim from the download page, captured 2004-07-07) [wb-libdsp-download]:

| Date | Version | News entry (abridged) [wb-libdsp-news] |
| --- | --- | --- |
| 2000-11-26 | 3.3.0 | — |
| 2000-12-03 | 3.3.0.1 | "better code split from HASAS" |
| 2000-12-17 | 3.3.1 | "FFT filter optimizations, cleanups and Pack()" |
| 2000-12-26 | 3.3.3 | "cleanups and clFilter::GetCoeffs()" |
| 2001-01-01 | 3.3.4 | "new FIR decimation filter set" |
| 2001-02-10 | 3.3.5 | "Hankel (modified) transform" |
| 2001-03-10 | 3.3.6 | "Performance and precision improvements" |
| 2001-04-01 | 3.3.7 | new documentation, QNX port |
| 2001-04-16 | 3.3.8 | documentation; project moved to SourceForge ("constantly exceeding my current web space") |
| 2001-06-24 | 4.0.0 | "new decimation filter classes, new recursive decimation class and new rebuffering classes" |
| 2001-07-24 | 4.1.0 | "DSP vector and rebuffer C++ templates" |
| 2001-07-26 | 4.1.1 | Makefile |
| 2001-09-27 | 4.1.2 | complex exp/log/pow/root fixes |
| 2001-10-20 | 4.2.0 | optimisations, E3DNow! (Athlon) |
| 2001-12-29 | 4.3.0 | "FFT filter improvements (automatic size and adjustable overlap), Dolph-Chebyshev window", Intel C++ |
| 2002-02-16 | 4.4.0 / 4.4.1 | C wrapper; clFilter2 fine tuning (4.4.1 dated 2002-04-14 in the news, 02-16 on the download page) |
| 2002-05-25 | 4.4.2 | GCC 3.1, Intel C++ 6; "function to get filter delay" |
| 2002-08-11 | 4.5.0 | "New baseclass for multirate filters and new interpolator classes. Filters for multirate filters can be selected from FFT/FIR/IIR. Support for IIR filters" |
| 2002-10-05 | 4.5.1 | "optimized multiply-add" |
| 2003-06-16 | 4.6.0 (stable) | "added resampling by non-integer factor with and without averaging. Tested on Solaris/SPARC" |
| 2003-09-07 | 4.9.0 (devel) | Intel IPP support; FFTW 3 API |
| 2003-09-21 | — | RPM packages |
| 2003-10-26 | 4.9.1 | removed clDecimator, old clFilter, clReBuffer2; renamed clFilter2 → clFilter, clReBuffer3 → clReBufferT; added clFlipBand ("flipping odd frequency bands for use with undersampling/quadrature modulation/decimation") |
| 2004-02-29 | 4.9.2 | SSE2, x86-64 assembler |
| 2004-11-07 | 5.0.0 (stable) | SourceForge stable-src folder date [sf-libdsp] |
| 2005-02-23 | 5.0.1 (stable) | SourceForge; RPM spec "Updated to a new version" [sf-libdsp; libdsp-5.1.0] |
| 2005-05-13 | 5.0.2 (stable, last stable) | SourceForge; RPM spec [sf-libdsp; libdsp-5.1.0] |
| 2005-12-17 | 5.1.0 (devel, last release) | SourceForge devel-src folder; tarball file times [sf-libdsp; libdsp-5.1.0] |

- **Licence.** "libDSP is distributed under GNU General Public License (Finnish translation)" with a PayPal donation
  link (2002) [wb-libdsp-licensing]; every source file: GPL "version 2 of the License, or (at your option) any later
  version" [libdsp-5.1.0]. The RPM spec says "Distribution: research software" [libdsp-5.1.0]. Listed in the FSF
  directory [prior-art-web].
- **Credits** (CREDITS file): Takuya Ooura "for transform code (DFT, DCT, DST)" and Dave Hale (Colorado School of
  Mines) "for Hankel and PFA FFT code" [libdsp-5.1.0].
- After 2005 no release was found. The author's site later hosts Debian/Ubuntu/Fedora build directories for
  HQPlayer dependencies (`libgmpris`, `gupnp`, patched kernels "-jl"), 2015–2025 [wb-cdx].

## 2. The author's purpose: HASAS

The 2003–2004 site was titled "HydroAcoustic Signal Analysis System / libDSP" [wb-projects]. HASAS: "modular system
for passive sonar signal analysis. It can be used from intelligence collection to biological research … So it's kind
of ISR (Intelligence, Surveillance, Reconnaissance) system" with beam forming, "LOFAR, DEMON" spectral analysis,
direction finding, transient analysis and "Variable interpolation and decimation", running distributed over POSIX
systems with SIMD (3DNow!, SSE2, AltiVec) [wb-hasas-overview; wb-hasas-software]. Personal background on the same
page: "I (Jussi Laako) have been programming as hobby since 1984, and made first commercial program at 1994. I have
over five years of experience on passive sonar systems and teaching antisubmarine warfare at Finnish coastal artillery
and navy. I'm currently working at small software company as a system engineer" [wb-hasas-overview]. Signalyst's own
"About" still lists "professional low-frequency signal (mainly audio) measurement, recording and playback systems …
GIS integration" [sig-about].

## 3. Contents of 5.1.0, file by file

Line counts from the tarball (35,445 lines total) [libdsp-5.1.0].

| File(s) | Class / content | Lines |
| --- | --- | --- |
| `DSPOp.cc`, `dsp/DSPOp.hh` | `clDSPOp`: ~110 vector operations (arithmetic, complex math, statistics, conversion 8–32-bit, convolution, correlation, `Decimate`, `Interpolate` (zero-stuffing), `Resample`, FIR/IIR filter, FFT/DCT wrappers, `ReBuffer`), and the windows | 8,159 + 2,158 |
| `cdspop.cc`, `dsp/dspop.h` | C wrapper | 3,172 |
| `X86.c`, `X86-64.c` | SSE/SSE2/3DNow! assembler kernels | 3,200 + 590 |
| `TransformS.cc` | `clTransformS`: Takuya Ooura's split-radix FFT/DCT/DST (`makewt`, `cftfsub`, `bitrv2` …) | 5,915 |
| `Transform4.cc`, `Transform8.cc` | `clTransform4/8`: radix-4 / radix-8 FFTs (Ooura's fft4g/fft8g lineage) | 2,407 + 3,001 |
| `Filter.cc` | `clFilter`: FFT-based FIR filter with Kaiser / Kaiser-Bessel / Dolph-Chebyshev smoothing, LP/HP/BP/BS design | 827 |
| `FFTMultiRate.cc`, `FFTInterpolator.cc`, `FFTDecimator.cc` | multirate on `clFilter` | 134 + … |
| `FIRMultiRate.cc`, `FIRInterpolator.cc`, `FIRDecimator.cc` | multirate on the fixed `Dec*Filter3.h` tables | 187 + … |
| `IIRMultiRate.cc`, `IIRInterpolator.cc`, `IIRDecimator.cc`, `IIRCascade.cc` | multirate on `Dec*IIR*.h` biquad cascades | 112 + 127 + … |
| `RecInterpolator.cc`, `RecDecimator.cc` | "Recursive interpolation filter … interpolated and filtered in recursive manner in rounds of factor 2" (powers of two only) | 300 + 300 |
| `ReBuffer.cc`, `dsp/ReBufferT.hh`, `dsp/RingBuffer.hh`, `dsp/DSPVector.hh` | buffering, ring buffer, vector template | |
| `FlipBand.cc` | `clFlipBand` (odd-band flipping for undersampling) | 127 |
| `Hankel.cc` | `clHankel` (Hankel and Abel transforms, Dave Hale's code) | 439 |
| `Dec{2,3,4,8}[hp]Filter[2,3].h` | FIR decimation tables. `Dec2Filter.h`: "designed by mkfilter/mkshape/gencode A.J. Fisher … 129" taps; `Dec2Filter3.h`: "Low pass FIR filter derived using FFT method with Kaiser window (247 terms). Generated by SYSTOLIX Filter Synthesis … 10/12/00 … F1 = 0.225, F2 = 0.25, Passband Ripple = 0.1dB, Stopband Ripple = 96dB"; `Dec8Filter3.h`: 983 terms, F1 0.05625, F2 0.0625, 96 dB | |
| `Dec{2,3}[hp]IIR[2,3].h` | IIR decimation tables: `Dec2IIR.h` "f1: 0.225, f2: 0.25, r: 0.5, a: 72, t: chebyshev" (9 biquads); `Dec2IIR3.h` "f1: 0.24375, f2: 0.25, r: 0.1, a: 96, t: elliptic" (8 biquads) | |
| `work/` | examples and Octave scripts (`window.octave`, `wintest.cc`) | |

**Windows in `clDSPOp`** (5.1.0): Bartlett, Blackman, ExactBlackman, BlackmanHarris, CosTapered (and CosTaperedA:
a 10 % raised-cosine taper on each end, flat in between: a Tukey window with α = 0.2), DolphChebyshev, Exp,
FlatTop, GenericCos, Hamming, Hanning, Kaiser, KaiserBessel, Tukey [libdsp-5.1.0]. `WinFlatTop` is the National
Instruments flat-top 0.2810639 − 0.5208972 cos z + 0.1980399 cos 2z (Heinzel et al. 2002 §D.2.1) [prior-art-web].

What is **not** in libDSP 5.1.0 (checked by file and symbol list): no dither or noise shaping and no
delta-sigma modulator. The FIR tables were generated by external tools: A. J. Fisher's mkfilter and SYSTOLIX.

## 4. The filter designs, read from the source

### 4.1 `clFilter`: FFT-domain design and overlap-save filtering
- Design (`Filter.cc`, `InitializeLP`): given normalised pass edge p, stop edge s (Nyquist = 1) and attenuation A dB,
  the corner is the **midpoint** `(p + s)/2`; FFT size `N = 2^round(log2((A − 8)/(2.285 (s − p))))` (Kaiser's length
  formula `N = (A − 8)/(2.285 Δω)` with Δω taken in Nyquist units, not radians, so N is π times longer than Kaiser's
  formula asks: a generous margin); Kaiser β = 0.1102 (A − 8.7) for A > 50 (Kaiser's formula, quoted in the header's
  doc comment) [libdsp-5.1.0].
- The response is set as an ideal brick wall on the FFT grid (`DesignLP`: H[k] = 1 below the corner bin), then
  "Create complex impulse response from specified frequency response. This is done by doing FFT⁻¹(X), then multiplying
  it with desired window function and doing FFT(x)" [libdsp-5.1.0, `Filter.hh`]: frequency-sampling design smoothed
  by a Kaiser window.
- Filtering (`Put`): blocks of N with an overlap fraction (`lOldSize = N·overlap`), FFT, multiply, IFFT, keep the
  middle `N − lOldSize` samples starting at `lOldSize/2`: an overlap-save ("overlap-discard") block convolution with a
  zero-phase circular kernel [libdsp-5.1.0].
- `clFFTMultiRate` defaults: factor L, corner 1/L, Δω = 0.1 × corner, A = **144.49 dB** (= 20·log₁₀ 2²⁴, a 24-bit
  target), overlap 0.75; interpolation = zero-stuffing (`clDSPOp::Interpolate`) then this filter [libdsp-5.1.0].

### 4.2 Computed check (e)
`scripts/libdsp_fft_filter.py` rebuilds that default design in numpy (our code, following the GPL source) and measures
it on a 16× zero-padded grid; output in `scripts/libdsp_fft_filter.out` (computed here):

| L | FFT size N | β | −3 dB at 44.1k in | at 22.05 kHz | worst stopband (from 23.15 kHz) | kernel taps the 75 % overlap-save wraps |
| --- | --- | --- | --- | --- | --- | --- |
| 2 | 1,024 | 14.96 | 21,953 Hz | −9.4 dB | −148.7 dB | energy −87.5 dB, largest −96.9 dB re peak |
| 4 | 2,048 | 14.96 | 21,953 Hz | −9.4 dB | −148.8 dB | −87.4 / −96.8 dB |
| 8 | 4,096 | 14.96 | 21,953 Hz | −9.4 dB | −148.8 dB | −87.3 / −96.1 dB |
| 16 | 8,192 | 14.96 | 21,953 Hz | −9.4 dB | −148.8 dB | −87.3 / −96.1 dB |

Reading (e): the frequency design meets its 144.49 dB target with ~4 dB to spare and is Nyquist-centred (−3 dB at
0.9956 fs/2). But the circular kernel fills the whole FFT block
while overlap-save with 75 % overlap only protects ±0.375 N; the taps beyond wrap around (time aliasing) at about
−87 dB energy. So as shipped, the default `clFFTInterpolator` would be limited to roughly 90 dB of image/aliasing
rejection by its block structure, not by its design. This is our reading of the code, checked numerically on the
kernel; we did not compile libDSP and run it end to end (not needed for the claim, which follows from the block
arithmetic). HQPlayer's FFT filter measures 43 dB at Nyquist and is a different, short
design ("FFT (256)") [sautium-atlas]; nothing here says that HQPlayer works this way.

### 4.3 Recursive interpolator
`clRecInterpolator` doubles the rate repeatedly ("rounds of factor 2", powers of two only) with half-band stages
(`InitHalves`) [libdsp-5.1.0].

## 5. What this tells us (and does not)

- **Established (from the source):** the basic toolkit (vector ops, Ooura FFT, FFT block filter, multirate wrappers, window
  functions) was public, under the GPL and from HQPlayer's author, before HQPlayer existed (HQPlayer 1.1.0:
  2009 [sig-changelog]).
- **Established:** the midpoint corner is the design rule in libDSP's `InitializeLP` (`corner = (pass + stop)/2`).
- **Not in libDSP:** dither, noise shaping and delta-sigma modulators.
