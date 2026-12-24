# Open questions and ideas: exactness-preserving speedups, a provable bound, single precision, the best partition

**Summary.** Most of the topic's questions have answers: binary32 is not good enough for the convolver, but a modulator loop tolerates it if
its first integrator is a float-float pair; a provable bound for the binary64 FFT convolver exists and evaluates to −269 dBFS for noise power and
−201 to −208 dBFS for any single sample; the best playback partition is 4 uniform partitions with spectral replication; an
exact integer convolver costs about the same as the float one; and one modulator channel *can* be split over cores if each segment starts in the
right residue class. The ideas below are ranked by what they would buy the project; each has a test that settles it.

## Contents
1. Questions answered here
2. Ideas, ranked
3. Questions still open
4. Objections, and the answers

---

## 1. Questions answered here

| question | answer | where |
|---|---|---|
| Can a single-precision pipeline meet 24-bit or 32-bit output? | Not the convolver: direct FIR f32 −105 dBFS (Kahan −148), FFT conv f32 −136, f32 spectrum only −158, against −144.5 full band for 24-bit TPDF. The modulator depends on structure: −136 dB in band as error-feedback sections, −172 as an integrator chain, −208 with one float-float integrator (binary64: −210). | `precision-budget.md` §3-4 |
| How much precision does the chain need? | 37-39 mantissa bits for the convolver to stay 20 dB under the in-band floor of a strong 24-bit shaper (−205 dBFS re amplitude 1); binary64 (53) has 85-100 dB of margin. | `precision-budget.md` §3 |
| FFT conv vs direct at 2^20+ | f64 FFT −310 dBFS (law C·u·√log2K·rms y, C ≈ 1, to 2^22, exact reference); direct naive −274 to −290, pairwise −318, outside-in −325. | `fft-and-convolution-error.md` §4 |
| A provable error bound | Percival's Thm 5.1 gives −207.9 / −204.5 / −201.1 dBFS for the worst sample at K = 2^21 / 2^22 / 2^23, and −269 dBFS for the rms over a block (radix-2 FFT); observed rms is −310. | `fft-and-convolution-error.md` §4 |
| Optimal partition for our block size | For playback, 4 uniform partitions with spectral replication (fastest measured, 15.8 ns/output); small partitions are memory-bound (5.8 ms latency costs 16x more). | `partitioned-convolution-engineering.md` §3, §7 |
| Can the modulator be parallelised within a channel? | Not by cutting it into zero-state segments (+122-142 dB in band). Yes with segments started in the residue class the input fixes: 7th order within 5 dB of the unbroken loop for 7 % extra work, orders 2-3 exact; only with all NTF zeros at DC. | `parallel-modulators.md` |
| Exactness-preserving speedups | Exact NTT convolver (measured), compensated sums (Kahan, Dot2: about 2x the plain SIMD kernel), outside-in ordering (free). | §2 |

## 2. Ideas, ranked

1. **An exact integer convolver as our reference and possibly our product** (f, with b). Taps rounded once to
   44-48 fraction bits (`exact-and-extended-arithmetic.md` §4: the response is unchanged to −240/−264 dB), 24-bit
   input, three-prime NTT, CRT, one specified rounding. Bit-identical on every machine, thread count, library and GPU;
   the convolver leaves the bit-exactness problem (PAPER Part D) entirely. Measured with AVX2: 21-26 ns per output, 54-68x
   real time per channel per core for 2^20 taps x16, range-proved (`exact-and-extended-arithmetic.md` §3). Next: the float
   convolver checked against it in CI at every change (difference must stay within the Percival bound, and in practice
   near −310 dBFS).
2. **Put the provable bound in the specification** (f). State: "over any block, the rms difference between the convolver's output and the exact
   convolution of the stored taps is below −268 dBFS, and no sample differs by more than −201 dBFS (Percival, K ≤ 2^23, binary64, radix-2, accurate twiddles)", and
   test it against the exact convolver of idea 1 on the input classes of `scripts/fft_error_inputs.py`. The proof is for a radix-2 FFT; for pocketfft or FFTW
   it is a test limit, not a theorem.
3. **Bounded look-ahead with recompute on control changes** (f, e). Steady state at the cheapest block size (one
   2^21-2^22 block: 50x real time), output computed at most ~1-2 s ahead; on volume, seek or filter change, recompute
   the unsent part with a short-latency plan (NUPOLS head, or the same block on more cores). Keeps the
   HQPlayer-parity order of volume before the upsampler (PAPER §9.9) without 2-5 s of volume lag. Test: measure the
   recompute time for 1 s of output with 2 and 4 threads (FFTW threads gave 1.7-2.1x at 2^21-2^24).
4. **Pairwise accumulation across partitions** if a partitioned convolver is ever used with P > 100: removes the
   up-to-7 dB √P growth and is slightly better than one block (`fft-and-convolution-error.md` §6). Trivial cost.
5. **Outside-in or pairwise ordering in any direct-form stage** (short polyphase stages, the 2x stages of a cascade):
   −325 / −318 dBFS against −274 naive at 2^20 taps, at no or little cost (`summation-and-dot-product-error.md` §4-5).
   Matters only if a direct stage is long; it is a free 50 dB.
6. **Vectorised block state-space modulator loop** for single-channel latency (`modulator-computation.md` §5, §7):
   target < 4 ns per sample from 6-7; relevant only if DSD1024 with EC-class loops is wanted on modest CPUs.
7. **Segment-parallel modulation with residue starts** (`parallel-modulators.md` §4, §6): only if one channel of a heavy modulator does not fit one core. Test:
   several candidate starts per segment, an EC-class loop, long programme material, a listening check at the joins.
8. **Do not** pursue: binary32 in the convolver (§1), float-float on GPUs for convolution (memory-bound, saves nothing,
   `gpu-and-fpga.md` §2), zero-state block-parallel modulation (§1), small uniform partitions for million-tap filters.

## 3. Questions still open

- **HQPlayer's block size and partitioning**: its latency behaviour (start-up, volume response) would show whether it
  uses one big block or a partitioned scheme; a timing measurement on the real chain settles
  it. Matters for parity of volume-change timing, not for accuracy.
- **A NUPOLS plan at 2^20 taps on our CPU**: Wefers' optimal partitions are known to 2^19 (`partitioned-convolution-engineering.md` §4); ours was not timed.
- **P- vs E-core** speed: not visible inside this VM; a run on the target host settles it.
- **Residue starts with spread NTF zeros**: the integer lattice breaks; is there a form that keeps it?
- **A proven constant for the real-input, higher-radix FFTs** that libraries really run.
- **cuFFT's accuracy constant**: a GPU host.
- **The EC modulators' algorithm and cost structure**: not public.

## 4. Objections, and the answers

- *"Your FFT error law is from one library and one input class."* No longer: two libraries, nine input classes, C ≤ 1.07 throughout, and Kaneko and Liu
  bound the statistical error for any data.
- *"Million-tap direct sums were measured on one polyphase branch, not a full filter."* Yes: a branch is what a
  polyphase interpolator computes per output; the full-filter sum at 16x adds no new ordering effects.
- *"Timings are from a VM with unknown clocks."* Yes; every timing has a ±10-15 % run-to-run spread, and ratios (FFTW
  vs NTT, partitions vs one block, 1 vs 8 streams) are the robust results, not absolute ns.
- *"Is HQPlayer really double?"* Its designer says so in public (2022) [laako-roon-2022-04-13].
- *"Chord's 'FFT damages transients'?"* No arithmetic basis: FFT and direct convolution differ by rounding only
  (`gpu-and-fpga.md` §5).
