# Measured evidence: what external oversampling into a NOS DAC changes, and what has not been measured yet

**Summary.**
1. Published third-party measurements agree on the parts that follow from linear theory: NOS at 44.1k is about −3 dB at 20 kHz on every DAC measured (Archimago on three DACs; headphones.com on the Laiv Harmony, Holo Cyan 2 and Topping Centaurus); higher input rates bring the response "much closer to flat"; NOS leaves images that raise "THD at high frequencies" in wideband measurements [archimago-nos; hpcom-cyan2; hpcom-laiv; stereophile-may].
2. The nearest direct evidence is on our own DAC: L7Audiolab measured the Gustard R26 in NOS and OS at 48k; a 20 kHz tone in NOS produced in-band products at 4/8/12/16 kHz up to −58 dBrA and THD+N rising to 0.18 % at 20 kHz, all absent in OS mode [l7-r26]. This is partly a fault of that DAC: two other NOS ladders read 0.001 % in the same test (`gustard-r26-evidence.md` §2). But no source measures a true-NOS ladder's treble THD+N, IMD and multitone at 44.1k and at 705.6/768k through a high-quality external filter. The claim at the centre of our design (that a NOS ladder fed 705.6/768k by a long filter is as good as or better than at its native rate, apart from the filter) is therefore supported by theory, not by a direct measurement, and at 1 kHz one measurement on another ladder speaks against it (§3). Experiment E1 makes it.
3. Some DACs get worse at high input rates: the Topping Centaurus (same Holo ladder module as the Cyan 2) loses ~20 dB at 44.1k NOS and has "even more substantial issues" with HQPlayer-rate input; the Denafrips units alter the samples [hpcom-cyan2; goldensound-ares2; goldensound-tplus]. A Holo Cyan 2 measured 21 dB worse at 768k than at 88.2k with a 1 kHz tone, on one hobby bench (§3) [euphonic-cyan2]. Whether a given DAC converts 705.6k cleanly is an empirical property of that unit's firmware and clocking, not of its ladder.
4. The best ladders reach 110-111 dB SINAD at 192k (Holo Cyan 2), "more than 22 bits" low-level resolution (Holo May); a typical R2R reaches −95 to −100 dB [hpcom-cyan2; stereophile-may]. Holo's separate 1-bit DSD converter measured −116 dB THD+N at DSD128, 5 dB better than its own PCM ladder at 192k (one measurement) [hpcom-cyan2].
5. Designers converge on 705.6/768k or 352.8/384k as the internal update rate for discrete converters (dCS: 705.6/768k before its modulator; Schiit: 352.8/384k; Denafrips measured at 352.8/384k; Laiv runs a 16x ZOH internally), with Chord the outlier at 2048 Fs into a pulse array [dcs-ringdac; schiit-ygg; goldensound-tplus; hpcom-laiv; stereophile-dave].

## Contents
1. What external oversampling should change (predictions from the other docs)
2. The evidence, source by source
3. Counter-evidence and failure modes
4. Designers' choices of internal rate
5. What is missing and how to get it

---

## 1. Predictions (from `zoh-nos-mathematics.md`, `r2r-ladder-dacs.md`, `jitter-and-error-mechanisms.md`)
Feeding a true-NOS ladder 705.6k from a long linear-phase filter instead of 44.1k should:
- remove the hold droop (−3.2 dB at 20 kHz at 44.1k → −0.0115 dB at 705.6k);
- move the first image from 24.1 kHz (for a 20 kHz tone, at −4.8 dB re the tone's digital level) to 685.6 kHz (−30.7 dB, then the board's analog filter);
- remove the in-band IMD of images in downstream stages (the dCS paper's 20k + 24.1k → 4.1 kHz example [dcs-ringdac]);
- leave static ladder INL unchanged (rate independent);
- leave signed glitch error unchanged, increase unsigned injection by up to ~15 dB if it is significant, cut slew-limited
  distortion by ~24 dB (6 dB/octave), and cut the white-jitter floor by ~12 dB.
So the measurable effects are a flatter top octave, lower ultrasonic content, lower HF IMD downstream, and possibly a
small rise of a low-level floor if injection dominates. The first three are certain; the last is unknown.

## 2. The evidence (all (b), measurements by one lab each)

| Source | DAC | What was measured | Result relevant here |
|---|---|---|---|
| Stereophile [stereophile-may] | Holo May L3, NOS and OS | impulse, response at 44.1/96/192k, J-test, linearity, IMD | NOS = ZOH; −1 dB at 19 kHz (96k) and 22 kHz (192k), i.e. more than the hold alone (analog filter inferred, `discrete-and-fpga-dac-designs.md` §2.1); >22 bits |
| Euphonic Review [euphonic-cyan2] | Holo Cyan 2 | THD+N at 1 kHz against input rate, 44.1k to 768k | best at 88.2k, worst at 768k; table in §3 |
| Archimago [archimago-nos] | TEAC, RME ADI-2 Pro FS (AKM), TDA1543 NOS | response, wideband FFT | NOS −3 dB at 20 kHz; SoX 2x into the TDA1543: "less than −1dB dip", fewer HF images |
| L7Audiolab [l7-r26] | Gustard DAC-R26 (ours), NOS and OS at 48k | APx555 dashboard, linearity, THD+N vs f, white-noise response, 20 kHz FFT, DSD | SINAD 95-96 dB; linear to ~−100 dBFS; NOS = hold plus a gentle roll-off, −3 dB near 92 kHz; NOS folds 20 kHz products into band (−58 dBrA); DSD Direct 68 dB |
| headphones.com [hpcom-cyan2] | Holo Cyan 2, Topping Centaurus (same ladder module) | full APx555 suite at 192k | SINAD 111 dB, DR 126 dB; NOS 44.1k −3 dB at 20 kHz, flatter at higher rates; DSD128 −116 dB |
| headphones.com [hpcom-laiv] | Laiv Harmony (ladder straight to output, 1.2 kΩ) | full suite | ~15 bits at full scale, 110 dB DR; "NOS" is a 16x ZOH (spur at 705.6/768k); no dither in NOS |
| GoldenSound [goldensound-ares2; goldensound-tplus] | Denafrips Ares II, Terminator Plus | impulse at 2.5 MHz, linearity, multitone | "NOS" = linear interpolation; ladder at 8x; DSP disturbs tests |
| GoldenSound [goldensound-mscaler; goldensound-dave] | Chord M Scaler → DAVE | digital output of the M Scaler; DAVE analog | the M Scaler's 1M-tap filter >100 dB in <15 Hz; reviewer rates HQPlayer/PGGB higher (more taps, better shaping) |
| Stereophile [stereophile-tambaqui] | Mola Mola Tambaqui | full suite incl. 19.1 kHz image | the internal filter leaves the 25 kHz image only 38 dB down: a top DAC that would gain from an external filter |

## 3. Counter-evidence and failure modes
- **Firmware and clocking**: the Centaurus is the clearest case of a DAC whose ladder measures well but whose high-rate path
  does not (phase-noise products at 8x/16x internal OS; worse with HQPlayer input) [hpcom-cyan2].
- **Distortion against input rate** (b, one hobby bench, called "quick, preliminary" by its author, who has an upsampler of their own) [euphonic-cyan2]. Holo Cyan 2, 1 kHz, 32-bit PCM with dither, E1DA Cosmos ADC:

  | Input rate | 44.1k | 88.2k | 176.4k | 192k | 384k | 768k |
  |---|---|---|---|---|---|---|
  | THD+N, dB | −106.0 | −108.7 | −104.0 | −103.5 | −92.8 | −87.8 |

  Above 192k it loses 5 to 11 dB per doubling; the second harmonic alone rises 16 dB from 192k to 384k. The steps of a 1 kHz tone get smaller with the rate, so step size does not drive
  this error; a code-dependent error of fixed area per update would grow by 6 dB per doubling, roughly the trend (e). *Cautions:* another laboratory's analyzer read 111 dB SINAD at 192k on this model [hpcom-cyan2],
  the DAC may process high rates internally, and a 1 kHz tone says nothing about treble, where a high rate helps. Whether the R26 does the same is unknown; in its own oversampling mode, at an
  unpublished rate, 1 kHz is no worse than in NOS.
- **Hidden processing**: Denafrips; any DAC with an always-on volume, ASRC or interpolator (`interfaces-and-rate-ceilings.md` §5).
- **Ladder resolution below the source**: the Laiv's 15 bits at full scale means an external 24-bit shaped signal's low
  bits are below the ladder's error; external shaping cannot fix INL without knowing it (`r2r-ladder-dacs.md` §3, §5).
- **Forum assertions** that "upsampling to 705.6 without filtering will give very poor THD on a NOS DAC" (AudiophileStyle,
  search snippet, (d)) refer to unfiltered (sample-repeat) upsampling, which is identical to NOS (`zoh-nos-mathematics.md`
  §5) and so cannot be worse than NOS by theory; no measurement was offered.

## 4. Designers' choices of internal rate ((c) unless marked)
| Designer | Internal update rate | Stated reason |
|---|---|---|
| dCS | 705.6/768k after the filter, 5-bit at 2.822-6.144 MHz | not stated beyond modulator needs [dcs-ringdac] |
| Chord (Watts) | 2048 Fs (90.3/98.3 MHz), 4-5 bit | "with 8Fs data, the steps are large and are much more susceptible to jitter" [stereophile-dave] |
| Schiit | 352.8/384k, 20-bit | closed-form filter keeps original samples [schiit-ygg] |
| Denafrips | 352.8/384k (measured, (b)) | 1.536 MHz advertised [goldensound-tplus] |
| Laiv | 16 Fs ZOH (measured, (b)) | none [hpcom-laiv] |
| Holo | input rate up to 1536k in NOS (measured, (b)) | none found |
| Holo (HQPlayer's author, advising May owners) | feed 1.4/1.5 MHz, DAC bits 20, LNS15/NS9/NS5; his own Springs at DSD512 | NOS at 44.1/48k distorts strongly, he writes [roon-jussi2022] (d) |
| Playback Designs | DSD-type stream at ~50 MHz into discrete conversion | analog part "quite trivial" at that rate [playback-dream] |
| R26 owners (forum) | 768k (its ceiling), LNS15, 15-23 "DAC bits" | listening reports [headfi-r26] (d) |

Our computation (`zoh-nos-mathematics.md` §9; `r2r-ladder-dacs.md` §7) puts the useful ceiling for a ladder at
705.6/768k: the waveform gains above it are below 0.01 dB and the per-transition errors grow. Whether 352.8/384k is better still is open (§3). Chord's high rate makes
sense for a few-level pulse array (small steps need many updates per audio sample), not for a 20-24-bit ladder whose
steps are already small at 705.6k.

## 5. What is missing
1. For any ladder, treble THD+N and IMD vs input rate; the Cyan 2 figures in §3 are for 1 kHz only. For ours, same-unit THD+N/IMD/multitone vs input rate (44.1k NOS, 176.4k, 352.8k, 705.6k, 768k) with one external filter, on
   the R26: experiment E1 (`experiments-for-our-chain.md`).
2. The R26's output response above 90 kHz, where the shaper's band sits at 705.6k: E3.
3. Any audio ladder's glitch energy and per-bit weight errors: E4.
4. ASR's and Stereophile's full-figure data (only the text was read, not the graphs): [still to read](../still-to-read.md).
