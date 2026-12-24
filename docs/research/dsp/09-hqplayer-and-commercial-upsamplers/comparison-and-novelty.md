# Closing comparison: HQPlayer against every competitor, and what is actually new

**Summary.** Laid side by side, the products differ on six axes: corner placement, apodizing, phase, length, the
modulator/noise shaper, and adaptivity. HQPlayer was long the only product that spans them in real time with user
choice; by December 2026 free players do too (AuraEngine 2.4, HeadMania, Aurallis Core: `software-players-and-resamplers.md`
§4). It still has the widest catalogue, and no other software found has multi-level (AHM) modulators. The response types its maker names (sinc, Gaussian
like Bessel, ext2 like Butterworth, half-band, polynomial, apodizing) are textbook. The maker has not published the filter
designs, the modulator designs (EC/Gen7/AHM), the shaper NTFs or the detection rules. PGGB and AuraEngine (both 2026)
adapt their removal of the 20–22 kHz band to the recording; what HQPlayer's "adaptive clean" filters adapt to is not
stated beyond "the source content".

Contents
1. Comparison table
2. Novelty audit: what HQPlayer did first, did not do first, or keeps secret
3. Where each competitor is ahead
4. Implications for our chain (judgement)

---

## 1. Comparison table

Real time = plays while listening. Depth figures (c) unless marked (b)/(e).

| Product | Real time | Filter family | Corner at 44.1k | Max length | Phase options | Apodizing | Adaptive | Modulator / shaper | Output | Price class |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| HQPlayer 6 Desktop/Embedded | yes (CPU+GPU) | about 70 filters: poly-sinc, gauss, ext2, xtr, sinc-S/M/Mx/L, closed-form, IIR, half-bands, polynomial | 18.4 kHz (hires) to 22.05 kHz (sinc-L), sinc-Mx 21.02 kHz (b) | 33.5M taps at 256x (sinc-L, 131,071 per input sample) | linear, minimum, intermediate | yes, many | aclean (2026-11), to "the source content" (c); a counter advises when an apodizing filter is needed | 36 SDM modulators (5th/7th order, EC, Gen7, AHM multi-level), 4 dithers + 5 shapers (LNS15) | PCM ≤1.536 MHz, SDM ≤98.304 MHz | 319 € (Desktop or Embedded), 30-min trial [sig-store] |
| Chord M Scaler / Quartet | yes (FPGA) | WTA windowed sinc | ≈22.05 kHz, >100 dB in <15 Hz (b) | 1,015,808 / 4,000,000 taps | linear (video mode asymmetric) | no | no | Gaussian dither at the lower output rates, noise shaping at 16x (b); more noise shaping in the DAC | PCM 768 kHz (dual BNC) | £3,495 (2018) / £25,000 (2026) |
| PGGB V9 | offline + Live (V9) | 2026 "precision optimized" sinc + separate HF filter | Nyquist-centred upsampling + separate HF filter | ≈50k–200k taps at 16x (2026); 100M+ earlier | linear | separate HF stage | Dynamic Filtering | 5th–25th order SDM, adaptive shapers | PCM ≤3.072 MHz, DSD64–2048 | from USD 350 |
| AuraEngine 2.4.4 | yes, and offline | Kaiser-windowed sinc; unwindowed sinc per track; hybrid phase | Nyquist, or below the measured pre-ring | 30M stored; `2·frames·L` per track (423M for 5 min at 16x) | linear with minimum-phase splices at transients | optional + adaptive | transient detector; source-adaptive apodizer | 24-bit noise-shaped TPDF; DSD 5th–9th order with look-ahead (c) | PCM ≤1.536 MHz, DSD ≤1024 | free, non-commercial |
| Roon MUSE | yes | polyphase, "mostly apodizing", slow roll-off | not published | not published | linear, minimum | yes | no | Roon's own DSD modulators | PCM, DSD | subscription |
| Audirvana | yes | SoX or r8brain | user (74–99.5 % bandwidth) | library limits | linear…minimum | user can approximate | no | library dither | PCM | commercial |
| libsoxr 32-bit / r8brain default | library | Kaiser-type windowed sinc | 20.95 kHz / 21.61 kHz (e) | per design | linear…minimum | no (early corner only) | no | — | — | open source |
| dCS (Ring DAC) | yes (hardware) | Filters 1–6, short to medium | per filter | not published | linear, asymmetric | no | no | 5-bit 2.8/3.1 MHz Ring DAC with Mapper | analogue | very high |
| EMM/Meitner | yes | MDAT2 transient-adaptive | not published | not published | linear with reduced ripple | no | transient-adaptive | 1-bit DSD1024 discrete | analogue | very high |
| Meridian / Ayre (2008–2009) | yes | apodizing minimum phase | below 22.05 kHz (null at Nyquist) | short | minimum | yes (Craven) | no | chip DAC | analogue | high |
| Wadia DigiMaster | yes | spline time-domain | droops below 20 kHz (b) | short | linear | no | no | multibit | analogue | (historic) |

## 2. Novelty audit (f, on the evidence in this folder and `../../prior-art/`)

| HQPlayer feature | First public appearance found | HQPlayer's date | Finding |
| --- | --- | --- | --- |
| Software PCM upsampling on a PC to a DAC | libDSP (2000–2005) as a toolkit; commercial players later | 1.0 in 2008 (1.1.0 posted 2009-01-06) | early, not first in principle |
| Real-time PCM→DSD on a PC | — (no earlier commercial player found) | DirectSDM 2012; "first player application to play DSD from computer" (Laako) | **plausibly first** (vendor claim; unverified) |
| Apodizing reconstruction | Craven JAES 2004; Meridian 808.2 2008; Ayre 2009 | corners below Nyquist in the FIR/IIR and poly-sinc groups by 2009–2012; he used the word by 2012-09-10 [laako-as-2012-09-10]; the manual's flag came later (minringFIR is not apodizing) | follower |
| Million-tap filters | Chord M Scaler 2018 (1,015,808); PGGB 2021 (100M+) | sinc-M 2018-09-11 (M Scaler announced July 2018, on sale autumn 2018 [hificritic-2018]) | parallel, prompted by demand ("people were asking for such number") |
| Gaussian / Bessel-like interpolation filters | textbook | gauss 2021 (prototype 2015) | standard maths, product-first in audio upsampling (unverified) |
| Polynomial / spline interpolation | Wadia patents 1988–1993 | polynomial-1/2 2011 | follower |
| GPU (CUDA) offload | — | 3.12.0 2015-12-24 | early in consumer audio (unverified first) |
| High-order SDM modulators at 256x–1024x in software | Sony/Philips DSD tools (studio); Playback Designs/EMM in hardware | 256x 2013, 512+ 2016, AHM multi-level 2024–2026 | distinctive in software until 2026; free and open rivals now reach DSD1024, multi-level AHM not matched; designs unpublished |
| Adaptive source-dependent filtering | Meitner IDAT 1993, patent US 5,388,221 (filed 1992, expired) (transient-adaptive); Wadia US 5,532,950 (filed 1994, expired), coefficients set from the signal by a neural network | apod *detector* 2021 (advice to the listener); aclean 2026-11, said to adapt to "the source content" | detector early; signal-adaptive filtering shown only for PGGB (c) and AuraEngine (open source) |
| DAC-specific corrections | — | 5.7.0 2024-04-26 | distinctive (no competitor found) |
| Patents | Chord/Watts (PWM amps), Wadia (spline), Craven/Stuart (MQA, filters) | none | HQPlayer's designs are unpublished, not patented |

## 3. Where each competitor is ahead (f)

- **Chord:** hardware integration (filter + Pulse Array + noise shaper in one FPGA clock domain), no PC needed.
- **PGGB:** arbitrary-precision arithmetic and published reconstruction-error methodology; the 2026 article is the
  clearest public statement of how filter length, window and the 20–22 kHz band interact.
- **AuraEngine:** source published (non-commercial licence); transient-adaptive phase splicing; intersample-peak handling;
  look-ahead modulators.
- **dCS / EMM / Playback Designs:** their own converters, so the modulator matches the converter; HQPlayer offers
  "DAC corrections" for a list of DACs since 5.7.0.
- **Purifi (EigenDAC, 2026):** the one vendor that publishes a probe and numbers for ripple-driven pre-echo and
  designs to ±1.5·10⁻⁷ dB ripple; it measured an apodizing DAC setting 28 dB worse in pre-echo than the same DAC's
  linear filter [purifi-preecho]. HQPlayer publishes nothing on passband ripple.
- **libsoxr / r8brain:** free, measured here at −206 to −218 dB at 8x (r8brain −175 dB at 16x unless repaired: topic 03), good enough as a filter core.

## 4. Implications for our chain (f, ranked)

1. The filter core is not where an advance lies: libsoxr/r8brain-class designs already reach −210 dB. Spend effort on the corner policy and adaptivity instead.
2. Adaptive handling of 20–22.05 kHz (detect ADC aliasing / source HF, then choose corner) ships in two products
   (PGGB, AuraEngine, 2026); for HQPlayer's aclean filters no such rule is published. A transparent, documented detector would be new in public.
3. The modulator is the least documented part of HQPlayer; the atlas shows its newest generations are *noisier*
   in-band at idle, so "newer" is not "better" by measurement. An open, measured modulator study (`../07-*`) is where
   a real advance is possible.
4. Transient-adaptive phase (AuraEngine, Meitner) is cheap to prototype offline and untested blind.
5. Specify **passband ripple** with stopband and corner: ripple sets a paired pre-echo at ripple − 6 dB (Purifi);
   an apodizing design must keep its ripple as low as its stopband or it trades visible ringing for a hidden echo.
