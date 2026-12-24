# Inside a chip DAC: the reconstruction chain, rate by rate, and what each bypass mode leaves

**Summary.**
1. Every current audio chip DAC is the same pipeline: an 8x interpolating FIR (two or three half-band-like stages), volume, a hold or low-order interpolation up to the modulator clock (64-256 fs), a 3rd-to-5th-order multibit delta-sigma modulator of 5 to 7 bits (33 to 128 levels), element-mismatch shaping (DWA), unit elements, and an analog (often switched-capacitor) filter.
2. Their FIRs are short: a linear-phase "sharp" filter spans about 60 to 110 input samples (group delay 29 to 55 samples), against about 65,536 input samples for HQPlayer's sinc-M; stopbands are 98-130 dB starting at 0.546 fs.
3. "Filter bypass" never bypasses the modulator. TI's external-filter mode, AKM's EXDF and ESS's OSF bypass replace only the 8x FIR; the chip then holds each external sample for 4-16 modulator clocks (a zero-order hold at the external rate) and, on ESS, still runs a 16x IIR and an ASRC. AKM's AK4191 is the exception: its EXDF mode keeps a sharp 150 dB interpolator even at 705.6/768k (§2.2).
4. At 352.8k-768k in normal PCM mode the chips silently switch to a short fixed filter: ESS ES9039PRO runs a 2x minimum-phase filter with only 62 dB at 0.68 fs at 705.6/768k; Cirrus CS43198 at 384k has a single filter with -3 dB at 0.263 fs; AKM does not specify its filter above 192k.
5. So feeding 705.6k to a delta-sigma chip makes our filter the image-rejection filter; the chip still contributes its modulator noise, its hold droop (0.0115 dB at 20 kHz) and its analog filter. Only a ladder (R-2R) DAC in NOS mode removes the whole chip chain.

## Contents
1. The common pipeline and its arithmetic
2. Chip by chip: TI/Burr-Brown, AKM, ESS, Cirrus, the classic multibit parts
3. The bypass and "NOS" modes: exactly what is left
4. What a 705.6k/768k input does to each architecture
5. Limits of what the datasheets say
6. Pointers

---

## 1. The common pipeline and its arithmetic

The datasheets of all four current vendors draw the same blocks [ds-pcm1792a; ds-ak4497; ds-es9038q2m;
ds-es9039pro; ds-cs43198]:

```
 PCM in (fs) -> [8x interpolation FIR, 2-3 stages] -> [volume, de-emphasis]
             -> [hold / IIR / CIC up to f_mod = 64..256 fs] -> [ESS only: ASRC / "jitter eliminator"]
             -> [multibit delta-sigma modulator, order 3..5, 5..7 bits]
             -> [DEM: data-weighted averaging or vendor "dynamic matching"]
             -> [unit elements: current sources, switched resistors or switched capacitors]
             -> [on-chip SCF (AKM), or I/V + off-chip analog low-pass]
```

**Filter span from the group delay (derivation, (e)).** A linear-phase FIR of length L taps at the output rate
8 fs has group delay (L-1)/2 output samples, i.e. (L-1)/16 input samples. So a quoted group delay GD (in units
of 1/fs) implies a span of about 2·GD input samples and L ≈ 16·GD taps at 8 fs. Kaiser's estimate for the
number of input samples a filter with transition Δ (in units of fs) and stopband A dB must span is
N ≈ (A − 7.95)/(14.36 Δ). For the classic "sharp" spec, 0.454 fs to 0.546 fs (Δ = 0.092) at 130 dB this gives
N ≈ 92 input samples, matching the 110 implied by PCM1792A's 55/fs delay (computed here).

**Table 1.1 Datasheet filter specs and the spans they imply** (values from the datasheets; span = 2·GD, computed here).

| Chip | Filter | Passband | Stopband start | Stop atten. | Group delay | Span (input samples) |
|---|---|---|---|---|---|---|
| PCM1792A/1794A [ds-pcm1792a; ds-pcm1794a] | sharp | ±0.00001 dB to 0.454 fs | 0.546 fs | 130 dB | 55/fs | ~110 |
| PCM1792A | slow | ±0.04 dB to 0.254 fs | 0.732 fs | 100 dB | 18/fs | ~36 |
| PCM1795 [ds-pcm1795] | sharp | to 0.454 fs | 0.546 fs | 98 dB | (not read) | |
| DF1704 (external 8x filter for PCM1704) [ds-df1704] | sharp | ±0.00005 dB to 0.454 fs | 0.546 fs | 115 dB | (not read) | |
| AK4497 [ds-ak4497] | sharp | 0.005 dB ripple to 0.4535 fs | 0.546 fs | 100 dB | 29.2/fs | ~58 |
| AK4191 (modulator chip for AK4499EX) [ds-ak4191-full] | sharp, 1x-4x | ±0.001 dB to 0.4535 fs | 0.5465 fs | 150 dB | 41.4-41.7/fs | ~83 |
| AK4191 at 705.6/768k, PCM **and EXDF** | sharp, 16x speed | to 0.4535 fs | 0.5465 fs | 150 dB | 42.4/fs | ~85 |
| AK4191 at 1.411/1.536M | sharp only | to 0.3242 fs | 0.8548 fs | 150 dB | 10.9/fs | ~22 |
| CS43198 [ds-cs43198] | fast, single speed | ±0.01 dB to 0.4535 fs | 0.547 fs | 110 dB | 39.5/fs (linear), 6.3/fs (min) | ~79 |
| CS43198 | fast, double/quad | to 0.227/0.114 fs | 0.583 fs | 80 dB | 22.3/20.7 fs | ~42 |
| ES9039PRO at 705.6/768k [ds-es9039pro] | "minimum phase double rate", forced | -3 dB at 0.45 fs | 0.68 fs | **62 dB** | 1.55-2.35/fs | (min phase) |
| HQPlayer sinc-M (for scale; manual and outside measurement, topic 09) | linear phase | −3 dB at 0.4768 fs | below 0.5 fs | ≥ 148 dB at 0.5 fs | | ~65,536 |

Two things follow (judgement, (f)). First, the chips' filters are 600-1000 times shorter than the long-sinc
designs we run; this is the whole engineering case for doing the interpolation outside. Second, the
stopband of a chip filter is not the limit at which images leave the chip: the analog filter and the
hold (ZOH sinc) add attenuation at multiples of the modulator rate, not at the images of the 8 fs stream (those sit
inside the modulator band and are attenuated only by the digital filters).

**The hold up to the modulator clock.** Between the 8x FIR output (8 fs) and the modulator (64-256 fs) the
cheap step is a sample repeat by L = 8..32, which is a discrete zero-order hold at 8 fs:

```
|H_rep(f)| = | sin(pi f L / f_mod) / (L sin(pi f / f_mod)) |,   f_mod = L * f_in
```

Its first null is at f_in, its passband droop at 20 kHz equals the analog ZOH droop at f_in (Table T4 of
`scripts/zoh_tables.out`: a 705.6k input repeated 4x or 8x has −0.0115 dB at 20 kHz and its first image,
at 705.6k − 20k, at −30.7 dB, exactly as a NOS ladder at 705.6k would; computed here). TI states the
structure outright for the external-filter mode: "if the external digital filter is 8× oversampling, and the
user selects OS[1:0] = 00, then the delta-sigma modulator oversamples by 8×, resulting in an effective
oversampling rate of 64×" [ds-pcm1792a, p. 41]. ESS instead inserts a "16x IIR" interpolator between the FIR
and the ASRC [ds-es9039pro, Fig. 9], whose bandwidth is selectable (ES9018S: "Normal", 50k, 60k, 70k
[ds-es9018s, reg. 14]; ES9039PRO: BW·8 … BW/8 [ds-es9039pro, reg. 89]). The IIR's response is not published.

## 2. Chip by chip

### 2.1 TI / Burr-Brown "advanced segment" (PCM1792A, PCM1794A, PCM1795, DSD1792)
From the PCM1792A datasheet [ds-pcm1792a, pp. 55-56], read in full on this point:
- The 24-bit word from the 8x filter is split into **six upper bits**, converted to "inverted complementary
  offset binary (ICOB)" thermometer-like code, and **18 lower bits**, which go to a **five-level third-order
  delta-sigma modulator** at 64 fs by default. "The 1 level of the modulator is equivalent to the 1 LSB of the
  ICOB code converter." The two are summed "to an up to 66-level digital code, and then processed by
  data-weighted averaging (DWA) to reduce the noise produced by element mismatch." The 66 levels drive a
  "differential-current segment section".
- Modulator rate selectable 32, 64 or 128 fs (OS[1:0]); TI's suggested use is 128 fs at 44.1k, 64 fs at 96k and
  32 fs at 192k so that one analog post-filter fits all rates; 128 fs is unavailable above 100 kHz.
- Input rates 10-200 kHz in normal mode. **External digital filter mode** (DFTH bit) "bypass[es] the internal
  digital filter"; the modulator then oversamples the external word clock by 4x, 8x or 16x; the serial port
  accepts BCK down to a 20 ns cycle (50 MHz), and 16x is unavailable above 100 kHz WDCK. Word lengths 16, 20 or
  24 bits right-justified [ds-pcm1792a, pp. 40-41].
- **DSD mode** bypasses the filter and modulator entirely: the bitstream drives an "internal analog FIR
  filter" with four selectable responses (FIR-1…FIR-4) and an operating rate of fDBCK, /2 or /4
  [ds-pcm1792a, DSD section]. This is a semi-digital FIR (one-bit taps, analog summation), discussed in
  `multibit-delta-sigma-and-dem.md` §5.
- Specs: THD+N at 0 dB, typical, **0.0004 % at fs = 44.1 kHz, 0.0008 % at 96 kHz, 0.0015 % at 192 kHz**
  (−108, −102, −96.5 dB); dynamic range 127 dB A-weighted at all three rates (2 V rms output; 132 dB in mono)
  [ds-pcm1792a, p. 3, spec table at system clock 256 fs]. The **distortion triples with input rate while the noise
  does not move**: with the modulator at a fixed multiple of fs (64 fs default) the unit elements switch 4.4 times
  as often at 192k as at 44.1k, and an error per transition (ISI, charge injection) grows with transitions per
  second, while the 20 kHz measurement band stays put (mechanism: `jitter-and-error-mechanisms.md` §3; the
  attribution is our inference, (f), TI does not explain the trend). This is the clearest vendor datum that a
  multibit converter's dynamic errors grow with its update rate, the same question we face with a ladder at
  705.6k.

So the "advanced segment" DAC is a hybrid: a 6-bit thermometer MSB section (63 coarse steps) plus a 5-level
ΔΣ that represents the remaining 18 bits as ±2 fine steps, with DWA over all 66 unit elements. The six MSBs
are never shaped, only scrambled by DWA; the claimed jitter advantage comes from the small step size of the
modulator output (an inference consistent with `jitter-and-error-mechanisms.md` §2: NRZ jitter error scales
with the step size).

### 2.2 AKM (AK4497, AK4493, AK4499EX + AK4191)
- **AK4497** [ds-ak4497, read in part: features, block diagram, filter tables, clock tables, EXDF section]:
  "256 Times Over Sampling", PCM 8 kHz-768 kHz, DSD to 22.4 MHz, six 8x filters (sharp: 0.005 dB ripple to
  0.4535 fs, 100 dB from 0.546 fs, GD 29.2/fs), a "switched capacitor filter 'OSR Doubler'" as the analog
  stage. The combined digital filter plus SCF response at 192 kHz is −2.0/+0.1 dB over 0-80 kHz, so the SCF
  itself droops measurably at high audio-band edges at high rates [ds-ak4497, filter table, fs = 192 kHz].
  Speed modes: Normal, Double, Quad (≤216 kHz), **Oct (216-388 kHz) and Hex (388-776 kHz)**; MCLK at Hex speed is
  16, 32, 48 or 64 fs. **The datasheet gives filter characteristics only up to Quad speed**; what the
  interpolator does at Oct/Hex speed is not specified (unverified; see §5).
- **AK4497 EXDF mode**: external filter words at WCK = 384 kHz or 768 kHz ("ECS bit selects WCK frequency from
  384kHz and 768kHz"), e.g. 16 fs at 44.1k with MCLK = BCK = 22.5792 MHz [ds-ak4497, Table 23]. This is the mode
  an external 16x upsampler would use on an AKM chip; it bypasses the interpolator, not the modulator or SCF.
- **AK4499EX** [ds-ak4499ex, read in part]: "Premium Switched Resistor Stereo DAC". It has **no digital filter
  and no modulator**: it takes "7-bit Modulator Data" (MBD7-1, two's complement, i.e. up to 128 levels) clocked
  at 5.6448 or 11.2896 MHz, applies "Data Weighted Average", and converts with a "Switched Resistor DAC". 0 dBr
  is "0.805 × Full-scale" of the 7-bit code (modulator overload headroom). THD+N −124 dB, DR 138 dB (mono).
- **AK4191** [ds-ak4191-full; ds-ak4191]: the matching "Premium Digital ΔΣ Modulator": PCM in
  44.1-1536 kHz (PCM and EXDF), DSD64-DSD1024, "256x/128x Over Sampling", "64-bit 256x/128x Digital Filter"
  (sharp: ±0.001 dB ripple, 150 dB attenuation), and a "third-order digital delta-sigma modulator" with 7-bit
  output. The separation of modulator and DAC into two chips is the first time a major vendor exposed the
  multibit modulator stream on pins: an external processor could in principle drive the AK4499EX's 7-bit
  input directly.
- **AK4191, from the full 130-page datasheet** (read: the sections on filters, EXDF and the modulator):
  EXDF accepts a word clock of 352.8/384k, 705.6/768k or 1411.2/1536k. The filter tables are headed "PCM and EXDF mode"
  at 8x speed and above, so **EXDF does not remove the interpolator**: at 705.6/768k the chip still applies a sharp
  filter, 150 dB from 0.5465 fs. An external upsampler therefore meets one more short filter here, not a hold; the filter's
  transition lies far above the audio band, so it changes nothing in band. The first stage is programmable: 30-bit
  coefficients, at most 1280 taps (16x interpolation) at 1x-4x speed, or 316 taps (4x) at 8x/16x. The modulator output is
  5, 6 or 7 bits, with selectable structures whose noise transfer functions are not given.
- **AK4191 and DSD** (same datasheet, Fig. 85, Table 6): by default a DSD input is low-passed ("DSD Filter1"), passes the
  volume control and is **modulated again** to multibit. With "Volume Bypass" it goes through "DSD Filter2" straight to the
  data output and skips the modulator, but what leaves is still filtered multibit words, not the bitstream.

### 2.3 ESS Sabre (ES9018S, ES9028C2M, ES9038Q2M, ES9026PRO, ES9038PRO, ES9039PRO)
- Pipeline (ES9039PRO, the newest read): channel mapping, volume, "8x Oversampling Filter" made of a "2x OSF"
  and a "4x OSF", each separately bypassable (BYPASS_FIR2X, BYPASS_FIR4X), THD compensation, a "16x IIR
  Filter" (bypassable, BYPASS_IIR), an ASRC, then "Noise Shaped Modulators" (Hyperstream IV), eight DACs per
  chip [ds-es9039pro, Fig. 9 and reg. 90]. Older parts draw "Jitter Reduction" (DPLL + ASRC), "Hyperstream DAC
  (8x)" and "Dynamic Matching (8x)" [ds-es9018s; ds-es9038pro-pb].
- **OSF bypass** (ES9018S, ES9028C2M, ES9038Q2M, ES9026PRO): "sourcing data directly into the IIR filter. The
  audio input should be oversampled at 8 x fs rate … The maximum sample rate that can be applied is 1.536MHz
  (8 x 192kHz)" [ds-es9038q2m, p. 9; same text ds-es9018s, ds-es9028c2m; ds-es9026pro "Supports up to
  1.536MHz external oversampling filter"]. Volume, soft mute and master trim are "not applicable in OSF Bypass
  mode" [ds-es9038q2m]. **The IIR, the ASRC and the modulator stay in.**
- The 8x FIR on ES9038Q2M is "a two-staged interpolation filter": stage 1 holds 128 coefficients and stage 2
  holds 14 (symmetric about coefficient 13), 24-bit coefficients, user-loadable [ds-es9038q2m, custom filter
  code]. A 128-tap first stage at 2 fs spans 64 input samples; the 14-tap stage then does the remaining 4x.
- **705.6k/768k input in normal mode (ES9039PRO)**: 64FS mode "Should be used with high sample rates like
  705.6kHz & 768kHz"; a "Minimum Phase Double Rate" filter "gets selected automatically when MCLK/FS = 64",
  with −3 dB at 0.45 fs, **stopband −62 dB from 0.68 fs**, group delay 1.55-2.35/fs, 8 µs latency at 705.6k
  [ds-es9039pro, Tables 15-16]. So a 705.6k stream into an ES9039PRO is upsampled 2x by a 62 dB filter, then by
  the IIR, before the ASRC. The 62 dB matters little: the images it fails to remove lie at 1.41 MHz ± f, far
  above audio, and our own filter has already set the in-band content (judgement).
- **Jitter eliminator.** "By default, the DAC works in Jitter Eliminator mode allowing the audio interface
  timing to be asynchronous to MCLK. A DPLL constantly updates the FSR/MCLK ratio …"; the DPLL "can be bypassed
  if the incoming PCM audio is synchronous to MCLK with the relationship MCLK=128FSR" [ds-es9038q2m, p. 10]. In
  ASRC mode the samples the modulator converts are **not** our samples: they are re-interpolated by the ASRC.
  Bit-perfect delivery stops at the ASRC input. For a chain whose whole point is its own interpolation filter
  this is the single most important ESS fact; use synchronous mode (MCLK = 128 FSR) wherever the board allows
  (judgement).
- **THD compensation** generates "inverse second and third harmonic components matching the target system
  distortion profile", tuned per device [ds-es9038q2m; ds-es9039pro]. A static polynomial pre-distortion: an
  idea we can copy in software for any DAC whose static transfer curve we measure (`experiments-for-our-chain.md`).

### 2.4 Cirrus Logic (CS43198)
"advanced 32-bit oversampled multibit modulator with mismatch shaping technology"; PCM 32-384 kHz; five
filters plus a programmable one [ds-cs43198, p. 1-3]. Two facts matter here:
- **A real chip-level NOS mode** (NOS = 1): at single speed −3 dB at 0.443 fs and "passband droop 10 Hz to 20 kHz
  3.2 dB", i.e. exactly the analog ZOH at 44.1k (−3.17 dB, Table T1 of `scripts/zoh_tables.out`); 0.73 dB at
  double speed and 0.17 dB at quad speed (ZOH: 0.75 and 0.18 dB). The NOS mode is therefore a sample repeat into
  the modulator, not an absence of processing [ds-cs43198, Table 3-7].
- **Octuple speed (352.8/384 kHz) has one filter only**: −3 dB at 0.263 fs (101 kHz at 384k), droop 0.04 dB at
  20 kHz, group delay 17/fs. No stopband is specified [ds-cs43198, Table 3-7].

### 2.5 The classic multibit parts (for the R-2R discussion)
- **PCM1704** (Burr-Brown, 1997-2000s): 24-bit "BiCMOS sign-magnitude", two complementary DACs sharing "a
  common R-2R ladder for bit current sources" with "dual balanced current segments", "interleaving the individual
  bits of each DAC and employing precision laser-trimming", ±1.2 mA output, settling 200 ns to ±0.0003 % FSR,
  specified at "fS = 768kHz (96kHz • 8)". K grade THD+N 0.0008 % at 0 dB, 0.006 % at −20 dB (i.e. −124 dB
  re full scale), DR 112 dB A-weighted, SNR 120 dB [ds-pcm1704]. Production test: I/V then "a 40kHz, 3rd-order
  GIC low-pass filter" [ds-pcm1704, p. 5]. The DF1704 was its 8x filter [ds-df1704].
- **PCM1702** (20-bit sign-magnitude) and **PCM63** (20-bit "Colinear" dual DAC): THD+N −96 to −100 dB at 0 dB,
  −44 to −50 dB at −60 dB (i.e. −104 to −110 dB re FS); settling 200 ns; "No Glitch Around Zero"; tested at
  352.8 kHz (8x) [ds-pcm1702; ds-pcm63].
- **TDA1541A** (Philips, 16-bit): "three 2-bit active dividers, operating on the dynamic element matching
  principle, in combination with a 10-bit passive current divider, based on emitter scaling"; settling 0.5 µs to
  ±1 LSB; "4 × or 8 × oversampling possible" [ds-tda1541a]. The first mass-market DEM, and still the core of
  many "NOS" DIY DACs.
- **AD5791** (ADI precision, not audio, used as a reference point): 20-bit, 1 ppm INL; "six MSBs decoded into 63
  equal segments" plus a "14-bit R-2R ladder"; settling 1 µs (10 V step to 0.02 %); midscale glitch 1.4-3.1
  nV·s; MSB-segment glitch 1.9-9.1 nV·s; digital feedthrough 0.4 nV·s; noise 7.5 nV/√Hz [ds-ad5791]. This is the
  best published glitch/linearity data for a segmented ladder and anchors the glitch numbers in
  `r2r-ladder-dacs.md`.

## 3. The bypass and "NOS" modes: exactly what is left

**Table 3.1 What each mode removes and what stays** (from the datasheets cited above; "stays" items are the
blocks the datasheet block diagram keeps in the path).

| Chip / mode | Input rate | Removed | Stays in the path |
|---|---|---|---|
| PCM1792A/94A/95, external DF (DFTH) | WDCK ≤ 200 kHz ×(4,8,16) → modulator 32-128 fs; WDCK practical ≤ 8·fs | 8x FIR, volume | sample repeat ×4/8/16, 5-level 3rd-order ΔΣ on 18 LSBs, 6-bit ICOB, DWA, current segments, external I/V and filter |
| PCM1792A, DSD mode | 2.8224 MHz (and /2, /4 FIR clocks) | FIR, ΔΣ, DWA | analog semi-digital FIR (4 responses), current output |
| AK4497, EXDF | WCK 384k or 768k | 8x FIR, de-emphasis | volume (EXDF has volume), modulator (256x), DEM, SCF |
| AK4497, PCM Oct/Hex speed | 216-776 kHz | unspecified | unspecified interpolator, modulator, SCF |
| AK4499EX | 7-bit modulator words at 5.6448/11.2896 MHz | (it has no filter or modulator) | DWA, switched-resistor array, external I/V |
| ESS OSF bypass | up to 1.536 MHz | 8x FIR, volume, soft mute, master trim | 16x IIR, DPLL+ASRC (unless sync mode), modulator, dynamic matching |
| ES9039PRO, BYPASS_FIR2X/4X/IIR | up to 768k (PCM) | chosen stages | ASRC (unless sync), modulator |
| ES9039PRO, 705.6/768k normal | 705.6/768k | the 8 presets | forced 2x min-phase (62 dB), IIR, ASRC, modulator |
| CS43198 NOS = 1 | 32-192k | the interpolation FIR | sample repeat (ZOH at fs), modulator, mismatch shaping, filters |
| Discrete R-2R ladder, NOS | whatever the FPGA/receiver passes | everything | ladder (+ any FPGA re-clocking/FIFO), I/V, analog filter |

**Conclusion (judgement, (f)).** In every delta-sigma chip, "bypass", "NOS" and "external filter" modes keep a
hold and a modulator; the most our upsampler can do there is (i) take over image rejection and passband shape up
to 8 fs or 16 fs, (ii) keep the ASRC out (ESS sync mode), (iii) supply the droop correction for the chip's
own hold (0.0115 dB at 20 kHz for a 705.6k input held to the modulator clock). It cannot reach the modulator
noise, the DEM or the analog filter. In a discrete ladder DAC our samples are the analog output, sample for
sample, and every remaining error is the ladder's (`r2r-ladder-dacs.md`).

## 4. What a 705.6k/768k input does to each architecture

- **Ladder NOS** (Holo, Denafrips, Audio-gd R-series in NOS): the ladder updates 705,600 times a second;
  hold droop 0.0115 dB at 20 kHz; images at k·705.6k ± f weighted by the sinc (−30.7 dB for a full-scale 20 kHz
  tone at 685.6 kHz) then by the board's analog filter (`zoh-nos-mathematics.md`). Everything in band is our
  filter, our noise shaper and the ladder's static and dynamic errors.
- **TI advanced segment, external DF**: WDCK of 705.6k is outside the datasheet: the 4x setting gives a 2.82 MHz
  modulator (inside the BCK limit), but the datasheet's WDCK examples are 8 fs of ≤ 96 kHz, i.e. ≤ 768k; whether a
  given board runs WDCK = 705.6k is a board question (unverified).
- **AKM**: EXDF at WCK = 768 kHz is documented; the modulator then runs 16x the word clock (256 fs of 48k) and the
  SCF stays. In ordinary PCM mode at 705.6/768k the interpolator is unspecified.
- **ESS**: OSF bypass up to 1.536 MHz, or 768k through the forced 2x filter; in both, a 16x IIR and (unless
  synchronous) the ASRC re-interpolate the samples.
- **Cirrus CS43198**: 384k maximum; 705.6k is not accepted.

## 5. Limits of what the datasheets say
- No vendor publishes the IIR interpolator response (ESS), the Oct/Hex-speed interpolator (AKM), the DEM
  algorithm beyond a name ("DWA", "dynamic matching", "mismatch shaping"), the modulator order (except TI's
  "third-order" and AKM's "third-order" in the AK4191) or its NTF.
- The ESS ASRC's filter, its DPLL bandwidth in Hz and its in-band error are unpublished; ESS's only quantitative
  jitter statement in the datasheets read is qualitative ("remove any distortion caused by jitter").
- The AK4191's full datasheet settles its EXDF word rates and filters (§2.2) but still gives no noise transfer function.

## 6. Pointers
- Delta-sigma modulator theory (NTF design, stability, order and level count): topic 07, `../07-delta-sigma-dsd/`.
- Filter design for the external 8x/16x stage: topic 02 and topic 04 (`../02-fir-design-long-filters/`,
  `../04-phase-time-domain-apodizing/`); the engineering pages on [windowed sincs](../../engineering/windowed-sinc.md) and [polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md).
- The DEM and segmenting mathematics behind "DWA" and "advanced segment": `multibit-delta-sigma-and-dem.md`.
