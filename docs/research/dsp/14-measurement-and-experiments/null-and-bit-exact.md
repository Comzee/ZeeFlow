# Nulls and bit-exact digital capture

1. A digital null, both versions taken before the DAC, is the strongest test we have. It costs nothing and reaches the arithmetic's own floor.
2. An analog null is limited by the DAC's noise, near −116 dBFS here, and before that by gain, delay and clock drift.
3. A null needs a dummy run: two captures of the same thing. The dummy's depth is the test's limit [waslo2008].
4. Report a null per band. A single figure is set by the worst band, usually above 21 kHz.
5. A deep null proves two versions equal. A shallow one proves nothing until its cause is found.

**Contents:** 1 Digital null · 2 What limits an analog null · 3 Procedure for an analog null · 4 DeltaWave, DiffMaker and the df-metric ·
5 Proving a path bit-exact · 6 Likely mistakes

## 1. Digital null

Both versions are arrays of the same length, rate and start. Subtract, then integrate the difference in bands: 0-20, 20-21, 21-22.05, 22.05-24.1 kHz and above
(topic 13, `evaluation-methodology.md` §2). Interpretation:

| Difference, 0-20 kHz | Meaning |
|---|---|
| exactly zero | same code, same state |
| about −300 dBFS or lower | double-precision rounding (−310 rms on the libraries topic 10 measured) |
| −200 to −290 dB | two designs with different stopband depth, both flat across the band |
| about −191 dBFS in all, −204 below 21 kHz | words rounded to 32 bits (e) |
| about −130 dBFS in all | 24-bit noise-shaped words with different dither; compare before the quantiser |
| −120 to −60 dBFS, concentrated above 20 kHz | different band edges |
| −60 dBFS or higher, spread over the band | gain or delay not aligned |

Two rules follow. Compare filters *before* the dither and shaper, or both runs' noise hides the answer. And compute the delay of
a linear-phase filter; do not estimate it.

## 2. What limits an analog null

For a sine, the residual relative to the signal is 20·log10 of the error (a), and `scripts/null_depth.py` tabulates it:

| Error | Residual |
|---|---|
| gain 0.1 / 0.01 / 0.001 dB | −39 / −59 / −79 dB |
| delay 1 µs at 1 / 10 / 20 kHz | −44 / −24 / −18 dB |
| delay 1 ns at 1 / 10 / 20 kHz | −104 / −84 / −78 dB |
| delay 10 ps at 20 kHz | −118 dB |
| clock drift 0.1 ppm over 10 s, centred, at 10 kHz | −30 dB |
| noise: R26 plus a Cosmos-class ADC, two captures | about −113 dBFS in 20 kHz |

Drift dominates. A free-running ADC and DAC differ by parts per million, so an uncorrected null of a minute of music is worthless. After
gain, delay and drift are fitted, noise is the limit. Averaging M aligned captures of each version lowers it by 10·log10(M) dB.

So an analog null can find a difference above roughly −110 dBFS. Every filter difference we care about below 20 kHz is smaller, by more than 100 dB for the long designs. An analog null of
two of our filters is therefore a test of the test, and not worth running.

## 3. Procedure for an analog null (when a DAC effect is the question)

1. Play version A, version B, then A again, from one playlist, same level, without touching anything.
2. Fit gain, delay and drift of each capture to the first by least squares. The model is
   y(t) ≈ g·x(t + d + p·t); three unknowns, iterated. On a synthetic 11 s case (0.35 ppm, 2.3 µs, −0.37 dB) this took the null from −21 to −94 dB
   relative to the signal, exactly the noise limit (`scripts/null_depth.py`).
3. Null A against A. This is the dummy run.
4. Null A against B. Only what exceeds the dummy, in some band, is a finding.
5. Keep any linear response fit switched off for the first pass. Then switch it on: what disappears was a response difference.

## 4. DeltaWave, DiffMaker and the df-metric

- **Audio DiffMaker** [waslo2008] aligns gain, delay, polarity and rate, and can remove a response difference measured with a sweep. Its author warns that
  noise or an imperfect fit leaves residue that is no finding.
- **DeltaWave** [deltawave] does the same with more views. "Level EQ", "Phase EQ" and "Non-linear drift correction" can each remove a true difference between two
  filters; leave them off first and report them. When rates differ it resamples, by default to the lower rate; resample ourselves instead. It handles one channel at a time.
- **PK metric:** a perceptually weighted error over 400 ms windows, by DeltaWave's author, who asks readers whether it is useful. No listening-test validation was found. It is a way
  to sort differences, not a threshold.
- **df-metric** [smirnoff2020]: 10·log10(1 − |r|), with r the correlation after time alignment. It is one number over all bands, and its
  validity as a quality score is the author's claim.
- For digital nulls none of these is needed: subtraction in Python is exact and leaves no hidden setting.

## 5. Proving a path bit-exact

| Method | Proves | Limit |
|---|---|---|
| Compare the received words with the words sent, on the receiver | everything up to the receiver's output buffer | not the wire to the DAC |
| Capture S/PDIF with an interface that records it unaltered, then compare | the output as a DAC sees it | S/PDIF only, normally to 192 kHz |
| RME's bit-test files: the ADI-2 Pro shows "passed" for 16, 24 or 32 bits when 400 known samples arrive intact [rme-man] | level, dither, channel order, polarity, stuck bits | needs that device; files stop at 192 kHz |
| Logic analyser on the I2S lines | clock, data and word alignment at 705.6k | needs a probe point: 32-bit words at 705.6k make a 45.2 MHz bit clock |
| The DAC's own rate display | rate only | says nothing about bits |

For our transport the first row's tap point is the receiver's call that writes to its output. That capture is not planned; the procedure is D1 in `experiment-plan.md`, for debugging.

The I2S-to-R26 link at 705.6k has no digital check from outside the DAC. Two indirect ones exist. A null of the analog output against the prediction
fails if words are damaged. The bit regression in `measuring-the-ladder.md` §4 fits only if the codes arrive as sent.

A test file must exercise what can go wrong: all 24 bits toggling, different left and right channels, full-scale of both signs, digital silence, and a
length that crosses many buffers. A 1 kHz tone passes through a chain that swaps channels.

## 6. Likely mistakes

- Comparing a file with itself through a cache. Change one bit on purpose once and see the test fail.
- A volume other than 0 dB, or the limiter still holding a reduction from an earlier track.
- Different start states of the shaper. Our host starts its dither the same way in every run; a program that seeds from a clock gives other noise each time.
- Trimming by eye. Align by correlation and check at both ends of the file.
