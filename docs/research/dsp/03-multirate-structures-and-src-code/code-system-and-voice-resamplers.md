# System, voice and historical resamplers: PulseAudio, PipeWire, ALSA, Opus/SILK, WebRTC, Android, CoreAudio, BruteFIR, libDSP

**Summary.** The resamplers that run behind an OS mixer or a voice codec are short, float, and designed for "no
audible harm at low cost", not 24-bit transparency. Read at source: PulseAudio defaults to `speex-float-1` and its
`soxr-*` methods all run libsoxr's *variable-rate* float engine regardless of the quality named (measured: identical
responses, −3 dB at 20.6 kHz, −122 dB images); PipeWire's own resampler defaults to 48→56 taps with an exponential
window (−3 dB at 20.0 kHz, −22 dB at 22.05 kHz); ALSA uses Speex quality 3 when alsa-plugins is installed, else linear interpolation; Opus/SILK uses
allpass-polyphase IIR half-bands plus a 12-phase FIR; WebRTC a 32-tap Blackman sinc; Android's default
(DYN_MED) is a 32-tap Kaiser sinc designed for 84 dB, measured −12.7 dB at 20 kHz when upsampling. PulseAudio's
default, now measured, is −8 dB at 20 kHz with images at −44 dB: the largest of the defaults measured here. BruteFIR is a uniformly-partitioned convolution engine (no SRC). Jussi Laako's GPL
**libDSP 5.0.2** (2002-2005), recovered here from the author's own mirror, is an earlier public DSP library by HQPlayer's
author; its FFT filters are designed by frequency sampling plus a smoothing
window. Its
default FFT resampler path is limited to ≈ −97 dB by circular wrap-around (window spans the whole FFT block, only
±3N/8 is protected), found by re-implementing it and confirmed on the library itself.

## Contents
1. PulseAudio
2. PipeWire (spa audioconvert, `resample-native.c`)
3. ALSA (`pcm_rate_linear.c`, alsa-plugins `rate`, `rate-lav`)
4. Opus / SILK
5. WebRTC (`common_audio/resampler`)
6. Android AudioFlinger (`AudioResamplerDyn`)
7. Apple CoreAudio (AudioConverter)
8. BruteFIR
9. libDSP (Jussi Laako): an earlier public DSP library by HQPlayer's author
10. Numbers

---

## 1. PulseAudio [pulse-src]

`pulsecore/resampler.c` dispatches to: `trivial`, `ffmpeg`, `src-sinc-best/medium/fastest`, `src-zero-order-hold`,
`src-linear` (libsamplerate), `speex-float-0…10`, `speex-fixed-0…10`, `soxr-mq/hq/vhq`, `peaks`, `copy`. The core
default is `PA_RESAMPLER_SPEEX_FLOAT_BASE + 1` (`core.c` line 198): **speex-float-1**, i.e. 16 taps, cutoff 0.88 of Nyquist when upsampling (0.85 down), "Kaiser 6" window,
4× oversampled table (Speex `quality_map`, `code-libraries.md` §5): a voice-grade filter for music (Speex's own
comments put Q2, twice as long, at "~60 dB stop"). Measured at ×16 (`measure_real_x16.out`): **−8.1 dB at 20 kHz**,
−3 dB at 18.2 kHz, −19.5 dB at 22.05 kHz, worst image of 0–20 kHz **−44 dB**.

**The soxr methods are not what their names say.** `resampler/soxr.c` builds the spec with
`soxr_quality_spec(SOXR_VHQ | SOXR_LINEAR_PHASE, SOXR_VR)` (or MQ/HQ), creates the resampler at a ratio of 100:1 and
then sets the real ratio with `soxr_set_io_ratio`. The `SOXR_VR` flag makes libsoxr select its **variable-rate
engine `vr32`** (`soxr.c` engine selection), which ignores the quality recipe. Measured here
(`scripts/measure_soxr_vr.py`, `measure_soxr_vr.out`): with `SOXR_VR`, MQ and VHQ give **identical** responses:
−0.05 dB at 20 kHz, −11.8 dB at 21 kHz, −3 dB at 20.58 kHz, −122 dB at 22.05 kHz and ≈ −119 to −122 dB images, float;
against VHQ's 180 dB on the constant-rate engine. PulseAudio needs `SOXR_VR` because it adjusts the ratio at run
time for clock drift; the cost is that `soxr-vhq` in PulseAudio is a ~120 dB, 20.6 kHz converter (computed here;
the design choice is the PulseAudio developers', no design note found). The methods' own documentation (patch by A. Semashev, reviewed on pulseaudio-discuss, 2015-01, now in
`pulse-daemon.conf(5)`) says the opposite of what runs: "The mq variant has the best performance of the three. The hq
… is considered the best choice for audio of up to 16 bits per sample. The vhq variant has more precision than hq and
is more suitable for larger samples", with "up to around 20 ms" delay [pa-soxr-doc]. python-soxr's documentation states
the libsoxr behaviour independently: "Enable variable-rate resampling. In this mode, quality is ignored (the VR engine
has its own …)" [python-soxr-doc]. So the documented quality ladder of PulseAudio's soxr methods does not exist in
the running code (finding confirmed by measurement and by two independent texts).

## 2. PipeWire [pipewire-src]

`spa/plugins/audioconvert/resample-native.c`: a polyphase windowed sinc with three window families and 15 quality
levels each (tables `exp_qualities`, `blackman_qualities`, `kaiser_qualities`: taps 8…1024, `cutoff_up`
0.667…0.993). Default: `RESAMPLE_DEFAULT_QUALITY 4`, `RESAMPLE_WINDOW_DEFAULT = RESAMPLE_WINDOW_EXP`, i.e.
**48 taps, cutoff 0.923, the exponential window** `w(x) = (e^{A√(1−x²)} − 1)/(e^A − 1)`, A = 16.97789, citing
doi:10.1109/RME.2008.4595727 (Avci & Nacaroglu's exponential window). Build rules (`impl_native_init`): taps =
`roundup8(ceil(taps/scale))` (48 → 56 when upsampling), then when upsampling with the default cutoff the spare taps
raise the cutoff to `min(n/(n+K), 0.99)` (K = 3 Kaiser, 4 otherwise; 0.9333 here). Phases: `min(1024, out_rate/gcd)`,
multiplied up to at least 256, with linear interpolation between phases for non-exact ratios. Coefficients and
data are float. Kaiser qualities compute β from the classic Kaiser formula and the length from
`(A − 8)/(2.285·2π·tr_bw)`.

At ×16, rebuilt from these formulas (`compute_protos.out`) and then measured on the real code (`measure_real_x16.out`;
the rows both have agree to 0.1 dB): **default: −2.99 dB at 20 kHz, −3 dB at 20.0 kHz,
−22 dB at 22.05 kHz, −81 dB at 24.1 kHz**, −158 dB above 26 kHz; quality 12 (exp, 256→264 taps): flat to 21 kHz,
−3 dB at 21.6 kHz, −23 dB at 22.05 kHz, −159 dB beyond 24.1 kHz; quality 14 Kaiser (1024 taps): −3 dB at 21.87 kHz,
−58 dB at 22.05 kHz, −157 dB beyond 24.1 kHz, 21 ms long; measured only: quality 10 (exp) −0.5 dB at 21 kHz,
−157 dB; quality 14 (exp) flat to 21 kHz, −121 dB at 22.05 kHz, −157 dB. The −157 dB is the float floor. At a ratio that
needs interpolation between phases (44,100→47,999) the default's error is −146 dB at 1 kHz and quality 14's rises to
−131 dB at 20 kHz (`code-libraries.md` §11). All PipeWire settings but the top exponential ones **allow imaging just above
22.05 kHz by design** (cutoff placed so the transition straddles Nyquist). PipeWire's own documentation (`pipewire-props(7)`) says "The default resampler quality for
the exp window results in a cutoff of 0.87 and a filter size of about 48 taps. It has a Stopband attenuation of about
150 dB", and "150dB is below the precision of floating point values" [pipewire-props]. Read against the source: 0.87 is
the *downsampling* cutoff (`cutoff_down`; upsampling uses 0.923, raised to 0.933), and "150 dB" is the far stopband
(rebuilt: −158 dB above 26 kHz) — the images just above Nyquist are at −22 dB (22.05 kHz) and −81 dB (24.1 kHz). Infinitewave lists PipeWire quality 1, 4,
10 and 14 (§ `comparison.md`).

## 3. ALSA [alsa-lib-src, alsa-plugins-src]

alsa-lib's built-in converter `pcm_rate_linear.c` is **linear interpolation** in 16-bit fixed point
(`LINEAR_DIV_SHIFT 19`); for downsampling (`linear_shrink`) it averages, with no proper anti-alias filter. The
`alsa-plugins` package adds `rate/rate_samplerate.c` (libsamplerate: `samplerate`, `samplerate_best`,
`samplerate_medium`, `samplerate_order`, `samplerate_linear`), `rate-lav/rate_lavrate.c` (FFmpeg swresample) and the
Speex rate plugin (`pph/rate_speexrate.c`: `speexrate` = Speex quality 3, `speexrate_medium` = 5, `speexrate_best`
= 10, per `doc/speexrate.txt`). Which one runs is `defaults.pcm.rate_converter` if set; otherwise alsa-lib tries
its built-in list `default_rate_plugins[] = {"speexrate", "linear"}` (`pcm_rate.c` line 1410): **Speex quality 3 if
the plugin is installed, else linear interpolation**. Measured Speex q3 at ×16: −4.4 dB at 20 kHz, −42 dB at
22.05 kHz, −77 dB images (`measure_x16.out`). The practical rule for a bit-perfect player: open `hw:` and never let
ALSA convert.

## 4. Opus / SILK [opus-src]

Opus itself codes at 48 kHz (CELT); the SILK layer's internal resampler (`silk/resampler*.c`) converts among
8/12/16/24/48 kHz with: **allpass-based 2× up/down-sampling** (`resampler_private_up2_HQ.c`, `resampler_down2.c`:
polyphase IIR half-bands, the Valenzuela–Constantinides structure of `multirate-theory.md` §6, in Q15/Q16 fixed point),
an AR2 pre-filter plus FIR for downsampling (`resampler_private_down_FIR.c`, FIR orders 18/24/36), and a 12-phase,
8-tap FIR (`silk_resampler_frac_FIR_12`) for the fractional step after 2× upsampling (`resampler.c` method matrix:
"U", "UF", "AF", "D"). This is a voice-band design. Measured on the real code with 16-bit tones
(`measure_real_silk_libdsp.out`): upsampling images are −95 to −101 dB for content in the lower half of the band, −57 dB
at 0.8 of Nyquist, −27 at 0.9 and −13 at 0.95; 48→16 kHz aliases content just above the new Nyquist (8.8 kHz) at −37 dB
and 10.4 kHz at −48 dB. Good where speech lives, open at the band edge, and notable here only as a production example of
polyphase IIR half-bands. The `opus-tools` encoder resamples non-48k input with the Speex resampler
(quality set in the tool; not read here).

## 5. WebRTC [webrtc-src]

`common_audio/resampler/sinc_resampler.cc` (from Chromium): **32 taps** (`kKernelSize`), **32 sub-sample offsets**
(`kKernelOffsetCount`) with linear interpolation between the two nearest kernels, Blackman window α = 0.16, cutoff
`0.9·min(1, 1/io_ratio)` ("`sinc_scale_factor *= 0.9`"), float. `PushSincResampler` wraps it for fixed blocks; the
older `resampler.cc` has fixed-ratio IIR/FIR paths. Measured at ×16 (the rebuild agreed to 0.2 dB): −6.9 dB at 20 kHz, −3 dB at 19.1 kHz, −28 dB at
22.05 kHz, −75 dB images. A real-time voice and browser-audio design.

## 6. Android AudioFlinger [aosp-src, android-src-doc]

The public page lists "linear, cubic, sinc with original coefficients, sinc with revised coefficients" and points to
the code [android-src-doc]. In code (`media/libaudioprocessing`): `AudioResampler::create` maps `DEFAULT_QUALITY` to
**`DYN_MED_QUALITY`**, throttled down to `DYN_LOW_QUALITY` under CPU load, unless the property
`af.resampler.quality` forces another (`AudioResampler.cpp`). `AudioResamplerDyn::setSampleRate` designs a Kaiser
windowed sinc on the fly (`AudioResamplerFirGen.h`, `firKaiserGen`): DYN_MED = 84 dB stopband, half-length 16 taps
when upsampling (32 taps total; 24/32 when downsampling by 2×/4×), `tbwCheat` 1.01–1.03 ("how much we cheat into
aliasing": the stopband edge sits 1–3 % beyond Nyquist), 16-bit or float coefficients; DYN_HIGH = 98 dB, half-length
32–48, 32-bit coefficients; up to 256 phases, otherwise 127 phases with coefficient interpolation.

Measured at ×16 on the filters that AOSP's own generator code produces (built here; the mixing loop itself was not
run, `measure_real_x16.out`): **DYN_MED (the
default) −12.7 dB at 20 kHz**, −3 dB at 18.4 kHz, −47 dB at 22.05 kHz, images −87 dB; DYN_LOW −3 dB at 14.9 kHz, −80 dB;
DYN_HIGH −7.2 dB at 20 kHz, −3 dB at 19.5 kHz, −98 dB at 22.05 kHz, −104.5 dB. So the stopband is as designed and the price
is treble: 32 taps cannot do both.

## 7. Apple CoreAudio (AudioConverter)

Only the API is public: `kAudioConverterSampleRateConverterQuality` (Min … Max), `kAudioConverterSampleRateConverterComplexity`
with the values `Linear`, `Normal`, `Mastering` (FourCC `'bats'`) and `MinimumPhase` (`'minp'`) [fp-audioconverter];
a Core Audio engineer stated on the coreaudio-api list (2010) that `Mastering` exists from Leopard on (secondary,
via a search snippet; the list archive returned HTTP 502). Apple's documentation describes Mastering only as "a mastering-quality sample rate conversion
algorithm. This provides the highest quality and is, computationally, the most expensive option" [apple-src-doc], and
Apple's "Apple Digital Masters" brief says its encoding path starts with "state-of-the-art mastering-quality Sample
Rate Conversion (SRC)" to a 32-bit float CAF, invoked as `--src-complexity bats -r 127` [apple-adm] (class (c)). No
design documentation exists; the only evidence of its response is infinitewave's measurements ("Apple CoreAudio (Tiger)", "(Leopard)", "Afconvert (Normal)",
"Afconvert (Bats)") [infinitewave].

## 8. BruteFIR (Anders Torger, ISC) [brutefir-doc]

A convolution engine, not a resampler: "uses uniform partitioned convolution algorithm … so you can choose a
tradeoff between I/O-delay and CPU usage"; `filter_length: 4096,16` partitions a 65,536-tap filter into 16 parts and
"the I/O-delay becomes twice of the partition length"; "more than about 16 partitions are generally not
recommended"; FFTW with wisdom; 32- or 64-bit float internally (with single precision "it is not possible to apply
dither to 24 bit output"). Typical filters 2048–262,144 taps. For an upsampler it is the model of the *filtering*
half: feed it zero-stuffed 705.6k data and a million-tap filter and it does what a single-stage upsampler does,
at UPOLS cost (see `fast-convolution-and-staging.md`).

## 9. libDSP 5.0.2 (Jussi Laako, GPL-2, 2001-2005) [libdsp-src]

**History, from the releases themselves** (SourceForge;
releases 4.1.2 of 2001-09 to 5.1.0 of 2005-12-17 compared): the frequency-sampled FFT filter `clFilter` is there from the oldest
release; the whole resampler family (`clFFT…`, `clFIR…`, `clIIR…`, `clRecInterpolator` and the multirate classes) arrives at once in
**4.5.0, 2002-08-11**; and 5.1.0, the last public release, changes only headers, SSE detection and denormal handling: its filter and
FFT resampler code is identical to 5.0.2's, so everything below holds for it too. The tarball on the author's mirror (listed in the GNU
Free Software Directory [gnu-libdsp]) `libdsp-src.tar.gz`, holds **libDSP 5.0.2**
(files dated 2002-2005) with `Inlines-1.4.0` and `DynThreads-1.0.2`. Read in part:

- **Class names.** `clFFTInterpolator`, `clFFTDecimator`, `clFFTMultiRate`, `clFIRInterpolator`, `clFIRDecimator`,
  `clFIRMultiRate`, `clIIRInterpolator`, `clIIRDecimator`, `clIIRMultiRate`, `clRecInterpolator`, `clRecDecimator`,
  `clFilter`, `clIIRCascade`, `clDSPOp`, `clTransform4/8/S`, `clHankel`.
- **Windows in `clDSPOp`**: `WinBartlett, WinBlackman, WinBlackmanHarris, WinCosTapered(A), WinDolphChebyshev,
  WinExactBlackman, WinExp, WinFlatTop, WinGenericCos, WinHamming, WinHanning, WinKaiser, WinKaiserBessel, WinTukey`.
- **FFT filter design (`clFilter`)**: by **frequency sampling**: `DesignLP` sets the first `floor(N/2·corner)` bins
  of an `N/2+1`-point spectrum to 1 and the rest to 0, then `ReadyFilter` inverse-FFTs it, multiplies by a
  *smoothing window* the length of the FFT (Kaiser with β from the ripple ratio, Kaiser–Bessel, or by default
  **Dolph–Chebyshev at 2^-32**, i.e. −192.7 dB sidelobes), and forward-FFTs it back. Processing is overlap-save with
  75 % overlap by default (`DSP_FILT_DEF_OVERLAP 0.75`). `InitializeLP(pass, stop, ripple, overlap)` picks the FFT size
  as the power of two nearest `(A − 8)/(2.285·Δω)` (Kaiser's estimate with Δω normalised to Nyquist, not to 2π:
  a factor-π shorter estimate than Kaiser's; inference from the code).
- **`clFFTMultiRate` defaults**: ripple ratio **144.49 dB**, overlap 0.75, transition `±5 %` around the corner
  (`FFTMULTIRATE_DELTAOMEGA 0.1`); `clFFTInterpolator::Put` zero-stuffs (`clDSPOp::Interpolate`) and runs the FFT
  filter at the high rate: **single stage, zero-stuffed, FFT-filtered**.
- **`clRecInterpolator`**: "interpolated and filtered in recursive manner in rounds of factor 2", each round an FFT,
  FIR or IIR ×2 interpolator; `InitHalves` selects per round the low or high half-band, so the cascade can zoom on any
  band ("BandCenter"): a sonar heritage, and in effect a 2×2×2×2 cascade.
- **Fixed decimators**: `Dec2Filter*.h` … `Dec8hpFilter3.h` (Kaiser-windowed FIRs "derived using FFT method", e.g.
  247 terms) and `Dec2IIR*.h`… (elliptic, e.g. "f1: 0.24375, f2: 0.25, r: 0.1, a: 96, t: elliptic").
- FFT: Ooura's package (CREDITS), plus Dave Hale's PFA FFT and Hankel code; optional Intel IPP.
- **A precision limit found here (computed, `scripts/libdsp_sim.py`, `libdsp_sim.out`).** The smoothing window spans
  the *whole* FFT block (the filter is a zero-phase circular response of length N), but `Put` keeps only the middle
  quarter of each block (`lOldSize = 0.75·N`, output from `lOldSize/2`), which is free of circular wrap only for taps
  within ±3N/8 of the centre. Re-implementing `InitializeLP`/`DesignLP`/`ReadyFilter`/`Put` in numpy and comparing
  with exact linear convolution by the same filter, on white noise:

  | Path | FFT N | Filter as designed: stopband from 1.05·corner | Block-processing error |
  |---|---|---|---|
  | `clFFTMultiRate` default (`InitializeLP`, Kaiser β 14.96), ×2 | 1024 | −147.9 dB | **−96.6 dB** |
  | same, ×16 | 8192 | −148.7 dB | **−97.0 dB** |
  | explicit size (`Initialize`, default Dolph–Chebyshev 2^-32), ×2 | 1024 | −207.1 dB | −119.7 dB |
  | same, ×16 | 8192 | −204.0 dB | −119.2 dB |

  So the 2005 library's FFT resamplers were limited to ≈ 16-bit (default) or 11 to 14-bit (Chebyshev, on noise) accuracy by
  wrap-around, 50–85 dB worse than their filters' own stopband. **Confirmed on the real library** (built here, driven
  through `clFilter`, compared with exact convolution by the coefficients it reports): −96.6 dB (×2) and −96.8 dB (×16)
  for the default path. For the explicit Chebyshev sizes the library is *worse* than the simulation: −68 dB (×2, 1024) and
  −87 dB (×16, 8192) on white noise, against −119 to −120 dB simulated. The difference is not a gain error (fitted: under
  10⁻⁶ dB, `exam_checks.out`); tones up to 0.9 of the corner read −117 to −133 dB, so the error sits near the band edge
  (inference). The cause was not found, and the library's figure is the one to believe.
  As a ×16 interpolator the default leaves −9.4 dB at 22.05 kHz and images at −85 dB, the explicit 8192-point
  Chebyshev size −105 dB and the recursive FFT cascade −102 dB; the recursive FIR interpolator crashes with a double
  free in the 2005 code. The cure is a window shorter than the protected span
  (≤ 0.75·N) or a smaller overlap error budget. This says nothing about the author's later products;
  it is a check worth running on any FFT-convolution resampler, ours included
  (`open-questions-and-ideas.md`).

What it means: the 2001-era public design already had two strategies still in use: one long zero-stuffed FFT
filter, and a recursive ×2 cascade. It designed its FFT filters by sampling a brick wall and smoothing it with a long
window, where an explicitly windowed sinc is the other route (topic 02).

## 10. Numbers

| Converter (setting) | Source of number | −3 dB | Gain 22.05 kHz | Worst image ≥ 24.1 kHz | Precision |
|---|---|---|---|---|---|
| PulseAudio speex-float-1 (default) | measured | 18.2 kHz | −19.5 dB | −44 dB | float |
| PulseAudio soxr-vhq (= vr32) | measured | 20.58 kHz | −122 dB | −119 dB | float |
| PipeWire default (exp, q4) | measured | 20.0 kHz | −22 dB | −81 dB | float |
| PipeWire q14 Kaiser | measured | 21.87 kHz | −58 dB | −157 dB | float |
| WebRTC SincResampler | measured | 19.1 kHz | −28 dB | −75 dB | float |
| ALSA default with alsa-plugins (speexrate = q3) | measured | 19.8 kHz | −42 dB | −77 dB | float |
| ALSA built-in fallback | code | linear interpolation | — | — | 16-bit fixed |
| Android DYN_MED (default) | measured | 18.4 kHz | −47 dB | −87 dB | 16-bit/float |
| Android DYN_HIGH | measured | 19.5 kHz | −98 dB | −104.5 dB | float |
| libDSP 5.0.2 FFT, default | measured | 21.95 kHz | −9.4 dB | −85 dB | double; −97 dB block error |

(Everything in this table is far from a 24-bit,
20 kHz-flat, ≥ 150 dB interpolator; the point of an upsampling player is to bypass all of them.)
