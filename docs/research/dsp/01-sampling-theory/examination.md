# Examination of topic 01 (sampling and reconstruction theory)

**Summary.** The topic is sound where it states classical theorems and reproduces to the digit where it computes. The
second check found eighteen errors or over-statements, none of which reverses a recommendation. The most important: the
"derived here" minimax law is a published theorem, the alias level in the top band of a CD file was quoted for one ADC
type as if it were general, and several numbers were wrong (by up to a factor of 16, in one side remark). Three subjects were too thin for
a thesis and now have their own treatment. Agreement with topic 13 is complete once its conditions are stated.

*Checked 2026-12-21. Section numbers refer to the corrected pages.*

## Contents
1. Wrong
2. Over-stated or unsupported
3. Missing or thin, and important uncited work
4. Reproducing the numbers, and their sensitivity
5. Theorems: conditions and citations
6. Agreement and contradiction with other topics
7. What was changed
8. What could not be settled
9. Addendum: Lipshitz and Vanderkooy 2004, and notes for topic 06
10. Addendum: Higgins 1985, the unread sections
11. Addendum: Brown 1967, and the theses of Wei and Leow

---

## 1. Wrong (all corrected in place, each with a note)

| # | Where | It said | It is |
|---|---|---|---|
| 1 | error-bounds §2.2, README 6 | the 1962 self-truncating series has "74 % of the optimal exponent" | the published *bound* has 1/e = 37 % (the page used D = qN; its own definition gives D = 2qN). The kernel itself, computed, runs at about 74 %: right number, wrong object |
| 2 | error-bounds §4 | noise density at 705.6k is 1/16 of the input's | unchanged in band; the band above is empty |
| 3 | error-bounds §5.3, §7, README 7 | white-jitter gain 12.4-12.5 dB | 12.0 dB = 10 log₁₀ 16; the in-band share at 705.6k was read as the gain |
| 4 | error-bounds §7 | 0.6 extra D per 10 dB | 0.73 |
| 5 | error-bounds §2.1 | "no rate in PW alone", next to a quoted 1/√N rate | uniform 1/√N on a fixed interval, no rate uniform in t. Derivation added |
| 6 | error-bounds §2.1 | Tsybakov-Iakovlev with E the energy | dimensionally wrong as Jerri prints it; E must be the ℓ² norm of the samples (derived) |
| 7 | generalised-sampling §2, README 10 | interleaving noise gain ≈ 0.9/u | rms gain 1/sin(πu/2) ≈ 0.64/u; 0.9/u is the worst direction. At u = 0.01: 36 dB, not 39 |
| 8 | time-frequency-limits, README 3 | distance of Parks-McClellan from the limit 0-1.3 dB in one place, 0-1.8 dB in two | the table had 2.4 dB. 2.0 dB of that was bookkeeping (N for N − 1, and a tap pair that does nothing); done properly the optimum is on the theorem within 0.5 dB |
| 9 | time-frequency-limits §2 | the polynomial theorem without its degree | it is for degree ≤ 2m + 1 |

## 2. Over-stated or unsupported

10. **"Derived here" for δ ≈ e^{−πD/2}/(π√D).** Shen and Strang published the exponent and the √ term for any band edge in
    1999, from Fuchs' theorem, and Eremenko-Yuditskii the constant (2007 symmetric, 2011 general). The topic had read
    the 2007 paper, called its own rescaling heuristic for an isolated edge, and noted that the discrete statement was
    "not rescaled". It is now (§2.1): the law is a theorem, not a heuristic, and not new.
11. **"13-16 dB" of alias in 20-22.05 kHz.** True for a classic half-band decimator and a source falling 0-24 dB per octave.
    For the asymmetric filters of several current chips it is 4.5-8.4 dB. See §4.
12. **"A Wiener gain buys 0.5-0.7 dB."** One ADC, three slopes. Over five ADC filters and four slopes: 0.4-1.8 dB, one case at 3.4 dB. The
    conclusion (not worth building) stands.
13. **"Nothing with 25 % oversampling"** for a displaced sample was not computed by the script cited. It is ×2.1 in
    worst-case noise, bounded by √(R/(R − 1)) even if the sample is lost.
14. **Derivative sampling "well conditioned" because the determinant is constant** is not an argument. The noise power gain
    is 2/3 + 2/(π²κ²): 1.25 dB at equal SNR. The neighbouring case (value and derivative interlaced) is ill-posed
    (Cheung-Marks 1985), which the determinant does reveal.
15. **No 1/R² for dithered audio** was argued by analogy with a Gaussian channel. It is now a proof: Fisher
    information 4 to 6 per LSB² for TPDF dither, so at most 1.76 dB, on average 0.57 dB, better than averaging.
16. **Beurling's converse** was stated without "for a single interval"; it fails for multiband spectra.
17. **Monte Carlo ratios below 1** in the timing test were partly blamed on non-Gaussian noise. A least-squares estimator cannot
    exploit that; the deviations are 1.3 and 1.6 standard errors, i.e. chance.
18. **"No design trick beats (M)"** holds only when the passband target is a pure delay. For a magnitude-only specification a
    minimum-phase filter needs up to 25 % fewer taps (derived in time-frequency-limits §2.1; the formula reproduces topic 04's
    four measured designs, 17-21 % shorter, within 0.02 in the length ratio).

Small repairs: a duplicated passage on true peak was replaced by the inequality that proves both of its numbers; the bandpass
page's two statements about its MQA sources were reconciled.

## 3. Missing or thin, and important uncited work

- **Finite rate of innovation** had three paragraphs, no noise theory, and "ρ = 2W for a bandlimited signal" without
  the word asymptotic. Now [finite-rate-of-innovation.md](finite-rate-of-innovation.md). Uncited before: Blu et al. 2008, Ben-Haim-Michaeli-Eldar 2010,
  Wei-Dragotti's breakdown formula (via Leung et al. 2022; the derivation since read, §11).
- **Signals that are not bandlimited** were treated only as aliasing error. The whole optimal-reconstruction literature between
  Unser-Aldroubi 1994 and topic 13 was absent. Now [sampling-without-bandlimiting.md](sampling-without-bandlimiting.md). Uncited before: Eldar-Michaeli
  2009, Eldar-Unser 2006, Ramani et al. 2008, Unser-Zerubia 1997/1998, Adcock-Hansen 2012, and the random-process
  theorem (Balakrishnan, Lloyd; via Draščić).
- **Noise amplification of generalised sampling**: Cheung-Marks 1985, Seidner-Feder 2000 and Marks 1983 (lost samples) were
  uncited; the formulas are now in generalised-sampling §2 and §4.
- **Equiripple asymptotics**: Shen-Strang 1999, Eremenko-Yuditskii 2011, Fuchs, Fuchs-Kaiser-Landau (item 10).
- **Boche-Mönich** was second-hand; the 2015 paper is now read, and adds that oversampling does not rescue *systems* on PW¹.

## 4. Reproducing the numbers, and their sensitivity

All thirteen original scripts were re-run. **Every number is identical** to the saved output; the only differences are
the time-and-memory lines at the end of some files.

**Sensitivity of the headline figures** (`scripts/exam_adc_sensitivity.py`, six decimators × four source slopes):

| Figure | Depends on the source slope (0 to −96 dB/oct) | Depends on the ADC corners | Depends on the design method |
|---|---|---|---|
| alias/true in 20-22.05k | about 10-11 dB | about 9 dB between half-band and .47/.58 | at most 0.1 dB |
| Wiener over pass-through | 0.4 → 1.8 dB for the half-band | 0.4-1.7 dB at slope 0 | at most 0.1 dB |
| pass-through over "cut at 20k" | 11 → 19 dB for the half-band | 4.6 dB for .47/.58 at slope 0 | at most 0.1 dB |

For a file from a sharp sample-rate converter none of these figures applies: there is no alias, only droop.

**Other main numbers** checked by an independent formula or a second script: timing bound (equal to Blu et al.'s one-Dirac
formula), minimax law (theorem, Remez), Yao-Thomas constant (attained), interleaving gains (closed form equals the
matrix computation to four digits), two-click bounds (hand-evaluated closed forms equal the script at 3 µs), the
Karnik bound, the plunge counts, capacity, aperture and BS.1770 figures (by hand).

## 5. Theorems: conditions and citations

| Theorem | Conditions stated? | Citation |
|---|---|---|
| Whittaker-Kotel'nikov-Shannon, converse | yes, on PW; edge cases listed | Kotel'nikov and Shannon read; Whittaker 1915 via Higgins and Meijering |
| Pointwise/peak convergence on PW¹ | was second-hand | Boche-Mönich 2015, now read |
| Papoulis' expansion | invertibility yes, stability was missing (added, G2) | original paywalled; exact statement via Cheung-Marks, Seidner-Feder, Marks |
| Landau density | yes, with the log r slack | read |
| Beurling, Kadec | the first corrected (item 16) | via Aldroubi-Gröchenig, Zwaan |
| Consistent sampling (Unser-Aldroubi) | direct-sum condition and angle now stated | read in part |
| FRI (Vetterli et al.) | now with rank and sample-count conditions | read in part |
| Minimax and Wiener (Eldar) | was absent | Eldar-Michaeli read nearly in full |
| Brown's alias bound | yes, sharpness included; bandpass constant corrected (§11) | read in full |

## 6. Agreement and contradiction with other topics

**Topic 13, the Wiener result.** Agreed, after conditions. The bound 10·log₁₀(1 + α) per cell holds (i) against *droop-corrected*
pass-through, not plain pass-through, and (ii) for uncorrelated true and folded content, i.e. stationary sources. This
examination and topic 13's own reached both conditions independently, and topic 13's current text states them.
Topic 01's page quoted the bound without them, and said "any linear estimator, even with oracle knowledge" and "the only route is
nonlinear"; all corrected in `research-front.md` Idea 1 after topic 13's final report. A linear but *time-varying* estimator
that knows the timing of a 1 ms burst gains 19 dB over 1/H (topic 13, computed; an upper bound). I checked the identity
and the correlated formula by hand: 0.2 dB at ρ = 0, 8.8 dB at ρ = 0.9 for α = −13 dB. The burst table was not re-run here. Topic 13's figure "0.2 dB at α = −13 dB" is a per-cell value and
not comparable with topic 01's band average (1.6 dB over 1/H for the same filter); topic 13 now says so too.

**Topic 13, "H∞ = Wiener".** Agreed. I re-derived the alias-family argument: without a delay limit and with a free analogue output
stage the Wiener filter attains the H∞ floor for any weighting. It is a published result (Meinsma and Mirkin 2010), not topic
13's or mine. It is false in general for a fixed hold. Topic 01 now shows the
parallel statement in the minimax setting (Eldar-Michaeli eqs. 28-29 and 41-42), which has the same condition.

**Topic 12, the alias level.** Compatible, different integration band: 9-19 dB below over 19-22.05 kHz there, 4.5-24 dB over
20-22.05 kHz here. One real difference remains: for the Cirrus corners the two topics' equiripple models differ by 1 dB
at fs/2 (−1.7 there, −0.7 here), because the data sheet fixes corners and not the shape between them.

**Topic 02, the length law.** Agreed within 1 dB. Both topics lacked Shen-Strang; topic 02 has since added it.

**Topic 04, minimum phase.** Topic 01's "no design trick" contradicted topic 04's measured 20 % saving; resolved (item 18).

## 7. What was changed

- New: `finite-rate-of-innovation.md`, `sampling-without-bandlimiting.md`, this file, six scripts `scripts/exam_*.py` with outputs.
- Extended: `time-frequency-limits.md` §2.1 (the theorems, the Kaiser factor of 2, checks); `generalised-sampling.md` §2 (noise
  gains), §4 (displaced and lost samples), §7 (the dither proof); `error-bounds.md` §2.1-2.2 (two derivations, a table).
- Corrected: every item of §1-2, in the deep doc, in `research-front.md` and in the README. No finding was deleted; superseded
  figures are named where they stood.
- `sources.md`: 17 sources added, read levels updated.

## 8. What could not be settled

1. **What real 44.1k catalogues contain in 20-22.05 kHz.** All alias figures are models of data-sheet corners. It needs
   recordings with a known converter.
2. **The minimax law for unequal pass- and stopband ripple.** No theorem with a constant was found; topic 02's measurements are the
   only evidence.
3. **The exact asymptotic rate of the 1962 kernel.** 74 % is a fit over D = 8-20.
4. **Originals not read**: Papoulis 1977, Yen 1956, Kohlenberg 1953, Kadec 1964, Helms-Thomas 1962,
   Balakrishnan 1957, Lloyd 1959, Dragotti et al. 2007, Wei-Dragotti 2015. Every statement used is quoted from a read
   paper that restates it; priority and wording rest on those.
5. **Duffin-Schaeffer's comparison theorem** behind the true-peak bound is quoted as standard, without a source read.
6. **Whether any of this is audible** is topic 05's question, and no result here answers it.

## 9. Addendum: Lipshitz and Vanderkooy, "Pulse-Code Modulation: An Overview" (JAES 52(3):200-215, 2004)

Read in full on 2026-12-22. **It contradicts no result of this topic.** It is a tutorial without proofs, so it replaces
second-hand *statements*, not derivations.

- **Cited first-hand now:** time resolution between samples ([beyond-bandlimited.md](beyond-bandlimited.md) §4), where the topic leaned on a
  video and blog articles; the character of the TPDF-dithered error (`generalised-sampling.md` §7, `oversampling-and-reconstruction.md` §6).
- **Corrected:** `oversampling-and-reconstruction.md` §6 called the dithered error "signal-independent". It is uncorrelated, with constant
  power and a white spectrum, but not independent, as the paper says and as this topic's own Fisher-information result requires.
- **Condition added:** the timing bound with a fixed noise power assumes proper dither. An undithered small signal has a
  correlated error, and the bound does not apply.
- **Reconciled:** the paper's "infinitely fine" time resolution is the noiseless limit; the topic's picosecond figures are the same
  statement with the dither noise put in.
- **Agrees, nothing to change:** the band-limit condition (strictly below fs/2), hold droop of 3.9 dB at fs/2, total error q²/4.
- **Settled with Higgins 1985 (§10):** "the sampling theorem was actually first published by Whittaker as early as 1915" is right for the
  cardinal series with its band limit, not for the whole theorem ([classical-theorem.md](classical-theorem.md) §4).

### For topic 06

Page numbers are the journal's. Arithmetic marked "checked" was redone by hand.

1. **Dither width is not adjustable** (p. 211): only TPDF of 2 LSB peak to peak gives zero distortion *and* zero noise modulation; a
   narrower one gives neither. A primary to cite against half-width dithers. RPDF of 1 LSB removes the
   distortion but not the modulation; RPDF whose width is not a whole number of LSBs removes neither.
2. **"Lowest power dither"** (p. 207): they give TPDF as the lowest-power dither with zero mean error and constant error
   power. Topic 06's note of a dither 1.25 dB cheaper for dropping exactly one bit does not contradict this, since that one
   leaves a DC offset and serves a discrete input; the condition is worth stating beside it.
3. **Gaussian noise of ½ LSB rms** (p. 210), e.g. an ADC's thermal noise, is "about 1.25 dB" noisier than TPDF and not a perfect
   linearisation. Checked: (1/4 + 1/12)/(1/4) = 1.25 dB; it matches topic 06's σ = 0.5 row (4.0 × Δ²/12).
4. **The Gerzon-Craven theorem, with minimum phase as the optimum** (pp. 211-212), stated in a journal paper by dither
   specialists: a better second-hand source than a thesis while the 1989 preprint is missing.
5. **A worked fully dithered 8-bit shaper at 176.4 kHz** (pp. 212-213, twelfth order): 120.4 dB SNR to 20 kHz in simulation, with
   dither and shaped noise taking about 70 of the 256 levels, though TPDF alone needs 2. The idealised version (−72 dB in a quarter of the band,
   +24 dB in the rest) has a noise power gain of 22.75 dB and a wide-band SNR of 19.3 dB (checked). A published test case for topic 06's
   headroom and total-noise figures.
6. **The 1-bit comparison** (p. 213): the DSD-rate design takes only 0.17 LSB peak-to-peak RPDF dither, 1/69 of the TPDF power
   (checked), would need eight levels for full TPDF, and has 28 dB more total noise than the 8-bit one. From their preprint 5395, which topics 06 and 07 already read.
7. **Where to shape in a chain** (p. 214, their judgement): use a word length that needs no shaping at any intermediate step, and
   shape only the final reduction.

## 10. Addendum: Higgins 1985, the unread sections

Read 2026-12-22: the introduction, §2.5
(Poisson, aliasing), §3.1-3.2 (bases), and the conclusion; §1 was re-read against the history table. Three corrections:

1. **Borel 1897 did make a band-limited statement**: the determination half of the theorem. The table in `classical-theorem.md` §4 denied it.
   The Whittaker 1915 credit is settled there too, and Whipple's unpublished 1910 manuscript is added.
2. **Jerri 1977 did not repeat the Cauchy attribution**; he only reported that "some" make it (same section).
3. **Brown's alias bound** is attained by particular signals, not by every signal as `error-bounds.md` §3.1 implied. The extremal example is
   now given there; it was checked by hand (peak 2, bound 2).

No truncation bound comes from this paper: it only points to Landau and Pollak's result that prolate expansions truncate better. Its
definition of stable sampling is Landau's, which the topic already takes from Landau 1967 itself.

## 11. Addendum: Brown 1967, and the theses of Wei and Leow

Read on 2026-12-22. Two errors of this topic came out, one of them made in this examination.

1. **Brown 1967 (in full): the bandpass aliasing bound has the same constant as the low-pass one, 1/π**, not twice it. `error-bounds.md` §3.1 had
   the factor from Jerri 1977 eq. 187, which prints 2 where Brown has 1/π. Theorem 1 and its extremal example stand as quoted.
   Two slips in the paper itself, neither touching the bounds for real signals, are noted there; the wider statement for complex signals is my derivation, not Brown's.
2. **Wei's thesis: "our estimator gives up 15 dB early" was wrong, and it was my error.** The threshold formula counts noise on the moments; I had compared it with the
   peak-to-noise ratio of the samples, 25.6 dB higher in that set-up. Put right, the formula accounts for every cell of the simulated table in
   `finite-rate-of-innovation.md` §7. It also gives a number the topic lacked: at 16 bits and −20 dBFS the usual algorithm is safe down to 1.4 µs, against
   0.78 µs for the Cramér-Rao bound (README item 8 now gives both). The arithmetic was done by hand; no simulation was re-run.
3. **Leow's thesis:** confirms Yen's priority for recurrent nonuniform sampling and for finitely many moved samples. No claim changed.

Not read: the 1968 erratum to Brown (known through a project that read it), and the journal papers behind Wei's thesis.
