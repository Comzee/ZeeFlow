# dsp-10: Numerical accuracy and real-time implementation of very long filters and high-rate modulators

A million-tap upsampler is, numerically, a very long sum, and computationally, a memory-bandwidth problem. This topic
measured how accurate each way of computing the sum is, against exact references (binary128 for direct sums, an
integer-exact number-theoretic transform for FFT convolution), derived how many bits the chain actually needs, and
timed the pieces that decide whether it runs in real time: large FFTs, partitioned convolution, SIMD dot products and
the recursive loop of a 7th-order 1-bit modulator. The short answer: binary64 is enough everywhere with 85 dB or more
to spare; binary32 is not enough for the convolver; FFT convolution in binary64 is accurate to −310 dBFS at a million taps, with a
proven ceiling of −269 dBFS on its noise power; one core does a 2^20-tap ×16 filter 50-90 times faster than
real time if the filter is applied in large blocks; and an exact integer convolver, bit-identical on every machine, costs about the same.
All numbers were computed on one KVM guest of an i9-12900K host ([`benchmarks-measured-here.md`](benchmarks-measured-here.md) §1). An examination corrected
several headline claims, among them "a modulator cannot be split in time" ([`examination.md`](examination.md)).

dBFS here is re amplitude 1.0; dsp-06 and dsp-07 quote in-band noise re a full-scale sine, which reads 3 dB higher.

## The ten things to know

1. **binary64 FFT convolution is accurate to −310 dBFS at a million taps, and its error follows a √log K law.**
   Measured against an integer-exact reference at K = 2^10-2^22: rms error ≈ C·u·√(log2 K)·rms(y), C ≤ 1.07. The law holds for white, pink,
   DC, square, click and adversarial inputs, in pocketfft and FFTW; theory (Kaneko-Liu 1970) gives C ≈ 1.13 for radix-2 and limits
   how far any input can move it. → [`fft-and-convolution-error.md`](fft-and-convolution-error.md) §4.
2. **A proven worst case exists: −269 dBFS for the rms error over a block, −201 to −208 dBFS for any single sample** (from Percival's theorem,
   K = 2^21-2^23, radix-2 FFT with accurate twiddles). The first is 64 dB under the in-band floor of a 15th-order shaper; the second is
   only level with it, and 15 dB under a 32-bit LSB. Library FFTs are not radix-2, so for them it is a test limit. → [`fft-and-convolution-error.md`](fft-and-convolution-error.md) §4.
3. **binary32 fails in the convolver, not necessarily in a modulator.** Direct FIR: −105 dBFS at 2^20 taps (Kahan −148); FFT convolution
   −136; binary64 FFTs with a binary32 filter spectrum −158; the 24-bit TPDF floor is −144.5. A 7th-order modulator loop (−210 dB in band in
   binary64) gives −136 in binary32 as error-feedback sections, −172 as an integrator chain, and −208 if the first integrator alone is a float-float pair.
   → [`precision-budget.md`](precision-budget.md) §1-4.
4. **The convolver needs 37-39 mantissa bits** to stay 20 dB under the in-band floor of a strong 24-bit shaper (−205 dBFS); binary64 has 53. 80-bit,
   double-double and binary128 (PGGB names 107 and 128 bits) lower an error that already lies far below any DAC; we use them in filter design. → [`precision-budget.md`](precision-budget.md) §3, §6.
5. **In a direct sum, the order of the terms is worth 50 dB, for free.** At 2^20 taps: naive −274 dBFS, 8 SIMD lanes
   −282, pairwise −318, summing from the tails inwards −325, Neumaier −330, Dot2 −334; with constant (DC) input the
   naive sum degrades to −256. The error is set by the size of the running sums, not by N. → [`summation-and-dot-product-error.md`](summation-and-dot-product-error.md) §3-4.
6. **Large FFTs are memory-bound: a 3-5x cliff past the L3 cache** (30 MB on the physical part; the sizes the VM reports are fictional). FFTW binary64 runs
   45 GF/s in cache, 19.6 at 2^20, 7.7 at 2^21 and 5-6 at 2^22-2^24 on one core. → [`fft-libraries-and-large-transforms.md`](fft-libraries-and-large-transforms.md) §4-5.
7. **Four partitions with spectral replication are the cheapest way to apply a million taps; small partitions are a bandwidth trap.** 2^20 taps ×16,
   one channel, one core: 15.8 ns per output (90x real time) at 372 ms blocks, and a second channel on a second core costs only 8 %; one big
   block 17-22 ns; 256 partitions (5.8 ms) 288-413 ns; 1,024 (1.45 ms) barely run in real time. → [`partitioned-convolution-engineering.md`](partitioned-convolution-engineering.md) §3.
8. **A delta-sigma loop is serial, but one channel can be cut into segments if each starts in the right state.** From zero state every join costs
   122-142 dB in band, whatever the overlap. The fractional part of the integrator states is fixed by the input alone; starting there leaves
   a 7th-order DSD256 loop within 5 dB of its unbroken −210 dB for 7 % extra work (joins 93 ms apart, six signals), and orders 2 and 3 bit-identical. It needs all NTF zeros at DC. Our own result, one program.
   The loop costs 6.3 ns per sample, 2.0 ns per stream with 8 interleaved. → [`parallel-modulators.md`](parallel-modulators.md), [`modulator-computation.md`](modulator-computation.md) §2.
9. **GPUs help convolution by memory bandwidth, not by FP64 rate; a plain modulator loop stays on the CPU because it is one serial chain**, not because
   of precision. Consumer NVIDIA FP64 is 1/32 (to Turing) or 1/64 (Ampere/Ada) of FP32, still ≈ 1 TFLOP/s against well under 1 GFLOP/s needed per
   channel. → [`gpu-and-fpga.md`](gpu-and-fpga.md) §1-4.
10. **An exact integer convolver is nearly free.** A three-prime NTT overlap-save convolver (48-bit taps, 24-bit input) matches a direct int128 sum bit
    for bit, including for the input that drives it to its largest possible output, with 11 bits of proven headroom, and runs at 21-26 ns per output
    (54-68x real time) with AVX2, 1.2-1.5x the float convolver. Tap rounding follows `2^-B·√N/√12`: 44-48 fraction bits keep a million-tap
    response unchanged to −240/−264 dB. → [`exact-and-extended-arithmetic.md`](exact-and-extended-arithmetic.md) §3-4, §8.

## Settled, contested, open

**Settled** (theory and measurement agree): binary64 is sufficient for the convolver with 85 dB or more of
margin and for the modulator tested; binary32 is not sufficient for the convolver; FFT convolution error grows as √log K and is relative to the block's energy;
compensated or reordered direct sums reach −320 to −334 dBFS; large FFTs and small-partition convolution are
memory-bound; segments of a modulator started from zero state cannot be joined cleanly; Chord's FPGA throughput is consistent with a plain
direct form at ≈ 170 MHz per DSP slice; "FFT convolution damages transients" has no arithmetic basis (it differs from
direct convolution by rounding, −310 dBFS).

**Contested**: whether 64-256-bit floors (PGGB, foobar double-double) or 56-bit fixed point (Chord)
can be heard (by our numbers every one of them is > 100 dB under a DAC).

**Open**: HQPlayer's block size and partitioning; a timed non-uniform partition at 2^20 taps on our CPU; a proven error constant for library
(non-radix-2) FFTs; whether residue-started segments survive spread NTF zeros, EC-class loops and listening; P- vs E-core speed; cuFFT's
accuracy constant; a vectorised block-form modulator loop. → [`open-questions-and-ideas.md`](open-questions-and-ideas.md) §3.

## What this means for our chain (ranked)

1. **Compute the convolver in binary64, including stored filter spectra**, and the shaper and modulator too: on a CPU it costs nothing.
   ([`precision-budget.md`](precision-budget.md) §3-4, [`fft-and-convolution-error.md`](fft-and-convolution-error.md) §4)
2. **Apply the long filter as 4 uniform partitions with spectral replication; one thread per channel.** ≈ 16-19 ns per output per channel, 75-90x
   real time, blocks of 372 ms instead of 1.5-4.5 s. Do not use small uniform partitions for a million taps.
   ([`partitioned-convolution-engineering.md`](partitioned-convolution-engineering.md) §3, §7)
3. **Bound the look-ahead and recompute on volume, seek and filter changes**, so PAPER's order (volume before the
   upsampler) does not turn into seconds of volume lag; a short-block or multi-threaded plan for the recompute.
   ([`partitioned-convolution-engineering.md`](partitioned-convolution-engineering.md) §6, [`open-questions-and-ideas.md`](open-questions-and-ideas.md) §2.3)
4. **Test the float convolver against an exact integer reference** ([`scripts/fft_error_inputs.py`](scripts/fft_error_inputs.py), [`scripts/ntt_conv_avx2.c`](scripts/ntt_conv_avx2.c)): a full-scale block whose
   error is above ≈ −290 dBFS rms is a bug. Consider making the exact convolver the product: at 1.2-1.5x the cost it takes the convolver out of
   the bit-exactness problem. ([`open-questions-and-ideas.md`](open-questions-and-ideas.md) §2.1-2.2)
5. **In any direct-form stage, sum pairwise or from the tails inwards**, never in plain index order with DC-prone data.
   ([`summation-and-dot-product-error.md`](summation-and-dot-product-error.md) §4)
6. **Keep the modulator on the CPU, one loop per channel, two channels interleaved in SIMD lanes** (1.5x). Never join segments started from zero
   state; residue-started segments are an option only if a heavy modulator does not fit one core. ([`modulator-computation.md`](modulator-computation.md) §2, §7, [`parallel-modulators.md`](parallel-modulators.md))
7. **Real-time hygiene for a convolver**: plan FFTs (wisdom) and compute spectra before play, lock and pre-fault
   buffers (huge pages), no allocation, locks or I/O on the audio thread, pin to P-cores, keep a 2-3x margin at base
   clock. ([`cpu-simd-threads-realtime.md`](cpu-simd-threads-realtime.md) §5-7)
8. **No GPU is needed for 16x PCM**; consider one only for 256x single-stage or low-latency million-tap work, and
   then for its memory bandwidth. ([`gpu-and-fpga.md`](gpu-and-fpga.md) §6)

## Deep documents

| Document | What it holds |
|---|---|
| [`summation-and-dot-product-error.md`](summation-and-dot-product-error.md) | Error model and bounds; why running-sum size decides the error; 15 summation methods measured to 2^20 taps against binary128; binary32 floors; costs of compensated kernels |
| [`fft-and-convolution-error.md`](fft-and-convolution-error.md) | FFT error theory (Gentleman-Sande, Weinstein, Schatzman, twiddles); FFT convolution measured to 2^22 against an exact NTT; the proven bounds, per sample and rms; nine input classes, two libraries; block-relative error; partition accumulation; OLA/OLS, wrap-around |
| [`precision-budget.md`](precision-budget.md) | The floors in dBFS; error sources; the mantissa the convolver needs; binary32 in a modulator loop, by structure (measured); who uses single or double; 80-bit, double-double, binary128; denormals |
| [`exact-and-extended-arithmetic.md`](exact-and-extended-arithmetic.md) | NTT conditions and moduli; exact convolver measured (scalar, AVX2) with its range proof; coefficient quantisation law measured; ReproBLAS; limb splitting; fixed point and noise-shaped coefficients; an exact-convolver design |
| [`fft-libraries-and-large-transforms.md`](fft-libraries-and-large-transforms.md) | FFTW, PFFFT, KissFFT, pocketfft, MKL/IPP, FFTS, Ooura; split-radix, Bluestein, four/six-step, cache-oblivious; FFTW measured 2^10-2^24; the cache cliff |
| [`partitioned-convolution-engineering.md`](partitioned-convolution-engineering.md) | OLA vs OLS; UPOLS measured, plain and replicated, 1-4 channels; NUPOLS and scheduling (Gardner, García, Wefers, Battenberg-Avizienis); the latency a player needs; a partition plan |
| [`cpu-simd-threads-realtime.md`](cpu-simd-threads-realtime.md) | SIMD dot kernels measured; FMA; threads across channels/partitions; caches, bandwidth, NUMA, huge pages; hybrid cores and throttling; real-time rules for a convolver |
| [`gpu-and-fpga.md`](gpu-and-fpga.md) | HQPlayer's CUDA offload; FP64 ratios by GPU generation; GPU convolution limits and latency; recursive filters on GPUs; Chord's FPGA arithmetic checked |
| [`modulator-computation.md`](modulator-computation.md) | 7th-order loop cost 1-16 streams; why the loop is serial; the plain splice experiment; block state-space form measured; HQPlayer load figures |
| [`parallel-modulators.md`](parallel-modulators.md) | Splitting one channel: the literature (time-interleaving, look-ahead, segments); why the plain cut fails; residue-class starts measured; an exactly parallel case |
| [`benchmarks-measured-here.md`](benchmarks-measured-here.md) | Machine and method; all convolution throughput in one table; index of every experiment; how to repeat them |
| [`open-questions-and-ideas.md`](open-questions-and-ideas.md) | The topic's questions answered; ideas ranked with tests; questions still open; objections and answers |
| [`sources.md`](sources.md), [still to read](../still-to-read.md) | Every key with URL and read level; what is still to read |
| [`examination.md`](examination.md) | What a second pass found wrong or missing, what changed, what is unsettled |
| `scripts/` | `dot_error.c`, `fft_conv_error.py`, `upols_error.py`, `coef_quant.py`, `bench_fft.c`, `bench_kernels.c`, `modsplit.{c,py}`, `modblock.{c,py}`, `ntt_conv.c`; from the examination `percival_bound.py`, `fft_error_inputs.py`, `ntt_conv_avx2.c`, `bench_partition.c`, `splice_theory.{c,py}`, `timesplit.{c,py}`; each with its `.out` |

Pointers: filter design and the −265 dB design floor of a double table → dsp-02; FFT convolution cost model and
staging → dsp-03; shaper floors → dsp-06; modulator design and look-ahead → dsp-07; HQPlayer's published
requirements and Chord's product line → dsp-09.
