# What extended precision can and cannot buy a reconstruction filter

**In five lines.** A real file ends the discussion: with 24-bit words every pipeline, in any arithmetic, is −144.5 dB (dithered) to −149 dB from the original waveform, and −169 to −193 dB from the ideal interpolation of the words themselves, depending on the band edge and not on the precision. Binary64 arithmetic is at −320 to −330. A −990 dB filter
costs 3 times the taps and delay of a −310 dB one at the same edge, for nothing measurable. Three places do need more than double: *designing* deep filters, phase accumulators and recursive sums that run for hours, and test references. Everything in the running signal path that is feedforward does not.

Contents: 1 the chain of floors, and three objections · 2 what a −990 dB filter costs in taps · 3 what spends those taps better · 4 where intermediates really need more than double · 5 where they do not · 6 result

## 1. The chain of floors, and three objections

| stage | level, dB re full scale | source |
|---|---|---|
| content of real music in the transition band of a 98 % filter | about −65 (error on excerpts at full bandwidth) | salvage P100 (c) |
| 16-bit words, TPDF dither, against the waveform | −96.4 | computed here |
| best DACs, noise and distortion | about −120 | datasheet order of magnitude (f) |
| thermal noise of the analogue chain in 20 kHz, 2 V signal, 1 kΩ | −131 | √(4kTRB) = 0.57 µV rms, our arithmetic (e) |
| 24-bit words, TPDF dither, against the waveform | −144.5 | computed here |
| 24-bit words, against the ideal interpolation of the words | −169 (4,097 taps) to −193 (a million) | computed here, `scripts/words_limits.py` |
| in-band floor of a strong shaper to 24 bits at 705.6 kHz | −202 | dsp-06 |
| 7th-order modulator in binary64, in band | −210 | dsp-10 |
| **binary64 convolution** | **−310 to −330** | dsp-10, and here |
| double-double, triple-double, 168-bit | −640, −950, −1000 | here |

**Where each figure stops mattering.** −310 dB is already 100 dB under the lowest floor any later stage of our chain has. −640 and −990 can be told
apart from it only with an input that has no noise of its own. The **output** word is not the obstacle: a shaped 24-bit file at 705.6 kHz carried an in-band floor of −1050 dBFS in our test with an 84th-order shaper in 512-bit arithmetic (`how-the-figure-arises.md` §7). The **input** word is: −144.5 dB passes through whatever follows.

**What exactly is claimed, and three objections** (computed here, `scripts/words_limits.py`). The claim: for input that has been rounded to 16 or 24 bits, the error against the waveform that was rounded is that rounding noise, for every filter and arithmetic here.

1. *"Dither lets signals below the last bit survive."* True, and precision still does not help. A tone at −330 dBFS stands level with the noise of 24-bit TPDF words only after averaging 1.4·10^19 samples, 9 million years at 48 kHz. Binary64's own error is smaller than that.
2. *"Some files are wider than 24 bits."* 32-bit integers with TPDF have −192.7 dBFS. 32-bit float has an error near −153 dB **relative to the signal**: −156.8 dBFS at full scale, −175.3 at −20 dB, −215.2 at −60. Binary64 is 100 dB or more below each. Only a source computed in binary64 or wider, such as a synthesiser, comes near its limit.
3. *"Volume or equalising before the filter makes the words wide."* It lengthens the words but keeps the noise: a 24-bit file turned down 40 dB carries noise at −184.5 dBFS, still 141.5 dB under its signal. Doing that step in binary64 costs a rounding at about −320; doing it in 24 bits would cost another −144.5.

## 2. What a −990 dB filter costs in taps (Kaiser, ×16 to 705.6 kHz; computed here from dsp-02's law)

| target | D | β | 20 to 24.1 kHz | 20 to 22.05 kHz | 21 to 22.05 kHz | transition of a 1,048,560-tap filter |
|---|---|---|---|---|---|---|
| −98 dB | 6.31 | 9.9 | 1,086 | 2,172 | 4,240 | 4.2 Hz |
| −146 | 9.69 | 15.2 | 1,668 | 3,336 | 6,512 | 6.5 Hz |
| −200 | 13.54 | 21.3 | 2,331 | 4,662 | 9,101 | 9.1 Hz |
| −310 | 21.46 | 33.7 | 3,693 | 7,386 | 14,420 | 14.4 Hz |
| −640 | 45.41 | 71.3 | 7,815 | 15,629 | 30,513 | 30.6 Hz |
| **−990** | 70.92 | 111.4 | **12,205** | **24,410** | **47,656** | **47.7 Hz** |

Length grows linearly with decibels: about 13.6 dB per unit of D. At −990 dB a minimax design saves less than 1 %, because the window's 6 dB advantage is only 0.44 in D. At a fixed length, −990 dB widens the transition 3.3 times against −310; at a fixed edge it lengthens the filter, its delay and its pre-ringing by the same factor.

The window must be of the Kaiser or prolate kind. Fixed cosine-sum windows stop at their designed side lobes (HFT248D at −248 dB, dsp-01), and with β = 111 the Bessel function reaches e^111 ≈ 10^48, fine in range but needing its own precision in evaluation.

## 3. What spends those taps better

On real music the error is in the transition band, not in the stop band: −65.3 dB for his excerpts against −319.9 for the same music limited to 20 kHz (P100). For a given number of taps the useful trade is therefore a **shallower stop band and a later edge**. From the −310 dB row to the −200 dB row the transition of a million-tap filter goes from 14.4 to 9.1 Hz; from −990, 47.7 to 9.1.
Whether even that matters is topic 02's subject; the direction is clear.

## 4. Where intermediates really need more than double

1. **Filter design.** Double-precision Remez stops at about 185 dB and double-precision least squares near 150, while quadruple or MPFR arithmetic goes on; Filip's package uses 165 bits by default (`../02-fir-design-long-filters/optimal-design-methods.md`). Minimum-phase conversion through the cepstrum of a deep stop band has the same trouble. **This is the real use of extended precision in audio filters, and it is offline.**
   Building the taps is part of design: a Kaiser kernel computed all in double is good to −252 to −298 dB, one computed in 80 bits and rounded once to −331 (`the-salvaged-ladder.md` §7).
2. **Tap rounding.** A binary64 table limits the stop band to between −326 and −334 dB for a short kernel (computed here), whatever the design. This is 120 dB more than needed.
3. **Phase accumulators.** Adding a binary64 frequency modulo 1 drifts at a constant rate, because the rounding of each addition is not random (computed here, `scripts/drift.c`):

   | increment | after 1 s or so | after 1 hour at 705.6 kHz |
   |---|---|---|
   | 997 Hz / 705.6 kHz | −201 dB | **−133 dB** |
   | 10,007 Hz / 705.6 kHz | −205 dB | **−137 dB** |
   | 147/160 | exactly 0 | exactly 0 (the increment is a short binary fraction) |

   The figure is 20·log10(2π × phase error in cycles). It is a fixed frequency offset of about 10^−17 of the sample rate, inaudible, but it ruins a null test against a reference. The cure is integers: a rational ratio as a counter pair, or a 64-bit integer phase. More float bits only delay it.
4. **Recursive sums.** A running sum y += x[n] − x[n−16] in binary64 keeps every rounding error for ever: −304 dB after 10^6 samples, −243 after 10^9 (24 minutes at 705.6 kHz). Integers make it exact, which is why CIC filters are built in integers.
5. **References for tests.** A result at −330 dB can only be checked against something better. 113 bits is enough; 169 is convenient; exact integers are best.

## 5. Where they do not

- **Feedforward convolution, any length.** Errors are fresh in every block and do not add up over hours: √(log K) for an FFT, nothing for an inward sum. DC and rounding bias: with round-to-nearest-even the constant-input case is −322 dBFS in FFT form (dsp-10 §4).
- **Cascades.** m binary64 stages add their errors as powers: three stages cost 5 dB, −325 for −330. Multiplying three stop bands to reach −990 says nothing about the output, whose error is each stage's rounding.
- **The delta-sigma or noise-shaper loop.** The loop is recursive but its errors are shaped like the quantiser's where they enter after the first integrator; at the first integrator they are added to the input unshaped. How much precision the loop needs depends on its structure: at order 16 with an ideal floor of −368 dB, a direct form in 53 bits reached −265 and a cascade of
  second-order sections −350 (`how-the-figure-arises.md` §7). Either is far below what a recording can use. Binary64 gives −210 dB in band for a 7th-order loop, and even binary32 with a float-float first integrator gives −208 (dsp-10 `precision-budget.md`). The loop
  is *chaotic*, so one changed bit changes the whole output stream after a while, but not its noise: that matters for bit-exact comparison only.
- **Volume and mixing.** One more rounding at −320.

## 6. Result

Extended precision in the running convolution of 16- or 24-bit audio brings no gain that can be measured against the original waveform, nor behind a DAC: the project's binary64-class filter and the −990 dB one, both run in exact arithmetic, give the same −144.5 dB with dithered 24-bit input, to 0.1 dB. The salvaged project's −665 dB filter is a real result about *arithmetic*; the project's own scorecard calls it "ceremonial", and its author drew the same conclusion about playback. The parts to copy are the method (independent references, exact dot products, bounds that are proven) and not the word length.
