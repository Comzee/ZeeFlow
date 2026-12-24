# Order of operations around the resampler: polarity, DC, matrix, EQ, convolution, gain, limiter, dither

**Summary.** In a double-precision chain every linear stage commutes up to rounding, so the order is decided by four
things only: which rate each stage is cheapest and most exact at (convolution and crossfeed at the source rate; IIR EQ,
de-emphasis and delay at the output rate), the nonlinear stages (limiter, clip, quantiser) which must come last and see
the final level, ramps (band-limited when applied before the upsampler), and the true-peak scan, which must run
through the same stages to give exact per-track headroom. Dither belongs once, at the end; re-dithering between
stages is needed only where a stage hands a shorter fixed-point word to another device. Extends the engineering notes Part C §9.9
(volume, limiter, dither order), which this doc does not repeat.

## Contents
1. The chain, stage by stage, with the reason for each position
2. DC offsets and DC blocking (measured in the library)
3. Polarity, balance, mono and other matrix stages; is absolute polarity audible
4. Dither once at the end, or after each stage
5. What the reference engines do
6. Open questions

---

## 1. The recommended chain (f, from the docs named in each row)

| # | stage | rate | why here |
|---|---|---|---|
| 1 | decode to double; read RG/TP/de-emphasis flags | source | — |
| 2 | DC blocker (optional, off by default) | source | §2: rarely needed; cheap and exact in double |
| 3 | polarity, channel map, balance, mono/width (matrix) | source | exact; fewer samples; `crossfeed-matrix-bass-management.md` §3 |
| 4 | crossfeed (bs2b-class) | source | libbs2b's coefficients are capped at 384k (`crossfeed-matrix-bass-management.md` §2) |
| 5 | convolution (room, headphone FIR) | source | IR designed for that rate; ~20× cheaper than at 705.6k (`convolution-and-correction.md` §6) |
| 6 | gain = volume × loudness gain × true-peak guard, ramped | source | ramp band-limited by the upsampler (PAPER §9.3, §9.9); one multiplier |
| 7 | upsampler | → output | dsp-02/03 |
| 8 | IIR EQ (parametric, shelves, loudness), de-emphasis, RIAA, sub-sample delays | output | no cramping, exact first-order designs; in double (`iir-eq-design-and-numerics.md` §2-4, §6) |
| 9 | look-ahead limiter, channel-linked, threshold −0.01 dBFS; only for material that is often over | output | sees the reconstructed signal; for rare small overs stage 10 alone makes the smaller error (`limiting-and-clipping.md` §3a, §4) |
| 10 | safety clip, counted | output | PAPER §9.8 |
| 11 | TPDF dither + noise shaper → 24-bit (or 20) | output | last arithmetic stage; shaper headroom ⌈1.5‖h‖₁⌉ LSB (dsp-06) |

Two alternatives are reasonable: EQ at the source rate in a Nyquist-matched design (if the output stage must be minimal),
and a gain at the output rate (if the ramp must follow a limiter). Neither changes the rules below.

Rules (a):
- **Linear stages commute in double:** swapping 3-8 changes results by rounding only (~10⁻¹⁶), so the order is chosen
  for cost and for the rate each design assumes, not for correctness.
- **Nonlinear stages last, in this order:** limiter → clip → quantiser (PAPER §9.9; dsp-06 on shaper overload).
- **The true-peak scan uses stages 3-8 as configured** (a fixed allowance works for a minimum-phase upsampling
  filter, ~2.5 dB, but not for bass-range phase changes such as a crossover, up to +6.3 dB: `intersample-peaks-theory.md` §6.3); any change to EQ, convolution or the filter invalidates the stored TP.

## 2. DC offsets and DC blocking (e, a)

Measured over the library (`intersample-peaks-measured.md` §7): DC offset is negligible in nearly all tracks (median
−84.7 dBFS, 99th percentile −42; the worst −33.4 dBFS, i.e. 2.1 % of full scale, costing 0.19 dB of headroom). Vinyl rips here have
less DC than CD-format files (a guess at the reason: the ripping ADC's own DC servo or high-pass) (f). A DC blocker is therefore not needed for headroom; it matters only
for a DC-coupled amplifier chain with a source that has gross DC (a faulty rip, a synthesiser track). If offered: a
first-order high-pass at 1-3 Hz in double at the source rate; at 705.6k a 2 Hz pole has 1 − p = 1.8·10⁻⁵, the same
low-f₀/fs regime as `iir-eq-design-and-numerics.md` §3 (fine in double; float32 leaves −107 dBFS below 20 Hz even in the best structure, −188 in float64). Its phase shift at 20 Hz
is ~5.7° for a 2 Hz corner. It is not free on limited masters: a 5 Hz first-order high-pass raised peaks by +0.05 dB in the
median and up to +0.5 dB over 105 tracks (theory doc §6.3), one more reason to leave it off by default.

## 3. Polarity, balance, mono (a)

All are real matrices (`crossfeed-matrix-bass-management.md` §3): exact in double, worst-case gain Σ|m| (mono 1, balance
by attenuation ≤ 1, M/S widening > 1). Polarity inversion is a sign change: bit-exact even in integer, and it commutes
with everything including the limiter (the limiter is symmetric). It costs no headroom.

**Is absolute polarity (both channels inverted together) audible? (b)** Slightly, on some material, in every blind test read:
- Lipshitz, Pocock and Vanderkooy (JAES 1982): two summed tones, 200 and 400 Hz, were told apart by all eleven listeners
  every time over loudspeakers; tones and music together scored 84 of 137 (61 %, one-sided p = 0.005, computed here). On music and speech
  "the effect is much more subtle" [lipshitz-1982]. The mechanism is not in doubt: the inner ear acts "largely like a
  half-wave rectifier" below about 1 kHz, so an asymmetrical waveform excites it differently when inverted.
- Greiner and Melton (JAES 1994): 39 listeners, ten musical examples, 227 of 390 correct (58 %, 95 % interval 53-63 %).
  Every example scored above half; only piano (69 %) and classical guitar (67 %) stood clear of chance on their own. Their
  verdict: "not distinctly audible in most cases", but clear on spiky asymmetrical tones such as a loud trombone, on a
  loudspeaker with very low distortion [greiner-1994].
- Digby (MSc thesis, Derby, 2021): 96 self-selected listeners on their own headphones over the web, 384 duo-trio trials per
  item; two of three items were told apart (99 % interval 0.50-0.63 and 99.9 % interval 0.50-0.67), the third only at the
  90 % level [digby-2021]. Playback was uncontrolled.

What follows (f): the effect is real and small, and nobody can say from a recording which polarity is the original. So a
global polarity switch is worth its one line of code, off by default, stored per album if at all. Every other stage must
**preserve** polarity: an accidental inversion in one of our filters or in one of two compared paths would be a confound in
a listening test. Inverting only one channel is a different and gross error.

## 4. Dither once, or after each stage (a, c)

- **Within one engine in floating point there is one quantisation**, at the output; intermediate results are not
  rounded to a word length, so there is nothing to dither until the end (CamillaDSP dithers at the output stage only
  [camilladsp-readme]; BruteFIR offers "re-dithering of outputs" [brutefir]).
- **A dither is needed wherever a word is shortened**: player → 24-bit transport → a device that processes and re-quantises
  (a DSP crossover, a DAC's volume with a shorter output word). Each such step adds its own floor; at 24 bits each adds
  ~−157 dBFS in band (TPDF at 705.6k, `volume-loudness-normalisation.md` §1), negligible against DAC floors, so the
  rule is "dither every shortening, shape only the last one" (f). A DAC chip that processes in 32 bits (ESS) does not
  shorten a 24-bit input, so no extra dither is due there.
- **Noise shaping is applied only once, at the very end**: a stage after a shaper (a digital volume in the DAC) scales
  the shaped noise with the signal and leaves its spectral shape; a second shaper on top of the first raises the
  ultrasonic noise again (dsp-06).

## 5. What the reference engines do (c)

- **HQPlayer:** matrix and convolution pipelines (with "IIR to FIR"), then the upsampler, volume and soft-knee limiter
  near the output, dither/shaper or modulator last; multichannel delay at the target rate (dsp-09 §7-9). The exact
  position of its matrix relative to the upsampler is documented per feature only (convolution "Expand HF" implies the
  IR runs at the output rate in that mode).
- **CamillaDSP:** a user-ordered pipeline of mixers and filters at one rate (resampling is an input-stage option),
  volume with ramp, f64 throughout, dither as a filter placed last [camilladsp-readme].
- **Roon:** MUSE stages (headroom, sample-rate conversion, EQ, crossfeed, convolution) with 64-bit float throughout
  [roon-kb-convolution]; headroom management is a fixed attenuation the user sets ("Start by setting the Headroom
  adjustment to −3dB"), described as "at the top of the list" of MUSE, and a clip indicator that fires on "a single
  clipped sample" [roon-kb-headroom]; the processing order between stages is not documented.
- **SoX's guarded chain:** `gain -h rate … gain -rh dither` (PAPER §9.9).

## 6. Open questions

1. Whether Roon applies crossfeed and EQ before or after its sample-rate conversion (KB does not say; a capture with a
   hard-panned tone at 705.6k output would show whether the bs2b fallback of `crossfeed-matrix-bass-management.md` §2
   applies there).
2. The exact order inside HQPlayer's matrix vs its upsampler for IIR plugins.
