# Comparison of the converters read here, against a single-stage million-tap FFT filter, and how to read infinitewave

**Summary.** One table puts every converter read at source on the same yardstick: 44.1k → 705.6k (×16), the
response of an input impulse measured on the real library over its whole length (one row, resampy, is rebuilt from
its formulas). In the sense "flat to 20 kHz and every image of 0–20 kHz content below −144 dB", **seven open libraries have a
24-bit-transparent setting**: SSRC (long, high, insane: −171/−200/−239 dB), KFR 7 (high, perfect: −166/−215),
libsoxr (VHQ, 32-bit: −181/−205), rubato in f64 (Accurate −200 and FFT −176, both −9.7 dB at 21 kHz), r8brain at its default
(−175, short of its own specification; −207 with a one-condition patch), PipeWire at its top qualities (−157, but only
−23 to −121 dB at 22.05 kHz) and libsamplerate SINC_BEST (−147.5). At a ratio that needs coefficient interpolation
only soxr VHQ/32-bit, r8brain and rubato f64 (Accurate, Balanced) stay below −144 dB up to 20 kHz. Everything an OS or a browser uses by default (PulseAudio, PipeWire, ALSA, WebRTC, Android, FFmpeg's swr) images or
aliases at −6 to −87 dB near 22–24 kHz, by design, and most lose 3–13 dB at 20 kHz. A million-tap single-stage FFT filter (the HQPlayer class) differs
from the best of these not in stopband (libsoxr's 32-bit recipe already reaches −205 dB) but in transition width
(≈ 20–50 Hz instead of 1–4 kHz) and the time-domain consequences, which are topics 02/04's subject.
infinitewave tests only 96k → 44.1k (decimation); its sweep spectrogram shows aliasing and its pulse-train plots show
passband, transition and phase.

## Contents
1. The table
2. Notes on the columns
3. Against a single-stage million-tap FFT convolution
4. How to read src.infinitewave.ca
5. Mapping infinitewave to these measurements

---

## 1. The table

×16 from 44.1 kHz unless stated. "Meas." = measured on the real library (`scripts/measure_src.py`, `measure_real.py`); "rebuilt" =
prototype recomputed from the source's formulas (`scripts/compute_protos.py`). Worst image = largest gain at the image
of any frequency in 0–20 kHz (≥ 24.1 kHz at the input rate's image band); "at 22.05k" = gain at the input Nyquist
(the image/alias of content at the band edge).

| Converter (setting) | Structure | Design | Length (span above −140 dB) | −3 dB | at 22.05k | Worst image | Phase options | Arithmetic | Source |
|---|---|---|---|---|---|---|---|---|---|
| libsoxr VHQ (SoX `rate -v`) | ×4 DFT (sharp) then ×4 DFT; other ratios: a cubic-interp. polyphase stage | Kaiser sinc, fitted β and length; cutoff mid-transition | 5.6 ms | 20.95k | −185 | −180.7 | linear, intermediate, minimum, any `-p` | double (cr64) above 20 bits | meas. |
| libsoxr 32-bit (`-b 32`/`precision=32`) | same | same | 6.0 ms | 20.95k | −209 | −205.3 | same | double | meas. |
| libsoxr VHQ steep (`-s`) | same, 99 % passband | same | 26.3 ms | 21.83k | −188 | −180.6 | same | double | meas. |
| libsoxr HQ (`-h`, 20-bit) | same | same | 4.5 ms | 20.96k | −142 | −130.3 | same | float (cr32) | meas. |
| libsoxr via PulseAudio `soxr-vhq` (SOXR_VR) | vr32 variable-rate engine | fixed | — | 20.58k | −122 | ≈ −119 | linear | float | meas. |
| libsamplerate SINC_BEST | Smith–Gossett table, linear coefficient interp. | Kaiser sinc, `fudge` bisected | 6.1 ms | 21.19k | −119.6 | −147.5 (float floor) | linear | float coeffs, double acc. | meas. |
| libsamplerate SINC_MEDIUM | same | same | 2.1 ms | 19.97k | −91 | −122 | linear | same | meas. |
| r8brain 7.7 default (206.9 dB, 2 %) | FFT block convolver ×2 + ×2 half-bands (+ fractional bank) | power-Kaiser sinc, fitted polynomials | 14.8 ms | 21.61k | −206.7 | −174.8 (at ≈ 331k; 3rd HB) | linear, minimum | double | meas. |
| r8brain `CDSPResampler24` (180.15 dB) | same | same | 13.6 ms | 21.61k | −180 | −142.6 | same | double | meas. |
| zita-resampler hlen 96 | polyphase, exact phases (b ≤ 1000) | 3-term cosine window, fr = 1 − 2.6/hlen | 4.3 ms | 21.32k | −61.7 | −116 | linear | float | meas. |
| Speex q10 | polyphase table, direct or cubic interp. | Kaiser-12 (tabulated) sinc | 5.8 ms | 21.40k | −65 | −127 | linear | float (double acc. q > 8) | meas. |
| Speex q5 | same | Kaiser-10 | 1.8 ms | 20.42k | −46 | −104 | linear | float | meas. |
| FFmpeg swr default | 1024-phase table, linear interp. | Kaiser β 9, 32 taps; cutoff ignored when upsampling | 0.7 ms | 21.32k | −6.0 | −25 | linear | caller's format | meas. |
| FFmpeg `resampler=soxr` precision 28 | = libsoxr VHQ | | 5.6 ms | 20.95k | −185 | −180.7 | via `cheby`/phase options | double | meas. |
| r8brain default, patched (§2) | same | same | 14.8 ms | 21.61k | −206.7 | −212.8 | same | double | meas. |
| SSRC `insane` | polyphase to fsos + FFT FIR | Kaiser, 262,144 taps, 200 dB | 268 ms | 22.01k | −218.6 | **−239.3** | linear, minimum (−252, 0.18 ms pre) | double | meas. |
| SSRC `high` / `long` | same | 65,536 taps 170 dB / 32,768 taps 145 dB | 77 / 42 ms | 21.92k / 21.83k | −178 / −153 | −200 / −171 | same | double | meas. |
| SSRC `standard` (default) | same | 16,384 taps, 145 dB | 21 ms | 21.61k | −146 | −137 | same | float | meas. |
| KFR 7 `perfect` | exact rational polyphase, no interpolation | Kaiser sinc, 180 dB, stop edge at Nyquist | 145 ms (8192 taps/phase) | 22.01k | −171.6 | −215.3 | linear | float or double | meas. |
| KFR 7 `high` | same | Kaiser, 140 dB | 42 ms | 21.94k | −136.9 | −165.7 | linear | same | meas. |
| rubato / CamillaDSP Accurate | async sinc table ×256, cubic | Blackman–Harris², fitted cutoff 0.947 | 4.9 ms | 20.74k | −156.5 | −199.6 (f32: −134.6) | linear | f32 or f64 | meas. |
| rubato Synchronous (FFT) | FFT spectral resizing, exact rational | windowed sinc, same cutoff | 4.9 ms | 20.74k | −150.5 | −176.0 | linear | f64 | meas. |
| resampy kaiser_best | table 2^13/zero crossing, linear | Kaiser β 12.98, roll-off 0.917 | 50 zero crossings | 19.95k | −126 | −132 | linear | f64 | rebuilt |
| PipeWire default (exp q4) | polyphase ≤ 1024 phases, linear interp. if inexact | exponential window A = 16.98, 56 taps | 1.2 ms | 20.0k | −22 | −81 | linear | float | meas. |
| PipeWire q14 (exp) | same | exponential, 1024 taps | 21 ms | 21.80k | −121 | −157 | linear | float | meas. |
| PipeWire q14 (Kaiser) | same | Kaiser, 1024 taps, 155 dB | 21 ms | 21.87k | −58 | −157 | linear | float | meas. |
| WebRTC SincResampler | 32 kernels × 32 taps, linear interp. | Blackman α 0.16, cutoff 0.9 | 0.7 ms | 19.1k | −28 | −75 | linear | float | meas. |
| PulseAudio default (Speex q1) | Speex | Kaiser-6, 16 taps | 0.4 ms | 18.2k (−8.1 dB at 20k) | −19.5 | −44 | linear | float | meas. |
| ALSA default (speexrate = Speex q3) | Speex | Kaiser-8 | 1.1 ms | 19.76k | −42 | −77 | linear | float | meas. |
| ALSA built-in fallback | linear interpolation | — | 2 taps | (−1.5 dB at 20k for ×2-like use) | | −23 to −74 | — | 16-bit fixed | code; `theory_calc` C |
| Android DYN_MED (default) | polyphase, interp. ≥ 256 phases | Kaiser sinc on the fly, 84 dB, 32 taps | 0.7 ms | 18.4k (−12.7 dB at 20k) | −47 | −87 | linear | 16-bit or float coeffs | meas. (filter only) |
| Android DYN_HIGH | same | Kaiser, 98 dB, 64 taps | 1.5 ms | 19.5k | −98 | −104.5 | linear | 32-bit coeffs | meas. (filter only) |
| libDSP 5.0.2 `clFFTInterpolator` | zero-stuff + FFT OLS, single stage | frequency sampling + smoothing window, 144.49 dB default | 11.6 ms | 21.95k | −9.4 | −85 | linear | double; −97 dB block error | meas. |
| AD1890 (hardware ASRC) | 65,536-phase polyphase; coefficients linearly interpolated from a sparse ROM | 4 M virtual coefficients (design method not stated) | 64 taps @ in | 20 kHz band | | 110 dB stop, −100 dB timing | linear | 22-bit coeffs | designers' paper [adams-kwan], data sheet |
| SRC4192 (hardware ASRC) | interp. to 16·fs, resample, decimate | (not stated) | — | 0.4535·fs passband | | −144 dB stop | linear (low-delay option) | 24-bit I/O | vendor (c) |

## 2. Notes on the columns

- **−3 dB** shows where each design puts its transition: libsoxr's non-steep recipes and rubato's squared windows
  sacrifice 20.9–22 kHz to buy stopband with short filters; libsamplerate BEST, r8brain and zita hlen 96 keep it
  higher. Speex q10 and zita keep bandwidth by letting images through at 22.05k (−61 to −65 dB).
- **at 22.05k** is the image/alias of content exactly at the input Nyquist; music has little there, but a 24-bit
  claim requires it to be below the floor too. A linear-phase half-band is always −6.02 dB here, whatever its passband
  edge, and a two-path allpass half-band −3.01 dB (multirate-theory §5–6). The sharp first stages of soxr and r8brain are
  ordinary filters, which is why they are not bound by this.
- **Worst image** is the column that matters for "transparent". Note r8brain's composite worst falls short of its
  own setting by 25–35 dB because the planner takes the third half-band from the wrong table; changing one condition
  restores it (`code-libraries.md` §3).
- **Length is only comparable at one output rate.** SSRC's taps are counted at the high rate, so its `lightning` and `fast`
  profiles, fine near ×1–2, are −3 dB at 3.8 and 17.4 kHz at ×16.
- **Exact ratios flatter a converter.** The same libraries at 44,100→47,999 Hz: `code-libraries.md` §11.
- **Arithmetic**: float storage of coefficients alone caps a design near −140 to −150 dB (libsamplerate's floor,
  libsoxr HQ's cr32 engine); a double path is needed for > 150 dB.

## 3. Against a single-stage million-tap FFT convolution

Class (e)+(f). A 1,048,576-tap linear-phase filter at 705.6 kHz (HQPlayer's "sinc-M" class, `fast-convolution-and-staging.md`)
spans 1.49 s. Its window sets both stopband and transition: with a Kaiser-like window at 180–200 dB, the transition
width by Kaiser's estimate is Δf ≈ (A − 8)/14.36 · fs/N = 8.1 Hz at 180 dB and 9.0 Hz at 200 dB (computed here);
other windows give tens of Hz at most (the exact figure is the design's, topics 02/09). Compared with the table:

| Property | libsoxr VHQ | libsoxr VHQ steep | SSRC insane (steepest open) | 1M-tap single stage |
|---|---|---|---|---|
| Transition 20 kHz → stop | ≈ 20.0–22.05 kHz (≈ 2 kHz) | ≈ 21.6–22.05 kHz | ≈ 21.97–22.05 kHz | ≈ 10–50 Hz, can sit at 22.0–22.05 kHz |
| Stopband | 180 dB | 180 dB | 239 dB (205 from 22.05 kHz) | set by window; 180–200 dB typical |
| Impulse span above −140 dB | 5.6 ms | 26 ms | 268 ms | ≈ 1.5 s |
| Pre-ringing (linear phase) | ≈ 2.8 ms | ≈ 13 ms | 134 ms | ≈ 0.74 s at very low level, concentrated at the transition frequency |
| Cost per channel at ×16 | ≈ 2 stages, < 0.05 GF/s | similar | ≈ 0.15 GF/s (FFT, estimate) | 0.08–0.15 GF/s by FFT; 92 GF/s direct |
| Latency | ms | tens of ms | ≈ 0.13 s + block | ≈ 0.74 s + block |

So the open-source state of the art already reaches below any DAC's noise floor in stopband and passband; the
million-tap filter's only measurable differences are (1) the sharper transition (keeps 20–22 kHz, rejects the band
right above 22.05 kHz), and (2) a time response that rings at ≈ 22 kHz for ≈ ±0.7 s at levels far below −140 dB except
very near the peak. Whether (2) is a benefit (closer to the ideal sinc, "timing accuracy" per the vendor) or a cost
(pre-echo) is not a multirate question (topic 04, topic 05, topic 13).

## 4. How to read src.infinitewave.ca

From the site's Help and FAQ pages [infinitewave] (class (c)/(b): the method is published, results are measurements
by the site):
- **Only 96 kHz → 44.1 kHz is tested** ("considered 'hard' because of its fractional resampling ratio"). It is a
  *decimation* test: it shows anti-alias filtering, not anti-image filtering, so it says nothing direct about
  upsampling quality, though most libraries use one kernel for both.
- **Test files** in 32-bit int, 32-bit float and 24-bit int; "the best supported resolution has been used". A plot
  made from the 24-bit file has a −144 dB floor that is the file, not the converter.
- **Sweep**: a −6 dBFS sine sweeping 0–48 kHz over 8 s, shown as a spectrogram with 180 dB range. Up to ≈ 5 s the
  tone is in band: horizontal lines parallel to it are harmonics (non-linearity); a black background means no noise
  above the plot floor. After ≈ 5.5 s the tone is above 22.05 kHz: a perfect converter shows nothing; a converter that
  aliases shows a *descending* line (the tone folded around 22.05 kHz), whose brightness is the alias level. A
  bright fan of lines means a short or float filter; a faint descending line that stops near 24 kHz means a
  transition straddling Nyquist (Speex/zita-type designs); vertical bands mean clicks or block artefacts.
- **Tone**: 1 kHz at −0.1 and −60 dBFS; spectra show distortion products and the noise floor (dither, precision).
- **Passband / Transition / Phase**: from a pulse train. Passband = frequency response 0–22 kHz (droop near 20 kHz
  shows a low cutoff); Transition = the response around 22.05 kHz on a wide dB scale (the slope and where it reaches
  the floor show how much aliases, and how close to Nyquist); Phase = phase response (a flat line for linear phase,
  a curve for minimum phase); the impulse plot shows pre- and post-ringing.
- The site's caveats: "most properly designed SRCs are below −100 dB"; the graphs "are very sensitive to emphasize
  the differences"; ringing "is mostly concentrated near Nyquist"; "It is not always possible to judge subjective
  quality from the presented measurement results." Methodology by Alexey Lukin (iZotope), site by Dave Horrocks; the
  FAQ addresses the bias question (the site predates Lukin's involvement).
- The list (2023 snapshot) has entries for SoX, libsamplerate ("Secret Rabbit Code 0.1.8"), r8brain Free/Pro, zita,
  Speex (via EZ CD), ffmpeg swr and soxr, PipeWire q1/4/10/14, SSRC (foo_dsp, eac3to), Apple CoreAudio and afconvert
  (Normal, Bats), Weiss Saracon/SFC2, iZotope, Pyramix, and "Signalyst 2.9.1" (HQPlayer's ancestor: Sinc, MinPhase,
  ShortPolySinc). The plot images could not be fetched: the site is geo-blocked to Canada and the Wayback Machine holds no capture of them.

## 5. Mapping infinitewave to these measurements

Our `measure_alias.out` is a numeric version of the sweep's alias region: tones at 23, 25, 30 and 40 kHz in 96k,
converted to 44.1k, read at their alias frequencies (21.1, 19.1, 14.1, 4.1 kHz):

| Converter | 23k → 21.1k | 25k → 19.1k | 30k → 14.1k | 40k → 4.1k | 21 kHz passband |
|---|---|---|---|---|---|
| libsoxr VHQ | −200.6 | −194.9 | −249.3 | −224.6 | −4.1 dB |
| libsoxr HQ | −137.7 | −147.9 | −148.0 | −160.0 | −3.8 |
| libsamplerate BEST | −164.5 | −170.7 | −183.8 | −171.6 | −0.6 |
| Speex q10 | −123.4 | −127.8 | −139.3 | −131.5 | −0.1 |
| FFmpeg swr default | −19.9 | −70.0 | −99.7 | −119.4 | −4.2 |

(dB re the tone, measured here.) On infinitewave's spectrogram these would appear respectively as nothing (VHQ,
below the 180 dB range), a faint line (HQ, BEST, Speex) and a bright descending line starting at 22 kHz (swr).
