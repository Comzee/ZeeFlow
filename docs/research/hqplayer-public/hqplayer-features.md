# HQPlayer: what it offers

HQPlayer is a commercial music player by Signalyst (Jussi Laako), with public releases since at least 2009, whose purpose is to do the DAC's
oversampling in the computer. This page lists what its maker says it does, in our words, from the public manual (Desktop, version
6.3.0 of December 2026), the release notes and the author's forum posts. Class (c) throughout: a maker's statements. How any of it is
built is not public, and this page does not guess. Figures measured by others: [hqplayer-measurements.md](hqplayer-measurements.md).

## 1. The idea

The computer raises PCM to the highest rate the DAC takes, up to 1.536 MHz, or turns it into one-bit DSD at up to 98 MHz (DSD2048), so that
the converter's own filter and modulator have little or nothing left to do. The editions are Desktop, Embedded (a Linux appliance) and
Pro (files, for production). DACs may be attached directly or through a small network endpoint. A trial version is free to download.

## 2. Oversampling filters

There are more than sixty, chosen separately for sources up to 48 kHz ("1x") and above ("Nx"). The manual gives each a line of
description, a mark for apodizing or not, and a quality rating. The families:

| Family | The maker's description, shortened |
| --- | --- |
| poly-sinc, -short, -long | the general-purpose group; linear, intermediate or minimum phase |
| poly-sinc-xtr | extreme steepness and attenuation |
| poly-sinc-ext2 | wide response with a sharp, deep cut; short to extra long versions |
| poly-sinc-gauss | Gaussian types, "optimal time-frequency response"; short to extra long, half-band versions |
| poly-sinc-aclean | adapts to clean up errors of the recording's converter; new in version 6 |
| poly-sinc-hb | half-band types of several lengths |
| poly-sinc-mqa/mp3 | for MQA or lossy sources |
| sinc-S, sinc-M, sinc-Mx | very sharp and deep; sinc-M has a million taps at every rate, sinc-Mx a million at 16 times the rate and a constant length in time |
| sinc-L, -Ls, -Lm, -Ll, -Lh | extremely sharp, cut at the source's Nyquist frequency; from 4,096 to 131,070 taps per unit of rate ratio |
| sinc-short, -medium, -long | relatives of sinc-L that also convert between the 44.1 and 48 kHz families |
| closed-form | keeps the original samples; up to 16 million taps |
| IIR, FIR, FFT, minringFIR, polynomial, ASRC | older or special types; the last two are not recommended |

A name ending in -2s works in two stages, the first to at least eight times the source rate, to save processor load. The author
advises an apodizing filter whenever the player's own counter of suspicious band edges passes ten in a track.

## 3. Dither and noise shaping for PCM output

| Setting | Meant for |
| --- | --- |
| TPDF | any rate; the general recommendation |
| RPDF | 24-bit output or more, light on the processor |
| Gauss1 | 96 kHz and below |
| shaped, NS1, NS4 | 88.2 kHz and above; NS1 mostly for 176.4/192 kHz |
| NS5, NS9 | fifth and ninth order, for 8 and 16 times and for 4 times the base rate |
| LNS15 | a fifteenth-order type for 705.6/768 kHz, usable at half that |
| none | testing only |

The word length sent to the DAC can be set. For resistor-ladder DACs the manual advises a word as long as the ladder is accurate, 18 to 20
bits for the models it lists, with a noise shaper at a high rate. The author's way of finding it is to play a tone turned down by 120 dB
and take the longest word that shows no harmonics.

## 4. Delta-sigma modulators for DSD output

The manual lists 36, of fifth and seventh order, in eight generations: DSD5 and DSD7 (fixed), ASDM5 and ASDM7 (they adapt to the signal), versions
with "extended compensation" (EC) at several levels of load, versions tuned for DSD256 or DSD512 and above, a "pseudo-multi-bit" type (AMSDM7) and
"hybrid" types (AHM) for DSD1024 and above. The maker recommends seventh order for most DACs and fifth order for ESS chips and for DACs
with a simple analogue filter. What the compensation compensates has not been explained in public.

## 5. DSD sources

DSD can pass untouched, be converted to PCM with a choice of about a dozen conversion filters and noise filters, or be remodulated to a higher DSD rate with a
choice of integrators. Volume, room correction and crossfeed also work on DSD without a detour through ordinary PCM.

## 6. Level

- Digital volume with the advice to stay at −3 dB or lower, so that peaks between samples have room; a soft limiter catches the rest.
- A compensation for DAC chips whose DSD and PCM levels differ, and optional levelling of loudness between tracks.

## 7. Other processing

- A convolution engine that adapts impulse responses to the source rate, and a matrix of up to 128 pipelines with parametric EQ, delay, RIAA and
  convolution; it reads the text files of Room EQ Wizard and AutoEq.
- Crossfeed for headphones, loudness compensation tied to the volume, channel level and distance.
- Corrections for certain DAC models, made by the author from measurements of the DAC's output.
- Clean-up filters for high-rate files with noise above 20 kHz, declipping, and library analysis.

## 8. Load

Filters and convolution can run on NVIDIA graphics cards; modulators run on the processor, because one channel's loop cannot be spread over many
cores. The EC modulators need about three times the work of the plain ones. The author states 64-bit arithmetic as the minimum, with wider formats where needed.

## Sources

The manual, release notes, forum posts and interview used here are listed in [sources.md](sources.md).
