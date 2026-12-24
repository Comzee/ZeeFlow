# Examination of topic 06 (dither and noise shaping)

Second reading, 2026-12-21. The topic's own text was not trusted: claims were checked against the papers, re-run scripts and three new ones.
**Status: complete.** Section 6 lists what could not be settled.

## 1. Claims found wrong or over-stated, and what was done

| # | Where | Claim | Finding | Repair |
|---|---|---|---|---|
| W1 | README thing 9, `word-length-and-the-dac.md` §3, experiments D3 | the ladder-aware shaper is "our idea", "not found in the literature", "untested on hardware" | wrong on all three: Cataltepe 1989, Andersson 2001, Arias 2005; shown in 2017 on a real 16-bit ladder DAC with its own measured levels [EF17-RSI] | new `known-level-shaper.md`; wording corrected everywhere |
| W2 | same | a gain from the static model alone as the expected one | true in a static model only. On hardware: 12 dB at 99 Hz, 3 dB at 999 Hz. The model also assumed one weight per bit, which fails on a real converter's published levels | same; ranked down in the README |
| W8 | `psychoacoustic-shapers.md` §1, `quantisation-and-dither-theory.md` §5 | 16-bit TPDF floor "−101 dBFS" | −94 dBFS re a full-scale sine, as the topic's own table says | corrected twice |
| W9 | `psychoacoustic-shapers.md` §2 | "my own contribution": least squares = linear prediction | known (De Koning-Verhelst; Ohno et al.) | reworded |
| W10 | `noise-shaping-theory-and-limits.md` | the theory credited to 1989 | Cutler 1954, Spang-Schultheiss 1962; the optimum with fed-back noise is Derpich 2008 | new §8 |

## 2. Missing subjects added
`known-level-shaper.md`; `optimal-high-rate-shapers.md`; the history and the one-parameter optimum (`noise-shaping-theory-and-limits.md` §8); cascaded requantisers and settling time
(`quantisation-and-dither-theory.md` §8). 20 sources added to `sources.md`.

## 3. Scripts
All scripts of the first version were re-run: **every output is identical, byte for byte**. New scripts:

| Script | What it answers |
|---|---|
| `optimal_ntf.py` | the three optimisation problems and their bounds |
| topic 08's `known_level_r26.py`, `bit_additivity_check.py` | what breaks the known-level shaper; the test on a real converter's levels |

Two first results of this examination were wrong and were caught before use: solutions at orders 9 and up whose total power exceeded their peak (peaks hidden between
grid points), and an assumption of 16 independent bit weights for the measured DAC.

## 4. Contradictions with other topics
- **Topic 13** first said that Adhikari et al. corrected an off-the-shelf DAC's own INL. It has since been corrected (the INL was induced; only the moving-horizon
  quantiser was measured), which this examination confirms from the paper. Its new wording, "unproven on a real ladder", goes too far the other way: [EF17-RSI] ran the plain
  known-level shaper on a real 16-bit resistor-ladder DAC with that DAC's own measured levels. "Unproven on an audio ladder, and weak at 1 kHz" is what the evidence supports.
- **Topic 08** (`r2r-ladder-dacs.md` §5) has the 2024 paper right but not the 2017 one, and plans "24 carries × 10 s": that assumes one weight per bit. It should add a superposition test
  and the 1 kHz result. Its advice, measure first and do not build yet, is confirmed.

## 5. Later additions
**From topics 08 and 13.** Each point was checked before it was taken in:
- Added from topic 08: what a 16-bit shaped word does for each ladder coding, the DAC-R26's unpublished coding, and the 23 / 5 / 0 dB model.
- Added on Adhikari 2024: 1 MHz, horizon 2, no plain shaper measured.

**Two more sources read first-hand: [LV04] and Risbo's thesis (§6.5, start of §7.6).** No conclusion was reversed.
- *Wording corrected.* The README called the dithered error "signal-independent", and other documents said "input-independent" without saying of what. It is uncorrelated, with constant mean,
  power and spectrum, but not statistically independent. The theory document already said so in its §4.1; now the rest agree.
- *Half-width dither.* [LV04 p. 211]: a narrower TPDF gives neither zero distortion nor constant noise.
- *Gerzon-Craven.* A journal statement is cited; the original's weighted form and examples are still to read.
- *Test case.* `lv04_test_case.py` redoes their idealised arithmetic (22.75 and 19.34 dB, both exact) and designs and runs an order-12 loop for the same job: 120.2 to 120.5 dB against 120.4.
  It is our filter, not theirs. `optimal_ntf.py` gained an optional sample-rate setting for this; its default is unchanged and it was not re-run.
- *A limit added.* The headroom rule 1.5‖h‖₁ is practical at 16 bits and up, not at 8.
- *Risbo.* He supports the finding that a high-order loop does not come back after overload. His minimising over the quantiser gain applies to 1-bit loops only and was not used.

**Prior-art additions (2026-12-22).** From topics 08, 13 and 07: [Gag09] and [GQM03] in the table of `known-level-shaper.md` §2, [LV02a] in `noise-shaping-theory-and-limits.md` §3. No conclusion
changes; the 2017 hardware test stays the closest prior art for our chain.

**ASR's Holo May thread, four of 17 pages (2026-12-22)** [ASR-May]. It gives no number for this topic, so `known-level-shaper.md` and the shaper documents are unchanged.
- *For topic 08:* the measured unit was a "commemorative prototype" from the maker, not a retail one (post #1). A chip designer (post #84, d) assumes that the May drives its top bits as equal steps, and gives the
  reason to do so: with 63 equal steps for the top 6 bits, a 16-bit DAC needs each step matched to about 0.1 %, not 0.0015 %. That is his guess about the May, not a finding.
- *For topic 08:* the "noise floor modulation" that HQPlayer's developer reports in posts #221-225 is about the Topping D90SE, not the May. It must not be cited as ladder evidence.
- *For topic 14:* one reader took the intermodulation-against-level plot as a sign of poor DNL; the reviewer answered with the linearity plot (posts #12-13). Neither plot gives the error per code. That needs the
  level-by-level capture of E1 and E5.

**Hawksford 1987 (2026-12-22)** [Haw87]. Placed in `known-level-shaper.md` §2 as a forerunner: the DAC is outside the loop, so its levels are neither known nor fed back. No date of first publication moves (known levels: 1989).
It is earlier support for resetting a saturated multi-level loop, and closer to our case than Risbo's 1-bit result. It is *not* prior art for our "avoidance" reading of 20 shaped bits, where bad bits are never used; its mechanism is the
opposite, using every level at random. *For topic 08:* §2.5-2.6 there treat glitch and slew. A pointer to topic 13's account of US 10,892,774 was added.

**The developer's 2020 plots (2026-12-22)** [Miska-AS20]. Read off the pixels, vendor evidence. They support the word-length advice for low-level tones on that DAC and change no conclusion. Corrected: the shaper is NS5 (file name); "at least
20 dB" is at least 16 to 18 dB as plotted, in the harmonics only; the May linearity plot on Head-Fi is Stereophile's, not a member's. *For topic 08:* the Spring 2's own 8x oversampling leaves images at about −61 dB around 352.8 kHz.

## 6. Not settled
- Whether our DAC has a static, stable error at 1 kHz: only E1 and E5 can say.
- Why the known-level shaper lost its gain at 999 Hz in 2017: the authors name dynamic effects but do not separate them.
- The optimum of P1 above order 7: no accepted solution; the P2 result bounds it from above.
- The papers in [still to read](../still-to-read.md), none of which carries a conclusion alone.
