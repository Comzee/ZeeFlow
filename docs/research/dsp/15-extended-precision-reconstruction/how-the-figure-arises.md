# How a "−990 dB floor" can arise, and how to tell which one it is

**In five lines.** Seven kinds of experiment can print −990 dB. We ran a small version of each. Four are real statements (extended
precision, an exact test signal, a filter design figure, a noise-shaped output); three say little or nothing (a null in absolute dB, a round trip, a
logarithm clamp). None of them improves a 16- or 24-bit recording: with dithered words as input every pipeline reads −96.3 or −144.5 dB. The figure
that prompted this topic is an unconfirmed recollection, most likely of the −900.56 dB design term on the author's scorecard (§8). The methods below serve to judge any such claim.

Contents: 1 summary table · 2 (a) a true extended-precision pipeline · 3 (b) a null test in absolute dB · 4 (c) a round trip · 5 (d) a mathematically
band-limited signal · 6 (e) the measurement's own floor · 7 (f) a design figure, and (g) a noise-shaped output · 8 the figure that prompted this topic · 9 the questions · 10 other published figures of this kind

All numbers computed here: `scripts/floor_demos.py`, `scripts/ladder_replica.py`, `scripts/words_as_given.py`, `scripts/shaped_floor.py`, and from the examination `words_ladder.py`, `ladder_check.c`, `decimal50.py`, `shaper_check.c`, `words_limits.py`, each with its `.out`.

## 1. Summary

| | experiment | what we got | what it proves | about real 16/24-bit audio |
|---|---|---|---|---|
| a | three binary64 words per sample, or a 168-bit pipeline, analytic reference | −993.4 dBFS rms, −990 to −996 | the arithmetic and the filter are both right to 165 bits | nothing beyond binary64's −328 |
| b | two binary64 runs subtracted, signal at −670 dBFS | −979.6 dBFS | that the signal was tiny: −305 dB relative | nothing |
| c | ×16 up, keep every 16th sample | −∞ for every Nyquist-centred kernel, even sample-and-hold | that the kernel is zero at the other input samples | nothing about the new samples |
| d | FFT zero-padding of a periodic sum of sines | 159-bit: −960.5 rms, −990.6 per bin; 164-bit: −989.4 rms | the precision of the FFT | nothing: the "filter" is ideal only for that signal |
| e | clamp or window | `10·log10(1e-99)` = −990.0; Kaiser β = 113 window: −979 | the measuring code | nothing |
| f | stop band of a 401-tap kernel, D = 71.6 | −997.3 dB | the design, if the taps are stored at 168 bits | −334 dB once stored in binary64 |
| g | in-band noise of a **24-bit** output at 705.6 kHz, 84th-order shaper, 512-bit loop | −1049.8 dBFS | that the word length of the output is no limit | nothing: the input's own noise is far above |

## 2. (a) A true extended-precision pipeline

*Needs* words of about 168 bits everywhere (input, taps, accumulator, output, and the π, sine and Bessel routines), a window with D ≈ 71, and a reference
computed independently at higher precision. *Signature:* the floor moves **6.02 dB per bit** until it meets the filter's own error, then stops: our run went −949.4, −995.5, −1011.1 at 160,
168 and 176 bits, where the filter alone reads −1011.0.

*Four ways to do it that read about −990* (`the-salvaged-ladder.md` §4):

| arithmetic | result, dBFS rms | what limits it |
|---|---|---|
| **three binary64 words per input and output sample, wider taps and sums** | **−993.4** | rounding of the samples |
| 168 fraction bits, exact integers, 60,033 taps | −996.2 for five tones, −990.4 median of 14 signals | rounding of the samples and taps |
| 50 decimal digits, index order / outer taps first | −976.7 / −997.5 | rounding of the sum |
| any wider word, 58,817 taps | −994.7 | the filter's design |

*Proves:* that the code computes the intended sum. It is a good test of an implementation. *Does not prove:* any gain on a recording. The same filter and the same exact
arithmetic with a rounded input give −144.5 dBFS (24-bit, TPDF dither) and −96.3 (16-bit), or −149.3 and −101.1 without dither, and so does the binary64-class filter.

A fair objection is that the input words are what they are, and the filter should be judged against the ideal interpolation *of those words*.
Then there is still a floor, because the words' own rounding noise fills the band up to Nyquist, and the share of it inside the filter's transition is passed wrongly:

| filter | 16-bit TPDF words | 24-bit TPDF words | 32-bit TPDF words |
|---|---|---|---|
| 19,777 taps, against the original waveform | −96.4 | −144.5 | −192.7 |
| 19,777 taps, against the ideal interpolation of the given words | −129.1 | −176.9 | −223.8 |
| 60,019 taps (−990 dB class), same reference | −132.8 | −180.9 | −227.9 |

This second floor is set by the filter's edge, not by its depth: it falls 3 dB for each doubling of the length. For 24-bit TPDF words the examination has −169.0 dB for his 4,097 taps, −175.8 for 19,777, −178.3 for 60,033, −181.1 for 65,537 and −193.1 for a million (`scripts/words_limits.py`; the table above uses fewer outputs).
The first version gave −181 as the best possible; it is only the value of that example. No practical length brings it near binary64's −320.

## 3. (b) A null test in absolute dB

Two computations of the same thing are subtracted and the residue is given in dBFS. In binary64 the residue sits about 305 dB below **the signal**, at any level:

| signal level | residue, dBFS | relative to the signal |
|---|---|---|
| 0 dBFS | −309.2 | −305.0 |
| −120 | −431.6 | −306.9 |
| −330 | −638.9 | −304.6 |
| **−670** | **−979.6** | −304.9 |

A fade-out tail, a silent gap or the residue of an earlier null, measured in absolute dB, therefore gives any number one likes. *Tell-tale:* it moves with the level, dB for dB. A
null also proves only that two paths agree: with the same summation order in both the difference is exactly zero however wrong either is.

## 4. (c) A round trip

Upsample, take back the original instants, compare. For a kernel with its cutoff at Nyquist the result is exact by construction, for **any** window and any length:

| kernel | round trip | true error between the samples |
|---|---|---|
| sample and hold | −∞ | −5.9 dB |
| linear interpolation | −∞ | −19.1 dB |
| 16 taps per phase | −∞ | −73.3 dB |
| 256 taps per phase | −∞ | −215.7 dB |
| 256 taps per phase, cutoff 21,025 Hz | −235.7 dB | −214.8 dB |

His filter has this property and he says so (V7, P15). It is a useful design feature and no measure of quality. *Tell-tale:* an answer of the form "I got the original back". A round trip can also read −990 if a
168-bit filter scales by a gain that is not exactly 1.

## 5. (d) A mathematically band-limited or periodic test signal

For a periodic sum of bin-centred sines, zero-padding the spectrum is the *exact* interpolation, so the error is the FFT's rounding and nothing else:

| precision | rms error, dBFS | floor per bin of its 4,096-point spectrum |
|---|---|---|
| binary64 | −321.7 | −351.8 |
| 106 bits (double-double class) | −641.4 | −671.5 |
| 113 bits (binary128) | −682.8 | −712.9 |
| **159 bits (triple-double class)** | −960.5 | **−990.6** |
| **164 bits** | **−989.4** | −1019.5 |
| 169 bits (mpmath, 50 digits) | −1020.2 | −1050.3 |
| 169 bits, input rounded to 24 bits | −149.7 | −179.8 |

*Proves:* the working precision. *Does not:* anything about a finite filter, since a recording is neither periodic nor band-limited below the edge. PGGB's reconstruction-accuracy
figures rest on a test of this kind (§10). *Tell-tale:* ask for the test signal, and for the result with the same signal rounded to 24 bits.

## 6. (e) The measurement's own floor

- **Clamps.** `10·log10(x + 1e-99)` prints −990.0 for an exact zero; `20·log10(x + 1e-50)` prints −1000.0. A flat, featureless floor at a round number is this.
- **Which logarithm, which reference.** 20·log10 applied to a power gives twice the true figure: −990 would then be −495 dB, some 82 bits. A figure relative to the signal, to full scale and to one step of the output word can differ by any amount; his own scorecard shows −665.30 dBFS and −651.27 dB for one result.
- **Smallest numbers.** binary32: −897 dB (−759 with flush-to-zero); binary64: −6466; sums of squares in binary64 underflow for amplitudes under −3233 dB. None gives −990.
- **Window side lobes.** For one exact tone between bins in 400-bit arithmetic, 64 bins away: rectangular −43.7 dB, Hann −118.1, Blackman-Harris −121.8, Kaiser β = 38 −337.5,
  **Kaiser β = 113 −978.7**. With the tone exactly on a bin even the rectangular window reads −2371. So a spectrum can show −990 only with a bin-centred tone or a window designed for it, and then
  the figure may be the window's.

## 7. (f) A design figure, and (g) a noise-shaped output

The stop band of a kernel is a property of the taps, not of any audio. A Kaiser sinc with D = 71.6 and β = 112.5 has −999.4 dB by the law and −997.3 computed. Rounded to 168 fraction bits it keeps −989.8;
**rounded to binary64 it has −334.1**. Any window calculator that evaluates the Kaiser formula at high β, or multiplies the responses of three −330 dB stages (we got −1039 to −1086 at three frequencies), will print such a number while the running
filter has no such floor. *Tell-tale:* the figure comes from a formula or a frequency-response plot, and the taps are stored as doubles.

**(g) The in-band noise of a shaped output.** Noise shaping moves rounding noise out of the audio band, and nothing but stability and loop precision limits how far. By the Gerzon-Craven rule the average of log|NTF| over all frequencies cannot be negative, so with 1/16 of the band kept clean at 705.6 kHz,
going from the flat −156.6 dB to −990 costs only 55.6 dB of average rise elsewhere: total noise near −89 dBFS, all ultrasonic. We ran it (zeros spread over 0-20 kHz, simple poles, TPDF dither, 24-bit output, one tone at −6 dBFS):

| shaper | loop precision | in-band noise, dBFS | largest shaped error, dBFS |
|---|---|---|---|
| order 16 | 53 bits | −267.0 | −105.6 |
| order 16 | 113 bits | −368.5 | −105.7 |
| order 44 | 113 / 169 / 256 bits | −132.4 / −469.9 / −634.1 | about −79 |
| order 84 | 256 bits | −329.2 | −27.9 |
| **order 84** | **512 bits** | **−1049.8** | −26.4 |

So a 24-bit file can hold a −990 dB in-band floor, and here the working precision really does set the figure. **Confirmed independently, with one correction** (`scripts/shaper_check.c`, white-noise theory from the NTF beside the run):

| order | theory, 0-20 kHz | direct form | cascade of second-order sections | whole error rms |
|---|---|---|---|---|
| 16 | −368.7 | −264.8 at 53 bits, −367.9 at 113 | **−349.5 at 53 bits**, −367.9 at 113 | −117 dBFS |
| 44 | −622.4 | −626.8 from 212 bits | −626.8 at 212 | −91 |
| 84 | −1045.0 | diverges at 113, −330.9 at 256, −1040.6 from 512 | −705.5 at 113, **−1040.6 at 212** | −39 |

For a **32-bit** output subtract 48.2 dB from every theory figure and from the ultrasonic noise; the loop then needs 8 bits more. As a general guide at 705.6 kHz with a 0-20 kHz band: order 16 reaches −369 dB, 44 −622 and 84 −1045 in 24 bits, 9 to 11 dB per order. A cascade's own rounding floor lay 25 to 30 dB below 6.02 dB per bit (−350 at 53 bits, −705 at 113), so −1045 should need about 170 bits (interpolated). For a clean band of 0-24 kHz in place of 0-20, expect the floor some 1.6 dB per order higher, 25 dB at order 16 (estimate from the scaling of the zeros, not run). To *see* such a floor takes an analysis in the same width with a window or bin-centred tone whose leakage is lower still (§6).

So the hundreds of bits belong to the direct form, which is ill-conditioned when many zeros crowd near z = 1, and not to the shaper: a cascade needs 212 bits for the same −1040 dB. The −1049.8 above is one random run of the same quantity. The limits are headroom (at order 84 the ultrasonic noise is −39 dBFS rms and −27 peak) and loop structure.
*What the figure does not mean:* it holds only while those exact words are kept. Any later volume step, resampling or requantising to flat 24-bit replaces it by ordinary rounding noise, and no DAC follows it. This is how PGGB's −500 to −800 dB figures are possible (§10). *Tell-tale:* the figure is quoted "in the audible band" and comes with an output rate and a shaper or modulator order. The input's own noise, −144.5 dB for 24-bit words, passes straight through.

## 8. The figure that prompted this topic

**Unconfirmed.** "−990 dB" is our recollection; nobody has it in writing, and we may have the number wrong. We therefore do not rank explanations of it in detail (judgement, class f):

| reading | for it | what it predicts |
|---|---|---|
| **a misremembered −900.56 dB**, the "mathematical FIR approximation" on his scorecard: a design figure, case (f) | the only written figure of that size; same digits but one | nothing was ever measured at −990; the end-to-end figure is −665.30 |
| a later run with wider words, case (a) | three words per sample would read −990 to −993; 990 = 3 × 330 | the figure moves 6 dB per bit of the samples, and falls to −144.5 with 24-bit input |
| the in-band floor of his player's "Deep" shaper, case (g) | the player has one, at 705.6 and 768 kHz with 32-bit output [screens-items] | the figure holds only below 20 kHz, changes with output rate, and needs a loop far wider than binary64 (order about 80) |

**The one question:** *"Was the figure the filter's design error, the finished waveform's error, or the in-band noise of the shaped output?"* The author's scorecard keeps the first two apart, so he can answer at once.

## 9. The questions to ask about any such figure

| # | question | what the answer separates |
|---|---|---|
| 1 | How many bits, or which number type, did the samples, the taps, the accumulator and the output have? | a single binary64 word anywhere in the path rules out (a) and (d); three binary64 words, or 165 to 176 bits, point to (a) |
| 2 | What was the output compared with: the formula for the waveform, a second program, or the original samples? | (a)/(d) · (b) · (c) |
| 3 | Is it dB below full scale or below the signal, and rms, peak, or the floor of a plotted spectrum? If a spectrum, how many points and which window? | (b); rms and per-bin differ by 30 dB at 4,096 points; (e) |
| 4 | What was the input: tones from a formula at full precision, or 24-bit words? What does it read with the same input rounded to 24 bits? | everything against real audio: expect −144.5 dB with dither, −149 without |
| 5 | How many taps, what passband edge, what window β? | a −990 dB waveform error needs D ≈ 71 and β ≈ 111 to 113; about 60,000 taps at ×16 for a 98.09 % edge, or 33,554,433 with a transition of 0.8 Hz |
| 6 | Is it the waveform, the stop band, the crest timing, or the noise inside the audio band of a shaped output? | (a) · (f) · timing · (g) |
| 7 | If you add 8 bits, does it improve by 48 dB? If you add 20 % more taps instead? | the first alone moves it: arithmetic; the second alone: a filter sized for −990; neither: clamp or window |

If only one question can be asked, ask the second half of number 4.

## 10. Other published figures of this kind

| claim | source and class | our reading |
|---|---|---|
| PGGB: "64-bit limit" about −320 dB, 128-bit about −690 | vendor's page (c) [pggb-pages] | agrees with u for binary64 and binary128 |
| PGGB: audible-band floor of −360, −500, −540 and −740 dB for PCM at 64, 107, 128 and 256 bits, to −800 dB for DSD2048 | vendor's pages (c), which add that this is not the physical floor of a DAC [pggb-pages] | case (g): in-band noise of a shaped output. Their reconstruction-accuracy test is a separate one, on a band-limited sawtooth against a directly generated reference, case (d) |
| Chord's DAVE: noise shaper "will perfectly resolve a −301 dB signal" | designer on a forum, 24 December 2017 (c) [headfi-watts] | case (g) again: in-band resolution of a noise shaper, a different quantity from a filter's floor |
| foobar2000's SoX resampler: a double-double "extreme" mode | component's description (c), through dsp-10 | rounding floor near −640 for unrounded input, but its filters are designed in 64-bit precision, near −385 dB at best (inferred), so the wider sum cannot show. A vendor of another converter using the same mode describes it as "64-bit filters and extended double-double arithmetic" [poikosoft]. No effect on a 24-bit file |
| PGGB on filter length: it "chooses a filter length that keeps reconstruction error below arithmetic error"; and "Higher precision does not add information missing from the recording" | vendor's page (c) [remastero-how] | the same rule as his filters and ours; and the same limit |
| A player's author on a forum: "something like −350 dB is pretty pointless" | (d) [roon-extreme] | agrees with §2 for recorded input |
| y-cruncher, FLINT, MPFR | (a, b) `extended-precision-algorithms.md` | the arithmetic itself is routine: number theory works at millions of digits |

We found no other audio resampler that states a floor below −800 dB. The forums most likely to hold one could not be searched directly (not searched yet).
