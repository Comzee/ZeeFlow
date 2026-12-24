# Software players and resampler libraries: what they use, measured here

**Summary.** Outside HQPlayer and PGGB, consumer playback software resamples with three open libraries: SoX/libsoxr
(Audirvana, MPD, squeezelite/piCorePlayer, ffmpeg's soxr option, foobar2000's SoX plugin), r8brain-free (Audirvana,
many DAWs) and libsamplerate. We measured them all at 44.1k→352.8k (8x) with the same impulse and
997 Hz tests (`scripts/sw_measure_src.py`, `scripts/r8b_imp.cpp`; outputs beside them). The best open settings reach
**−206 to −218 dB stopband** (soxr 32-bit, r8brain default) with −3 dB corners at 20.95 kHz (soxr default, 91.3 %
passband) or 21.6–21.9 kHz (r8brain, soxr "steep"). That is the same depth class as HQPlayer's poly-sinc (≥ 165 dB is
all the atlas can show), so the commercial difference is not stopband depth; it is corner placement, apodizing,
modulators and noise shaping. Roon's own MUSE resampler is described as "mostly apodizing", "roll off slowly".

Contents
1. Measured comparison of the libraries (computed here)
2. Library notes: SoX/libsoxr, r8brain, libsamplerate, ffmpeg swr, rubato/CamillaDSP
3. Players: Audirvana, Roon, MPD, squeezelite/piCorePlayer ("Goldilocks"), foobar2000, JRiver, Euphony
4. The DIY world and the HQPlayer alternatives of 2026
5. Observations

---

## 1. Measured comparison (e, computed here)

Method (`scripts/sw_measure_src.py` docstring): single-sample impulse at 44.1k → 8x output; zero-padded FFT of the
output normalised to DC; ringing span = output samples with |h| > peak − 120 dB, in input periods; 997 Hz sine at
−1 dBFS fitted and the residual reported (SINAD-like). Libraries: libsoxr 0.1.3, libsamplerate 0.2.2, ffmpeg 8.0.1
swr, SoX_ng 14.7.0.9, r8brain-free 7.7 (`scripts/sw_measure_src.out`, `scripts/sw_measure_r8b.out`). Excerpt:

| Configuration | −0.1 dB | −3 dB | @22.05 kHz | worst ≥24.1 kHz | ringing pre/post (input periods) | 997 Hz residual |
| --- | --- | --- | --- | --- | --- | --- |
| soxr VHQ (28-bit) linear (= `sox rate -v`, MPD "very high") | 20.58 kHz | 20.95 kHz | −184 dB | −185 dB | 114 / 114 | −189 dB |
| soxr 32-bit linear | 20.60 kHz | 20.95 kHz | −208 dB | −210 dB | 121 / 121 | −212 dB |
| soxr VHQ steep (`-s`, passband 99 %) | 21.76 kHz | 21.83 kHz | −189 dB | −185 dB | 520 / 520 | −189 dB |
| soxr VHQ intermediate (`-I`) | 20.58 kHz | 20.95 kHz | −183 dB | −183 dB | 89 / 162 | −187 dB |
| soxr VHQ minimum (`-M`) | 20.58 kHz | 20.95 kHz | −184 dB | −185 dB | 5 / 211 | −189 dB |
| soxr VHQ pb 0.99 sb 1.0 | 21.88 kHz | 21.93 kHz | −182 dB | −185 dB | 888 / 888 | −189 dB |
| `sox rate -v -a` (aliasing allowed) | 20.86 kHz | 21.43 kHz | **−19 dB** | −173 dB | 74 / 74 | −190 dB |
| r8brain 7.7 default (`CDSPResampler`, 24-bit-class) | 21.47 kHz | 21.61 kHz | −207 dB | −210 dB | 293 / 293 | −212 dB |
| r8brain 7.7 0.5 % transition, 218 dB | 21.91 kHz | 21.94 kHz | −218 dB | −231 dB | 1102 / 1102 | −239 dB |
| r8brain 7.7 default, minimum phase | 21.47 kHz | 21.61 kHz | −207 dB | −210 dB | 5.5 / 577 | −212 dB |
| libsamplerate SINC_BEST (float32 API) | 20.86 kHz | 21.19 kHz | −120 dB | −147 dB | 125 / 125 | −149 dB |
| libsamplerate SINC_MEDIUM | 19.10 kHz | 19.97 kHz | −91 dB | −122 dB | 44 / 44 | −141 dB |
| ffmpeg swr default | 19.24 kHz | 21.32 kHz | −6.0 dB | **−25 dB** | 16 / 16 | −106 dB |
| ffmpeg swr filter_size 256, phase_shift 12, cutoff 0.99, Kaiser β 12 | 21.64 kHz | 21.95 kHz | −6.0 dB | −127 dB | 122 / 122 | −149 dB |
| ffmpeg `resampler=soxr precision=33 cheby` | 20.60 kHz | 20.95 kHz | −212 dB | −217 dB | 123 / 123 | −219 dB |

Readings (e): (1) soxr's default passband ends at 91.3 % of Nyquist (−3 dB 20.95 kHz), an **early-corner** design
that, like sinc-Mx (21.02 kHz), is down a long way at Nyquist; (2) r8brain centres its transition nearer Nyquist
(−3 dB 21.6 kHz); (3) ffmpeg's native swr is a Nyquist half-band (−6.02 dB exactly at 22.05 kHz) and its default
leaves images at −25 dB, which matters to anyone who upsamples with ffmpeg's defaults; (4) libsamplerate is limited by
its float32 interface (−149 dB residual). HQPlayer filters the atlas measured are at the atlas floor (≥ 165 dB), so
on these metrics soxr 32-bit and r8brain default are in the same class (`hqplayer-filters-catalogue.md`).
**Caveat:** these rows are at 8x. At **16x** r8brain's default falls to −174.8 dB because its third
half-band is planned too short; topic 03 found the cause and a one-line repair that restores −206.7 dB
(`../03-multirate-structures-and-src-code/code-libraries.md` §3).

## 2. Library notes

- **SoX / libsoxr** (Rob Sykes): multi-stage, Kaiser-windowed designs at a chosen precision (16/20/24/28/32/33
  bits), passband/stopband edges and a continuous phase parameter (0 = minimum, 50 = linear, intermediate between)
  [prior-art-web; soxr-h]. The 33-bit "Chebyshev" option is the deepest open setting measured here.
- **r8brain-free-src** (Aleksey Vaneev; MIT licence): "High-Quality, Fast Resampler"; transition band and
  attenuation are parameters; sinc filter generator `CDSPSincFilterGen.h`, half-band upsampler stages
  `CDSPHBUpsampler` [r8brain-readme]; window type per the prior-art search: Kaiser-type [prior-art-web].
- **libsamplerate** (Erik de Castro Lopo): "All three SRC_SINC_* converters are based on the techniques of Julius O.
  Smith although this code was developed independently"; float32 API [libsamplerate-api].
- **ffmpeg swr**: polyphase windowed sinc, Kaiser or Blackman-Nuttall, `filter_size`, `phase_shift`, `cutoff`;
  `resampler=soxr` hands over to libsoxr [ffmpeg-resampler-doc].
- **rubato** (Henrik Enquist, Rust; used by CamillaDSP): "high-quality asynchronous sinc resamplers and fast
  synchronous FFT-based resamplers"; asynchronous sinc "upsamples by an adjustable factor, and then the new
  sample points are calculated by interpolating between these points" (polynomial) [rubato-readme]. CamillaDSP v4.1 is a
  cross-platform FIR/IIR engine with its resampler from rubato [camilladsp-readme].

## 3. Players

- **Audirvana:** "two upsampling algorithms, SoX and r8brain"; SoX "Bandwidth … as a percentage of the Nyquist
  frequency … low at 74% and very steep at 99.5%"; filter length, phase, and aliasing options exposed to the user
  [audirvana-help] (c).
- **Roon (MUSE):** (one setting measured by a user from a bit-exact capture, CD to 705.6k, "Precise, Linear Phase": −0.02 dB at 20 kHz, −3 dB at 20.8, −6 dB at 21; "Smooth" is −2.6 dB at 20 kHz
  [https://github.com/jcbenoist/roon-upsampling-filters, commit 1139e4e2, README] (d).) In Roon's words "fully synchronous, polyphase interpolation. Most are "apodizing", and they roll off slowly to
  minimize ringing. Both minimum phase and linear phase options are available"; "CD-quality content almost universally
  benefits from upsampling with an apodizing filter"; DSD output via its own modulators [roon-muse-src] (c). Roon also
  hands playback to HQPlayer (HQPlayer 3.12.0, 2015-12-24 [sig-changelog]).
- **MPD:** resampler plugins libsamplerate and soxr; soxr "very high" quality = the VHQ row above [mpd-user].
- **squeezelite / piCorePlayer:** soxr with user string `-u <quality>:<flags>:<attenuation>:<precision>:<passband>:<stopband>:<phase>`.
  Archimago's 2018 "Goldilocks" setting `v::4:28:95:105:45`: very-high, 4 dB headroom, 28-bit, passband 95 %,
  stopband 105 % (aliasing allowed above Nyquist), phase 45 (slightly towards minimum, "intermediate")
  [archimago-goldilocks] (d). (e) That is a slow, mildly aliasing, nearly linear-phase filter, the opposite choice to
  HQPlayer's apodizing designs for the 20–22.05 kHz band.
- **foobar2000:** resampler components on its repository: SoX Resampler ("Extreme 64 mode now supports all the phase
  options"; passband, phase and aliasing are user settings) and SRC Resampler ("Uses libsamplerate 0.2.2", 1.0.23 of
  2026-12-14) [foobar-components], and SSRC X; so it reaches the libsoxr and libsamplerate rows above; PGGB offers a foobar2000 plugin for real-time use
  [goldensound-mscaler comments; remastero-home] (secondary).
- **JRiver Media Center:** two resamplers. Its own was SSRC-based ("SoX handles arbitrary sample rate conversions,
  while SSRC in JRiver did not", user, 2016); a "Use SoX for resampling" option arrived in mid-2016 ("JRiver Media
  Center Now features SoX Resampler", Audiophile Style, 2016-07-13), so its best path is the same libsoxr measured here;
  JRiver's Matt Ashland in 2026: "I would check "Use SoX for resampling" for the best quality for DSD to PCM"
  [jriver-search] (d)(c). The wiki confirms the choice between the two, without describing the internal one [jriver-wiki] (c). Archimago (2021) measured JRiver's PCM-to-DSD as "quite good" [archimago-2021-sox-dsd] (b).
- **Euphony / Stylus** (guide 4.0, §4.3.1.1.2.1 [euphony-guide-4]) (c): *E-PCM*, own PCM upsampler, methods "Nearest, Linear,
  Cubic, Blackman-Nuttal, Keiser" at quality 0–3; *E-DSD*, to DSD64/128/256, noise shaping "CLANS type, SDM type",
  "Filter taps (4,5,6,7,8)"; and the paid *Mozzaik* add-on: PCM to 352.8/705.6k only, "a chain of upsamplers with linear
  phase FIR filters. Stop band attenuation is below -200dB", "64-bit floating point which converts to 24-bit using a
  triangular dither", and DSD64 only. It can also hand playback to HQPlayer Embedded.

## 4. The DIY world and the HQPlayer alternatives of 2026

READMEs read 2026-12-21. All figures are the authors' own (c); **none was reproduced here**, and
in-band figures below about −150 dB describe arithmetic, not anything a DAC delivers.

| Project | Filters | Modulator | Licence |
| --- | --- | --- | --- |
| **AuraEngine** 2.4.4 [aura-readme] | Kaiser 5k–30M taps; unwindowed sinc per track; transient-switched phase; source-adaptive apodizer | 5th, 7th, 9th order, look-ahead; to DSD1024 | PolyForm Noncommercial |
| **HeadMania UpSampler** [headmania] | linear, "Organik" (minimum) and mixed phase, to 16M taps live; "Horizon": "a tap for every output sample of the song" | its own, incl. "9th-order, extended compensation", to DSD1024, DSD2048 experimental | free, closed |
| **Aurallis Core** [aurallis-readme; aurallis-ref] | weighted-Remez apodizing with polynomial sharpening (−221.5 dB from 21.8 kHz), **DPSS** windows (NW 12, 16, 20), a 4.19M-tap sinc, a stereo-linked transient-adaptive pair | `Aurallis7`: 7th order look-ahead trellis, 8 beams, 48–64 bits; ">229 dB" dynamic range | GPLv3 |
| **foo_dsd_trellis** [foo-dsd-trellis] | FIR rate conversion, partitioned room-correction convolution | trellis (Viterbi look-ahead) or a greedy quantiser with prediction correction, for foobar2000 | source on GitHub; modulator parts LGPL 2.1+ |
| **dsd-roon-processor** [dsd-roon] | five, default apodizing minimum phase ("The Craven/Meridian recipe") | CRFB 7th order and a 16-path trellis; full chain 176.7 to 183.5 dB at DSD128 | MIT |
| **Daphne** [daphne] | one Kaiser-windowed sinc designed in ~106-bit arithmetic, 16 to 1,048,576 taps, continuous phase, optional apodizing | CIFF order 5 or 8, Schreier NTF synthesis, to DSD1024 | GPLv3 |
| **BitSpring** [bitspring] | minimum phase, 64 thousand or a million taps, 150 dB; short apodizing | 5th or 7th order; 119 dB at DSD64, 160 dB at DSD256 | GPLv3 |
| **rooPlayer** [rooplayer] | HQPlayer's names (`poly-sinc-ext2`, `sinc-M`, `poly-sinc-gauss-long` with 511 taps) | named `ASDM7EC-super 512+fs`, `Trellis7-M8` | MIT |

- **What the table shows (f).** In late 2026 real-time PC upsampling with million-tap filters, apodizing and high-order
  DSD modulators is no longer HQPlayer's alone. Three open projects (Aurallis, foo_dsd_trellis, dsd-roon-processor) publish
  look-ahead trellis modulators; the oldest root is the SoX fork `mansr/sox`, from which foo_dsd_trellis says its NTF tables
  and algorithm are ported. The equal names in rooPlayer do not show an equal design.
- **For our chain:** Aurallis (GPLv3) and dsd-roon-processor (MIT) are readable references for topic 07; measure them with
  our own tools before believing a figure.
- **"MScaler emulation" and home-made million-tap filters.** No SoX recipe thread with measurements was found: two searches
  returned the product's own pages, reviews and PGGB's foobar2000 plug-in (`foo_pggb_rt`, free, real time, whose "1M speed
  option will use a data window of 1 million samples") [foo-pggb-rt, search excerpt]. The guides that exist point to
  HQPlayer's sinc-M (`chord-pggb-and-megatap-upsamplers.md` §4). (e) SoX can reach the length: its steepest setting above
  already rings for 888 input periods a side, and a 0.1 Hz-class edge only needs a narrower transition in the same Kaiser design.
- **DSP on FPGAs.** Chord's is the only million-tap FPGA product found. The longest home-built one found is a 2026 project with a "114k
  tap sinc FIR filter with Kaiser window, running on a Xilinx Artix FPGA" and "0.1% THD" so far, aiming at 25 pulse-array elements and
  20th-order noise shaping [diy-fpga-2026] (d). Also seen in search extracts only (the pages ask for a check): an 8,192-coefficient
  16x interpolator for R2R chips (2018) and an FPGA interpolator plus delta-sigma modulator for one-bit DACs, "Simple DSD modulator
  for DSC2" (2021). None publishes a filter measurement.

## 5. Observations (f)

- libsoxr 32-bit and r8brain (repaired at 16x, §1) reach a stop band of about 200 dB, deep enough for the filter core of a chain
  with our own modulator.
- ffmpeg's defaults leave images at −25 dB (measured above); set the filter size, cutoff and window, or use its soxr option.
