# Limiting and chain order

## Look-ahead limiters

### What is established

- Gain computer and smoothing for compressors and limiters: a static curve in dB, then attack and
  release one-pole ballistics ([formulas](volume-and-gain.md#ramps-smoothing-and-zipper-noise)) [C-giannoulis-2013]. With look-ahead, "the control is
  applied to a delayed version of the input signal", at the cost of latency [C-giannoulis-2013, §1.1].
- **Guaranteed brick-wall design** [C-signalsmith-2022]:
  1. Compute the per-sample "maximum allowed gain".
  2. Take a **moving minimum** over the look-ahead window ("for each input sample, the next N
     output samples are guaranteed to be ≤ that input sample").
  3. Apply an optional release before smoothing.
  4. Smooth with a **finite** moving average no longer than the moving minimum (cascaded box
     filters), so that "the output will be strictly below the input".
  5. Delay the signal by the same number of samples. Example settings in the article: 5 ms
     attack, 15 ms hold, 40 ms release.

  The article also says "the most straightforward approach would be to actually upsample the
  signal ... and then use these in the maximum-gain calculation". IIR smoothers (Sanfilippo,
  IFC-22) "never quite reach their target, so the envelope-follower can undershoot", and are then
  followed by a hard clip [C-signalsmith-2022; C-sanfilippo-2022, not retrieved].
- x42-dpl (based on Fons Adriaensen's DPL-1) [C-x42-dpl]:
  - Look-ahead latency 1.2 ms, rounded up to 8/16/32-sample multiples: 56 samples at 44.1 kHz,
    64 at 48 kHz, twice that at 88.2/96 kHz.
  - True-peak mode "only affects the detection mechanism (key input is 4x oversampled)".
  - The threshold is a hard guarantee: "will not allow a single digital-peak sample above this
    level".
  - Release runs from 1 ms to 1 s, with an automatic extended hold on low-frequency content "to
    avoid the limiter following the shape of the waveform".

### Formulas

Moving minimum over W samples, then a cascade of two box filters of h samples each, with W = 2h−1:

```
need[n] = min(1, thr / |y[n]|)
m[n]    = min_{k=0..W−1} need[n−k]                     (trailing moving minimum)
r[n]    = m[n] if m[n] < r[n−1] else αR·r[n−1] + (1−αR)·m[n]     (instant attack, exp. release)
s[n]    = (box_h * box_h * r)[n]                       (support 2h−1 = W)
out[n]  = s[n] · y[n − (W−1)]                          ⇒ |out| ≤ thr exactly; latency D = W−1
```

Proof sketch (checked numerically): every m[j] with j in [n−W+1, n] includes need[n−W+1] in its
window, and s[n] is a convex combination of those r[j] ≤ m[j].

### Numbers

Latency of the look-ahead window:

| window | 44.1 kHz | 48 kHz | 705.6 kHz | 768 kHz |
|---|---|---|---|---|
| 1 ms | 44 | 48 | 706 | 768 samples |
| 1.2 ms (DPL-1 style) | 53 (56 in DPL) | 58 (64) | 847 | 922 |
| 5 ms | 221 | 240 | 3528 | 3840 |

- The limiter above, with a 1 ms window at 705.6 kHz (h = 353, D = 704) and threshold −0.01 dB,
  held the output at **−0.01 dB in every test**. For a stationary fs/4 tone at +0.5 / +1 / +3.01 dB
  TP the output equals a pure gain change to within −237 dB (the error is only the one gain
  transition).
- Source-rate against output-rate limiting. Hot-master model at 44.1k, final 16× upsampler,
  threshold −0.01 dB; peak after the final upsampler:

  | master (RMS before clip) | no limiter | limit at 44.1k, sample-peak detect | limit at 44.1k, BS.1770 4× detect | limit at 44.1k, 16× detect | limit at 705.6k |
  |---|---|---|---|---|---|
  | −12 dBFS | +0.48 | +0.48 | +0.12 | −0.01 | −0.01 |
  | −10 dBFS | +2.52 | +2.51 | +0.14 | −0.01 | −0.01 |
  | −8 dBFS | +3.78 | +3.77 | +0.21 | −0.01 | −0.01 |

  A sample-peak limiter at source rate does nothing for inter-sample overs. A 4×-detect limiter
  leaves +0.1 to +0.2 dB overs: the meter's own error, plus a ±1-sample alignment of its
  envelope. **Applying a smooth gain at source rate is fine if detection uses the final
  upsampler's own output.** Detecting and applying at the output rate is exact by construction.
- Mean gain reduction for the −10 dBFS master at 705.6 kHz: −0.71 dB (minimum −2.19 dB).

### What it means for a build

- Build the limiter as **moving-min + FIR (box-cascade) smoothing + matching delay, at the output
  rate, channel-linked**. It is exact, deterministic and integer-length, which suits bit-exactness.
  A 1 ms window costs 706/768 samples of latency at 705.6/768 kHz, irrelevant for whole-file
  playback.
- A cheaper equivalent *(inference)*: run the same limiter at the source rate, but feed its
  detector with the upsampler's output (16×/max per source sample). The result above shows it is
  as good, and the gain path then runs at 1/16 the rate.

## Clipping versus limiting at the very end of the chain

### Numbers

Hard clip at 1.0 on the 705.6 kHz stream, against the look-ahead limiter above:

| input | peak at 705.6k | hard clip: error in band (<20 kHz) re signal | hard clip: total error | limiter |
|---|---|---|---|---|
| fs/4 tone | +0.50 dB | −36.0 dB | −31.5 dB | gain change only (−237 dB error) |
| fs/4 tone | +1.00 dB | −27.5 dB | −24.2 dB | gain change only |
| fs/4 tone | +3.01 dB | −14.8 dB | −13.5 dB | gain change only |
| hot master, RMS −12 (0.006 % of samples clipped) | +0.57 dB | −62.8 dB | −58.0 dB | mean −0.09 dB gain |
| hot master, RMS −10 (0.081 % clipped) | +2.18 dB | −45.2 dB | −42.3 dB | mean −0.71 dB gain |

- Clipping a tone 1 dB over produces in-band products at −27.5 dB, an order of magnitude worse
  than any DAC spec. That matches the measured −24 to −30 dB THD+N of studio DACs on +1.25 dBFS
  tones [C-nielsen-lund-2003, Table 3].
- At 705.6 kHz, clip products above 352.8 kHz fold back. Most of a clip's error is ultrasonic
  (total minus in-band above), but the in-band part alone is large.

### What it means for a build

- The limiter is the normal path. Keep a **hard clip after it as a pure safety net** that should
  never fire, and count and log every clipped sample. Never use clipping as the level control.
- The clip must sit **before** the noise shaper's quantiser, never inside its loop (next section; [Noise shaping](noise-shaping.md), "Overload, clipping and limit cycles").

## Order of operations: volume, limiter, dither / noise shaper

### What is established

- SoX's guarded chain is `gain -h rate … gain -rh dither`: attenuation before resampling, and
  dither as the last operation; formatting "requires headroom which cannot be reclaimed"
  [C-sox-ng-man].
- Nielsen & Lund place the inter-sample limiter last before conversion [C-nielsen-lund-2003, §5].

### Reasoning *(inference, standard DSP)*

- **Volume must precede the quantiser.** A gain applied to already-quantised (dithered, shaped)
  samples makes off-grid values that need a second quantisation. Without new dither that second
  quantisation is undithered truncation, with correlated distortion. With new dither it adds a
  second noise floor, and it scales the shaped noise of the first stage. Any gain also changes the
  first stage's error spectrum relative to the signal.
- **The limiter and safety clip must also precede the noise shaper.** A clip inside the error
  feedback loop of a high-order shaper drives it unstable ([Noise shaping](noise-shaping.md)).
- **Headroom for the shaped noise itself.** The quantiser output is y + e_shaped with
  |e_shaped| ≤ ‖h_NTF‖₁ · max|e|. For NTF = (1 − z^−1)^k, ‖h‖₁ = 2^k. With TPDF dither,
  max|e| ≤ 1.5 LSB, so at 24 bits:

  | NTF order k | peak shaped error | headroom needed |
  |---|---|---|
  | 5 | ≤ 48 LSB (−105 dBFS) | 0.00005 dB |
  | 9 | ≤ 768 LSB (−81 dBFS) | **0.0008 dB** |

  An optimised high-order NTF has its own ‖h‖₁, computable from its taps. Practical rule: set the
  limiter threshold a little below full scale (for example −0.01 dB = 0.99885, which is about
  9600 LSB of margin at 24 bits) and saturate the integer conversion at ±(2^23−1) anyway.
- Volume before or after the upsampler: a constant gain commutes with a linear time-invariant
  (LTI) filter, so results match up to rounding. A *ramping* gain does not commute exactly. A ramp
  at the source rate is band-limited by the upsampler; a ramp at the output rate spreads modulation
  sidebands up to its own bandwidth ([ramps](volume-and-gain.md#ramps-smoothing-and-zipper-noise)). Bit-exactness needs the order fixed and documented,
  whichever is chosen.

### Recommended chain *(inference, from the sections above)*

```
decode (int) -> double
  -> volume: integer code -> correctly rounded table gain, FIR-shaped dB-linear ramp,
     explicit operation order, -ffp-contract=off
  -> upsampler (double)                                      ([Windowed-sinc interpolation](windowed-sinc.md))
  -> output-rate true-peak-exact limiter: moving-min + box cascade + delay,
     channel-linked, threshold about -0.01 dBFS
  -> safety clip at +/-thr (counts and logs, should never fire)
  -> TPDF dither + noise shaper -> 24-bit                    ([Dither](dither.md))
  -> saturate to +/-(2^23 - 1)  -> transport
```

### What it means for a build

- Volume and limiter in double, before the shaper. The quantiser is the last arithmetic stage.
- Leave at least ‖h_NTF‖₁ · 1.5 LSB of margin between limiter threshold and full scale. It is a
  fraction of a millidecibel at 24 bits.
