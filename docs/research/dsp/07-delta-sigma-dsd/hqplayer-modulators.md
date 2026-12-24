# HQPlayer's SDM modulators: what is public, and the published ideas around it

**Summary.** HQPlayer's modulators come in eight published "generations", from the 5th/7th-order 1-bit DSD5/DSD7
through adaptive ASDM, "multi-bit encoded" AMSDM and the EC families to the 2023-2026 "hybrid multi-level" AHM families for
DSD1024 and up. The public material says what each is for, not how it works. A third-party atlas has measured the bitstreams of all but AHM from outside. This page holds that public record, then the published ideas in the
same area: Philips' Sigma-Delta Pre-Correction (2002), which cancels a loop's distortion by running it twice, and multi-level words written as one-bit groups (Hawksford 1988, Craven 1991).
Our own experiment on words written as bits (section 6) had a dither fault; `word-placement.md` has the corrected version.

## Contents
1. The published line-up and its history
2. Public statements on structure, limits and dither
3. What the names say, and what was measured from outside
4. Philips' pre-correction: running a loop twice
5. Other published ideas in this area
6. Computed here: multi-level words written out as one-bit groups
7. Open questions and how to settle them

---

## 1. The published line-up

The HQPlayer 6 Desktop manual lists the modulators with a generation number [HQP6man §SDM]:

| generation | modulators | the manual's description (abridged) |
| --- | --- | --- |
| 1 | DSD5 | rate-adaptive 5th order 1-bit |
| 2 | DSD5v2, DSD7, DSD5v2 256+fs, DSD7 256+fs | revised 5th, 7th order; "256+fs" "optimized for rates >= 10.24 MHz" |
| 3 | ASDM5, ASDM7, AMSDM7 512+fs | adaptive 5th/7th order 1-bit; AMSDM7: "special adaptive seventh order 'pseudo-multi-bit'", rates ≥ 20.48 MHz |
| 4 | DSD5EC, ASDM5EC, ASDM7EC, AMSDM7EC | "with extended compensation" |
| 5 | ASDM5ECv2, ASDM7ECv2 | "second generation … with minor improvements" |
| 6 | ASDM5ECv3, ASDM7ECv3 | third generation, minor improvements |
| 7 | ASDM5EC/ASDM7EC -ul, -light, -fast, -super (and 512+fs) | ultralight / light / "transient and load optimized" / super |
| 8 | AHM5EC4B, AHM7EC4B, AHM5EC8B, AHM7EC8B | "Fifth/Seventh order 4-bit / 8-bit hybrid modulator with extended compensation. Optimized for rates >= 40.96 MHz"; 4B "utilizes 1024x and higher output rates for improved performance with most bit-perfect D/A conversions"; 8B "bandwidth optimized to provide enough flat noise floor bandwidth for practically all hires content" |

General advice in the same manual: 5th-order modulators for DACs with simple analog filters, one switching element
or ESS Sabre chips; 7th order for multi-element arrays; "DSD*" modulators are fixed, "ASDM*" adaptive
[HQP5man; HQP6man].

Dates from the Debian changelogs of the embedded server [HQPd5-cl; HQPd6-cl] (vendor records, category (c)):
- 5.3.0 (2023-11-17): "Two new hybrid multi-level modulators for DSD1024+" (per topic 09, the experimental five-level AHM5EC5L/AHM7EC5L pair).
- 5.4.0 (2024-01-21): "New ultralight EC modulators".
- 5.10.1 (2025-01-08): "Support DAC corrections also on AHM modulators".
- 5.11.0 (2025-01-28): "Reworked EC-ul/light/super modulators for significantly improved quality", "New EC-fast
  modulators", "AHM modulator tuning"; 5.11.2 (2025-03-10): "EC-ul/light/fast/super modulator optimizations".
- 5.13.0 (2025-05-10): "Support for new AHM5EC8B/AHM7EC8B modulator".
- 6.1.0 (2026-10-04): "New AHMxEC4B modulators for DSD1024+ output rates"; "Pass modulator generation information
  to control apps".

## 2. Public statements on structure, limits and dither

- **Level and limiting.** HQPlayer 3 manual: keep volume at -3 dB or lower with PCM-to-SDM conversion; "Maximum
  modulation depth is monitored and when necessary limited to 50% as per SACD specification" [HQP3man §2.16]. The
  Scarlet Book actually sets 50 % as the 0 dB reference and allows peaks to 71.4 % (+3.1 dB) [SB2 D.2, D.3.1], so
  the stated limit is 3 dB more conservative than the format. The designer, 2025: "two different kind of
  limiters. One on the input side and another one at output side (to enforce DSD spec compliance)" [Roon-JL].
- **Dither.** "HQPlayer's ASDM7EC-ul/light/fast/super modulators are fully dithered, all errors are way below -300 dB. And
  there's also AHM7EC8B 8-bit modulator for producing 1-bit stream, which is also fully dithered" (2025-12-08) [Roon-JL]. The first four are
  1-bit modulators by their description, where full TPDF dither in LV01's sense is impossible without overload (stability doc §6). On Audiophile Style (2023-10-03) the designer adds that
  the modulators "are dithered, which also means that if you run same source data through the processing multiple
  times, you will never get same output bitstream twice" [AS-1191]: the dither differs from
  run to run, and the atlas finds the same from outside. A bit-exact comparison of two HQPlayer captures is
  therefore no test of anything; captures must be compared by spectrum.
- **AMSDM.** "instead of producing 1-bit stream it produces kind of encoded multi-bit stream. Higher the output
  rate, better it works", and it is more demanding on the DAC's analog stage [Roon-JL]. On Audiophile Style
  (2023-11-30, answering a reader's -180 dB capture that showed AMSDM7 512+fs below ASDM7ECv2) the designer:
  "Yes, AMSDM has slightly lower SNR, but it has some other advantages when running certain types of D/A
  conversion stage electronics, due to the way it operates. AHM has even lower SNR, while it can counter some
  adverse effects of the conversion stage electronics running at higher speeds." [AS-1212] So the vendor ranks
  in-band SNR ASDM-EC > AMSDM > AHM and sells AMSDM/AHM on DAC-side behaviour (category (c); no measurement of
  that behaviour was published in what we read). This matches our serialisation result: a pseudo-multi-bit
  stream pays SNR for a constrained pattern (`own-modulator-path.md`, exp8/exp10).
- **512+fs vs regular EC** (same post): at DSD512 and above, the regular EC modulators keep about 200 kHz of very
  low noise bandwidth, the "512+fs" ones trade that bandwidth for 10-20 dB more dynamic range below 100 kHz
  [AS-1212]. A reader's digital capture the same day claimed up to 40-50 dB in the top of the audio band and a
  floor set by the 24-bit source's own dither (forum measurement, category (d), method not given).
- **User reports** (category (d)): AHM7EC8B "much lighter on CPU" than ASDM7EC 512+fs, heard as "more digital,
  rougher" by one listener [AS-1490].
- **Element counts.** The designer notes ESS DACs use 64 elements, his DSC1 32 (it is "direct 1-bit, 33-level"),
  recent AKM chips 128 elements at 5.6/6.1 or 11.2/12.3 MHz [Roon-JL; DSC1-390].
- **Rate.** DSD1024 with AHM7EC8B measures better than DSD256/512 with ASDM7EC-fast on Holo DACs "on multiple
  measurements" (vendor claim, measurements not published in what we read).

## 3. What the names say, and what was measured from outside

| name part | what the manual or the designer says |
| --- | --- |
| `A` (ASDM) | "adaptive in various ways based on source signal"; the DSD* types are fixed |
| `EC` | "with extended compensation"; what is compensated is not stated |
| `AMSDM` | "pseudo-multi-bit"; "kind of encoded multi-bit stream" (§2) |
| `AHM…5L`, `…4B`, `…8B` | "hybrid multi-level"; five level, 4-bit, 8-bit |
| `256+fs`, `512+fs` | optimised for rates of at least that multiple |

From outside, the third-party atlas [sautium-atlas] finds, at DSD256: idle in-band noise 3.0 to 3.8 dB higher with EC than without it; the same noise for all four Gen7 types of one order; every 1-bit type stable on tones to −1 dBFS, and noise about
45 dB up on a 0 dBFS two-tone for ASDM5EC and ASDM7EC. The AHM types were not measured. Table: `../09-hqplayer-and-commercial-upsamplers/hqplayer-modulators-shapers-and-pipeline.md` §3.

## 4. Philips' pre-correction: running a loop twice

Reefman and Janssen introduced *Sigma-Delta Pre-Correction* (SDPC) at the 112th AES Convention in May 2002 [RJ02, preprint 5616, now read in full] and describe it again in
their 2003 overview [RJ03 §6.1.1, fig. 23, read]. With one loop written `L(·)`, input `x` and a low-pass `F`:

    y1 = L(x);   e = F * (y1 − x)        the first run's in-band error
    y  = L( x − e )                      a second, identical loop makes the output (x delayed to match F)

Both runs make the same signal-dependent distortion, so it cancels to first order; their noises add, +3 dB if uncorrelated.
They report the second harmonic removed, the third reduced to `−2α₂²u³`, about 20 dB less distortion, a noise floor 3 dB higher "as always, there is a price to pay", no loss of
stable range, and for slightly dithered high-order loops non-idealities "below -220 dB". Filtering the error, not the whole output, matters: where the filter droops, the other order would raise the treble.

**The 2002 paper goes further than the overview** [RJ02]:
- **Phase correction.** The loop's own signal transfer function turns the phase slightly above about 20 kHz in their 3rd-order loop, so the correction arrives out of phase: only 8 to 10 dB of improvement above 40 kHz. A filter `L` in
  the correction path that copies this phase raises the in-band gain from 20 dB to 35 dB on a 5th-order loop: harmonics below −185 dB undithered, below their numerical limit of −220 dB with slight dither.
- **Cascading.** Repeating the correction n times removes n harmonics.
- **Idle tones too.** A DC of 1/1024 gave a 5.5 kHz tone at −145 dB; plain SDPC lowered it to −165 dB, and rectangular dither of 0.05 with it to below −175 dB.
- **Cost:** 118 dB of signal-to-noise became 115 dB, or 114 dB with dither.

**Our error-feedback baseline does not need the filter `L`.** Its signal transfer function is exactly 1 at unit quantiser gain and differs from 1 only by `(K − 1)·NTF_K` otherwise, which is negligible in band. What limits the
correction there is the droop of the filter between the two runs.

## 5. Other published ideas in this area

- **Multi-bit ΔΣ with dynamic element matching** (data-weighted averaging, DWA): a multi-level loop drives a
  thermometer-coded array of equal elements, and a rotating pointer chooses which elements switch so that element
  mismatch errors are first-order shaped. This is how most current DAC chips work inside (ESS 64, AKM 128
  elements per [Roon-JL]); the general technique is standard textbook material (Schreier and Temes, ch. 6; not
  read here).
  Higher-order and general mismatch shaping by vector error feedback is Schreier and Zhang 1995 [SZ95, read]; our
  exp10 tries it on time slots (§6).
- **Noise-shaped segmentation** (Adams, Analog Devices, US 5,977,899 [Adams-US5977899]; [Adams05]): a low-order
  noise-shaping "splitter" turns one multi-level signal into two noise-shaped sub-words whose sum is exact. Writing
  a K-level word as K one-bit slots is the extreme case of a split.
- **A pulse-width modulator inside the noise-shaping loop** (ESS Hyperstream, as its designer describes it in a
  talk [Mallinson-RMAF11, about 46:00]; no details published): constant edge timing per period, the same structure
  as a K-slot word with fixed placement, closed in a loop (vendor claim).
- **Multi-level to two-level by symmetric redistribution** (Hawksford [Haw04 §2.2, read]): the output of a multi-level loop is made binary afterwards by moving excess
  equally to both neighbours, at the same sample rate and with no loop around it.
- **A multi-level loop, then a fixed table of symmetric words: Hawksford's 1988 paper** [Haw88, read in full]. A noise shaper with about 16 levels addresses a table of 15- to 32-bit symmetric words, spread-out words selected by computer for matching in-band response.
  Craven's table 2 [Craven-US6232899] uses centred blocks instead and feeds the words' known error back. Credit order: Hawksford 1988 for the structure and the symmetry, Craven 1991 for the block shape and the feedback. Details: `word-placement.md` §3.
- **Bit-flipping and pulse-group control** for power DACs (Magrath's thesis ch. 4-6 [M96]): constraints on the
  1-bit pattern (pulse repetition, alternation) imposed inside or after the loop, with look-ahead variants.
- **Analog FIR DACs** that read the 1-bit stream through a shift register of N taps (DSC1, 32 taps / 33 levels;
  TI PCM179x analog FIR [TI-1795]): the reverse direction, a 1-bit stream turned into N+1 levels.

The idea of words written as bits: since every DSD DAC either averages the bitstream over many elements or
re-modulates it, a 1-bit stream that is really a multi-level stream in groups of 8 loses nothing for such a DAC
and gains the multi-level loop's linearity (full TPDF dither, no 1-bit overload), provided the in-band error of
the serialisation itself is kept small. §6 measures that error.

## 6. Computed here: multi-level words written out as one-bit groups (`scripts/exp8_pseudo_multibit.py`)

**Corrected 2026-12-22:** the dither in these runs was ±1/4 step, not ±1 step as first stated, so the tables below are for a partly dithered loop.
With full dither the `H∞` 2.5 loop is unstable at DSD1024. Corrected runs, the theory and a better scheme: `word-placement.md`.

Stage 1 = an error-feedback loop with K+1 levels at fs/K, TPDF dither ±1/4 step, Butterworth poles with Legendre
zeros; serialisation = each word's count k of ones placed in K slots: **thermo** (ones first), **centred**,
**dwa** (ones start where the last word's ended). 1 kHz at A = 0.5, 20 kHz band, ideal DAC, `2^22` output samples.

| output rate | K | stage 1 | multi-level words (ideal multi-bit DAC) | 1-bit, thermo | 1-bit, centred | 1-bit, dwa |
| --- | --- | --- | --- | --- | --- | --- |
| DSD256 | 8 | 5th, H∞ 1.5 | 99.1 dB (THD -110) | 80.8 (THD -65) | 69.7 | 85.7 (THD -107) |
| DSD256 | 8 | 7th, H∞ 2.5 | 154.3 | 73.2 | 62.0 | 84.0 (THD -111) |
| DSD256 | 4 | 5th, H∞ 1.5 | 125.7 | 79.2 | 72.3 | 96.4 (THD -124) |
| DSD512 | 8 | 7th, H∞ 2.5 | 199.3 | 81.7 | 70.9 | 98.6 (THD -120) |
| DSD512 | 4 | 5th, H∞ 1.5 | 158.9 | 87.7 | 81.2 | 111.5 (THD -135) |
| DSD1024 | 8 | 7th, H∞ 2.5 | 243.9 | 90.4 (THD -77) | 79.0 | 113.1 (THD -136) |
| DSD1024 | 4 | 5th, H∞ 1.5 | 191.8 | 96.8 | 90.3 | 126.2 (THD -148) |
| DSD1024 | – | direct 1-bit 7th order, corner 400 kHz | | 253.0 | | |

Readings:
1. The multi-level words alone are excellent (the 9-level loop runs stably at `H∞ = 2.5`, 7th order, which a 1-bit
   loop cannot; see the stability doc §3). Written out as bits **without correction**, the in-band noise is set by
   the serialisation error, 85-126 dB at best (DWA), with strong odd harmonics for fixed patterns.
2. The loss shrinks by about 14 dB per doubling of the output rate (DWA: 84 → 98.6 → 113.1 dB for K = 8), roughly
   first-order shaping of the placement error, and fewer bits per word (K = 4) are 10-15 dB better. This is
   consistent with "Higher the output rate, better it works" and with a 4-bit variant meant for "1024x and higher".
3. A filter in the DAC cannot remove this error: it lies in the audio band, where any reconstruction filter is
   flat. So a usable design must either null the placement error by symmetry (palindromic words) or shape it with feedback (item 4).
4. **The placement error can be shaped** (`scripts/exp10_pattern_shaping.py`, computed here). Choosing each word's
   pattern (among all C(8,k) with the word's count k) so that the sequence of the words' first moments
   `μ_j = Σ_s (s − 3.5)(b_s − w_j)` is noise-shaped at the word rate (error feedback, NTF `(1 − z⁻¹)^q`), with the
   second moment shaped too (order q2), gives, for the 7th-order 9-level stage 1 above:

   | placement | DSD256 SNR / THD | DSD1024 SNR / THD |
   | --- | --- | --- |
   | DWA (exp8) | 84.0 / -110.6 | 113.1 / -135.7 |
   | moment shaping q = 2 | 103.8 / -123.8 | 133.7 / -152.7 |
   | slot-usage mismatch shaping, 2nd order (Schreier-Zhang style) | 89.6 / -117.4 | 131.4 / -159.4 |
   | q = 2, q2 = 1 | 117.6 / -144.8 | 160.4 / -189.3 |
   | q = 3, q2 = 1 | 124.5 / -153.0 | unstable |
   | q = 3, q2 = 2 | unstable | 179.2 / -205.9 |
   | words alone (the bound) | 154.5 | 243.9 |

   Prior art: this is mismatch shaping (Schreier and Zhang 1995 shape the usage of each unit element by vector
   error feedback [SZ95]; Adams' "noise-shaped segmentation" splits a multi-level signal into noise-shaped parts
   [Adams05]) applied to time slots, whose "errors" are known exactly (their positions). Treating the 8 slots as
   unknown elements and shaping each slot's usage (row 2) is 28-48 dB worse than shaping only the two moments that
   carry the in-band error: knowing the error structure is what pays. A greedy per-word choice gains 40-66 dB over DWA but becomes unstable at higher shaping orders; a word-level
   better answer turned out to be palindromic words with their second-moment error fed back (`word-placement.md` §6). A plain
   sample-domain error-feedback loop constrained to the word's count does not work (51-70 dB, or unstable).
5. Test for anyone with HQPlayer output: decode its AMSDM/AHM bitstream with an ideal (software) DSD-to-PCM
   decimator and compare in-band noise with its ASDM7 output at the same rate; that shows what the
   multi-bit encoding costs in band.

## 7. Open questions

1. AHM output has no third-party measurement (AMSDM7 has: −163.3 dB at DSD256). Settle: decode a capture (§6 item 5).
2. What "extended compensation" compensates for, and how AMSDM and AHM encode their levels: the maker does not say.
3. Whether AMSDM/AHM patterns help real DACs, as the vendor says. Settle: measure one DAC with ASDM7EC and AHM streams of the same music (topic 14).
