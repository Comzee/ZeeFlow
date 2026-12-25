# 08 — The DAC as the other half of the system

Our samples end in a digital-to-analog converter, and what the DAC does to them decides whether oversampling outside
it helps. A chip DAC (ESS, AKM, Cirrus, TI) always re-processes our samples: it interpolates them with a short filter or
holds them, runs a multibit delta-sigma modulator, scrambles its unit elements, and filters the result in analog; feeding
it 705.6k only replaces its 8x filter. A discrete ladder (R-2R) DAC in true NOS mode converts our samples directly, so
our filter, our word length and our noise shaper become the whole digital half of the conversion. That makes the
ladder's own errors (resistor mismatch, glitch, slew, its analog stage) the thing to understand. This topic covers the
architectures to datasheet and paper level, the mathematics of the hold, the error mechanisms by rate and format, the
interfaces that cap the rate, what has been measured, and what we should measure on our speaker DAC, the
Gustard DAC-R26, which our chain feeds at 705.6/768k over I2S-HDMI. Everything computed here is in `scripts/`; every
claim's source is in [`sources.md`](sources.md); what could not be reached is in [still to read](../still-to-read.md).

Evidence classes used throughout: (a) established theory, (b) measured by a third party, (c) vendor claim, (d) forum
opinion, (e) our own derivation or computation, (f) our judgement.

## The ten things to know

1. **"Filter bypass" on a chip DAC never bypasses the modulator.** TI's external-filter mode, AKM's EXDF and ESS's OSF
   bypass replace only the 8x FIR; the chip then holds each sample (a zero-order hold at the input rate), modulates to
   5-7 bits, applies DWA and filters in analog; ESS also keeps a 16x IIR and an ASRC unless run synchronous. At
   705.6/768k in normal mode ESS quietly switches to a short filter (ES9039PRO: 62 dB at 0.68 fs), while AKM's AK4191
   keeps a sharp 150 dB interpolator even in EXDF, so it never holds our samples. (a/c)
   → [`chip-dac-signal-chains.md`](chip-dac-signal-chains.md) §1-4.
2. **A chip's own filter spans 60-110 input samples; a sinc-M-class external filter about 65,536.** That is the whole
   engineering case for external oversampling into a chip DAC; what remains of the chip is its modulator noise and
   analog stage. (c/e) → [`chip-dac-signal-chains.md`](chip-dac-signal-chains.md) Table 1.1.
3. **At 705.6k the hold costs 0.0115 dB at 20 kHz and the first image of 20 kHz is at −30.7 dB; the noise shaper's
   200-350 kHz band is not an image** and passes the hold almost untouched, but it is small: even a fifth-order binomial shaper
   totals −69 dBFS at 16 bits. The music's images are larger. The R26's own analog filter is gentle: one pole near
   92 kHz, −0.2 dB at 20 kHz (L7Audiolab's NOS graph). (e/b)
   → [`zoh-nos-mathematics.md`](zoh-nos-mathematics.md) §1-2, §8; [`gustard-r26-evidence.md`](gustard-r26-evidence.md) §2.
4. **Linear settling is a filter, not distortion; slew is distortion, and it falls 6 dB per doubling of the rate**
   (6 kHz through a 2 V/µs stage: −51 dB at 44.1k NOS, −74 dB at 705.6k). This corrects the [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md)'s
   settling-margin view. (e) → [`zoh-nos-mathematics.md`](zoh-nos-mathematics.md) §5-6.
5. **A high rate keeps a ladder's treble distortion out of the audio band.** Static mismatch does not depend on the rate at low
   frequencies, but its treble harmonics fold back at low rates: in our model 705.6k gives 20-26 dB less in-band distortion than 48k NOS on a
   19 kHz tone. Our R26 is not an example of that mechanism, as this page used to say. Its 20 kHz tone at 48k NOS reads −55 dB, against
   −100 dB for a Holo Spring 3 in the same laboratory. That excess is dynamic; its cause is unknown. Its oversampling mode removes the
   folded lines, and 705.6k should too, but nobody has measured that. (e/b)
   → [`r2r-ladder-dacs.md`](r2r-ladder-dacs.md) §3; [`gustard-r26-evidence.md`](gustard-r26-evidence.md) §2.
6. **Glitch has two rate laws.** Signed bit-skew error is a first difference and rate independent; unsigned per-toggle
   injection grows ~3 dB per doubling (+15 dB from 44.1k to 705.6k for equal switches). Large ultrasonic noise can dither
   a bad mid-scale step in an offset-binary ladder, which is published theory (Eielsen and Fleming 2017), at the price of
   more toggles. With a fifth-order shaper at 16 bits the gain in our model is
   11 dB at −90 dBFS and 4 dB at −60, on an offset-binary ladder only; at 24 bits it is nil. (e/a)
   → [`r2r-ladder-dacs.md`](r2r-ladder-dacs.md) §4, §4b.
7. **Jitter sensitivity depends on step size, not on "high rates"**: white-jitter error ∝ fs·E[Δx²]. For the same ps
   figure multibit NRZ PCM gets 3 dB *better* per doubling (10 kHz, 100 ps: −105 dB at 44.1k, −116.5 dB at 705.6k),
   while DSD switched directly as one bit gets 3 dB worse (most DAC chips filter it to multibit first). For the same phase-noise *density* the PCM error does not depend on the rate,
   and close-in phase noise never does. In NOS the R26's own clock does not time its I2S input (the maker, quoted by a user),
   so the receiver's clock counts. (e, checked by Monte Carlo; c for the R26) → [`jitter-and-error-mechanisms.md`](jitter-and-error-mechanisms.md) §1-2;
   [`gustard-r26-evidence.md`](gustard-r26-evidence.md) §3.
8. **DEM is why chips are linear and why ladders are not fixable the same way.** DWA cut 0.1 % element mismatch from
   −83 to −122 dB in our model, but multiplied transitions by 5.6 and made ISI error 14 dB worse; ISI survives DEM
   (Remple & Galton 2017). A binary ladder has no redundancy, so DEM cannot be applied from outside. (a/e)
   → [`multibit-delta-sigma-and-dem.md`](multibit-delta-sigma-and-dem.md) §2-5.
9. **705.6/768k is the natural ceiling**: it is 64 × the 45.1584/49.152 MHz clock families' word clock, needs a
   45-49 MHz I2S bit clock (the PCM1792A port's limit is 50 MHz), and is the largest PCM rate that fits one USB
   isochronous transaction; S/PDIF and AES3 stop at 192-216k. Above it nothing in band improves measurably. (a/e)
   → [`interfaces-and-rate-ceilings.md`](interfaces-and-rate-ceilings.md) §1-4.
10. **The R26's error falls with level**: SINAD 95-96 dB at full scale, but 116-117 dB dynamic range (L7Audiolab). That
    excludes a plain untrimmed offset-binary ladder of the 100 ppm class; two HiFiMan ladders that do behave like one have a mid-scale
    step 100 times larger. The R26's real coding is unpublished. The best
    ladders (Holo May) reach >22 bits. "NOS" claims need measuring: Denafrips' NOS is linear interpolation and its
    ladders run at 8x. (b/e) → [`gustard-r26-evidence.md`](gustard-r26-evidence.md); [`discrete-and-fpga-dac-designs.md`](discrete-and-fpga-dac-designs.md) §2.

## Settled, contested, open

**Settled (theory plus agreeing measurements).** NOS = zero-order hold, −3.2 dB at 20 kHz at 44.1k, flat within
0.012 dB at 705.6k; chip bypass modes keep the modulator; images and their downstream IMD vanish from the band at
high update rates; jitter scaling by format; DEM turns element mismatch into shaped noise; the interface ceilings.

**Contested.** Whether external oversampling is *audibly* better than a good chip's own filter (topic 05's question);
whether a reduced word length with a high-order shaper helps a ladder (practitioners say yes; our model says only when
the ladder has a large mid-scale step, and the R26's data show none); whether the R26's NOS mode bypasses its filters at 705.6/768k (the manual says yes, two
owners no, a third disagrees with them); the best rate (a Holo Cyan 2 measured 16 dB worse at 768k than at 192k with a 1 kHz tone, on one hobby bench;
HQPlayer's author runs a Holo May at 1.4/1.5 MHz, our analysis says 705.6/768k); vendor internal rates (Denafrips 1.536 MHz claimed, 352.8k measured; Schiit 352.8k
claimed, a 192 kHz spur reported).

**Open.** The R26's behaviour at 705.6/768k input (true hold at that rate or an internal resample), its ladder coding,
its output response above 90 kHz, its glitch and settling; whether its full-scale error comes from the ladder or the
output stage; whether the C19's divider pattern reaches the output; the optimum rate for a specific ladder (where
per-toggle costs overtake waveform gains). All need an analog
capture ([still to read](../still-to-read.md)).

## What this means for our chain (ranked)

1. **Do not build 1.4112/1.536M; 705.6/768k stays for now, open against 352.8/384k.** "Keep 705.6/768k" rested partly on there being no
   measurement of a ladder against input rate. There is one now, on another DAC, and it gets worse above 192k ([`measured-evidence-external-oversampling.md`](measured-evidence-external-oversampling.md) §3). E1 decides. The in-band gain above 705.6k is < 0.01 dB of droop
   and nothing measurable; per-toggle errors, USB high-bandwidth endpoints and 90 MHz bit clocks all get worse.
   → [`zoh-nos-mathematics.md`](zoh-nos-mathematics.md) §9; [`interfaces-and-rate-ceilings.md`](interfaces-and-rate-ceilings.md) §1-3.
2. **Leave the shaper and the word length as they are (24-bit LNS15).** Nothing measured on the R26 argues for 16 bits,
   and the shaper's ultrasonic noise stays below the music's own images. E5 would settle it in one capture.
   → [`r2r-ladder-dacs.md`](r2r-ladder-dacs.md) §4b; [`experiments-for-our-chain.md`](experiments-for-our-chain.md) E5.
3. **Do not build known-level shaping yet.** An earlier version of this page ranked it as the biggest gain. The principle
   is published and was tested on a real 16-bit ladder DAC: 12 dB gained at 99 Hz, only 3 dB at 999 Hz (Eielsen and
   Fleming 2017). The R26's own data cap the ideal gain at about 23 dB, near full scale only. No table of levels can touch the
   R26's treble error, which is dynamic. One weight per bit is not a safe model either: on that DAC's published levels it made
   quiet signals 15-21 dB worse. Measure first (E1); E4 then starts by checking that bit errors add up, and stops if they do not.
   → [`r2r-ladder-dacs.md`](r2r-ladder-dacs.md) §5; [`gustard-r26-evidence.md`](gustard-r26-evidence.md) §2.
4. **Give the filter designer a complex passband target D(f) = 1/[sinc·H_a·H_τ]**; for the R26 a first estimate of H_a is one pole at 92 kHz
   (0.2 dB at 20 kHz), until E3 measures it. For a chip DAC it is not needed. → [`zoh-nos-mathematics.md`](zoh-nos-mathematics.md) §7.
5. **A static polynomial predistortion (ESS's "THD compensation" in software) is possible for any DAC whose harmonic
   profile is stable.** If the R26's full-scale error sits in its output stage, this fits better than a ladder table.
   → [`chip-dac-signal-chains.md`](chip-dac-signal-chains.md) §2.3 (ESS); [`r2r-ladder-dacs.md`](r2r-ladder-dacs.md) §3.
6. **Do not build DSD output for the R26** unless a re-measurement contradicts its 68 dB DSD-Direct result.
   → [`experiments-for-our-chain.md`](experiments-for-our-chain.md) E6.
7. **For the 192k headphone chip DAC, nothing in this topic argues for a change**: at ≤ 192k its own short FIR, modulator
   and analog chain stay in the path whatever we send. → [`chip-dac-signal-chains.md`](chip-dac-signal-chains.md) §3-4.

## Deep documents

What a second check corrected, and why: [`examination.md`](examination.md).

| Document | What it covers | Lines |
|---|---|---|
| [`chip-dac-signal-chains.md`](chip-dac-signal-chains.md) | TI, AKM, ESS, Cirrus and classic multibit chips from datasheets: filters, rates, bypass modes, what 705.6k does to each | 262 |
| [`zoh-nos-mathematics.md`](zoh-nos-mathematics.md) | hold, images, shaped-noise band, RTZ, chip NOS, settling, slew, pre-compensation, analog filter, optimum rate | 238 |
| [`r2r-ladder-dacs.md`](r2r-ladder-dacs.md) | ladder coding, static mismatch, HF aliasing, glitch models, known-level shaping, commercial ladders incl. the R26 | 392 |
| [`gustard-r26-evidence.md`](gustard-r26-evidence.md) | the speaker DAC: evidence by kind, what the ladder can and cannot be, NOS clocking, assumption register | 230 |
| [`multibit-delta-sigma-and-dem.md`](multibit-delta-sigma-and-dem.md) | multibit modulators in DACs, Galton's DEM theory, encoders, DWA/ISI simulation, semi-digital FIR, vendors mapped | 148 |
| [`discrete-and-fpga-dac-designs.md`](discrete-and-fpga-dac-designs.md) | Holo, Denafrips, Gustard R26, Schiit, dCS, Chord, PS Audio, Mola Mola: published vs measured | 174 |
| [`jitter-and-error-mechanisms.md`](jitter-and-error-mechanisms.md) | jitter derivation and table by format, ISI, feedthrough, reference and thermal noise, output IMD | 181 |
| [`interfaces-and-rate-ceilings.md`](interfaces-and-rate-ceilings.md) | clock families, I2S/LVDS, USB (pointer to the [engineering page on USB audio](../../engineering/usb-audio-class-2.md)), S/PDIF/AES3, bit-perfect paths | 84 |
| [`measured-evidence-external-oversampling.md`](measured-evidence-external-oversampling.md) | every measurement found of NOS vs oversampled operation, counter-examples, designers' rates | 87 |
| [`experiments-for-our-chain.md`](experiments-for-our-chain.md) | decisions available now, E1-E6 with predictions, what each result changes | 119 |
| [`sources.md`](sources.md) | every key: datasheets, papers, vendor documents, measurements, computations | |
| [still to read](../still-to-read.md) | what is not read or measured yet | |

Scripts (`scripts/`, each with its `.out`): `zoh_tables.py`, `zoh_noise_band.py`, `slew_settling.py`,
`jitter_by_format.py`, `ladder_sim.py`, `glitch_models.py`, `known_level_shaping.py`, `hf_tone_aliasing.py`,
`wordlength_on_ladder.py`, `dem_sim.py`; from the examination `jitter_colour_and_mash.py`,
`r26_ladder_class.py`, `shaper_on_ladder.py`, `known_level_r26.py`, `bit_additivity_check.py`, `treble_error_r26.py` (with `ladderlib.c` and `ladderlib.py`). Run any of them with
`python3 <script>`.

Related topics: delta-sigma theory and DSD modulators → topic 07; filter design → topics 02/04; audibility → topic 05.
Engineering pages this extends: [polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md), [noise shaping](../../engineering/noise-shaping.md), [clocking](../../engineering/clocking-models.md), [USB audio](../../engineering/usb-audio-class-2.md), [ALSA](../../engineering/alsa-bit-perfect.md), [the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md), [measurement](../../engineering/measurement-method.md).
