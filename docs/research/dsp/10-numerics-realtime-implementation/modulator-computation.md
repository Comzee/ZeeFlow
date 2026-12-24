# The computational side of high-rate modulators and shapers: cost at DSD256-1024, why the loop is serial, what parallelism exists

**Summary.** A 7th-order 1-bit modulator loop costs 6.3 ns per output sample on one core here when run as one stream
(latency-bound: the quantiser decision of sample k depends on every state update of sample k − 1) and 2.0 ns per
sample per stream when 8 independent streams are interleaved. DSD1024 stereo (90 M samples/s) needs 0.57 of a core as two scalar
streams and 0.38 with the two channels interleaved. Cutting a DSD256 stream into segments started from zero state raises the
in-band noise by 122-142 dB whatever the warm-up, but that is a defect of the zero start, not a law: with each segment
started in the residue class the input dictates, the loss shrinks to between 0 and 19 dB, depending on the overlap spent (`parallel-modulators.md`). Parallelism also exists across
channels, across the candidate paths of a look-ahead modulator, and in hardware by enumeration or time-interleaving. HQPlayer's
published load figures (EC modulators about 3x a plain one; DSD512 load twice DSD256) fit a serial loop with constant work per output sample (our inference, §6).

## Contents
1. What dsp-07 and the engineering notes already have
2. Measured cost (computed here)
3. Why a modulator loop resists SIMD and threads
4. The splice experiment: segments from zero state fail (computed here)
5. What parallelism does exist
6. HQPlayer's published load figures and what they imply
7. Ideas
8. Limits

---

## 1. What dsp-07 and the engineering notes already have

dsp-07 [dsp07 `look-ahead-and-trellis-modulators.md` §5] measured a plain 5th/7th-order loop at 11 ns per sample
(scalar C, its general code) and a naive pruned-tree look-ahead at 0.19-6.3 µs per sample (M = 4-64 paths): tens of
cores at DSD256 and above; it recommends a low-H∞ NTF instead of look-ahead at DSD256+. Its `sdmcore.c` shows that
error-feedback, CIFB, CIFF and CRFB loops with the same NTF and STF = 1 give the same bitstream (to rounding). dsp-06
covers PCM noise shapers and their stability. This document is about computation: cost, parallelism, precision.

## 2. Measured cost (computed here)

`scripts/bench_kernels.c` Part B (`bench_kernels.out`): 7th-order 1-bit loop, NTF = monic Butterworth highpass
(H∞ = 1.5) in error-feedback form, 4 second-order sections, stable (max |v| 1.1 on a 0.25-amplitude input; ones
density 0.50), compiled -O3 x86-64-v3, one thread. Streams are independent channels processed in lock-step.

| configuration | ns / sample / stream | streams per core at DSD256 (11.29 MHz) | DSD512 (22.58 MHz) | DSD1024 (45.16 MHz) |
|---|---|---|---|---|
| binary64, 1 stream | 6.32 | 14.0 | 7.0 | 3.5 |
| binary64, 2 streams interleaved | 4.19 | 21.1 | 10.6 | 5.3 |
| binary64, 4 streams | 3.38 | 26.2 | 13.1 | 6.6 |
| binary64, 8 streams | 2.00 | 44.2 | 22.1 | 11.1 |
| binary32, 8 streams | 2.13 | 41.6 | 20.8 | 10.4 |
| binary32, 16 streams | 1.42 | 62.3 | 31.1 | 15.6 |

(A first run with a 0.5-amplitude input drove this loop unstable, states overflowing, and gave timings within 10 %
of these: the cost does not depend on the data. Only the stable run is reported.) dsp-07's 11 ns for the same order is a more general code (any SOS count, dither, statistics)
[dsp07]. Readings (e): a single stream is latency-bound; more independent streams fill the pipeline up to ≈ 3x; binary32
gains nothing at equal width because the loop is latency-bound, not bandwidth- or width-bound (and in this error-feedback form it costs
74 dB; other structures tolerate it, `precision-budget.md` §4). DSD1024 stereo costs 2 × 45.16 M × 6.3 ns = 0.57 core-seconds per
second as two scalar streams, 0.38 as one 2-stream interleaved loop.

## 3. Why a modulator loop resists SIMD and threads

(a/e.) Per output sample the loop must: form the quantiser input `v[k] = u[k] + (prediction from states at k−1)`, decide
`y[k] = Q(v[k])`, form the error `e[k] = y[k] − v[k]`, and update all states with `e[k]`. The decision of sample k + 1
needs the states updated with `e[k]`, which needs `y[k]`. So the **critical path per sample** is: the prediction sum
(an adder tree, 2-3 adds of 4 cycles), the compare and select (1-2 cycles), the subtraction (4), and the state update on
the path to the next prediction (one FMA of 4 cycles per section; in a cascade of sections the section outputs chain,
adding ≈ 4 cycles per section). For the 4-section form here that is roughly 30-35 cycles, ≈ 6-7 ns at 5 GHz, which is
what was measured (6.3 ns). SIMD lanes and threads cannot shorten a dependency chain; they can only run *other*
chains alongside it, i.e. other channels (§2's interleaving) or other candidate paths (look-ahead).

Linear recursions escape this by algebra: a linear IIR can be put in parallel form, blocked state-space form or a
parallel prefix scan, and then evaluated many samples at a time (GPU example: Belloch et al. 2014, 1,256 IIR filters
of order 256 in real time [belloch2014]). The quantiser makes the modulator non-linear, and none of these apply.

## 4. The splice experiment: segments from zero state fail (computed here)

The obvious way to use several cores for one channel is to cut the input into segments, run a modulator on each
segment in parallel, each started W samples early from zero state ("warm-up") so that its state has settled by the
segment start, and concatenate the bitstreams. `scripts/modsplit.py` (`modsplit.out`), DSD256, 0.25-amplitude 1 kHz
sine, 2^23 samples (0.74 s); in-band (20 Hz-20 kHz) noise of y − u re a full-scale sine:

| segments | warm-up 0 | 256 | 4,096 | 65,536 samples |
|---|---|---|---|---|
| continuous (reference) | −210.2 dB | | | |
| 2^20 samples (92.9 ms) | −78.8 | −81.9 | −78.9 | −85.5 |
| 2^18 (23.2 ms) | −80.9 | −72.6 | −75.7 | −72.9 |
| 2^16 (5.8 ms) | −72.4 | −70.3 | −70.7 | −68.2 |

(Undithered; with ±0.15 RPDF dither in the loop the spliced results are −68 to −88 dB, the same picture within 9 dB.) Every splice adds an error of
about −70 to −88 dB in band, **122-142 dB worse** than the continuous stream, and warm-up does not help at all. The
reason (e, corrected in the examination): at a splice the output error gains the loop filter's free response to the difference between the two
runs' states, a pulse some tens of samples long, i.e. a click with a flat in-band spectrum. In a chain of integrators driven by the same input
and by ±1 decisions, that difference can only change in steps of 2, so its fractional part is frozen, and neither warm-up nor a
longer search for a joining point removes it. An earlier version concluded that "time-splitting is ruled out for a single channel, whatever the
overlap". That is wrong: the frozen part is computable from the input alone, and starting there makes the splice work.
`parallel-modulators.md` has the theory, the literature and the measurements.

## 5. What parallelism does exist

- **Across channels** (2 for stereo, more for multichannel): independent loops, measured above; SIMD lanes or threads.
- **Across time, with the right starting states** (`parallel-modulators.md` §4): 7th order at DSD256, within 5 dB of the
  unbroken loop for 7 % extra work with joins 93 ms apart; exact for orders 2 and 3. Only for loops with all NTF zeros at DC.
- **Across look-ahead paths**: the M candidate paths of a pruned-tree or trellis modulator update independently each
  sample; only the selection (keep the M best of 2M) couples them. dsp-07 estimated 5-20x available over its naive
  code by SIMD across paths and linear-time selection [dsp07 §5]. The selection is still serial per sample.
- **Speculative enumeration of decisions** (hardware): FPGA fronthaul designs break the loop's critical path by
  computing the next p outputs for every possible combination of the few relevant past quantiser outcomes in
  parallel and selecting afterwards ("bit-reduction"; "bit-by-bit quantization" with 2nd-order FIR NTFs, multi-bit to
  few-bit) [xu2023, §2]; time-interleaved DSMs derived by multirate theory process several samples per clock
  [xu2023 §1, citing them; podsiadlik2014]. These are exact (no splice error) because they enumerate rather than guess, but the
  number of cases grows exponentially with the order and the memory of the loop; for a 7th-order IIR loop with
  continuous states it is impractical (e).
- **Shortening the chain (block state-space form), tried here.** The loop's linear part can be blocked exactly: with
  the NTF's impulse response h_m and r_j = c·A^j, the quantiser inputs of a block of P samples are
  `v[k+j] = u[k+j] + r_j·s[k] + Σ_{i<j} h_{j−i} e[k+i]` and the state advances once per block,
  `s[k+P] = A^P s[k] + Σ_i A^{P−1−i} b e[k+i]`. The serial chain per sample becomes one multiply-add, the sign and one
  subtraction; everything else is independent multiply-adds (e, standard look-ahead/state-space algebra). `scripts/
  modblock.c`/`modblock.py` (`modblock.out`), DSD256, one stream:

  | form | ns / sample | in-band noise | bits equal to the plain loop |
  |---|---|---|---|
  | plain loop | 7.38 | −210.2 dB | (reference) |
  | block form, P = 4 / 8 / 16 / 32, array code | 10.6 / 10.2 / 10.9 / 11.4 | −210.2 to −210.6 dB | 56.9 % (first difference at sample ~1,650-1,865) |
  | block form, P = 8, unrolled, pending inputs in registers | 7.59 | −210.6 dB | 56.9 % |

  The algebra is right (same in-band noise; identical bits until rounding differences flip one decision after
  ≈ 1,800 samples, after which the two chaotic streams are uncorrelated bit by bit, as PAPER Part D predicts for any
  1-ulp change [paper-D]). But it is **not faster** as written: the block work (≈ 28 multiply-adds per sample for
  n = 8 states, P = 8) costs as much as the shorter chain saves. It could win only if that work is vectorised (4 lanes:
  ≈ 7 vector FMAs per sample) while the chain stays in scalar registers; not achieved here. (The plain loop measured
  7.4 ns in this run against 6.3 ns in `bench_kernels`: run-to-run variation of the VM.)

## 6. HQPlayer's published load figures and what they imply

Statements (c), from dsp-09 and the Roon forum: "ASDM7EC is about 3x heavier than ASDM7" and EC "increases the
modulator's CPU load by roughly 3x" [dsp09 §4]; "if you look at load of DSD256 and double that, you get the level
DSD512 would take" [laako-roon-2022-04-14]; "-ul" EC modulators exist "for low power hardware, such as Raspberry Pi
5" [dsp09]; modulators stay on the CPU [dsp09 §10]. User reports (d): an i5-11600 "on the edge for DSD512 with EC
modulators" (Roon forum, 2022, search snippet [roon-198970-p3]).
Our inference (f), from the statements above: load linear in the output rate means the work per output sample is constant.
The maker has not published what EC does with the extra load. With our measured 6.3 ns scalar, a plain 7th-order loop at DSD512 stereo is 0.28 core;
3x that is ≈ 0.85 core, plus the upsampling filters (64x-256x PCM, two-stage) on the remaining cores: compatible with a
6-core desktop CPU being "on the edge" when the filters are heavy.

## 7. Ideas

(f, each with its test.)
1. **Vectorised block state-space loop** (§5): keep the per-sample chain scalar and run the block's r_j·s, h-updates
   and state advance in AVX2; target < 4 ns per sample single-stream (from 6-7). Test: `modblock.c` with intrinsics;
   compare in-band noise and speed. Half a day.
2. **Two-channel SIMD interleave** as the default for stereo: one loop body, both channels in lanes; measured 1.5x
   throughput (4.19 vs 6.32 ns per stream-sample).
3. **Parallel-form loop filter** (partial fractions of the loop filter instead of cascaded sections): shorter section
   chain, same NTF; cheaper than the block form; test as in 1.
4. **Segment-parallel modulation with residue starts**, only if one channel ever fails to fit one core (`parallel-modulators.md` §6).

## 8. Limits

- One loop form and order; EC and look-ahead variants not implemented; the VM's clock speed unknown (latency-bound
  timings scale with it).
- §4 is the plain cut only; better joins are in `parallel-modulators.md`, with their own limits.
