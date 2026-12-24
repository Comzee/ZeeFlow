# Writing multi-level words as one-bit groups: theory, prior art, corrected results

**Summary.** A multi-level loop can be properly dithered; a 1-bit loop cannot. Writing each multi-level word as K one-bit slots keeps that advantage only
if the error made by *where* the ones sit is controlled. That error has a simple series: the word's first moment, second moment and so on, each weighted
by a higher power of frequency. Palindromic words cancel every odd term without any loop; one feedback loop on the second moment then brings the bits to the
words' own noise floor: **−197.5 dB at DSD1024 with a true ±1 LSB TPDF** (computed). Shaping the number of edges per word instead makes the stream
31 dB more robust to a DAC's rise/fall asymmetry than a plain loop, in a model. This replaces the topic's earlier greedy scheme, whose dither was a quarter of what it claimed.
**The method is published in every part that matters.** Hawksford (1988) put a multi-level noise shaper in front of a fixed table of symmetric words, picked by computer for equal in-band response; Craven (priority 1991) added the feedback of each word's known error. Only one detail was not found in print: picking the pattern
**at run time**, among those with the same number of ones, by a loop on the second moment. It is worth nothing over Craven's route, which reaches the same −188 dBc with a fixed table (§6). It does not reach +3 dB SACD.

## Contents
1. The error, as a series
2. Ways to deal with it
3. Prior art: is "moment shaping" known under another name?
4. What was wrong before
5. Dither and headroom of the multi-level loop
6. Corrected results
7. Rise/fall asymmetry in the DAC
8. HQPlayer's multi-level modulators
9. Result and what is open

Scripts: `exam5_words.cpp`, `exam9_checks.cpp`, `exam16_hawksford.cpp` (this page), `exp8`, `exp10`, `exp12` (older, see §4). Software simulation only.

---

## 1. The error, as a series

A word at rate `fs/K` has value `w`; it is sent as bits `b_s = ±1`, `s = 0…K−1`, with `Σ b_s = K·w`. The reference is the same value held over the word. The error of
one word is `d_s = b_s − w`, and its spectrum, with time measured from the word's centre `c = (K−1)/2`, is

    D(ω) = Σ_s d_s·e^{−iω(s−c)} = Σ_m (−iω)^m / m! · μ_m ,     μ_m = Σ_s (s − c)^m · d_s

`μ_0 = 0` because the count is right. In the audio band `ω` (radians per bit) is tiny, about 0.003 at DSD1024, so the terms fall fast: `μ_1` (centre of mass) dominates, then `μ_2`
(spread), then `μ_3`. If a feedback loop shapes the sequence of `μ_m` from word to word, that term of the error is shaped too.

## 2. Ways to deal with it

| method | effect |
| --- | --- |
| fixed or rotated patterns | `μ_1` left in place: 70-126 dB of SNR (exp8) |
| **palindromic words** (pattern mirrored about its centre) | every odd moment is exactly zero; only counts with mirrored pairs are possible, so K = 8 gives 5 levels (Hawksford, 1988) |
| **selected fixed words** | one word per level, chosen so that the second moments agree too (Hawksford, 1988). Exact for 5 levels only from K = 16 up |
| **fixed words with feedback** | the word's known second-moment error is turned into word-rate impulses and fed back through the noise shaper (Craven, 1991) |
| **moment shaping at run time** | keep the running sums of past `μ_1`, `μ_2` through a noise-shaping filter and choose the pattern that keeps them small |

The last, precisely: per word, compute the wanted moment `p_m` from an error-feedback filter per moment; among the patterns with the right count, choose the one
that minimises `Σ_m a_m·(μ_m(pattern) − p_m)²`; feed the remaining errors back. With 8 slots there are at most 70 patterns, or 6 when palindromic.

## 3. Prior art

**Result (2026-12-22).** Published: symmetric words in a fixed table behind a multi-level shaper, and choosing them among patterns of equal count by their in-band response (Hawksford, 1988); matching the low moments and feeding the remaining error back (Craven, priority 1991); shaping vector errors by choice of
elements (Schreier and Zhang; Coleman and Scholnik). **Not found, and stated no wider than this:** making the choice among time patterns of equal count anew for every word, steered by an error-feedback loop on the second moment. It follows from Coleman and Scholnik's method by our own reading, and it brings no measured gain, so it is not a claim worth making.

- **Hawksford 1988** [Haw88, read in full, tables and plots checked on the page images]. A 4th-order noise shaper with about 16 levels feeds an open-loop table that sends each level as L bits. Three conditions for the words [§3]: exact average; in-band amplitude responses that match closely after normalising to DC; identical phase, which symmetry
  about the centre gives. A computer search ("sifting") picks the set with the closest responses. In our terms that is a zero first moment and a second moment proportional to the level: his 32-bit table 3 misses this by at most 0.7 % of an all-ones word's second moment, against 18 % for his unselected table 2 (computed). His zero word is the
  Thue-Morse pattern `0110100110010110` mirrored. The reason for a table is ours too: the loop is freed from the two-level quantiser.
  - His results, 0 dB, 200 words per 44.1 kHz sample: asymmetric 16-bit words gain nothing from a higher shaper order; symmetric unselected 32-bit words stop improving at order 3; selected 32-bit words come within about 3 dB of the 16-level converter (about 150 dB); 15-bit words lose up to 30 dB, 19-bit words 7 dB.
  - Our rebuild (`exam16_hawksford.cpp`) gives the same ranking: 84 / 138 / 173 / 151 / 160 dB for tables 1 to 5 at order 4. The absolute figures differ. Ours allow 192 dB for the levels alone, so the selected table is 19 dB short of them, not 3; his plots end near 150 dB, probably a limit of his computation (inference).
    One printed word, the last of table 5, is not symmetric; we took it for a misprint.
  - The rate is high: 200 × 32 bits is 282 MHz, six times DSD1024. The 19-bit table at 25 words per sample is 21 MHz and reaches about 80 dB in his plot.

- **Craven (US 6,232,899, priority 1991): centred blocks, and the feedback** [Craven-US6232899, passages read]. A noise shaper's level addresses a table of words that a shift register sends out bit by bit. Table 2
  holds symmetric 16-bit words, chosen because one-sided words phase-modulate the signal; what symmetry leaves is a smaller second-order error. The ones form a single block in the middle, which Hawksford's words do not. New against 1988 is the remedy: the error of each word is replaced by impulses at later word instants with the same zeroth, first and second moments [fig. 7F], kept in a table per level and fed back
  through the shaper [figs 11A-12]. (Corrected twice: this page first called palindromes unpublished, then Craven's. They are Hawksford's, three years earlier.)

- **Craven's sister patent (US 5,784,017) uses "moment analysis" by name** [Craven-US5784017, read in part]. A noise-shaped quantiser drives a pulse-width modulator, whose edges fall between
  sampling instants. The error of each pulse length is replaced by a few impulses at sampling instants with the same zeroth, first and second moments (or by a least-squares fit of the spectrum over the
  band), stored in a table per level, and fed back through the noise shaper to correct the unquantised signal. The reason given is ours: if the low moments match, the low-frequency parts match. The difference: Craven keeps
  **one fixed pulse per level and corrects the loop's input**; we leave the input alone and **choose the pattern**.

- Schreier and Zhang (1995) shape the usage of each DAC element with a vector of loops and a sorting quantiser [SZ95].
- Coleman and Scholnik (1999, 2000) generalise this. Their "vector switching" describes a DAC as several subconverters with an error matrix that can include
  **pulse-shape and pulse-timing errors**, and a vector quantiser that keeps the error out of a chosen band [Coleman99; Scholnik00]. K time slots are K subconverters whose only errors
  are known time offsets. Moment shaping is then their method with the error directions written down by a Taylor series (our reading, judgement).
- Transition shaping in DACs (Risbo et al., US 8,144,043; Sanyal and Sun 2015, constant element transition rates) shapes a count of edges in the same way [Risbo-US8144043; Sanyal15].
- **Hawksford: symmetric redistribution at the same sample rate** [Haw04 §2.2, read in full; the map is from Hawksford's 2001 paper, Haw01, not read]. A multi-level modulator's output is made two-level afterwards: wherever a sample
  is out of range, take 2Δ off it and give Δ to each neighbour, and repeat until every sample is ±1. A symmetric move leaves no phase error, only an amplitude error: the same reason as for palindromes (odd moments vanish). It works only
  if the input fits the two-level range. For a 4th-order loop with levels up to ±17.5 it converged with "substantial degradation"; higher-order maps converged badly. It has no words of K slots; those are in the 1988 paper.
- Fresh searches (pulse-group modulation, word placement, block or vector 1-bit modulators, palindromic patterns) returned nothing that names it.

## 4. What was wrong before

`exp8`, `exp10` and `exp12` passed a dither of peak `0.25·2/K` to a quantiser with step `2/K`: a TPDF of **±1/4 LSB**, not ±1 LSB. Results labelled "fully TPDF-dithered"
were therefore not. The text also claimed an "MSA near 1" while reporting instability at +3 dB SACD. The older figures (124.5 dB at DSD256, 179.2 dB at DSD1024) remain valid for the
quarter-dithered loop.

## 5. Dither and headroom of the multi-level loop

For K+1 levels on ±1 (step Δ = 2/K) and TPDF of ±Δ, the quantiser never overloads if

    |u|max = 1 + Δ/2 − 1.5·Δ·(||h||₁ − 1)

At +3.1 dB SACD (0.714) this needs `||h||₁ ≤ 2.1` for 9 levels, 1.7 for 5, 2.9 for 17 and 4.4 for 33. Useful 7th-order loops have 4 to 5, so **9 levels cannot be strictly linear at full SACD
level**. In simulation (DSD1024, 7th order, true ±1 LSB TPDF), words only:

| levels, H∞ | SNR at 0 dB SACD | steps overloaded | at +3 dB SACD |
| --- | --- | --- | --- |
| 9, 1.5 | 194.1 dB | 1.1e-5 | 196.7 dB, 1.2e-3 overloaded |
| 9, 2.0 | 224.7 | 5e-4 | unstable |
| 9, 2.5 (the old stage 1) | **unstable** | | unstable |
| 5, 1.5 | 187.5 | 4.9e-3 | unstable |

## 6. Corrected results

True ±1 LSB TPDF, stage 1 7th order `H∞` 1.5, 1 kHz, 20 kHz band, 2^23 bits. Noise in dB re amplitude 1; subtract from −9 for SNR at 0 dB SACD.

| rate | scheme | words' noise | bits' noise | SNR at 0 dB SACD | THD |
| --- | --- | --- | --- | --- | --- |
| DSD256 | 9 levels, μ₁ and μ₂ shaped | −113.6 | −113.5 | 104.5 | −125 |
| DSD256 | palindromic, μ₂ shaped | −107.6 | −107.3 | 98.3 | −118 |
| DSD512 | palindromic, μ₂ shaped | −152.7 | −152.6 | 143.6 | −160 |
| DSD1024 | 9 levels, μ₁ and μ₂ shaped | −203.4 | −188.1 | 179.1 | −206 |
| DSD1024 | **palindromic, μ₂ shaped (4th order)** | −197.5 | **−197.5** | **188.5** | −202 |
| DSD1024 | plain 1-bit 7th, corner 200 kHz, RPDF ±0.15 | | −226.8 | 217.8 | −227 |

**Do we need to choose at run time? No** (added 2026-12-22, `exam16_hawksford.cpp`). DSD1024, the same 5-level loop and dither, 1 kHz at 0 dB SACD; everything in band except the tone, in dBc:

| words | in band | largest harmonic (H2, H3) |
| --- | --- | --- |
| fixed, centred 8-bit blocks (Craven's shape) | −130.7 | −148 |
| best of all 96 fixed 8-bit symmetric tables | −138.6 | not computed |
| fixed 16-bit words with exactly zero second-moment error | −143.7, the floor of the words, which run at half the rate | −172 |
| centred 8-bit blocks, second-moment error fed back, 4 taps | −186.0 | −193 |
| best fixed 8-bit table, fed back, 5 taps | **−188.2** (−188.6 from an FFT of the bits themselves) | −206 |
| palindromes chosen at run time (table above) | −188.5 | THD −202 |

- Choosing better words is worth 8 dB at 8 bits. Feeding the known error back is worth 50 to 55 dB, and then a fixed table equals the run-time choice. It needs a table and a few multiplications per word instead of a search.
- The coefficients are ours (backward second differences), not Craven's. The known part of the correction must be subtracted before the quantiser. At 0.5 the 5-level loop is at its limit: three of the eight feedback settings tried ran away there, so any choice needs long holds.

- With palindromes the bits lose nothing against the words. Noise changes by 0.6 dB between −94 dB SACD and 0 dB SACD.
- The choice of loop was made on short runs; one 9-level design at DSD512 passed the search and was unstable on the long run. Treat unlisted settings as untested.
- The words' own floor is the limit now. A plain 1-bit loop is still about 30 dB quieter at the same rate; the words' advantage is linear dithering, not SNR.

## 7. Rise/fall asymmetry in the DAC

Model: every low-to-high edge adds an error of 0.1 % of a step (assumed size, not measured on any DAC). SNR / THD at 0 dB SACD, DSD1024:

| stream | SNR | THD |
| --- | --- | --- |
| plain 1-bit | 97.2 | −79.8 |
| 9 levels, moment-shaped | 96.8 | −78.5 |
| palindromic, μ₂ shaped | 97.7 | −82.3 |
| **9 levels, μ₁, μ₂ and edge count shaped, full dither** (`exam9_checks.cpp`) | **128.3** | **−125.4** |

Neither placement helps against this error by itself. Holding the number of low-to-high edges near two per word does: 31 dB more SNR and 46 dB less distortion than the plain loop. At DSD256 the
same scheme gives 102.7 dB / −111 against 93.5 / −77. Price: the ideal stream falls to 142 dB at DSD1024 (103.9 at DSD256), still below a DAC's floor. The older greedy run (exp12, quarter dither) gave 115.5 / −119.8.
Whether any real DAC has an error of this kind and size is not known, so the gain is conditional.

**A better scheme is public: fixed edges** [dgmod]. The stream is cut into 24-bit cells, each a run of ones and then a run of zeros, so there is one rising edge
on a fixed grid and one falling edge per cell. Any constant edge errors then act as a linear filter on the signal plus a comb at the cell rate, not as distortion. An
8th-order error-feedback loop with a 16-path search picks the widths. Our own program (`scripts/fixed_edge.py`, `scripts/out/fixed_edge.out`; one 1 kHz tone at 0 dB SACD and 40 dB below) gives
−124.5 dB re 0 dB SACD in band at DSD256 and −168 dB at DSD512, unchanged by edge errors of +0.1 % and −0.3 %. The edge-count scheme above reaches 102.7 dB at DSD256 and 128.3 dB at DSD1024
under its 0.1 % error. Limits: a large carrier at the cell rate (470.4 kHz at DSD256); errors with a memory longer than the shortest run are not covered; jitter and levels above 0 dB SACD not tested.

## 8. HQPlayer's multi-level modulators

HQPlayer's manual calls its AHM modulators "4-bit / 8-bit hybrid" and an earlier pair "five level"; how the levels become bits is not published, and no outside measurement of them exists. If a design uses fixed symmetric words, the feedback of
their known error is what pays: −130.7 to −186.0 dBc in our loop, without changing the words (§6).

## 9. Result and what is open

Worth one more step only if a DAC measurement shows that 1-bit nonlinearity or edge asymmetry matters (judgement). For edge asymmetry the fixed-edge code (§7) is the one to build: at a quarter of the rate its noise and distortion together (−124.5 dB) match our edge-count variant's (about −123.6 dB at DSD1024), and at half the rate they are 44 dB lower. If a moment-shaped variant is built, build it with a fixed table and feedback (§6), not with a run-time choice. Open: behaviour above 0 dB SACD, where
17 levels in 16-bit words would be needed; idle tones of the combined stream; music as input; long holds of the feedback version, and the edge count combined with it.
