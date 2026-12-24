# Open questions and ideas worth testing (multirate structures and SRC code)

**Summary.** What this topic could not settle, and the tests that would settle it, ranked by what they would change
for an upsampling player that converts 44.1k-family and 48k-family PCM to 8–16× (and possibly 256× for a modulator).
The ideas are cheap to try offline with the scripts in `scripts/`; none needs a device. The three most promising:
(1) a wrap-around and block-error check on our own FFT convolver, like the one that found libDSP's −97 dB limit;
(2) build our long filter as spectral-replication overlap-save, which halves its operations against zero-stuffed OLS
(36 % less time measured by topic 10), in 4 partitions;
(3) a "-2s" plan (long FFT filter to 8× or 16×, then a short exact-phase polyphase stage), shown here to equal the
single stage within 10⁻⁹ dB in band and −196 dB at every image with a 33-tap second stage, which cuts the cost at
256× by ≈ 4× and the memory by 16–32×.

## Contents
1. Ideas to test (ranked)
2. Open questions for other topics
3. Open questions about the code read here
4. What was not done

---

## 1. Ideas to test (ranked)

1. **Block-error test of any FFT convolver we use** (class (e) method, from `libdsp_sim.py`). Compare its output on
   white noise and on a full-scale 20 kHz sine with an exact double-precision linear convolution by the same taps;
   report the error in dB. Expect ≤ −200 dB for a correct overlap-save in double; anything near −100 to −140 dB means
   wrap-around (window longer than the protected span), a block-edge bug, or float spectra. libDSP's default path
   fails this at −97 dB (`code-system-and-voice-resamplers.md` §9). Cost: an hour.
2. **Spectral-replication OLS** (libsoxr's DFT stage): do the forward FFT at the input rate (size M/L) and replicate,
   instead of zero-stuffing to the output rate. 0.083 against 0.154 GFLOP/s per channel at 16× for 1M taps
   (`fast-convolution-and-staging.md` §2). Must be bit-compatible with zero-stuffed OLS within rounding: check with
   idea 1.
3. **"-2s" equivalence: done here at reduced length** (`scripts/twostage_check.py`, `twostage_check.out`). A
   262,145-tap Kaiser (200 dB, cutoff 21 kHz) single stage at 705.6k against the same design at 352.8k (131,073 taps)
   followed by a ×2 Kaiser lowpass with its transition from 20 to 332.8 kHz: with a **33-tap** second stage (200 dB)
   the two differ by 1.4·10⁻⁹ dB in 0–20 kHz, by −197.5 dB (absolute) in 20–22.05 kHz, and the worst image is
   −195.8 dB; with 35 taps (220 dB) −228 dB and −213 dB. So a two-stage plan equals the single stage to below any
   DAC's floor with a trivially short second stage; still to do: the same at 1M taps and at 256× (memory-bound, not
   numerically different).
4. **A non-uniform convolver for time-to-first-sound.** The optimal plans are computed (`fast-convolution-and-staging.md` §3):
   for a 5.8 ms block, 15 × 4,096 + 31 × 32,768 at 0.46 GF/s against 1.54 for equal blocks and 0.21 for a 93 ms block.
   What is missing is a timing on a real machine (topic 10 has the FFT benchmark to extend). Worth it only for
   minimum-phase filters or live input: a linear-phase filter's own N/2 delay is far longer.
5. **Cross-family conversion with an exact rational FFT** (44.1k ↔ 48k): one 147/160 stage at the LCM rate via
   spectral resizing (rubato's synchronous resampler does this; measured here at −176 dB images) against libsoxr's 2 → 147/80 → 4 plan; compare
   images and cost. Matters if the chain must convert 48k content to 44.1k-family rates (or the reverse).
6. **Recursive (allpass) half-bands as a last stage: computed here** (`twostage_check.out`). Used as the ×2 from
   352.8k to 705.6k, an elliptic two-path half-band needs 3 coefficients for 150 dB and 4 for 200 dB, and its group
   delay varies by only 35–44 ns across 0–20 kHz (against ≈ 270 µs when used as the first ×2 at 88.2k,
   `multirate-theory.md` §6). At high rates the IIR half-band's phase objection disappears; test it against the
   33-tap FIR of idea 3 for cost (4 against ≈ 17 multiplies per output pair) and for numerical noise in double.
7. **A steep open reference for listening or null tests**: SSRC "insane" (−3 dB at 22.01 kHz, 239 dB, 268 ms) is the open
   filter nearest to the million-tap class; with libsoxr VHQ (−3 dB at 20.95 kHz, 5.6 ms) and libsoxr steep (21.83 kHz,
   26 ms) it makes a three-step ladder of transition width at equal, inaudible, stopband error. That isolates the one
   property in which a million-tap filter differs.
8. **A CIC or B-spline as the last step from 705.6 kHz to a modulator's rate**: order 5 gives 153 dB with 0.06 dB of droop and
   no multiplies (`multirate-theory.md` §8); compare with the 30–200-tap second stage in time per sample. Matters only if
   the second stage ever dominates the cost.

## 2. Open questions for other topics

- **HQPlayer's "-2s" second stage.** The maker publishes the plan (a first stage of at least 8× or 16×, then a special
  second stage), not the second stage's length or window. The size computed here (`fast-convolution-and-staging.md` §4–§6) shows what is enough.
- **Topic 02 (design)**: libDSP's design was a frequency-sampled brick wall times a smoothing window over the whole
  FFT, i.e. a windowed *periodic* sinc. With a protected span this equals a windowed sinc; is there any difference in
  the transition region between this and a directly windowed sinc of the same window, at 1M taps?
- **Topics 04/05**: is the group-delay rise of an IIR half-band (≈ 270 µs at 20 kHz for 44.1→88.2k) audible? Is the
  ±0.7 s ringing of a million-tap filter (at −140 dB and below) any different perceptually from a 5 ms libsoxr VHQ?
- **FFT throughput at 2^21–2^25 points: answered by topic 10** (`benchmarks-measured-here.md` §2): 45 GFLOP/s in cache, 5–8
  past 2^21; 4 partitions beat one block. Still open there: a non-uniform convolver, timed.

## 3. Open questions about the code read here

- **r8brain's third half-band: settled.** It is a table choice in the planner (`IsThirdFirst || i > 1`), proved by a patched
  build that meets the specification, and deliberate according to the 7.4 change log. Not reported upstream. The same pattern in the *downsampling* planner (`CDSPResampler.h:361`) has the same
  shortfall at 16:1 and 32:1 (`code-libraries.md` §3).
- **PulseAudio `soxr-vhq`** is the vr32 engine because of `SOXR_VR`: was this deliberate (to allow rate changes)
  or an oversight that could use the constant-rate engine when no drift adjustment is active? No design note found. libsoxr's author does not regard that engine as the quality path
  (`code-soxr-and-sox-rate.md` §9).
- **CoreAudio's "Mastering"/"bats" and "MinimumPhase" modes** have no public design description; infinitewave's
  plots are the only evidence (blocked here).
- **libDSP's Chebyshev path**: why the library's block error on noise (−68 and −87 dB) is so much larger than a
  re-implementation predicts (−119 dB). A gain error was ruled out. Of historical interest only.

## 4. What was not done

- The infinitewave plot images could not be fetched (geo-blocked to Canada, no Wayback capture); the reading guide is from the Help and FAQ text.
- Papers still known only through an abstract or a secondary source: Renfors–Saramäki,
  Farrow, Erup–Gardner–Harris, Gazsi, Kwentus–Jiang–Willson, Coffey: see
  [still to read](../still-to-read.md).
- resampy is still rebuilt from its formulas, not run. Android's filter was generated by its own code but its mixing loop was
  not run. SIMD code paths of PipeWire and WebRTC were not run (the plain C paths were).
- Ratios measured: ×16, ×2, 96k→44.1k and 44,100→47,999. The downsampling direction at 24-bit grade is topic 12's.
