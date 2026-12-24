# 09 — HQPlayer and the commercial upsamplers: the public record

HQPlayer is one man's software (Jussi Laako, Signalyst, Finland): started in 1998 from DSP he had written for a
passive-sonar system, kept private for ten years, sold since 2008, now at version 6.3 with about 70 upsampling filters,
36 delta-sigma modulators, 10 dither/noise-shaper options and "adaptive clean" filters. This folder catalogues
everything public about it (manuals up to Desktop 6.3.0 of December 2026, all 543 release posts 2009–2026, an index of all 8,315 of the author's Roon posts with about 900 read, two 2025
talks, his GPL library of 2000–2005, the Sautium atlas's measurements) and about every competitor to the same
standard: Chord's WTA filters and M Scaler/Quartet, PGGB, AuraEngine, the open resampler libraries (measured here),
twenty-odd hardware makers, and the patent record. It is the catalogue; the mathematics of filters, phase, shapers,
modulators and DACs belongs to topics 02, 04, 06, 07 and 08.

## The ten things to know

1. **HQPlayer's filters differ most visibly in their corner.** Measured, the −3 dB point sits between 18.4 and 22.05 kHz
   at 44.1k (the two polynomial filters lower), and some families remove the 20–22.05 kHz band ("apodizing"). The maker
   names the families (poly-sinc, Gaussian, ext2, xtr, sinc-S/M/Mx/L, closed-form, half-bands, polynomial, IIR) and has not
   published their design. → [`hqplayer-filters-catalogue.md`](hqplayer-filters-catalogue.md) §3–4.
2. **Its author's early DSP code is public.** libDSP (2000–2005, GPL, from the sonar system HASAS) has block FFT filters, a
   midpoint corner rule and the common windows, but no dither or delta-sigma code. → [`laako-libdsp.md`](laako-libdsp.md).
3. **The author's philosophy is stable since 2015:** apodize to remove the recording ADC's aliasing (AKM chips reach
   full attenuation only at ~18 kHz at 44.1k), keep filters short in time, do not judge a filter by its
   tap count, and prefer high-rate SDM because "PCM is mostly historical remnant". → [`laako-in-his-own-words.md`](laako-in-his-own-words.md).
4. **The modulators are the unpublished core.** Eight generations (2012–2026, now from the manual itself), 5th/7th order, 1-bit and multi-level
   (AHM: 4-bit, 8-bit and earlier 5-level), up to 1024x; "EC" is defined nowhere. → [`hqplayer-modulators-shapers-and-pipeline.md`](hqplayer-modulators-shapers-and-pipeline.md) §2–4.
5. **Measured, the newer modulators are noisier at idle in-band:** EC +3–4 dB and Gen7 +7.7 dB at DSD256 (Sautium
   atlas), against "breakthrough" framing. Contested. → modulators doc §3; [`third-party-measurements.md`](third-party-measurements.md) §1.
6. **Chord's WTA is a flat-topped sinc window with tapers much smoother than a cosine (fitted here), now 4M taps.** One
   such window meets the measured edge and all of Watts's figures (12 Hz to −100 dB, about half the taps equal to sinc);
   Hann, Tukey, Kaiser and the forum's reconstruction do not. → [`examination.md`](examination.md) §3, [`chord-pggb-and-megatap-upsamplers.md`](chord-pggb-and-megatap-upsamplers.md) §1–2.
7. **PGGB reversed the tap race in 2026:** after removing 20–22 kHz, length and window "no longer changed" the sound;
   it now sizes filters (50k–200k taps at 16x) to arithmetic precision. → same doc §3.
8. **Open libraries reach a stop band of about 200 dB:** libsoxr 32-bit −208 dB and r8brain default −207 dB at
   Nyquist, measured here at 8x (r8brain drops to −175 dB at 16x: topic 03); ffmpeg's default leaves images at −25 dB. In 2026 free players also brought
   million-tap filters and 7th to 9th order look-ahead DSD modulators. → [`software-players-and-resamplers.md`](software-players-and-resamplers.md) §1, §4.
9. **Hardware makers fall into five patterns** (long linear FIR, time-domain/slow, apodizing, in-house 1-bit/few-bit
   conversion, transient-adaptive); apodizing came from Craven 2004 and Meridian 2008, transient adaptivity from
   Meitner 1993. → [`hardware-vendors.md`](hardware-vendors.md).
10. **No Signalyst/Laako patent was found**; Watts's patents are amplifiers, Wadia's have expired, among
    them a 1994 filter that sets its coefficients from the signal (US 5,532,950). → [`patents.md`](patents.md); novelty audit in [`comparison-and-novelty.md`](comparison-and-novelty.md) §2.

## Settled

- Filter corners, transition widths and ringing of every HQPlayer PCM filter at 44.1k and 96k (atlas, b). Not measured: closed-form-16M and the -2s variants.
- sinc-M is a fixed-length sinc-Mx (bit-identical at 16x); sinc-Mx −3 dB at 21.02 kHz; sinc-L Nyquist-centred.
- Release dates of nearly every filter, shaper, modulator and feature 2009–2026 (Signalyst posts, package change logs);
  a few filters only have a "present by" date.
- libDSP's history (3.3.0 2000-11-26 … 5.1.0 2005-12-17), contents and design rules.
- No patents by Laako or Signalyst; Chord's filter not patented.
- By its manual, 6.3.0 has the same filters, ratings, flags, shapers and modulators as 6.2.1; only cleanup filters were added (18k lp/mp, 20k mp, a listed 40k).

## Contested

- Whether EC/Gen7/AHM are improvements (vendor and users) or noisier designs (atlas idle-noise data).
- Whether apodizing (removing 20–22.05 kHz) is audible and beneficial (Laako, PGGB 2026, Roon) or a loss of
  "sinc-ness" (Watts, early PGGB); no blind test either way.
- Whether tap count matters beyond ≈1M (Laako, dCS, PGGB 2026: no). Watts said yes; of the Quartet he now says "the 4 million taps
  isn't the story", its two-part filter structure is, and that is unmeasured.
- Whether apodizing helps transients: Purifi (2026) measured one DAC's apodizing setting with a 28 dB stronger
  ripple-driven pre-echo than its linear filter; the "cure" for ringing can add an echo plots do not show.

## Open

- What "EC" compensates, and the shapers' noise transfer functions: neither is public.
- What the "adaptive clean" filters adapt to: the designer says "the source content", the manuals do not say.
- The WTA window's formula and its exact flat share (at most about 70 %); Chord's 4M-tap Blackbird design.
- Analogue-domain measurement of HQPlayer DSD vs a DAC's own path.

## What this means for our chain (ranked, judgement)

1. Use an open filter core (libsoxr 32-bit or r8brain class, about −208 dB at Nyquist); spend effort on the
   **corner policy**: a Nyquist-centred filter and an apodizing one (≈20.5–21 kHz) at 44.1/48k, both as options (which
   is the default: the conclusions in `../README.md`).
2. Build an **adaptive 20–22.05 kHz decision** (detect ADC aliasing / source HF content per track) with a documented
   rule; PGGB and AuraEngine shipped versions in 2026, and only AuraEngine's source is published (non-commercial licence).
3. Treat the **modulator** as the real work and measure it openly (idle in-band noise, NTF, stability), since
   HQPlayer's newest designs measure noisier at idle; see `../07-*`.
4. Specify passband ripple as tightly as stopband (Purifi's rule, echo ≈ ripple − 6 dB: ±1e-6 dB ripple gives δ/2 ≈ 5.8e-8, an echo near −145 dB, own arithmetic) and test
   every filter with a Dolph–Chebyshev probe, not only an impulse.
5. Size the taps by the DAC's own noise: PGGB's data give ≈1 bit per doubling, so 50k–1M taps already put the error below the noise of any real DAC.

## Deep documents

| File | What it holds |
| --- | --- |
| [`hqplayer-filters-catalogue.md`](hqplayer-filters-catalogue.md) | every HQPlayer filter: version, taps, phase, apod flag, rating, measured corner/stopband/ringing; families; version history |
| [`hqplayer-desktop-manual-6.3.0.md`](hqplayer-desktop-manual-6.3.0.md) | the newest manual: what is new since 5.7.3, 5.16.2 and 6.2.1, every meaning of "adaptive", the filter table |
| [`hqplayer-modulators-shapers-and-pipeline.md`](hqplayer-modulators-shapers-and-pipeline.md) | dithers, shapers, modulators and generations, atlas measurements, integrators, DSD→PCM, level, rates, convolution, CUDA, NAA, licensing |
| [`laako-in-his-own-words.md`](laako-in-his-own-words.md) | the author's background and statements on filters, apodizing, ringing, SDM, DACs, competitors, DSC1 |
| [`laako-libdsp.md`](laako-libdsp.md) | libDSP 1998–2005: history, versions, contents, design rules, computed check |
| [`chord-pggb-and-megatap-upsamplers.md`](chord-pggb-and-megatap-upsamplers.md) | Chord WTA products and window, PGGB from 250M taps to precision-sized filters, AuraEngine |
| [`software-players-and-resamplers.md`](software-players-and-resamplers.md) | measured libsoxr/r8brain/libsamplerate/ffmpeg table; Audirvana, Roon, JRiver, foobar2000, Euphony, MPD, squeezelite, CamillaDSP; the free HQPlayer alternatives of 2026 |
| [`hardware-vendors.md`](hardware-vendors.md) | dCS, MSB, EMM/Meitner, Wadia, Theta, Mola Mola, Bricasti, Linn, T+A, Ayre, Meridian, Auralic, Lumin, Accuphase, Esoteric, Marantz, Playback Designs, Holo, Rockna, Totaldac, Nagra, Benchmark, Weiss (DACs and Saracon), Denon/Sony, PS Audio, Schiit, Phasure |
| [`third-party-measurements.md`](third-party-measurements.md) | Sautium atlas method and results, Archimago, GoldenSound, Purifi's pre-echo probe (incl. Roon's SRC), others; what is unmeasured |
| [`patents.md`](patents.md) | searches and findings: Laako/Signalyst none, Watts, Wadia, Meitner (transient-adaptive, 1992), Craven/Stuart/MQA, dCS, Lyden |
| [`comparison-and-novelty.md`](comparison-and-novelty.md) | side-by-side table, novelty audit, where competitors lead, implications |
| [`examination.md`](examination.md) | the second reader's findings: errors corrected, the published words against the measurements, Chord's window, list of the products covered |
| [`sources.md`](sources.md), [still to read](../still-to-read.md) | every source key, with how far each was read |
| `scripts/` | atlas/changelog/forum extractors, libDSP filter rebuild, resampler measurements, transcript and KWIC helpers |
