# Word length at the DAC: 24, 20, 16 bits, R-2R ladders and what a shaper can and cannot fix

**Summary.** The useful word length is set by the DAC, not the format: delta-sigma chips reach 127-132 dB dynamic
range (about 21 bits), the best monolithic R-2R (PCM1704) 112 dB A-weighted, discrete R-2R ladders are claimed linear
to about 20 bits. Flat 24-bit TPDF is far below all of them; at 20 bits flat TPDF sits *at* the analogue floor and a
shaper buys 20-50 dB in band; at 16 bits shaping at 8x/16x is what makes the format adequate. In a static ladder model
the gain from "20-bit + shaper" (binomial, order 8) over "24-bit flat" on an R-2R with poor bottom bits is 19 dB N+D and 33 dB harmonics at
−120 dBFS, which agrees in kind with the developer's claim; but no shaper corrects mismatched *upper* bits at ordinary levels.

Contents
1. Floors in numbers: quantiser, dither, shaper, DAC, resistor noise
2. What the DAC's word length is (by architecture)
3. R-2R ladders: a static model and what it shows
4. Choosing W and the shaper, per DAC class
5. What the model leaves out

---

## 1. Floors in numbers
In-band (20 Hz-20 kHz) noise of the requantiser alone, dBFS re a full-scale sine, TPDF (error variance Δ²/4), computed
here; the 24-bit figure moves by 6.02 dB per bit:

| W | fs | flat TPDF | a −48 dB design |
|---|---|---|---|
| 24 | 44.1k | −141.9 | – |
| 24 | 705.6k | −153.9 | −202 |
| 24 | 768k | −154.3 | −202.3 |
| 20 | 705.6k | −129.9 | −178 |
| 18 | 705.6k | −117.9 | −166 |
| 16 | 705.6k | −105.8 | −154 |
| 16 | 352.8k | −102.8 | – |
| 16 | 176.4k | −99.8 | – |
| 16 | 44.1k | −93.8 (unweighted) | psychoacoustic shapers, `psychoacoustic-shapers.md` |

(Flat TPDF in 0-20 kHz: total error power Δ²/4 spread over fs/2, so the in-band part falls 3 dB per doubling of fs;
the ideal-ladder column of §3 for W = 20 at 705.6k, −129.9, confirms the table.)

What the analogue side contributes, for comparison (2 Vrms full scale):

| Source | In-band level (dBFS) | Reference |
|---|---|---|
| Thermal noise of 100 Ω / 1 kΩ / 10 kΩ, 20 kHz, 300 K | −141 / −131 / −121 | the [engineering page on dither](../../engineering/dither.md) (computed from 4kTRB) |
| Delta-sigma DAC chip, best class (e.g. PCM1792A 132 dB mono, 127 dB stereo) | −127 to −132 | [PCM1792A] |
| PCM1704 R-2R (K grade), dynamic range 112 dB A-wtd, SNR 120 dB A-wtd | −112 (−60 dBFS THD+N method) | [PCM1704] |
| Archimago's ES9038Pro chain measured with an ADC | "lowest few bits under the analogue noise floor" at 24 bits | [Archimago19] |

So (class e): a 24-bit word with flat TPDF is 20-40 dB below every converter; 20-bit flat TPDF is at the level of the
best chips; 16-bit flat TPDF is audible-range (−94 to −106).

## 2. What the DAC's word length is
- **Delta-sigma chips** (ESS, AKM, TI PCM179x): the input word (24/32 bit) goes into an on-chip interpolator and a
  multi-bit modulator; the analogue floor limits, not the word. Requantising to fewer than ~22 bits in front of them
  only adds noise. At 24 bits their analogue floor covers whatever shaping in front of them would gain.
- **Monolithic R-2R** (PCM1704: 24-bit sign-magnitude, fs up to 768 kHz, 8x96k; settling 200 ns to ±0.0003 % FSR;
  "low level linearity ±0.5 dB at −90 dB"; "true 24-bit resolution … around the critical bipolar zero point" [PCM1704]):
  the vendor's own figures (112 dB DR) put the linear range near 18.5-19 bits. HQPlayer's manual singles out NS5 for
  PCM1704 at 8x/16x [HQP-man].
- **TDA1541A** (16-bit, each channel's top bits made with "three 2-bit active dividers, operating on the dynamic
  element matching principle"; 4x or 8x input; INL 0.5 LSB typ / 1 LSB max, DNL 0.5 typ / < 1 LSB for the /N2 grade;
  settling 0.5 µs to ±1 LSB; THD+N −95 dB at 0 dB and −42 dB at −60 dB, i.e. N+D ≈ −102 dBFS; S/N 110 dB at bipolar
  zero [TDA1541A]). A genuinely 16-bit converter: HQPlayer recommends NS9 at 4x for it [HQP-man].
- **Discrete R-2R, measured** (b):
  - HoloAudio May (Level 3): going from 16- to 24-bit dithered data at −90 dBFS lowered the noise floor by 38 dB,
    "a resolution of more than 22 bits"; linearity error in NOS mode "negligible to below −120 dBFS"; undithered 24-bit
    −90.31 dBFS gives "a perfect sinewave" [Stereophile-May] (24-bit/44.1-48k data, Audio Precision).
  - Denafrips Terminator and Ares II: the same test gives ~35 dB, "close to 22 bits"; but the stepped linearity test
    showed an error "toggling between +1 dB and −1 dB with each 2.33 dB step down", which the reviewer had "never seen
    before" [Stereophile-Denafrips].
  - The May linearity plot posted on Head-Fi [HeadFi-NOS] is Stereophile's own Fig. 11, not a second measurement: error within about 0.1 dB down to −120 dBFS, −0.7 dB at −133,
    +1.5 dB at −140 (read off the plot). It follows the level of one tone and is not an error per code.
- **Discrete R-2R, guidance** (c/d): HQPlayer's developer: 20 bits for Holo is "based on measurements. Sending 24-bits
  there will just significantly increase distortion of especially low level signals" (2021) [AS-Miska21]; "Most
  other R2R DACs need lower values, 20 bits is a very very good result for R2R already", and the right value "requires
  some measurements" (2025) [Roon-289917]; his method: play a 1 kHz tone through HQPlayer at 705.6k with LNS15, volume
  −120 dB, and lower Bits until the harmonics vanish (a binary search; 2025) [Roon-261032]. A reviewer's rule of thumb:
  Bits = SINAD / 6 (e.g. 96 dB → 16 bits) [Golden-guide]. Forum: Holo's ladders use a second, FPGA-driven ladder to
  correct the first (d, unverified); "nonlinearity can also increase with higher sample rates … settling time", so a
  value right at 8x/16x may be too high at 32x (PGGB's developer, d) [HeadFi-NOS].

Readings (class f):
- The two kinds of evidence do not conflict as much as they seem. Stereophile tests at 44.1-48 kHz, where settling
  has 20 µs per sample, and its linearity sweep stops resolving near −120 to −140 dBFS; the developer's test is at
  705.6k-1.536M and looks for harmonics of a −120 dBFS tone, i.e. at the level and rate where a ladder's LSB-region
  errors and its settling show. Both are consistent with "linear to about 20 bits at 16x".
- The SINAD/6 rule converts a *full-scale* distortion figure into a word length; ladder errors that matter at low
  level are code-transition errors, which full-scale SINAD does not measure. It is a heuristic, not a measurement of
  the linear range (the developer's low-level harmonic test is the measurement).

## 3. R-2R ladders: a static model

Model (computed here): 997 Hz sine at 705.6k, 2^19 samples, coherent, Kaiser β = 30;
the word goes through a ladder whose bit k has weight 2^k + δ_k with δ_k = 2^k·r·N(0,1) (fixed per run); measured: N+D
(in band, fundamental excluded) and H2-H9, dBFS. Shapers: flat TPDF; binomial N = 5 and 8 (rms error 8 and 57 LSB). Errors of the r = 2·10⁻⁶ ladder (seed 1), MSB
first: −0.27, −0.41, −0.08 LSB of a 20-bit word.

**Part 1, 20-bit word into a 20-bit ladder with mismatched upper bits** (N+D / H2-9, dBFS):

| Level | Shaper | ideal ladder | r = 2·10⁻⁶, seed 1 | seed 2 | r = 2·10⁻⁵ |
|---|---|---|---|---|---|
| −90 | flat TPDF | −129.9 / −143.8 | −129.4 / −138.2 | −124.6 / −126.6 | −119.0 / −119.9 |
| −90 | binomial 5 | −215.1 / −261.2 | −147.1 / −151.0 | −133.7 / −137.6 | −127.1 / −131.0 |
| −90 | binomial 8 | −262.1 / −326.9 | −149.9 / −164.0 | −136.5 / −150.6 | −129.9 / −144.0 |
| −60 | all shapers | | −139.3…−140.7 | −126.0…−127.3 | −119.4…−120.7 |
| −20 | all shapers | | −140.6…−140.7 | −125.9 | −120.7 |

Readings (class e):
- With a mismatched ladder the in-band floor is set by the ladder, not the shaper: binomial 5's ideal −215 becomes −147 to
  −127. The ladder's mismatch error is a deterministic function of the code; as the signal sweeps the major-carry
  transitions it produces harmonics at the ladder's level, independent of the shaper.
- At very low levels (−90 dBFS) a shaper with a *large* out-of-band error (binomial N = 8, ±250 LSB) dithers the signal
  across many ladder transitions and averages their errors (the classic large-dither linearisation, here done by the
  shaped noise; Hawksford simulated this effect for a 4-bit DAC in 1987 [Haw87 §2.4]): 12 dB less N+D and 24 dB lower harmonics than flat TPDF (seed 2). The quieter binomial N = 5 gives 9 and 11 dB.
- Shaping does not "correct" static ladder errors at ordinary levels; at −60 and −20 dBFS every shaper gives the same
  result within 1.4 dB.

**Part 2, a 24-bit ladder whose bottom 4 bits are poor** (bits 0-3 with σ = 50 % weight errors, upper bits as above) —
the case the developer's claim is about:

| Level | Word sent | N+D | H2-9 | (ideal-ladder N+D) |
|---|---|---|---|---|
| −120 | 24-bit flat TPDF | −124.8 | −125.0 | (−154.0) |
| −120 | 20-bit flat TPDF | −127.6 | −139.2 | (−129.8) |
| −120 | **20-bit binomial 8** | **−144.0** | **−158.0** | (−262.1) |
| −90 | 24-bit flat / 20-bit binomial 8 | −130.2 / −141.7 | −131.9 / −155.6 | |
| −60 | all except binomial 8 | −127.7…−131.2 | ≈ −131.7 | |

The 20-bit shaped word is 19 dB cleaner in N+D and 33 dB in harmonics than the 24-bit TPDF word at −120 dBFS, in line
in kind with the developer's plots of a Holo Spring 2 at 1.4112 MHz: odd harmonics at −141 to −143 dB with 24-bit TPDF, none above −159 with 20-bit NS5, and the same analogue noise floor in both
[Miska-AS20] (vendor evidence; another DAC, shaper and rate than our model; numbers in `hqplayer-dithers-and-shapers.md` §1). The 19 dB in N+D would not show on that DAC, whose noise hides it. Much of it is avoidance, not
correction: the bad bits are never toggled. Plain 20-bit TPDF alone gives 14 dB less harmonics and 3 dB less N+D; the shaper removes the 20-bit floor from the band, and this one's large noise also spreads the remaining errors (part 1).

**Part 3, a shaper that knows the ladder** (a published technique: `known-level-shaper.md` has the prior art, the hardware results and what breaks it). The error fed back into
the loop is computed from the ladder's *actual* output for the chosen code, `T₀ = x − L_est(code)`, instead of
`x − code`. The ladder's static error then enters the loop as part of the quantisation error and is shaped out of the
band like it. [Topic 08](../08-dac-architecture/r2r-ladder-dacs.md) §5 has the runs (`known_level_shaping.py`, shaper (1 − z⁻¹)³, 24-bit ladders of 10 and 100 ppm):
- An ordinary shaper leaves the ladder's error as it was, −87 to −109 dBFS. With exact weights it falls to −169 to −208 dBFS. This is what "noise shaping corrects R-2R linearity errors"
  would have to mean to be literally true; an ordinary shaper does not do it (part 1).
- The benefit scales with how well the weights are known: −147 to −173 dBFS at 0.1 ppm, −127 to −134 at 1 ppm.
- Cost: the fed-back error now includes the ladder error, so the loop's peak error grows by up to ‖h‖₁ × max|ladder error|: headroom must grow accordingly.
- Requirements: the bit weights of the actual DAC, per channel, stable with temperature and time. Measuring them needs a synchronous method
  (toggle one bit in a square wave on the real chain, lock-in on the toggle frequency, long averaging); it is
  `open-questions-and-experiments.md` E5 and D3. Glitches, settling and the analogue stage are outside this model and
  are not corrected.
- **Corrected:** the first version called this "our idea" and said its use from outside a finished DAC was not found in the
  literature. It is published, and it was demonstrated in 2017 on a commercial 16-bit resistor-ladder DAC through its input words:
  +12 dB SINAD at 99 Hz, +3 dB at 999 Hz [EF17-RSI]. The static model above therefore overstates what to expect at 1 kHz.

## 4. Choosing W and the shaper (class f, recommendations to be tested by measurement)

| DAC class | W | Shaper | Why |
|---|---|---|---|
| Delta-sigma chip, 24/32-bit input | 24 (or 32) | flat TPDF | 20+ dB below the chip; a shaper only adds ultrasonic power |
| Discrete R-2R, NOS, 8x/16x input | the ladder's linear range (20 by vendor guidance; measure it) | a shaper meeting a −20…−48 dB in-band target at the lowest H∞ | §3 part 2 |
| PCM1704 at 8x | 20 (`20BIT` pin) or 24 | as above | 112 dB DR ≈ 18.6 bits |
| 16-bit multibit (TDA1541A), 4x | 16 | a weighted shaper at 4x (NS9 by HQPlayer's manual) | 16-bit flat TPDF is −100 dBFS |
| any DAC, a level below about −90 dBFS of interest and ultrasonic headroom to spare | as above | consider a large-activity shaper | §3 part 1 linearisation |
| R-2R whose bit weights can be measured | the ladder's full width | a known-level shaper (`known-level-shaper.md`) | removes static ladder error in band; on hardware so far 12 dB at 99 Hz and 3 dB at 1 kHz |

**How far a short shaped word can linearise a ladder** (topic 08, `../08-dac-architecture/r2r-ladder-dacs.md` §4b; model, medians over 12 random
ladders; class e). At 16 bits the shaper's own noise is wide enough to blur the mid-scale step of an offset-binary ladder: 9 dB less in-band error at −90 dBFS, 0.3 dB at
−60. At 20 bits the gain is 1 dB and at 24 bits nothing. A sign-magnitude ladder has no such step and gains nothing at any length. So the 16-bit advice for low-SINAD ladders
depends on the coding. That of the DAC-R26 is unpublished, and its measured 116-117 dB dynamic range all but excludes an
untrimmed offset-binary ladder of 30 ppm or worse (`../08-dac-architecture/gustard-r26-evidence.md` §2).

How to find W for a given ladder without trusting a vendor: play (through the real chain) a −90 and a −120 dBFS 997 Hz
tone at W = 24, 22, 20, 18 with the same shaper, measure N+D and harmonics with an ADC; the best W is where N+D stops
improving (`open-questions-and-experiments.md` E2).

## 5. What the model leaves out
Code-dependent glitch energy at major carries (largest at the MSB transition, mitigated in PCM1704 by sign-magnitude),
settling at 705.6k (1.42 µs per sample against PCM1704's 200 ns: fine; unknown for discrete ladders), ladder resistor
temperature drift, the I/V stage's slew and distortion under shaped ultrasonic noise (with 10 dB of noise power gain, the shaper's total error power is −131 dBFS at 24 bits, −107 dBFS at 20 bits and −83 dBFS at
16 bits, 0.3 mV on a 5 V output; whether an output stage intermodulates that into the band is a measurement question). Each can only be settled on the real DAC.
