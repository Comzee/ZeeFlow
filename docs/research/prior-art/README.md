# HQPlayer's oversampling filters and the public record (2026-12-21)

The question: what is publicly known about HQPlayer's long sinc filters (sinc-M, sinc-Mx, sinc-L, sinc-Ll), and is anything
in the public descriptions new? Two searches: the offline English Wikipedia (`wikipedia.md`) and the web (`web.md`:
papers, Signalyst's manuals, Jussi Laako's forum posts, third-party measurements, the open resamplers, a patent search).
This page is the summary; the two files hold the quotes and URLs.

## Summary

The manual calls these filters sinc filters and states their lengths; third parties have measured where they cut and how long
they ring. The maker has not published the windows or the design values, and has not claimed new mathematics: no patent was
found, and nothing found calls the filter math novel or proprietary. The building blocks of long sinc filters are textbook.

## Subject by subject

| Subject | Public? | Where |
| --- | --- | --- |
| `sin(x)/x` kernel, windowed-sinc interpolation | Yes, textbook | Whittaker-Shannon; J. O. Smith's resampling pages (windowed sinc for audio rate conversion since 1984); Wikipedia "Sinc filter", "Sample-rate conversion" |
| Flat-top windows with very low sidelobes | Yes | Heinzel, Rüdiger, Schilling 2002, offered for measuring a sine's amplitude in a spectrum, not for filters |
| Window of sinc-M and sinc-Mx | Not named by the maker | A published flat-top window (HFT248D) reproduces the published ringing values of the Sautium atlas with nothing fitted, which is no proof: [Which window](../../dsp/long-sinc-notes.md#which-window) |
| Where sinc-M and sinc-Mx cut | Measured | "−3 dB at 21.024 kHz" (Sautium), "21 kHz brick wall" (Archimago), "attenuates at 21khz" (GoldenSound). The textbook rule for a windowed sinc puts the cutoff midway between passband and stopband edge, which for 20 and 22.05 kHz is close to that |
| About a million taps at 16x | Yes | Signalyst manual 5.7.3: sinc-Mx and sinc-Ll "(65536 x conversion ratio)", sinc-L "131070 x"; Laako: "1M taps at 16x". Chord's M-Scaler (1,015,808 taps) is of 2018 |
| FFT overlap convolution | Yes, generic | Wikipedia "Overlap-add method"; J. O. Smith; the manual's own "applied in frequency-domain" |
| The other families (Gaussian, half-band, minimum phase, apodizing, IIR) | The concepts: yes. HQPlayer's parameters: not published | `web.md` sections 2 and 6 |

## What the public descriptions say of the two long filters

1. **sinc-Mx** cuts just above 21 kHz with about 240 dB of stop band in Laako's words, and is marked apodizing: it removes
   whatever the recording's own filter left at the band edge.
2. **sinc-Ll** has "extremely sharp roll-off and average attenuation", is not apodizing, and measures −3 dB at 22.049 kHz.

## Context worth knowing

- **The author's own earlier code is public.** libDSP (© 1998-2005 Jussi Laako, GPL, on SourceForge) is a general DSP
  library with the common window functions, FFT-domain filters and interpolators.
- **The competitors publish less about their windows.** Chord calls its WTA window "a closely guarded secret";
  PGGB called its window "proprietary". Laako has named no window in public; he says that the tap count alone does
  not tell how good a filter is.
- **The open resamplers made different, more economical choices:** SoX/libsoxr and r8brain use Kaiser windows with
  half-band stages and stop at 175 to 218 dB; none ships a million-tap single-stage filter.

## Limits of this answer

- It covers the long sinc filters. HQPlayer's other filters, its noise shapers and its delta-sigma modulators are taken up
  from public sources in topics 06, 07 and 09.
- "Not found in public" means not found by these searches: the whole offline Wikipedia for the rare terms, and the
  web searches listed in `web.md`. Not reached in them: the HQPlayer 6 manual (read later, topic 09), Audio Science
  Review's threads, one forum thread behind a bot check (carried into [still to read](../dsp/still-to-read.md)).
- That the 21 kHz corner is a midpoint rule is our reading of the measurements, not a statement by Signalyst.
