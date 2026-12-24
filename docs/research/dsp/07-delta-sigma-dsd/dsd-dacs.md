# What DSD DACs do with a 1-bit stream

**Summary.** Very few DACs convert the 1-bit stream as it is. Four families exist: (1) chips that filter the
stream and re-modulate it with their own multi-bit modulator (ESS, most AKM modes, Cirrus with its DSD processor
on); (2) "direct" paths that feed the bits to a switched array through an analog FIR (TI PCM179x, AKM volume
bypass, Cirrus Direct DSD); (3) discrete FIR-DACs built round a 1-bit shift register and weighted resistors (T+A,
Signalyst DSC1: "direct 1-bit, 33-level"); (4) FPGA designs that convert every input to their own 1-bit stream
(PS Audio DirectStream: everything to DSD128). Computed here: for white clock jitter on a plain 1-bit output,
in-band error falls 6 dB per halving of jitter and **rises** 3 dB per doubling of the DSD rate (10 ps rms: 96 dB
at DSD64, 84 dB at DSD1024, re 0 dB SACD); FIR-DACs reduce this because their taps low-pass the transitions.
Measured DAC results through ADCs are 105-120 dB at best, far above any software modulator's floor, and some
DACs get worse, not better, at DSD256/512. Deep treatment of DAC hardware is topic 08's.

## Contents
1. The four families
2. Non-idealities of 1-bit conversion: ISI, jitter, element mismatch
3. Why higher DSD rates (sometimes) measure better
4. Measured results
5. What this means for our modulator

---

## 1. The four families

| family | examples | what happens to the bits | source |
| --- | --- | --- | --- |
| filter + re-modulate | ESS ES9039PRO, ES9038, ES9026 | "DSD FIR" → volume → THD compensation → IIR → ASRC → noise-shaped multi-bit modulators, the same path as PCM | [ES9039 block diagram] |
| | AKM AK4497/4499 (normal path) | DSD filter (-0.77 dB at 20 kHz, -18.8 dB at 100 kHz at 64x) with volume; "volume bypass" mode available | [AK4497] |
| | Cirrus CS43198 | "patented on-chip DSD processor" does volume and the "50-kHz Scarlet Book recommended filtering … directly to the DSD stream without an intermediate decimation stage"; "Direct DSD Mode is also provided to bypass the DSD processor" | [CS43198] |
| direct with analog FIR | TI PCM1792A/1794A/1795 | bits clocked into an internal analog FIR with four selectable responses (fc 185, 85, 90, 94 kHz), gains +0.3 to -6.6 dB re PCM | [TI-1795] |
| | AKM DSDD = 1 | "Volume bypass": output volume and zero detect off | [AK4497] |
| | Cirrus Direct DSD | 116 dB DR (A-wt), THD+N -105 dB at 0 dB SACD, 64x high-gain mode | [CS43198] |
| discrete FIR-DAC | T+A DAC 8 DSD, PDP 3000 HV | "a 'weighted sum of delayed samples' … similar to a FIR filter with a 1-bit delay line, the taps of this line driving signal switches … summed via weighting resistors"; "literally a jitterfree clock" needed (Wiemann) | [TA-HFN15] |
| | Signalyst DSC1 (open hardware, 2014) | "Direct 1-bit, 33-level converter": a 32-tap shift register into equal resistors (an analog CIC whose corner scales with the rate) plus a fixed Sallen-Key; "optimized for DSD256+"; no PCM | [DSC1-390; DSC1-424/425] |
| FPGA re-modulator | PS Audio DirectStream | every input upsampled to 30-bit at 28.224 MHz, ×5 down to 5.6448 MHz, volume (50-bit), a 1-bit SDM at DSD128, video amplifiers and an output transformer; Mk2: input to 56.448 MHz/1-bit then shaped to 5.6 MHz/1-bit | [Stph-DS; HFN-DS2] |

HQPlayer's designer counts the elements: ESS 64, DSC1 32, recent AKM 128 at 5.6/6.1 or 11.2/12.3 MHz
[Roon-JL]. In family 1 the user's modulator only matters as far as it reaches the DAC's internal filter; its
in-band floor is then replaced by the chip's own. In families 2 and 3 the stream's own noise and pattern reach the
analog domain.

Holo Audio (separate ladders for PCM and DSD), Denafrips and the Gustard R26 are covered in `../08-dac-architecture/discrete-and-fpga-dac-designs.md` and
`gustard-r26-evidence.md`. The result that matters here: the R26's "DSD Direct" mode measured only 68 dB, and topic 08 advises **against building DSD output for that
DAC** unless a new measurement contradicts it. No modulator quality can repair such a stage.

## 2. Non-idealities of 1-bit conversion

- **Inter-symbol interference (ISI) and unequal rise/fall times.** The area of each output pulse depends on
  whether the level changed, so the error is an impulse at every transition: signal-dependent, hence distortion
  and noise modulation. Risbo's model: with rise and fall unequal, the error is a fixed amount on each low-to-high step and zero otherwise, which contains second harmonic and folded-down noise. For his 8th-order modulator at 32x a rise/fall difference
  under 24 ps is needed for 100 dB SNR; pulse and return-to-zero outputs avoid it only if they settle fully between pulses [Risbo94 App. C.4.4]. Return-to-zero coding
  or an equal-transition-count code removes the dependence at the cost of more transitions [M96 App. E.2.2].
  Forum measurement (category (d)): in the DIYAudio "Return-to-zero shift register FIRDAC" project (a four-tap
  balanced FIRDAC built from 74LV574 shift registers, clock doubled with zeros inserted between bits), its
  designer reports that the non-RTZ DSC 2.5.2, fed by the same sigma-delta modulator, shows a similar low-level
  distortion spectrum about 20 dB worse [DIYA-RTZ #1, pointing at posts #35-#88, #764 and DSC2 thread post
  7407497; the measurement posts themselves were not read]. That is the size of the ISI term RTZ removes, in one
  build. On the modulator side the same term can be shaped away in band by holding the stream's L→H edge count
  constant per word (`word-placement.md` §7: at DSD1024 +31 dB SNR and +46 dB THD against a plain loop, under a modelled ISI).
- **Reference (rail) modulation.** A 1-bit output stage switches between two references, so any sag of a rail
  under load is multiplied by the signal: "if all of a sudden that rail sags a little bit, it becomes direct
  distortion" (Ted Smith, designer of PS Audio's discrete DSD DAC, [PSA-Ted 04:02], vendor statement). The same
  talk describes chip DACs as running "four bits with noise shaping" with dynamic element matching to randomise
  element errors [PSA-Ted 05:33], i.e. the filter-and-re-modulate family of §1.
- **"Variable excess phase" (ESS's view, vendor claim).** ESS's Martin Mallinson (RMAF 2011 talk) argues that in
  a plain 1-bit loop the time between output edges grows with the signal (few edges at 0.6 of full scale), so the
  loop's effective delay varies with amplitude; that signal-dependent excess delay is why such a loop cannot be
  unconditionally stable, and an audible residue remained "even if it passes all the tests". ESS's Hyperstream
  "looks like a pulse width modulator in a noise shaping loop", with constant edge timing, and its last
  artefact-removing feature made listeners unable to tell it from the reference [Mallinson-RMAF11, about
  44:00-46:45; no details or measurements given]. The constant-timing idea is the same one a K-slot
  pseudo-multi-bit word gives a 1-bit stream (`hqplayer-modulators.md` §6) (judgement).
- **Clock jitter.** Again only on transitions. For non-accumulated (white) jitter of rms `σ_t`, the error variance
  is about `σ_t² · var(y[k] − y[k−1]) / T²` [Risbo94 App. C.4.3, eq. C.4, after his ref. 14; also M96 App. E.2.1]. With `y = ±1`,
  `var(Δy) = 4ρ` where ρ is the transition density, and assuming the error is white, the in-band (B = 20 kHz)
  error power is `8 ρ B f_s σ_t²`.
  **Computed here**: ρ = 0.73 at zero input and 0.64 at A = 0.5 for our 5th and 7th-order `H∞ = 1.5` loops, at
  every rate (`H∞`-shaped noise is mostly high-frequency, so most samples are transitions). Risbo's 8th-order loop had `var(Δy)` 2.7, i.e. ρ = 0.68, and needed 7 ps for 100 dB at 32x and amplitude 0.4;
  the formula gives 6.9 ps. Then, re 0 dB SACD:

  | σ_t (rms) | DSD64 | DSD256 | DSD1024 |
  | --- | --- | --- | --- |
  | 10 ps | 95.8 dB | 89.8 dB | 83.8 dB |
  | 1 ps | 115.8 dB | 109.8 dB | 103.8 dB |
  | 100 fs | 135.8 dB | 129.8 dB | 123.8 dB |

  So a plain 1-bit output needs sub-picosecond white jitter at DSD256+ to stay below 110 dB. The ρ change with
  level (0.73 → 0.64) makes jitter noise level-dependent by 0.6 dB. Two caveats: real clock phase noise is not
  white (close-in phase noise behaves differently); and in a FIR-DAC all taps switch on the same edge, so the
  jitter error is weighted by the FIR-filtered transition sequence. For N equal taps that is about 10·log10(2ρN²) lower: 20 dB for 8 taps, 26 for 16, **32 dB for
  32 taps**, 38 for 64 (computed on a DSD256 stream, `scripts/exam7_firdac_jitter.cpp`), so the table applies to one-element DACs only
  (Wiemann's "jitterfree clock" remark shows the designers know the sensitivity remains).
- **Element mismatch.** A 1-bit, one-element DAC is inherently linear (two levels define a line); a FIR-DAC with
  mismatched tap resistors only changes its filter response, not its linearity, because each tap still sees a
  1-bit signal. This is the real argument for 1-bit at the DAC: linearity without element matching. A multi-level
  DAC needs dynamic element matching (DWA etc.) and its mismatch noise is then shaped.

## 3. Why higher DSD rates (sometimes) measure better

1. The modulator's in-band floor is not the reason: it is far below the DAC's at any rate ≥ DSD64 with order ≥ 5.
2. Ultrasonic noise: at DSD64 the noise reaches -13 dB re 0 dB SACD in 100-200 kHz (structures doc §6); analog
   stages with limited slew rate or bandwidth intermodulate it into the band. At DSD256 the same band is 30-60 dB
   lower. The DSC1 measurements show the "ultrasonic noise bump … completely gone" at 22.6 MHz and "very low"
   at 11.3 MHz [DSC1-424].
3. FIR-DACs with a fixed number of taps have a corner proportional to the rate (DSC1: the CIC corner "moves up as
   the sampling rate is increased" [DSC1-425]), so higher rates give a flatter, less ringing audio-band response
   from the same hardware.
4. Against: jitter sensitivity grows 3 dB per doubling (§2), some chips are not specified at the top rates (AK4493:
   "Analog characteristics are not guaranteed with DSD512 datastream" [Arch22]), and several DACs show overload or
   raised noise at DSD256 with +3.1 dB SACD signals [Arch22].

## 4. Measured results (through DAC and ADC)

| device | finding | source |
| --- | --- | --- |
| Topping D10 Balanced | DSD64/128 THD+N close to PCM 24/96; DSD256 about 6 dB worse, noise raised ("some DAC overload" at +3.1 dB SACD) | [Arch22] |
| Topping DX3 Pro (AK4493, DSD direct) | up to DSD256 close to PCM; DSD512 loses THD+N through a rising 3rd harmonic, not noise | [Arch22] |
| TEAC UD-501 (PCM1795) | DSD 6 dB below PCM level with analog FIR1 (datasheet gain -6.6 dB) | [Arch22; TI-1795] |
| RME ADI-2 | DSD64 → DSD256 improves; levels within 1 dB of PCM | [Arch22] |
| Oppo UDP-205 (ES9038PRO) with HQPlayer | DSD64 noise rising to -75 dBFS at 80 kHz with DSD5 | [Arch19] |
| Cirrus CS43198 (datasheet) | Direct DSD: DR 116 dB A-wt, THD+N -105 dB; with its DSD processor and magnitude compensation THD+N -98 dB | [CS43198] |
| ESS products in general | "noise-floor modulation once the signal gets larger than a one segment span of the output DAC … ripple sine with 64 periods"; "In DSD mode, the glitches are there as well but average out into broadband noise" (reader comment, category (d)) | [Arch22 comments] |
| software decode of the same files (ideal DAC) | DSD512 5th-order noise "down into -200 dB" | [Arch22] |

## 5. What this means for our modulator

1. For DACs of family 1, deliver the rate the chip handles best and leave its 40-100 kHz content low; the chip
   re-modulates anyway. Measure per DAC.
2. For families 2 and 3 (our speaker DAC is the Gustard DAC-R26 fed by the Holo Red streamer; its DSD
   path is classified in `../08-dac-architecture/`), the stream itself reaches the
   analog domain: our NTF choice (corner, `H∞`) and the transition density matter, and a pattern-aware output
   (e.g. limiting transition density, or a multi-level word mapping matched to the DAC's tap count) is a
   design lever (see `own-modulator-path.md`).
3. Do not assume higher rate = better: test DSD256 vs DSD512 vs DSD1024 per DAC with +3.1 dB SACD signals.
