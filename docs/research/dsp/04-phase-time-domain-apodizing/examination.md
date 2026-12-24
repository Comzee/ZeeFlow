# Examination of topic 04 (phase, time domain, apodizing)

Second reading, 2026-12-21. Written as the work went on; the closing sections say what was changed and what stays open.

## 1. Claims found wrong

| # | Where | Claim | Why it is wrong |
|---|---|---|---|
| E1 | `phase-and-minimum-phase.md` §6, table and text | SoX `-p` blends with `p = phase/100`; "0.25 (SoX `-I`)" | SoX's source has `phase1 = phase/50`: 50 is linear, 100 is maximum phase, and `-I` (25) is a blend of **0.5** (read again in `effects_i_dsp.c`; the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) and topic 03 have it right) |
| E2 | same doc §2, §7 | the band-edge delay peak of a minimum-phase low-pass comes from "transition-band zeros very close to the circle" | an FIR low-pass has no zeros in its transition band, and by the doc's own formula a zero inside the circle gives *negative* delay near its angle. The cause is the gain-phase (Hilbert) relation: delay is the slope of the phase that a steep magnitude fall forces |
| E3 | same doc §2 | delay of an outside zero "tends to 1 far from θ" | the formula gives `r/(1+r)`, about 1/2 near the circle |
| E4 | same doc §5 | "a given length-M budget yields half the dB", offered as the reason chip minimum-phase filters have less attenuation | contradicts the doc's own result that the optimal minimum-phase filter is *shorter* for the same specification |
| E5 | `ringing-and-gibbs.md` §2 | k continuous derivatives give a tail `t^-(k+1)` | the exponent is k+2 (the doc's own table: a ramp, k = 0, falls as t^-2) |
| E6 | same doc §2, §9 | Parks-McClellan designs have corners and "long algebraic tails" | an equiripple FIR's response is a trigonometric polynomial with no corners. Computed: with equal ripple its tail equals a Kaiser filter's to 1-7 dB and carries one tone; only isolated end taps differ |
| E7 | same doc §4, README 1 | "only" non-negative kernels have no step overshoot | non-negativity is the condition for no overshoot on *every* bounded input; for a step alone it is sufficient, not necessary |
| E8 | same doc §5, §9, `decision-framework.md` §3 | a single-sample impulse is "the worst case" | it is the flat-spectrum case; a transient whose spectrum rises toward the band edge rings more relative to its peak |
| E9 | `apodizing.md` §7, README 10 | HQPlayer's "apodizing" means "full attenuation by the source Nyquist" | ext2-xl and gauss-xl are at least 150 dB down at 22.05 kHz (measured from outside) and the manual marks them N |
| E11 | `dac-chip-filter-menus.md` §1-3, `slow-short-and-nos.md` §2 | AKM's "slow" filter is "minimum-phase-like" because its delay is short (6.5/fs) | a linear-phase filter with that very wide transition is itself that short; delay alone does not show phase |
| E12 | `passband-ripple-echoes.md` §4 | ESS's apodizing preset is "by its own specification the worst for passband echoes" | 0.075 dB at the band edge can be droop, not ripple, and droop makes no distant echo |
| E13 | `apodizing.md` §1 | ripple echoes "disappeared with modern filters" | contradicted by the topic's own `passband-ripple-echoes.md` |
| E14 | `gaussian-and-time-frequency-optimal.md` §2 | dCS Filter 5 "is a true Gaussian magnitude" | three points, none deeper than −6.5 dB; a cubic B-spline fits as well (−6.59 dB at 40 kHz against −6.40 for the Gaussian and −6.5 measured) |
| E15 | `gaussian-and-time-frequency-optimal.md` §3 | DPSS energies at NW ≥ 6, "Kaiser within 2 dB", "Gaussian 30-60 dB worse" | the numbers sat on a double-precision floor (1 − λ). Recomputed: −149, −203, −257 dB; Kaiser within 2-4 dB; Gaussian 34-112 dB worse |
| E17 | same doc §6 | the minimum-phase post-ring is "longer than the linear-phase ring on both sides together" | only above −60 dB (2.23 against 2.06 ms); above −100 dB it is shorter (3.03 against 3.36) |
| E18 | `commercial-filter-philosophies.md` §10 | "No design escapes the line" | true for fixed linear filters only; now backed by a computed constant, with the signal-switched designs named as exceptions |
| E19 | `slow-short-and-nos.md` §4 | a band limit limits how precisely a transient can be *placed* | it limits how sharp it is, not its timing |
| E20 | `ringing-and-gibbs.md` §8 | the 21 kHz ring exists "only where the recording has energy within ±5 Hz" | the relevant band is about 1/t wide at lag t: ±500 Hz at 1 ms |

## 2. Contradictions with other topics

- **Topic 05.** Ripple echoes of long windowed sincs: −160 dB here, −120 dB there. **Both were probe floors, neither was
  false as a bound.** With a probe exactly zero above its edge (`echo_levels.py`), topic 05's LONG filter (Kaiser β = 14, 32,767 taps) has echoes at −185 dB, 46 ms
  out. Its printed −143.6 dB at ±0.19 ms is the −140 dB leakage of its Chebyshev probe. Its SHORT filter is −114 to −118 dB by the new
  probe against −124.9 printed (different probe spectrum). To correct there: the
  LONG figure, and "below −120 dB in long windowed-sinc ones" → "by window and length".
  **Settled (2026-12-21): topic 05 confirms our levels.** Its rewritten script and ours, written separately, agree within 4 dB: LONG −186 dB
  there, −185 to −188 here; SHORT −116 and −114 to −118.
  **One sentence in topic 05's settlement is wrong:** "the level is set by the window, not the length". We had written the same, now corrected (E26). See the
  length table in `passband-ripple-echoes.md` §3a. To correct in topic 05: `filter-phase-and-ringing-audibility.md` §6 and its `examination.md` §4.
- **Topic 02.** Gaussian/Kaiser length ratio 1.85 there, 1.45-1.6 here: two definitions of the transition; both are now stated and computed.
- **Topic 12.** Its ADC document was searched for conflicts (half-band aliasing, minimum-phase decimators), not read in full; none was found.

## 3. "Computed here" numbers

All ten original scripts were re-run in a scratch copy: **every output is identical** to the stored `.out` files. The
errors above were in labels, interpretation or method (E1, E15), not in reproducibility. The one printed label that was wrong (`phase_groupdelay.py`, "SoX -p 100p") now reads "SoX -p 50p", in the script and in its stored output; no number changed.

## 4. What was missing, and was added

- The exact cost of "no overshoot" (Boas-Kac bound, checked by linear programming) and the least overshoot for a given passband (`ringing-and-gibbs.md` §4).
- The length ratio of minimum- to linear-phase filters in closed form, and the lift that cuts the cepstral FFT (`phase-and-minimum-phase.md` §5).
- A test of which chip presets cannot be linear phase, and a measurement of AKM's (`dac-chip-filter-menus.md` §3a).
- Why NOS image intermodulation is exactly aliasing at the source rate (`slow-short-and-nos.md` §3).
- Sources not cited before: Pflaumer's 1999 alias-correction patent (an earlier 44.1k apodizer), Meitner's 1992 patent, the PMD200
  datasheet, Olivier & Barnard 2023, Kolountzakis & Révész 2006 / Boas & Kac 1945, Mori & Aikawa 2004, nihtila 2019.

## 5. Changed files

Every document of the folder was edited, `sources.md` included. New scripts, each with its `.out`: `echo_levels.py`,
`chip_phase_bound.py`, `overshoot_bounds.py`, `minphase_lift.py`, `tail_and_shape.py`.

## 6. Not settled

1. **Low-delay design is still thin.** The methods are named and cited; no low-delay filter was designed or compared here. (Done since, §11.)
2. **Literature not reached or not searched:** Craven 2003/2004, Lagadec-Stockham, Orchard-Willson, Rabiner 1972, Story 1997 ([still to read](../still-to-read.md));
   Melchior 2019 (AES site). Wilkinson 1991 and METEOR are known only through Dunn. No video search was made in this pass.
3. **Apod counter:** its rule is not published.
4. **ESS's 0.075 dB:** ripple or droop cannot be told from the datasheet; an impulse capture of that preset would settle it.
5. **How much energy real recordings have near Nyquist**: a measurement to make. It decides how much of this topic matters in practice. (Done since, §10.)

---

# Second examination (2026-12-21)

## 7. The first examination, re-verified

- Scripts re-run in a scratch copy: `echo_levels`, `minphase_lift`, `chip_phase_bound`, `tail_and_shape`, `overshoot_bounds`. All identical.
- Quotations checked against the sources: Purifi's figures (−114, −86, −96, −103, −73 dB; SM5842 −130 dB), Dunn's table and Lagadec account, dCS's 904 (20 dB, ~100 taps),
  the manual's Apod column.

## 8. Further claims found wrong or unsupported

| # | Where | Claim | Why it is wrong |
|---|---|---|---|
| E21 | `apodizing.md` §4 point 1, README 6 | "a half-band ADC leaves almost nothing in the samples", so an apodizer "has nothing to remove" | the script's click always sat exactly on a sampling instant, the one position where a half-band filter's samples are a near-delta; see `click_position.out` |
| E22 | `apodizing.md` §7 | HQPlayer's ½ group has "an early corner but a wide transition" | poly-sinc-xtr is ½ with its −3 dB point at 21.72 kHz, close to the N-marked xl filters |
| E23 | `passband-ripple-echoes.md` §7, README ranked 7 | adopt the 9-tap 140 dB Chebyshev pulse, target −140 dB | the probe's own leakage is −140 dB (the first examination found this in §3a and left the recommendation standing) |
| E25 | `ringing-and-gibbs.md` §5 | a 20 kHz burst rings longer than a single sample, 2.45 against 1.76 ms | true, but about 0.2 ms of it is the burst's own length; now said |
| E26 | `passband-ripple-echoes.md` §3a | "Tap count sets only *when* the echo comes" | with the window fixed the echo falls 6, 12 or 18 dB per doubling of length (Kaiser, Lanczos, Hann; `echo_length.py`) |

**Follow-up on E26 (three points raised by topic 05), settled in `passband-ripple-echoes.md` §3a, script rewritten:**
1. *The split of SHORT to LONG* is order-dependent: 27-32 dB length, 37-42 dB window. Our single figures (27 and 42) were one order only.
2. *Where 6 dB per doubling starts* (Kaiser): about 1,200 taps at β = 9, 2,400 at β = 14, as N > β²·fs/(2πΔf) predicts (900 and 2,200). The 1 dB step the wrong way from 601 to
   1,201 taps was mostly our choice of lengths: the last tap moved from a crest of the sinc to a zero.
3. *Chebyshev 120 dB, −168.7 to −147.3 dB*: not a fault of the window routine (80-bit arithmetic gives the same levels). It is the window's end spike, hidden when the last tap
   is on a zero of the sinc. On a crest the echo stays at −139 to −141 dB from 1,200 taps up. So "6, 12 or 18 dB per doubling" does not hold for Chebyshev windows in general.

## 9. Sources read

- **Rabiner 1972**, the step-response section read, and **Story 1997**, read in full: both from the Internet Archive.
- New from the same archive: Harris, Kelly, McLeod & Story 1998 (a listening comparison of linear- and near-minimum-phase ADC/DAC filters at 192k) and the dCS 904 manual.

## 10. Experiment A was run

`scripts/library_census.py` read 164 tracks at 44.1 kHz, picked at random from a local library (read-only; aggregates only). Results in
`library_census.out`, written up in `ringing-and-gibbs.md` §6. Topics 12 (X1), 13 and 02 wait on the same measurement.

## 11. Added

- **Real music.** The library census (§10).
- **Low-delay filters that are linear phase in the passband only**, designed and compared at three band edges, AKM's included (`phase-and-minimum-phase.md` §6a).
- **Click position**: the ring a half-band recording carries depends on where the click falls between samples (`click_position.py`, `apodizing.md` §4).
- **Exponential weighting** tested against a published claim that it is exact; it is not (`phase-and-minimum-phase.md` §5).
- **The classical cures of Gibbs** as audio filters, and Gegenbauer reprojection (`ringing-and-gibbs.md` §4).
- **Sources:** Rabiner 1972, Story 1997, Harris et al. 1998, dCS 904 manual, PMD-100 datasheet, a quotation of Craven 2003, Pei & Lin 2005, Gottlieb et al. 2011,
  Little 2002, Wilkinson 1991 (abstract).

New scripts, each with its `.out`: `click_position.py`, `library_census.py`, `low_delay.py`, `gibbs_cures.py`, `minphase_weighting.py`, `echo_length.py`.
The library script needs read access to a music library and prints aggregates only.

## 12. For other topics

- **Topic 05:** the ripple-echo levels (§2 above; re-verified). Also: `harris1998` is a listening comparison of linear- and near-minimum-phase
  converter filters with no protocol reported; and real-music levels for a long 21 kHz ring now exist, to hold against thresholds.
- **Topic 12:** its experiment X1 has been run on 164 tracks with its own classes: lossy-looking 0 %, sample-rate-converter edge 20 %, occupied to
  21.9 kHz or more 77 %, other 3 %.
- **Topics 02 and 13:** where they assume a spectrum near Nyquist, `library_census.out` has percentiles in five bands.

## 13. Not settled

1. One library, 164 tracks, left channel, 60-90 s each: the census needs repeating elsewhere before it is quoted as general. A spectrum cannot tell a
   half-band converter from later mastering processing.
2. The 10-100 ms figures before transients are upper bounds: steady content at 20.5-21.55 kHz is counted with the ring.
3. Fingerprinting a recording's filter from its pre-tails (Experiment B) was not attempted.
4. (Craven 2004 and 2003 and Lagadec-Stockham have been read since: §14, §16, §17.) Orchard-Willson, AK4191's group delays, Wadia's brochure.
5. HQPlayer's ½ mark follows no rule we could find.
6. The first examination's re-runs of `minphase_methods`, `phase_groupdelay`, `ringing_theory`, `apodizing_examples`, `gaussian_tf`, `imd_images`,
   `paired_echoes`, `research_front` and `wta_like_model` were not repeated.

---

# Third examination (2026-12-22): Craven 2004 read in full

## 14. Our sentences that rested on the abstract, later citations or patents

| Where | Sentence | Against the paper |
|---|---|---|
| `apodizing.md` summary, §2; README 6 | the apodizer must have removed the signal "by the lowest Nyquist frequency" / its stopband must lie "below the recording's transition" | **corrected**: zero from the *start* of the other filters' transitions (§1.9, Table 2: 44 kHz at 96k, 80 % of Nyquist at 192k). §2 had the condition right, the summary did not |
| §2, condition 2 | the apodizer must be gentler than the filters it covers | **confirmed**, as a warning (§3.3) |
| §1 | "system property", not coefficient windowing | **confirmed** (§1.7-1.8) |
| §4, §8; topic 02 | an apodizer replaces the ADC's ring with its own | **confirmed**, nearly in his words (§1.8, Fig. 7) |
| §1 | §3.6 "replaces a linear-phase filter by a minimum-phase one", "no pre-ring", broader main lobe | **withdrawn**: those are the 2014 patent's words. §3.6 builds a cos^2n taper with a minimum-phase droop corrector; it keeps a pre-response of −75 to −92 dB |
| README, contested | "Craven ... say yes" to 44.1k apodizing | **withdrawn** |
| `phase-and-minimum-phase.md` §7 | his 96/192k designs are near-minimum-phase "at little cost" | **corrected**: 3.3-4.6 µs at 192k, 25 µs at 96k, which he calls disappointing |
| §8 | a 20-40 kHz taper cuts a 96k chain's ring at no in-band cost | **confirmed and improved**: his filters ring shorter still, at 0.10-0.14 dB |
| `gaussian…md`, `ringing-and-gibbs.md` §4 | non-negative kernels are too blunt | **confirmed** (§1.6), and our bound makes his remark exact |
| any audibility claim | – | the paper makes none; it says it cannot |

**Our measurements against his claims.** (1) The census fits his picture of converters whose transitions run up to or across Nyquist (77 % of tracks occupied to 21.9 kHz
or more), and by his rule that makes 44.1k apodizing impossible without zero from about 20 kHz. (2) Obeying the rule removes content peaking a median 27 dB below the track's peak (15-20 kHz fall); the
20-22.05 kHz fall that products use removes −43 dB, and breaks the rule. (3) At 96k his filters do what he says: with F the chain's response is the same for two different ADCs.

**Checked in the paper:** Table 5's taps and figures (agree), Table 1 (agrees with a closed form we derived), cascade widths (agree within 4 µs), the Gaussian figure
(agrees), the 151-tap spline's 160 dB (agrees). **Not confirmed:** tresp6 "down to −200 dB by ±781 µs" (we get −177 dB). Table 6's numerical filters were read here and rebuilt in §16.

New scripts: `craven2004.py`, `craven_cost_library.py`, each with `.out`.

## 15. For topics 02 and 09

- **Topic 02.** Its statement that sinc-Mx "is not apodizing in Craven's sense" is right and can now cite the paper itself (§1.7-1.9) in place of Melchior: sinc-Mx fails both conditions (not zero until just above 21.02 kHz;
  steeper than what it covers). Design methods worth a line: maximally flat cos^2n tapers with a truncated-series corrector, whose taps are exact multiples of 2⁻¹⁶ and whose passband has no ripple; spline
  transitions that minimise the t^n-weighted energy; the factorised minimum-phase corrector.
- **Topic 09.** "Ayre Measure = Craven apodizing" and Meridian "in Craven's 2004 sense" go too far: the paper has no 44.1k filter, and a null or −100 dB *at* 22.05 kHz is not zero from the start of the recording's transition. "Named after
  Craven's idea" is safe. Meridian supported the paper. The paper mentions no patent on the idea, in line with topic 09's search. Craven wants one apodizer per chain, preferably at mastering, switchable in players (2004); in 2003 he preferred the final DAC.
- **Elsewhere:** the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) (its "Mechanism" line and open question on §3.6) and topic 12's question on it can be closed from `apodizing.md` §1a.

## 16. Craven 2003 read in full

| Where | Sentence | Against the paper |
|---|---|---|
| `apodizing.md` §1 | 2004 "brought the word to audio" | **corrected**: the word, the taper in frequency and the one-per-chain rule are in the 2003 paper (§3-4) |
| §1; `phase-and-minimum-phase.md` §7 | quotations given as the paper's abstract | **replaced**: they are the wording of the AES web page, not of the paper |
| §1a, `commercial-filter-philosophies.md` §2, §15 above | he prefers the apodizer at mastering | **qualified**: true of 2004; in 2003 the final DAC "seems most natural" |
| §1a | zero by 90 % of Nyquist at 96k, 80 % at 192k | **confirmed** for 96k; at 192k the 2003 figure is 90 % |
| §1a, Table 6 | numerical filters listed from the text | **rebuilt**, with the 2003 paper's other three; they match his figures except 3-5 % in delay variation |
| §8, README ranked item 3, `decision-framework.md` §2 | filter F or symmetric B at 96k | **extended**: Table 6 B is better balanced than either (half of F's delay variation, shorter tail, flatter), for a pre-swing at −49.5 dB |
| any audibility claim | – | "This paper will not take a view on such matters" |

The design method is described but its weights are not given. Nothing in the paper is for 44.1 or 48 kHz. New script: `craven2003.py` with `.out`; it carries the printed coefficients.

## 17. Lagadec & Stockham 1984 read in full

- **Corrected:** the audible ±40 ms echoes came from a 512-band filter bank, not a converter filter, and its ripple was ±0.5 dB. The ±0.2 dB of Dunn and Purifi belongs to typical converter filters, so
  Howard's account was the right one, and our arithmetic had pointed to it.
- **Confirmed:** the echo rule of `passband-ripple-echoes.md` §1 (0.05 of ripple gives two echoes of 0.025); their ±0.2 and ±1 dB examples agree with it within 1.5 dB.
- **Limited:** the listening result has no count, level or method, and the authors call the audibility of converter echoes an open question.
- **Added:** their design rule (flat to Nyquist, or a half-band) is the opposite of Craven's, because they judge the spread over output samples and not the waveform between them.
- They also report that steep filters at 5-12 kHz cutoffs are easily heard and that above 15 kHz it "cannot be stated yet"; topic 05 carries that.
