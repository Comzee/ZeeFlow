# HQPlayer's dithers and PCM noise shapers: what is published and measured, and what it means

**Summary.** Signalyst publishes one-paragraph descriptions and recommended rates (manual 5.7.3) and, in forum posts,
claims that 20-bit noise shaping "corrects" R-2R linearity errors. The facts below are separated by source: manual (c), developer posts (c),
third-party measurements (b), and our computations (e).

Contents
1. What Signalyst publishes
2. Third-party descriptions and measurements
3. The R-2R "linearity correction" claim, examined
4. What a new design should do

---

## 1. What Signalyst publishes
HQPlayer Desktop manual v5.7.3, "Noise-shaping / dither" [HQP-man] (quoted briefly, paraphrased otherwise):

| Name | Manual's description | Recommended rates |
|---|---|---|
| none | rounding only; for bit-perfect testing; "Not recommended" | – |
| NS1 | simple first-order shaping | "mostly 176.4/192 kHz"; "Use of NS1 with equipment sensitive to ultrasonic noise is not recommended" |
| NS4 | fourth-order; "similar in shape as 'shaped' dither" | ≥ 88.2 kHz |
| NS5 | fifth-order, "fairly aggressive" | 8x and 16x; not below 192k; "especially good for PCM1704 at those highest rates" |
| NS9 | ninth-order, "very aggressive" | "especially 4x (176.4/192 kHz)"; good for "older 16-bit 4x rate capable multibit DACs like TDA154x" |
| LNS15 | "15th order linear noise shaping", "smooth noise-shaping slope" | 16x (705.6/768k); usable at 8x; not below |
| RPDF | white, "computationally light", "only suitable for 24-bit or higher" | – |
| TPDF | "industry standard"; "recommended for general purpose use" | any; recommended at 44.1/48k |
| Gauss1 | "high quality flat frequency dither" | ≤ 96 kHz "where noise-shaping is not suitable" |
| shaped | shaped dither "to lower audibility of the dither noise" | ≥ 88.2/96k |

"Always recommended to use at least TPDF dither." Under "Bits": set the DAC's real input width; "For Holo Audio and
Denafrips R2R DACs, setting Bits to 20 is recommended"; with "a suitable noise-shaper, such as LNS15, NS9 or NS5 …
with high output rates, linearity errors inherent to all R2R DACs can be corrected. This will lower distortion of
especially low level signals and reduce zero-crossing distortions" [HQP-man p. 19-20].

Developer post (Jussi Laako as "Miska", 2020): Holo Spring 2 at 1.4112 MHz, 1 kHz at −120 dBFS: TPDF to 24 bits versus
"noise-shaped to 20-bit to match linear range of the R2R ladder" — the latter "at least 20 dB (10x) cleaner", "limited
by analog noise floor" [Miska-AS20]. The two plots, read off the pixels (**vendor's own measurement**; the shaper is NS5 by the image's file name, the text does not name it):

| 1 kHz at −120 dBFS, 1.4112 MHz, dB re full scale | 24-bit TPDF | 20-bit NS5 |
|---|---|---|
| harmonics 3, 5, 7, 9, 13 kHz | −143, −141, −150, −142, −142 | none above the noise (trace top −159) |
| harmonics up to the plot's end, 90 kHz | many odd ones, −143 to −154 | none |
| noise trace, 4-40 kHz (top / bottom) | −160 / −167 | the same within 0.3 dB |
| noise trace, 80-89 kHz | −162 / −169 | the same within 0.1 dB |

- The strongest harmonics fall by at least 16 to 18 dB; the plot's noise hides how much more, so "at least 20 dB" goes slightly past what it shows. **The noise floor does not change**: it is the analogue one in both.
- The plot ends at 90 kHz, so it says nothing about the ultrasonic cost.
- Word length and shaper were changed together, at one level, on one DAC; bin width, averaging and repeats are not given. It cannot separate NS5 from plain 20-bit TPDF, and says nothing about upper-bit errors or LNS15.
- Three more plots (0 to 5 MHz, a full-scale sweep) compare images: the DAC's own 8x oversampling leaves them at about −61 dB around 352.8 kHz and −84 dB around 705.6 kHz; oversampling in the player to 1.4112 MHz leaves none visible above
  a floor of about −105 dB. That shows the filter and the rate, not the shaper.

Later developer statements (c):
- 2021, Holo May thread: LNS15/NS9/NS5 "at high rates like 705.6/768k or 1.4112/1.536M allows you to have way over
  20-bit worth of dynamic range in audio band … In addition, they further linearize the DAC's conversion process,
  thanks to the analog filters in the DAC output stage" [AS-Miska21b]; and "20-bit recommendation combined with NS5,
  NS9 or LNS15 noise shaper is based on measurements. Sending 24-bits there will just significantly increase
  distortion of especially low level signals and linearisation effect of noise shaper designed for this purpose is
  just lost because the conversion ladder doesn't have enough precision. Correct way to come up with number of DAC
  bits is to measure the DAC's analog output" [AS-Miska21].
- 2025, Roon community: 20 bits "removes non-linearity distortion from the output when combined with a suitable
  noise-shaper like LNS15 and high enough output rate (352.8k or higher), on Holo Audio R2R DACs … Most other R2R DACs
  need lower values" [Roon-289917]; with LNS15 or NS9 at ≥ 352.8k (preferably 705.6/768k) a 20-bit output has "more
  audio band dynamic range than what TPDF dithered 24-bit would have, and less distortion" [Roon-289917]; the
  measurement recipe: 705.6k, LNS15, volume −120 dB, lower Bits until the harmonics disappear [Roon-261032].
Our model (§3, `word-length-and-the-dac.md` §3) agrees with the first and third statements and with the "less
distortion" claim for ladders whose low bits are poor; it does not reproduce "linearise … thanks to the analog
filters": a static ladder's code-dependent error is not removed by the shaper or the analogue filter unless the
shaped noise is large (binomial-class), or unless the shaper knows the ladder, a published technique
(`known-level-shaper.md`).

Searches for a Signalyst paper, patent or talk describing the shapers' design found none (patent searches for the
assignee and the inventor return nothing relevant). Class: all of §1 is vendor
claim (c).

## 2. Third-party descriptions and measurements
- **Archimago (2019), HQPlayer 3.25.2, measured** with an ESS ES9038Pro DAC (Oppo UDP-205) and an RME ADI-2 Pro ADC,
  16-bit output [Archimago19] (b, measured; read in full, plots not captured): Gauss1 "sits a little lower in noise
  level than TPDF", RPDF "a bit higher"; at 16/88.2k "NS5 and NS9 … very low up to 3-5 kHz, after which it rises very
  rapidly to an even higher level than NS1 and NS4"; at 16/352.8k "the NS9 noise floor remains very low up to ~20 kHz
  while NS5 maintains the low noise level up to … 15 kHz and crosses the level of the TPDF dithering noise floor at
  around 20 kHz"; "shaped" dither: lower overall, but "not as smooth as TPDF with occasional spurious noise".
  LNS15 did not exist then.
- A reviewer's guide recommends LNS15 for NOS R-2R DACs because it "gives hundreds of dB of digital dynamic range in
  the audible band" [Golden-guide] (d). The same reviewer measured LNS15's noise floor about 220 dB below the signal, against about
  130 dB for the Chord M Scaler (`../09-hqplayer-and-commercial-upsamplers/third-party-measurements.md`).
- Forum posts claim most R-2R DACs are linear only to 14-16 bits and that sending 24 bits to them measures worse than
  15-20 (d; unverified).
- Stereophile's measurements of discrete R-2R DACs (HoloAudio May L3: > 22-bit resolution, linearity error negligible to
  below −120 dBFS; Denafrips Terminator/Ares II: ~22 bits but an unexplained ±1 dB toggling linearity error) are
  summarised in `word-length-and-the-dac.md` §2 [Stereophile-May; Stereophile-Denafrips]. They used 24-bit data at
  1x, not HQPlayer's shapers.
- No third-party *measured* spectrum of NS5/NS9/LNS15 on an R-2R DAC was found ([still to read](../still-to-read.md)); the developer's own NS5 plot is in §1.

## 3. The R-2R "linearity correction" claim, examined
Static ladder model (computed here at 705.6k; details in `word-length-and-the-dac.md` §3):
- With a 24-bit ladder whose bottom 4 bits are poor (50 % weight errors) and the rest good, at −120 dBFS:
  24-bit flat TPDF → N+D −124.8 dBFS, harmonics −125.0; 20-bit flat TPDF → −127.6 / −139.2; **20-bit with a binomial shaper of order 8 → −144.0 / −158.0**. That is 19 dB less N+D and 33 dB
  less harmonic distortion than the 24-bit word: consistent in kind with the developer's plots (harmonics at least 16 to 18 dB lower, noise unchanged because it is analogue) [Miska-AS20]. Our model ladder is the worse one: its
  24-bit harmonics sum to −125 dBFS, his to about −137 (harmonics 2 to 9). The
  mechanism is mostly simple: sending 20-bit words never exercises the bad bits, and the shaper restores the noise floor that
  truncating to 20 bits would cost.
- With a 20-bit ladder with mismatched *upper* bits, no shaper corrects anything at −60 or −20 dBFS: N+D and harmonics
  are set by the ladder (e.g. −125.9 dBFS N+D for all shapers at −20 dBFS, mismatch r = 2·10⁻⁶ seed 2). At −90 dBFS a shaper
  with a large out-of-band error (binomial N = 8, rms 57 LSB) lowers the ladder's N+D by 12 dB and its harmonics by 24 dB relative to
  flat TPDF: large shaped noise acts as linearising dither across the bad transitions. The quieter binomial N = 5 gives 9 and 11 dB.
So the claim is true in the sense "match the word length to the ladder's linear range and shape to recover the floor";
it is not true in the sense "the shaper corrects the ladder's errors", except for very-low-level signals and only with
much more out-of-band noise than a normal shaper makes. (Static model only: glitches, settling and the analogue stage can change
this either way; to be measured.)

## 4. What a new design should do (class f)
TPDF in every loop; input clamp + fixed headroom ≥ 1.5‖h‖₁; a long-period generator with independently seeded channels; word length set to
the DAC's linear range; zeros on or inside the unit circle; and no large out-of-band peak when the output is 24 bits (flat TPDF or a low-H∞ design
meets every measurable target with less ultrasonic power, `high-rate-shaper-design.md` §4).
