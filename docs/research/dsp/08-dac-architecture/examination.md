# Examination of topic 08, DAC architecture

A second check of the topic's claims. Findings first, then what was changed; section F lists what stays open. Evidence classes and `[keys]` are those of `sources.md`.

## A. Wrong

| # | Claim as found | Why it is wrong | Evidence |
| --- | --- | --- | --- |
| A1 | "LNS15 puts a −60 dBFS band at 200-350 kHz" (README, zoh, r2r, jitter, experiments, measured-evidence, discrete) | The figure was computed for the binomial shaper (1−z⁻¹)^15, not for LNS15. Published plots of LNS15 differ from it: they rise by 18 dB per octave to a peak of about 16 dB near 147 kHz, where the binomial rises by 90 dB per octave to 90 dB at fs/2 | [the published curve](../../../dsp/dither-notes.md#slope-5-and-the-published-fifteenth-order-curve); the [engineering page on noise shaping](../../engineering/noise-shaping.md) for the binomial |
| A2 | The result that a 16-bit shaper cures the mid-scale step, taken as valid for every high-order shaper | It was found with (1−z⁻¹)^5, whose 7.9 LSB rms is wide enough to cover the step. A quieter shaper covers less of it | `scripts/shaper_on_ladder.py` |
| A3 | "The R26 is a 100-ppm-class offset-binary ladder and gains most from known-level shaping" | The published measurements the topic left out show 116.1 / 116.7 dB AES17 dynamic range and a smooth linearity curve. A plain untrimmed offset-binary ladder of that class would show errors near −88 dBFS on the same −60 dBFS tone | L7 graphs; `scripts/r26_ladder_class.py` |
| A4 | The jitter law's 3 dB per doubling comes from "the decorrelated part above fs/2" | It comes from holding the rms value fixed while its bandwidth fs/2 grows. At a fixed phase-noise density the in-band error does not depend on the rate | derivation; Løkken 2008 eq. 134-136 |
| A5 | Images are an intermodulation risk in the output stage as such | With a frequency-independent second-order nonlinearity the in-band tones dominate by about 60 dB. Images matter only where the stage's nonlinearity rises with frequency | derivation |
| A6 | R26 NOS 20 kHz test read as 0.18 % distortion | The products sum to about 0.136 %. The 0.18 % figure includes leakage of the 28 kHz image through the analyser filter | L7 graph |
| A7 | "AKM's EXDF makes the chip hold our samples" | True of the AK4497 as far as its datasheet says; false of the AK4191, whose EXDF mode keeps a 150 dB interpolator at 8x to 32x speed | full AK4191 datasheet |

## B. Unsupported or over-stated

- The R26's coding (offset binary, sign-magnitude, segmented) is **unpublished**. Every conclusion that rests on it is
  an assumption and must say so.
- "Our idea, untested on hardware" for the ladder-aware shaper: the principle is published and shown on hardware
  (Adhikari et al. 2024). What they measured is a 16-bit DAC re-quantised to 8 bits with an **induced** INL at 1 MHz
  with a 1 kHz tone, using moving-horizon quantisation. The plain noise shaper with INL is simulation only, and the 2025
  follow-up is simulation only. Not shown there: a ladder or a DAC's own mismatch. (An
  earlier hardware test does show those: section G.)
- "Jitter is not a reason to prefer a rate" ignores that the R26 in NOS runs on the **source's** I2S clock, by the
  maker's own reply (quoted second hand).

## C. Missing

- White against close-in phase noise; return-to-zero and semidigital reconstruction as jitter trade-offs (Løkken 2008).
- Inter-symbol interference theory: harmonics 2|e_off−e_on|/(π(k²−1)), and white noise from the shaped part.
- Published theory of large high-frequency dither against mismatch and glitches (Eielsen and Fleming 2017; Eielsen et al.
  2020), which is the mechanism behind the topic's coarse-shaper result.
- Bit weights from output measurements (Kennedy 2000), which supports experiment E4; digital correction with known
  levels (Cataltepe 1989; Frey and Loeliger 2007).
- R26 evidence in one place: measurements, teardown, clocking, and the fractional clock of the receiver that feeds it.

## D. Contradictions with neighbours

- Topic 13 said that Adhikari measured an off-the-shelf DAC's INL and ran a noise shaper on it (since corrected there); see B. Their
  2025 paper, engrXiv 4416, is read too.

## E. Computed numbers

Checked by hand and right: the −81.8 dB check, jitter formula values, slew coefficients, 0.49 µV LSB, the 840 and 265 LSB
steps, the −63 dBFS offset.

Re-run on 2026-12-21: all ten original scripts give output byte-identical to their `.out` files. The §4b table in
`r2r-ladder-dacs.md` differed from its own `.out` in seven cells, by up to 0.4 dB, and now matches it.

New scripts, all run (outputs beside them in `scripts/`):

| Script | Result |
|---|---|
| `shaper_on_ladder.py` | a fifth-order shaper at 16 bits gains 11 dB at −90 dBFS on an offset-binary ladder, 4 dB at −60; nothing at 24 bits, nor for the level on sign-magnitude |
| `r26_ladder_class.py` | 1-4 % of random offset-binary ladders at 30-100 ppm fit the R26's low-level data; all sign-magnitude ones do |
| `known_level_r26.py` | known-level shaping on such a ladder with a −118 dBFS analog floor: 23 dB at −1 dBFS, 5 dB at −20, 0 at −60 |
| `jitter_colour_and_mash.py` | same-density jitter is rate independent; the C19's divider gives −118 dB in band for a 10 kHz tone at 705.6k, nothing at 768k |

## F. What was changed, and what could not be settled

**Changed.** Every item of A to C is corrected in the topic's documents, with a note where a conclusion was withdrawn.
- New: `gustard-r26-evidence.md` and the scripts above.
- The ranking in the README is different: known-level shaping goes from "the largest gain" to "measure first", and 24-bit
  LNS15 stays because nothing measured on the R26 argues for 16 bits.
- The first shaper table in `r2r-ladder-dacs.md` §4b is kept beside a second one over many ladders.
- Found and read: the AK4191 datasheet, Galton 1995 (by OCR), part of Adams 1998.

**Not settled.**
- The R26's coding, its behaviour at 705.6/768k, its response above 90 kHz, and whether its full-scale error is the
  ladder's or the output stage's. One analog capture would answer most of this.
- That NOS uses the I2S clock is known second hand only.
- `r26_ladder_class.py` uses limits read from graphs and random static errors, so its shares are plausibility figures.
- Read only in part: Løkken's thesis, Frey and Loeliger, Kennedy, both Eielsen papers, Dunn, Takeuchi, Adams, Galton 1995.
- Found by search and not read: Hawksford JAES 1994, Risbo et al. JSSC 2011, O'Brien (Limerick 2017), Tang and Radulov
  (Eindhoven 2010). They bear on chip design, not on our chain.

**Elsewhere.** The −87 dB upper bound for the CM4 clock in [digital audio](../../digital-audio.md) §9 is −118 dB with the real
divider pattern at 705.6k.

## G. Added after the examination (2026-12-21, from topic 06; both points checked here)

- **Missed source.** This examination said that the known-level shaper had not been tested on a ladder's own error. It has:
  Eielsen and Fleming 2017 (Rev. Sci. Instrum. 88, 094702), 16-bit ladder DAC with measured levels, 93.90 to 105.8 dBc at
  99 Hz and 93.71 to 96.99 dBc at 999 Hz. Read in its Table I and method section. Cited now in `r2r-ladder-dacs.md` §5.
- **Wrong assumption left standing.** E4 planned one weight per bit. A separate script with another shaper
  (`scripts/bit_additivity_check.py`) reproduces topic 06 on the published levels: at −60 dBFS that model is 14.9 and
  20.9 dB worse than a plain shaper on the two channels. E4 now begins with an additivity test and a stop rule.

## H. JAES March 2004 (2026-12-22)

Read: Hayes, Pennock and Magrath in full; Reefman and Janssen's introduction and playback-chain section. The latter has
nothing on rise/fall error or inter-symbol interference, and mentions jitter once, without a figure.

- **Confirmed, nothing changed:** one-bit conversion is far more sensitive to jitter than multibit; dynamic element matching shapes
  mismatch error; current-output DACs suffer inter-symbol interference; a finite reference impedance gives code-dependent distortion.
- **Scope corrected:** the one-bit jitter rows hold only for a DAC that switches the bits directly. Typical chips low-pass DSD
  and re-modulate it; checked on the AK4191's block diagram (`multibit-delta-sigma-and-dem.md` §6, README item 7).
- **Corrected:** "reference noise does not limit the idle floor" ignored ultrasonic reference noise folding ultrasonic
  signal noise into the band. Negligible for our shaped PCM output (`jitter-and-error-mechanisms.md` §4).
- **Added:** switched-capacitor output filtering against jitter (§2 there), and digital switching noise through a shared chip
  (§3 there), which the topic did not mention.
- No recommendation for our chain changes.

## I. Gagnon's thesis (2026-12-22)

Read in full: chapters 4 (method), 5 (search algorithm), 8 (measurements), 9 (conclusions) and §6.8 (accuracy and time). Read in part:
§3.2 and the DAC circuit in §7.6.9. Skimmed: the rest and the appendices. The results are in `r2r-ladder-dacs.md` §5.

- **Narrowed:** we called it the closest prior art for correcting a binary-weighted DAC by its bit weights. It corrects the *ADC's
  digital output* for its DAC's errors. The known-level shaper corrects the analog output. Both use the same weight table, at different places.
- **Withdrawn:** the suggestion that its background estimation could replace E4's measurement. Without an ADC on the output it cannot run.
- **Pre-empted:** finding bit weights from the running signal, without test tones, is published (2007, 2009) for a DAC inside an ADC. This topic
  never claimed it as new. The statement in §5 that our combination was "not found" stands.
- **Limits of its evidence:** one chip, 5 bits, 1 MHz. "Continuous" was not shown in real time, because the calibration ran in Matlab. The
  74 dB target was missed; the author blames early clipping in the analog part.
- No recommendation for our chain changes; the README's headlines stand.

**For topics 06 and 14**
- **06, prior art:** Gagnon and MacEachern, ISCAS 2007, and the thesis of 2009: one weight per bit, weights found in operation, ADC side. It is in
  the line of Cataltepe 1989, not of the known-level shaper, so the 2017 hardware test remains the closest one for us.
- **06, one weight per bit:** it came within 1.1 dB of the best possible coefficients on a pure binary 5-bit DAC (64.5 against 65.6 dB). That
  does not contradict the failure on the 16-bit segmented DAC: the accuracy needed there is far higher.
- **14, bit regression (`measuring-the-ladder.md` §4):** the principle of taking bit weights from an ordinary running signal is Gagnon's. The fit
  from outside, with known codes and a choice of structures, is not in the thesis.
- **14, judge on a loud tone:** independent support. In his simulations the top bit's error hardly shows in the quiet band but costs as much SNR as the others. On
  the chip at −21 dBFS the weights with the least noise in that band were not the ones with the best SNR.
- **14, a possible extra check (untested, (f)):** in a capture, the noise in a band where the played file has no signal should fall when the
  right weights are used in the shaper. It needs no fit, so it can confirm a result; it should not be used to find the weights.

## J. Chinese and Japanese sources (2026-12-22)

**Read from the pages and graphs.** The figures for the Spring 3, EF400, HM901R, Pegasus and the unnamed ladder, with three details:
the Spring 3's 20 kHz panel was taken at −3 dBFS (0.0006 %; the sweep of frequency reads 0.00095 %); the EF400 was fed over USB, the R26 over S/PDIF;
and the R26 is 36 dB worse at 20 kHz than at 1 kHz when both are read in NOS, not 40.

**Changed.**
- **The R26 as example of static mismatch: withdrawn** (README item 5, `r2r-ladder-dacs.md` §3). Its treble excess is dynamic. A model
  bounds the static case (at most 4.5 dB, `scripts/treble_error_r26.py`).
- **"Looks like slew": withdrawn.** The curve against frequency does not follow a slew law or any simple power of the step size tried.
- **Our error:** "the 28 kHz image leaks through the filter" was wrong. The lines account for the whole 0.18 % once they are referred to the tone.
- **Our error:** images mixing in the analog stage were offered as an alternative to a dynamic cause. Without memory in that stage they are the static case.
- **Coding of the R26:** plain untrimmed offset binary is now excluded by comparison with real ladders, not only by a model. Sign-magnitude,
  segmented and trimmed remain open.
- **Parts:** two conflicting counts stated. 0.05 % resistors alone do not reach the R26's figures in plain offset-binary or sign-magnitude ladders.
- **E1 and E4:** two-tone test as the real proof, quarter points, muting trap.
- **Not used:** the Soekris resemblance, beyond a lead; it was not checked.
- Hawksford 1987 was found and read by topic 06 (`../06-dither-noise-shaping/known-level-shaper.md` §2).
- The recommendations stand: 705.6/768k, 24-bit LNS15, no known-level shaping before a measurement.

**For other topics**
- **06:** `known-level-shaper.md`: the R26's treble error is dynamic, so a level table cannot remove it; at 1 kHz its error is flat with frequency and may be static.
- **14:** `measuring-the-ladder.md` §2: the 19+20 kHz products at 48k NOS may be the DAC's dynamic fault, not the fold alone; use the HiFiMan signature as the reference for offset binary, and never take a noise floor from digital silence.

## K. Gustard's answer on clocking, and the second teardown (2026-12-22)

- The maker's answer is now read in full, as a user quotes it. It says that in NOS the external clock does not help I2S, AES, coaxial, optical or Bluetooth. That
  the I2S clock then times the ladder is our inference, and is labelled so. Class: maker's statement, relayed; before, it was a search extract.
- **Second teardown read (text only).** It calls the ladder's resistors ordinary parts, which weakens the "0.05 %" claim, and strengthens the Soekris lead a
  little. The coding stays open. Its photos were not examined.
- **Hawksford 1994**, listed in F as not read, is read in part. It supports the output stage as a candidate for the R26's treble error; no figure changes.
- No recommendation changes.
