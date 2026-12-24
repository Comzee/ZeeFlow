# Known-level ("ladder-aware") noise shaping: prior art, theory, and what breaks it

**Summary.**
1. A shaper that feeds back the DAC's *actual* output for the chosen code, not the code, turns the DAC's static error into part of the
   quantisation error and shapes it out of the band. The idea is old: it was published for converters in 1989, for a DAC model in general in 2001.
2. It was demonstrated in 2017 on a real 16-bit resistor-ladder DAC, from outside the chip, with levels read by a multimeter:
   SINAD 93.9 to 105.8 dBc at 99 Hz, but only 93.7 to 97.0 dBc at 999 Hz [EF17-RSI]. That second pair is the honest size of the effect in the audio band so far.
3. What breaks it is what the model does not hold: an error in the levels passes to the output *unshaped*, one for one. In a static model an untreated
   ladder of 10 to 100 ppm leaves −87 to −109 dBFS, and weights known to 1 ppm bring that to −127 to −134. Glitch, slew, drift and code-to-code interaction are never shaped unless modelled.
4. A model with one weight per bit is not enough for every ladder. On the published measured levels of that 16-bit DAC it makes things *worse*
   than no correction at −60 dBFS (−100 against −115 dBFS), while the full table reaches −159 (computed in topic 08).
5. Status in one line: proven on a 16-bit instrumentation ladder at low frequency, unproven on any audio ladder and at 705.6 kHz. What is left for us is engineering on one specific DAC: find out whether it has a static, stable error at all, then model it at 20 to 24 bits through its own output.

Contents
1. The loop and its error budget
2. Prior art, in order
3. What was measured on hardware, and what only simulated
4. What breaks it (model)
5. A real converter's levels: are 16 weights enough?
6. The noise transfer function to use with it
7. What is left for our chain, and the order to do it in

---

## 1. The loop and its error budget
Let `L(c)` be the DAC's true static output for code c, `L_m(c)` the model of it, v the quantiser input. The ordinary loop
feeds back `x − c`; the known-level loop feeds back `x − L_m(c)`. With e the difference between the *modelled* output and v
(rounding, dither, and the modelled ladder error at that code), the DAC's output is

```
y = x + NTF ∗ e + (L(c) − L_m(c))
```

(derived here; the same statement is Eq. 4 of [Arias05] and Eq. 39 of [EF17-RSI], where the model error is written into e and
comes out filtered by W = 1 − NTF, which is close to 1 in the band.) Three consequences:
- **The modelled error is shaped; the unmodelled error is not shaped at all.** Arias et al. give a design rule: keep the in-band power of the residual 6 dB
  below the shaped truncation error [Arias05].
- **e grows** from ±1.5 LSB to ±(1.5 + max|L_m(c) − c|) LSB. Headroom must grow to `‖h‖₁ × that`. Andersson et al. warn that the stability guarantee is lost
  when the physical error exceeds one LSB [And01]; for a multi-bit word with the headroom above, it is kept.
- **It is not mismatch shaping.** DEM and scrambling need redundancy (several codes for one level) and no knowledge. This needs knowledge and no redundancy. US 6,137,430,
  which treats an R-2R ladder, needs at least two ladders in parallel for that reason [US6137430].

## 2. Prior art, in order

| Year | Work | What it adds | Evidence |
|---|---|---|---|
| 1987 | Hawksford, Reproduced Sound 3 (IOA) [Haw87] | **Forerunner, not a known-level loop.** A 4-bit DAC with wrong levels (up to about 4 LSB of 16 bits) behind plain shapers of order 1 to 4, at 5.12 MHz. The shaper feeds back its own *code*; the DAC is outside the loop, "driven open loop". So the loop neither knows the wrong levels nor sees the real output | simulation |
| 1989 | Cataltepe, Kramer, Larson, Temes, Walden, ISCAS [Cat89] | digital correction of the multi-bit DAC inside a ΔΣ converter | secondary here |
| 2001 | Andersson, Andersson, Wikner, ISCAS III-417 [And01] | feeds back "not only the quantization error, but also the expected physical error"; the DAC model may have memory; 5th-order FIR NTF, 14 bits, up to 4 effective bits | simulation |
| 2003 | Goodwin, Quevedo, McGrath, J. AES 51(3) [GQM03] | moving-horizon quantiser for audio whose output may be any finite set of levels; horizon 1 is the noise shaper. Prior art for the *form* of the loop, not for DAC mismatch, which it does not treat | theory; simulation at 3-5 bits |
| 2005 | Arias, Kiss et al., TCAS-I 52(6) [Arias05] | INL in a RAM table, one extra addition in the loop; unmodelled error passes unshaped; 14 bits at OSR 8 from 5 bits | simulation + discrete-component hardware |
| 2007 | Frey, Loeliger, TCAS-I 54(1) [FL07] | with known levels what matters is the *density* of levels, not their accuracy; largest gap is the limit; about 1.3 bits lost for random thresholds | analysis; ADC chip measured |
| 2007, 2009 | Gagnon, MacEachern, ISCAS; Gagnon, thesis, Carleton [Gag09] | **ADC side**: static weights, one per bit, of the 5-bit binary DAC inside a delta-sigma ADC, found while it runs; they correct the ADC's digital output, not an analogue output. In the line of [Cat89] | ADC chip at 1 MHz, 57.3 to 64.5 dB peak SNR; correction computed in Matlab |
| 2017 | Eielsen, Fleming, Rev. Sci. Instrum. 88, 094702 [EF17-RSI] | "noise-shaping with digital calibration" on a commercial 16-bit ladder DAC, NTF (1 − z⁻¹)², 1 MS/s, table of 65,536 measured levels | **hardware, the DAC's own error** |
| 2024 | Adhikari, van der Rots, Leth, Eielsen, IFAC-PapersOnLine 58(18) [Adh24] | known levels inside a moving-horizon optimal quantiser; horizon 1 equals the known-level shaper | hardware, but the INL was *made*, see §3 |
| 2025 | Ege, Adhikari et al., Measurement: Sensors [Ege25] | the same methods on five simulated chip designs, static and with circuit-level dynamics | circuit simulation; code and levels public |
| 2025 | Adhikari, Leth, Eielsen, SIMS [Adh25] | with an optimal NTF, longer horizons add nothing significant | simulation |

**What Hawksford's result is, exactly** [Haw87 §2, Figs 0a, 5, 8]. The large, fast output activity of a 4th-order shaper acts as dither for the DAC, so the static error loses its link to the signal: the
2nd harmonic is just visible at orders 2 and 3 and not at order 4. The error is *spread*, not removed: its floor below 100 kHz in Fig. 8 is about the same at orders 2, 3 and 4, and its component at the signal
frequency (a gain error) stays. A known-level loop shapes that error out of the band. The first publication of the known-level idea therefore stays at 1989.
His shaper swings over all 16 levels; a 20 to 24 bit ladder behind a typical 16x shaper sees a swing of a few codes, so the result does not carry over to upper-bit errors (our simulation: `word-length-and-the-dac.md` §3 part 1).

In audio ladders the nearest thing found is a table without feedback: a DIY project for a discrete sign-magnitude R-2R board planned to "measure each bit
voltage with a 8 1/2 digit DMM to calculate the suitable digital correction" in its FPGA, claiming "calibration to real 24 bit"
[DIY-dam1021] (forum, 2021, d; no measurement seen). Audio-gd says its FPGA "corrects" the ladder without saying how [Audio-gd-R2R1] (c).
No maker was found that says it puts measured levels inside a noise shaper; not found is not absent.

So two earlier statements in this project are withdrawn: "our idea, untested on hardware" (this topic, first version), and "Adhikari et
al. measured an off-the-shelf DAC's INL and corrected it" (topic 13): see §3.

## 3. What was measured on hardware
**Eielsen & Fleming 2017** (read in full; class b). DAC: LTC2641, 16 bits, on a commercial FPGA card; a voltage-switched resistor ladder whose
four top bits drive 15 equal segments [LTC2641]. Levels by a bench multimeter: about two hours per channel at 0.1 s per level.

| Method, same DAC | 99 Hz SINAD | 999 Hz SINAD |
|---|---|---|
| none | 93.9 dBc | 93.7 dBc |
| **noise shaping with measured levels** | **105.8** | **97.0** |
| second DAC adding the measured correction | 104.6 | 97.0 |
| large periodic high-frequency dither (needs no levels) | 104.8 | 101.0 |

At 999 Hz the two methods that use the static table end at the *same* 97.0 dB: what is left is error the table does not
contain. The authors say so: "additional non-linear effects" grow with input frequency. The dither method, which does not rely on a model, keeps more of its gain. They
also tried mismatch scrambling (DEM): 37 to 52 dB, ruined by the switching it causes, and dropped its noise-shaped version because "the increased switching rate due to
noise-shaping further deteriorated the performance". For an audio chain, 1 kHz is the relevant case, so **the demonstrated gain is 3 dB, not 12**.

**Adhikari et al. 2024** (class b, with a limit). The board's DAC was requantised to 8 bits and its spare resolution used to
*emulate* an "almost arbitrary" INL, checked with a multimeter. SINAD 62.7 dB (plain), 41.5 (with that INL), 47.1 (optimal quantiser that ignores it), 67.0 (that
knows it). Rate 1 MHz. Only their moving-horizon quantiser (horizon 2) was measured; the plain known-level shaper appears in their
simulations alone, where it equals horizon 1. So it shows that known levels work on real electronics when the error is exactly the modelled one. It shows neither the plain shaper
nor the correction of a converter's native error on hardware; for both, the evidence is the 2017 experiment above.

**Ege et al. 2025** (class: circuit simulation) puts a number on the dynamic limit. Effective bits of the known-level shaper, static levels against the
same design simulated with its transients:

| Design, rate | no correction (dynamic) | known levels, static | known levels, dynamic |
|---|---|---|---|
| 16 bit A, 1.02 MS/s | 11.1 | 14.4 | 14.3 |
| 16 bit A, 32.7 MS/s | 11.1 | 18.3 | 17.0 |
| 16 bit B, 65.5 MS/s | 6.0 | 18.7 | **5.9** |
| 6 bit A, 32.7 MS/s | 6.4 | 16.5 | 11.2 |
| 6 bit B, 65.5 MS/s | 5.4 | 16.7 | 5.4 |

Where transients dominate, the whole gain is lost. 705.6 kHz is near the slow, favourable end for a chip; a discrete audio ladder is slower than a chip, and where it falls is not known.

## 4. What breaks it (model)
N+D in 20 Hz-20 kHz, dBFS, 997 Hz, 24-bit word at 705.6 kHz, ladders with independent weight errors of 60 ppm. Computed in topic 08 (`known_level_r26.py`, shaper (1 − z⁻¹)⁵). Class e, static model.

| Ladder | Level | codes fed back | weights exact | known to 1 ppm | exact, neighbouring bits interact by 1 / 5 ppm | exact, then drift of 1 / 5 ppm |
|---|---|---|---|---|---|---|
| offset binary | −1 | −92.7 | −188.7 | −129.1 | −134.0 / −120.1 | −129.3 / −116.5 |
| | −20 | −94.3 | −188.0 | −130.1 | −144.6 / −130.6 | −131.2 / −119.4 |
| | −60 | −94.3 | −176.3 | −137.9 | −150.6 / −136.6 | −138.2 / −127.5 |
| sign-magnitude | −1 | −94.8 | −188.7 | −129.5 | −138.1 / −124.1 | −128.9 / −117.8 |
| | −20 | −114.9 | −207.6 | −150.7 | −155.3 / −141.4 | −149.7 / −133.2 |
| | −60 | −148.3 | −224.7 | −183.9 | −224.7 / −224.7 | −185.9 / −172.2 |

[Topic 08](../08-dac-architecture/r2r-ladder-dacs.md) §5 has the same for 10 and 100 ppm, with weights known to 0.1 and 1 ppm.

Readings:
- The method degrades gracefully: each case is still better than no correction. It stops being worth building when the unmodelled part is as large as the
  static error, which is what the 999 Hz row of §3 shows on real hardware.
- **1 ppm is the working figure.** Resistors with 10 ppm/K tracking lose that in 0.1 K. Only the *ratio* drift counts, so a well-coupled network does better, but a ladder of discrete
  parts will need recalibration or temperature control. Eielsen and Fleming expect periodic recalibration for the same reason [EF17-RSI].
- A dynamic error can be put in the model if it is a function of the present and previous code. Andersson et al. allowed for that in 2001 [And01]. Nobody was found to have done it on hardware.
- Any processing after our word (volume, interpolation, a DAC's own requantiser) spoils it. The DAC must convert the codes it is sent.
- **Coding.** The model must know how the ladder is built. At low level a sign-magnitude ladder has almost nothing to correct, because the big weights are idle: this is why topic 08 finds the case for this shaper depends
  on the coding. An offset-binary ladder has its error at every level.

## 5. A real converter's levels: are 16 weights enough?
The group behind [EF17-RSI] publishes the measured levels of two channels of its 16-bit DAC [PINACL-repo]. That allows a test on
a real ladder (computed here).

| Channel | INL, rms / max | model of the levels | parameters | model error, rms |
|---|---|---|---|---|
| 1 | 0.51 / 1.24 LSB | one weight per bit | 16 | 0.376 LSB |
| | | 16 levels for the top four bits + 12 weights | 28 | 0.111 |
| | | the same + a slope and a curve inside each segment | 60 | 0.044 |
| 2 | 0.56 / 1.21 | the same three | | 0.448 / 0.132 / 0.052 |

With a shaper in the loop and the output through the measured table, N+D in dBFS (channel 1 / channel 2; topic 08, `bit_additivity_check.py`, shaper (1 − z⁻¹)³):

| Feedback uses | −60 dBFS | −20 dBFS | −1 dBFS |
|---|---|---|---|
| the code (plain shaper) | −115.1 / −120.8 | −110.5 / −110.2 | −94.3 / −93.5 |
| one weight per bit | **−100.2 / −99.9** | −99.6 / −99.3 | −97.2 / −95.6 |
| segments + weights | −115.6 / −114.3 | −112.2 / −109.9 | −114.6 / −113.0 |
| the full table | −159.1 / −159.5 | −159.1 / −159.2 | −157.6 / −156.9 |

Readings (class e, on class b data):
- **One weight per bit makes low-level signals worse than no correction, by 15 to 21 dB.** The DAC does not consist of 16 independent bits: its four top bits drive 15 equal
  segments [LTC2641], and the fit spreads their errors over all codes. The right structure is needed first.
- With the right structure the gain is about 20 dB at full scale and *nothing* at −60 dBFS. A small signal crosses few codes, so what counts there is the model's
  error at those codes, not its average.
- A smooth curve inside each segment brings the model's error down again, from 0.11 to 0.04 LSB. The datasheet names a likely cause: the reference input's load depends on the code [LTC2641]. That is an interaction between bits which no list of weights contains.
- **Repeatability is the ceiling.** Two published measurement sets of one channel differ by 0.06 LSB rms (0.9 ppm of full scale), noise and drift together. How far apart in time the sets are is not stated.
- The "full table" row is not achievable: it assumes the table is the truth. It shows only that the loop itself is not the limit.
- These are static levels. On the bench the same type of DAC then lost most of the gain at 1 kHz (§3).

For our project this replaces "24 weights per channel" as the plan. The number of parameters is to be found by a superposition test, and an audio ladder of 24 bits cannot be
tabulated level by level (16.8 million codes).

## 6. The noise transfer function to use with it
- The shaper's job is now to hide the *ladder* error, which can be hundreds of LSB, so in-band depth is worth more than usual, but only down to the
  unmodelled residual. Any NTF 20 dB below that residual is enough. A 4th-order design with −48 dB in band and 3.5 dB of power gain (`optimal-high-rate-shapers.md` §3) leaves −202 dBFS at 24 bits, far below the residual of weights known to 1 ppm.
- Less out-of-band gain means fewer and smaller code jumps, hence less glitch and injection error. That argues for a low-gain design.
- A longer horizon (model-predictive or tree search) adds nothing significant with a well-chosen NTF [Adh25], and horizon 1 *is* the known-level shaper. For the patented look-ahead shaper (US 10,892,774) see
  `../13-frontier-optimal-reconstruction/frontier-quantisation.md` §3. Its possible value is
  in choosing codes with fewer large transitions, which nobody has shown on hardware.

## 7. What is left for our chain, and the order to do it in (class f)
1. **Is there a static error worth removing?** Topic 08's reading of the R26 is that its error falls with level, which all but excludes an untrimmed offset-binary ladder of 30 ppm or worse;
   the coding itself is unpublished. Modelled as a 60 ppm sign-magnitude ladder with weights known to 1 ppm, the gain is 23 dB at −1 dBFS, 5 dB at −20 and
   nothing at −60, and zero everywhere if the full-scale error sits in the output stage (`../08-dac-architecture/gustard-r26-evidence.md` §2). E1 first.
2. **Is it stable?** Measure the largest carries twice, cold and warm. A change above 1 ppm of full scale ends the idea for that DAC.
3. **What is the structure?** Coding, segmentation and superposition, by measuring the same bit step at several positions (E5). §5 shows why one weight per bit must not be assumed.
4. Only then the loop. It costs a table look-up and an addition per bit or segment, so 705.6 kHz stereo is no problem.
5. **Success criterion:** harmonics of a 997 Hz tone at −1, −20 and −60 dBFS, against the plain shaper. Expect single-digit dB at 1 kHz unless the DAC is slower to misbehave than the LTC2641 set-up of 2017.

The large periodic dither of [EF17-RSI] beat the known-level shaper at 1 kHz without any calibration, at the price of half the output range
and a strong ultrasonic tone. For a chain that feeds an amplifier directly that tone is probably not acceptable, but it is the fair competitor in any comparison.
