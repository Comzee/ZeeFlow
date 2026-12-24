# Examination of topic 02 (FIR design, very long filters), 2026-12-21

This file records what was found wrong, overstated, unsupported or missing, what was changed, and
what could not be settled. Numbers come from the scripts named; their outputs are in `scripts/out/`.

## 1. Wrong, and corrected

| # | The topic said | Finding | Changed in |
|---|---|---|---|
| 1 | Minimax attenuation rises "about 0.3 dB per doubling of N", so the length law is 2–4 dB conservative at a million taps | False. The depth converges to a limit that is a theorem; designs at N = 401–6,401 sit within 0.5 dB of it. The claim was extrapolated from small N and from Filip's 106k-tap design, whose cutoff is only 13 bins from 0 Hz. The same geometry gives his 201 dB at N = 3,201 | `tap-count-laws.md` §2–3, §7; `optimal-design-methods.md` §3.3 |
| 2 | "The Kaiser window lies on the PCLS frontier" (from runs at 70 and 99 dB, stated without a depth) | True to 0.2–0.6 dB there, 1.3 dB off at 200 dB, 4.6 dB off at 260 dB (N = 199) | `optimal-design-methods.md` §5 |
| 3 | A double-precision design cannot do better than −265 dB; cause "not isolated" | Isolated: the rounding of the sine's argument alone gives the whole −268 dB spike. It is a defect of the usual formula, not of double precision | `design-numerics.md` §2, §6, §8 |
| 4 | The WTA behaves like a Hann window over its whole length; Watts' "half the coefficients equal to sinc" and "12 Hz" are not both reachable (best 19 Hz) | They are: with half the taps fixed at sinc the bound is 6.0 Hz, with three quarters 11.3 Hz. The old limit was that of the tapers tried | `million-tap-class.md` §1, §3 |
| 5 | LP "cannot reach 140–260 dB in double at all" | It reaches 250 dB in two or three passes of iterative refinement | `constrained-and-structured-designs.md` §2 |
| 6 | No window beats the DPSS; Saramäki's window is 0.5–1 % longer than Kaiser | Ultraspherical windows with μ ≈ 0.35–0.44 are shorter than DPSS by 0.1–2.7 %; Saramäki's *is* the Kaiser in the long-filter limit (the difference was a 2-dB parameter grid) | `window-method.md` §3, §4.2–4.3 |
| 7 | Remez "stalls" at D = 14 and 18 | A defect of the script's extremum picker; the quadruple-precision code converges there | `optimal-design-methods.md` §3.4 |
| 8 | The M Scaler's dither is flat TPDF | Gaussian, by the article's own update (found by topic 09) | `million-tap-class.md` §1 |
| 9 | Smaller number errors: C1's variant quoted as 12,219 taps where 12,203 meet the edges; Kaiser and DPSS lengths off by up to about 1 % from the parameter grid; several references to wrong sections | Corrected | `candidates-and-open-questions.md`, `window-method.md` §3–4, README |

One finding of this examination was wrong and was withdrawn: that the closed-form half-band filters of Zahradnik et al. are not
minimax because they fall 6 dB short of the optimum. Evaluating their printed coefficients shows a minimax shape with a scaling that gives 6 dB away
(`tap-count-laws.md` §3, `scripts/zahradnik_check.py`).

## 2. Missing, and added

- **The proofs behind the central law** (Shen & Strang 1999; Eremenko & Yuditskii 2007, 2011), the constant in front, and the exact 6.02-dB distance of the
  Kaiser window; β = πD/2 in place of fitted formulas (Kircheis et al. 2024).
- **A new document, `constrained-and-structured-designs.md`**: eigenfilters, linear programming, Nyquist and time-domain constraints with their computed costs,
  masking and cascades, which specifications are convex.
- **The ultraspherical family**, its closed-form limit and its best member.
- **How to reach a million taps with an optimal design**: a 601-tap equal-ripple design can be stretched to any length at full depth; a relaxed-passband one cannot
  (80–95 dB lost). Candidate C3 had relied on the second and was corrected.
- **Relaxing the passband and returning the input samples exclude each other**: the Nyquist constraint costs 37–40 dB there.
- Candidate C1 specified completely, with what it gives up; the list of statements in the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) that are
  superseded (`window-method.md` §7).
- More than 20 sources newly read, most of them in part (`sources.md` says how much), among them the 1996 PCLS and 1987 eigenfilter primaries, Rabiner 1972, the giant-FFT paper and an October 2026 Watts interview.

## 3. Numbers re-run

| Script | Result |
|---|---|
| `winlaw`, `ringing_returns`, `pggb_check`, `wta_shapes`, `rightsize` | identical to the first run |
| `laws`, `ultra_limit`, `remez_quad`, `pcls_mp` | replace the older fits, grids and double-precision runs; agree where those were valid |
| `albrecht_catalog`, `dpss_big`, `kaiser_mp`, `remez_bary`, `remez_mp`, `pcls`, the full-length Kaiser response | **not re-run**; the Remez and PCLS ones are superseded, the others are quoted as first computed |

`pcls_mp.py` first used an exchange that did not converge at most points; its output was discarded and the solver rewritten (Goldfarb–Idnani) before any number was used.

## 4. Contradictions with other topics

- **Topic 09 on the WTA window:** resolved. A computed bound here and a fit to measured data there agree (flat centre between a half and about 70 %, smooth taper).
- **Topic 04 on "apodizing":** the word is used in two senses; `hqplayer-filters-analysed.md` §1 states which is meant.
- **Topic 04's transition widths** for a WTA-like model run from −0.1 dB, this topic's from −6 dB; both are now tabulated (`million-tap-class.md` §3).

- **Topic 01 on the length law:** agreed after its own examination. Both now name the law as published work, give the Kaiser window's factor of 2, and limit the law to
  linear phase; this topic had left that last condition out in several places. Topic 01's 7 % and 3 % (100 and 200 dB) are 6.5 % and 3.2 % here, the same to rounding. Its 25 %
  saving for minimum phase was checked here: 24 % at 107 and 145 dB (`tap-count-laws.md` §2).

- **Topic 15, two points, both confirmed.** (1) The −318 dB inferred here for a double-precision kernel with an exact sine argument does not hold for a Kaiser window: built here, such kernels
  reach −293 to −298 dB, and a cosine-sum kernel −318 dB. Computing in 80 bits and rounding once gives −329 to −334 dB (`design-numerics.md` §2). (2) A Nyquist-centred variant of C1 with
  6,111 taps, which returns the input samples and leaves images, was missing from the candidates; computed and added as C1N.

- **Added 2026-12-22, Lehto's thesis.** This topic had listed it, unread, as a work on frequency-response masking; it is on piecewise-polynomial impulse responses, a structure missing here. Added to
  `constrained-and-structured-designs.md` §5, which had also said that the FFT beats every structure on operation count: this one equals it, in words of 140–220 bits. The thesis' claim to need fewer multipliers than FRM for wideband filters
  counts complex multiplications as one, and does not hold in real ones. No contradiction with topic 03's resampling kernels.

## 5. Could not be settled

1. Relaxed-passband minimax designs at 10^5–10^6 taps and 260 dB: no published one, not computed here (about ten hours by extrapolation for the 77,000-tap case).
2. Whether the Kaiser window's distance from the PCLS frontier at 200–260 dB depends on N: one length only (199).
3. Why the stretched relaxed-passband design loses depth: the explanation given is an inference.
4. Why topic 15 isolates −314 dB for the Bessel argument at β ≈ 20 and this topic −301 dB at β = 21.3; at β = 36–37 the two agree.
5. The WTA formula and Blackbird's structure (secret), and every audibility claim about length or window (no controlled test exists).
6. The claimed proof that β = πD/2 is asymptotically sharp is unrefereed and was not read beyond its summary; nothing here depends on it.
7. Unobtained sources, none affecting a result: [still to read](../still-to-read.md).
