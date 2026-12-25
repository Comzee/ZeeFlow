# Measuring the R26: rate, shaper, response, clock and bit weights

1. The R26's distortion (−95 dB) is inside the reach of any good USB interface; its noise (−116 dBFS or lower) and its ultrasonic output need a better ADC.
2. Bit weights can be fitted from any capture whose codes are known. No special carry track and no DC are needed, and two separate clocks are no obstacle (tested here).
3. The fit's first answer is the useful one: does any fixed table of code errors explain the distortion? If not, no host-side correction can work.
4. A wrong ladder structure can fit a noise file almost perfectly. Judge every fit on a loud tone too.
5. At the engine's usual volume the best possible gain is a few dB. This is an experiment for knowledge first.

**Contents:** 1 What is known · 2 Predictions · 3 Carry test · 4 Bit regression · 5 Response, images and folding · 6 Clock lines · 7 What would mislead

## 1. What is known

L7Audiolab's measurements, read from its graphs by topic 08 [l7-r26] (b): SINAD 95.0 and 96.3 dB at 5.08 V rms; dynamic range 116.1 and 116.7 dB unweighted, 116.0 and 116.8 A-weighted; harmonics of −110 to −125 dB out to 20 kHz; NOS is a true zero-order hold with a gentle
roll-off, 0.2 dB at 20 kHz and 3 dB near 90 kHz; linearity within 0.1 dB down to −85 dBFS. With a 20 kHz tone the broadband floor is 20 to 24 dB higher in NOS than in OS mode, so treble-heavy
captures at a low rate are far noisier than the dynamic-range figure suggests. Unknown: response above 90 kHz, ladder coding, whether the 95 dB is static
ladder error or the analog stage, and anything at 705.6k.

## 2. Predictions

| Test | If the model is right | If not |
|---|---|---|
| 19+20 kHz products at 1 and 18 kHz, 352.8k to 705.6k | more than 3 dB lower: the dynamic treble error shrinks with the step | same: skew, static error or the interface. Higher: a cost per switching, the lower rate wins |
| one 20 kHz tone, 48k NOS to 705.6k | the lines of up to −58 dBc vanish | they vanish by arithmetic, so this proves nothing about the DAC |
| 16-bit against 24-bit shaped words | audio band unchanged, more ultrasonic noise | ultrasonic noise mixes down: harmful shaper |
| SINAD against level | noise-limited below about −20 dBFS | static error at small signals: a ladder table is worth more than modelled |

The R26's treble excess at 48k NOS (−55 dB at 20 kHz) is dynamic, not a fixed code error (topic 08). Everything in §4 is about the part that stays the same at every frequency.

## 3. The carry test (topic 08's E4)

A small square wave straddles one major carry; its output step differs from the ideal by that carry's error. It is easy to read, but it needs the code held near ½, ¼, ⅛ of full
scale. That is DC of up to several volts at the DAC's output, or a lost offset if the output is AC-coupled. It also needs raw codes, one track per carry, and an assumption about the coding. Each carry gives only a difference, so errors add up towards the top bit.

A 10 s reading resolves about 0.03 µV of step, −173 dB of full scale peak to peak. That is one step. Solving the steps for weights doubles the errors at each carry upward: the simulated top bits come out within 0.4 ppm of full
scale, −128 dB (computed, `scripts/ladder_carry.py`). Still enough; DC and coding are the difficulty.

## 4. Bit regression (known principle, our form of it)

**What is known and what is ours.** Finding a DAC's bit weights from its ordinary running signal, without test tones, is published: Gagnon and MacEachern 2007 and Gagnon's thesis of 2009 [gagnon2009] (secondary, read by topic 08), for a 5-bit DAC inside a delta-sigma ADC, where the ADC's own output
supplies the measurement. Proposed here is the form for a finished DAC: a fit from an ordinary external capture with known codes, separate clock and unknown output filter, and the test of several ladder structures against each other.

**Idea (e).** The DAC's output is a sum: each bit's on-off waveform times its weight, through one linear output filter. The codes are known, so every bit's waveform is known. Then the weights are the
unknowns of a linear least-squares fit to an ordinary capture:

    y(t) = Σ_k w_k · (h * b_k)(t) + offset + noise

1. Play any wideband file. Obtain the exact codes sent (§7).
2. Resample the capture to the DAC's clock and align it.
3. Fit a short filter h from the intended signal to the capture. Its residual is the DAC's nonlinear error plus noise.
4. Pass each of the top ten bits' waveforms through h. Fit their weights jointly with the filter.
5. Repeat for each candidate structure: one weight per bit, offset binary; the same with separate ladders for positive and negative codes (sign-magnitude); top four or six bits as equal segments; and a smooth curve (powers of the signal) for the output stage.
   Topics 06 and 08 found one weight per bit too simple on a real 16-bit ladder's published levels, sign-magnitude and six-bit segments the best match to the R26's published figures, and offset binary nearly excluded.
6. Hold the weights and test them on two other files: a second noise file and a loud 997 Hz tone.
   For a DAC with a dynamic treble error, fit on a file whose noise stops at 2 kHz: it leaves the frequency-flat part alone (`scripts/low_band_fit.py`).
7. Fit again on a capture from the end of the session. The weights must agree within a few ppm.

Fits of this kind are established in chip testing. A 2018 method identifies a DAC's errors as a segmented model from few samples, removes the digitiser's own error, and is stated to suit binary-weighted and R-2R DACs [balestrieri2019] (secondary). No published case for an
audio DAC measured from outside was found in a short search.

**What the answer means**

| Outcome | Meaning | Consequence |
|---|---|---|
| no model lowers the residual | the error depends on transitions or time | no table can help. The project ends |
| the 63-level model of the top six bits reaches the noise | the error is static | a table can correct it, whatever its cause |
| a smooth curve alone reaches the noise | it is the output stage, not the ladder | correctable with a few numbers; ladder ideas end |
| a ladder structure reaches the noise and predicts the loud tone's harmonics | the structure is found | compact table for a level-aware shaper (06 D3, 13 P2) |
| any of these, but the weights drift | static only for minutes | not usable |

"Reaches the noise" means: down to the difference between two captures of the same file. Do not ask for a fixed improvement. With errors of the R26's size, noise allows only 7 to 20 dB in one capture.

**First synthetic test (`scripts/bit_regression.py`).** One clock, exact alignment, errors 9 to 17 dB larger than the R26's. The right structure left only noise and wrong ones 15 dB or more. That was too easy.

**Stress test (`scripts/bit_regression_robust.py`).** Errors scaled to −95 dB THD on a full-scale tone; two crystals 37 ppm apart with 1 ns of wander; unknown start and output filter; noise −115 dBFS; 0.37 s. The signal is noise riding on a loud 37 Hz tone.
Each cell: residual on the fitted file, then the loud tone's THD if the found error were removed (−95 means nothing gained).

| DAC built as | linear fit only | fitted as sign-magnitude | offset binary | 4-bit segments | 6-bit segments |
|---|---|---|---|---|---|
| sign-magnitude | −94.4 | **−114.9, −137** | −99.0, −99 | −110.4, −114 | −113.8, −102 |
| offset binary | −93.3 | −114.5, −121 | **−114.9, −140** | −114.9, −122 | −114.9, −108 |
| 4-bit segments | −97.3 | −103.5, −97 | −99.2, −95 | **−114.9, −122** | −115.0, −102 |
| 6-bit segments | −104.2 | −106.5, −95 | −105.4, −96 | −110.6, −106 | **−114.9, −116** |

| Error at −95 dB of another kind | linear fit only | sign-magnitude | 6-bit segments | smooth curve |
|---|---|---|---|---|
| smooth output-stage curve | −102.9 | −109.5 | −114.9 | **−114.9, −129** |
| charge at each switched bit (dynamic) | −93.5 | −93.6 | −94.0 | −93.6 |
| bits that interact | −96.9 | −99.3 | **−114.9, −113** | −99.2 |

What it showed:
- A clock offset of 200 ppm, 10 ns of wander, a start one sample wrong, and codes known only up to the dither cost nothing that matters. The exact dither seed is not needed.
- Noise 20 dB above the base case still gives a 17 dB better tone. Averaging ten plays gives 9 dB more.
- The signal must be loud. A file peaking at −20 dBFS fits perfectly and corrects nothing, because the top bits never move.
- A finer model absorbs a coarser truth almost to the noise and still predicts the tone badly. Prefer the structure that wins on the tone. Gagnon's chip gives independent support (b): at −21 dBFS the weights that left the least noise in the quiet band were not the ones with the
  best SNR, and in his simulations the top bit's error hardly shows in that band though it costs as much SNR as the others [gagnon2009].
- One draw of errors per case; a real ladder may be stranger.

Two things the fit cannot do. A balanced DAC has two ladders per channel and the capture sees their difference, so the weights are effective ones; that is what a shaper needs. And it gives no absolute gain.

## 5. Response, images and folding

- **Response:** no 705.6k file can be played (`experiment-plan.md` §3), so the hold's own images are the probe: a tone at f played at rate R appears at R − f and R + f with levels known from theory. 352.8k gives points at 333 to 373 kHz, 176.4k at 156 to 196 kHz.
  The ADC's own −3 dB is at 320 kHz and depends on its filter setting [e1da-adc-dm]; without a flat source, state the product of the two responses.
- **Images:** a zero-order hold at 705.6k leaves a 20 kHz tone's images at 685.6 and 725.6 kHz, −30.7 and −31.2 dBc (a). An ADC sampling at 768 kHz would place them at 82.4 and 42.4 kHz if its filter let
  them through. The Cosmos's chip stops by 96 to 115 dB from 415 kHz with its fast filters and by 81 to 83 dB from 622 kHz with its slow ones [es9822pro] (c), so a folded image would read −112 dBc or lower. Use a fast filter.
- **Two-rate check:** capture once at 768 and once at 384 kHz. A true line stays at its frequency, a folded one moves.
- **Step:** the 25 Hz square file at 176.4k, passed unchanged (`experiment-plan.md` §3). Average the edges in step. The rise shows the output filter; compare small steps with large ones for slewing.

## 6. Clock lines

Topic 08 predicts that C19's fractional divider puts lines at ±11.025 kHz and a largest in-band line of −119.2 dB at 1.03 kHz, on a 10 kHz tone at 705.6k; none at 768k. The capture needs 0.03 s, even through a $225 interface,
to show it (`fft-measurement-practice.md` §5). Compare with a streamer whose clock has no such divider, such as the Holo Audio Red. The 768k capture from a 48k-family file is the control:
the lines must vanish there.

If the lines are absent, the R26 reclocks its I2S input, against its maker's reported statement.

## 7. What would mislead

- **Codes not as assumed.** The limiter, the volume or the shaper changes them. Compute the words again with the same settings. The dither may differ (tested above); the volume and filter may not.
- **Two clocks.** ADC drift of 1 ppm over 0.4 s is 0.4 µs of slip: large. The fit must include clock offset and slow wander, as the stress test does.
- **A quiet or treble-heavy file.** The first moves too few bits, the second raises the DAC's own noise by up to 24 dB at low rates.
- **ADC distortion** shows as error that follows the signal, not the codes. Repeat at 6 dB less into the ADC.
- **Warm-up.** Do not wait for it. Repeat the first capture at the end; if the two agree within 0.05 dB the session is valid.
