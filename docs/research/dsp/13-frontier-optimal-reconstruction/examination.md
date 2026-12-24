# Examination of topic 13 (the frontier: optimal reconstruction beyond the sinc)

A second check of the topic, 2026-12-21. All documents, the scripts behind the main numbers and the key papers were read. The arithmetic
reproduced throughout; what needed repair was the *reading* of it: missing conditions, missed prior art, one misreported experiment and two tests that could not show what they claimed.

## 1. Findings and repairs

| # | what was wrong | evidence | repair |
|---|---|---|---|
| 1 | "H∞ = Wiener" was presented as derived here. It is published | Meinsma and Mirkin 2010, eq. (10), and their 2009 memorandum; Yamamoto et al. 2012 even has a section comparing itself with them | credited; `sampled-data-hinf-and-wiener.md` §3.2 |
| 2 | It was stated without conditions. It needs unlimited delay and a **free** output stage. Yamamoto's hold is fixed, and there the optima can differ | two-sided Parrott bound (derived); computed: up to 0.43 dB per alias family at 2x, none in the overall norm | theorem with conditions §3.2, fixed hold §3.4 |
| 3 | The "numerical check to 10⁻¹⁵" compares the formula with itself | reading `sd_hinf.py` | said so; independent minimisation added (§3.5, `hinf_finite_delay.py`). It also reproduces the authors' published remark that the norm does not change with delay |
| 4 | "The published YY model omits the ADC's anti-alias filter" is wrong about the framework, right about the audio examples | H₁(s) in Nagahara's paper; F_a(s) = 1/(0.01s + 1) in the 2012 overview; none in the IEEE 2012 example | §1 and §5 rewritten as "outside its scope", not as an error of the authors |
| 5 | "Loses 35-83 dB of in-band accuracy" compares a treble roll-off (linear, equalisable) with a noise floor | −58.9 dBFS is a −3.7 dB droop at 20 kHz on a −20 dBFS programme | replaced by the response; the published configurations computed (−3.9 to −5.9 dB at 20 kHz) |
| 6 | The per-cell bound 10·log10(1 + α) was called a theorem for "any linear estimator, even with oracle knowledge" | false for correlated content: 8.8 dB instead of 0.2 at ρ = 0.9; a 1 ms burst of known timing gains 19 dB (`cell_bound_conditions.py`). Against plain pass-through there is no bound either (droop) | §6 now a proposition with three conditions and the counter-examples |
| 7 | Adhikari et al. 2024 was reported as correcting "an off-the-shelf DAC's INL". The INL was **emulated** with the spare bits of a 16-bit DAC cut to 8. No noise shaper was measured, only their moving-horizon search | paper read in full (experiment section, Table 2) | corrected in all four places; "known, engineering" was changed, see finding 19 |
| 8 | Their 2025 follow-up was not read | engrXiv 4416 | read: simulation only, longer horizons bring no significant improvement |
| 9 | The look-ahead test used an NTF with integer coefficients, where the gain is zero by construction | lattice argument, `frontier-quantisation.md` §2 | new test with ordinary NTFs (`lookahead_lattice.py`): 0-0.3 dB at horizons 2-3, 0.7-0.9 dB with a deep search |
| 10 | The 1.53 dB ceiling rested on a paper about entropy-coded quantisers | Zamir et al. count coded bits, not a fixed grid | direct sphere-bound derivation added; the paper kept as support by analogy |
| 11 | A published result above that ceiling (2.6-2.9 dB, Adhikari 2024, Fig. 10) was not mentioned | the paper | reported, with our 0.4-0.5 dB for the same filter; explained in finding 20 |
| 12 | The vibrato test kept each partial's ADC gain constant, and the "blind" tracker was given the nominal pitch | reading `alias_separation.py` | re-tested with a real FIR ADC and no pitch, 13 cases (`alias_robustness.py`, model-based doc §3b): −35.5 dB instead of −62 for the published tracker, −72 with an amplitude law, 4-6 dB on two notes, nothing on a glide, dense lines or a 16-bit floor; never worse than doing nothing |
| 13 | Prior art for the mirrored-motion cue was thin | Välimäki and Huovilainen 2007; Giovannelli et al. (tracking through aliasing); Fonte's 1998 patent; Gao et al. 2022 | added; the specific use on one finished recording was still not found |
| 14 | FlashSR was said to replace the low band; its paper says it removes the need to | paper text | corrected |
| 15 | "Real-time cost rules out" networks contradicted the topic's own §6 and is out of date | Vocos-BWE: 190x real time on a CPU (authors' claim) | corrected; the case against rests on content, not speed |
| 16 | The learned survey stopped short of 2025-2026; "no learned modulator found" missed two neighbours | about twenty papers, most read as abstracts | added |
| 17 | Craven's work was known only from citations | patent US 5,784,017 read | "moment analysis" in the shaping loop is explicit there |
| 18 | "Knowing the ladder's levels is worth 60 dB" read as a forecast for a real DAC. It comes from an 8-bit ladder with 3,000 ppm errors and no analog noise | topic 08's R26 model: 57 dB without analog noise, 23 dB with it at full scale, 5 dB at −20 dBFS, 0 at −60 (its arithmetic checked) | `frontier-quantisation.md` §3b explains the difference; README and agenda P2 changed from "build if stable" to "measure first" |
| 19 | **This examination's own error**: it first concluded that the known-level shaper was "unproven on a real ladder". Eielsen and Fleming tested it on one in 2017 | found in the check of topic 06; paper checked here (Table I: 93.89 → 105.8 dBc at 99 Hz, 93.73 → 96.99 at 999 Hz; LTC2641, own measured levels) | wording corrected in `frontier-quantisation.md`, the README and the agenda; topic 06's warning on one weight per bit added |
| 20 | Goodwin et al. 2003 was cited second hand, and the 2.6-2.9 dB of finding 11 was left unexplained | paper read in full (2026-12-22); its test repeated (`goodwin_mhoq.py`): 5.6-9.4 dB on full-range noise, 0.9 dB with 2 LSB of headroom; 3.3 dB for a 4-bit sine that just reaches the end levels | the large published gains are overload near full scale, `frontier-quantisation.md` §3; the 1.53 dB ceiling and the result stand. The paper states the N = 1 identity for any level set, so it also covers the form of the known-level shaper |
| 21 | A patented look-ahead shaper for multi-bit PCM was missing (US 10,892,774, 2021; Sony headphone, maker's claim) | patent read; example repeated (`yoneya_lookahead.py`): total noise 0.71 against 1.84 LSB rms, but the weighted error is 3 dB worse, as with a gentler ordinary shaper | added to `frontier-quantisation.md` §3; the ceiling and the 24-bit result stand |

## 2. Re-run
`sd_hinf.py`, `sd_wiener.py`, `alias_separation.py`, `mpc_ladder.py` and `phase_switch_comb.py` gave output identical to the stored files. `alias_robustness.py`, written for this check,
had two faults in its first version (leakage from the record's hard ends, and only one reference line), found from implausible rows and fixed; the stored output is the second run.

## 3. Contradictions with other topics
- Topic 06 has since withdrawn "our idea, untested on hardware"; topics 06, 08 and 13 now agree on the known-level shaper.
- Topic 01's `research-front.md`, Idea 1, quotes the per-cell bound "with oracle knowledge" and without its conditions; it should point to §6 of the sampled-data document.
- Topic 07's word placement: Craven's patent is prior art for matching moments inside the loop.
- Topics 06 and 09: Yoneya's patent (finding 21) is prior art for look-ahead shaping of PCM and belongs in 09's patent list; details in `frontier-quantisation.md` §3.

## 4. Not settled
- Whether overload is the whole reason for Adhikari et al.'s 2.6-2.9 dB at 4 bits: likely (finding 20), but their amplitude and SINAD estimator are not described closely enough to prove it.
- Whether the transient escape from the per-cell bound can be used without knowing the timing.
- Whether a joint tracker would survive polyphony and reverberation; no real recording was tested.
- Whether the R26's full-scale error is in its ladder at all, and stable enough for a host-side table (needs a measurement on the DAC).
- Novelty of the mirrored-motion classifier: not found in about a dozen searches, which is not proof.
- The response of the published YY designs was computed, not compared with their figures point by point; the H∞ optimum is not unique.

## 5. Still to read
Three, none of which carries a result: Quevedo-Goodwin 2005, Derpich et al. 2008 and Craven 1993 ([still to read](../still-to-read.md)). All three were retried or replaced by another source.
