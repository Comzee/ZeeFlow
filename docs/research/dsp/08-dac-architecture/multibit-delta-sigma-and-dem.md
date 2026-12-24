# Multibit delta-sigma DACs and dynamic element matching: why chips beat ladders on linearity, and where they pay

**Summary.**
1. Every current chip DAC converts with a few dozen to a few hundred equal unit elements (TI: 66 levels; AKM AK4499EX: 7-bit input, 128 levels; dCS: 48 current sources) driven by a multibit modulator, and scrambles which elements it uses (DWA, tree DEM, the dCS "mapper"). Galton's analysis shows why an all-digital algorithm can turn unknown analog mismatch into noise: the error of an (N+1)-level DEM DAC is Σ α_i λ_i[n], and the encoder controls the λ_i [galton2010].
2. With 0.1 % element mismatch, 17 levels at 64 fs: no DEM −83 dB, random scrambling −87 dB, DWA −122 dB in band (computed here). DWA is first-order mismatch shaping, which is why it is the industry default.
3. DEM pays in switching activity: DWA switched 10.9 elements per sample against 1.9 for a fixed thermometer code, and with a 10⁻³ rise/fall asymmetry per element (ISI) the in-band error got *worse*, −71.5 dB against −85 dB (computed here). Remple and Galton show ISI survives DEM and, for some encoders, leaves only second-order distortion [remple2017]. This is the error mechanism designers fight with constant-switching schemes (Chord's pulse array, return-to-zero, dual-RZ).
4. DEM also removes pulse-shape and timing mismatch distortion if designed for it [chan2008jssc]; segmented DEM makes it affordable at Nyquist rates but costs 6 dB of swing [galton2010].
5. For our chain: a ladder fed at 705.6k has no redundancy, so DEM cannot be applied from outside; the equivalent tool for a ladder is the known-level shaper of `r2r-ladder-dacs.md` §5, whose principle is published and tested on hardware, with 3 dB gained at 1 kHz on a real ladder DAC [eielsen-rsi2017; adhikari2024]. For a chip DAC our samples meet the modulator and the DEM; we cannot change either.

## Contents
1. The multibit modulator in a DAC chip (pointer to topic 07 for modulator theory)
2. Why DEM works: Galton's derivation in brief
3. The encoders: scrambling, DWA, tree-structured, segmented
4. Simulation: mismatch and ISI under three selection rules
5. ISI and the switching-activity problem: RTZ, constant switching rate, pulse arrays
6. One-bit and semi-digital FIR DACs for DSD
7. Commercial implementations mapped onto the theory
8. Pointers and limits

---

## 1. The multibit modulator in a DAC chip
The chip's modulator reduces a 24-32-bit word at 64-256 fs to 5-7 bits (TI: five-level 3rd-order on the 18 LSBs plus
six thermometer MSBs [ds-pcm1792a]; AKM AK4191: 3rd-order, 7-bit output [ds-ak4191]; dCS: "modulated to 5 bits at a rate
between 2.822MHz and 6.144MHz" [dcs-ringdac]; Chord: "4 or 5-bit data" from a 17th-order shaper at 104 MHz
[stereophile-dave]). Why multibit: lower quantisation noise per level, lower out-of-band noise, easier stability, and
smaller steps (lower jitter sensitivity, `jitter-and-error-mechanisms.md` §2). The cost is that the DAC is no longer
inherently linear: its levels depend on element matching. NTF design, stability and order limits belong to topic 07
(`../07-delta-sigma-dsd/`).

## 2. Why DEM works (Galton 2010, read in full)
Galton's three-level case [galton2010, §II]: two 1-bit DACs with outputs ±Δ/2 plus errors e_hi, e_li. Without DEM,
y[n] = α·x[n] + β + e_DAC[n], where e_DAC = ε when x = 0 and 0 otherwise: a deterministic nonlinear function of x,
i.e. distortion. Swapping the two 1-bit DACs leaves α, β unchanged and flips the sign of ε ("two blocks of wood that
differ in height by 2ε stack to the same total height regardless of the order"). So with a swap bit s[n]:

```
e_DAC[n] = (Δ/2)(α_1 − α_2) · s[n],     s[n] ∈ {−1, 0, +1}, s = 0 when |x| = Δ
```

Random s gives white noise (mismatch scrambling); choosing s so that its running sum stays bounded,
|Σ_{k≤n} s[k]| ≤ 1, gives a spectral null at DC, a first-order high-pass PSD rising 20 dB/decade (mismatch shaping)
[galton2010, eqs. 4-7]. General (N+1)-level case: c_i[n] = (m_i x[n] + λ_i[n])/Δ + ½ with Σ m_i = 1, Σ λ_i = 0, and

```
e_DAC[n] = Σ_i α_i · λ_i[n]                                   [galton2010, eq. 16]
```

The encoder cannot know the α_i, but it controls the λ_i; making every λ_i white (or high-pass) and uncorrelated with
x makes e_DAC so, whatever the α_i are. Segmented DEM (unequal weights K_i) has e_DAC = Σ α_i K_i λ_i and is free of
nonlinear distortion only if the input avoids the K_N − 1 extreme codes at each end: "a 6-dB reduction in signal swing"
for the most segmented design published (32,767 levels restricted to the middle 16,385) [galton2010, §IV]. The
continuous-time extension replaces α_i by pulse shapes α_i(t): DEM then also handles "pulse shape and timing mismatch
errors" [galton2010, §V; chan2008jssc], provided the 1-bit DACs are free of ISI [remple2017].

## 3. The encoders
- **Scrambling** (random permutation): white mismatch noise; for Nyquist-rate DACs (Chan and Galton's 14-bit 100 MS/s
  DAC: SFDR 83-84 dB across Nyquist [chan2008jssc]).
- **DWA** (data-weighted averaging, Baird and Fiez, IEEE TCAS-II 42(12), Dec 1995 [bairdfiez1995], read in part): use
  the next c elements cyclically, so every element is used equally often; "distortion spectra from DAC linearity errors
  are shaped by first-order noise shaping, resulting in a dynamic range improvement of 9 dB/octave when DAC errors
  dominate"; with only 1 % element mismatch a 3rd-order 3-bit modulator at OSR 128 reaches 110 dB SNR in their
  simulation; quantisation-noise-driven baseband tones appear for some inputs and random dithering of the pointer
  "nearly eliminates the aliasing of the DAC errors into the baseband". Dyer, Keane and Lewis's tutorial shows the same
  first-order shaping against fixed switching (tones) and random selection (white) [dyer2018, Fig. 9]. TI's advanced segment DAC names DWA
  [ds-pcm1792a]; AKM's AK4499EX names "Data Weighted Average" [ds-ak4499ex].
- **Tree-structured** (Galton 1997 [galton1997]; Welz-Galton logic [welz2004]): switching blocks split the number in
  two at each level of a binary tree; first- or second-order shaping; Fogleman, Welz and Galton's audio ADC used a
  33-level second-order tree DAC for 100 dB peak SINAD and showed signal-dependent "DAC noise modulation", reduced 6 dB by
  a modified input layer [fogleman2001].
- **Segmented** (Adams et al. 1998, "113-dB SNR oversampling DAC with segmented noise-shaped scrambling", cited in
  [galton2010] ref. 28; Chan et al. [chan2008tcas]): DEM over groups of unequal weight; trade complexity against swing.

## 4. Simulation (computed here, `scripts/dem_sim.out`)
3rd-order error-feedback modulator, 16 unit elements (17 levels), 64 × 44.1 kHz, 997 Hz at −6 dB re modulator full scale,
in-band THD+N re full scale. Element weights 1 + N(0, 10⁻³); ISI: each element adds a rising-edge error area
r_i = 10⁻³ + N(0, 10⁻³) and a falling-edge area f_i = N(0, 10⁻³), in units of one element-period area (at 2.82 MHz,
10⁻³ of the 354 ns period is a 0.35 ns edge-timing asymmetry).

| Selection | Ideal elements | Static mismatch 0.1 % | ISI only | Mismatch + ISI | Element transitions / sample |
|---|---|---|---|---|---|
| Fixed thermometer | −125.5 dB | −83.0 | −85.2 | −81.3 | 1.94 |
| Random scrambling | −125.5 | −87.2 | −81.1 | −80.2 | 7.15 |
| DWA | −125.5 | **−122.2** | **−71.5** | −71.5 | 10.88 |

DWA removes 39 dB of mismatch error and adds 14 dB of ISI error. It multiplies the transitions by 5.6, but the count
alone does not explain the result: under DWA the number of edges follows the *signal level*, not its slope. Løkken's
analysis gives even harmonics of amplitude 2|e_off − e_on|·A/(π(k² − 1)) with DWA, against the same expression times ω
without it, and finds these harmonics limit the converter long before noise does; second-order DEM is about 10 dB better
[lokken2008, §5.2; simulation]. In a real design both must be handled: DWA (or tree DEM) for mismatch plus
RTZ, dual-RZ, constant-switching or ISI-shaping encoders for the edges. The magnitudes depend on the assumed 10⁻³;
the direction is the point and agrees with [remple2017]'s conclusion that ISI is not cured by DEM.

## 5. ISI and switching activity: RTZ, constant switching rate, pulse arrays
An element's error per transition depends on the previous state (rise ≠ fall). Remedies:
- **Return-to-zero**: every element returns to a rest state each period, so each pulse has one rise and one fall and
  the ISI becomes a constant gain error. Cost: doubled jitter sensitivity and less output per element
  (`jitter-and-error-mechanisms.md` §2; `zoh-nos-mathematics.md` §3).
- **Constant switching rate**: Chord's description of its 1994 and later "pulse-array" DACs, "flip-flops with a high but
  constant switching rate"; DAVE "uses a 20-element pulse-array DAC in an FPGA" [stereophile-dave] (designer claim,
  (c); the mechanism, that a data-independent number of edges per period turns ISI into a fixed offset, is the same
  argument as RTZ and is (a) in the DEM/ISI literature).
- **Digital pre-distortion of ISI**: Remple and Galton cancel the second-order ISI distortion "if information about the
  1-bit DAC mismatches is available" [remple2017, abstract].

## 6. One-bit and semi-digital FIR DACs for DSD
TI's DSD mode feeds the bitstream to "an internal analog FIR filter" with four responses [ds-pcm1792a]: a semi-digital
FIR in which each tap is a 1-bit-controlled current source weighted by the coefficient, so the analog sum is a
low-pass of the bitstream and every tap sees only two levels (no mismatch distortion: a tap's weight error only changes
the filter's response). Our jitter computation shows why it matters: a 32-tap boxcar FIR on DSD64 reduces the NRZ jitter
error from −96.3 dB to −128.3 dB at 10 ps (`scripts/jitter_by_format.out`), because the steps shrink by the tap count.

**Most chips do not convert DSD as one bit.** Reefman and Janssen (Philips Research, promoting one-bit audio) describe the
typical SACD player's DAC chip of 2004: a digital low-pass on the bitstream, upsampling to 128 or 256 fs, a second modulator
of about 1.5 to 5 bits, then an analog filter [reefman2004, §4.2]. They say few-bit converters won because one-bit ones are
more sensitive to jitter [reefman2004, introduction]. The filter can be short: 22 taps for a stopband of 100 dB from 800 kHz,
above which about 90 % of DSD64's quantisation noise lies. AKM's AK4191 still works this way by default
(`chip-dac-signal-chains.md` §2.2). TI's analog FIR above is the exception. So "native DSD" on a chip's label does not say
that the bits reach the analog output unprocessed; the datasheet's DSD path does.

Delta-sigma modulator design for DSD outputs is topic 07's topic.

## 7. Commercial implementations mapped onto the theory

| Design | Elements | Rate | Matching method | ISI handling | Source class |
|---|---|---|---|---|---|
| TI advanced segment (PCM1792A) | 66 levels (6-bit ICOB + 5-level ΔΣ) | 32/64/128 fs | DWA | not stated | datasheet (c→a for structure) |
| AKM AK4499EX + AK4191 | 7-bit (128-level) switched resistors | 5.6448/11.2896 MHz | DWA | not stated | datasheet |
| ESS Hyperstream (ES9018…9039) | 8 DACs per chip, "Dynamic Matching (8x)" | MCLK-based | "dynamic matching" (algorithm unpublished) | not stated | datasheet |
| Cirrus CS43198 | "multibit modulator with mismatch shaping" | not stated | mismatch shaping | not stated | datasheet |
| dCS Ring DAC | 48 equal current sources | 5-bit at 2.822-6.144 MHz after 705.6/768k oversampling | "Mapper" decorrelating errors, noise "pushed outside of the audible band" | not stated | vendor white paper [dcs-ringdac] |
| Chord DAVE pulse array | 20 elements, 4-5 bit | 104 MHz shaper, 2048 Fs data | (FPGA flip-flops; not stated) | constant switching rate (claim) | designer interview [stereophile-dave] |
| PS Audio DirectStream | 1-bit | 10x then 20x DSD rate internally, DSD128 output (secondary sources disagree) | n/a (1 bit) | passive filter, transformer | designer forum posts [psaudio-ds] |
| Mola Mola Tambaqui | PWM / 32-step FIR after upsampling to 3.125 MHz (review, Japanese, secondary) | 3.125 MHz | unpublished | unpublished | secondary |

## 8. Pointers and limits
- Digital correction by known levels goes back to Cataltepe et al. 1989 (cited through [adhikari2024], not read). Frey
  and Loeliger show that a DAC built from imprecise elements loses little static resolution once its real levels are
  known, and can even gain from mismatch when elements are redundant [frey2007]. A binary ladder has almost no
  redundancy, so a gap at a major carry can only be bridged by noise shaping.
- Large high-frequency dither is the other route to linearity without knowing the errors [eielsen2017; eielsen2020]:
  `r2r-ladder-dacs.md` §4b.
- Schreier and Temes (2005) ch. 6 was not read (book; [still to read](../still-to-read.md)). Adams et al. 1998 was read in part: their 6-bit DAC
  uses segmented noise-shaped scrambling against mismatch and a dual return-to-zero output stage against ISI, and they
  simulate 109 dB with 100 ps rms of white jitter [adams1998]. Baird and Fiez
  1995 was read from a copy found by search; the IEEE Xplore version itself is paywalled. The DEM theory here rests on Galton's open-access papers, read in full or in part as listed in
  `sources.md`.
- Modulator theory, NTF design and DSD: topic 07. Audibility of noise modulation: topic 05.
