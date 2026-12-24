# Examination of topic 03 (multirate structures and SRC code)

**Summary.** The topic was examined twice, the second time with a sample
of the first findings: every document was read against the theory,
the source code and fresh measurements; every script was run again; and the converters whose behaviour had been
"rebuilt from the source formulas" were built and measured as real libraries. The computed numbers reproduce. The
main faults were in the statements around them: a wrong gain at the band edge for L-th band filters, a cost law wrong by
one power of the rate, table floors read as physical laws, a general statement on CIC filters that only holds at low input
rates, and a "24-bit transparent" list that left out several designs. Section 1 lists what was wrong, section 2 what was
missing, section 3 what did not reproduce, section 4 contradictions with other topics, section 5 what was changed, and
section 6 what could not be settled.

## Contents
1. Claims that were wrong, over-stated or unsupported
2. Subjects missing or thin; literature and code not cited
3. Numbers re-run
4. Contradictions with other topics
5. What was changed
6. What could not be settled
7. Papers read afterwards

---

## 1. Claims that were wrong, over-stated or unsupported

| # | Where | Claim as written | Finding |
|---|---|---|---|
| 1 | multirate-theory §5 | An L-th band filter's response at fs_in/2 is "about 1/L of the passband" | Wrong for L > 2. At fs_in/2 exactly two shifted copies are in their transition and they are equal by symmetry, so each is 1/2: −6.02 dB for every L |
| 2 | comparison §2 | Half-band designs are "always −6 dB here unless the passband edge is moved down" | Wrong. A linear-phase half-band is −6.02 dB at its own quarter rate whatever its passband edge is; the two-path allpass (power-complementary) half-band is −3.01 dB. The sharp first stages of soxr and r8brain escape because they are not half-bands |
| 3 | multirate-theory §2 | Tap folding "is not available per branch" | Misleading. Branches k and N−1−k (mod L) are time reverses, so their sum and difference are symmetric and antisymmetric filters, both foldable: half the multiplies for the pair |
| 4 | multirate-theory §3 | The 147:160 prototype needs "hundreds of thousands of taps" | Wrong by about ten: ≈ 34,000 taps at 150 dB, ≈ 41,000 at 180 dB for 20 → 22.05 kHz at 7.056 MHz |
| 5 | multirate-theory §1 | ↑L and ↓M commuting for gcd = 1 is why one polyphase loop works | Not the reason. The loop only computes the outputs that are kept; commutation is needed to move *both* rate changers through the filter |
| 6 | multirate-theory §8, README item 7 | A CIC "is never the last stage of a 150 dB+ interpolator" | Only true from a low input rate. From 705.6 kHz upward the images of 0–20 kHz fall by about 31 dB per order |
| 7 | multirate-theory §4, code-libraries §3 | r8brain's third half-band is "designed with a fixed transition that is too narrow" | The opposite: the transition is too *wide* (its stopband covers images of content only up to 14.7 kHz). It is a table choice in the planner, proved here by a one-condition patch, and deliberate according to the change log |
| 8 | fast-convolution §2 | A fixed time span costs ∝ fs_out² when applied directly | Wrong: ∝ fs_out. The document's own §5 shows it (92.5 GF/s at 16×, 1480 at 256×) |
| 9 | fast-convolution summary | "131,072 flops per output, the same at every L" | The flops per *second* are constant for a fixed tap count; per output they fall as 1/L |
| 10 | fast-convolution §2 | "The FFT is 600–1200× cheaper" | Only at 16× and 8×; 150× at 64× and 38× at 256× (OLS, same table) |
| 11 | arbitrary-ratio §4 | Lagrange 5th order at K = 32: −163.7 dB | Numerical-integration artefact; the law of the same table gives ≈ −184 dB |
| 12 | arbitrary-ratio §2 | soxr VHQ's error on irrational ratios is "≈ −177 dB", from the table | Read off the floor of another kernel. Measured here on the real library: −187 to −189 dB |
| 13 | arbitrary-ratio §2 | libsamplerate BEST is limited by "the float floor, not the table" | Not true at arbitrary ratios: the residual is proportional to frequency, the mark of a position error |
| 14 | arbitrary-ratio §6 | AD1890 timing step gives "≈ −92 dB" rms | Arithmetic: 2π·20k·0.346 ns/√12 is −98 dB. The designers' own paper gives −100 dB rms and measures 96 dB at 20 kHz |
| 15 | arbitrary-ratio §2, §6 | AD1890 uses the "nearest" stored phase of 65,536 | Wrong. The designers' paper says a sparse coefficient ROM with linear interpolation supplies the 2^16 phases |
| 16 | arbitrary-ratio §7, README item 6 | "25 fractional bits" for −144 dB | That takes the quantisation step as the rms error. The rms of a uniform step is step/√12, so ≈ 23.6 bits |
| 17 | comparison summary | "Only four open-source designs are 24-bit transparent" | Contradicted by its own table (KFR) and by the measurements here (SSRC, KFR high and perfect) |
| 18 | comparison §1 | soxr at ×16 is "DFT ×2 (sharp) + further stages" | The traced plan is ×4 · ×4 |
| 19 | code-system summary | Android's default is "32–64 taps at 84–98 dB" | Mixes two quality levels; the default (DYN_MED) is the 84 dB one |
| 20 | sources.md | Theory marked "not read" though open copies exist | Several were found and read (section 2) |
| 21 | arbitrary-ratio §2 | The −178 dB table floor is "a kink the polynomial cannot follow" | It is the small step, 1/I₀(β), at the edge of a Kaiser window, and belongs to that kernel only |
| 22 | open-questions §1.4, README | 16 equal partitions as the way to a fast start | Topic 10 measured 4 as the fastest and 16 as 17 % slower than one block; for low latency a non-uniform partition is 3–130 times cheaper than equal blocks |
| 23 | code-system §6 (first version) | Android's mixing loop measured | Only the filter that AOSP's generator produces was measured; the text says so now |

**Checked a second time by hand:** 1, 2, 4, 6, 7, 8, 14 and 16; all stood, 7 with the sign of the cause reversed. For
14 the two published views (a timing step, and the sum of the hold's images) were shown to be the same number.

## 2. Subjects missing or thin; literature and code not cited

| Was missing | Now |
|---|---|
| Multistage design was described, never optimised; nothing beyond 16× | Exhaustive search over ×8 to ×256 at three steepnesses, with real designs measured: multirate-theory §4 |
| Farrow structures: no design from a frequency specification; the transposed form unverified | 60 designed kernels against Lagrange; transposed, modified and Newton forms from papers read: arbitrary-ratio §3 |
| Non-uniform partitioned convolution: named, no cost | Optimal partitions for six latencies, checked against García's published example: fast-convolution §3 |
| Whole-signal ("giant FFT") conversion: absent | fast-convolution §9 |
| Structure for a ratio near one (drifting clocks) | arbitrary-ratio §3 (Chinaev et al.) |
| AD1890 known from its data sheet only | Rewritten from its designers' paper: arbitrary-ratio §6 |
| Eight libraries judged from formulas | Built and measured: code-libraries, code-system, comparison |
| No library measured at a ratio that needs coefficient interpolation | 24 settings at 44,100→47,999: code-libraries §11 |
| libDSP's history | Ten releases compared, 2001 to 2005: code-system §9 |

Literature added: Adams & Kwan 1994, Hentschel & Fettweis 2000, Vesma et al. 1998, Vukotic & Babic 2016, Zeineddine et al. 2021,
Chinaev et al. 2018, Zhu et al., Fettweis 1986, García 2002, Välimäki & Bilbao 2023, Salmi & Välimäki 2026, Laddomada 2007 (read in
full or in part); Ansari & Liu 1983 (abstract). Brückl & Schönle 2026 was an abstract then and has been read since (§7). Levels are in `sources.md`.

## 3. Numbers re-run

All scripts were run again. `twostage_check`, `cost_calc`, `kfr_proto`,
`poly_kernels`, `libdsp_sim`, `r8b_hb_check`, `measure_soxr_vr` and `measure_src` (x16, x2, alias) gave the same output.
- `compute_protos.out` in the tree lacked five rows (PipeWire and rubato) that the script produces; the file was replaced.
- `theory_calc.py` was corrected: Lagrange kernels by quadrature (order 5: −147.8 → −149.2 dB at K = 16 and −163.7 → −185.6 at K = 32;
  the rest unchanged), CIC from higher input rates added, timing steps with their √12. An independent script
  (`farrow_design.py`) gives the same Lagrange values.
- `libdsp_sim` reproduces the real library for the default path (−96.6 and −97.0 dB) but not for the Chebyshev sizes (section 6).
- soxr's 0.006 dB droop at 20 kHz on an irrational ratio was explained by test: it is the default roll-off option.
- The rebuilt prototypes agree with the real libraries to 0.4 dB or better (PipeWire, rubato, KFR, WebRTC).
- The first run of `farrow_design.py` was itself wrong (too few quadrature nodes gave a −7.1 dB floor everywhere); it was
  caught because the Lagrange rows did not match, corrected and run again.

## 4. Contradictions with other topics

| With | Matter | Settled how |
|---|---|---|
| Topic 10 | Flop counts presented as speed: replication "halves" the cost, 16 partitions "cost almost nothing" | Topic 10's measurements win: 36 % less time, 4 partitions fastest, 3–5× slower than counted out of cache. Counts are kept and labelled as counts |
| Topic 02 | Välimäki & Bilbao 2023, not read there | Read here. Topic 02's account of whole-track interpolation agrees with the paper |

No contradiction was found with topic 12 (the decimation direction).

## 5. What was changed

- **README**: items 1, 4–10 rewritten; settled, open and chain lists brought into line.
- **multirate-theory**: §1–§5, §7, §8 corrected; the multistage search and the CIC-by-rate table are new.
- **arbitrary-ratio-and-asrc**: §2 (measured libraries), §3 (structures and designs), §4, §6 (AD1890), §7 corrected or new.
- **fast-convolution-and-staging**: cost laws, topic 10's facts, non-uniform partitions, whole-signal FFT (§9).
- **code-libraries**: real measurements, r8brain's cause and cure, SSRC's profile table, §11 new.
- **code-system-and-voice-resamplers**: PulseAudio's, Android's, SILK's and libDSP's real numbers; libDSP's history.
- **code-soxr-and-sox-rate**: §11, the droop on irrational ratios.
- **comparison**: summary, 12 rows, notes, a column for the steepest open design.
- **scripts**: `measure_real.py`, `multistage_opt.py`, `farrow_design.py`, `nupols_cost.py`, `giant_fft.py`, `asrc_timing.py`,
  `exam_checks.py`, `drivers/BUILD.md`.

## 6. What could not be settled

- The infinitewave plots, and with them any public measurement of Apple's "bats" converter.
- The real speed of a non-uniform convolver at a million taps: counted, not timed.
- The original papers still listed in [still to read](../still-to-read.md). (Franck's thesis has been read since: §7.)
- Whether SSRC's or KFR's steep filters sound different from libsoxr's: not a question for this topic (topic 04, topic 05, topic 13).
- r8brain's downsampling planner has the same table rule as the fault proved here; its effect was measured later (16:1 and 32:1, `code-libraries.md` §3).
- Why libDSP's explicit Chebyshev filters measure −68 and −87 dB on noise where the re-implementation gives −119 dB: a gain mismatch
  was suspected, tested and ruled out.

## 7. Papers read afterwards

**Valenzuela & Constantinides 1983** (2026-12-22, read in full). Every sentence that rested on it:

| Where | Statement | Result |
|---|---|---|
| multirate-theory §6 | Structure, n multiplies per input sample, odd order 2n + 1, closed-form design as in HIIR | Confirmed; printed designs reproduced (`valenzuela_check.out`) |
| multirate-theory §5, comparison §2 | −3.01 dB at the input Nyquist | Confirmed (their eq. 32) |
| multirate-theory §6 | The N-branch form attributed to Renfors & Saramäki alone | Corrected: it is already in this paper |
| multirate-theory §6, README item 7 | "5–6× cheaper" than FIR | Corrected to 4–6×: true at 180 dB, 4.3× at 96 dB; the paper itself has 2.8× at 70 dB |
| multirate-theory §6 | libDSP's IIR filters listed as a use of the structure | **Withdrawn**: they are ordinary recursive filters at the high rate. Missed by the examination above |
| multirate-theory §7 | Low coefficient sensitivity is what the wave-digital form adds | Corrected: the plain allpass structure has it; the wave-digital form adds freedom from limit cycles |
| code-system §4 | SILK's ×2 stages use this structure | Confirmed in the code (two branches of three sections, outputs interleaved) |

New from it: the passband ripple follows from the stopband, the length estimate, the word-length question (float32 coefficients cap
the structure near 142–147 dB, computed here). Two misprints in the paper are recorded.

**Three AES papers** (2026-12-22, all read in full). Checks: `scripts/aes_papers_check.py`.

| Paper | Statement examined | Result |
|---|---|---|
| Brückl & Schönle 2026 | fast-convolution §9: ringing over the whole signal is the giant FFT's "one artefact" | **Corrected**: the plain sinc rings the same; the method's own error is wrap-around only. Confirmed here: the two differ by −126 dB where both miss the tone by −45 to −104 dB |
| | §9: without a taper "the window is a rectangle" | Corrected: it is the bare sinc made periodic, with no window |
| | §9: pad for longer than the taper's response | Holds with a taper only; without one 34 ms to the whole signal length was needed. Table added |
| | §9: rounding floor near −195 dB is not the method's | Consistent: their kernel and FFT forms agree to about 10⁻¹⁴ |
| Gardner 1995 | fast-convolution §3: rule d ≥ 2B − B₀ for a level with one period to compute | Confirmed: his "at least 2M samples into the response", shifted by the allowed delay |
| | §3: "latency" of a plan | Clarified: it is the block's fill time; a fully loaded processor doubles it |
| | §3: doubling costs over twice the optimum (from García) | Confirmed in our cost model: 2.0×, or 1.6× with his reuse of half-size spectra |
| | His "34 log₂ n − 151", 427 multiplications at 128K taps | **Not to be extended to long filters**: his own Table 4 sums to 519 there |
| Beckmann & Stilson 2005 | arbitrary-ratio §6, written from the patent | Confirmed; affiliation corrected, measured figures added; their distortion slopes confirm the 6·(p+1) dB law |

One doubt about Gardner's Table 4, not used above: it seems to count the inverse transform at N points where the overlap-save block of his Fig. 2 needs 2N,
so even 519 may be low (our reading, inference).

**For topics 10 and 11:**
- Topic 10, `partitioned-convolution-engineering.md` §4: its account of Gardner, taken from Battenberg, is confirmed by the paper (sizes double every
  two blocks; each size gets one period of its own to compute). "[Gardner as described there]" can now cite the paper itself.
- Topic 10: true zero delay also needs a direct FIR over the first 2B₀ taps, which that section does not cost: 0.18 GFLOP/s at B₀ = 64 and
  705.6 kHz, 2.9 at B₀ = 1,024.
- Topic 10: a quoted latency should say whether it includes the first level's computing time (one block, or up to two).
- Topic 11: nothing contradicts it. For live room correction, a non-uniform plan with a direct head gives zero added block delay; for offline
  whole-file convolution, the same wrap-around caution as §9 applies: pad by at least the filter's length.

**Franck's thesis, 2011** (2026-12-22). Read: the oversampling-plus-polynomial designs, error measures, evaluation and conclusions (exact
sections in `sources.md`). Skipped: wave field synthesis, most of the review chapter, the derivations of §5.1–§5.3. Checks: `scripts/franck_check.py`.

| Where | Statement | Result |
|---|---|---|
| arbitrary-ratio §3 | Table of designed kernels | **Wrong for several sizes, replaced.** A passband weight in `farrow_design.py` limited them; at his band edge they came out 10 to 28 dB below his complete converters |
| arbitrary-ratio §3 | "The order saturates near half the pieces plus one; Lagrange's M = N − 1 wastes multiplies" | **Withdrawn**, an artefact of the same weight. The degree sets the ceiling and M + 1 pieces reach it, as he finds |
| arbitrary-ratio §3, README 6 | "20–45 dB better than Lagrange"; "15 multiplies" | Corrected to 35–78 dB; the multiplies left out the Horner steps |
| arbitrary-ratio §3 | Only even numbers of pieces tried | Odd numbers added: 5 pieces of degree 4 match 6 |
| arbitrary-ratio §5 | The hybrid is "cost-optimal" | Corrected: only with a designed kernel and few outputs per input. The split at 24-bit grade is counted here, outside his range |
| arbitrary-ratio §4 | A B-spline needs its own prefilter | Corrected: the oversampling filter can carry the correction |
| arbitrary-ratio §3–§4 | Lagrange figures, 6·(order + 1) dB per doubling | Stand |

The kernel figures here are for the kernel alone. They exceed his complete converters by 1 to 18 dB, which is expected (his fixed stages are finite), and were not
confirmed by building a whole converter. The cost split counts multiplications only.

**Reports from forums and trackers** (2026-12-22), each checked on the code before use (`scripts/lists_check.py`):

| Where | Report | Result |
|---|---|---|
| code-soxr §9 | libsoxr's 16-bit dither fails with a 32-bit `unsigned long` | **Confirmed** by compiling its own routine at both widths. New here. No measurement of this topic is affected |
| code-soxr §9, arbitrary-ratio §6 | The rates given at creation set the largest ratio in variable-rate mode | Confirmed in the code and by test: clicks when created at 1:1 and drifting about 1. A one-way rise did not click |
| code-libraries §2 | FASTEST's 0.484 is wrong | Confirmed: 1.605 from the shipped table. The script error does **not** explain it, contrary to a first guess |
| code-libraries §3 | r8brain versions, the author's 218 dB | Version stated (7.7 throughout); the ×16 finding stands |
| code-libraries §6 | FFmpeg's defaults date from 2017 | Stated; it matters for interpolated ratios only |
