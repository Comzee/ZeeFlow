# What the salvaged project's own experiments show

**In five lines.** What the author documented is a ladder of errors against exact test waveforms: −327.5 dBFS in binary64, −401.0 with 66 × 88-bit integers, −745.0 in a 128-bit diagnostic, and a final scorecard of **−665.30 dBFS for a 33,554,433-tap filter**. We rebuilt all four and they hold. On the scorecard
the total is the rounding of the input and output samples; the filter design itself is at **−900.56 dB**. The "−990 dB" this topic began with is our recollection, written nowhere, and most likely that −900.56 misremembered. Fed 24-bit recorded words, every one of these filters has the same error, −144.5 dBFS with dither.

Contents: 1 the evidence and its limits · 2 what he built · 3 the ladder tested · 4 the final scorecard (4.1 term by term, 4.2 what −990 dB would take, 4.3 recorded words) · 5 the timing figures ·
6 recorded music: −65 dB against −320 · 7 how his coefficient banks must have been made · 8 the digit method's bound · 9 Kaiser against equiripple pre-echo · 10 against topic 10's figures ·
11 for other topics · 12 every other figure, checked · 13 what we could not test

Programs: `scripts/ladder_replica.py` (§3, 4), `scripts/fragment_tests.py` (§3 to 9), and from the examination `scorecard_check.py` (§4.1), `ladder_check.c`, `words_ladder.py`, `tap_rounding.py`, `fragments_check.py`, `decimal50.py`, `order_1m.py`, `timing_check.py`; outputs beside them.

## 1. The evidence and its limits

The original repository returned 404 on 2026-12-21. The source here is a file of 131 fragments recovered from search indexes [salvage]:
12 marked V, verbatim result snippets, and 119 marked P, text from a search tool that **may be paraphrased**. They hold no code, coefficients,
data or history. Statements below cite fragment numbers, are in our words, and are class (c), a designer's claim, unless
marked "computed here".

There are two further items [screens-items]: an AI's summary of the project page, and screens of its player and of a "final numerical scorecard". The scorecard screens look like an assistant's
rendering of two result files that we have not seen, so they too are second-hand, class (c). Where a fragment matches theory to a few dB we say so; that supports the figure, it does not verify the experiment.

## 2. What he built

- **Starting point.** Pre-echo from passband ripple in ordinary reconstruction filters, and a filter good enough to remove it on a
  Raspberry Pi 4 (P1, P2).
- **The filter.** One stage, polyphase, binary64; a sinc whose cutoff is exactly the input Nyquist frequency, times a Kaiser window
  (P14; the shipped bank has β = 36.03125, V6). With the cutoff at Nyquist the kernel is 1 at its centre and exactly 0 at every other
  input sample, so each input sample is copied to the output unchanged (V7, V8, P15). The cost is that tones very near Nyquist still leave an image in
  the transition band (P16).
- **Lengths at ×16** (P41-P43): 4,097 taps (90.7 % of Nyquist preserved), 19,777 (98.09 %), 65,537 (99.44 %), all with a stop band
  near −325 to −331 dB. The shortest design that met a −320 dB target while keeping 20 kHz at 44.1 kHz had 3,841 taps (P32).
- **A million taps bought nothing in binary64** except 126 Hz of passband: median error 1.28·10⁻¹⁷ of full scale at both 65,537 and
  1,048,577 taps (P23-P26). Adding the products from the small outer taps inwards cut the million-tap peak error from 5.09·10⁻¹⁴ to
  2.81·10⁻¹⁶ (P30). Both agree with dsp-10, which measured the same 45-50 dB from summation order alone.
- **Exact wide integers on floating-point hardware.** Inputs and coefficients are cut into 22-bit digits; each digit pair is one ordinary
  binary64 dot product on the Apple matrix unit; a bound on each coefficient column proves that every partial sum is an integer below
  2^53, hence exact (P59-P61). Three input digits × four coefficient digits = 12 dot products per phase. Cost 6.59 times his binary64
  kernel, and every one of 1,875 block deadlines met in a 20 s trial (P63).

The last item is a sound and rather elegant method. Exact integer matrix products through floating-point hardware, with the same 2^53 bound, go back to Dumas, Giorgi and Pernet [fflas], and error-free splitting of matrices to Ozaki, Ogita, Oishi and Rump [ozaki2013];
applying it to a polyphase filter on a matrix unit, with a proof per coefficient column, is his (`integer-and-transform-arithmetic.md` §3). We built a small AVX2 version with 21-bit digits: with the column bound at 2^52.94 the
recombined digits equal a GMP integer sum of the same taps bit for bit (computed here, `scripts/bench_arith.c`).

## 3. The ladder tested

**Filter lengths** (computed here, `scripts/ladder_replica.py` part 1a). The law is dsp-02's: a Nyquist-centred Kaiser sinc of N taps
has peak error `δ = 2·e^(−πD/2)/(π·√D)`, `D = N·Δf/fs`, best at β = πD/2.

| design | taps at ×16 | edge kept | D | πD/2 | law (dB) | reported (dB) |
|---|---|---|---|---|---|---|
| shortest at the −320 target | 3,841 | 90.70 % | 22.32 | 35.1 | −321.9 | −320 (target) |
| light | 4,097 | 90.70 % | 23.81 | 37.4 | −342.5 | −330.3 |
| standard | 19,777 | 98.09 % | 23.61 | 37.1 | −339.8 | −330.7 |
| long | 65,537 | 99.44 % | 23.00 | 36.13 | −331.3 | −325.4 |
| wide integer | 23,841 | 98.09 % | 28.46 | 44.7 | −406.8 | not given |
| 128-bit diagnostic | 48,417 | not given; 98.09 % assumed | 57.80 | 90.8 | −810.1 | not given |

**He used one window parameter for every length** ("a single dense Kaiser β=36.03125 bank", V6). It is the law's optimum for the 65,537-tap design to 0.3 %, and by itself it fixes the rejection at about −331 dB (D = 2β/π = 22.94). That is why his light and standard filters stop at −330 dB where the best β
for their length would give −340 to −343. The first version of this document put the 5 to 12 dB between law and report down to rounding the taps. That was wrong: with β = 36.03125 and exact taps the stop bands are −331.0, −331.3 and −331.3 dB, and rounding once to binary64 moves them to −329.9, −329.9 and −328.6 (reported −330.3, −330.7, −325.4).
Rounding costs 1 to 3 dB here (computed here, `scripts/tap_rounding.py`). The long design's −325.4 fits only if the largest rounding error and the largest ripple coincide (§7).

**His shortest filter is exactly the shortest.** All his ×16 lengths are 32r + 1, r input samples on each side. The law gives −319.3 dB at 3,809 taps and −321.9 at 3,841, the next allowed length.

**"About half the taps" (P15) is exactly right.** Centring the sinc on Nyquist lets the stop band start as far above Nyquist as the passband ends below it, so the transition is twice as wide. At the 20 kHz edge, computed at 250 bits:

| design | stop band | passband error | copies the input samples |
|---|---|---|---|
| 3,841 taps, centred on Nyquist | −319.2 dB | −319.5 | yes |
| 7,681 taps, stop band starting at Nyquist | −320.4 | −320.5 | no |
| 3,841 taps, stop band starting at Nyquist | −166.0 | −166.1 | no |

The price is P16: content between the edge and Nyquist leaves images up to the mirrored stop edge (24.1 kHz here).

**Waveform error.** The first replica compared one signal of five tones (32 outputs) with his "worst case" and found 1 to 10 dB of difference. The examination repeated it with separate code (MPFR and GMP,
own Bessel series, 14 signals including full-scale tones from 50 Hz to the band edge, 1,024 outputs each; the reference agrees between 640 and 1,000 bits to −3,809 dBFS; `scripts/ladder_check.c`):

| arithmetic, filter | reported, worst case | five tones | median signal | worst signal | filter alone, five tones |
|---|---|---|---|---|---|
| binary64, outer taps first, 19,777 | −327.5 dBFS (P64) | **−327.6** (first replica −328.4) | −322.9 | −318.9 | −354.0 |
| 66 × 88 fraction bits, exact, 23,841 | −401.0 (P65) | −407.8 (−407.8) | −407.8 | **−404.0** | −421.0 |
| the same with the sign counted in the word, 65 × 87 | | −402.2 | −402.3 | **−398.3** | |
| 128 × 128 fraction bits, 48,417 | −745.0 (P66) | −756.4 (−755.2) | −749.6 | **−747.4** | −824.4 |
| the same with the sign counted, 127 × 127 | | −751.5 | −744.3 | **−741.1** | |

His two integer figures lie between the two readings of "66-bit" and "128-bit", 2.4 to 3.9 dB from either, which is the spread one expects from an unknown set of signals. **That is the standard of agreement claimed: the same limiting
error (input rounding on the second rung, tap rounding on the third), and the level within half a bit of one reading or the other.** The binary64 rung is relative to the signal, so it depends on his levels: −327.5 as a *worst* case is
reachable only if his signals have an rms near −7 dBFS (multitones with headroom), not full-scale tones. **We find no reason to doubt the ladder.**

## 4. The final scorecard

### 4.1 Term by term

A ×16 filter of **33,554,433 taps** (2^25 + 1) from 48 to 768 kHz, over 1,647 analytic test signals; the scorecard calls it "ceremonial" [screens-items]. Beside it, the same structure built here with 6,145 taps, the same design depth, taps in 128 fraction bits, sums in 122-bit arithmetic and samples in two binary64 words, at his signal level (computed here, `scripts/scorecard_check.py`):

| term, dBFS rms | scorecard | built here | what it is |
|---|---|---|---|
| mathematical FIR approximation | **−900.56** | −924.7 | the window design, exact arithmetic |
| stored coefficients | −766.44 | −769.3 | rounding of the taps |
| effective basis recomposition | −769.57 | not modelled | unknown, see below |
| internal arithmetic | −733.92 | −733.8 | rounding of the sums |
| **input representation** | **−668.19** | −667.3 | rounding of the input samples |
| **final execution including rounding** | **−668.44** | −668.3 | rounding of the output samples |
| **total against the analytic waveform** | **−665.30** | **−664.8** | |
| relative to the signal | −651.27 | | so the signals average −14.03 dBFS rms |

**Established from the numbers.** −668.19 and −668.44 add in power to −665.30. (His caution against adding components holds in general; these two are independent roundings.) So the total is the input and output words and nothing else, with every other term 65 to 235 dB lower. This is topic 15's rule for 16- and 24-bit input again, at about 110 bits.

**Which formats (inferred).**
- *Samples.* **Not binary128:** its 113 bits give −701 at this level, and −688 even for a full-scale sine; the replica with binary128 samples totals −698.6. Two binary64 words (double-double) give −664.8 and fixed point with 109 fraction bits −664.1. Both fit; 110 bits, at −673.1 per rounding, does not. Double-double is the more natural choice.
- *Taps.* A plain 128-fraction-bit table gives −769 at our 384 taps per phase, but −732 at his 2,097,152, because the tap roundings add over the phase. His −766.44 therefore needs about 134 fraction bits, or 128-bit words scaled block by block or tap by tap.
- *Sums.* An error rather than exactly zero: this run was not the exact-integer method of §2, but wide arithmetic of some 122 bits. Our match to 0.1 dB is partly luck, since the growth with length is not modelled.
- *"Effective basis recomposition".* Not known. Rejoining digits or residues is exact and would leave no error, so a figure of −769.57 speaks against a residue transform. It may be the error of the taps as rebuilt from a smaller stored set (his banks are folded and packed, P38, P55), which would explain why it lies so near the stored-coefficient term.
- *Peak image −681.24 dBc and phase error 1.21·10⁻³⁴ rad* (−678 dB) are single-tone readings; they lie a little below the rms error, as they should when an analysis averages over many samples. Not tested.

**The design term: 33.5 million taps buy band edge, not depth.** By the Kaiser law −900.56 dB is D ≈ 64.4, β ≈ 101; allowing for how level and edge are averaged, D is 63 to 65 (the edge itself is not on the scorecard).

| taps at that depth, ×16 | band kept | below 24 kHz | delay |
|---|---|---|---|
| 53,940 | 98.09 % | 458 Hz | 0.035 s |
| 1,048,577 | 99.902 % | 23.6 Hz | 0.68 s |
| **33,554,433** | **99.9969 %** | **0.74 Hz** | **21.8 s** |

**Could it be run?** One phase has 2,097,152 taps.
- *Real time, direct:* no. 1.6·10^12 products a second per channel; plain binary64 at our in-cache 0.079 ns would need 166 µs per output, 127 times too slow, and 5 × 6 digit pairs 5 ms.
- *As a diagnostic, direct:* yes. At 5 ms per output a thousand outputs of each of 1,647 signals take 2.3 hours on one core. So the scorecard does not prove that a transform was used. With 22-bit digits each sum must also be cut into about 1,024 pieces to stay exact.
- *By exact transform:* the result needs about 242 bits, nine 30-bit primes or five 50-bit ones; some 60 to 80 ns per output if topic 10's time scales with the primes (**estimate**, not run). The taps take 537 MB at 128 bits, half that by symmetry.

### 4.2 What −990 dB would take

**The figure is unconfirmed:** we remember it, and may have the number wrong. −900.56 on the scorecard is the likely original, a design figure and not a result. An earlier draft of the examination put "three binary64 words per sample" first, because one more word would move −665.30 to −990.4 (−993.4 built, `scripts/words_ladder.py`); with the figure itself in doubt that match carries little weight.
As arithmetic it is within reach, and since 990 = 3 × 330 it amounts to three times the word of his binary64 filter. The filter must be redesigned with it, or the extra bits show nothing.

At 6.0206 dB per bit from his own 128-bit rung: `128 + (990 − 745)/6.0206 = 168.7` bits, with a filter whose own error is lower still: 60,033 taps at ×16 for the same 98.09 % edge (12,330 taps at 44.1 kHz keeping 20 kHz). Built twice:

| arithmetic at 60,033 taps | five tones, rms dBFS | median signal | worst signal |
|---|---|---|---|
| filter alone | −1014.5 | | |
| exact integers, 160 fraction bits | −949.4 | −942.8 | −939.7 |
| exact integers, 167 fraction bits | −990.9 | −984.5 | −980.3 |
| **exact integers, 168 fraction bits** | **−996.2** (first replica −995.5) | **−990.4** | −987.5 |
| exact integers, 176 fraction bits | −1014.5 (the filter is now the limit) | −1027.0 | −1000.4 |
| 165-bit floating point, outer taps first (first replica) | −999.9 | | |
| 169-bit floating point ("50 digits"), index order (first replica) | −1002.4 | | |
| **50-digit decimal arithmetic, index order / outer taps first** | **−976.7 / −997.5** | | |
| **58,817 taps, 175 or 191 fraction bits: only the filter counts** | **−994.7** | −1012.0 | −980.5 |

(`scripts/ladder_check.c`, `ladder_replica.py`, `decimal50.py`.) **So wide words reach −990 dB in two further ways that look alike from outside:** words of 168 ± 1 fraction bits (or 50 decimal digits) with a longer filter than needed, or any wider word with a
filter of about 58,800 taps (D ≈ 70), sized for the figure. His digits favour the second, weakly (his 128 is no multiple of 22 either): 22-bit digits make words of 154 or 176 bits, whose rounding floors are near −910 and −1040, not −990. The first version of this text said that "two more digits per word" would give −990 by rounding; it
would not. 

Cost: 8 × 8 = 64 digit pairs in place of 12 and 2.5 times the taps, about 88 times his binary64 kernel (inferred from his 6.59), a diagnostic run and not playback. At 3,753 taps per phase balanced 22-bit digits no longer satisfy the bound by themselves (2^53.87), so the column bound is needed, and it holds (§8).

**Which figure would need what** (inferred from his rows' own offsets, 98.09 % edge, ×16):

| if −990 dB is | words | 22-bit digits | taps, D, β |
|---|---|---|---|
| **waveform rms** | 169 bits + sign, for samples and taps | 8 × 8 = 64 pairs | 60,019, 71.6, 112.5 |
| crest timing, 54.5 dB worse than the waveform in his 128-bit row | 178 bits + sign | 9 × 9 = 81 pairs | 63,351, 75.6, 118.8 |
| the kernel's design bound alone | only the taps, about 170 bits | | 59,407, 70.9, 111.4 |

For other edges multiply the taps: about 12,200 for 20 kHz at 44.1 kHz, about 202,000 for 99.44 % of Nyquist.

### 4.3 On recorded words

**The same filter on recorded words** (exact arithmetic; expected values from theory, −20·log10 of the word's rounding error, and the measured spread over 14 signals of 1,024 outputs):

| input | expected | measured, 60,033 taps (median, spread) | 19,777 taps |
|---|---|---|---|
| 24-bit, plain rounding | −149.3 | −148.8 (−147.6 at worst) | −148.8 |
| **24-bit, TPDF dither** | **−144.5** | −144.5 (−143.8) | −144.6 |
| 16-bit, plain rounding | −101.1 | −101.3 (−99.6) | −101.3 |
| **16-bit, TPDF dither** | **−96.3** | −96.2 (−95.0) | −96.4 |

The −148.3 and −100.2 dB of the first replica were single draws of the undithered case from 32 outputs.

So the −665 dB filter would read the same as these two.

## 5. The timing figures are a different scale

His second column is the shift of a waveform crest divided by the 48 kHz sample interval, in dB. The conversions check: 6.1981·10⁻⁴⁰ s is
−690.5 dB, 14.4·10⁻²⁴ s is −363.2 dB, 1.95·10⁻¹⁸ s is −260.6 dB (computed here). The rule he uses is right: a waveform error e moves a
crest by about −e′/x″ and a point of steepest slope by −e″/x‴ (P53). Timing therefore reads worse than the waveform, by 38 to 67 dB in his rows, and flat
crests exaggerate it. Two causes set the gap: slow or weak waveforms have flat crests, and *where the error arises* matters. White rounding error at 768 kHz moves the crest of a full-scale 1 kHz tone by 64.6 dB more than its rms; error made at the input is confined below
24 kHz and moves it by only 40.5 (computed here, `scripts/fragments_check.py` 8). His binary64 rung (output and product rounding, white) shows 66.9 dB, his 66-bit rung (input rounding, band-limited) 37.8, as they should. A −990 dB **timing** figure would need roughly 178 bits (inferred). None of these times is physical: the best clocks jitter by
tens of femtoseconds, 10^25 times the 128-bit figure (order of magnitude, our judgement).

**The displacement formulas hold.** We rounded a six-sine periodic waveform to F bits, found the moved crossing, crest and steepest point by Newton's method at 500 bits, and compared with −e/x′, −e′/x″ and −e″/x‴. They agree to 1 part in 10^12 at F = 52 and better at every wider word (computed here, part 4a). The order is as he says: at F = 168 the waveform error
is −1022.5 dBFS, crossing −1017.1, crest −992.7, steepest slope −981.9.

**His "72 signed bits for the slope, 55 for the waveform" (P57) also follows.** Model: one white rounding error per output sample at 768 kHz, a sine of amplitude 0.5 at f, target −330 dB of an input sample interval. Each derivative multiplies the wideband error by up to π·768 kHz and divides by one more power of 2πf:

| fraction bits needed (add 1 for the sign) | waveform | crossing | crest | steepest slope |
|---|---|---|---|---|
| any f | 53.0 | | | |
| 20 kHz | | 52.6 | 56.1 | 60.0 |
| 5 kHz | | 54.6 | 60.1 | 66.0 |
| 2 kHz | | 56.0 | 62.7 | 70.0 |
| 1 kHz | | 57.0 | 64.7 | 73.0 |

54 signed bits for the waveform, or 55 with a second rounding of similar size at the input; 72 for a slope feature of 1 to 2 kHz. The extra 17 bits are therefore a property of differentiating out-of-band rounding noise, not of the music. Limit the error to the audio band, as any DAC filter does, and most of them go.

## 6. Recorded music: −65 dB against −320

On seven music excerpts the binary64 filter's error is **−319.9 dB when the music is first limited to 20 kHz and −65.3 dB when it is not** (P100). Both are right, and the gap is the whole meaning of "relative to an analytical reference".

- *The reference* for a band-limited signal is the one exact waveform through the samples. Below the filter's edge the filter reproduces it to its design depth, and only arithmetic is left: −320 dB.
- *Between the edge and Nyquist* a finite filter must fall from 1 to one half and leave images of up to one half above Nyquist, while the ideal sinc passes everything up to Nyquist and nothing above. The error there is of the order of the content itself. Computed from the responses: **error = energy in the transition band − 14 dB**, for each of his binary64-class lengths (−16.6 dB for the −990 dB
  design). So −65.3 dB means about −51 dB of the energy lies in the last 2 % below Nyquist (if spread evenly there). That fits his own measurement of −70 to −28 dB of energy above 20 kHz (P98).
- *More bits cannot help, and more taps help slowly.* On a music-like model spectrum: 4,097 taps −97.7 dB, 19,777 −104.9, 65,537 −110.5, a million −129.5; **the 60,019-tap −990 dB design −107.4, worse than the ordinary 65,537-tap one**, because it spends its taps on depth. With the same spectrum limited to 20 kHz all of them reach the −317 dB floor of the calculation.
- *The reference itself is uncertain at that level:* a real recording is finite, and how one continues it past its ends moved his reference by up to 4·10⁻⁶ of full scale, −108 dB (P104).

So "error against the analytic waveform" measures the arithmetic and the passband. It says nothing about the only place where these filters differ on real recordings.

Also in the fragments:

- Going from binary64 to exact 66 × 88-bit arithmetic changed eight 32-bit output codes by one step each (P69), and no 24-bit code differed
  between his short and long binary64 filters under shared dither (P36).
- His conclusion is to keep the binary64 filter for ordinary playback (P113), and that the study measures digital waveforms, not what
  can be heard or what leaves a DAC (P115). Our analysis reaches the same result independently (`what-precision-buys-a-filter.md`).

## 7. How his coefficient banks must have been made

Topic 02 found that a million-tap kernel computed in double the ordinary way is good to only about −265 dB. His banks reach −325 to −331. We built his four lengths several ways and took the spectrum of the tap errors (computed here, part 2):

| taps | sin(πk/16) in double | sine argument reduced exactly, rest double | 80-bit, each tap rounded once | the last plus the design's ripple, worst case | he reports |
|---|---|---|---|---|---|
| 4,097 | −296.5 | −298.1 | −332.7 | **−330.2** | **−330.26** |
| 19,777 | −284.7 | −295.1 | −331.4 | −328.6 | −330.68 |
| 65,537 | −275.5 | −296.1 | −331.9 | **−325.6** | **−325.36** |
| 1,048,577 | −251.5 | −296.9 | −331.3 | −325.2 | not given |

**They were computed in more than 53 bits and rounded once at the end.** No all-double construction we tried comes within 29 dB of his figures, and the rounded-once one lands on two of the three. The fragments agree: a companion bank was "directly rounded from high precision" (P38). Two details follow:
- A Nyquist-centred ×16 sinc needs only 32 sine values, sin(πk/16), so the argument problem disappears if k is reduced modulo 32. The exact zeros at the other input samples (V8) then come free; the ordinary formula leaves values near 10⁻¹⁷ there.
- **Reducing the argument is not enough for a Kaiser window.** The next limit is the rounding of the Bessel argument r = β√(1−t²): I0 grows like e^r, so a relative error u in r becomes about β·u in the window. Isolated: −297 to −299 dB at β = 36, −314 at β = 20 (part 7).

## 8. The digit method's bound

Signed 22-bit digits are at most 2^21, their products 2^42, so **2,048 products always fit** in a sum below 2^53; with 21-bit digits 8,192, with 24-bit digits 128. The largest actual column of coefficient digits gives about twice that room, because digits average half their maximum (computed here, part 3, Kaiser taps, full-range random input):

| filter | taps per phase | digit pairs | bound by count | bound by coefficient column | result against integers |
|---|---|---|---|---|---|
| 23,841 taps, 66 × 88 signed bits | 1,490 | 3 × 4 = 12 | 2^52.54 | 2^51.54, proven | identical |
| 48,417, 128 × 128 | 3,026 | 36 | 2^53.56, fails | 2^52.53, proven | identical |
| **60,019, 169 × 169 (the −990 dB case)** | 3,752 | 64 | 2^53.87, fails | **2^52.85, proven** | identical |
| 65,537, same words | 4,096 | 64 | 2^54.00 | 2^52.99, just proven | identical |
| 131,073, same words | 8,192 | 64 | 2^55.00 | 2^53.97, **not proven** | identical on this input |

His twelve products per phase (P59) are 3 × 4, as stated, and that filter would be safe even by counting. **His column bound (P60) is what carries the method on to −990 dB with the same 22-bit digits**, up to about 4,096 taps per phase; beyond that the sum must be split or the digits made smaller. The last row shows that a correct result is not a proof.

## 9. Kaiser against equiripple pre-echo

He reports 15 to 16.5 dB less pre-echo for a Kaiser design than for an equiripple one of the same peak ripple on a smooth pulse, and almost no advantage on a burst near the edge (P17, P18). Reproduced in kind (part 6; ×4, edge 21.77 kHz, our own Gaussian pulse and 20.6 kHz burst):

| peak ripple | smooth pulse, Kaiser / equiripple | burst near the edge |
|---|---|---|
| about −70 dB | −109.0 / −78.5 dB | −78.7 / −76.8 |
| about −84 dB | −106.7 / −91.6 | −93.3 / −89.8 |
| about −96 dB | −136.5 / −101.8 | −102.3 / −99.6 |

His explanation holds: an equiripple filter has the same ripple everywhere, a Kaiser filter has it near the edge, where the pulse has little energy (P19). The advantage, 15 to 35 dB here, depends on the pulse; near the edge it is 2 to 4 dB.

## 10. Against topic 10's figures

| quantity | his | topic 10 | why they agree or differ |
|---|---|---|---|
| million-tap sum, index order → outer taps first | 5.09·10⁻¹⁴ → 2.81·10⁻¹⁶ peak: −265.9 → −311.0 dBFS, 45 dB | −273.6 → −324.6 dBFS rms, 51 dB | the same effect; peaks lie 8 to 14 dB above rms |
| binary64 convolution | −327.5 dBFS, direct, outer taps first | −310 dBFS rms by FFT, −324 to −329 direct | **they agree.** His −327.5 is a worst signal of a set, ours −327.6 for one five-tone signal. His is already the final rounding of the output word; an FFT adds √(log₂K) roundings and spreads them evenly |
| cost of exactness | 6.59 times binary64 | 1.2 to 1.5 times | his is a *direct* sum, where 12 digit pairs and 1.21 times the taps mean 14.5 times the products (the matrix unit wins back 2.2). Topic 10's is a *transform*, where exactness costs three primes in place of one complex FFT, and its words are 24 × 48 bits, not 66 × 88 |
| bits needed | 66 × 88 for −330 dB timing | 37 to 39 for a convolver 20 dB under a shaper's floor | different targets: his is a floor for differentiated waveforms, topic 10's is what the chain can use |
| guarantee | exact by a column bound | exact by a range proof with 11 bits spare; for floating point only −204.5 dBFS per sample at 2^22 | the two integer proofs are the same argument |

His 66 × 88-bit filter by number-theoretic transform would need about 157 bits, six 30-bit primes, so twice topic 10's time (inferred). A direct binary64 sum of his 1,236 taps per phase costs about 98 ns per output on our CPU (0.079 ns per tap), against 21 to 26 ns for topic 10's exact transform of a million taps. **For long blocks the exact transform is cheaper than his inexact direct sum.** His
player had other needs: blocks of 667 µs (P20) on a small ARM core, where a direct sum is the natural choice.

## 11. For other topics

*Topic 02 (filter design).*
- The length frontier, 3,841 taps at −320 dB and 4,097 at −330 dB for 20 kHz at 44.1 kHz, agrees with the theorem: the Kaiser law gives 3,817 and 3,941. 19,777 and 65,537 taps are the law's 19,185 and 65,261 for −330 dB at 98.09 and 99.44 %. β = πD/2 is confirmed by β = 36.03125.
- **Correction to an inference there** (taken in by topic 02 since): "a double-precision kernel with an exactly reduced argument should reach −318 dB" holds for the cosine-sum window it was derived from. For a Kaiser window we built it: −295 to −298 dB at β = 36 to 37, limited by the Bessel argument. The advice to use 80 bits and round once stands, and is confirmed at −331 to −333 dB.
- The right-sized candidate, 12,207 taps at −260 dB, has its stop band start at Nyquist. The same depth and 21 kHz edge centred on Nyquist takes about **6,100 taps** and copies the input samples exactly; the cost is images of whatever lies between 21.0 and 22.05 kHz, up to 23.1 kHz. Topic 02 has since listed it as C1N.

*Topics 04 and 05 (time domain, audibility).* §9: at equal ripple a Kaiser filter's broadband pre-echo is well below an equiripple filter's on pulses with little energy near the edge. He also reports a two-stage Kaiser filter with 66.6 dB less pre-echo than an equiripple one meeting the same specification (P91), and that minimum phase left residue on *both* sides of the pulse (P96). Neither was tested here.

*Topic 10 (numerics).* §10. New for it: the digit-split direct convolution as a second exact method, with its bound and a −990 dB case.

*Topics 03 and 12 (converters).* He recovered two FIR stages from SoX VHQ at about −181 dB passband error and −181 dB leakage, and −177.7 dB on 20 kHz-limited music (P103). Topic 03 has the same from the source code and by its own measurement: 180.6 dB design, −181 dB worst image. On full-band music SoX gave −43.9 dB (P101), from its 91 % passband edge.

## 12. Every other figure, checked

R: reproduced by computation. C: consistent with theory or with the other fragments. P: plausible, conditions unknown. (`scripts/fragments_check.py`, `order_1m.py`, `timing_check.py`, `tap_rounding.py`)

| fragment | figure | result | the computation |
|---|---|---|---|
| P15 | "about half the taps" for the Nyquist-centred sinc | R | the transition runs from e to 2 − e in place of e to 1: exactly twice as wide. It is not the same filter: content between e and Nyquist leaves an image above it (P16 says so). dsp-02's candidate C1N is this design |
| V7, V8, P15 | exact copies of the input samples | R | taps at multiples of 16 are sin(kπ) = 0, and 1 at the centre, for any window; they must be stored as exact zeros |
| V9, P41 | delays 2.67, 12.88, 42.67 ms; 2,048 input samples | R | (N − 1)/2 at 768 kHz: 2.667, 12.875, 42.667 |
| P23, P25, P42 | edges 23,865.23 and 23,991.58 Hz, 90.703 %, 126.34 Hz | R | the same D = 23.0 at both lengths; 20/22.05 = 90.703 % |
| P24, P26 | same median error, 1.28·10⁻¹⁷, at 65,537 and 1,048,577 taps | C | −337.9 dBFS: one rounding of a signal some 11 dB below a full-scale sine; length plays no part when summed inwards |
| P30 | outer taps first: 5.09·10⁻¹⁴ to 2.81·10⁻¹⁶ peak at 1,048,577 taps (45 dB) | R in size | here −287.0 against −327.0 dBFS rms, 1.26·10⁻¹⁴ against 1.33·10⁻¹⁶ peak over 112 sums; dsp-10 has −274 and −325 rms. His index-order peak needs slow signals or far more sums |
| P32 | 3,841 taps the shortest for −320 dB | R | §3 |
| P43-P47 | Pi load 10.1, 51.75, 84.64, 167 % of a core; the 99 % design misses deadlines | C | load proportional to taps from the 51.75 % row gives 10.7, 86.0, 171, and 98.8 % for the 99 % design |
| P53 | displacements −e/x′, −e′/x″, −e″/x‴ | R | first-order solution of (x + e)^(k)(t₀ + δ) = 0; valid while δ is small against x″/x‴. They fail for the crest that nearly vanishes, as he notes |
| P54 | ideal waveform rounded once to binary64: 0.762 as (crest), 39.4 as (steepest slope) | P | −268.7 and −234.5 dB of the 48 kHz interval. Seven waveforms here gave −257 to −317 and −241 to −293; the worst depends on how flat a crest the set contains |
| P57 | −330 dB needs 55 signed bits for the rms and 72 for the steepest slope | 55: R; 72: P | rounding to F fraction bits gives −329.9 dB at F = 53 and −335.9 at 54, so 54 + sign = 55. For the slope, his own 39.4 as leaves 15.9 bits to −330, about 70 in all; 72 fits a slightly harder set |
| P59, P60 | twelve digit-pair products, exactness in 53 bits at 23,841 taps | R | §2 |
| P62, P68 | 14.4·10⁻²⁴ s, 6.1981·10⁻⁴⁰ s | R as arithmetic | −363.2 and −690.5 dB of the interval, as listed |
| P69, P70 | eight 32-bit codes differ between binary64 and exact | C if about 10⁸ codes were compared | a code flips with probability mean(abs(e))/LSB ≈ 7·10⁻⁸; eight flips need some 10⁸ codes, 140 s at 768 kHz. The number compared is not in the fragments |
| P81-P86 | "crest timing bits" 15.89, 1.07, 21.96, 19.15, 47.34 | R | −log2(shift × 48 kHz), to the last digit; the unit was not defined in the fragments |
| P89, P91 | factor 56,000; 66.6 dB, "over 2,000 times" | R | 56,105; 148.7 − 82.1 = 66.6 dB = 2,138 |
| P90, P103 | SoX VHQ stages at −181 dB | C | dsp-03 measured the same engine at ×16: −180.7 dB images, −185 dB in band |
| P100, P101, P110-P112 | music errors against code differences | C, closely | 195 LSB and −75.8 dB, 7,642 LSB and −43.9 dB, both imply music at −16.9 dBFS rms; that level and SoX's −177.7 dB predict 0.123 % of 24-bit and 31.5 % of 32-bit codes changed (reported 0.125 and 32.69); 0.125 % of one-step changes is 0.0354 LSB rms (reported 0.0354) |
| P92-P95 | residuals on the pre-echo pulse | C | the rule "echo = ripple − 6 dB" (dsp-04, dsp-05) gives −126.7 for the precision equiripple filter (reported −127.4) and −76.2 for the sharp one (reported −82.1), and is beaten by 9 to 18 dB by the Kaiser design, for the reason in §9 |

**Nothing in the fragments was found to contradict theory.** That so many independent numbers fit to the last digit also shows that the "possibly paraphrased" fragments carry his numbers faithfully.

## 13. What we could not test

Whether any run read −990 dB; the two result files behind the scorecard; its band edge, β, number formats and convolution method, its input, reference and statistic; the 128-bit filter's edge; the 686 ns shift of a burst at 23,990 Hz (P27; its shape is not given); his cost figures (Apple hardware);
the listening or DAC side, which he did not claim. The questions that would settle it are in `how-the-figure-arises.md` §9.
