# GPU and FPGA implementations: HQPlayer's CUDA offload, GPU FFT convolution, binary64 on consumer GPUs, Chord's FPGAs

**Summary.** HQPlayer offloads filters and convolution, not modulators, to NVIDIA GPUs, and its designer says it
computes in double precision, which is why the binary64 rate of consumer cards matters to it. Consumer NVIDIA GPUs run
binary64 at 1/32 (Maxwell to Turing) or 1/64 (Ampere and Ada) of their binary32 rate, data-centre parts at 1/2. For a
million-tap FFT convolver that still leaves ample arithmetic (≈ 1 TFLOP/s binary64 on a high-end consumer card against
well under 1 GFLOP/s per channel needed at 16x), so the real GPU constraints are memory capacity (several GB at 256x),
the memory-bound FFT, and launch and transfer latency (10-100 µs, irrelevant at our block sizes). A single
high-order modulator loop does not suit a GPU for a structural reason: it is one serial dependency chain per channel (a 2nd-order one has been parallelised, §4). (Precision is not the
obstacle: `precision-budget.md` §4.) FPGAs (Chord) run
long filters directly in wide fixed point: the published M Scaler figures (1,015,808 taps, 528 DSP slices, 56 bits)
are consistent with one direct-form MAC per slice per clock at about 170 MHz.

## Contents
1. HQPlayer's CUDA offload, as published
2. binary64 on GPUs
3. GPU FFT convolution: what limits it
4. Recursive filters and modulators on GPUs
5. FPGA implementations of long FIRs (Chord)
6. What it means for our engine
7. Limits

---

## 1. HQPlayer's CUDA offload, as published

dsp-09 [dsp09 §10] collects the history and requirements: CUDA offload since 3.12.0 (2015); "Compute Capability level
5.2, 2 GB of graphics RAM"; the offload covers "only convolution algorithms" (filters and the convolution engine);
"GPU can offload filters and convolution, but not modulators" (Laako, 2022); sinc-L at DSD256 needs "more than 8 GB"
of GPU memory (an RTX 2080 Ti used 8.4 GB at 13 % load); experimental multi-GPU 2024. Added here (c):
- **Double precision.** Laako (Roon forum, 2022-04-13): on CPUs binary64 runs at half the binary32 rate, "However, on
  most Nvidia consumer cards this is 1/32. On some professional and data center models they've been maintaining 1/2
  ratio. HQPlayer uses double precision floating point, so this matters. However, this is not as simple and
  straightforward as it may seem." He also credits generation-on-generation gains of "some 20 - 50 %" to better GPU
  multitasking and "unified memory" access over PCIe, which HQPlayer "uses heavily" [laako-roon-2022-04-13].

## 2. binary64 on GPUs

From NVIDIA's CUDA C++ Programming Guide 12.4, Table 4 "Throughput of Native Arithmetic Instructions" (results per
clock per multiprocessor) [cuda-guide-12.4] (b, vendor documentation; table cells merged in the HTML, read as):

| compute capability (examples) | binary32 FMA/clk/SM | binary64 FMA/clk/SM | ratio |
|---|---|---|---|
| 5.x Maxwell (GTX 9xx) | 128 | 4 | 1/32 |
| 6.0 (P100) | 64 | 32 | 1/2 |
| 6.1 Pascal consumer (GTX 10xx) | 128 | 4 | 1/32 |
| 7.0 (V100) / 7.5 Turing (RTX 20xx) | 64 | 32 / 2 | 1/2 / 1/32 |
| 8.0 (A100) | 64 | 32 | 1/2 |
| 8.6, 8.9 Ampere/Ada consumer (RTX 30xx/40xx) | 128 | 2 | 1/64 |
| 9.0 (H100) | 128 | 64 | 1/2 |

So Laako's "1/32" is right up to Turing and conservative for RTX 30/40-series (1/64). Order of magnitude (e): an
RTX 4090-class part (128 SMs, ~2.5 GHz) gives 128 × 2 × 2 × 2.5e9 ≈ 1.3 TFLOP/s binary64. A 2^20-tap x16 FFT convolver
needs ~0.15 GFLOP/s per channel by the flop model (dsp-03 [dsp03]), ~0.08 with spectral replication; a 16.8 M-tap
single stage at 256x a few GFLOP/s. Even at 1/64, arithmetic is not the GPU's limit for this task.

**Float-float** (e): two binary32 numbers carry about 44-48 significant bits, enough for the convolver by the
mantissa budget (`precision-budget.md` §3: 37-39 bits needed), at roughly 10-20 binary32 operations per operation
(Hida-Li-Bailey's double-double algorithms transposed to binary32 [hida2008]). On a 1/64 card that is 3-6x faster than
native binary64 for compute-bound kernels; for the memory-bound FFT it saves nothing (same 8 bytes per value). Not
worth it for convolution; it would matter only for compute-bound work.

## 3. GPU FFT convolution: what limits it

- **Memory capacity**: spectra of N complex values per channel per filter (16 MB at 2^20 taps binary64; 256 MB at
  16.8 M taps), plus OLS buffers. Laako states 8+ GB for sinc-L at DSD256 (§1).
- **Memory bandwidth**: GPU FFTs are bandwidth-bound like CPU ones; GPU memory bandwidth (~1 TB/s on high-end consumer
  cards, general knowledge) is 40x the 24 GB/s one CPU core streams here (`partitioned-convolution-engineering.md`
  §3), which is the real reason a GPU helps with partitioned million-tap convolution (e).
- **Latency and transfer**: kernel-launch overhead 0.009-0.05 ms measured across CPUs and GPUs in a 2024 thesis
  (SYCL; CUDA and OpenCL an order of magnitude lower per Renney et al., as cited there) [carvalho2024 §5.1.2]; host-device
  transfers start to matter above about 2^14 samples per transfer on a discrete GPU [carvalho2024 §5.1.2.2]; Bianchi
  and Queiroz measured round trips of "tenths of milliseconds" on older hardware [carvalho2024 §2.2, citing them].
  Reported GPU convolvers: over 200 channels with 40,000-tap filters at < 6 ms input-to-output latency, so computing time included by its wording [carvalho2024 §3, citing an
  earlier study]; Wefers and Berg (DAFx 2010) implemented uniformly partitioned convolution on graphics hardware
  (abstract only [wefers-berg2010]). For an upsampler with blocks of 1-4 s (or tens of ms with partitions), PCIe
  latency and bandwidth (output at 705.6 kHz stereo binary64 is 11 MB/s; a DSD256-rate PCM stream to a CPU modulator
  180 MB/s) are negligible (e).
- **Numerics**: cuFFT accuracy was not measured here; with precomputed accurate twiddles any FFT is in the class of
  `fft-and-convolution-error.md` §2; binary32 cuFFT would give the −136 dBFS of §4 there.

## 4. Recursive filters and modulators on GPUs

Linear recursive filters can be parallelised by restructuring: Belloch, Bank, Savioja, González and Välimäki ran
1,256 concurrent 256th-order IIR filters in real time on a GPU at 0.72 ms latency (one buffer of 32 samples at 44.1 kHz; computing time not included) by using the *parallel form*
(partial-fraction second-order sections), where "every single sample is computed in a parallel way" after the
feedback is reduced to independent second-order sections [belloch2014, abstract and §1-2] (b). Block-state methods and
parallel prefix scans do the same for any linear recurrence (general knowledge, e.g. Blelloch's scan; not read here).
A delta-sigma modulator is **not linear**: the quantiser sits inside the loop, so neither partial fractions nor scans
apply directly; run as it stands, the loop is one serial chain per channel (`modulator-computation.md` §3). A GPU thread has a lower clock and a
longer arithmetic latency than a CPU core, and one chain per channel leaves thousands of lanes idle: hopeless against a CPU core at
2-6 ns per sample. This is the likely reason behind "GPU can offload filters and convolution, but not modulators" (e). An earlier
version gave "needs binary64" as a second reason; that was wrong. An integrator-chain loop in binary32 with one float-float
accumulator is within 3 dB of binary64 (`precision-budget.md` §4), and integer accumulators would do as well. Whether a
channel can be cut into segments that run in parallel is a separate question: `parallel-modulators.md`. One public program does run a 2nd-order 1-bit modulator exactly in parallel on a GPU, at the price of
about 30 dB in band against its own CPU loop (`parallel-modulators.md` §1) [sox-vulkan].
Look-ahead/trellis modulators are the exception in structure: their M candidate paths per sample are independent and
map to SIMD lanes or GPU threads, but the per-sample selection still serialises (dsp-07 [dsp07]).

## 5. FPGA implementations of long FIRs (Chord)

Published facts (c): M Scaler: Xilinx XC7A200T, "740 DSP cores; Watts's filter uses 528 of them running in parallel at
16Fs and a bit depth of 56 to achieve a filter length of ... 1,015,808 taps"; DAVE's WTA: 164,000 taps in 166 cores
[stereophile-mscaler]. Quartet (2024-2026): five 200T FPGAs, 3,700 DSP cores, 4 M taps, 3 s latency (what it includes is not stated), "direct
implementation, not through transient damaging FFT convolution", coefficients "calculated to 64 digits accuracy, then
aggressively noise shaped", "four filter stages" [watts-headfi-quartet]. dsp-09 tabulates the product line [dsp09].

Arithmetic check (e): 1,015,808 taps at 16x = 63,488 MACs per output; × 705.6 kHz × 2 channels = 89.6 GMAC/s; / 528
slices = 170 M MAC/s per slice: one MAC per slice per clock at ≈ 170 MHz (well inside what the family is sold for; the exact
limit by speed grade is in the device data sheets, not read). So the M Scaler is consistent with a single direct-form stage with no
algorithmic savings beyond polyphase. Quartet: 4 M taps in four stages on 3,700 slices leaves room for a direct form
even if the first stage alone were 4 M taps at 16x (4e6/16 × 705.6k × 2 = 353 GMAC/s, 95 M MAC/s per slice).

The "bit depth of 56" has to cover the coefficient word and the accumulator. By the quantisation law
(`exact-and-extended-arithmetic.md` §4), coefficients for a −200 dB-class stopband at a million taps need about 40-44
fraction bits, wider than one DSP48E1 multiplier port (25 x 18 bits, 48-bit accumulator [ug479]), so either several
slices per product, or coarser coefficients with noise-shaped quantisation (which buys only ~10 dB in a 16x single
stage, `exact-and-extended-arithmetic.md` §7), or a cascade in which the early 2x stages tolerate coarser coefficients.
Watts's "WTA ... identical to the ideal sinc function interpolation to better than 16 bits" [watts-headfi-quartet] is
a statement about the filter's shape relative to sinc (dsp-02 [dsp02]), not about arithmetic precision. The claim that
FFT convolution is "transient damaging" has no arithmetic basis: FFT and direct convolution compute the same sum and
differ only by rounding, −310 dBFS in binary64 (`fft-and-convolution-error.md` §4; dsp-02 made the same point [dsp02]).

## 6. What it means for our engine

(f) (1) A GPU is not needed for 16x PCM: one CPU core does a 2^20-tap filter at ~50x real time per channel. (2) For
256x single-stage filters, partitioned low-latency million-tap convolution or many channels, a GPU's memory bandwidth is
the attraction; binary64 rate is not the obstacle. (3) Keep modulators and shapers on the CPU, in binary64 or integers. (4) If a
GPU is used, an exact NTT convolver (`exact-and-extended-arithmetic.md` §8) would make CPU and GPU outputs
bit-identical, which binary64 FFTs on two different devices will not be.

## 7. Limits

- No GPU on this machine: nothing GPU-side was measured here. Third-party figures (sox-vulkan's README, 12 FIR set-ups of 8,192 to 131,072 taps against exact rational arithmetic): GPU single precision 112-135 dB,
  GPU double 279-311 dB (RTX 3080), CPU double 278-310 dB; median speed 40× real time on the GPU in double against 105× on one CPU thread, the GPU ahead only on long filters and many channels [sox-vulkan] (c).
- The ratios above stop at compute capability 9.0. NVIDIA's current guide lists FP32:FP64 by family as 32:1 (7.5), 2:1 (8.0),
  64:1 (8.6), 64:1 (8.9), 2:1 (9.0) and further columns to 12.x [cuda-guide-2026]; its merged cells do not say unambiguously
  which newer family has which ratio, so none is quoted here.
- The CUDA throughput table was read from merged HTML cells; the ratios agree with NVIDIA's public product data as
  commonly quoted, but each cell was not checked against a second source.
- Chord's arithmetic is known only from press and the designer's posts.
