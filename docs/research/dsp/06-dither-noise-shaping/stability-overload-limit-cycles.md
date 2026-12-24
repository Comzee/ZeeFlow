# Stability, overload, limit cycles and noise modulation of multi-bit shapers

**Summary.** A multi-bit shaper with TPDF dither is linear and unconditionally stable as long as its quantiser never
clips: `|x| ≤ FS − 1.5‖h‖₁` LSB guarantees it. Once the word does clip, a loop can wind up: in simulation binomial N = 5 and 8 loops diverged after
a 10-sample over of +0.01 dB. The published remedy is to detect a clip and reset the loop. Without dither a loop can limit-cycle (an idle tone); with TPDF there are no idle tones and no noise modulation.

Contents
1. The no-overload condition (multi-bit)
2. What happens when it is violated (computed here)
3. Guards that work and guards that do not
4. Limit cycles and idle tones, with and without dither
5. Noise modulation inside the loop
6. Intersample peaks, clipping and the order of operations
7. One-bit and few-level loops (pointer)

---

## 1. The no-overload condition
Units: LSB, quantiser output codes in [BOT, TOP]. In the loop `y = x + (NTF ∗ w)`, with `|w| ≤ 1.5` for TPDF
(|d| ≤ 1, rounding ≤ 0.5). If the quantiser has not clipped up to time n, w has been bounded, so
`|y[n] − x[n]| ≤ 1.5·‖h‖₁` and therefore **the quantiser does not clip at n if `|x[n]| ≤ FS − 1.5‖h‖₁`**; by induction
it never clips. This is Schreier's multibit guarantee `u_max = nlev + 1 − ‖h‖₁` restated in LSB units [Schreier-slides
p. 15, the [engineering page on noise shaping](../../engineering/noise-shaping.md)]; it is sufficient, not necessary, and holds for any stable NTF, FIR or IIR (derived here in this
form).

**How far from necessary, on a published design.** Lipshitz and Vanderkooy's 8-bit, 176.4 kHz, order-12 shaper reaches 120.4 dB SNR to 20 kHz and its noise takes about 70 of
the 256 levels [LV04 pp. 212-213]. Their coefficients are not printed, so our solver designed an order-12 filter for the same in-band noise (`scripts/lv04_test_case.out`):

| | Published | Ours |
|---|---|---|
| SNR to 20 kHz, simulated | 120.4 dB | 120.2 to 120.5 dB |
| Noise power gain | 22.75 dB (idealised shape) | 21.4 dB (19.9 dB is the limit at any order) |
| Levels taken by the noise | about 70 (definition and run length not given) | 45 to 48 peak to peak in 65,536 samples |
| Guaranteed bound 1.5‖h‖₁, each side | not given | 108 LSB; largest error seen 25 LSB |

The tools reproduce the published result. The table also limits the rule above: at 16 bits and up the guaranteed headroom costs almost nothing, but at 8 bits it would leave 19 of
127 LSB for the signal, although a 90 LSB sine ran without a clip. A word that short has to be sized from the noise distribution, with a state reset as the safety net.

For a binomial shaper of order N, ‖h‖₁ is 2^N and the bound 1.5·2^N LSB; the peak error observed is about half of it (the [engineering page on noise shaping](../../engineering/noise-shaping.md)).

## 2. What happens when the condition is violated (computed here)
Two designs fail in different ways. If the word is not clamped, a word one LSB past +FS wraps to −FS: a full-scale click. If the loop feeds back the integer before its
high bits are lost, it stays linear and the click is single; if it feeds back the wrapped word, an error of the full code range enters the loop and the wraps can repeat.
If the word is clamped (a DAC driver or a design of ours that saturates), the loop winds up. The simulation below is for the clamped word.

Simulated: a −1 dBFS 997 Hz sine at 705.6k, 24-bit word clamped at ±FS, with an over of the given
size and length forced at a peak; "recovered" = samples after the over until the error falls back below 50× its normal
rms.

| Shaper | +0.01 dB, 1 / 10 / 100 / 2000 samples | +0.1 dB | +0.5 dB |
|---|---|---|---|
| binomial N = 5 (FIR EF) | 5 / **diverged** / diverged / diverged | 8 / diverged / … | diverged at 1 sample |
| binomial N = 8 | 8 / diverged / … | diverged at 1 sample | diverged |

"Diverged": the FIR error-feedback state grows without bound (|v| > 10¹²). Mechanism: while the word is clamped, the
error fed back is the clip error, thousands of LSB, which the high-gain loop integrates or amplifies by
‖h‖₁ ≈ 2^N (binomial) into the next samples, which clip again (saturation limit cycle, [M96 §2.4]). The lower the loop
gain, the larger the over it survives. How a loop recovers depends on its structure: test your own.

## 3. Guards
Recommendation (class f): (1) make overload impossible by design: clamp the shaper input to the scale
and keep ⌈1.5‖h‖₁⌉ + spare LSB of headroom; (2) as a second line, reset the loop state on any clipped output word, and
count such events. Hawksford reported this for a multi-level loop in 1987: once the quantiser saturates, "irreversible instability results"; he proposed enough quantiser range and a detector that resets
the loop [Haw87 §2.1]. Risbo describes the same failure in high-order 1-bit loops: the loss of stability is irreversible, and lowering the input does not bring the loop back
[Risbo94 §6.5]. The [engineering page on noise shaping](../../engineering/noise-shaping.md) suggests clamping the error fed back to ±1.5 Δ. That bounds the error, not what a loop with poles has already accumulated, so it does not replace the reset.

## 4. Limit cycles and idle tones
Static input 0.3 LSB, 2^17 samples (simulated):

| Shaper | dither | rms error | distinct output codes | strongest line above local spectrum |
|---|---|---|---|---|
| binomial N = 8 | none | 32.5 | 215 | 11.9 dB (the statistical maximum of ~65k bins is ~10-13 dB): no tone |
| binomial N = 8 | TPDF | 56.5 | 412 | (edge artefact at fs/2) |

Undithered, the loop is a deterministic nonlinear map; for small constant inputs it can settle on periodic orbits (idle
tones), whose frequency depends on the input. The [engineering page on noise shaping](../../engineering/noise-shaping.md) found such tones for binomial N = 15 (peaks near 345 kHz, 57 dB
above the median). With TPDF in the loop Wannamaker's Theorem 5.3 rules them out (§5). HQPlayer offers no undithered
shaper (its "none" is plain rounding by the manual) [HQP-man]; a new design should not either.

Digital silence: with TPDF the shaper outputs its full shaped noise during silence; SoX and
iZotope instead switch dither off on true digital silence (`history` test in SoX; 0.7 s "auto-blanking" in MBIT+)
[SoX; iZ-Ozone9]. That is a product choice: blanking makes silence bit-exact zero but changes the noise floor
discontinuously and resets the loop state.

## 5. Noise modulation inside the loop
Theory: with iid TPDF and any feedback filter the total error is WSS, with mean, power and spectrum that do not depend on the input [W97 Cor. 5.3]. The
[engineering page on noise shaping](../../engineering/noise-shaping.md) checked it for N = 3 shapers with iid and high-pass TPDF: no noise modulation.

Noise modulation does arise where the dither theory's assumptions fail: undithered loops; RPDF or Gaussian dither
(`quantisation-and-dither-theory.md` §5: Gauss σ = Δ/3 gives 2.8 dB); and clipping. It is also the mechanism of
adaptive (signal-dependent) shapers by design (`psychoacoustic-shapers.md` §5).

## 6. Intersample peaks, clipping and the order of operations
- The shaper sees the *upsampled* signal, whose peaks can exceed the source's sample peaks (true-peak overs of +0.5 to
  +3 dB on mastered 44.1k material are common: the [engineering page on headroom](../../engineering/headroom-and-true-peak.md); `../11-level-headroom-eq-convolution/`).
- A clamp to ±1.0 before the shaper turns an intersample over into a hard clip of the *signal* (distortion,
  not loop failure).
- The correct order (the [engineering page on limiting and chain order](../../engineering/limiting-and-chain-order.md)): volume/headroom and any limiter in double, then clamp to the shaper's scale, then
  dither + shaper, nothing after it. The shaper's headroom (some 10 to 30 LSB at 24 bit, a few thousandths of a dB) is negligible against the
  level headroom needed for intersample overs.

## 7. One-bit and few-level loops
Everything above assumes a multi-level quantiser that need not overload. For 1-bit and few-level ΔΣ (DSD, the
modulators of HQPlayer's ASDM/DSD families) the quantiser is always "overloaded" in this sense, stability is empirical
(Lee's rule, H∞ ≈ 1.5), and dither can only be partial [LV01]: see `../07-delta-sigma-dsd/`.
