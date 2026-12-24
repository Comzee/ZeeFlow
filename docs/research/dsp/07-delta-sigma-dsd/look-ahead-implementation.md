# Look-ahead modulators: enough detail to implement one

**Summary.** The pruned-tree modulator is about 40 lines of code: M candidate paths, each extended by both bits, scored by the squared
loop-filter output, the best M kept. This page gives the exact step order, the history length, the fast selection and two savings that
make it 1.5 to 2 times faster than our first version. Read coherently, look-ahead **does** lower harmonic distortion: the 3rd harmonic of
Janssen's SDM2 falls 35 dB from 1 to 32 paths, which settles the topic's earlier "does not reproduce". The path cost must be the
**noise-weighted error** (the loop filter's output); an independent project that scored the raw state energy lost 6 to 9 dB of SINAD.

## Contents
1. State per path, and the step
2. Selection: the insertion-sort trick
3. History length and the convergence check
4. Two savings (superposition, bit ring)
5. Results: harmonics, stability, speed (computed here)
6. The cost function is the design
7. Adding a second cost: the SA-CD variant
8. Step-back, the cheap relative
9. When it is worth using

Code: `scripts/exam3_lookahead.cpp`; output `scripts/out/exam3_lookahead.out`. Overview and literature: `look-ahead-and-trellis-modulators.md`.

---

## 1. State per path, and the step

Each of the M paths holds: the loop-filter state (one biquad pair per second-order section), an accumulated cost, and its last L output bits.
Start: all states equal, cost 0 for one path and "infinite" for the others, or simply one active path that grows to M [J10 §9.2].

For each output sample `k`, with the input `u[k+1]` already known [J10 §9.2.2]:

1. For every active path and both symbols `y ∈ {−1, +1}`: advance the loop filter with `y`, giving the next quantiser input `v'`.
2. Candidate cost = path cost + `v'²`.
3. Keep the M cheapest of the 2M candidates. No uniqueness test is needed from 2nd order up, because paths with equal recent bits still have different states (Angus says the same [Angus06 §11]).
4. Output the bit that the **cheapest** path chose L samples ago.
5. Drop every path whose bit at that position differs from the output (it has not converged).
6. Subtract the cheapest cost from all costs, so the sum does not grow.

Latency is L samples plus one. The output is a plain 1-bit stream; nothing downstream has to know.

## 2. Selection

Keep the paths in order of cost. Candidates then arrive nearly sorted, and an insertion into a list of at most M entries, rejecting at once anything worse than the
current last entry, is almost linear in M [J10 §9.5]. It replaces our first version's full `qsort` of 2M items. By contrast, the efficient trellis's uniqueness
test costs `M² − M` to `2M² − 2M` comparisons per sample [J10 §8.6.1].

## 3. History length

Janssen measured for M = 32 (SDM2) a worst case of 2400 samples and an average of 400, and recommends 2 to 3 times the average [J10 §9.3].
Ours, M = 16, SDM2, paths dropped per output sample by the convergence check:

| L | 64 | 128 | 256 | 512 | 1024 | 2048 |
| --- | --- | --- | --- | --- | --- | --- |
| dropped | 0.215 | 0.078 | 0.020 | 0.0024 | 0.0001 | 0 |
| SNR (dB) | 111.8 | 112.0 | 111.7 | 112.1 | 111.8 | 112.0 |

SNR does not depend on L at all; a short L only wastes paths. That holds **because of step 5**. Without it a too short L makes the output jump between paths: Harpe heard clicks, and saw a flat noise floor in band that vanished only when L was long enough
(85 to 90 samples at N = 5 and 0 dB SACD). Dropping the unconverged paths was their proposed remedy [Harpe03 ch. 2 §3.5, ch. 5 §1].

**Small inputs need more history.** Harpe's needed length rose from about 75 samples at amplitude 0.5 to 240 at 1e-6 (N = 5), and to 290 at N = 8; they add that no length is safe for every input [fig. 2.19, ch. 5 §1]. Our table was taken at 0.5 only, so we repeated it at 0.5 down to
silence (`scripts/exam15_history.cpp`). The worst case was 1e-7. Paths dropped per sample at 0.5 / at 1e-7:

| L | 512 | 1024 | 2048 | 4096 |
| --- | --- | --- | --- | --- |
| M = 4 | 0 / 0.0009 | 0 / 0.0001 | 0 / 0 | 0 / 0 |
| M = 16 | 0.0026 / 0.0063 | 0.00003 / 0.0009 | 0 / 0.0001 | 0 / 0 |
| M = 32 | 0.015 / 0.0086 | 0.0007 / 0.0033 | 0.00001 / 0.0003 | 0 / 0.00001 |

So **L = 1024 for M ≤ 4, 2048 for M = 16, 4096 for M = 32**; 1024 costs 16 words of 64 bits per path. (Corrected 2026-12-22: we had called 1024 ample up to M = 16. With step 5 in place it is still safe there, it only loses a path now and then.)

## 4. Two savings (our derivation)

- **Superposition.** The loop filter is linear, so the state after symbol `y` is `z(0) + y·b`, with `z(0)` the state advanced with `y = 0` and `b` the filter's
  fixed response to one unit symbol. Run the filter once per path instead of twice, and form `v'` for both symbols by one addition. (Melanson's
  natural-plus-pattern split is the same idea for whole blocks [Mel-US7187312].)
- **Copy only survivors**, and keep the bits as a ring of 64-bit words per path: copying L = 1024 bits is 16 words.

Not done: SIMD across paths. All state is an array over paths, so 4 to 8 lanes should fit (judgement, unmeasured).

## 5. Results (computed here)

**Harmonics.** 1 kHz at 0 dB SACD, DSD64, 2^24 samples, harmonic read from one coherent DFT bin of the whole run (equivalent to
Janssen's coherent averaging). SDM2-like loop:

| M | H3 (dBc) | H5 | H7 | SNR |
| --- | --- | --- | --- | --- |
| 1 | −122.8 | −124.4 | −126.2 | 111.1 |
| 2 | −133.8 | −129.6 | −131.1 | 111.1 |
| 4 | −143.2 | −137.0 | −136.9 | 111.5 |
| 8 | −150.4 | −144.3 | −144.2 | 111.6 |
| 16 | −152.1 | −150.1 | −149.0 | 112.3 |
| 32 | −158.0 | −151.5 | −157.6 | 111.8 |

Janssen reports 29 dB better THD for SDM2 and 24 dB for SDM1 with 32 paths, 20 dB with 8 [J10 §9.4]; we get 35 dB on H3 and 25 dB on H5.
The gain shrinks with harmonic order: at M = 2 our H9 does not improve at all (−133.6 against −133.8 dBc). Harpe saw the same at the 9th and expected the 11th and 13th to get worse for small M [Harpe03 ch. 3 §3.2].
The earlier text of this topic saw only 2 dB because its `measure()` summed 33 noisy FFT bins per harmonic, and that sum was already at −122 dB.
**Correction, 2026-12-22.**

**Stability.** Slow-ramp MSA (1 kHz, 1e-7 per sample):

| loop | M 1 | 2 | 4 | 8 | 16 | 32 |
| --- | --- | --- | --- | --- | --- | --- |
| SDM2-like, DSD64 | 0.70 | 0.73 | 0.80 | 0.83 | 0.86 | 0.88 |
| 7th, H∞ 1.5, DSD64 | 0.54 | 0.58 | 0.64 | 0.73 | 0.77 | 0.79 |
| 7th, H∞ 2.0, DSD64 | 0 | 0 | 0 | 0.14 | 0.41 | 0.51 |
| 7th, corner 200 kHz, DSD256 | 0.78 | 0.78 | 0.83 | 0.84 | 0.87 | 0.88 |

**Noise modulation** in our runs was 2 dB with or without look-ahead; Janssen's 10 dB for the pruned tree was not seen.

**Speed**, one thread, 7th order, L 1024, on a loaded machine, including about 40 ns of measurement code: 120, 259, 630, 1431 ns per sample for
M = 4, 8, 16, 32 (first version: 190, 480, 1150 for M = 4, 8, 16). Stereo DSD256 at M = 4 is about 2.7 cores, at M = 8 about 5.8.

## 6. The cost function is the design

The cost must be the output of the loop filter, i.e. the error weighted by `1/NTF`: the search then minimises the noise where the NTF wants it low.
The `dsd-upsample-rs` project built a tree with the **sum of squared integrator states** as cost. It became more stable, but SINAD fell by 8.5-8.7 dB at
DSD64, 5.8-6.2 dB at DSD128 and 7.3-7.9 dB at DSD256, and it was rejected at 20-33 times the plain loop's cost [dsd-upsample, trellis note]. The authors list the NTF-weighted cost as untried.
Our SNR stays within 1 dB for every M, so the difference is most likely the cost function (judgement: the loops also differ in structure and depth, D = 16 there).
`foo_dsd_trellis` ports SoX-DSD's trellis [foo-trellis, README and header read].

## 7. A second cost: the SA-CD variant

Janssen adds to `v²` the cost of a short FIR **bit predictor**: minus the prediction times the symbol, so predictable bits are cheap. It was made to help SACD's
lossless compression, but because its relative weight is largest when `v` is small, it acts like a dither that fades with level and removes noise modulation
[J10 §10.3, §11.3.3]. Dither whose width shrinks with the input has the same shape by simpler means (`stability-prediction.md` §4).

## 8. Step-back, the cheap relative

Risbo's back-step algorithm runs a plain loop until `|v|` exceeds a bound at time `n`, then flips the output bit at `n − 1`, simulates forward again, and on
failure tries `n − 2`, and so on up to a maximum [Risbo94 §9.3]. It costs nothing while the loop is well, which suits a rare-overload stabiliser. It needs a
history of states. His one example, an 8th-order loop he expected to be unreliable (`A_min` 2.63, `S_min` 5.05): stable for constant inputs up to 0.4, and used heavily (bound 1.065) it cut the tone near fs/2 to −17.7 dB without giving up in-band noise [ex. 9.1].
(Corrected: we had written that it gives no distortion benefit; the thesis does not report distortion.) We did not simulate it. Hawksford's version inverts the bit it steps back to and draws new dither; the source warns that very aggressive shaping keeps it busy [Haw04 §5].

## 9. When it is worth using

At DSD64 look-ahead is the only way to a stable, aggressive loop. At DSD256 and up a low-corner plain loop already has an MSA of 0.85-0.9 and harmonics near
−200 dB, so look-ahead buys nothing measurable at a DAC (judgement). Keep it for offline DSD64/128 work.
