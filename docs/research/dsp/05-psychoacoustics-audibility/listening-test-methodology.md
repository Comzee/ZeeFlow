# Listening-test methodology: paradigms, power, training, bias, level matching, tells

**Summary.** For a fixed sensory difference, the task chosen changes the trials needed by an order of magnitude: a
listener with d' = 1 is 76 % correct in a two-alternative forced choice ("which of the two is the processed one?") but
56-58 % in same/different, and anything from 58 to 76 % in ABX depending on how they use it, so 80 % power takes 23 trials
in 2AFC, 230-500 in same/different, and 23-230 in ABX (computed here). Sighted judgements are dominated by what the listener knows (Toole and Olive 1994).
Small real effects show up only with training, many trials per listener, sample-aligned level-matched files and a
positive control; most published "nulls" lack the power to see a Reiss-sized effect and most striking "positives"
were tells.

## Contents
1. The standard methods: BS.1116, MUSHRA (BS.1534), ABX, AX, 2AFC
2. Signal detection theory: what each task costs (computed here)
3. Statistics: binomial tests, power, multiple comparisons, pooling, Bayes factors
4. Level matching to 0.1 dB, time alignment, and tells
5. Training, stimulus duration, switching
6. Why sighted and blind results diverge: the expectation-bias evidence
7. Panel design when only some listeners can hear it (computed here)
8. A checklist

The [engineering page on measurement](../../engineering/measurement-method.md) already lists BS.1116's core features and gives a binomial ABX table (k needed for
p < 0.05 at n = 10..100 and power at true p = 0.7, 0.8); not repeated here.

---

## 1. The standard methods

**ITU-R BS.1116-3 (small impairments)** [itu-bs1116-3]: double-blind triple-stimulus with hidden reference (A is the
known reference; B and C are the reference and the object in random order), continuous 1.0-5.0 impairment scale.
Expert listeners, a familiarisation/training phase "to transform subjects with initially low ability into experts";
"near-instantaneous switching" so that comparisons rest on short-term memory (its note: exact instantaneous switching
can create artefacts, so about 40 ms of fade-down/change/fade-up is used); post-screening of subjects who cannot find
the hidden reference; "data from 20 subjects is often sufficient"; level alignment with a -18 dBFS tone and consensus
loudness alignment of excerpts; strict room requirements. It is the right method for "is there any difference".

**ITU-R BS.1534-3 (MUSHRA, intermediate quality)** [itu-bs1534-3]: multi-stimulus with hidden reference and
anchors (low-pass anchors), 0-100 scale; post-screening removes assessors who rate the hidden reference below 90 for
more than 15 % of items or the mid anchor above 90 for more than 15 %; "no more than 20 assessors are often
sufficient". It states BS.1116 is for small impairments and MUSHRA "is not intended for assessment of small
impairments". (f) Filter and format differences in our chain are small impairments at most, so MUSHRA is the wrong
tool for them; it is common in the literature only because it is easier to run.

**ABX** (Clark 1982 in JAES is the audio reference, via Krueger [aesforum-9174], not read): A and B known, X is one of
them at random; the listener says which. Modern software ABX (foobar2000 foo_abx) lets the listener switch freely
among A, B, X (and Y) at any point and loop a short section.

**AX same/different (1IFC)**: one reference and one test interval per trial; "same" or "different". Used by Jackson
et al. 2014 because "listeners found our test in any paradigm quite difficult" and preferred fewer intervals; known to
be "particularly prone to the effects of bias" [aesforum-9174] [reiss2016 §3.4 citing Kingdom and Prins]. In Jackson 2014 the first
interval was always the unfiltered version and every answer got feedback [jackson2014 §2.5], so a listener could simply judge X as "processed or
not": Pc = Φ(d'/2), better than the two AX columns below.

**2AFC / 2IFC**: two intervals, one processed, "which one was processed?" (or "which one is brighter?"). Requires the
listener to know the *direction* of the difference; it is what training with feedback teaches.

**Preference forced choice** (Archimago, Putzeys's modification): "which do you prefer?". A 50/50 split cannot
distinguish "nobody hears it" from "everyone hears it and tastes are split" [aesforum-reiss-591] [archimago2015-linmin];
it detects only a consistent direction of preference.

## 2. What each task costs (computed here)

`scripts/listening_test_design.py`, output `.out`. Monte Carlo, equal-variance Gaussian observer with sensitivity d'
(the standardised distance between the internal responses to the two stimuli), decision rules stated: 2AFC picks the
interval with the larger observation; ABX depends on what the listener knows (four variants, checked against closed
forms, below); AX classifies each observation (independent observation) or thresholds
|difference| at the best criterion (differencing); triangle picks the observation farthest from the other two.

| d' | 2AFC Pc / n₈₀ | ABX, listener compares X with A and B | ABX, knows the sizes, not the order | ABX, trained: knows the sound of the processed one | ABX with X and Y, direction known | AX indep. obs. | AX differencing | triangle (chance 1/3) |
|---|---|---|---|---|---|---|---|---|
| 0.5 | 0.638 / 82 | 0.522 / 3107 | 0.527 / 2078 | 0.599 / 160 | 0.638 / 82 | 0.519 / 4210 | 0.515 / > 5000 | 0.355 / 3114 |
| 1.0 | 0.760 / 23 | 0.582 / 228 | 0.600 / 158 | 0.691 / 42 | 0.760 / 23 | 0.574 / 285 | 0.556 / 498 | 0.419 / 202 |
| 1.5 | 0.856 / 13 | 0.663 / 60 | 0.694 / 42 | 0.773 / 21 | 0.856 / 13 | 0.649 / 71 | 0.614 / 119 | 0.508 / 53 |
| 2.0 | 0.921 / 8 | 0.747 / 26 | 0.788 / 18 | 0.841 / 13 | 0.921 / 8 | 0.733 / 28 | 0.679 / 49 | 0.605 / 23 |

(2AFC and ABX columns are exact, from the closed forms Φ(d'/√2); Φ(d'/√2)Φ(d'/√6) + Φ(-d'/√2)Φ(-d'/√6);
Φ(d'/√2)Φ(d'/2) + Φ(-d'/√2)Φ(-d'/2); Φ(d'/2). The other columns are Monte Carlo; at
d' = 0.5 their trial counts are good to about a quarter. Corrected: the first version had two ABX columns, "midpoint" and
"differencing". They are the same rule written two ways, and their small differences were Monte Carlo noise.)

n₈₀ = trials for 80 % power at one-sided α = 0.05 (exact binomial). (The first ABX column is the
textbook's "differencing" rule: Boley and Lester's worked example, read from Macmillan and Creelman's table, gives d' = 1.765 where the formula here gives 1.763 [boley2009]; the ordering 2AFC >> ABX ≈ AX ≈ triangle is the standard result and is what
matters here; the exact ABX figure depends on the rule a listener uses (e).)

Consequences (f):
1. For a *small* difference (d' ≤ 1), ABX at 16-20 trials, the forum norm, has little power: it needs 230 trials at
   d' = 1 from a listener who compares X with A and B, and about 40 even from one who has learned the cue. An ABX "null" at
   n = 16 says only that the listener is not at d' ≥ 2.
2. **The cost of ABX is in how it is used, not in the format.** The factor of ten against 2AFC holds for the untrained
   listener who matches X to the references. A trained one who judges X alone pays a factor of two, and one whose software
   also offers Y (foobar2000 does) and who simply asks "which of X and Y is the processed one?" pays nothing: that *is*
   2AFC. So a listener who knows the direction of the difference should be tested in 2AFC, or told to use X against Y.
   Jackson's AX and Putzeys's preference variant are both steps in that
   direction, and both report positives where ABX gave nulls; this is consistent with paradigm efficiency and does
   not by itself imply that ABX is "too hard" in a cognitive sense.
3. Same/different results must be analysed with a bias correction (d' from hits and false alarms); Kunchur's c = 0.92 shows
   how strong response bias can be. Jackson 2014 reports neither hits, false alarms nor the share of identical trials, so its bias is
   unknown. (Corrected: this line cited a criterion from Jackson; the paper gives none.)

## 3. Statistics

- **Binomial test per listener** is exact; with few trials the attainable α is below nominal (with n = 10 only 9/10 or
  10/10 reach p ≤ 0.05, whose actual probability is 1.07 %), which further lowers power [reiss2016 §2.3].
- **Multiple comparisons.** Testing many listeners, stimuli or subgroups inflates false positives; Reiss applied
  Holm, Holm-Bonferroni and Šidák corrections and found several published "significant individuals" do not survive
  [reiss2016 Table 4]. In Archimago's filter test, one sub-analysis among many (headphone users, one track) reached p < 0.05, the forum example of the same trap
  [archimago2015-linmin].
- **Pooling trials across listeners** treats correlated trials as independent: it overstates significance if
  listeners differ (pseudoreplication) and dilutes a few able listeners among guessers (§7). Report both the pooled
  test and the per-listener distribution; check whether the per-listener scores are over-dispersed relative to the
  binomial (Dranove's and Reiss's check on Meyer and Moran found *under*-dispersion, itself a sign of a problem)
  [reiss2016 §2.2].
- **Below-chance scores** ("anti-discrimination": Pras 2010, Meyer 2007's non-audiophiles, Oohashi 1991,
  Woszczyk 2007) mean the listener perceives a difference but maps it to the wrong answer; a two-sided test or a
  d'-based analysis captures them [reiss2016 §2.4].
- **Bayes factors** quantify support *for* the null, which a p-value cannot. Nittono's BF₁₀ = 0.72 for the brain response
  to the 44.1k round trip means the data are 1.4 times likelier under no effect: that is no support either way (3 is the
  usual floor for "moderate") [nittono2020]. A preregistered analysis plan (Nittono on OSF) removes the
  garden of forking paths that weakens most hypersonic-effect papers.
- Leventhal 1986 (JAES) made the type I / type II argument for audio tests and drew replies from ABX practitioners
  (Shanefield, Clark, Nousaine) [leventhal1986] (record only; [still to read](../still-to-read.md)).

## 4. Level matching, time alignment and tells

- **Level.** Controlled tests match to 0.1 dB or better (Meyer and Moran under 0.1 dB per channel [meyer-moran2007]).
  A 0.2 dB gain patch was audible in the quiet sections of the AIX/AVS files [realhd-p3499]; Kunchur's listeners went
  from chance to 86 % between 0.13 and 0.18 dB of 7 kHz attenuation (with a phase change) [kunchur2008]. Match levels
  by measurement of the files (RMS over the whole excerpt and over the quietest section) *and* electrically at the
  output, not by ear. When the compared filters differ in passband (e.g. a gentle filter -0.3 dB at 19 kHz), decide in
  advance whether to match broadband RMS or 1 kHz gain and report it; the difference is itself the variable.
- **Time.** Different filter lengths have different delays (a 32,767-tap linear-phase filter at 352.8 kHz delays by
  46 ms; a 601-tap one by 0.85 ms). Files must be sample-aligned after delay compensation; a 10 ms offset was a tell
  in the AIX test [realhd-p3499]. Minimum-phase versions cannot be aligned exactly (frequency-dependent delay); align
  at low frequency.
- **Tells (b, from the community record).** Edit points and fades placed differently (the 10/10 ABX in the MQA test)
  [archimago2017-mqa]; level patches and offsets [realhd-p3499]; switching clicks (BS.1116 note on switching artefacts)
  [itu-bs1116-3]; files that can be inspected (Archimago planted "canary" spikes to catch analysis) [archimago2015-linmin];
  playback chain differences (resampling in the OS mixer, a DAC that changes filter with sample rate, so that two
  "same-rate" files are not treated identically). A digital null of the two files (difference spectrum, published)
  is the minimum check.
- **IMD control.** Any test involving ultrasonic content needs either a band-split playback or a measured
  intermodulation check at the listening level (`artefact-audibility.md` §2).

## 5. Training, duration, switching

- **How long training takes, from a related field:** non-musicians' pitch-discrimination thresholds started more than six
  times worse than classical musicians', and reached them after 4-8 hours of forced-choice practice with feedback
  [micheyl2006] (abstract). An evening of training is not enough to call a null informative (f).
- **Training is the largest known factor**: Reiss's trained subgroup was homogeneous and strongly positive, the
  untrained one near chance [reiss2016 §3.2]. Training meant practice with feedback, labelled examples, and in the
  Meridian work an easy deliberately-filtered example first (which its authors still call "minimal training" [jackson2014]); in Mizumachi's work listeners discussed the cues among
  themselves [aesforum-reiss-591]. BS.1116 makes training mandatory [itu-bs1116-3].
- **Duration is contested.** ITU practice: excerpts under about 15-20 s and short gaps, to use short-term memory;
  Reiss's subgroup analysis found long stimuli/intervals (≥ 30 s) more successful (57 % vs 52 %, p = 0.04, confounded
  with training) [reiss2016 §3.3]; Putzeys found rapid switching makes "the ear settle on what two samples have in
  common" and used a new snippet each round, about 15 minutes per round [putzeys2026] (c). (f) These are compatible if
  long *exposure* helps learning a cue while the *decision* still relies on a short comparison; a test should allow
  both (free listening, then a short loop for the decision).
- **Switching**: near-instantaneous switching with a short cross-fade, listener-controlled, no visual cue
  [itu-bs1116-3].

## 6. Sighted against blind

Toole and Olive (AES 97th Convention, 1994, preprint 3894), summarised by Olive [olive2009]: 40 Harman employees
rated four loudspeakers sighted and blind with four programmes. Sighted ratings rose for the large, expensive models;
two speakers that differed only in crossover voicing were rated differently sighted and alike blind; the small
plastic model was liked less than a press-acclaimed competitor sighted but slightly preferred blind; and the real,
acoustically caused effects of loudspeaker position and programme seen in the blind test "are almost completely
absent in the sighted tests where the visual biases and cognitive factors dominated". Grade B (in-house panel and
products, but a within-subject comparison of the two conditions). (f) For digital filters the visual cue is the
filter's *name* and impulse-response plot; any home comparison in which the listener selects the filter by name is
sighted.

## 7. Panels when only some listeners can hear it (computed here)

Same script, part 3: N listeners × n trials each; a fraction f can hear the difference (true p = 0.75), the rest guess.

| N | n | f | power, pooled binomial | power, "any listener significant" (Bonferroni α/N) |
|---|---|---|---|---|
| 10 | 20 | 0.10 | 0.18 | 0.21 |
| 20 | 20 | 0.10 | 0.29 | 0.36 |
| 40 | 16 | 0.10 | 0.35 | 0.23 |
| 20 | 40 | 0.10 | 0.42 | 0.71 |
| 20 | 40 | 0.20 | 0.75 | 0.92 |
| 40 | 40 | 0.05 | 0.27 | 0.70 |

(e/f) If the hypothesis is "some listeners can hear it", fewer listeners with many trials each (n ≥ 40) beat many
listeners with few trials, and the per-listener test (with correction) beats pooling. Every large community test
(one trial per excerpt per listener) is structurally unable to find a rare able listener. The design for a home test
is one listener, many trials (§8 and `design-decisions-evidence-map.md` §3).

## 8. Checklist

1. Fix the question (which variable, which direction) and the analysis before listening; write it down.
2. Make the files with one documented process; sample-align; match level to 0.1 dB; publish the difference spectrum.
3. Include a positive control (a difference known to be just audible, e.g. 0.5 dB at 10 kHz, or the same filter moved
   to 15 kHz) and a negative control (identical files).
4. Train with feedback until the positive control is passed reliably.
5. Use 2AFC once the direction is known, ABX before; at least 40 trials per condition per listener, more for small d'.
6. Blind the selection (software randomisation, no names, no visual impulse responses); log every trial with time.
7. Report per-listener results, the pooled result, d', bias, and every condition tried.
