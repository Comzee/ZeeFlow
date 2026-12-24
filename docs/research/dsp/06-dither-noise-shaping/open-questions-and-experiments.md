# Open questions and the experiments that would settle them

**Summary.** The theory of dither and noise shaping is settled; what is open is about *our* DAC. Eight questions remain, each with the cheapest experiment that answers it. Five are measurements on the
real chain (DAC noise floor and ladder linearity; whether a low-H∞ shaper measures differently from LNS15; the
ultrasonic tolerance of the output stage; the ladder's bit weights), three are design work (an optimal shaper for our DAC; a
known-level shaper; a better-seeded generator).  All
measurements go through the real flow (player → host → target).

Contents
1. The questions, ranked by what they decide
2. Experiments on the real chain (E1-E5)
3. Design work (D1-D3)
4. What is *not* open

---

## 1. Ranked
| # | Question | What it decides | Cheapest answer |
|---|---|---|---|
| E1 | What is the DAC's in-band analogue noise floor and its linear word length? | Whether any shaper is needed at all (24-bit TPDF vs 20-bit + shaper) | E1 below |
| E2 | Does "20 bits + LNS15" beat "24 bits + TPDF" on our R-2R at −90/−120 dBFS, and by how much? | The default output profile | E2 |
| E3 | Does a low-H∞ shaper measure differently from LNS15? | Whether to design our own shaper | E3 |
| E4 | How much ultrasonic noise can the DAC's output stage and the amplifier take before in-band IMD rises? | The H∞ / total-power budget | E4 |
| E5 | Does our R-2R ladder have a static error, what is its structure (coding, segments, superposition), and is it stable to 1 ppm? | Whether a known-level shaper is worth building | E5 |
| D1 | What is the optimal NTF for the measured DAC + post-filter? | A shaper better than LNS15 for our DAC | D1 |
| D3 | How much of a known-level shaper's gain survives at 1 kHz and 705.6k on our DAC? (Published hardware: 12 dB at 99 Hz, 3 dB at 999 Hz.) | Whether it beats the plain shaper | D3 |
| D2 | A generator with independent channel streams | Removing the start-up correlation | D2 |

## 2. Experiments on the real chain
All measurements: a ≥ 24-bit, ≥ 384 kHz ADC on the DAC's output; signals played through the normal player →
host → target path; the dither in our host switched between profiles; the analogue amplifier off
(the DAC's line output into the ADC).

**E1. Floor and word length.** (a) Digital silence and a −120 dBFS 997 Hz tone at 24 bits flat TPDF: in-band noise
spectrum and A-weighted level. (b) The same tone at W = 24, 22, 20, 18, 16 bits, each with flat TPDF and with LNS15:
N+D and H2-H9 in band. Expected (model, `word-length-and-the-dac.md` §3): N+D falls as W drops until W reaches the
ladder's linear range, then rises with flat TPDF and stays flat with LNS15; that knee is W. Pass/fail: the knee is
visible at ≥ 3 dB.

**E2. 20 + LNS15 vs 24 + TPDF.** Tones at −60, −90, −120 dBFS (997 Hz and 7 kHz), and a −20 dBFS 19+20 kHz twin
tone, each in both profiles; 10 repeats each, report mean ± sd of N+D and harmonics. The model predicts 19 dB less N+D at
−120 dBFS on a ladder with poor bottom bits (with a binomial shaper of order 8) and little at −60; the developer's plots show harmonics at least 16 to 18 dB lower at −120, with the noise floor unchanged [Miska-AS20]. Add 20-bit flat TPDF as a third profile: his test cannot tell the shaper's part from the word length's.

**E3. Shaper comparison.** LNS15 (about −48 dB in band by [published plots](../../../dsp/dither-notes.md#slope-5-and-the-published-fifteenth-order-curve)) vs a 7th-order elliptic NTF designed for −48 dB at 705.6k
(`optimal-high-rate-shapers.md`: about 3 dB power gain and 4.6 dB H∞), both at W = 20. Measure in-band N+D,
twin-tone IMD, and the 20-200 kHz spectrum. If in-band results are equal within 1 dB, the one with less ultrasonic
power suits this DAC better.

**E4. Ultrasonic tolerance.** Add a band-limited noise of known level at 100-200 kHz to a −20 dBFS 1 kHz tone (as a
stand-in for shaped noise, generated in the engine's pipeline so it travels the real flow) in 6 dB steps; measure
in-band IMD and noise. Gives the level above which shaped noise costs in-band performance.

**E5. Ladder weights.** For each bit k of each channel: play (real flow) a stream in which the word alternates, as a
square wave at f_t (e.g. 997 Hz), between two codes that differ only in bit k (c with bit k clear, and c + 2^k;
several values of c around mid-scale, to separate the bit from the rest); lock-in on f_t at the ADC
and average for minutes. The fundamental's amplitude is the actual step size; its ratio to 2^k gives δ_k. **The "several values of c" is
the essential part**: on the published levels of a real 16-bit ladder, one weight per bit was not enough
(`known-level-shaper.md` §5), so test superposition before fitting weights, and run the same steps at 100 Hz and 1 kHz to see how much of the step is
static. Repeat after an hour and warm-up to see drift. Needed precision: ~1 % of δ_k (for δ ≈ 1 LSB at 20 bits ≈ −150 dBFS per
step amplitude: long averaging is required). Then D3.

## 3. Design work
**D1. A DAC-aware optimal shaper.** Inputs: E1's in-band floor, E4's ultrasonic limit, the DAC's analogue post-filter
(measured from E1's spectrum or from the DAC's schematic). Method: minimise in-band (or analogue-output) noise subject to
H∞ and ‖h‖₁ caps: an SDP in the Callegari-Bizzarri / Nagahara-Yamamoto form [CB13; NY12], or the cheaper path used
here (elliptic/Chebyshev-II prototypes made monic, swept; LS FIR with an analogue weighting, `lpc_optimal_shapers.out`
(c)). Validate by injecting an impulse into the linearised loop and by E3.

**D2. Channel-independent generator.** xoshiro256++ with one `jump()` per channel, or PCG64 streams; a fixed-seed mode
for bit-exact regression captures.

**D3. A known-level shaper.** Only if E1 and E5 show a static, stable ladder error. Add a per-channel model of the ladder's levels
(segments plus weights, whatever E5 finds); the loop feeds back `x − L_model(code)`; raise headroom by ‖h‖₁ × max|L_model − code|. Validate in
a model, then on the real chain with E2's tones at 100 Hz *and* 1 kHz. Not new: demonstrated on a 16-bit ladder DAC in 2017
[EF17-RSI]. What would be new is 20-24 bits, levels learned through the DAC's own output, and a gain that survives at 1 kHz
(`known-level-shaper.md` §7).

## 4. What is not open (settled, `README.md` "Settled")
- Exact moment theory of dither; TPDF as the minimum-power dither that makes the first two error moments
  input-independent [LWV92; W97].
- iid TPDF inside any error-feedback shaper is sufficient for a stationary total error whose mean, power and spectrum do not depend on the input [W97 Cor. 5.3].
- The Gerzon-Craven theorem, its weighted form, and that the LS (linear-prediction) shaper attains it in the limit.
- That a high-order loop which does overload needs its state reset [Haw87 §2.1; Risbo94 §6.5].
