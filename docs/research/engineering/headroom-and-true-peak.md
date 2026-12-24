# Headroom and true peak

## Inter-sample overs and true peak

### What is established

- **BS.1770-5 Annex 2** (Nov 2023) defines the true-peak meter: (1) attenuate 12.04 dB (2-bit
  shift; "not necessary if the calculations are performed in floating point"); (2) 4× oversample;
  (3) low-pass filter; (4) absolute value; (5) convert to dB TP, adding back 12.04 dB. At 96 kHz
  input "2× over-sampling would be sufficient". Meters that "use an oversampled sampling rate of at
  least 192 kHz" report dB TP [C-itu-bs1770-5, Annex 2 §§1–3].
- The example filter is "order 48, 4-phase, FIR interpolating", 12 taps per phase. Phases 0 and 3
  are mirror images, as are 1 and 2 [C-itu-bs1770-5, Annex 2 §3]:

  ```
  Phase 0: 0.0017089843750  0.0109863281250 -0.0196533203125  0.0332031250000 -0.0594482421875  0.1373291015625
           0.9721679687500 -0.1022949218750  0.0476074218750 -0.0266113281250  0.0148925781250 -0.0083007812500
  Phase 1: -0.0291748046875 0.0292968750000 -0.0517578125000  0.0891113281250 -0.1665039062500  0.4650878906250
           0.7797851562500 -0.2003173828125  0.1015625000000 -0.0582275390625  0.0330810546875 -0.0189208984375
  Phase 2: (Phase 1 reversed)          Phase 3: (Phase 0 reversed)
  ```

  Every coefficient is a multiple of 2^−13, so it is exact in any binary format. **No phase has a
  unit tap**, so the meter never evaluates exactly at an input sample instant. The phases sit near
  1/8, 3/8, 5/8 and 7/8 of a sample (computed below).
- Under-read bound in the informative attachment (by AES SC-02-01): "maximum under-read (in dB) =
  20·log(cos(π·fnorm/n))". For fnorm = 0.45 or 0.5 it is 0.554 / 0.688 dB at 4×, 0.136 / 0.169 at
  8×, 0.034 / 0.042 at 16× and 0.008 / 0.010 at 32×. The attachment also says "a 3 dB under-read
  for an unfortunately-phased tone at a quarter of the sampling frequency" on a sample-peak meter,
  and that transient under-reads "can commonly be several dBs" [C-itu-bs1770-5, Attachment 1 to
  Annex 2].
- **EBU Tech 3341 (2023)** §2.6: an EBU-Mode meter must meet the tolerances of test signals 15–23,
  **+0.2/−0.4 dB TP**, "including any pass-band ripple in the upsampling filter and the
  'under-read'". The signals [C-ebu-tech3341, Table 1]:
  - 15: fs/4, 0.5 FFS, 0°
  - 16: fs/4, 45°
  - 17: fs/6, 60°
  - 18: fs/8, 67.5°, all expecting −6.0 dB TP
  - 19: fs/4, 1.41 FFS, 45°, expecting +3.0 dB TP
  - 20–23: an fs/6 tone at 0.5 FFS containing one period of fs/4 at 1.0, built at 4·fs, low-pass
    filtered and decimated with offsets 0–3, expecting 0.0 dB TP
- **EBU R 128-2023**: the true peak of a programme "shall not exceed −1 dBTP", and "Maximum True
  Peak Levels may be lower for different distribution systems and data reduction rates"
  [C-ebu-r128]. EBU Tech 3342 (Loudness Range) is a companion document and does not touch peaks
  [C-ebu-tech3342].
- **Nielsen & Lund 2003 (AES 23rd Int. Conf.)** [C-nielsen-lund-2003]:
  - A sampled sine's digital peak "may be up to 3 dB lower than the theoretical, or analog, peak
    value".
  - Test tones 11025 / 7350 / 5512.5 Hz at 44.1 kHz with worst phases reach about +3.0 / +1.25 /
    +0.69 dBFS.
  - A first-order high-pass on a low-frequency square wave raises the peak "up to 6 dB".
  - In 44 commercial pop/rock CDs, many tracks had more than 25 overs per 10 s between 0 and
    +1 dBFS, plus further overs above +1 dBFS (their Table 1).
  - Studio DACs fed +0.69 / +1.25 / +3.00 dBFS tones went from THD+N of −86 dB (at 0 dBFS) to
    −30 / −24 / −16 dB (Yamaha O2R) and −29 / −24 / −16 dB (Lexicon PCM90). The one unit with
    "3 dB HR" stayed at −89 to −86 dB (their Table 3).
  - Perceptual codecs on hot CD excerpts produced peaks up to +5.3 dB re the half-scale channel
    (MPEG-1 Layer III, 128 kbit/s) (their Table 4).
  - Remedies tested: a small fixed headroom, or "an inter-sample precision digital limiter with the
    threshold value set to −0.3 dBFS", after which "the distortion of the DACs disappeared almost
    completely".
- **Lund 2006 "Stop Counting Samples"** (AES 121st, slides only were available): PPM and sample
  meters on programme can differ by "3-4 dB or more", and CD players "could take ... 200-700 ms to
  get out of distortion latch-up" [C-lund-2006].
- **Benchmark (vendor app note, Siau 2017)** [C-benchmark-siau]:
  - Steely Dan "Gaslighting Abbie": 1129 inter-sample overs in about 5 min (3.7/s), highest
    +0.8 dBFS; 993 of them at least +0.5 dBFS.
  - Other tracks: +0.486, +0.565 and +1.49 dBFS. An 88.2 kHz release hard-limited to −0.01 dBFS
    still showed +0.485 dBFS overs at 4×.
  - Method: −3 dB, 8× interpolation, measure.
  - Claim: "Every D/A chip and SRC chip that we have tested ... has an intersample clipping
    problem". This is a vendor claim.
- Open implementations:
  - libebur128 uses a 49-tap Hann-windowed sinc, 4× below 96 kHz, 2× below 192 kHz, and **no
    oversampling at 192 kHz and above** [C-libebur128, `interp_create`, `ebur128_init_resampler`].
  - x42-dpl does true-peak detection with a "4x oversampled" key input [C-x42-dpl].

### Formulas

```
Sine at fs/N, worst phase (peak midway between two samples):  overshoot = −20·log10(cos(π/N)) dB
Sample-peak under-read for content up to f_max at rate fs:     20·log10(cos(π·f_max/fs))
n× oversampled meter, BS.1770 bound:                           20·log10(cos(π·fnorm/n))
Continuous Gibbs limit, full-scale square:                     (2/π)·Si(π) = 1.17898  (+1.430 dB)
```

### Numbers

**Classic patterns, samples bounded by ±1.0, ideal periodic band-limited reconstruction:**

| pattern | true peak | overshoot |
|---|---|---|
| sine fs/4 at 45° = sequence +1,+1,−1,−1 ("alternating ±FS at fs/4 phase offset") | 1.414214 | **+3.010 dB** |
| sine fs/6 at 30° | 1.154701 | +1.249 dB |
| sine fs/8 at 22.5° | 1.082392 | +0.688 dB |
| sine fs/12 at 15° | 1.035276 | +0.301 dB |
| sine fs/16 at 11.25° | 1.019591 | +0.169 dB |
| +1,−1 (fs/2) | 1.000000 | 0 (Nyquist cosine sampled at its peaks) |
| fs/6 square (+1×3, −1×3) | 1.188071 | +1.497 dB |
| +1,+1,+1,−1 (duty 3/4) | 1.249997 | +1.938 dB |
| fs/8 square | 1.312127 | **+2.360 dB** |
| fs/16 square | 1.289589 | +2.209 dB |
| fs/32 square | 1.284100 | +2.172 dB |
| fs/100 square (441 Hz at 44.1k) | 1.282469 | +2.161 dB |
| 20 Hz square at 44.1k | 1.282531 | +2.161 dB |
| random ±1 sequence, 16384 samples (20 draws) | | median **+8.62 dB**, max +9.09 dB |
| MLS order 15 (±1) | | **+8.24 dB** |

A sampled full-scale square wave overshoots by **+2.16 dB**, not by the continuous-time Gibbs
+1.43 dB: band-limiting at fs/2 rings around an edge that falls between samples. Fully clipped
"square" material at 0 dBFS therefore reconstructs to about +2.2 dB TP.

**The BS.1770-5 example filter, analysed:**

- Per-phase DC gain: phases 0 and 3 +0.0138 dB, phases 1 and 2 **−0.2375 dB**. Per-phase gain
  ripple is ±0.22 dB in the audio band:

  | f | phase 0/3 gain | phase 1/2 gain |
  |---|---|---|
  | 1 kHz | +0.009 dB | −0.172 dB |
  | 5 kHz | −0.021 dB | +0.171 dB |
  | 8 kHz | +0.023 dB | −0.224 dB |
  | 12 kHz | −0.021 dB | +0.221 dB |
  | 20 kHz | −0.093 dB | −0.108 dB |

- As a single 48-tap filter at 192 kHz: passband 0–20 kHz within −0.11/+0.10 dB; −0.67 dB at
  21 kHz, −1.77 dB at 22 kHz, −6.2 dB at 24 kHz, −15.3 dB at 26 kHz; image rejection only about
  −40 dB above 28 kHz. It is a metering filter, not a listening filter, which the attachment itself
  says.
- Phase delays near 8 kHz are 5.878 / 5.622 / 5.378 / 5.122 input samples, evenly spaced at about
  0.25. Read against tap 6, the phases sit 0.12, 0.38, 0.62 and 0.88 of a sample before it, so
  1/8, 3/8, 5/8, 7/8 as stated above.
- Sine reading against the true peak, worst over phase, at 48 kHz:

  | f | reading range |
  |---|---|
  | 997 Hz | +0.009 dB |
  | 8 kHz | −0.295 … +0.023 dB |
  | 12 kHz | −0.197 … **+0.220** dB |
  | 16 kHz | −0.294 … +0.022 dB |
  | 20 kHz | −0.140 … −0.093 dB |
  | 21.6 kHz | −0.455 … −0.418 dB |

  The error is dominated by per-phase gain ripple, not by the 4× grid. At 8 kHz the under-read
  is −0.30 dB where the formula gives −0.075 dB, and at 12 kHz the meter **over-reads** by
  +0.22 dB, right at EBU's +0.2 dB limit.
- EBU Tech 3341 signals through this filter: #15 −6.218 (expected −6.0), #16 −5.976, #17 −6.316,
  #18 −6.028, #19 +3.029 (expected +3.0), all inside +0.2/−0.4. For #20–23 (synthesised for this test, true
  peak −0.18 to −0.23 dB) the meter read −0.23 to −0.34 dB, 0.06–0.11 dB under the true value.

**At the output rates a sample-peak check is already a true-peak meter.** The maximum under-read is
**−0.0345 dB** for content up to 20 kHz at 705.6 kHz, −0.0419 dB for 22.05 kHz at 705.6 kHz and
24 kHz at 768 kHz, −0.139 dB at 352.8 kHz, and −0.563 dB at 176.4 kHz. Upstream of a NOS DAC
(no further digital interpolation) the 705.6k/768k samples *are* the DAC codes. Their maximum is
the digital clip criterion exactly; only the analogue reconstruction can add the hundredths of a dB.

**Hot masters (models):**
- *Clipped sines at 44.1 kHz* (sample peak 0 dBFS after a hard clip): 997 Hz driven +6 / +20 dB
  gives +0.20 / +1.23 dB TP. 5 kHz +10 dB gives +2.14 dB TP. **10 kHz +6 dB gives +3.15 dB TP**,
  and +20 dB gives +3.37 dB TP.
- *20 kHz band-limited Gaussian noise at a given RMS, then hard-clipped at 0 dBFS* (true peak at
  64×):

  | RMS before clip | samples clipped | true peak |
  |---|---|---|
  | −14 dBFS | <0.01 % | +0.06 dB TP |
  | −12 dBFS | 0.01 % | +0.95 dB TP |
  | −10 dBFS | 0.15 % | **+2.41 dB TP** |
  | −8 dBFS | 1.17 % | **+3.50 dB TP** |
  | −6 dBFS | 4.59 % | **+4.69 dB TP** |

  This brackets the published measurements (+0.5 to +1.5 dB on real CDs per Benchmark; frequent
  overs above +1 dB per Nielsen & Lund) and shows how **+3 dB or more** arises in clipped "loudness
  war" masters *(inference from the model)*.

### What it means for a build

- Do the clip/over check, and any limiting, **on the engine's output samples at 705.6/768 kHz**.
  That is exact for a NOS chain, with 0.04 dB of analogue slack. No separate 4× true-peak meter is
  needed in the output path.
- Use BS.1770 Annex 2 only for *reporting* dB TP of source files. Its own error is −0.46/+0.22 dB,
  inside EBU's tolerance.
- Expect sources up to about +2.5 dB TP routinely, +3 to +5 dB TP for clipped masters, and well
  above that only for pathological or synthetic signals (next section).

## Worst-case reconstruction overshoot for bounded input (theory)

### What is established

- Nielsen & Lund: "For a given filter it is possible to construct a test signal which will excite
  the filter in a worst-case fashion ... to create an impulse-like output" [C-nielsen-lund-2003,
  §2.2]. They did not quantify it.
- The ideal cardinal (sinc) series has no finite bound for bounded samples. The argument is the
  harmonic series below *(standard result; derivation computed here, no primary source retrieved)*.

### Formulas

For an interpolation filter in polyphase form h_p[k], the largest possible output for any input
with |x[n]| ≤ 1 is the L1 norm of the worst branch. The input x[n] = sign(h_p[−n]) attains it:

```
max |y| = max_p  Σ_k |h_p[k]|
ideal sinc, at the half-sample point, truncated to ±M taps:
  Σ_{n=−M+1}^{M} |sinc(n − 1/2)| = (2/π) Σ_{k=0}^{M−1} 1/(k + 1/2) ≈ (2/π)(ln 4M + γ)  -> ∞
```

### Numbers

Ideal sinc truncated to ±M taps:

| M | 1 | 2 | 10 | 100 | 1000 | 1e4 | 1e5 | 1e6 | 1e7 |
|---|---|---|---|---|---|---|---|---|---|
| peak | 1.273 | 1.698 | 2.716 | 4.182 | 5.648 | 7.114 | 8.579 | 10.045 | 11.511 |
| dB | +2.10 | +4.60 | +8.68 | +12.43 | +15.04 | +17.04 | +18.67 | **+20.04** | +21.22 |

The asymptote (2/π)(ln 4M + 0.5772) matches to four decimals at M = 1e3 and 1e6.

Practical 44.1k → 16× Kaiser-windowed sinc interpolators. Worst-case peak for |x| ≤ 1:

| design | taps (zero crossings each side) | worst case |
|---|---|---|
| fixed transition 20.0 → 24.1 kHz, 100 / 140 / 180 dB | 1105 / 1585 / 2065 (35–65) | +8.96 / +9.31 / +9.55 dB |
| fixed transition 20.0 → 22.05 kHz, 100 / 140 / 180 dB | 2209 / 3167 / 4127 (69–129) | +8.62 / +8.85 / +9.01 dB |
| fixed transition 21.0 → 22.05 kHz, 100 / 140 / 180 dB | 4311 / 6183 / 8055 (135–252) | +9.90 / +10.09 / +10.23 dB |
| fixed transition 21.5 → 22.05 kHz, 100 / 140 / 180 dB | 8227 / 11801 / 15375 (257–480) | +10.97 / +11.14 / +11.27 dB |
| β = 12, cutoff fs/2, the window *lengthening* (transition shrinking) | 32 → 1024 → 8192 zero crossings | +8.63 → +13.82 → **+15.89 dB** |
| BS.1770-5 meter, worst branch (phase 1/2) | 12 | +6.12 dB (phase 0/3: +3.13 dB) |

- With a **fixed** transition band the bound converges in length and is set by the transition
  width: about +9 dB for a 20 kHz passband edge, +11 dB for 21.5 kHz.
- A "long sinc" whose transition narrows as it lengthens tends to the harmonic-series divergence:
  +16 dB at 8192 zero crossings each side. The relevant parameter is the filter's own transition
  band.
- Real music is nowhere near this. The pathological input is a ±full-scale binary sequence matched
  to the filter. Random ±1 sequences reach about +8.6 dB, and the clipped-noise master model reaches
  +4.7 dB at 4.6 % clipped samples.

### What it means for a build

- **No fixed headroom can guarantee no overs** for arbitrary bounded input through a sharp, long
  filter (+9 to +16 dB worst case). A final safety stage at the output rate is mandatory, and fixed
  headroom only lowers how often it acts.
- In a double-precision pipeline the upsampler itself cannot overflow. Overs are a problem only at
  the 24-bit quantiser ([chain order](limiting-and-chain-order.md)).

## Headroom practice before oversampling filters

### What is established

- Benchmark DAC2/DAC3: an external interpolator "that has 3.5 dB of headroom above 0 dBFS", with
  the ESS D/A chips driven "at −3.01 dB so that no clipping will occur inside the ES9018 and
  ES9028PRO" [C-benchmark-siau]. This is a vendor claim. The rationale is that +3.01 dB covers
  the fs/4 worst case for a sine.
- Nielsen & Lund: "a small headroom was found to be sufficient to avoid problems in the tested
  converters". The one studio unit with "3 dB HR" kept THD+N at about −86 to −91 dB for
  +0.69 to +3 dBFS overs. The fast inter-sample limiter at −0.3 dBFS made DAC distortion "disappear
  almost completely" without lowering loudness [C-nielsen-lund-2003, §4.2, §5, Table 3].
- SoX/sox_ng: `-G/--guard` is shorthand for `gain -h rate … gain -rh dither`: headroom before the
  rate converter, reclaimed after, "guarantees never to clip nor amplify". "Output formatting
  (dithering and bit-depth reduction) also requires headroom which cannot be reclaimed"
  [C-sox-ng-man].
- EBU R 128: programme true peak ≤ −1 dBTP for broadcast delivery [C-ebu-r128].

### Numbers

- −3.01 dB covers every **sine** (≤ +3.01 dB). −3.5 dB (Benchmark) adds 0.5 dB margin. It does not
  cover clipped masters (+3.15 to +4.7 dB TP in the models above) or adversarial input (+9 dB and
  up, worst-case section above).
- Fixed headroom costs SNR one for one in a fixed-point DAC. In a 24-bit output with high-order
  noise shaping the cost is negligible next to the analogue noise floor *(inference)*.

### What it means for a build

- In a double-precision pipeline, "headroom before the oversampling filter" is not needed for the filter.
  It matters only at the point where the signal becomes 24-bit integers.
- A sensible policy *(inference)*: keep the user volume law's top at 0 dB. Put a true-peak-exact
  [limiter](limiting-and-chain-order.md) before the quantiser. Optionally offer a −3.5 dB "safe max" so the limiter is idle
  on everything except clipped masters. That is the Benchmark choice, without its fixed-point
  constraint.
