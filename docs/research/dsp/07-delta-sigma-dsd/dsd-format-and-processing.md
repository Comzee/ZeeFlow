# DSD as a format, and processing in the DSD domain

**Summary.** DSD is the raw output of a 1-bit modulator at 64 × 44.1 kHz (SACD), now also 128x to 1024x in files.
The Scarlet Book fixes the reference (0 dB SACD = 50 % modulation), the peak limit (20/28 in any 28 bits, +3.1 dB),
a long-term limit (+1.5 dB), an ultrasonic limit (40-100 kHz content ≤ -20 dB SACD) and lossless DST
compression on disc. Nothing can be done to a 1-bit stream without re-modulating it: volume, mixing, EQ and rate
conversion all mean "decimate to multi-bit, process, modulate again", either explicitly (most software and DAC
chips) or inside a structure that filters the bitstream and feeds a new loop (Cirrus's DSD processor, HQPlayer's
SDM-to-SDM "integrators"). DSD-to-PCM conversion needs a low-pass with about 100 dB stopband from where the
shaped noise would alias into the audio band; the choice of its corner (24 kHz to 400 kHz) is the main audible-band
and ultrasonic-noise decision.

## Contents
1. The SACD format facts that matter for a modulator
2. DST lossless compression
3. Transport (pointer)
4. DSD to PCM
5. Processing DSD: volume, mixing, rate conversion
6. Ultrasonic noise per rate (computed here)
7. What this means for our chain

---

## 1. SACD format facts (Scarlet Book Part 2, v2.0, Annexes A-F [SB2], read: annexes D, E, F)

| item | value | where |
| --- | --- | --- |
| sample rate | 64 × 44.1 kHz = 2.8224 MHz, 1 bit per channel | main text |
| level reference | 0 dB SACD = sine with peak at 50 % of the theoretical maximum | D.2 |
| measurement filter | levels measured after a 50 kHz, 30 dB/oct Butterworth low-pass | D.1 |
| peak limit | modulation level `(28 − 2N)/28` over any 28 bits (N ones) ≤ 20/28: +3.10 dB SACD | D.3.1 |
| long-term limit | "L-Level" (peak hold 258 ms, then 64 ms low-pass) ≤ +1.51 dB SACD | D.3.2 |
| ultrasonic limit | RMS of signal + noise in 40-100 kHz (30 dB/oct band filters, averaging coefficient 2^-19) ≤ RMS of a -20 dB SACD sine | D.4 |
| analog output | 2 V RMS for 0 dB SACD; post-filter ≤ 50 kHz, ≥ 30 dB/oct recommended; DC offset < -50 dB SACD; bit 1 = rising voltage | Annex E |
| DST frames | 75 per second; multichannel area must be DST-coded | main text, Annex F |

Practice departs from the book: Archimago found Sony's 1999 *Thriller* SACD reaching almost +7 dB SACD, beyond
28/28 [Arch22]. AKM's datasheets say the DSD peak level "should be in the range of 25 % ~ 75 % duty according to
the SACD format book" [AK4497]; Cirrus specifies its DSD performance at "0 dB-SACD = 50 % modulation index"
[CS43198].

## 2. DST lossless compression

DST (Direct Stream Transfer) is a three-step lossless coder: framing, prediction of each bit by a FIR prediction
filter (coefficients sent per frame/segment), and arithmetic coding of whether the prediction was right, with
probability tables sent per frame [J10 §10.1; SB2 Annex C]. Annex F limits a frame's erroneous predictions to
half its samples. Janssen designed a look-ahead modulator whose cost includes predictability by the DST filter:
about 20 % better compression with no loss of SNR or stability, and no noise modulation [J10 ch. 10-11]. Reiss,
Reefman, Janssen and Sandler tried lossy "PGM" bit-flipping for a constant-rate stream and judged the SNR losses
unacceptable [RRJS02]. Relevance for us: none at playback (we never write discs), except that DST explains why
DSD64 stayed the disc rate (4.7 GB holds 74 min of stereo + 6-channel only with DST [RRJS02]).

## 3. Transport

DoP v1.1 and native DSD over USB/I2S are covered in the [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md); not repeated. Note for a modulator: DoP
carries 16 DSD bits per 24-bit PCM frame, so DSD256 needs a 705.6 kHz PCM link and DSD512 1.4112 MHz.

## 4. DSD to PCM

A DSD-to-PCM converter is a decimation filter. The shaped noise rises from about -160 dB/Hz at 20 kHz to near
0 dB total above 100 kHz at DSD64 (structures doc §6); every band that folds onto 0-20 kHz at the PCM rate must
be suppressed below the in-band floor.

**Worked number (own estimate, (e)).** DSD64, 5th-order `H∞ = 1.5` loop, decimated to 88.2 kHz: the bands that
fold onto 0-20 kHz start at 68.2 kHz. Noise density there is about -75 dB/Hz re 0 dB SACD (from -27 dB in
40-100 kHz), the in-band floor about -164 dB/Hz (121 dB SNR in 20 kHz), so the filter needs ≈ 90 dB of
attenuation from 68 kHz and ≈ 95-100 dB from 100 kHz up (where the total noise is near 0 dB). At 176.4 kHz output
the first folding band starts at 156 kHz. These are ordinary multistage decimator figures (topic 03, topic 05 own
the filter design).

**Products' choices** (vendor descriptions):
- HQPlayer: "noise filters" standard / low / high-order / sac (sliding average) / wec, wec2 ("weighted element
  converter … optimized to closely match DSD/SACD specification. Non-ringing linear-phase") / slow, medium, fast
  (lp or mp) / brickwall (cut at 25, 50, 100, 200, 400 kHz for DSD64 … DSD1024), and conversion algorithms from
  "traditional recursive" to "sinc-M" (million taps); DSD files "should typically have 6 dB of headroom", hence an
  optional "6 dB gain" [HQP6man §4.4].
- JRiver's default "Safe" filter cuts at 24 kHz; Saracon and AudioGate leave more ultrasonic content
  [Arch14].
- DAC chips: AKM's DSD filter (AK4497) is -0.77 dB at 20 kHz, -5.25 dB at 50 kHz, -18.8 dB at 100 kHz in its
  normal setting, -0.19/-5.29 dB at 20/100 kHz in its wide setting, frequencies doubling at 128x [AK4497];
  Cirrus applies "50-kHz Scarlet Book recommended filtering … directly to the DSD stream without an intermediate
  decimation stage" [CS43198]; TI's PCM179x run DSD through an analog FIR with four responses (fc 185, 85, 90,
  94 kHz; gains +0.3 to -6.6 dB re PCM at 50 % modulation) [TI-1795].

## 5. Processing DSD: volume, mixing, rate conversion

- **Why re-modulation is unavoidable.** Any gain other than ±1, any sum of two streams, any filter produces
  multi-bit values; returning to 1 bit is a new modulation with its own noise and stability (Grimm: "Any
  processing of a 1 bit data stream … to go from 1.5 or 5 or 24 bits to 1 bit however is no lossless process"
  [Grimm]; Weiss: processing requires conversion to PCM [Weiss]).
- **Explicit route**: DSD → PCM (e.g. 352.8 kHz/32-bit float or "DXD") → process → PCM → DSD. Cost: two
  conversions; the decimation low-pass removes everything above its corner.
- **Correction-path route** (forum account of Sony's 1998 editing prototype and patents US 5,835,043 and US 5,946,402, category (d), patents not read [ASR-1bit]): the DSD stream is only delayed; the audio band is decimated to PCM, processed, and the *difference* is upsampled and added to it, then
  re-modulated. The unchanged part never passes the decimation filter, but the source's ultrasonic noise all goes into the new modulator. No advantage for us: our decimator is transparent in band, and we want that noise gone (judgement).
- **Filter and modulator in one loop** (Casey and Angus, 1993 [CA93]): a second-order audio filter whose feedback is taken after the 1-bit quantiser, so input and feedback are single bits and most multipliers become switches. The section has order 2 + N, and its shaper's zeros must cancel the audio filter's poles. Simulated once, an
  8th-order low-pass from four sections at 1 MHz, shown as two spectra without figures. Every section re-quantises to 1 bit, so noise adds per section. It saves hardware, which we do not need to save (judgement).
- **In-loop route**: filter the bitstream with a short FIR/IIR (an "integrator") and feed the multi-bit result
  straight into a new modulator at the same or higher rate. HQPlayer's SDM→SDM options are of this kind: IIR
  (50 kHz bandwidth re DSD64), IIR2 (25 kHz, "minimize residual noise"), IIR3 (30 kHz), FIR, FIR2 (50 kHz), FIR-bl
  (24 kHz, cut by 45 kHz), FIR-bw (21.5 kHz, cut by 30 kHz), CIC; conversion profiles wide / narrow / XFi
  ("extreme fidelity medium bandwidth", default) [HQP6man §4.5]. Cirrus's on-chip DSD processor does volume and
  mixing this way [CS43198].
- **Rate conversion DSD64 → DSD256+** is the in-loop route with a higher output rate: the source's own ultrasonic
  noise (from 20-25 kHz up) must be removed by the "integrator" filter, otherwise it is re-modulated into the new
  stream; this is why the integrators' bandwidths are 21.5-50 kHz re DSD64. The DSC1 designer recommends it for
  DSD64 sources on his DAC [DSC1-390].
  What the trade does with it (vendor statement, NativeDSD, 2026-11-18 [NDSD-noise]): their higher-rate editions
  made from a label's DSD master keep "much of its noise profile", since they "don't apply corrective filtering",
  so "a DSD256 made from a DXD master and a DSD256 converted from a DSD64 master are the same rate with measurably
  different ultrasonic signatures". A DSD256 or DSD512 download is therefore no guarantee of a clean 25-100 kHz
  band; check the spectrum (judgement).
- **Volume in DACs**: AKM has a "volume bypass" DSD mode (DSDD) [AK4497]; Cirrus a "Direct DSD Mode" bypassing
  its processor (dynamic range 116 dB A-weighted at 64x, THD+N -105 dB at 0 dB SACD) [CS43198]; ESS chips run
  DSD through a "DSD FIR", then the same volume, IIR, ASRC and multi-bit modulator path as PCM [ES9039].

**DSD-wide.** Editing workstations such as Sonoma kept the DSD sample rate (2.8224 MHz) but carried **8-bit words** between operations, so a gain change or a cross-fade
no longer needs a return to 1 bit each time; only the final step does [AS-20415, PF66, snippets and one page read; secondary, no specification found; the primary source is probably Thorpe et al., "DSD-Wide. A Practical Implementation for Professional Audio", AES 110 (2001), 5377, not read [ASR-1bit]]. In this topic's terms it
is multi-level delta-sigma: 256 levels can be dithered properly, so repeated processing adds little. Its cost is the noise already in the DSD64 source, which stays in the
wide signal. For us it offers nothing over double-precision PCM (judgement).

**Where 1-bit coding comes from.** Error feedback around a coarse quantiser is in C. C. Cutler's Bell Labs patent (filed 1954); Inose, Yasuda and Murakami named delta-sigma
modulation in 1962 [MT-022; Razavi16]. Philips' "Bitstream" DAC chips of around 1990 brought 1-bit conversion into CD players [Philips-BS, opening read].

## 6. Ultrasonic noise per rate (computed here; full table in `structures-and-ntf-design.md` §6)

In dB re the 0 dB SACD sine (power 0.125); the 40-100 kHz Scarlet Book limit is -20.

| rate, design | 20-50 kHz | 40-100 kHz | 100-200 kHz | 200-500 kHz |
| --- | --- | --- | --- | --- |
| DSD64, 5th order H∞ 1.5 | -61 | -27 | -13 | -3 |
| DSD64, 7th order H∞ 1.5 | -57 | **-18.5** | -13 | -3 |
| DSD128, 5th order H∞ 1.5 | -95 | -60 | -27 | -10 |
| DSD256, 7th order corner 200k | -124 | -77 | -30 | -21 |
| DSD512, 7th order corner 400k | -169 | -122 | -76 | -25 |
| DSD1024, 7th order corner 400k | -177 | -131 | -86 | -35 |

From DSD256 up, the 40-100 kHz band is 50-110 dB under the limit and the question becomes only what the DAC's
analog filter and the amplifier do with noise in the 0.2-2 MHz region (`dsd-dacs.md`).

## 7. What this means for our chain

1. Our modulator's input reference: map full-scale PCM to 50 % modulation (as HQPlayer and SoX do) and allow
   peaks to 0.714 only through the limiter; enforce the 28-bit window rule.
2. Keep DSD sources out of the 1-bit domain for processing: decimate with a long linear-phase filter into our
   double-precision PCM chain, process, re-modulate at the output rate. An in-loop SDM→SDM path only pays if a
   measurement shows it beats this.
3. For DSD-to-PCM output, offer a "SACD-like" 50 kHz response and a brickwall at the DSD rate's clean bandwidth.
   One second-hand caution: a forum author reports that Philips' blind tests (Nuijten and Reefman, AES 110, 5399, not read) found low-pass filters at 80 and 100 kHz undetectable but one at 50 kHz detectable, for a reason Philips left open [ASR-1bit, category (d)]. A reason to offer an 80 kHz choice too, not evidence of audibility.
