# Partitioned convolution in practice: latency, memory bandwidth and scheduling for a million-tap filter

**Summary.** Measured here for a 2^20-tap x16 filter at 705.6 kHz, one channel, one core, binary64: one big
overlap-save block costs 27-33 ns per output (≈ 50x real time) at 1.5-4.5 s of block latency; uniform partitions cut
the latency at a steep price once the partitions get small, because every block must stream the whole filter spectrum
(16 MB) and the delay line from memory: 5.8 ms latency costs 347 ns per output (4x real time, 5.8 GB/s of memory
traffic per channel) and 1.45 ms costs 1,362 ns (1.0x real time, 23 GB/s, the memory bandwidth of this VM).
Non-uniform partitions (Gardner; García; Wefers) are the way to low latency at million-tap sizes; Battenberg and
Avizienis found on real hardware that the limit is memory bandwidth, that preemptive threads per partition level beat
time-distributed single-thread schemes, and that partitions must be chosen from measured worst-case times. For an
upsampling player with the track in RAM the right design is large blocks for playback and a short-latency path only
where latency is visible (start, seek).

## Contents
1. What the engineering notes and dsp-03 already have
2. Overlap-add against overlap-save in practice
3. Uniform partitions: measured cost and memory traffic (computed here)
4. Non-uniform partitions and their scheduling
5. Lessons from real implementations
6. Which latency does an upsampling player need?
7. A partition plan for our block sizes
8. Limits

---

## 1. What the engineering notes and dsp-03 already have

PAPER Part A2 §4 [paper-A2] gives Wefers' cost formulas (OLS, UPOLS `4k log2 B + 8N/B + 4k + 6` per output), his
guideline (UPOLS for B < N < 20B), Gardner's zero-delay non-uniform partition, García's shortest-path optimal partition
and Wefers' "clearance" argument. dsp-03 [dsp03 `fast-convolution-and-staging.md` §2-3, §7] computes flop costs:
0.15 GFLOP/s per channel for one OLS block at 2^21, 0.08 with spectral replication; 16 partitions → 93 ms at 0.21 GFLOP/s,
256 → 5.8 ms at 1.5 GFLOP/s. This document measures those cases and adds memory traffic and scheduling.

## 2. Overlap-add against overlap-save in practice

Both need K ≥ B + N − 1 and cost the same transforms (e). Differences that matter in code:
- **OLS** takes the last K input samples (B new), discards the first N − 1 outputs: no output accumulation buffer,
  input buffer of K. Natural with an input ring buffer; the usual choice in partitioned engines (UPOLS is OLS-based
  [paper-A2]).
- **OLA** zero-pads B new samples to K, adds the tail of the previous block: an output accumulation buffer, and an
  extra addition per output. Roon's convolution engine states it uses overlap-add [roon-help-conv].
- Numerically equivalent to first order (`fft-and-convolution-error.md` §7). With spectral replication (forward FFT at
  the input rate, `dsp03`), the input side is the 44.1k stream and OLS is the simpler bookkeeping (f).

## 3. Uniform partitions: measured cost and memory traffic (computed here)

`scripts/bench_fft.c` Parts B and C (`bench_fft.out`); FFTW_MEASURE, binary64 unless stated, one thread, one channel,
2^20 taps at 705.6 kHz. "x RT" = how many times faster than real time.

**Every "latency" in this section is the time to fill one block, without the time to compute it.** Computing adds the fill time divided by "x RT", and
at most one more block time if the processor is fully loaded, i.e. twice the block in the worst case [gardner1995 §1]. From the plain / replicated
timings below: 372 ms becomes 378 / 376; 23.2 becomes 24.8 / 24.7; 5.8 becomes 7.2 / 7.0; 1.45 becomes 2.8 / 2.5. One block of K = 2^21, 2^22 or 2^23 adds
0.03, 0.08 or 0.20 s. The filter's own group delay is never included.

**One block (overlap-save), and spectral replication:**

| K | B outputs per block (latency) | OLS f64 1 thread | OLS f64 2 threads | OLS f32 | replication f64 |
|---|---|---|---|---|---|
| 2^21 | 1,048,577 (1.49 s) | 29.5 ns (48x) | 17.9 ns (79x) | 8.4 ns (170x) | 19.1 ns (74x) |
| 2^22 | 3,145,729 (4.46 s) | 27.0 ns (53x) | 15.4 ns (92x) | 14.4 ns (98x) | 17.2 ns (82x) |
| 2^23 | 7,340,033 (10.4 s) | 27.4 ns (52x) | 15.8 ns (90x) | 20.5 ns (69x) | 17.8 ns (80x) |

Spectral replication (forward FFT of K/16 points at 44.1k, replicate the spectrum 16x, one K-point inverse) saves
35-40 %, less than the 2x of the flop model because the inverse FFT, which it does not shorten, is the out-of-cache
one (e). Bigger blocks stop paying past 2^22 (the cost per output is flat while the transforms sit beyond the cache).

**Uniformly partitioned OLS (FFT size 2B, P = N/B partitions, frequency-domain delay line):**

| P | B | latency | ns / output | x RT | bytes streamed / output (H + FDL) | GB/s at real time |
|---|---|---|---|---|---|---|
| 1 | 1,048,576 | 1,486 ms | 33.1 | 42.8 | 32 | 0.02 |
| 4 | 262,144 | 372 ms | 21.6 | 65.5 | 128 | 0.09 |
| 16 | 65,536 | 92.9 ms | 34.5 | 41.1 | 512 | 0.36 |
| 64 | 16,384 | 23.2 ms | 94.4 | 15.0 | 2,048 | 1.45 |
| 256 | 4,096 | 5.80 ms | 346.9 | 4.1 | 8,194 | 5.78 |
| 1,024 | 1,024 | 1.45 ms | 1,362 | 1.0 | 32,800 | 23.1 |

**Re-measured in the examination, with replication in every row** (`scripts/bench_partition.c`, `.out`). The program above generated its test input
inside the timed loop and compared partitioned plain OLS with one *replicated* block. The new one times only the convolver and gives both forms.
The machine was shared with other jobs, so its plain column reads up to 35 % slower than the table above; compare within the table:

| P | latency | plain, ns / output | replicated, ns / output | replicated x RT |
|---|---|---|---|---|
| 1 | 1,486 ms | 40.4 | 22.2 | 64 |
| 4 | 372 ms | 28.8 | **15.8** | 90 |
| 16 | 92.9 ms | 34.7 | 22.7 | 63 |
| 64 | 23.2 ms | 103 | 88.1 | 16 |
| 256 | 5.8 ms | 413 | 288 | 4.9 |
| 1,024 | 1.45 ms | 1,567 | 987 | 1.4 |

**Channels at once** (one thread each, replicated, ns per output of the slowest channel):

| P | 1 channel | 2 | 4 |
|---|---|---|---|
| 1 | 22.1 | 31.4 | 47.1 |
| 4 | 17.4 | 18.8 | 29.5 |
| 256 | 272 | 329 | 477 |

The spectral multiply-accumulate alone streams 23 GB/s from memory with one thread, 33 with two and 41 with four: memory does not scale with cores.
P = 4 is the choice for stereo: its transforms stay in cache, so the second channel costs 8 %, against 42 % for one big block.

Readings (e):
- **P = 4 is the fastest configuration**, plain or replicated, faster than one block: its 2^19-point FFTs stay near the cache, and the
  frequency-domain multiply-accumulate is still a small share.
- From P = 64 on, the cost is the delay-line multiply-accumulate, which is a pure streaming operation: the measured
  bytes per output divided by the time per output is 23.6 GB/s at P = 256 and 24.1 GB/s at P = 1,024, i.e. the core is
  running at the memory bandwidth available to it. Wefers' flop formula (8N/B per output for the MACs) predicts 2,048
  flops per output at P = 256, about 0.3 µs at 8 GF/s: consistent, because the MAC loop's flops/byte ratio (8 flops per
  32 bytes) pins it to bandwidth.
- **Stereo doubles the traffic**: at 5.8 ms latency a stereo 2^20-tap filter needs ≈ 12 GB/s, against 33 GB/s measured
  for two threads; replication, which shrinks the delay line 16-fold, roughly halves it. Measured with replication, two channels at 5.8 ms run 4.3x faster than
  real time. At 1.45 ms one replicated channel has a margin of 1.4x, too little to rely on.
- Storing the filter spectrum in binary32 would halve the traffic but costs 150 dB of accuracy
  (`fft-and-convolution-error.md` §4): not an option.

## 4. Non-uniform partitions and their scheduling

(a, from the literature.) A non-uniform partition uses small blocks at the start of the impulse response (for latency)
and large blocks later (for efficiency). Gardner (1995) doubled the block size every two partitions [gardner1995 §2-3]; García (2002)
showed that reusing each FFT size for several partitions in a frequency-domain delay line is cheaper and found optimal
partitions by dynamic programming over operation counts; Battenberg and Avizienis's Fig. 3 contrasts Gardner's 6 FDLs
with García's 2 for a 16,128-tap response [battenberg2011 §2.2]. Wefers formalised the cost (non-uniform cost grows
as O(log² N/B)) and showed that minimum-cost partitions often have no scheduling slack, so practical partitions give up
some cost for "clearance" [paper-A2]. Each larger FDL is allowed a time window equal to its own period, which keeps the
load even: a block of size M then starts at least 2M samples into the response, or 2M − B₀ if an output delay of one smallest block B₀ is accepted
[gardner1995 §2.2; battenberg2011 §3; the shifted form is dsp-03's].

**True zero delay costs a direct filter as well.** The first 2B₀ taps must then run as a direct-form FIR, sample by sample [gardner1995 §3]. At 705.6 kHz
that is 0.18 GFLOP/s for B₀ = 64 and 2.9 for B₀ = 1,024 (2 flops per tap; e, agrees with dsp-03); for a ×16 interpolator, whose input is 15/16 zeros, a
polyphase head needs 1/16 of that. Leaving the direct head out costs one block B₀ of filling, plus its computing time. Gardner's own
example, 1.5 ms for blocks of 32 at 44.1 kHz, is two blocks, so it includes the computing. His cost formula, 34 log₂ n − 151 multiplications per output, should not be
extended to long filters (dsp-03 `examination.md` §7).

Our measured numbers allow an estimate (e, assumption: each level costs about what a 4-partition UPOLS of its block
size costs per output, 20-35 ns, read from §3): a plan with a 5.8 ms first block (computing time not included) and levels 4,096^7
16,384^6 65,536^6 262,144^3 costs about 4 x 25 = 100 ns per
output, i.e. ≈ 14x real time instead of UPOLS's 4x, with most of the memory traffic in the large levels, which stream
their spectra once per large block. (Earlier versions had 4 partitions per
level. That breaks the 2M − B₀ rule: the 16,384 level would start at tap 16,384 instead of 28,672. The plan above meets the rule at every level, with 22
partitions instead of 16, so the 100 ns is if anything low.) Not measured here: a NUPOLS implementation would settle it.

**Wefers' optimal partitions**, now read in the thesis itself [wefers2015 ch. 5-6]. His tables end at 524,288 taps (binary32, one core of a 2.4 GHz
Core 2 Quad, FFTW 3.3.3 / IPP 7.0):

| block B | minimum-load partition for ≈ 2^19 taps | cycles per output |
|---|---|---|
| 128 | 128^7 1024^7 8192^7 65536^7 | 285 |
| 256 | 256^16 4096^7 32768^15 | 270 |
| 512 | 512^16 8192^7 65536^7 | 246 |

Three or four levels, each 8 or 16 times larger than the last, 7-16 partitions per level: not Gardner's doubling, which costs almost twice as much. The
load barely depends on the latency asked for. The minimum-load partitions leave no scheduling slack and are, in his words, unusable in
practice; a practical variant with clearance costs 387 cycles at B = 128, 36 % more. Uniform partitions are optimal up to N ≈ 20-30 B; at 100,000 taps
the non-uniform form wins by about 10x at B = 128 and 2x at B = 1,024. Our four-level plan above has the right shape, and at 2^20 taps and
B = 4,096 (N = 256 B) a gain over uniform is certain, its size is not.

## 5. Lessons from real implementations

Battenberg and Avizienis (DAFx 2011) [battenberg2011] implemented non-uniform partitioned convolution on Linux
(ALSA directly, low-latency patched kernel, 64-sample frames at 44.1 kHz, responses of 16k-524k samples) (b, c):
- Two scheduling styles: **preemptive** (one thread per FDL level, SCHED_FIFO, higher priority for shorter periods,
  each level computed to completion within its own period) and **time-distributed** (all work in the audio callback,
  larger FDLs split into slices across callbacks with nested decimation-in-frequency, after Hurchalla). The
  preemptive version with an empirically optimal partition "outperforms all others by a wide margin", up to 4x more
  channels at the longest responses; the time-distributed one has a worse worst-case time per frame (§5.1).
- **Synchronisation, not arithmetic, was the main optimisation**: condition variables and mutexes cost 3-40 µs per
  operation against a 725 µs callback; one broadcast condvar to start workers and an atomic counter to find the last
  finisher removed lock contention (§3.3).
- **Choose partitions from measured worst-case times** (cache polluted before each run), not from flop counts
  (§3.6).
- **Memory bandwidth is the final limit**: "the factor that ultimately limits the maximum achievable number of
  independent instances is memory bandwidth, not computational crunch"; multi-core gave only 1.3-1.7x more instances
  (§5.2). Our §3 measurement shows the same at 2^20 taps on a 2021-class CPU.
- Pinning one FDL level per core beat pinning channels per core (§5.2). Same-period FDLs of different channels share a
  thread (§3.4).

## 6. Which latency does an upsampling player need?

(f, with e for the numbers.) A playback upsampler is not a live effect. With the track in memory, latency appears only:
(1) at start and seek: the first output needs the first block, and a linear-phase 2^20-tap filter has its own N/2 delay
of 0.74 s at 705.6 kHz anyway (dsp-03 §7 [dsp03]); (2) when a control acts upstream of the filter: PAPER Part C's
recommended chain applies volume *before* the upsampler (decode → volume → upsampler → limiter → dither/shaper)
[PAPER Part C §9.9 "Recommended chain"], so with a 2^21-point block a volume change reaches the output 1.5 s (plus the
filter's 0.74 s delay) later. Either the volume stage moves after the filter (gain is linear, so the result is the
same up to rounding, but a ramp is then no longer smoothed by the filter, and the HQPlayer-parity order changes), or
the engine computes ahead only a bounded amount and recomputes the not-yet-sent output when volume changes; (3) in a
gapless transition: handled by convolving across the boundary (PAPER Part I2). So the steady state can use the
cheapest configuration (one 2^21-2^22 block, or P = 4) with a bounded look-ahead, and only start, seek and volume
changes need a fast path: e.g. recompute the next second with a short-block plan or on more cores, then switch back
(all plans compute the same convolution, so the outputs agree to rounding, about −310 dBFS).

## 7. A partition plan for our block sizes

(f.) For the network sender's pacing, the engine produces output in packets of a few ms; it need not compute at that
granularity. A plan:
- Steady state: 4 partitions of 2^18 taps, one thread per channel, spectral replication for the
  forward transform: 16-19 ns per output per channel, 75-90x real time, 372 ms blocks; memory traffic negligible.
- Start/seek: a NUPOLS head (B = 4,096-16,384) for the first block's worth of output, or the same OLS split across
  more cores, to reach first sound in tens of ms rather than 1.5 s; plus the filter's own group delay, which no
  scheduling removes for a linear-phase filter.
- Never: B ≤ 2,048 uniform partitions for a million taps (memory-bound, near real time on this VM).

## 8. Limits

- Both timing tables come from one VM; the second was taken while other jobs ran.
- The UPOLS code is a straightforward C loop (no SIMD intrinsics in the MAC, though GCC vectorises it at -O2 with
  x86-64-v3); a tuned MAC changes the compute-bound rows, not the memory-bound ones.
- NUPOLS cost is an estimate.
