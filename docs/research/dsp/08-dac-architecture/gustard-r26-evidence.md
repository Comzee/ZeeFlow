# The Gustard DAC-R26: what is known, what is inferred, what nobody has published

**Summary.**
1. Everything this topic concludes for the speaker DAC rests on four kinds of evidence: the manual, one laboratory's
   measurements (L7Audiolab), two teardowns and the maker's replies as users quote them. No schematic exists.
2. The ladder's **coding is unpublished**. The measurements all but exclude a plain offset-binary ladder with bit-weight
   errors of 30 ppm or more, which this topic assumed before its examination.
3. The error is level dependent: about −95 dB at full scale, at or below −116 dBFS on a −60 dBFS tone. So known-level
   shaping could win at most about 23 dB at full scale, 5 dB at −20 dBFS and nothing at −60 (§2).
4. In NOS the ladder is clocked by the **source's** I2S clock (inferred from the maker's answer, quoted by a user); with oversampling on it
   is retimed. The source's clock quality therefore matters in the mode we use.
5. The behaviour at 705.6/768k input, the response above 90 kHz, glitch and settling are not measured anywhere. Up to 90 kHz the analog
   stage acts like one pole at about 92 kHz, −0.2 dB at 20 kHz (§2). Whether NOS still bypasses the filters at 705.6/768k is disputed by owners (§3a).
6. In NOS at 48k its treble distortion is far worse than its own 1 kHz distortion and than other ladders in the same
   laboratory. That excess is dynamic; the mechanism is not known (§2).

## Contents
1. The evidence, by kind
2. What the measurements say about the ladder
3. Clocking in NOS, and the two receivers
   (3a. Does NOS bypass the filters at 705.6/768k?)
4. Assumption register
5. What would settle it

## 1. The evidence, by kind
| Statement | Kind | Source |
|---|---|---|
| NOS and DSD Direct bypass the interpolating FIR and the volume; I2S to 768k; 5 V rms XLR, 100 Ω; DR > 115 dB, THD+N ≤ 0.003 % | manual (c) | [gustard-r26-manual] |
| SINAD 95.0/96.3 dB at 0 dBFS, 1 kHz | measured (b) | [l7-r26] |
| AES17 dynamic range 116.1/116.7 dB, unweighted, −60 dBFS tone | measured (b), read from the graph | [l7-r26] |
| Linearity: about +0.1 dB at −85 dBFS, +0.45 at −100, +1 at −110, +2 at −120 | measured (b), read from the graph | [l7-r26] |
| NOS response is the hold at 48k plus a gentle roll-off: −0.2 dB at 20 kHz, −3 dB at about 90 kHz beyond the hold | measured (b), read from the graph's pixels (§2) | [l7-r26] |
| Oversampling filter at 48k: −1 dB at 0.484 fs, −3 at 0.496, −6 at 0.500, −20 at 0.515, −60 at 0.534, floor about −80 dB from 0.54 fs. A half-band type: it lets images at 24-26 kHz through | measured (b), read the same way; which of the three filters is not stated | [l7-r26] |
| 96 resistor pairs per channel, a programmable logic chip on the ladder board, a separate DSD ladder, discrete balanced output | teardown (b), by eye | [currawong-r26] |
| 352 ladder resistors, 176 per channel, each within 0.05 % | Chinese reviews with identical wording, no source given (c/d) | [r26-cn-reviews] |
| Ladder board has level shifters, op-amp references of both polarities (about ±4 V), an OPA1678 filter stage, a discrete output buffer; "normal SMD resistors not the precision resistor as dam1021"; 0 Ω parts in the ladder | second teardown (b), by eye; its photos not examined here | [asr-r26-teardown] |
| Its architecture "looks similar as Soekris DAM1021" | the same author, who owns a DAC with that module: opinion (d) | [asr-r26-teardown] |
| No correction ladder "as sophisticated as Holo's" | reviewer's opinion (d) | [currawong-r26] |
| With NOS on, an external 10 MHz clock helps "USB and LAN inputs, IIS AES coaxial optical Bluetooth does not apply"; with NOS off it helps all inputs. The same for DSD Direct | maker's e-mailed answer, quoted in full by a user (c, relayed) | [headfi-r26-p357] |
| "When nos is enabled, the IIS clock will be used in pcm" | another reply attributed to the maker, search extract only (c/d) | [headfi-r26] |
| "wouldn't send more that 16-bit there" | HQPlayer's author, on measurements he had seen (d) | [as-r26-miska] |

L7Audiolab measured with 48k-family signals over S/PDIF or AES from the analyzer, in oversampling mode except where the
graph is labelled NOS. **Nothing published covers our case: NOS, I2S, 705.6/768k.**

## 2. What the measurements say about the ladder
**Dynamic range against the ladder model.** An offset-binary ladder has a nearly constant error in dBFS whatever the
level (`r2r-ladder-dacs.md` §3): −88 dBFS for 100 ppm untrimmed. The R26's error on a −60 dBFS tone is at or below
−116 dBFS including its noise, 28 dB lower. (e)

**Linearity.** A mid-scale step of 840 LSB, the 100 ppm case, turns a −90 dBFS tone's level wrong by many dB. The R26's
curve moves by tenths of a dB there. The smooth rise at the bottom fits a small constant in-phase addition of
−127.4 dBFS (misfit 0.05 dB) better than added noise (0.16 dB). That equals a zero-crossing error of 5.6 LSB at 24 bits,
0.67 ppm of the top bit's weight. (e, `scripts/r26_ladder_class.out`)

**Which ladders could give these data.** Share of 300 random ladders per row that meet the measured error at −60 dBFS
and the linearity at −90 and −100 dBFS, and then also the full-scale error (e, same script):

| Bit-weight error, σ | Offset binary | Six-bit segmented top | Sign-magnitude |
|---|---|---|---|
| 1 ppm | 0.70, then 0.70 | 1.00, 1.00 | 1.00, 1.00 |
| 10 ppm | 0.10, 0.10 | 1.00, 1.00 | 1.00, 1.00 |
| 30 ppm | 0.04, 0.04 | 0.74, 0.74 | 1.00, 1.00 |
| 100 ppm | 0.01, 0.00 | 0.35, 0.35 | 1.00, 0.29 |
| 300 ppm | 0.00, 0.00 | 0.08, 0.03 | 1.00, 0.01 |

The model knows only random static errors, and the acceptance limits were read off graphs, so these are plausibility
figures, not probabilities. They are passes against limits: a ladder far better than the R26 passes too, and then the
full-scale error must come from elsewhere.

**Two measured ladders that do behave like offset binary.** The same laboratory measured the HiFiMan HM901R, whose board it
reads as four paralleled 23-bit ladders, and the EF400, which uses the same module family [l7-hm901r; l7-ef400]. A step
error at mid-scale adds a square wave in phase with the tone, so one number predicts both the linearity and the harmonics (e,
`scripts/treble_error_r26.out` D):

| DAC | Level error at −100 dBFS (b) | Mid-scale step it implies | Harmonics that step predicts | Measured (b) |
|---|---|---|---|---|
| HM901R | +16.5 dB | 89 ppm of the top bit | −91.7 dBFS | about −90.5, sum of the lines |
| EF400, two channels | +14.6 / +13.2 | 69 / 56 ppm | −94.0 / −95.7 | dynamic range 94.4 / 96.1 dB |
| R26 | +0.45 | 0.8 ppm | −132 | dynamic range 116-117 dB, its noise |

So the constant-error rule holds on real audio ladders, and the R26's step is about 100 times smaller. That firms up the
exclusion of a plain untrimmed offset-binary ladder. It does not choose between the readings below.

**What fits.** Sign-magnitude, a segmented top section, or trimming and compensation of the top bits: all three give an
error that falls with level. Discrete sign-magnitude audio ladders do exist (Soekris [soekris-sm]). The remark that the board
resembles Soekris' DAM1021 points the same way, and comes from someone who owns that module. It is still only a lead: references of
both polarities suit an offset-binary ladder too, and the teardown does not name the coding. (e/f)

**Parts count and tolerance.** Two counts conflict: 96 pairs (192 resistors) per channel, counted by eye in a video, and 176 per
channel in Chinese reviews. Neither is authoritative. Both divide into four ladders (24 or 22 bits), so neither reveals the coding.
The second teardown even calls the resistors ordinary, not precision parts [asr-r26-teardown]. "Within 0.05 %" cannot be the whole story (e, same script, E, plain R-2R):

| Resistors within | Offset binary: mid-scale step, median | Sign-magnitude: full-scale error, median | Share of those at −95 dB or better |
|---|---|---|---|
| 0.05 % | 273 ppm | −85 dB | 1 % |
| 0.025 % | 138 ppm | −91 dB | 14 % |
| 0.01 % | 53 ppm | −99 dB | 94 % |

The R26 shows −95 dB and 0.8 ppm. So 0.05 % is an outer limit and the parts match better, or the ladder is trimmed, corrected or
segmented. Offset binary would need trimming or correction even with 0.005 % parts.

**Full scale.** The −95 dB at 0 dBFS may be the ladder or the output stage; the published graphs do not separate them.

**What known-level shaping could win.** For a sign-magnitude ladder of 60 ppm, whose full-scale error matches the R26's,
with an analog floor of −118 dBFS and weights known to 1 ppm: −94.7 to −117.7 dB at −1 dBFS, −113.2 to −118.0 at −20,
and no change at −60 (e, `scripts/known_level_r26.py`). If the full-scale error sits in the output stage, the gain is
zero. These figures also assume that bit errors add up and that nothing dynamic is left. On the one real ladder tested
the gain at 999 Hz was 3 dB [eielsen-rsi2017], so read 23 dB as a ceiling, not a forecast.

**The treble error in NOS at 48k.** Same laboratory, analyzer and AES17 filter; THD+N as a share of the tone [l7-r26; l7-spring3;
l7-ef400; l7-osnos] (b):

| DAC, NOS, 48k | 1 kHz | 10 kHz | 20 kHz |
|---|---|---|---|
| Holo Spring 3 | 0.0003 % | 0.0004 % | 0.00095 % (−100 dB) |
| Unnamed ladder, not a Holo | 0.0014 % | 0.0004 % | 0.0009 % (−101 dB) |
| **Gustard R26** | 0.0027 % | 0.0125 % | **0.18 % (−55 dB)** |
| HiFiMan EF400 | 0.0026 % | 0.13 % | 1.05 % (−40 dB) |

The R26's lines are −70.5, −75, −58 and −86 dBrA at 4, 8, 12 and 16 kHz. **Corrected:** this page said that their sum was only 0.136 % and
that a leaked 28 kHz image made up the rest of the 0.18 %. The FFT is referred to full scale, while the tone itself is 2.64 dB down
after the hold. Referred to the tone, the lines give 0.177 %, all of it. The Spring 3 has the same image and shows no leak.

*Is the excess dynamic?* Yes, by exclusion (e, `scripts/treble_error_r26.out` A, C):
- **Not a static ladder error.** In 400 random ladders of each coding, a 20 kHz tone was at most 4.5 dB worse than a 1 kHz tone. The R26
  is 36 dB worse.
- **Not the images as such, nor their mixing in a memoryless analog stage.** An instantaneous curve applied to a staircase only gives
  another staircase, which is the static case again. Images can do this only in a stage whose error depends on speed.
- **Not the analyzer or NOS itself.** Two other NOS ladders pass the same test at −100 dB.
- **Not the S/PDIF clock.** Lines this strong need a clock error of 20 ns that repeats exactly with the signal. The raised noise *floor*
  can still be the clock (§3).
- **What is left:** switch timing, code-dependent settling, slewing or a loop that runs out of speed, in the ladder drivers, the
  reference or the output stage. The graphs cannot separate these. Hawksford notes that an amplifier close to its open-loop limits adds
  distortion during fast transitions even when it does not slew [hawksford1994, §2].

*Simple slewing does not fit.* This page said that the odd order "looks like slew". An error growing with the square of the step, set to match
at 20 kHz, predicts 0.087 % at 12.6 kHz; measured 0.007 %. Third and sixth powers miss too. The EF400 has the same curve shape,
six to ten times higher (same script, B). The mechanism is unknown.

*At low frequency* the NOS distortion is flat from 20 Hz to 1 kHz, as a static error would be. So a fixed table might still describe
the −95 dB at 1 kHz, but it cannot touch the treble excess.

*What 705.6k does to it* (e). Certain: harmonics of 20 kHz below the 35th no longer fold into the audio band. The R26's own oversampling shows
it, with the lines at −119 dB or lower. Likely: the error itself shrinks, because the largest step of a 20 kHz tone is 11 times smaller, that of a
1.4 kHz tone at 48k, where the R26 is clean. Not known: whether two-tone products such as 1 kHz from 19+20 kHz improve, since they fall
in band at any rate, and whether 15 times more switching per second costs anything. In oversampling mode the 1 kHz error is no
worse than in NOS (0.0021 against 0.0027 %), but the rate the ladder then runs at is unpublished.

**The analog roll-off, up to 90 kHz.** The NOS white-noise graph of [l7-r26], read pixel by pixel, minus the hold at 48k (b, read by us; the null reads 48.03 kHz, so the axis is right):

| kHz | 10.5 | 15.5 | 20.5 | 25.5 | 30.5 | 40.5 | 60.5 | 70.5 | 80.5 | 89.5 |
|---|---|---|---|---|---|---|---|---|---|---|
| Loss beyond the hold, dB | 0.05 | 0.05 | 0.16 | 0.22 | 0.37 | 0.74 | 1.62 | 1.92 | 2.39 | 2.95 |

One pole at about 92 kHz fits these points within 0.1 dB rms; a second-order Butterworth misses by 0.3 dB (e). So the analog stage costs **about 0.2 dB at 20 kHz**, and with
the hold at 705.6k 0.21 dB. Its phase is within 0.2° of a pure delay up to 20 kHz. **Corrected:** these pages said "almost no filtering" and "a corner well above 90 kHz", read by eye.
- A second-order section with low Q fits as well, so the slope above 90 kHz (6 or 12 dB per octave) stays unknown.
- The analyzer's own response is included. The same laboratory's Holo Spring 3 reads −0.6 dB at 20 kHz with 192k input, where the hold alone gives −0.16.
- One unit, one graph; about ±0.05 dB at 20 kHz (f).

## 3. Clocking in NOS, and the two receivers
Gustard's answer, as a user quotes it: with PCM NOS on, "The improvement provided by external clock applies to USB and LAN inputs, IIS AES
coaxial optical Bluetooth does not apply" [headfi-r26-p357]. The user says that it is about when the 10 MHz clock steers the DAC's own K2
clock synthesizer. **What it says:** in NOS the K2 does not time the I2S input. **What we infer:** the ladder then updates on the
edges of the I2S clock we send, and the receiver is part of the DAC's clock. The answer does not say this in words, nor whether a simple loop
sits in between. Some owners report hearing an external clock on I2S in NOS all the same; those are listening reports (d).
Background: [digital audio](../../digital-audio.md) §3, §5 and §9.

- **Holo Red**: its USB output is timed by the Red's own clock (c/d).
- **C19** (a Raspberry Pi CM4 receiver with an I2S-over-HDMI output): the clock is the CM4's fractional divider from 750 MHz
  ([digital audio](../../digital-audio.md) §9). The divider
  picks one of two whole numbers for each bit clock, so an edge is early or late by up to one 1.33 ns step.

What the C19's divider does to the word clock (e; derived by hand and confirmed by simulation,
`scripts/jitter_colour_and_mash.out`, B):

| | 705.6k | 768k |
|---|---|---|
| Divider | 16 + 2491/4096 | 15 + 1060/4096 |
| Extra 750 MHz cycles per 64-clock frame | 38 + 59/64 | 16 + 9/16 |
| Pattern repeats every | 64 frames, 11.025 kHz | 16 frames, 48 kHz |
| Word-clock error, rms | 0.385 ns | 0.384 ns |
| In-band error, full-scale tone at 1 / 10 / 19 kHz | −136 / −118 / −111 dB | below −259 dB (none) |
| Largest in-band line, 10 kHz tone | −119.2 dB at 1.03 kHz | none |

The rms figure sounds bad, but nearly all of it lands outside the audio band. The derivation: the error is a sawtooth
sampled once per frame; its 13th harmonic is the one that falls at 11.025 kHz (5 × 13 = 65 ≡ 1 mod 64), with a peak of
1.333 ns/(13π) ≈ 33 ps, and a sideband is π·f₀·J_peak relative to the tone.

It assumes that the ladder latches once per frame on a fixed bit-clock edge, with no loop in between. Neither is
published. Our timed-release driver can also move the fraction by one step to hold an exact average rate, which adds
slower components that this table leaves out.

**A cheap option, computed only.** With a fraction that is a multiple of 64, a frame holds a whole number of 750 MHz
cycles and the divider adds no word-clock error. For 705.6k that is 2496/4096, about 70 ppm slow, and the
simulated in-band error vanishes. The predicted gain is on lines at −119 dB, near the DAC's own noise, so it is not worth
building before a measurement shows them. (f)

[Digital audio](../../digital-audio.md) §9 gives about −87 dB for this clock as an upper bound, taking the whole jitter as if it
fell in band. With the real pattern at 705.6k it is −118 dB.

**The 20 kHz NOS floor.** In NOS the L7Audiolab floor under a 20 kHz tone at 48k is about 20 dB higher than with
oversampling. White jitter of 120-240 ps rms on the analyzer's S/PDIF clock would explain an in-band error of −100 to
−94 dB (same script, C). That fits the maker's answer, which names coaxial and AES among the inputs the K2 does not time, but does not prove it.

## 3a. Does NOS bypass the filters at 705.6/768k?
Owners contradict each other, on [one page of a Head-Fi thread](https://www.head-fi.org/threads/gustard-dac-r26-balanced-decoder-r2r-1bit-dual-native-decoding-music-bridge.963630/page-566) [headfi-r26-p566] (d, sighted, no measurement):
- The manual says that NOS sends the raw PCM to the ladder, with no exception by rate (c).
- One R26 owner reports that at 705.6/768k switching NOS "doesn't do anything" while the Fast, Mid and Slow filters can still be cycled, and that all is normal at 384k and below.
- A second owner then tried 705.6k with NOS on: clicks and a short silence when switching filters, and a change of sound "in line with the name".
- A third disagrees: at such a rate the DAC is "NOS by default". The inputs used are not stated.

If the first two are right, the audio band would hardly change: the 48k filter's shape scaled to 705.6k is flat to about 340 kHz (e; the DAC may use another table there). But our word length
and shaping would be requantised inside, and the ladder's update rate would be unknown. A check without instruments is in [`experiments-for-our-chain.md`](experiments-for-our-chain.md) §2.

## 4. Assumption register
| Assumption | Used for | If wrong |
|---|---|---|
| Codes reach the ladder unaltered in NOS at 705.6/768k (two owners' reports speak against it, §3a) | every word-length and shaper conclusion | external shaping is requantised inside |
| The ladder's coding (unknown) | shaper trade, known-level shaping, the DC-offset trick | sign-magnitude removes most of the low-level gain |
| The hold is true at 705.6/768k, as measured at 48k | hold and image figures | the R26 resamples and our rate argument changes |
| NOS uses the I2S clock directly (inferred from the maker's answer) | section 3 | the receiver's clock matters less |
| The treble excess shrinks at 705.6k and does not turn into a per-switching cost | the gain expected from E1 | less gain in two-tone tests; a lower rate could win |
| L7Audiolab's unit is typical | all figures | one unit, one laboratory |

## 5. What would settle it
One analog capture of the R26 in NOS at 705.6k settles four of the five: a −60 dBFS tone and a level sweep give the
coding, a 10 kHz tone shows the ±11.025 kHz sidebands or their absence, a noise track gives the response, and the carry
test of E4 shows whether codes pass unaltered (`experiments-for-our-chain.md`).
