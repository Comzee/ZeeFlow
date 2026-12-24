# Examination of dsp-10: what was wrong or missing, what was changed, what is still unsettled

**Summary.** The measured accuracy of FFT convolution held up: the method is sound, the reference is exact, and the law now covers nine input classes and two
libraries. The *proven* bound quoted beside it was mis-evaluated by 6 dB and compared with the wrong floor. Two headline claims were too strong and
have been withdrawn: "a delta-sigma loop cannot be split in time" and "binary32 fails everywhere, so a modulator cannot go to a GPU". The exact
integer convolver turned out five times cheaper than reported. The timings carried a wrong cache explanation. Findings are kept with a note of what changed and why.

## Contents
1. Claims that were wrong, over-stated or unsupported
2. Subjects missing or thin
3. Literature that should have been cited
4. Numbers re-run
5. Contradictions with other topics
6. What changed
7. What could not be settled

---

## 1. Claims that were wrong, over-stated or unsupported

| # | Claim as written | Finding | Now |
|---|---|---|---|
| 1 | Percival's bound gives −214 / −210 / −207 dBFS at K = 2^21 / 2^22 / 2^23 | The bracket of the theorem was taken as 128-140 u; it is 251 / 262 / 274 u (`scripts/percival_bound.py`, checked on Percival's own benchmark) | −207.9 / −204.5 / −201.1 |
| 2 | "Even the worst case is 70 dB under the in-band floor of a strong shaper" | Wrong: that floor is −205 dBFS in the same reference, so the per-sample bound is level with it | A bound on the block's rms error was derived: −269 dBFS, 64 dB under the floor |
| 3 | The theorem covers "FFT convolution" | It covers complex radix-2 with accurate twiddles, not pocketfft's or FFTW's kernels; the proof's √5 step needed a later repair | Scope stated |
| 4 | Error law "from white noise and one tone" | True but thin; one library | Seven more inputs, FFTW added: C ≤ 1.05. Error is not white in the output: in band it is only 2-8 dB below the total |
| 5 | The convolver needs 36 mantissa bits | Used the wrong reference and assumed a white error | 37-39 |
| 6 | Floors −154 and −202 listed as dBFS re amplitude 1 | They are re a full-scale sine | Both references given |
| 7 | "A delta-sigma loop cannot be split in time", "whatever the overlap" | The experiment shows only that *zero-state* starts fail. The state difference between two runs is frozen modulo 2; started in the residue class fixed by the input, segments of a 7th-order loop join within 5 dB of the unbroken noise for 7 % extra work, and exactly for orders 2 and 3. Exact time-interleaved forms are also published | Withdrawn; `parallel-modulators.md` |
| 8 | A splice injects "a step" | It injects a short pulse; prediction matches the spliced stream to 0.0 dB | Corrected |
| 9 | binary32 in a modulator loop costs 74 dB, hence no GPU | 74 dB belongs to one structure. As an integrator chain it costs 39 dB, with one float-float integrator under 3 dB | The GPU argument rests on the serial chain only |
| 10 | Cache cliff explained by "the 16 MB L3 the guest sees" | That is the hypervisor's fictional topology; the physical part has 30 MB | Corrected |
| 11 | "0.18 of a core" for DSD1024 stereo, interleaved | That uses the 8-stream rate; stereo has two streams | 0.38 |
| 12 | Exact convolver "5-6x FFTW" | True of the scalar code. Its timing run used random taps outside the range proof, and the bound carried an unnecessary factor of 16 | AVX2 version with a run-time range proof and a sign-matched worst-case input: 21-26 ns, 1.2-1.5x |
| 13 | UPOLS timings | Test input was generated inside the timed loop; plain partitions were compared with a replicated block | `bench_partition.c`. The size of the first defect could not be isolated: the new run was on a loaded machine and its plain column is slower, not faster |
| 14 | Naive sum "88 dB below the worst-case bound" | −273.6 against −180: 94 dB | Corrected |
| 15 | `exact-and-extended-arithmetic.md` said Percival was "not read" and NTT costs "not measured" | Contradicted by the topic's own sources and §3 | Removed |
| 16 | `fft_conv_error.py` comment: primes support 2^25 | 998244353 stops at 2^23 | Corrected |

## 2. Subjects missing or thin

- Parallel modulators: no literature beyond one FPGA paper. New document, `parallel-modulators.md`.
- An analytic value for the measured constant C (listed as open): Kaneko and Liu give 1.13 for radix-2 against 1.07 measured.
- Wefers' optimal partitions (listed as blocked): now quoted, `partitioned-convolution-engineering.md` §4.
- Several channels at once (listed as not measured): measured.
- Not added: NVIDIA's newest consumer generation in the FP64 table (its merged cells could not be read with confidence).

## 3. Literature that should have been cited

Now read, in part, and used: Ramos 1971; Kaneko and Liu 1970; Calvetti 1992; Brisebarre et al. 2020; Wefers 2015; Podsiadlik and Farrell 2014; Ebrahimi et al.
2011; Wang et al. 2018; Dinis et al. 2018; Thao and Güntürk 2003. Abstract only: Brent, Percival and Zimmermann 2007; Parhi 1991. Keys in `sources.md`.

## 4. Numbers re-run

| Script | Then | Now | Result |
|---|---|---|---|
| `fft_conv_error.py`, K = 2^10 / 2^14 / 2^18, binary64 rms | −316.1 / −312.5 / about −311 dBFS | −316.1 / −312.6 / −310.9 | reproduced |
| same, binary32 | −141.5 / −138.1 / −137 | −141.5 / −138.1 / −136.9 | reproduced |
| `ntt_conv.c` | 0 of 3,073 differ; 189 / 137 ns | 0 of 3,073; 203 / 143 ns | reproduced, 4-8 % slower on a loaded machine |
| modulator, unbroken / plain cut every 2^18 (re-done in `splice_theory.py`) | −210.2 / −75.7 dB | −210.3 / −75.8 | reproduced |
| one block with replication, K = 2^21 / 4 plain partitions (re-done in `bench_partition.c`) | 19.1 / 21.6 ns | 22.2 / 28.8 | order confirmed; 16-33 % slower on a loaded machine |
| Percival's bound | −207 to −214 dBFS | −201 to −208 | **not reproduced** (§1 row 1) |

Not re-run: the summation table, the coefficient-quantisation law, the partition-accumulation test, the block-form loop, the loop-cost table and the 2^22 accuracy
point. Their scripts were read and no fault was found beyond those above.

## 5. Contradictions with other topics

- dsp-06 and dsp-07 quote in-band noise re a full-scale sine; this topic used amplitude 1 and mixed them (row 6). No number of theirs is disputed.
- dsp-03's flop model and dsp-07's 11 ns for a general loop are consistent with the measurements here.

## 6. What changed

New: `parallel-modulators.md`, this file, and six programs with outputs (`percival_bound.py`, `fft_error_inputs.py`, `ntt_conv_avx2.c`, `bench_partition.c`,
`splice_theory.{c,py}`, `timesplit.{c,py}`). Corrected and extended: every other document in the folder,
the README's headline list included. The original scripts and outputs are untouched but for the comment of row 16.

## 7. What could not be settled

- Whether residue-started segments hold up with spread NTF zeros (as they stand they do not apply), EC-class loops, near overload, over long
  programme, or to the ear. The result comes from one program and has no proof for order 7.
- Whether that method is new. No use of it was found, and one relevant 2017 paper could not be read ([still to read](../still-to-read.md)).
- A proven constant for the real-input, higher-radix FFTs that are really run.
- Absolute speeds: the VM hides its clock and core type, and the examination's timings were taken while other jobs ran. Ratios within one run are the evidence.
- cuFFT, P- against E-core, and a real non-uniform partition: no hardware, or not built.

## 8. After the pass

**Gardner 1995** (2026-12-22; read in full for dsp-03, its scheduling and cost sections checked here). Its account in
`partitioned-convolution-engineering.md` §4, until now second-hand, is confirmed and cited directly. Added: the direct filter that true zero delay needs, and for each
latency figure in §3-4 there, in `benchmarks-measured-here.md` and in `gpu-and-fpga.md`, whether computing time is included (ours: no). **Found
on the way:** our estimated non-uniform plan broke his scheduling rule, which this examination had missed; its levels are corrected, and the cost estimate
of about 100 ns now reads as a low one. No headline in the README changes.
