# Look-ahead, trellis and pruned-tree 1-bit modulators

**Summary.** A plain 1-bit modulator decides each bit from the present quantiser input only; a look-ahead
modulator keeps several candidate bit sequences alive, scores each by the energy of its loop-filter output, and
commits a bit only once the best future is known. The idea of trying all bit strings over a block and keeping the best is
McGrath's (patent, priority 1998); the practical line runs from Kato's trellis modulator (2001-2002) through the
Philips/TU Eindhoven work (Harpe, Reefman, Janssen: efficient trellis, pruned tree, pruned tree for SA-CD, 2003-2010)
and Angus's tree and stack algorithms. What look-ahead buys is **stability** (maximum input +33 % with 64 paths,
computed here, matching Janssen's 66 % → 88 %) and therefore the freedom to run **more aggressive NTFs**
(+9 to +19 dB SNR at SACD level for a 7th-order loop, computed here); SNR for a fixed loop filter barely changes, while harmonics fall by tens of dB when read coherently (35 dB on H3 with
32 paths). An implementable description is in `look-ahead-implementation.md`. The cost is 10 to 600 times a plain loop, from 4 to 64 paths (§5).

## Contents
1. The principle: cost function, future input, latency
2. The algorithms: full look-ahead, Kato trellis, efficient trellis, pruned tree, pruned tree for SA-CD, Angus
3. Published results (Janssen 2010)
4. Our reproduction (computed here)
5. Cost
6. Limits, open questions, and what it means for our chain

---

## 1. The principle

Janssen's model [J10 ch. 5]: a loop filter, a "sequence generator" that proposes bit sequences, and a look-ahead
quantiser that scores them. The score is a cost function on the loop-filter output `w` (the plain modulator's
quantiser input); the thesis uses the energy over the look-ahead interval

```
C = Σ_{i=0}^{N-1} w²(i)        accumulated recursively: C(k) = C(k-1) + w²(k)        [J10 eq. 5.1-5.4]
```

and mentions `C = max|w(i)|` as a stability-oriented alternative [J10 eq. 5.5]. A plain 1-bit loop drives `w`
towards zero one step at a time; it cannot see that a locally good bit leads to a bad state later. Look-ahead
evaluates the future consequences and therefore "will reject bit sequences that have a bad match with the input
signal … long before the system reaches instability large error signals will result" [J10 §5.7.1].

The future input is obtained by delaying the signal: latency equals the look-ahead depth [J10 §5.4.2]. For
file conversion (SACD mastering, and our own player for anything but live input) the whole signal is available,
so latency is a buffering question only.

Janssen's linear model of a look-ahead modulator predicts the NTF shape well but the in-band level can be off by
several dB, and the SNR of a trellis modulator with the same loop filter is slightly *lower* than a plain one's
[J10 §7.7]. The gain is elsewhere.

## 2. The algorithms

All pruned algorithms share six steps per output sample [J10 §11.2]: extend every path with both symbols and
compute the cost increments; accumulate; select the survivors; renormalise the costs (subtract the cheapest);
output the symbol that the cheapest path chose `L` samples ago; invalidate paths that have not converged on that
symbol. They differ only in the **selection rule**:

| algorithm | origin | paths | selection | notes |
| --- | --- | --- | --- | --- |
| Full look-ahead (full tree, stack, receding-horizon quantiser) | several [J10 §5.5, §11.1] | 2^(N-1) for depth N | exhaustive | the weakest: lowest SNR, least stability per unit cost [J10 §11.4] |
| Trellis SDM | H. Kato, AES 112 (2002), preprint 5615 [Kato02, read in full]; Accuphase | 2^N, N = trellis order | Viterbi: keep the best path for each pattern of the last N bits | Kato uses a trace-back of 1280 samples and says it must grow with N; N = 10 needed to be effective; "more than three orders of magnitude" the cost of a plain SDM [J10 §7.7] |
| Step-back, bit-flip look-ahead, variable-state step-back pseudo-trellis | Risbo 1993 (step-back with his vector quantiser; the algorithm is in [Risbo94 §9.3]); bit-flipping with look-ahead (two identical SDMs, the second one sample behind, refs [37, 38] of RJ03); "variable state-step-back pseudo-trellis" (ref. [39] of RJ03) [RJ03 §6.2.1, read] | – | when `\|v\|` exceeds a preset bound, step back and flip an earlier bit so the error returns inside the bound | bounds are arbitrary: too tight and no 1-bit code exists, too loose and little is gained; the pseudo-trellis variant reached "the equivalent of 32 bits resolution over 30 kHz bandwidth" with very aggressive shaping, but is hard to do in real-time hardware [RJ03] |
| Efficient Trellis | Harpe, Reefman, Janssen, AES 114 (2003), preprint 5845 [HRJ03, read in full]; Harpe's own report *Trellis-type sigma delta modulators for Super Audio CD applications*, 2003, with the AES paper as app. C [Harpe03] | any M | keep the M cheapest that are unique in their last N bits; cost per sample 2M path updates instead of 2^(N+1), memory M states instead of 2^N | the uniqueness test is Ω(M²) [J10 §11.2]. Measured (5th-order Butterworth, f0 100 kHz, zeros at 11 and 16 kHz, DSD64, 1 kHz): plain SDM stable to amplitude 0.65 of full scale, full trellis N = 10 adds 17 % of full scale; efficient M = 2 reaches 0.72 (11 % more than 0.65, not 11 % of full scale), M = 4 about 0.79, M = 32 matches the full trellis for N ≤ 10 (0.82) and reaches 0.86 at N = 20 [fig. 3.10; runs of 100,000 samples], SINAD at the limit unchanged; at equal compute, efficient N = 8, M = 8 suppresses all harmonics at least 20 dB more than full trellis N = 3 [Harpe03 ch. 2 §3.3, ch. 3 §3.2-3.3]. In exchange for a higher corner: plain 125 kHz, 104.6 dB; M = 8 at 225 kHz, 116.1 dB. The final path is nearly always among the 10 cheapest of 1024 candidates, and 63 % of the time it is the cheapest [HRJ03 fig. 6; values Angus06 table 1] |
| Pruned Tree | Janssen, Reefman (ref. [32] in J10) | any M | keep the M cheapest of 2M, no uniqueness test; one path starts at cost 0, the rest at a large cost, so they diverge from one state | cheapest per path and the most stable [J10 §9.1-9.2, §11.4] |
| Pruned Tree for SA-CD | Janssen [J10 ch. 10] | any M | as pruned tree, with a path cost that adds a bitstream-predictability term | better DST lossless compression (+20 % with 8 paths on music), no noise modulation, best THD per path, ~0.4 dB lower SNR [J10 §11.3] |
| Tree / stack / Fano | J. A. S. Angus, AES 114 (2003, 5825), 115 (2003, 5950), 117 (2004, 6281); JAES 54(6) 2006 [Angus03, full; Angus06, part; the other two abstracts only] | 2^(k−1) filters for depth k; pruned: best N | full tree: score every branch, output the first bit of the best; pruned tree: keep the N best; stack: extend only the best path so far and go back when it is overtaken | a tree needs no trace-back. Harpe's data imply 1.7 nodes, or 3.5 score calculations, per sample for an ideal search; the stack approaches that, but sorting, path handling and a varying load make the pruned tree faster in practice. The trellis's merging test gains nothing, because states rarely merge [Angus06 §10-11]: our reason for leaving it out |
| Step-back (Hawksford, "parametrically controlled pseudo-trellis", "variable state step back") | Hawksford, AES 115 (2003, 5877); JAES 52(6) 2004 [Haw03, abstract; Haw04, read in full] | 1 | normal SDM; at the onset of instability, step back some samples, invert that bit, draw new dither and re-encode | gives stability, not linearity; non-constant throughput [J10 §11.1] |
| Look-ahead in silicon (Cirrus Logic patents, Melanson) | US 7,148,830; 7,187,312; 7,170,434; 7,138,934; 7,196,647 [US 7,187,312 and 7,148,830 read (abstract, background, summary) on Google Patents, Mel-US7187312, Mel-US7148830; others titles only] | | full look-ahead of depth M made cheap by superposition: each candidate's loop-filter response = the input's "natural" response (computed once) minus a "pattern" response that depends only on the candidate bits (precomputed); cost = energy of the loop-filter output; output = leading bit of the cheapest candidate; cites Kato and the Craven/Melanson PWM look-ahead line as the two research threads; US 7,148,830 then prunes the 2^M candidates to P whose pattern response element-wise nearly matches the natural response (depth 8 otherwise needs "256 copies of the delta sigma modulator") | shows look-ahead was productised for SACD-capable chips (from the titles; the other texts were not read) |

**Kato's own results** [Kato02] (5th-order Butterworth NTF, zeros at DC, DSD64): stability grows with N; with a peak gain of 1.5 a plain loop oscillates on white noise at 0 dB SACD, N = 4 holds +3 dB. With the same NTF, N = 1 is up to 5 dB *noisier* than the plain loop and N = 2 about equal; Harpe
and Janssen later found every trellis a little noisier. Tones fall with N, and white noise at −192 dB SACD added to the input was enough to clear them at N = 8 and a gain of 2. Kato also proposes dither in the path comparison instead of the quantiser, which a look-ahead modulator does not have. Janssen describes it as "the first pruned look-ahead sigma-delta modulation algorithm found in
literature" [Janssen and van Roermund 2011 book, ch. 7 summary as indexed].

**Who was first** (added 2026-12-22). Kato was first with the trellis, not with look-ahead:
- **1976:** Uddenfeldt and Zetterberg, "Algorithms for delayed encoding in delta modulation with speech-like signals" [UZ76, not read]. Goodwin et al. say only that it proposed "a related decision criterion" to theirs, which sums the squared error over a future
  horizon, "in a slightly different context" [Goodwin03 §2].
- **1996:** Magrath's thesis predicts one or two bits ahead to steer bit-flipping [M96 §6.5, opening passages read].
- **1998:** McGrath, US 6,373,416 (priority 31 March 1998, granted April 2002) [McG-US6373416, read in full]. Take B input samples, test all 2^B output strings, keep the one whose loop-filter output is smallest, and carry the filter state into the next block. It allows a reduced set of
  candidates (claim 5, without saying how to choose it) and outputs of m bits (claim 3). It has no trellis or path-cost pruning, no stability claim and no measured result. Its worked-out "single sample" form needs no search at all: it is an ordinary loop with a signal transfer function of 1.
- **2001-2002:** Kato's Viterbi search, the first to discard paths by their cost as far as we found.

**Pruned tree, precisely** [J10 §9.2]: parameters M (paths) and L (trace-back depth). Initialise all M filter
states equal, path cost 0 for one path and a large constant for the other M-1 (large enough that during the first
⌈log2 M⌉ cycles the expensive paths always lose). Each cycle: (1) extend each path with -1 and +1 and compute the
2M cost increments; (2) accumulate; (3) keep the M cheapest; (4) subtract the cheapest cost from all; (5) output the
symbol the cheapest path appended L cycles ago; (6) give a large cost to any path that disagrees with that output.
Required history: with M = 32 up to 2400 samples worst case, 400 on average, for the SDM2 loop filter [J10 §9.3]. Small inputs need more: `look-ahead-implementation.md` §3.
Because the paths share their histories, no uniqueness check is needed once the filter is at least second order.

## 3. Published results (Janssen 2010; category (b), simulations by the thesis author)

Loop filters used throughout [J10 app. B]: CIFF, delaying integrators, 2.8224 MHz, Butterworth prototypes:
SDM1 5th order 100 kHz (b = 0.7200, 0.2524, 0.0530, 0.0066, 0.0004); SDM2 = SDM1 plus LDI resonators f = 0.0007,
0.0020 (12 and 20 kHz); SDM3 5th order 140 kHz; SDM4 3rd order 200 kHz.

- **SNR** for a fixed loop filter is almost independent of M and of the algorithm (within 1.5 dB for SDM1, 2 dB
  for SDM2) [J10 §11.3.1].
- **THD**: improves with M; with only 4 paths the SA-CD pruned tree improves THD by 25 dB [J10 §11.4]; trellis
  order 10 improves THD by up to 20 dB [J10 §7.7]. For SDM1 (no resonators) the SFDR cannot improve because it is
  set by the noise at the band edge [J10 §11.3.1].
- **Stability**: maximum stable amplitude 66 % → 88 % for a fifth-order loop [J10 §5.7.1, ref. 32]; +35 % with
  128 paths for SDM2 [J10 §11.4]; trellis order 10 gives +10 to 20 % [J10 §7.7].
- **Peak SNR does not follow MSA**: SDM2's SNR peaks at amplitude 0.7 whatever M, because "the number of bit
  sequences that can describe a signal reduces with the amplitude" [J10 §11.3.2]. Angus counts them: of all 11-bit continuations, 58, 17 and 3 score well at a DC of 0.10, 0.57 and 0.91 [Angus06 §3].
- **The real gain is aggressive noise shaping.** Raising the corner frequency raises SNR until the loop is
  critically stable: about 300 kHz for 5th order, 230 kHz 6th, 200 kHz 7th (observed), matching the corner where
  the first two feed-forward coefficients become equal, or a critically stable linearised loop with effective gain
  0.735 [J10 tables 12.1, 12.5]. Beyond that, look-ahead stabilises the loop to the *same* noise shaping as the
  critical one. Raising order at a fixed 100 kHz corner is better: about +20 dB per order. With 128 paths: 8th
  order, 110 kHz, -6 dB input → 168 dB SNR; 7th order 150 kHz → 163 dB; with 512 paths a 9th-order 110 kHz loop
  reaches **190 dB**, the record in the thesis [J10 §12.4].
- **Noise modulation**: the normal pruned tree has the most (its low-level SNR is about 10 dB better than its
  high-level SNR predicts); the SA-CD pruned tree has none, its predictability cost acting as a signal-dependent
  dither [J10 §11.3.3, ch. 13].
- **Listening**: feed-forward look-ahead modulators gave a "better defined" sound in controlled studio tests with
  audio professionals [J10 §5.7.1]. Category (c)/(d): no protocol, statistics or blinding are reported in the
  passage read.

## 4. Our reproduction (computed here, `scripts/exp5_lookahead.py`)

Our pruned tree follows §2 (cost = Σ v², M survivors of 2M, no uniqueness test, staggered initial costs) with an
unbounded trace-back: the output is the cheapest final path, i.e. the L → ∞ limit of the algorithm. DSD64, 1 kHz
sine, 20 Hz to 20 kHz, `N = 2^19`; MSA by bisection on `2^17` samples with |v| > 100 as the failure criterion.

**SDM2-like loop** (5th order, 100 kHz Butterworth poles, zeros at DC, ±12 kHz, ±20 kHz; max|NTF| 1.43):

| M | 1 (plain) | 2 | 4 | 8 | 16 | 32 | 64 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SNR at A = 0.5 (dB) | 113.5 | 111.2 | 111.5 | 111.5 | 112.1 | 112.3 | 111.8 |
| THD (dB) | -121.9 | -121.7 | -121.5 | -122.2 | -123.4 | -123.6 | -123.5 |
| max stable amplitude | 0.668 | 0.729 | 0.790 | 0.826 | 0.855 | 0.876 | 0.889 |

The stability result reproduces Janssen's numbers closely: 0.668 → 0.889 (+33 %) against his 66 % → 88 % and
+35 % at M = 128. The SNR result reproduces his "SNR insensitive to M". **Corrected 2026-12-22: the THD result reproduces too.** The THD row above is a measurement floor: it sums 33 FFT bins
of noise per harmonic, which already amounts to −122 dB. With each harmonic read from one coherent bin over 2^24 samples, H3 falls from −122.8 to −158.0 dBc
from 1 to 32 paths and H5 by 25 dB, against Janssen's 29 dB of THD [J10 §9.4]. A finite trace-back with the convergence check gives the same SNR for any L from 64 to 4096
(`look-ahead-implementation.md` §3, §5).

**Aggressive 7th-order loops** (Legendre zeros, Butterworth poles):

| loop | M | stable amplitude used | SNR | THD | MSA |
| --- | --- | --- | --- | --- | --- |
| max\|NTF\| 1.5, plain (reference, exp1) | 1 | 0.5 | 143.1 | -151.5 | 0.52 |
| max\|NTF\| 1.7 | 1 | 0.2 | 148.4 | -162.5 | 0.18 |
| max\|NTF\| 1.7 | 8 | 0.5 | 151.4 | -165.8 | 0.58 |
| max\|NTF\| 1.7 | 16 | 0.5 | 152.3 | -166.1 | 0.63 |
| max\|NTF\| 1.7 | 64 | 0.5 | 152.4 | -165.5 | 0.71 |
| max\|NTF\| 2.0 | 1, 2, 4 | unstable even at zero input | | | 0 |
| max\|NTF\| 2.0 | 8 | | | | 0.24 |
| max\|NTF\| 2.0 | 16 | 0.35 | 160.4 | -172.4 | 0.42 |
| max\|NTF\| 2.0 | 64 | 0.5 | 161.9 | -174.6 | 0.55 |

So at the SACD 0 dB level (A = 0.5) look-ahead turns a loop that a plain modulator cannot run at all into one
that delivers **+19 dB** SNR over the best plain 7th-order loop of the same order (max|NTF| 1.5), with 64 paths,
and +9 dB with 16 paths on the milder max|NTF| 1.7 loop. This is Janssen's chapter-12 conclusion reproduced
independently.

**Where the gain stops: Kato and Janssen differ, and our runs side with Janssen** (`scripts/exam12_kato.cpp`). Kato finds that in-band noise stops falling once the NTF's gain at fs/2 reaches 2, "1 bit" [Kato02 tables 2-3]. Janssen puts the best corner of a 5th-order loop at
290 kHz [J10 table 12.5], which is a gain of 2.9. Same filters, noise density at 10 kHz (dB SACD, input white noise at −6 dB SACD) and, last row, SNR for 1 kHz at 0.5:

| gain at fs/2 (corner) | 1.5 (112 kHz) | 2.0 (191) | 2.25 (222) | 2.5 (250) | 3.0 (298) | 3.5 (338) |
| --- | --- | --- | --- | --- | --- | --- |
| Kato, N = 8 | −103.5 | −121.2 | −122.6 | −122.6 | – | – |
| ours, M = 32 | −100.7 | −116.4 | −120.6 | −122.3 | −123.0 | unstable |
| ours, M = 64, SNR | 100.7 | 113.6 | 116.8 | 117.5 | unstable | unstable |

Ours gains another 6 dB above a gain of 2 and flattens near 3. At a gain of 1.5 to 2.25 Kato's figures are 2 to 5 dB lower than ours, which we cannot explain (a difference of unit or of search), so only the shape is compared. Either way the last 6 dB cost most of the stability.

## 5. Cost (computed here, `scripts/exp5b_cost.py`, i9-12900K, one thread, scalar C, no SIMD)

| modulator | ns per output sample | CPU-s per audio-s, stereo DSD64 | DSD256 | DSD1024 |
| --- | --- | --- | --- | --- |
| plain, 5th or 7th order | 11 | 0.06 | 0.25 | 0.98 |
| pruned tree M = 4 | 190 | 1.1 | 4.3 | 17 |
| pruned tree M = 8 | 480 | 2.7 | 11 | 43 |
| pruned tree M = 16 | 1150 | 6.4 | 26 | 102 |
| pruned tree M = 64 | 6200 | 35 | 140 | 560 |

Our pruned tree is naive (a full `qsort` of 2M candidates and a full state copy per survivor each sample); the
selection can be made nearly linear in M [J10 §9.5] and the 2M filter updates vectorise across paths, so 5 to 20×
seemed likely; measured, the first two savings give 1.6 to 1.9× (`look-ahead-implementation.md` §5), and SIMD is still untried. Even so, look-ahead at DSD256 and above costs tens of cores for
real-time use. Note the plain loop at DSD1024 already needs about one core per stereo stream in our scalar code;
this matches the designer of HQPlayer saying that DSD1024 needs high core clock speeds with the regular modulators
(Roon forum, 2025-09-21 [Roon-JL]).

## 6. Limits, open questions, what it means for our chain

Settled (thesis plus our reproduction): look-ahead improves stability substantially and lets an otherwise
unstable, more aggressive NTF run, which is where the SNR gain comes from; the pruned tree is the most efficient of
the published algorithms; full look-ahead and the original trellis are dominated.

Contested or unverified: the audible effect
(only an unblinded studio report).

Open:
- **Does look-ahead matter at DSD256+?** At DSD64 a plain modulator is noise-limited (120 to 160 dB). At DSD256
  with `H∞ = 1.5` a plain 5th-order loop already gives 187 dB in 20 kHz (theory doc §4). The case for look-ahead
  there is not SNR but large-signal behaviour (MSA, recovery, distortion at +3 dB SACD) and lower ultrasonic noise
  for the same in-band SNR. Nobody has published this trade-off at DSD256-1024 (searched: Janssen's thesis is
  DSD64-only; the papers of Kato, Harpe and Angus are DSD64 too).
- **Cost functions other than v².** A weighted cost (in-band error filtered by a psychoacoustic or flat in-band
  weighting) or a max-norm (eq. 5.5) term for stability; the SA-CD predictability cost shows the cost function is
  a design freedom that removes noise modulation.
- **Look-ahead + few-level output** (the DAC accepts DSD but converts with 32 to 128 elements, `dsd-dacs.md`). **Corrected 2026-12-22:** we had called this absent from the literature. McGrath's claims cover m-bit outputs, and Goodwin, Quevedo and McGrath (2003)
  treat any finite set of levels and test 3 to 5 bits [Goodwin03]. Results for 3 or 5 levels at DSD rates we still have not found.
  Expect little from it once overload is avoided: topic 13 repeated the 2003 test and found that its 6 to 9 dB came from the plain shaper overloading at full range. With 2 LSB of headroom the gain fell to about 0.9 dB (`../13-frontier-optimal-reconstruction/frontier-quantisation.md` §3).
  That is the multi-bit counterpart of "stability, not SNR" here. With 3 or 5 levels, 2 LSB of headroom is most or all of the range, so overload control would again be the reason to look ahead (inference).

For our chain, ranked:
1. A plain, well-designed modulator first (this is cheap: 11 ns/sample). Look-ahead is a second step, justified
   only if measurements of the plain loop's large-signal behaviour at DSD256 show a problem.
2. If we do look-ahead, implement the pruned tree with M = 8 to 16, SIMD over paths, partial selection, a finite
   trace-back with the convergence check, and validate against our infinite-trace-back version here.
3. Score paths by the loop filter's output, never by raw state energy: an independent project that did the latter lost 6 to 9 dB of SINAD [dsd-upsample].
