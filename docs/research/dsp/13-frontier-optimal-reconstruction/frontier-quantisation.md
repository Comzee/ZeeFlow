# Frontier quantisation: model-predictive and look-ahead noise shaping, known-level (ladder-aware) shapers, pattern placement

**Summary.**
1. Model-predictive (look-ahead, trellis, vector) quantisation is the control-theory frame of noise shaping: the
   ordinary error-feedback shaper is horizon-1 MPC, for any finite set of output levels. This was shown for audio in J. AES 2003 [goodwin2003-mhoq] and, for
   control loops generally, in 2007 [quevedo2007-naive].
2. For uniform multi-bit PCM the most look-ahead can gain over plain rounding in the loop is 1.53 dB of noise power (a sphere bound, derived in §2). A deep
   search reaches 0.7-0.9 dB of it and horizons 2-3 reach 0-0.3 dB (computed with non-integer NTFs, §3). At 24 bits the requantisation noise lies about 20 dB under even the best
   measured DAC's floor. **So look-ahead gains nothing measurable at 24 bits.** Published simulations at 3-5 bits show 2.6-9 dB; that is overload near full scale, not finer rounding (reproduced, §3).
3. The ladder-aware horizon-1 shaper works in principle: in an 8-bit model at 705.6 kHz, in-band error −49.5 →
   −110.8 dB re full scale with σ = 0.3 % weight errors that the shaper knows exactly. **That 61 dB is not a forecast for a real DAC**: for a ladder in the class of the
   Gustard R26, with its analog noise floor, topic 08 computes about 23 dB at full scale, 5 dB at −20 dBFS and nothing at −60 (§3b).
4. The ladder-aware shaper (topics 06 and 08) is **known inside converters**: a measured table of DAC levels in the feedback loop, Larson, Cataltepe et al.
   1988-1989, "noise shaping with digital calibration" since. **It has been tested host-side on a real ladder DAC with that DAC's own measured levels**: Eielsen and Fleming (2017), 16 bits,
   1 MS/s: SINAD 93.9 → 105.8 dBc at 99 Hz, but only 93.7 → 97.0 dBc at 999 Hz, because dynamic errors are not in the table [eielsen-fleming2017]. The same group's
   2024 test used a 16-bit DAC as an 8-bit one with an *emulated* INL, and raised
   its SINAD from 41.5 to 67.0 dB with a moving-horizon quantiser that knows the table [adhikari2024-mpc-dac]. **The principle works on a real ladder; its demonstrated gain near 1 kHz is 3 dB.**
   Not found: a test on a discrete audio ladder, at 20-24 bits, or with a compact model instead of a full table.
5. Topic 07's moment-shaped placement belongs to a known family. Craven's patent of 1991 already uses "moment analysis" by name, matching the zeroth, first and
   second moments of a pulse's error inside the noise-shaping loop [craven-us5784017].

## Contents
1. MPC quantisation: what is proved
2. Why look-ahead cannot pay for 24-bit PCM
3. Computed: look-ahead against horizon 1, ladder levels and non-integer NTFs; a published counter-example
   3b. Why 61 dB here and at most 23 dB on the real DAC
4. The known-level (ladder-aware) shaper: prior art and what is left
5. Multi-level words as one-bit patterns: prior art for topic 07's idea
6. Sparse and one-bit compressive ideas
7. Results

---

## 1. MPC quantisation: what is proved

Goodwin, Quevedo and McGrath (2003) set out the method for audio [goodwin2003-mhoq]: closed form as a nearest-neighbour search in a transformed grid, the moving-horizon loop, its identity with the noise shaper at N = 1, and dither.
Their level set is *arbitrary*, so the known-level shaper of §4 is their N = 1 case with the DAC's real levels as the set. They do not say so and do not mention DAC mismatch.
Quevedo and Goodwin cast A/D and D/A requantisation as finite-alphabet control. Over a horizon N they choose the
output sequence from the alphabet U to minimise a frequency-weighted error Σ (w * (x − y))², apply the first choice,
and repeat ("multistep optimal" conversion) [quevedo-goodwin2005] (abstract read; PDF blocked, [still to read](../still-to-read.md)).
Quevedo, Müller and Goodwin show that the naive quantised law, which underlies ΣΔ modulation, is the globally optimal
solution for horizon 1. For longer horizons they give sufficient conditions only for first-order plants
[quevedo2007-naive] (first page and abstract read). Derpich, Quevedo and Goodwin give conditions under which scalar
feedback quantisation is optimal [derpich2008-sfq] (abstract). The established reading (a):
- the error-feedback noise shaper with NTF = 1/W is horizon-1 MPC with weighting W (derivation in the docstring of
  `scripts/mpc_ladder.py`);
- longer horizons help when the quantiser is coarse and the linear model fails: one-bit ΣΔ, where look-ahead and
  trellis search buy stability margin and allow more aggressive NTFs. Topic 07 reproduced Janssen's result that
  "look-ahead buys stability, not SNR" (MSA 0.67 → 0.89 with 64 paths) and advises skipping it at DSD256 and above,
  where a low-H∞ NTF gives the same stability for about 1/40 of the cost (topic 07
  `look-ahead-and-trellis-modulators.md` §4-5).

## 2. Why look-ahead cannot pay for 24-bit PCM ((a) + (e))

**The ceiling, derived directly** (e). Let the output y be a sequence of integers (unit = 1 LSB, no overload), e = y − x, and W = 1/NTF the
weighting, monic and minimum phase. Whatever the algorithm, it is judged by the mean of r² with r = W * e. Over N samples W is a lower-triangular matrix
with unit diagonal, so W·ℤᴺ is a lattice with cell volume 1, and choosing y is a closest-point search in it. For a target spread evenly over the cell, no
quantiser with cell volume 1 has a mean-square error per dimension below that of the N-ball of volume 1, which falls to 1/(2πe) = 0.0585 as N grows. Rounding in the loop
(horizon 1) gives 1/12 = 0.0833. The ratio πe/6 is **1.53 dB**. Conditions: uniform levels, no overload, a target that is not tied to the grid
(true for programme signals with many LSB of activity), and undithered minimisation. Two remarks:
- If the NTF has **integer coefficients**, W·ℤᴺ = ℤᴺ, and look-ahead gains exactly nothing at any horizon.
- With TPDF dither the loop's total seed power is 1/12 + 1/6 = 1/4. A search that is allowed to ignore the dither can show up to 4.77 + 1.53 = 6.3 dB, but 4.77 dB of it is
  the dither given up, with its linearity.

The information-theoretic literature agrees: Zamir, Kochman and Erez prove that pre/post-filtered DPCM, a scalar quantiser in a noise-feedback (prediction) loop,
achieves the Gaussian rate-distortion function when the quantiser is replaced by an AWGN
channel; with an entropy-coded dithered scalar quantiser the remaining loss is the scalar cell's space-filling
loss, at most ½·log₂(πe/6) ≈ 0.254 bit [zamir2007-rdf]. Their setting counts entropy-coded bits, not a fixed output grid, so it supports the figure by analogy; the lattice argument is the one that applies here.
Ohno, Shiraki, Tariq and Nagahara give the matching rate-distortion analysis of error-feedback quantisers with a fixed word length [ohno2016-rd] (abstract).

At 24 bits that gain stays below the noise of every DAC. TPDF-dithered 24-bit requantisation at 705.6 kHz puts its error at
−141.5 dB re full-scale sine over the whole band, −154 dB within 0-20 kHz unshaped. The best discrete ladders
reach a little over 22 bits (about −134 dB), and the R26's measured dynamic range is 116-117 dB with a linearity error of about 0.5 dB at −100 dBFS (topic 08 thing 10). Every
quantiser refinement at 24 bits is therefore at least about 20 dB under the best DAC's own noise, and 50 dB under a
mid-class ladder's. It matters only where the word length is cut to the ladder's linear range (topic 06/08: 16-20 bits for
discrete R-2R), and there §3 shows it still does not pay.

## 3. Computed: look-ahead against horizon 1, uniform and ladder levels ((e), `scripts/mpc_ladder.py`)

**Setup.** 8-bit offset-binary ladder (small on purpose, so the quantiser noise is large and differences show), fs =
705.6 kHz, 2¹⁶ samples, 997 Hz sine at −6 dBFS, NTF (1 − z⁻¹)³, TPDF dither of 1 nominal LSB or none. Ladder weights
w_i = 2^i (1 + ε_i), ε_i ~ N(0, 0.3 %); the drawn weights make the mid-scale step 0.79 LSB short. *Naive*: the
shaper rounds to the nominal code and the ladder emits its real level. *Aware*: the shaper chooses among the real
levels and feeds back the real error. Horizon h: tree search over the K = 4 nearest real levels per node, minimising
Σ r² where r = y − u − d is the quantiser's own error; only the first choice is applied. Metric: in-band (0-20 kHz)
power of y − x, dB re a full-scale sine (`scripts/out/mpc_ladder.out`).

| levels | shaper | horizon | TPDF dither | no dither |
|---|---|---|---|---|
| uniform | error feedback | 1 | −110.7 | −115.5 |
| uniform | MPC | 2 / 3 | −110.7 / −110.7 | −115.5 / −115.5 |
| mismatched | naive (nominal levels) | 1 | **−49.5** | −49.4 |
| mismatched | aware (real levels) | 1 | **−110.8** | −115.4 |
| mismatched | aware MPC | 2 / 3 | −111.0 / −110.9 | −115.6 / −115.5 |

1. **This table cannot answer the look-ahead question on uniform levels**, an error of the first version: (1 − z⁻¹)³ has integer coefficients, so by §2 the
   uniform rows *must* be equal for every horizon. Only the mismatched rows (0.1-0.2 dB) carry information. The next table repeats the test with NTFs that can gain.
2. **Knowing the levels is everything**: the same NTF goes from −49.5 dB (mismatch passes straight to the output,
   unshaped) to −110.8 dB, which is as good as a perfect ladder. This reproduces topics 06 and 08 in kind. Here the
   shaper's weights are exact; topic 08 found −127 to −133 dB with the weights known to 1 ppm, against −207 dB with exact ones
   ([topic 08](../08-dac-architecture/r2r-ladder-dacs.md)), so the weight-measurement accuracy, not the shaper, sets the real gain.
3. **A trap for anyone building look-ahead shapers.** The first version minimised (y − u)² (the error the loop
   feeds back) instead of (y − u − d)². The search then chose levels that cancelled the dither and showed a 5 dB
   "gain", which was exactly the dithered-to-undithered difference (−110.7 → −115.5). Any look-ahead result on a
   dithered quantiser has to be checked against the undithered baseline.

**Look-ahead with NTFs that can gain** (`scripts/lookahead_lattice.py`): uniform grid, no dither, 997 Hz sine of ±40 LSB at 705.6 kHz, M-algorithm search
(best M paths, decision after D samples). Figure: mean r² relative to 1/12 LSB²; the floor is −1.53 dB.

| NTF | horizon 1 | 4 paths, delay 2 | 16 paths, delay 3 | 8 paths, delay 16 | 64 paths, delay 32 |
|---|---|---|---|---|---|
| (1 − z⁻¹)³ | −0.01 | −0.01 | −0.01 | −0.01 | −0.01 |
| order 3, spread zeros, FIR | −0.08 | 0.02 | −0.02 | −0.47 | −0.65 |
| order 3, poles at 0.5 | 0.00 | −0.20 | −0.33 | −0.51 | −0.72 |
| order 5, poles at 0.6 | −0.04 | −0.03 | −0.19 | −0.79 | −0.93 |
| order 5, poles at 0.4 | 0.06 | 0.00 | −0.22 | −0.73 | −0.89 |

So look-ahead does gain on ordinary NTFs: 0-0.3 dB at horizons 2-3, 0.7-0.9 dB with 64 paths and a 32-sample delay, at roughly 100 times the work. (The in-band error scatters by
±1-3 dB between rows in a 17 ms record, too short to rank them, so the seed power is the figure to quote; it scales the whole error spectrum.) The result does not change: under 1.53 dB,
on noise that is already inaudible.

**Published gains above the ceiling are overload, not better rounding.** Goodwin, Quevedo and McGrath 2003 [goodwin2003-mhoq] (read in full) is the origin of this method for audio. It
minimises Σ(H·(a − u))² over the next N samples, H being the ear's sensitivity to low-level noise and u any finite set of levels; with N = 1 it is the noise shaper with NTF = 1/H (their §4).
Its one test uses 3, 4 and 5 bits, N = 0 to 4, at 44.1 kHz with Wannamaker's filter and 1,000 samples of white noise that fill the *whole* output range. The perceived error falls from about 0.5-0.9 LSB² at N = 1 to about
0.10-0.13 at N = 4 (read off their Fig. 12): 7-9 dB. But a loop that does not overload gives 1/12 = 0.083 LSB² already at N = 1. Repeated here (`scripts/goodwin_mhoq.py`, 4 noise draws):

| input | bits | N = 1 | 2 | 3 | 4 | gain, N = 1 → 4 |
|---|---|---|---|---|---|---|
| full range, as in the paper | 3 | 1.122 | 0.185 | 0.142 | 0.128 | 9.4 dB |
| | 4 | 0.602 | 0.134 | 0.114 | 0.105 | 7.6 dB |
| | 5 | 0.335 | 0.118 | 0.101 | 0.092 | 5.6 dB |
| kept 2 LSB inside the range | 4 | 0.0996 | 0.0879 | 0.0853 | 0.0801 | 0.95 dB |
| | 5 | 0.0956 | 0.0830 | 0.0807 | 0.0777 | 0.90 dB |

At N = 1 the shaper asks for a level outside the range in 5-20 % of the samples of the first three rows, and the clipped error stays in the loop. Look-ahead sees that coming. No row goes below the sphere bound of 0.0585. With TPDF dither, which their cost
includes, N = 4 ends at 0.25-0.27 LSB², the normal dithered value of 1/4, so the search does not cheat the dither there (their Eq. 24 is the form this document reached only after the trap of point 3 above).

The same effect is the likely reason for the 4-bit result of Adhikari et al. (their Fig. 10: SINAD gains of 12.03, 14.61, 14.70 and 14.90 dB for N = 1 to 4 on uniform levels, a full-scale 3 Hz sine, the same filter
[adhikari2024-mpc-dac]), which this document first could not reproduce. For a sine of ±7.5 on levels 0 to 15 our N = 1 → 3 gain is 3.3 dB, all of it at N = 2 as in their figure; it is 1.5 dB at ±7.25,
0.5 dB at ±5, and 0.1 dB at ±8, where clipping dominates. Their exact amplitude and estimator are not given clearly enough to call it proved. Their 2025 paper, with a milder filter at 8 bits, finds "no significant improvement" [adhikari2025-mhoq-ns].

**What it means.** Look-ahead buys the last few LSB of headroom of a coarse quantiser, the counterpart of topic 07's "stability, not SNR" for one-bit loops. At 24 bits, or 16, the same headroom costs a volume reduction far too
small to matter. **What the 2003 paper does not contain**: a stability proof (it offers a partition of the state space, computed off-line, that would let stability be checked, only for N not above the filter order); operation counts
(the abstract's "small increase in computational complexity" is not quantified, and both of its reduced searches still visit a number of candidates proportional to the number of levels); a controlled listening test
(the authors "have found" that dither and longer horizons sound better); a real recording; any word length above 5 bits.

**A patented look-ahead shaper for multi-bit PCM, and one in a product.** US 10,892,774 B2 (Yoneya, Nagoya Institute of Technology; Japanese priority 2017, granted 2021) [yoneya-us10892774] (text read in full).
- *Claimed*: plain rounding plus an added signal w of at most 31 values (claim 1; three in claims 3, 7 and 12), chosen from the frequency-weighted error from the present to a finite number of steps ahead. It is Goodwin's moving
  horizon with the choice restricted to levels near the rounded input. The claims name no word length. The numerical example is 10 bits; 16 bits is the output in the compression and transmission embodiments, 13 of 16 in the data-hiding one. No dither, no 24-bit case.
- *"0.72 against 1.89 LSB rms"* is the **total unweighted** noise of the new scheme (three values, N = 4) and of an ordinary shaper aimed at the same curve, at 44.1 kHz with a 17.7 kHz sine at −0.19 dBFS. It is not the error either scheme minimises, and the patent gives
  no figure for that. The text says that the spectrum departs from the target: lower where the target is high, higher where it is low.

Repeated here with the target curve rebuilt from its figure (zeros at 0, 4.5 and 11 kHz; `scripts/yoneya_lookahead.py`):

| scheme | total error, LSB rms | peak error, LSB | weighted error, dB re 1/12 LSB² |
|---|---|---|---|
| ordinary shaper | 1.84 (patent 1.89) | 6.2 | −0.04 |
| unrestricted look-ahead, N = 4 | 1.68 | 5.7 | −0.39 |
| patent, w of 3 values, N = 4 | **0.71 (patent 0.72)** | 1.5 | **+3.0** |
| patent, w of 5 / 9 values, N = 4 | 1.20 / 1.67 | 2.5 / 4.5 | +0.7 / −0.3 |
| ordinary shaper with a gentler curve, best for the same weighting (linear theory) | 0.71 | not bounded this way | +2.8 |

So the patent buys less total noise by shaping less: 3 dB *worse* in the weighted measure, about 5 dB more noise below 12 kHz, 9 dB less above 15 kHz. A gentler ordinary shaper makes the same trade without look-ahead. What it
adds is a **hard limit on the peak error** (½ LSB plus the largest w), which no error-feedback loop of this kind gives so tightly. With nine values it returns to our 0.3-0.4 dB gain. **The ceiling and the 24-bit result are untouched**; a peak limit of 1.5 instead of 6 LSB matters
at few bits, not at 24.

*In a product* (c, maker and inventor): Sony says the converter in the QN3 chip of its WH-1000XM6 headphone has a "look-ahead noise shaper" developed with academic guidance from the Nagoya Institute of Technology [sony-xm6-lookahead]; its engineer describes looking a
few samples ahead and fixing the largest amplitude of the added noise, just before D/A conversion [stereosound-xm6]; and the programme of a talk given jointly by Yoneya and that engineer says the method "was fitted to the WH-1000XM6" [waseda-lookahead]. None
of them names the patent, the word length or the rate, and no measurement is given. That the product uses this patent is therefore a likely inference.

## 3b. Why 61 dB here and at most 23 dB on the real DAC

Topic 08 models known-level shaping for the DAC-R26 ([`../08-dac-architecture/gustard-r26-evidence.md`](../08-dac-architecture/gustard-r26-evidence.md) §2, `scripts/known_level_r26.py` there). The two results agree; the
assumptions differ. The gain is the distance from the uncorrected error down to whatever floor remains:

| | this document, §3 | topic 08, R26-like ladder |
|---|---|---|
| ladder | 8 bits, offset binary | 24 bits, sign-magnitude |
| weight error σ | 3,000 ppm (chosen large so that effects show) | 60 ppm (matches the R26's −95 dB at full scale) |
| uncorrected error | −49.5 dB at −6 dBFS | −94.8 dB at −1 dBFS, −114.9 at −20, −148.3 at −60 |
| weights known | exactly | to 1 ppm |
| floor that remains | the 8-bit shaper's own noise, −110.8 dB | analog noise, −118 dBFS |
| **gain** | **61 dB** | **23 dB, 5 dB, 0 dB** at −1, −20, −60 dBFS |

- Without analog noise and with exact weights topic 08's model also gains 57 dB (−94.8 → −151.5 dB) at −1 dBFS. So the shaper is not worse there; the DAC's own noise hides the rest.
- The gain falls with level because a sign-magnitude ladder's error falls with level, as the R26's published measurements do. A plain offset-binary ladder would keep its error, and the gain, at all levels, but
  those measurements all but exclude one.
- The 23 dB is an upper estimate. Both columns are *static* models: on the one real ladder tested, 12 dB at 99 Hz shrank to 3 dB at 999 Hz (§4). And if the −95 dB at full scale comes from the output stage, a table of ladder levels gains nothing. The published graphs do not separate the two.

## 4. The known-level (ladder-aware) shaper: prior art and what is left

Topics 06 and 08 arrived independently at a noise shaper that feeds back the ladder's *measured* output levels.

**Prior art:**
- *Digitally corrected multi-bit ΣΔ converters*: Larson et al., Electronics Letters 1988, and Cataltepe, Kramer, Larson, Temes, Walden, ISCAS 1989 (secondary).
  The DAC's level errors are measured and kept in a look-up table in the feedback of a multi-bit loop. Craven's patent cites both and describes the
  method as "a corresponding non-linearity in a feedback loop ... provided as a ROM look up table" [craven-us5784017] (read).
- *Frey and Loeliger 2007* [frey-loeliger2007] (read in part): with known element values, mismatch costs little static resolution and can even help a current-steering DAC,
  because it fills in levels. They leave out how to calibrate. Adhikari et al. cite this pair as "noise-shaping with digital calibration".
- *Nonlinearity correction for multi-bit ΔΣ DACs* (IEEE, 2000s, abstract via ResearchGate) and Dyer's 2016 ISSCC
  tutorial on calibration and DEM (read in part): calibration of element mismatch is mainstream in converter design.
- *Arias, Kiss et al. 2005; Fornasari 2003; Adams 1998* (topics 06 and 08): known-level and calibrated multi-bit loops.
- *Digital predistortion of mismatched DACs*: Oko-Odion, Bruce, Nti Darko, Crabb, Chen, "Universal digital calibration
  of mismatched DACs", Signals 6(4):65, 2025 (abstract read): calibration generates pre-distortion codes for
  resistor-string, current-steering and hybrid DACs with built-in redundancy (14-bit silicon, ±0.5-1.2 LSB after
  calibration). Predistortion remaps codes. It needs redundant levels to fill the gaps a short major-carry step
  leaves, which a plain binary ladder lacks. A ladder-aware *shaper* needs no redundancy: it shapes the gap's error
  out of the band instead of mapping around it.
- *Discrete R-2R products*: in a 2020 forum thread a user states that the FPGA-based models of a Chinese ladder
  maker "do auto calibration through FPGA. It is stated clearly on website". The module maker in the same thread
  (Soekris) says a ladder module cannot calibrate by itself but a system around it can [diyaudio-denafrips-p6] (d,
  unverified: what is calibrated, and whether it corrects bit weights or only offsets, is not known).
- *Craven 1993* corrects a PWM output stage's known nonlinearity inside the noise shaper (§5): the same idea for a
  different output device.
- **The host-side form on a real ladder's own error**: Eielsen and Fleming, "Existing methods for improving the accuracy of digital-to-analog converters", Rev. Sci. Instrum. 88, 094702, 2017
  [eielsen-fleming2017] (method, set-up and results read). DAC: LTC2641, 16 bits, a voltage-switched resistor ladder; all 65,536 levels read with a bench multimeter in nearly two hours per channel;
  NTF (1 − z⁻¹)², 1 MS/s, the algorithms run on a PC, 25 kHz analog low-pass, near-full-scale sines. **Measured SINAD** (Table I): 93.89 → 105.8 dBc at 99 Hz; 93.73 → 96.99 dBc at 999 Hz. A second DAC that adds the
  table's correction ends at the same 96.99 dBc at 999 Hz, so what remains there is error the static table does not hold; the authors name dynamic non-linear effects, and expect the
  calibration to need repeating as the levels drift. A large periodic high-frequency dither, which needs no table, reached 101.0 dBc at 999 Hz. Topic 06 has the full account
  ([`../06-dither-noise-shaping/known-level-shaper.md`](../06-dither-noise-shaping/known-level-shaper.md)).
- **The same with an emulated error**: Adhikari, van der Rots, Leth, Eielsen, "Linearisation of digital-to-analog
  converters by model predictive control", IFAC-PapersOnLine 58(18):92-98, 2024; preprint engrXiv 3551 (read in full)
  [adhikari2024-mpc-dac]. **What was demonstrated**: a TI DAC34SH84 (16-bit, high-speed) on its evaluation board with an OPA1611 current-to-voltage stage (±5 V, 100 kHz),
  driven from a PC through an FPGA at 1 MHz; a 1 kHz sine; a second-order 10 kHz Butterworth filter as the weighting; the word cut to 8 bits, and **an INL of roughly −1 to +2 LSB (8-bit) "emulated" with the
  DAC's remaining resolution**, then checked with a precision multimeter and put in a 256-entry table. The search is a mixed-integer QP (N = 2, Gurobi); the data streams were generated on a PC. **Measured SINAD** (Table 2): direct quantisation 41.5 dB
  with the INL and 62.7 dB without; MHOQ that ignores the INL 47.1 dB; **MHOQ with the table 67.0 dB**; MHOQ on the DAC without INL 68.6 dB.
  **Limits**: (i) the error is synthetic, exactly static and exactly representable, so the test shows that the algorithm works, not that a real DAC's
  mismatch is stable or can be measured well enough; (ii) one tone, one amplitude, 10 kHz band; (iii) **no noise-shaping quantiser was measured**, only simulated (they find NSQ and MHOQ
  with N = 1 identical); (iv) 256 codes, no bit-weight model; (v) not real time. Below their ideal the remaining gap is put down to the DAC's other noise and distortion.
- **The follow-up** [adhikari2025-mhoq-ns], "Noise-shaping filter synthesis for moving horizon optimal quantisation", engrXiv 4416 (read, except the LMI derivation; the abstract of the IFAC-PapersOnLine 2025 paper "Enhancing digital-to-analog
  converters' performance ..." opens with the same sentence, so it is taken to be the same work): the NTF is designed by LMI for the given reconstruction filter with ‖NTF‖∞ bounded (Lee's rule), then used in the same scheme.
  **Simulation only.** Conclusions: the filter choice matters much more than the horizon; longer horizons give "no significant improvement"; the result is "marginally better than more
  traditional noise-shaping quantisation"; the point of the framework is that glitch and slew models could be added.

**What is left for this chain.** The open point is not the shaper but the DAC: how much of its error is static at 1 kHz, and what model describes it. A per-code table is impossible at 20-24 bits (millions of
codes), so a ladder needs a compact model. **One weight per bit is not a safe one**: on the published measured levels of the 16-bit DAC used by Eielsen's group, topic 06 computes that it makes a −60 dBFS signal
15 to 21 dB *worse* than plain shaping (−100 against −115 and −120 dBFS), because the top bits drive equal segments and the error does not superpose; about 60 parameters (segments, weights, slope and curve)
were needed. Error outside the model reaches the output unshaped. The levels must
be measured through the audio DAC's analog output with a loopback ADC instead of a multimeter on a test board, and
the loop must run at 705.6 kHz over 20-24-bit words. Topic 06's experiment E5 (measure the levels and test superposition) comes
first; Eielsen and Fleming 2017 is the reference for the loop.

**What decides it** (f): (i) whether the ladder's errors are *static* enough. Resistor temperature coefficients and
glitch energy are not static, and the dynamic errors (ISI, code-dependent glitches; topic 08) are not captured by
static weights at all. (ii) Whether the DAC really converts our words bit-for-bit, i.e. true NOS with no internal
FPGA processing. (iii) Whether the measured weights stay within the accuracy the shaper needs over a session.
**Result: known, and tested on a real 16-bit ladder (Eielsen and Fleming 2017): 12 dB at 99 Hz, 3 dB at 999 Hz. For the R26 a static model allows at most about 23 dB,
near full scale only (§3b); the hardware result suggests expecting single digits at 1 kHz. Measure first; build only if the error is in the ladder and static at 1 kHz. Horizon 1 is enough (§3).**

## 5. Multi-level words as one-bit patterns: prior art for topic 07's idea

Topic 07 proposes placing each multi-level word as a one-bit pattern chosen so that the pattern's moments (DC,
first, second ...) match what a noise-shaped target wants (its corrected figures are in [`../07-delta-sigma-dsd/word-placement.md`](../07-delta-sigma-dsd/word-placement.md)).

**Prior art found** (Adams slides read in part):
- **Craven, US 5,784,017** (B&W Loudspeakers, later Cirrus Logic; priority GB 1991, granted 1998, a division of US 5,548,286; expired) [craven-us5784017] (description and claim 1 read). It has the
  content of the paywalled J. AES paper "Toward the 24-bit DAC" (41(5):291-313, 1993), or close to it. A noise-shaped word of a few bits sets a pulse width. The
  error of that pulse lies *between* sampling instants, so ordinary error feedback cannot correct it, and it folds shaped noise back into the audio band. Craven replaces the error by
  impulses at the sampling instants that have the same effect in the audio band and feeds those back through the noise shaper, from one look-up table per impulse addressed by the output level.
  The amplitudes come from **"moment analysis"**: "the n-th moment is ∫tⁿf(t)dt", and "if the lower order moments of two signals match, it is likely that their low frequency components likewise match";
  three impulses (about −5/32, 8/32, −3/32) match moments 0-2 of the example. The patent then prefers a least-squares fit over 20 frequencies, with an error "on the order of 10⁻⁸" from seven impulses.
  **So correcting a pattern's moments inside the shaping loop was known in 1991.** What it does not contain is a *choice* among several patterns of the same value.
- **Adams's master/slave modulators** (Analog Devices tutorial slides, 2005): many one-bit modulators whose sum is
  forced to match a high-order multi-bit modulator, with an algorithm that decides which one-bit modulator to
  override [adams2005-slides]. That is a multi-level-to-one-bit serialisation driven by a shaped target.
- **ISI shaping and DEM pattern selection**: Risbo et al. (JSSC) and the "enhanced ISI shaping" of Sanyal, Sun et
  al. choose element/transition patterns to shape inter-symbol interference error; Remple and Galton's ISI
  scrambling (JSSC 2021) does the same for current-steering DACs (search results, abstract level).
- **PWM class-D modulators with feedback correction** (Adams slides; standard).

**Result:** known family. Topic 07's variation (choosing among equal-count bit patterns, palindromic words) was not found in these sources; its figures are computed, not measured. **Not a new
principle.** Craven's per-level impulse table is the simplest starting point for any output stage whose pulse shape is known.

## 6. Sparse and one-bit compressive ideas

One-bit compressed sensing and sparse recovery from signs assume a sparse signal and a measurement design under the
designer's control; music is not sparse at the precision that matters, and a DAC's bitstream is designed for
analog low-pass reconstruction, not for a sparse decoder. Nothing in that literature addresses noise shaping for
audio playback. **Not applicable** (f).

## 7. Results

| idea | prior art | result |
|---|---|---|
| MPC / look-ahead / vector requantisation for 24-bit PCM | Goodwin et al. 2003; Quevedo-Goodwin 2005; Zamir-Kochman-Erez 2008 bound; Yoneya US 10,892,774 (shipped by Sony in a headphone, maker's claim) | **gains ≤ 1.53 dB** (derived), 0-0.3 dB at horizons 2-3 and 0.7-0.9 dB with a deep search (computed), ≥ 20 dB under the best DAC floor; larger published gains (Goodwin et al. 2003, 3-5 bits) are overload near full scale |
| look-ahead for one-bit DSD | trellis noise shaping; shipping | **known** (topic 07) |
| ladder-aware (known-level) shaper, host side, measured weights | inside converters since 1988-89; host-side with a level table: Eielsen and Fleming 2017 (real 16-bit ladder, its own error), Adhikari et al. 2024 (emulated INL); a maker's FPGA calibration claim (unverified) | **known and tested on a real ladder: 12 dB at 99 Hz, 3 dB at 999 Hz**; on the R26 at most about 23 dB, near full scale (§3b): measure first (topic 06 E5, topic 08 E1) |
| look-ahead on top of the ladder-aware shaper | none needed | **0.1-0.2 dB** (computed, §3) |
| moment-shaped multi-level → one-bit placement | Craven 1991 (moment analysis in the loop); Adams master/slave; ISI-shaping DEM | **known family**; a variation at most |
| learned (neural) modulators | ΣΔ-for-neural-nets, NN-aided circuit synthesis only | **no audio result found**; the design is already solved (`learned-reconstruction-and-super-resolution.md` §5) |
| one-bit compressive / sparse | not for audio playback | **not applicable** |
