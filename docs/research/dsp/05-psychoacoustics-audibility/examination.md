# Examination of topic 05 (psychoacoustics and audibility)

Second reading, 2026-12-21. Written as the work went on; the closing sections say what was changed and what stays open.
Each finding was checked against the paper, not against a summary, unless it says otherwise. E1 to E15 were checked twice
against the papers (all hold).

## 1. Claims found wrong, unsupported or over-stated

| # | Where | Claim | Why it is wrong, and what is right |
|---|---|---|---|
| E1 | `temporal-resolution-and-masking.md` §3 | Kunchur 2008 used "Sennheiser HD 600-class headphones (an all-analogue chain measured flat to 120 kHz ±3 dB)" | the paper names Grado RS1 headphones (specified 12 Hz-30 kHz); the ±3 dB to 120 kHz figure is the *measurement* microphone chain |
| E2 | README "Settled", `hi-res-listening-evidence.md` §9, `artefact-audibility.md` summary and §4, evidence map | undithered/RPDF 16-bit requantisation "was detected by trained listeners in Jackson 2014" | Reiss §3.5 reports that Jackson 2014 found *no* added effect of the 24-to-16-bit step and very little difference with or without dither. The only test in the set that isolates word length is Kanetada B (135/224). Not settled |
| E3 | README 4, hi-res §4, methodology §3 | Nittono's Bayes factor 0.72 is evidence for "no effect of the 44.1k round trip" | it belongs to the brain response (MMN), one-tailed p = 0.094, dz = 0.22; BF₀₁ = 1.39 is anecdotal, and the result does not exclude the study's own smallest effect of interest (dz = 0.3). Inconclusive, not a strong null |
| E4 | same | ABX "52.6 % (chance)" | omits that 4 of 38 listeners scored 12/16 or better (computed in §3) |
| E5 | README 4, hearing-limits §4 | Nittono 2020 is "the best preregistered test" of the hypersonic effect | it tests automatic detection of a 22 kHz cut in noise bursts, not the claimed slow alpha change |
| E6 | hi-res §3 | Reiss's untrained subgroup was "small and heterogeneous" | the paper: I² = 23 %, p = 0.23, i.e. compatible with homogeneity |
| E7 | hi-res §2 | Meyer and Moran's control shows detection of "a 16-bit undithered-noise-floor difference" | the paper says only that the loop had no noise shaping |
| E8 | README 9 and "Open", filter doc §4 and §8, evidence map | "no group-delay thresholds exist above 8 kHz" | the topic's own reviews cite two: Hoshino and Takegahara (ICASSP 1986), 2 ms, with distortion centred at 10, 12, 15 and 20 kHz; and Møller/Minnaar at 12 kHz |
| E9 | hearing-limits §7 | Boyk's loudest samples were "about 113 dB SPL", so the cymbal has about 100 dB SPL above 20 kHz | Boyk's table gives the crash cymbal as 108 dB SPL; 40 % of its energy is 104 dB SPL. The 2 % trumpet is the Harmon-muted sample at 76 dB SPL |
| E10 | README 7, filter doc summary, §6 and §8, evidence map | ripple echoes "below -120 dB in long windowed sincs"; LONG = -143.6 dB | the -143.6 dB is the leakage of the script's own probe, at the edge of its guard interval (see §3) |
| E11 | `listening-test-methodology.md` §2, README | ABX "midpoint" and "differencing" are two rules; 2AFC needs "ten times fewer trials" | the two rules are algebraically the same; the factor depends on the listener's strategy (see §3) |
| E12 | filter doc §6, README 7, evidence map | a short filter moves transients by "0.000 ps (computed)" | true in theory, but the test could not fail: symmetric clicks placed exactly on the output grid (see §3) |
| E13 | hearing-limits §2 | for a listener over 40 "the hearing ends at 14-16 kHz for any musical level" | the topic's own table (Wang 2021) has 38.6 % of ears aged 41-50 responding at 16 kHz at the audiometer's limit |
| E14 | README, filter doc §6, map | the pre-echo threshold "has never been measured" and is therefore wholly open | no test of a *pre*-echo at -60 to -120 dB was found, but single-echo and comb-filter detection at the same delays is a measured subject, and bounds the answer |
| E15 | README 6 | Kunchur's explanation needs a >20 kHz interaction, "never tested" | correct, but the paper itself holds a counter-example the topic missed: a listener whose own limit was 9.4 kHz scored 7/10 at 4.7 µs (not significant alone) and 10/10 at 5.6 µs (p = 0.001) |
| E16 | `hi-res-listening-evidence.md` §3-4 | Kanetada 2013's counts (62/108, 135/224) taken from Reiss as the study's | both published versions of the paper state 54 and 112 judgements, half as many; A scored *preference* as correct; the two versions disagree on whether B had any identical pairs. 60.3 % fits 224 trials and not 112, so neither source is clean |
| E17 | same, §3 | Reiss's 18 rows treated as independent studies | Nishiguchi 2003, Hamasaki 2004 and Nishiguchi 2005 are the three experiments of one NHK doctoral thesis: its trial counts (920, 1848, 864) match exactly |
| E18 | same, §3 | "without both" 52.0 % [50.1, 54.0] as the last word | with the interval recommended for few, unequal studies it is [49.1, 55.0]; every 95 % prediction interval includes 50 % |
| E19 | filter doc §6 | the two filters differ by 2.5-3.1 ns on the full-band waveform | with asymmetric transients at real positions it is 46 ns (65 ns at most); still 150 times below hearing |
| E20 | filter doc §6 | Lagadec and Stockham: ±0.2 dB ripple makes -32 dB echoes | by the topic's own rule ±0.2 dB makes -38.7 dB; -32 dB needs ±0.43 dB. The mismatch is in Dunn's and Purifi's quotation: the original, read since, has ±0.5 dB (§9) |
| E21 | artefact doc §2 | intermodulation "simulation check -75.3 dBFS against -74.0" | the 1.3 dB was the analysis window: the tone fell between bins. On a bin it is -74.0 |
| E22 | temporal doc §1 | pulse pairs in reversed order: "about 200 µs (Ronken 1970)" | Feth and O'Malley report Ronken's own figure as 2 ms; the sources conflict and both are now given |
| E23 | hearing-limits §1 | the middle ear stops the cochlea being excited above 20 kHz | Ruggero and Temchin 2002 argue that the middle ear alone does not set the limit |
| E24 | hearing-limits §4 | "the positive studies share one lab" | mostly true, not wholly (Takasao 2026, Kuribayashi) |

## 2. What was thin or missing, and is now in the docs

- **Bounds on pre-echo audibility** (E14): comb-filter thresholds (Brunner 2007, 36 listeners), a click before a click (Feth and
  O'Malley 1977), Elliott, Raab, Dolan and Small. New script `scripts/pre_echo_bound.py`; filter doc §6, temporal doc §5.
- **Controlled tests of filters on transients in other languages:** Ohwan and Nittono 2021 and Ohwan's Japanese thesis (22 kHz cut
  on 0.1 ms clicks: not heard, no brainstem change). AKM's own account of its short-delay filters (Japanese, sighted).
- **The NHK programme in full** (Nishiguchi's doctoral thesis, Japanese), with a third DSD-against-PCM test (null).
- **Group-delay literature:** Hoshino and Takegahara, Minnaar, Flanagan, Korhola, Gerhardsson. The odd 8-1-7 result in the last
  is explained here as a crossover notch at 2 kHz, not phase.
- **Ultrasound from outside the hypersonic group:** Kühler, Fujioka, Fletcher; and the newer weak claims (Lin, Kawai, Schneider), graded.
- **Extended high-frequency hearing** (Motlagh Zadeh, Monson), **best interaural threshold** (Thavam and Dietz), **training time**
  (Micheyl), **level discrimination law** (Jesteadt), **bone-conduction limit** (Berger): the last two replace "unverified" notes.

## 3. Computed numbers re-run

All eight original scripts were re-run unchanged and reproduce their stored outputs byte for byte. Reproducing is not
being right: five were then changed.

| script | change | result |
|---|---|---|
| `passband_ripple_echoes.py` | probe exactly zero above the band, a second method, a synthetic check | LONG -186.4 dB (was -143.6), SHORT -116.0 (was -124.9), PM-225 at ±0.01 dB -66.6, PM-601 -105.0 dB |
| `transient_timing.py` | 200 asymmetric transients at random positions, six interpolators including bad ones | zero timing scatter in the audio band for all; full band 6 ps (LONG), 46 ns (SHORT), microseconds for crude ones |
| `listening_test_design.py` | four ABX listeners with closed forms instead of one rule printed twice | at d' = 1: 230, 158, 42 or 23 trials |
| `ultrasonic_imd.py` | tones on analysis bins | check now -74.0 dB, as the formula |
| `reiss_reanalysis.py` | Hartung-Knapp interval, prediction interval, Kanetada variants, Nittono's ABX (P(4 or more of 38) = 0.057) | see E16-E18 |

## 4. Contradictions with other topics

- **Topic 04, ripple echoes of long windowed sincs: settled.** Topic 04's figures were right and this topic's
  -120/-143.6 dB was wrong. Two scripts written separately now agree within 4 dB (LONG -186 here, -185 to -188 there; SHORT -116 and
  -114 to -118). The level is set by the window and the length (6 to 18 dB
  per doubling with the window fixed, topic 04's `echo_length.py`); this file first said the window alone, which was wrong.
- Topic 04 quotes Lagadec and Stockham's ripple as ±0.2 or ±0.5 dB; the original has ±0.5 dB (§9).
- No other contradiction was found in the statements other topics make about this one.

## 5. What was changed

Every page of the topic, and five of the eight original scripts; four scripts are new, and all outputs were regenerated.

Where a statement was wrong the doc now gives the right one, and says so in
place where a reader might remember the old one.

## 6. Not settled

1. Whether a steep filter near 22 kHz can be heard on wide-band music: Jackson 2014 is now read (§7) and stands alone, small and unreplicated;
   the 2016 paper was probably never published.
2. Long against short reconstruction filters at fixed passband: still no blind, powered test in any language searched
   (English, German, Japanese; French by an earlier search).
3. The pre-echo bound is an extrapolation from few listeners, single echoes and one level (margin 40-60 dB, about 35 dB at high level).
4. Group-delay audibility at 20 kHz rests on one laboratory's work, its 1986 paper known by abstract; steep minimum-phase filters exceed its limit (§8).
5. Whether undithered 16-bit truncation is heard on music at normal levels (E2, E16).
6. Whether other rows of Reiss's table differ from their papers: only Kanetada, Jackson and the NHK studies could be checked.
7. The community test on our question (ASR 72721) is now read (§10) and does not settle it.

## 7. Jackson, Capp and Stuart 2014, read in full (added 2026-12-22)

All statements resting on the abstract, the forum reply or Reiss were checked against it. The full account is
`hi-res-listening-evidence.md` §5; the arithmetic is `scripts/jackson2014_check.py`.

| what this topic said | what the paper says | effect |
|---|---|---|
| "trained audio-engineer listeners", "trained listeners" | eight listeners, most of them audio engineers, "non-expert", "minimal training" | corrected wherever it stood |
| above chance in five of six conditions | the paper's t-tests say so (condition 4: p = 0.067); by exact test all six are (96 to 100 of 160; Holm-corrected p at most 0.013) | clarified |
| 585/960 | the figure gives 588/960 | noted; Reiss's re-analysis left as it is |
| no added effect of 16 bits, via Reiss (E2) | confirmed: 196, 196 and 196 of 320. The paper's own conclusion 2 says more than its data | confirmed, now first-hand |
| filters "0.025 dB, 90 dB, 0.5 kHz", via Hydrogenaudio | confirmed; also 1629 and 1496 taps, 459 and 500 Hz | exact figures added |
| Jackson's "criterion" shows strong response bias (methodology §2) | no criterion, hits or false alarms are reported | wrong, corrected |
| "8-10" in Reiss's forum reply, unit unverified | "8-10 Hz" in print; must be kHz | settled |

**New findings.** (1) The t values in the paper's Table 2 do not match its stated null of 56.25 %; they fit 52.0 % in all six conditions. The
conclusion that the filter was detected survives. (2) The claim that RPDF dither made detection harder fails the paper's own least significant
difference. (3) The filter with the shorter ringing was detected more often, in phrases picked after the scores were seen. (4) The filters were
equiripple with in-band echoes near -58 dB, a cue the paper does not consider (inference, from a rebuilt filter).

**For the 12,207-tap filter against sinc-Mx: no change.** The paper compares filter with no filter, on material with content above 22 kHz.
**For apodizing: no evidence either way.** It is only named as future work.

Not resolvable from the paper: scores per listener, the share of identical trials, the 52 %, any intermodulation in the loudspeakers.

## 8. The NHK group-delay work (added 2026-12-22; narrows B4)

Checked on the page images of three open Japanese sources and the IEEE abstract.

- **Citation completed:** the title was missing here; the first author is Y. Hoshino.
- **First-hand now:** the abstract's "about 2 ms". **By a 1988 review:** the 1983 test. **Still second-hand:** that 20 kHz was tested (Liski 2021 only). The 1983
  details are not the 1986 method and are kept apart in the docs.
- **Wrong claim of this topic, corrected:** "a margin of about 2 at 20 kHz" for a minimum-phase 44.1k filter. NHK's quantity is the delay peak at the cutoff, not the
  value at 20 kHz. Computed (`scripts/group_delay_slopes.py`): ordinary filters (475-936 dB/oct) peak at 0.4-0.9 ms, inside the limit; minimum-phase C1 (2,500 dB/oct, 4.2 ms),
  and LONG (24 ms) are outside it, above 21.1 and 20.6 kHz.
- **An inference that does not hold:** "our cutoff is far above the 15 kHz where detection failed, so we are safe". That limit was at 840 dB/oct and moved up with the slope;
  our steep filters have 3 to 24 times that slope. The argument that remains is the hearing threshold above 20 kHz.
- **No effect on the linear-phase candidates.** The practical result is for a minimum-phase option: keep its transition near 2 kHz.

## 9. More papers read (added 2026-12-22)

Read in full: Benjamin and Gannon 1998, Waldrep 2020, Ashihara and Kiryu 2001, the 2010 letters on Meyer and Moran, Lagadec and Stockham 1984. In part, for audibility:
Stuart 2004, Stuart and Craven 2019 (two papers); the parts are named in `sources.md`.

| what this topic said | what the paper says | effect |
|---|---|---|
| jitter: "10 ns rms on a 17 kHz tone" (via Dunn) | a 20 kHz tone; 17 kHz was the jitter. Interface jitter, through a DAC that attenuated it by about 14 dB | corrected; about 2 ns at an ideal converter's clock (computed) |
| 20 ns (Dunn) against 30-300 ns (Ashihara) for music, unresolved | table: 20 to 370 ns; the text rounds to 30-300 | both are right |
| Waldrep 2020 cited as a null; 54.4 % "unverified" | 3364/6181 = 54.4 % is the paper's own count; its P = 0.72 is wrong | no longer a null; not proof either (one fixed A/B label for everybody) |
| "Kiryu and Ashihara", abstract only | Ashihara is first; 13 + 5 listeners, 66 dB SPL per partial | confirmed, now with numbers |
| Meyer and Moran as a null | the authors: the type II error is "too high" to say "that no difference can be heard" | weight reduced by the authors' own words |
| Lagadec and Stockham: ±0.2 dB (E20) | ±0.5 dB, and a filter bank, not a converter; an informal observation | corrected here and in `scripts/pre_echo_bound.py` |
| no length test at fixed passband found | an informal one at a 5 kHz cutoff: 8192 taps ring audibly, 48 do not | added; says nothing about 20 kHz (the authors say so) |
| Macmillan and Creelman's ABX "assumes different observer models" | their "differencing" value is this topic's first column (1.765 against 1.763) | corrected |

The meta-analysis with Waldrep and Nittono added stays where it was: 54.2 % [52.2, 56.2], or 52.3 % [50.6, 53.9] without the Meridian and undithered studies.
Waldrep is not in Reiss's table (it is four years younger), so no row of that table was wrong because of it.
Two misprints: "58/16" in the reply to Dranove must be 58/126, and its 94/212 for listeners who hear 15 kHz does not match the 116/256 of the 2007 paper.

**Conflict of interest.** Stuart and Craven sold the MQA system. Their 2019 papers hold no listening data: sentences that say listening went well are graded (c), and only the
arithmetic is used. Stuart's 2004 statements against that later interest (no evidence for airborne ultrasound; no link between sample period and time resolution) are given more weight.

### For topics 04, 06, 08 and 12

- **04** (`passband-ripple-echoes.md` §2, `apodizing.md` §1): topic 04 has read Lagadec and Stockham 1984 too, and the two accounts agree: ±0.5 dB, a 512-band filter bank,
  an informal observation; ±0.2 dB is the figure for converter filters. If not there yet: their 5 kHz experiment, 48 against 8192 taps (this topic's filter document, §6).
- **08** (`jitter-and-error-mechanisms.md` §7): the pointer can carry the figure: 10 ns rms at the interface, about 2 ns at the clock, for a full-scale 20 kHz tone with sinusoidal 17 kHz jitter. 100 ps is 26 dB
  below it and 10 ps 46 dB. The comparison is with sinusoidal jitter; topic 08's figures are for white jitter, which is spread out and easier to miss.
- **06** (`quantisation-and-dither-theory.md`): what it takes from [SC19] is theory and stands. That paper has no audibility evidence. Its story of a 24-bit file spoilt by undithered gain is uncontrolled
  (`artefact-audibility.md` §4) and should not be cited as a threshold.
- **12** (`mqa.md` §3, §7): its statement that the papers contain no controlled test is confirmed. Two additions: the 10 µs target comes from the bandwidth of current microphones and recordings, not from a hearing test
  (2019, §2.3), and Stuart wrote in 2004 that "there is no direct relationship between the attainable temporal resolution and the sampling interval" (§5.1).

## 10. A blind forum test of filters, thread 72721 (added 2026-12-22)

Account: `filter-phase-and-ringing-audibility.md` §5 and §6; recount: `scripts/asr72721_filter_abx.py`.

- **The statement "no blind test of long against short, or apodizing against plain" stands, but needs this test beside it.** Two clean linear-phase 20 kHz low-passes were each tested against an unfiltered 96k original, as in Jackson 2014, not against
  each other: 45/82 = 55 % [43, 66], p = 0.22, two listeners. One 16/20 was not matched by the other listener (6/16), and its announced repeat was not posted.
- **It is weak in both directions.** With 36 trials on a file, a true 60 % listener is found one time in four. The positive control worked (75/94).
- **New for ripple:** the first direct test on music found here. ±0.5 dB is heard by three of four who tried in earnest (51/72 posted; the fourth posted no score); lower values have no posted scores. It agrees with the comb-filter thresholds already used.
- **Jackson 2016:** AES's author page has no such paper, so "unread behind a paywall" is wrong; "announced, apparently never published" is right.
- **Stuart and Craven 2019 (both):** nothing beyond §9.
