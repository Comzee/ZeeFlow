# CPU engineering for a million-tap upsampler: SIMD, FMA, threads, caches, hybrid cores, real-time safety

**Summary.** On this CPU a binary64 AVX2 dot product runs at 8-10 GMAC/s per core in L2 and 4.6 out of it; a direct
2^20-tap x16 filter needs 46 GMAC/s per channel, so FFT convolution (≈ 0.02-0.03 µs per output, 50x real time per core)
is the only option, and its limit is memory bandwidth, not SIMD width. Parallelism comes cheaply across channels and
across partition levels; a recursive loop with a quantiser gives none as it stands (`modulator-computation.md`, `parallel-modulators.md`). FMA changes bits, not
accuracy. The real-time rules for such an engine are the standard ones (no allocation, locks, I/O or page faults in the
audio path) plus three that are specific to huge filters: plan FFTs and fault in the 16-32 MB spectra before playing,
keep them in huge pages, and size work to the cache rather than to the filter.

## Contents
1. What the engineering notes already has
2. SIMD kernels: dot products and butterflies (measured)
3. FMA: speed, accuracy, reproducibility
4. Threads: across channels, partitions and transforms
5. Caches, memory bandwidth, NUMA, huge pages
6. Hybrid P/E cores, frequency and thermal behaviour
7. Real-time safety for a convolver
8. Limits

---

## 1. What the engineering notes already has

Part D [paper-D]: FMA contraction rules per compiler, `-ffp-contract=off`, fast-math bans, MXCSR/FTZ/DAZ, subnormal
penalty ~100x, fixed-lane reductions. Part F [paper-F]: PREEMPT_RT, SCHED_FIFO/DEADLINE, isolcpus/nohz_full,
IRQ affinity, cyclictest/rtla, `mlockall`, pre-faulted stacks, `mallopt`, hugetlbfs and THP for in-RAM tracks, vCPU
pinning on the hybrid 12900K (KVM disables vPMU on hybrid hosts; HFI/Thread Director not used for scheduling by
mainline Linux). Not repeated.

## 2. SIMD kernels: dot products and butterflies (measured)

`scripts/bench_kernels.c` Part A (`bench_kernels.out`), one thread, x86-64-v3 (AVX2+FMA), GMAC/s:

| kernel | in L2 (2^16 taps) | out of L2 (2^20 taps) |
|---|---|---|
| f64 scalar, one accumulator | 2.4 | 2.1 |
| f64 AVX2 FMA, 4 accumulators x 4 lanes | 7.9-10.0 | 4.6 |
| f64 AVX2 Kahan | 3.5 | 2.6-2.9 |
| f64 AVX2 Dot2 | 4.4 | 2.4-2.9 |
| f32 AVX2 FMA, 4 x 8 lanes | 24-26 | 8-11 |

Readings (e): (1) the scalar loop is latency-bound (one 4-cycle FMA/add chain), so it needs several independent
accumulators before SIMD width matters; (2) the out-of-L2 column is bandwidth-bound for all kernels: 4.6 GMAC/s × 16
bytes per MAC ≈ 74 GB/s of operand traffic, more than DRAM can deliver, because the benchmark re-reads the same 16 MB
of taps and data on every repetition and is served largely from the last-level cache; a real polyphase filter at
2^20 taps per branch would stream from DRAM and be slower still; (3) compensated
kernels cost 1.6-1.9x the plain AVX2 kernel out of cache (4.6 against 2.4-2.9 GMAC/s) and 1.8-2.2x in cache. A 12900K has no AVX-512 (disabled on Alder Lake), so 4 binary64
lanes is the width; AVX-512 parts double the in-cache rate, not the out-of-cache one (f).

FFT butterflies: FFTW's codelets are generated with SIMD (SSE2/AVX/AVX2/AVX-512/NEON) [frigo2005 §IX]; measured in
cache, FFTW runs 45 GF/s (conventional metric) on one core (`fft-libraries-and-large-transforms.md` §4), i.e. at a
large fraction of the core's 4-lane FMA peak (≈ 2 FMA units x 4 lanes x 2 flops x ~5 GHz = 80 GF/s nominal; the VM's
clock was not measured, f). The radix-2 butterfly needs 6 FMAs minimum (Linzer-Feig, with a precomputed cot/tan ratio
whose singularities need care [bergach2026]).

## 3. FMA: speed, accuracy, reproducibility

- **Accuracy**: in the measured dot products, the FMA loop and the plain loop give the same rms error (−273.6 dBFS at
  2^20 taps) because the product rounding FMA removes is not the dominant term (`summation-and-dot-product-error.md`
  §4). FMA is exactly what makes Dot2 cheap (TwoProduct in 2 flops instead of 17 [oro2005]).
- **Speed**: one instruction instead of two; on this CPU the FMA and the add have the same latency, so latency-bound
  recursive loops (modulators, IIR) gain little; throughput-bound kernels gain up to 2x (f).
- **Reproducibility**: whether the compiler contracts `a*b + c` into FMA changes bits; in a high-order shaper that
  difference spreads to most output codes within ~700 samples (order 3) [paper-D §10]. Write FMAs explicitly where
  wanted and compile with `-ffp-contract=off` [paper-D].

## 4. Threads: across channels, partitions and transforms

(e, f, with measured anchors.)
- **Across channels**: embarrassingly parallel; the convolver and the modulator of each channel are independent. Two
  channels share DRAM bandwidth, so the gain is 2x only while each is compute-bound (large blocks: yes; small
  partitions: no, `partitioned-convolution-engineering.md` §3).
- **Inside one large FFT**: FFTW's threads gave 1.7-2.1x with 2 threads at 2^21-2^24 and nothing at 2^14
  (`fft-libraries-and-large-transforms.md` §4). Useful for start and seek, where one channel's first block is
  latency-critical.
- **Across partition levels** (non-uniform partitions): one thread per FDL level, real-time priority by period, was the
  fastest scheme in Battenberg-Avizienis; synchronisation by one broadcast condition variable and an atomic counter
  [battenberg2011 §3.2-3.5].
- **Inside one modulator**: the recursion is serial (`modulator-computation.md` §3). Multi-stream SIMD across channels is the ready
  vector parallelism; cutting one channel into segments works only with the starting states of `parallel-modulators.md` §4.
- **Determinism**: a parallel FFT or a threaded reduction must have a fixed decomposition to be bit-reproducible; FFTW
  with a fixed plan and thread count is deterministic run to run, but not across thread counts (plans differ) (f; FFTW
  FAQ on plan determinism in [paper-A2]).

## 5. Caches, memory bandwidth, NUMA, huge pages

- **Working sets** at million-tap size (binary64, per channel): filter spectrum ≈ N complex values = 16 MB for 2^20
  taps; overlap-save buffers 2 x K x 8 bytes (32-64 MB at K = 2^21-2^22); a 256x single stage would need 256 MB of
  spectrum per channel (dsp-03 [dsp03]). None fit in L2; the 2^20 case barely fits the 30 MB L3 of the real 12900K
  together with nothing else.
- **Bandwidth**: the measured streaming rate from memory is 23-24 GB/s for one thread, 33 for two, 41 for four (`partitioned-convolution-engineering.md`
  §3); any design that streams the spectrum per short block is bounded by it.
- **NUMA**: one socket here; on a two-socket host, the spectra must be allocated on the node of the thread that uses
  them (first-touch) and the threads pinned (general practice, f).
- **Huge pages**: a 16 MB spectrum is 4,096 pages of 4 KB but 8 pages of 2 MB; huge pages remove TLB misses from the
  streaming MAC loop and page faults at start (THP with `madvise` or hugetlbfs at boot, PAPER §17.7 [paper-F]). Not
  measured here.

## 6. Hybrid P/E cores, frequency and thermal behaviour

- The 12900K's E-cores run at most 3.9 GHz against 5.1-5.2 GHz for P-cores and share a 2 MB L2 per 4-core cluster
  [paper-F §18.1]; a convolver thread that lands on an E-core runs perhaps 1.5-2x slower (f, not measured: the VM's
  vCPUs map to host cores the guest cannot see). Pin the audio threads to P-cores (host pinning of the vCPUs,
  PAPER §18.1), and give housekeeping the E-cores.
- Linux mainline does not use Thread Director's per-task classes [paper-F §18.1]; scheduling is by the affinity the
  user sets.
- Turbo and thermal limits make the per-sample cost vary; Battenberg-Avizienis disabled frequency scaling and Turbo
  Boost to make measurements repeatable [battenberg2011 §5]. For a real-time engine the design should keep a 2-3x
  margin over the worst measured case at the base clock, not the turbo clock (f). AVX-512 frequency offsets (on CPUs
  that have it) are another source of variation (general knowledge, unverified here).
- The convolver at 50x real time per channel and the modulator at 3-10x (DSD512-1024, `modulator-computation.md`)
  leave ample margin on this CPU; the margin is thinnest for DSD1024 with heavy modulators (Laako: DSD1024 needs
  high core clocks [dsp07 via Roon-JL]).

## 7. Real-time safety for a convolver

The general rules (Bencina 2011 [bencina2011], quoting the JACK, CoreAudio and XAudio2 documentation): code on the
audio path must not call anything that can block or take unbounded time: "malloc, free, printf, pthread_mutex_lock,
sleep, wait, poll, select, pthread_join, pthread_cond_wait"; no disk or network I/O; no locks shared with lower-priority
threads (priority inversion); communicate through lock-free FIFOs. Specific to a million-tap convolver (f):
1. **Plan every FFT before playing.** FFTW's planner allocates, measures and can take seconds at 2^21+ (FFTW_MEASURE
   took tens of seconds per size in `bench_fft.c` with a 20 s time limit); use wisdom or FFTW_ESTIMATE, created at
   start-up, never in the audio thread (also a bit-exactness requirement, PAPER Part A2).
2. **Compute and fault in the filter spectra before the first output**: 16-32 MB per channel per filter; filter changes
   are prepared off the audio thread and swapped by pointer.
3. **Lock and pre-fault all buffers** (`mlockall`, pre-touched huge pages) [paper-F §17.6-17.7].
4. **Bound the work per period**: a single 2^21 block costs ≈ 30 ms of CPU per 1.49 s of output; if the output period
   is 2-5 ms, the block must run in a worker thread ahead of time (look-ahead buffer), not inside the period
   (the preemptive scheme of §4).
5. **Measure worst case, not average**, with caches polluted, as Battenberg-Avizienis did [battenberg2011 §3.6].

## 8. Limits

- Single-thread kernel and FFT measurements in one VM; P- vs E-core speed and huge-page effects not measured.
- The 74 GB/s in §2 is a last-level-cache figure (the benchmark re-reads the same 16 MB), not a DRAM figure; the 24
  GB/s streaming figure from the UPOLS benchmark is the better DRAM estimate.
