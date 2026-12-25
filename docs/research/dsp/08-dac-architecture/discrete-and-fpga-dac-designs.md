# Discrete and FPGA DAC designs: what each vendor has published, and what third parties measured

**Summary.**
1. The high-end designs fall into three families: discrete binary ladders with FPGA control (Holo, Denafrips, Rockna, Gustard R26, Audio-gd, MSB, TotalDAC), unit-element multibit converters with a proprietary modulator and mapper (dCS Ring DAC, Chord pulse array), and one-bit or PWM converters (PS Audio DirectStream, Mola Mola Tambaqui). Almost everything published about their internals is a vendor or designer claim; third-party measurements test the outputs, not the claims.
2. Two families already do what our chain does: dCS oversamples all PCM "to 706.8kHz [sic] or 768kHz" before its 5-bit modulator [dcs-ringdac]; Chord runs 8 Fs → 16 Fs → 256 Fs filters and interpolates linearly to 2048 Fs before a 104 MHz shaper [stereophile-dave]. The 705.6/768k intermediate rate is a common design point, not our invention.
3. Advertised "NOS" and advertised internal rates do not always match the measurement: GoldenSound measured Denafrips' "NOS" as linear interpolation (ladder stepping 8x on the Terminator Plus, against an advertised 1.536 MHz) [goldensound-ares2; goldensound-tplus]; Stereophile measured the Holo May's NOS as a true zero-order hold [stereophile-may]. Only a measurement settles it.
4. The best-measuring ladder in the record is the Holo May (resolution "more than 22 bits", H2/H3 −120 dB); the best-measuring non-ladder is the Mola Mola Tambaqui (H3 −130 dB, ~22 bits) [stereophile-may; stereophile-tambaqui]. Neither is a chip DAC; neither relies on its own long filter (the Tambaqui's 44.1k filter leaves the 25 kHz image of a 19.1 kHz tone only 38 dB down).
5. Our speaker DAC is the Gustard DAC-R26 (fed over I2S-HDMI by the Holo Audio Red or the C19). L7Audiolab measured it at 95-96 dB SINAD, 116-117 dB dynamic range, linear to about −100 dBFS, NOS a true zero-order hold at 48k with a gentle analog roll-off (−3 dB near 92 kHz), and a 20 kHz tone in NOS at 48k producing in-band products up to −58 dBrA that OS mode removes [l7-r26]: its error falls with level, its coding is unpublished, and it should gain from external oversampling (`gustard-r26-evidence.md`).

## Contents
1. Evidence classes used here
2. Discrete ladders: Holo, Denafrips, Gustard, Schiit, others
3. Unit-element multibit: dCS Ring DAC, Chord pulse array
4. One-bit and PWM: PS Audio DirectStream, Mola Mola Tambaqui, Playback Designs
5. Table: rate, structure, filter, evidence
6. Gaps

---

## 1. Evidence classes
(b) = third-party measurement (one lab unless stated); (c) = vendor or designer statement; (d) = forum/review
assertion. Each line below carries its class.

## 2. Discrete ladders

### 2.1 Holo Audio (Spring, May; designer Jeff Zhu)
- (c, secondary) An "additional R2R resistor network … compensates the main R2R ladder", "works like trimming … digital
  controlled", separate ladders for PCM and DSD, DC coupled, class-A output [holo-claims].
- (b) Stereophile, May Level 3 [stereophile-may]: USB accepts 24-bit at 44.1k-1536k; NOS impulse "perfect" square with
  mirrored images and nulls at 44.1/88.2k; OS modes use one minimum-phase filter (stopband at 24 kHz at 44.1k);
  resolution "more than 22 bits"; linearity error "negligible to below −120dBFS"; H2 and H3 at −120 dB into 600 Ω;
  19+20 kHz IMD −114 dB; good J-test rejection with low spurs at 9-10 kHz.
- **Inference about the analog filter (e).** NOS response "down by 1dB at 19kHz (96kHz data …) and 22kHz (192kHz data)".
  The hold alone gives −0.57 dB at 19 kHz (96k) and −0.19 dB at 22 kHz (192k) (computed here), leaving about −0.43 dB at
  19 kHz and −0.8 dB at 22 kHz for the analog stage. A first-order low-pass with that loss has its corner near 45-50 kHz;
  a second-order Butterworth near 30-35 kHz (computed here, from 10·log10(1 + (f/fc)^(2n))). If so, at 705.6k the May's
  passband loss at 20 kHz is dominated by its analog filter (0.3-0.7 dB), not by the hold (0.0115 dB). Unverified: the
  analyzer's own band limit and the "−12 dBFS into 100k" conditions could account for part of it; measure (E3 in `experiments-for-our-chain.md`).
- (c) Jeff Zhu's own explanation, reproduced in the Spring 3 manual/dealer text [holo-spring3-manual]: plain 16-bit
  ladders struggle to be accurate; "segmenting and using R2R" (Rockna, Soekris) or trimming are the usual cures; "In
  Spring's design, an additional digital-controlled R2R ladder is employed to compensate for resistor tolerance … This
  ladder works similarly to trimming but provides more precise control"; same-batch resistors to keep drift relative;
  switch on-resistance named as a design limit; "OS" modes use an AK4137 (PCM to 352.8/384k, DSD to DSD256), "NOS"
  "directly sends the input stream to the DAC module"; separate ladder networks for PCM and DSD; a "de-glitch
  technology"; dealers quote "0.00005%" compensation accuracy (unverified). So Holo's fix is a measured, digitally set
  correction of the ladder in hardware: the hardware cousin of the known-level shaper (`r2r-ladder-dacs.md` §5).
- (d) Forum: the May "uses an analog reconstruction design which combats aliasing whilst retaining NOS impulse
  response" (Head-Fi post, search snippet) and is "at its best being sent high rate up sampled DSD content in NOS mode
  via HQPlayer" (AudiophileStyle post). Opinion only.

### 2.2 Denafrips (Ares II, Pontus, Venus, Terminator Plus)
- (c) R-2R, "26-bit" balanced ladders, FPGA, "true NOS", oversampling to 1.536 MHz; TAS describes the PCM conversion as
  sign-magnitude (search snippets; not a Denafrips document).
- (b) GoldenSound, Ares II: "NOS" is "linear interpolation at 768khz/705.6khz"; DSP disturbs swept-sine and linearity tests
  (Stereophile could not run a linearity test); SINAD vs level "jumps" near −40 dBFS; ~200 ms input buffering
  [goldensound-ares2].
- (b) GoldenSound, Terminator Plus: the impulse is linearly interpolated, and an APx555 at 2.5 MHz shows "eight 'steps'"
  per input sample in both NOS and OS modes: the ladder runs at 352.8/384k, not 1.536 MHz; ladder directly on the output,
  1250 Ω output impedance; AES17 DR 124.3 dB; "R2R sawtooth" near −40 dB [goldensound-tplus].
- Consequence for us (f): a Denafrips does not convert our samples bit-exactly; feeding it 705.6k may be resampled
  internally; known-level shaping (`r2r-ladder-dacs.md` §5) is impossible there.

### 2.3 Gustard DAC-R26 (our speaker DAC), Audio-gd R-series, Rockna, MSB, TotalDAC
- **Gustard DAC-R26** ("R2R + 1Bit dual native decoding", 2022). (c/d) Teardown [soundnews-r26]: custom fully balanced
  discrete ladders, a CPLD/FPGA driving them (reviewer guesses an Altera MAX II), XMOS XU-216 receiver, a "K2" clock
  synthesizer with femtosecond crystal or external 10 MHz, a "second order PLL", discrete output (LPF) stage; NOS and
  DSD Direct force fixed level (volume bypassed). The manual (c) [gustard-r26-manual]: NOS bypasses the interpolating FIR,
  "The raw PCM stream is sent into the R-2R ladder directly"; DSD Direct sends DSD to "the separate DSD decoding
  circuit"; I2S input PCM 44.1-768k and native DSD to DSD1024; three OS filters; spec THD+N ≤ 0.003 % at 1 kHz, DR
  > 115 dB, 100 Ω output. A later R26 II ("26-bit module derived from R30", retailer listings) exists. Vendor and forum claims that the OS mode runs the ladder at 8x (768k)
  are unverified. (b) L7Audiolab, APx555 [l7-r26], read from text and graphs:
  - 1 kHz full scale, 48k, 5 V balanced: SINAD 95.0/96.3 dB, harmonics out to 20 kHz at −110 to −125 dBrA;
  - linearity within ~0.1 dB to about −85 dBFS, +0.5 dB at −103/−105.5 dBFS, about +1 dB at −110 and +2 dB at −120 dBFS
    on the noise-corrected traces;
  - AES17 dynamic range 116.1/116.7 dB unweighted (left out of the first version of this topic);
  - NOS response = the pure hold (−2.5 dB at 20 kHz at 48k, null at 48 kHz, image lobe −13 dB at 65-70 kHz, −25 dB
    at 90 kHz), and beyond the hold about −0.2 dB at 20 kHz and −3 dB at 90 kHz (`gustard-r26-evidence.md` §2);
  - THD+N vs frequency: OS flat at ~0.002-0.003 %; NOS rises above 1 kHz to 0.18 % at 20 kHz (AES17 filter);
  - 20 kHz tone, NOS: products at 4, 8, 12, 16 kHz up to −58 dBrA and an in-band floor ~20 dB above OS; OS: −119 dB or lower. Other NOS ladders do not
    show this; a Holo Spring 3 in the same laboratory reads −100 dB at 20 kHz, 109-111 dB SINAD at 1 kHz and 130 dB dynamic range [l7-spring3];
  - DSD Direct (Roon DSD256): SINAD 68 dB; DSD converted to PCM (the default) measures better;
  - J-test at 12 kHz: sidebands, none above −135 dB.
  Consequences (e/f), rewritten in the examination: our 705.6/768k feed should remove the folded NOS products
  (`r2r-ladder-dacs.md` §3). The error falls with level, from about −95 dB at full scale to −116 dBFS or less at
  −60 dBFS, so this is not a plain untrimmed offset-binary ladder; its coding is unpublished. In NOS it is said to run on
  the source's I2S clock. The whole case, with an assumption register, is in `gustard-r26-evidence.md`.
  Its NOS behaviour at 705.6/768k input (true ZOH at that rate, or an internal resample) is not measured anywhere, and owners' reports conflict (`gustard-r26-evidence.md` §3a).
  (d) Owners' practice on Head-Fi (search snippets only; the pages refuse automated readers) [headfi-r26]: NOS, 768k,
  LNS15, with "DAC bits" of 15 ("supposed to be a good setting for this dac") down to 23; 768k is the R26's ceiling;
  opinions on 15 vs 16 vs 23 bits are listening reports. The 15-16-bit practice matches GoldenSound's SINAD/6 rule. The
  low-level mechanism of `r2r-ladder-dacs.md` §4b would support it only if the ladder had a large mid-scale step, which
  the linearity data do not show.
- Audio-gd R2R-series: an ASR forum thread with member measurements exists (search snippet); not read.
- Rockna Wavedream: R-2R with FPGA filters; GoldenSound shows its filter taking "several thousand hz to attenuate over
  100dB" [goldensound-mscaler]; ladder details not published.
- **MSB Technology** (Discrete, Premier, Reference, Select): (c, search snippets) fully balanced discrete ladder modules
  ("Prime", "Hybrid") "designed, manufactured and trimmed" by MSB, 2 to 8 modules per DAC, separate single-bit DSD
  mode. (b) Hi-Fi News lab, Discrete DAC [hfn-msb]: 114 dB A-wtd S/N, low-level linearity ±0.2 dB over 100 dB,
  0.0016-0.014 % THD at 0 dBFS, and "characteristic 'ripples' between −15dBFs and −50dBFs" in distortion vs level (the
  ladder signature of `r2r-ladder-dacs.md` §3); its own linear-phase filter >130 dB stopband; 192k input −1 dB at
  30 kHz, as with the Holo May an extra loss above the hold's.
- **TotalDAC** (Vincent Brient): (c, the designer's case study for the resistor maker, read in full [vpg-totaldac]) a
  24-bit R-2R of 96 Vishay foil resistors per channel at 0.01 % tolerance, driven by an FPGA ("69-bit processing",
  digital crossover), output "through the 0.01% resistors, into a C-L-C filter, through a capacitor, and then into the
  potentiometer", 1.6 V rms full scale, FFT floor "as low as −156 dB" on a −110 dBFS tone. By §3 of
  `r2r-ladder-dacs.md`, 0.01 % untrimmed resistors set a static floor near −90 dB unless selected or adjusted; the case
  study's "accurate setting of the DAC" suggests adjustment (unverified). (d) reviews: NOS with an optional FIR to
  correct the >3 dB treble droop.

### 2.4 Schiit multibit (Yggdrasil, Gungnir, Bifrost, Modi Multibit)
- (c) AD5791-class 20-bit precision DACs, a "closed-form" filter on a SHARC DSP that keeps the original samples, running at
  352.8/384 kHz, discrete JFET buffers [schiit-ygg].
- (b, secondary) GoldenSound notes a 192 kHz spur on the Yggdrasil, as if its converters update at 192k
  [goldensound-tplus]: a conflict with the vendor statement; unresolved.
- The AD5791's own data (1 ppm INL, 1-9 nV·s glitch, 1 µs settling [ds-ad5791]) is the only quantitative glitch data for
  any ladder used in audio products that we found.

## 3. Unit-element multibit
### 3.1 dCS Ring DAC (c, vendor white paper, read in full [dcs-ringdac])
48 equal current sources; an FPGA "Mapper" chooses which sources fire so that component errors are "averaged out over time"
and "the noise created by the Ring DAC [is] pushed outside of the audible band" (i.e. mismatch shaping in the DEM sense,
`multibit-delta-sigma-and-dem.md`); PCM "is first oversampled to 706.8kHz [sic, 705.6] or 768kHz. This is then modulated
to 5 bits at a rate between 2.822MHz and 6.144MHz". The paper's arguments against ladders (a 24-bit MSB needs
"0.000006 %" accuracy) and NOS (images beat with the signal, IMD in amplifiers) are standard and agree with
`r2r-ladder-dacs.md` §1 and `zoh-nos-mathematics.md` §8.

### 3.2 Chord pulse array (c, designer interview [stereophile-dave]; GoldenSound measurements (b))
WTA filter, 164,000 taps in DAVE (1,015,808 in the M Scaler [howard-hfn]); stages 8 Fs, 16 Fs, 256 Fs, linear interpolation
to 2048 Fs, two low-pass filters; 17th-order shaper at 104 MHz to 4-5 bits; 20-element pulse array of flip-flops with
"a high but constant switching rate"; second-order analog noise shaping in the output stage. In a video interview (undated here) Watts gives the design reason for the high
shaper rate: "the noise shaper runs at 104 MHz, most delta-sigma DACs they run at 3 MHz so that means there's a lot of
noise from 100 kHz and above … the noise is much less so your filtering requirements is less", with one amplifier
doing I/V and output [watts-yt-fpga, 03:27-03:54] (c). The dCS team describe the mapper the same way as the white paper
("algorithms … to determine which current devices get utilized … and for how long … averaging out those errors")
[dcs-yt-2025, 15:23-15:50] (c). Measured (b): AES17 DR
117.6 dB; filter only −100 dB at 22.05 kHz even with the M Scaler; jitter rejection excellent but not immune (25 ns of
injected 1 kHz jitter shows) [goldensound-dave]; M Scaler: −2.781 dB level, 719 ms latency, impulse-detection that outputs
a ZOH copy, >100 dB attenuation in <15 Hz, flat TPDF/Gaussian dither at 1x-8x and shaping at 16x [goldensound-mscaler].

## 4. One-bit and PWM
- **PS Audio DirectStream** (c/d, designer's forum posts and HFN): all inputs upsampled in an FPGA "to 30 bits @ 10 x the
  normal DSD rate", later "20x DSD64", then noise-shaped to a 1-bit DSD128 output into a passive low-pass and transformer;
  volume in the PCM domain [psaudio-ds].
- **Mola Mola Tambaqui** (b for outputs; internals secondary): upsampling to 3.125 MHz, PWM and a 32-step FIR conversion
  (Japanese review, search snippet, unverified); measured: USB to 768k, single linear-phase filter with only 38 dB image
  rejection at 25 kHz, H3 −130 dB, ~22 bits [stereophile-tambaqui].
- **Playback Designs** (Andreas Koch): (c) the Dream Series white paper [playback-dream]: all PCM inputs are upsampled
  "to a very high sample rate from where they are converted to DSD at an even higher sample rate", then "a proprietary
  digital process that further upsamples the signal to around 50MHz. At that point the sample rate is so high that a
  conversion to analog becomes quite trivial"; discrete conversion with an FPGA dedicated to the analog section driving
  four differential digital signals per channel, single master clock. An older interview gives the intermediate steps
  for 44.1k sources as 16 fs PCM, then DSD at 5.6 MHz (the-ear.net 2013, search snippet, (d)). No third-party
  measurement found.
- **Weiss** (DAC502, Helios): chip-based, not discrete: ESS Sabre DACs behind Weiss's SHARC DSP (review snippet and
  Stereophile measurement page title, secondary); listed here for completeness.

## 5. Table

| Design | Converter | Internal update rate | Own filter | "NOS"/bypass | Evidence |
|---|---|---|---|---|---|
| Holo May | discrete R-2R + compensation ladder, FPGA | input rate in NOS (to 1536k) | min-phase OS filter | true NOS (measured) | (b) + (c) |
| Gustard DAC-R26 | balanced discrete R-2R, CPLD/FPGA | input rate in NOS (48k measured; 705.6/768k unmeasured) | OS filter flat to ~23.5k at 48k | true NOS at 48k (measured) | (b) + (c) |
| Denafrips Terminator Plus | discrete R-2R, FPGA | 352.8/384k measured (1.536M claimed) | FPGA OS filters | "NOS" = linear interpolation (measured) | (b) vs (c) |
| Denafrips Ares II | discrete R-2R | 705.6/768k linear interp. (measured) | | same | (b) |
| Schiit Yggdrasil | AD5791-class | 352.8/384k (claim) or 192k (measured spur) | closed-form | none | (c) vs (b) |
| dCS Ring DAC | 48 unit current sources, mapper | 2.822-6.144 MHz, 5 bit | PCM → 705.6/768k | none | (c) |
| Chord DAVE | 20-element pulse array | 104 MHz shaper, 2048 Fs | 164k-tap WTA + 256 Fs stage | M Scaler input to 705.6/768k | (c) + (b) |
| Playback Designs (Dream) | discrete conversion of a DSD-type stream from an FPGA | ~50 MHz (claim) | proprietary PCM filters, PCM → DSD | none | (c) |
| PS Audio DirectStream | 1-bit | 10x-20x DSD64 internal, DSD128 out | FPGA | none | (c/d) |
| Mola Mola Tambaqui | PWM / 32-step FIR (secondary) | 3.125 MHz (secondary) | linear phase | none | (b) + (d) |

## 6. Gaps
Audio-gd internals; Playback Designs beyond its own white paper; MSB and TotalDAC beyond one lab report and one case study; the R26's behaviour at 705.6/768k; the Holo analog filter; glitch and settling
of any audio ladder. All in [still to read](../still-to-read.md).
