# Instruments: what each can and cannot see of our predicted effects

1. In the audio band the R26 is the limit, not a good ADC: 7.6 µV of noise in 20 kHz at most, perhaps 4.5. A Cosmos-class ADC makes that read 0.8 to 1.9 dB high.
2. Three of the five analog questions (output rate, clock lines, bit weights) need only a 192 kHz interface at about $225. They look for lines and code errors, not for noise.
3. The other two need bandwidth. Our shaper's noise lies in the ultrasonic band; the images of 352.8k and 705.6k output lie at 333 kHz and above.
4. The cheapest single instrument for everything is a USB ADC sampling at 768 kHz with a 5 V balanced range.
5. At 24 bits no instrument can show our shaper's noise at the R26's output: it lies well under the DAC's own.

**Contents:** 1 What has to be seen · 2 The instruments · 3 Their noise against the R26 · 4 Getting below an instrument's floor · 5 Choice ·
6 What stays out of reach · 7 Software

## 1. What has to be seen

| Predicted effect | Level and place | Source |
|---|---|---|
| R26 distortion, 1 kHz full scale | −95 to −96 dB | L7 (b) |
| R26 noise | −116.4 dBFS in 20 kHz unweighted, as an upper bound; perhaps −121 | L7 (b), see §3 |
| 19+20 kHz products, 44.1k or 48k NOS | up to −58 dBc | L7 (b) |
| Images of 20 kHz at 705.6k output | −31 dBc at 685.6 and 725.6 kHz | zero-order hold (a) |
| C19 divider lines, 10 kHz tone at 705.6k | −119.2 dBc at 1.03 kHz | topic 08 (e) |
| Ladder static error | about −95 dB at full scale if it is the cause | topic 08 (e) |

## 2. The instruments

Maker's figures unless marked; none was measured here.

| Instrument | Noise | Distortion | Bandwidth | For us |
|---|---|---|---|---|
| **E1DA Cosmos ADC DM** [e1da-adc-dm] | 126-129 dB(A) stereo, 129-132 mono, by grade | THD+N −125 to −126 dB at 1 kHz, −0.5 dBFS | −3 dB at 320 kHz (768 kHz sampling) | meets every need, but read the warning below. Input 2 kΩ at the 5.3 V range: fine for the R26's 100 Ω (−0.4 dB), poor for weak outputs |
| E1DA Scaler [e1da-scaler] | buffer for the above | — | — | 200 kΩ input; not needed for the R26 |
| E1DA APU [e1da-apu] | 0.95 µV(A) through the notch | −150 dBc class at 1 kHz | 200 kHz | for DACs past −115 dB; fixed 1 and 10 kHz notch; one channel |
| **RME ADI-2 Pro FS R** [rme-man] | 120 dB unweighted, 124 dB(A), at +13/19/24 dBu | THD+N −114 dB at −1 dBFS | −3 dB at 180 kHz (768 kHz) | audio band good; misses most of the shaper's band; has the bit test |
| **QuantAsylum QA403** [cordell-qa403] (b) | 6.1 µV at 18 dBV full scale; 71 µV at 24 dBV | THD −111 to −121 dB in loop-back | usable to about 80-85 kHz | audio band only. Keep the 18 dBV range: the next one adds 21 dB of noise |
| **APx555B** [ap-apx555] | 1.0 µV | −120 dB typical | over 1 MHz | sees everything here; about $50,000 by one laboratory's account [jordan-adciso]. It cannot itself feed 705.6k: digital output stops near 200 kHz |
| RTX6001 [virtins-rtx] | — | loop-back THD −119 to −124 dB, THD+N −107 dB at 1 kHz | 90 kHz | audio band only; 200 kΩ input |
| Prism dScope Series III [dscope] | 1.4 µV | THD+N −102 dB + 1.5 µV | 91 kHz | audio band only; its floor is just 7 dB under the R26's distortion |
| **Focusrite Scarlett 2i2, 4th gen** [focusrite-2i2] | 115.5 dB(A), +22 dBu maximum | THD+N −100 dB | 192 kHz sampling | enough for A1, A3 and A5; $225 on the maker's page |
| MOTU M4, line input [motu-m4] | 115 dB(A), +18 dBu maximum | THD+N −106 dB | 192 kHz sampling | the same, with 6 dB less distortion |
| older Focusrite class [gtkc] (d) | 106 dB(A) | −90 dB | 20 kHz response quoted | A1 only |
| **PicoScope 4262** [pico4262] | 16 bits, 8.5 µV on its smallest range | THD −95 dB at 10 kHz | 5 MHz, 10 MS/s | the images and steps beyond 384 kHz; useless for in-band distortion |

**Warning on the Cosmos's −125 dB.** Its chip's data sheet gives −117 dB THD+N and describes a compensation that cancels the converter's 2nd and 3rd harmonics [es9822pro] (c). A cancelled harmonic is small at the level it was tuned for, not at every level. Check with
the range switch (`experiment-plan.md` §5, A0). For the R26 at −95 dB even −117 is ample.

Independent checks: Jordan's laboratory measured the older Cosmos ADCiso near −130 dB THD at 4 V, slightly better than the APx555's bare converter and
about 20 dB worse than its notch path at the third harmonic [jordan-adciso] (b). Archimago puts the *safe* limits without a notch at 116-120 dB dynamic range and −111 to −116 dB
THD+N for the Cosmos, 115-118 and −110 to −114 for the RME [archi-adclimits] (b).

## 3. Their noise against the R26

R26 at 5 V rms full scale. L7's graphs read 116.4 dB on average unweighted and the same A-weighted. White noise would read 2 dB better with A-weighting, so part of the residue is distortion, or a second weighting filter was active; the analyser's
manual says that its default is one [apx-manual]. Hence two cases: **high**, 7.6 µV and 54 nV/√Hz, all of it noise; **low**, 4.5 µV and 32 nV/√Hz (−121 dBFS), an estimate. Computed in `scripts/adc_limits.py` (e).

| Instrument and range | Own noise, 20 kHz | R26's noise reads high by (high / low case) |
|---|---|---|
| APx555B | 1.0 µV | 0.1 / 0.2 dB |
| Cosmos DM, 5.3 V, mono, grade B | 2.4 µV | 0.4 / 1.1 dB |
| Cosmos DM, 5.3 V, stereo, grade B | 3.3 µV | 0.8 / 1.9 dB |
| QA403, 18 dBV | 6.1 µV | 2.2 / 4.6 dB |
| RME, +19 dBu | 6.9 µV | 2.6 / 5.3 dB |
| MOTU M4 | 13.8 µV | 6.4 / 10.2 dB |
| Scarlett 2i2 | 20.6 µV | 9.3 / 13.5 dB |
| QA403, 24 dBV | 71 µV | 20 / 24 dB: cannot see it |

The instrument's part can be subtracted as power once it is known (capture with the input shorted). Under 2 dB that is safe; above 10 dB it is hopeless. A steady line is another matter: it needs only a longer capture.

Flat TPDF at 705.6k would raise the audio band by 0.001 dB at 24 bits, 0.2 to 0.5 dB at 20 and 11 to 15 dB at 16.

**Consequence:** a shaper test runs at 16 or 20 bits, and an ADC sampling at 384 kHz already sees much of the noise. A test at 24 bits can only show that nothing changes.

## 4. Getting below an instrument's floor

- **Average power** to steady the noise reading. It does not lower the noise; it narrows the spread, so a small line stands out.
- **Lengthen the FFT** to lower the noise per bin, 3 dB for each doubling. The line stays. This finds steady lines only.
- **Average synchronously** (add waveforms in step) to lower the noise itself, 3 dB for each doubling. It needs a repeating signal and a common clock, or a capture resampled to
  the DAC's clock with a pilot tone.
- **Notch the tone** so the ADC never sees it. This removes the ADC's distortion, not its noise relative to the DAC's.
- **Subtract the source** (Cordell's distortion magnifier [cordell-dm]). It needs a clean analog copy of the signal, so it suits amplifiers, not DACs.
- **Two ADCs on one output, cross-spectrum** [rubiola2010]. The common part stays, the ADCs' own noise falls as 5·log10(m) dB: 10 dB after 100 averages, 20 dB after 10,000. It
  can also read too *low* when the splitter injects opposite noise into both sides [hati2016]. For the R26 the gain would be the 1 to 2 dB above, so it is not worth doing.

## 5. Choice

**To start:** any borrowed or bought interface with a balanced line input that takes 5 V rms (+16.2 dBu) and samples at 192 kHz. It answers A1, A3 and A5. Its distortion is only 5 to 11 dB below the R26's, so harmonics near −100 dB are shared between the two; the lines of
A3 and the code pattern of A5 are not affected, because the ADC cannot make them.

**For everything:** one stereo ADC with 768 kHz sampling and a range just above 5 V rms. The Cosmos ADC DM is the only instrument read here that meets this below analyser prices; the shop read asks 499 euro
[audiophonics-dm]. Take the lowest range that holds the DAC's full scale, and drive it a little below full scale. A pair of XLR cables is the only other need. It is worth its extra cost only if A4 or A2 is wanted.

## 6. What stays out of reach

- **−170 dB intermodulation, filter differences below −200 dB:** no analog instrument, and no DAC, gets there. They are digital facts and are tested digitally.
- **Image levels above 384 kHz:** a 768 kHz ADC cannot represent them, and may fold them down. A 10 MS/s oscilloscope sees the −31 dBc images easily.
- **A few picoseconds of random jitter:** needs a phase-noise analyser at the clock, not an audio capture. The class exists (TimePod 5330A: 0.5 to 30 MHz input, two-channel cross-spectrum, floor below −165 dBc/Hz at 10 kHz offset at 25 MHz [timepod]);
  audio oscillators are quoted near −100 dBc/Hz at 10 Hz and −169 dBc/Hz far out [cchd957]. No question in the plan needs it.
- **Whether anyone hears it:** see topic 05.

## 7. Software

- **Python on saved captures** is the plan's choice: every setting is in the script, the file can be re-read later, and A5 needs it anyway.
- **REW** [rew-rta] suits a live look and level setting. Three settings matter: a Blackman-Harris 4 or 7-term window; *not* taking the fundamental from the generator when DAC and ADC have separate clocks (its manual warns that harmonics are then misplaced); and
  distortion limits set by hand. It accepts a notch filter's response as a calibration file.
- **Multitone Analyzer** [pkane-multitone] plays and records by itself, to 384 kHz. That bypasses our flow, so use only our own files and captures for results.
- ARTA was not read.
