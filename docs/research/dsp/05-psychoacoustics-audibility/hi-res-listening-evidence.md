# High-resolution audio: the controlled listening evidence, study by study

**Summary.** Pooling every published direct-discrimination test of "CD quality (16/44.1 or 16/48) against something
more", the proportion of correct answers is about 53 % (Reiss 2016: 18 studies, 12,645 trials), and about 52 %
(95 % CI 50.1-54.0 %) once the two Meridian-authored studies and the three that compared *undithered* 16-bit are set
aside (computed here). The effect is real at group level in the sense that it is not zero, but it is small, it is
carried by a few trained-listener studies, and no single positive result has been independently replicated. Tests
of format against format (DSD against PCM) and of upsampling filters against each other are fewer and weaker still.

## Contents
1. What is being asked, and the grading scale used here
2. Meyer and Moran 2007 and its critics
3. Reiss 2016 meta-analysis: what it did, what it found, and a re-analysis
4. The individual laboratory studies (table, with grades)
5. The Meridian studies: Jackson, Capp and Stuart 2014 and 2016
6. DSD against PCM
7. Brain-response ("indirect") studies: pointer
8. Community blind tests: Archimago, AIX/Waldrep, Amir, Hydrogenaudio, PCABX
9. What this body of evidence does and does not show
10. What would settle it

The engineering notes already have the Reiss abstract figures and Nittono's summary of them ([windowed sincs](../../engineering/windowed-sinc.md)), Meyer and Moran as a loop-insertion
null, and a binomial ABX power table ([measurement](../../engineering/measurement-method.md)). This file goes study by study and re-analyses the numbers.

---

## 1. The question and the grades

"High resolution" studies ask one of three different questions, and mixing them is the main source of confusion:

- **Q1, bandwidth:** can a listener detect that content above about 20-22 kHz has been removed (a low-pass, a
  resampling round trip, a 44.1 kHz A/D/A loop)? This is the question for our chain's *output* sample rate and for
  the *reconstruction filter's cutoff*, because what we feed a DAC at 705.6 kHz carries nothing above the source's
  Nyquist except the filter's own transition-band leakage and images.
- **Q2, quantisation:** can a listener detect 16-bit requantisation (with or without dither) against 24-bit?
- **Q3, processing:** can a listener detect a specific filter (phase, length, steepness) applied to wide-band
  material? This is the question nearest to an upsampler's design. It is answered only by Jackson et al., by
  Nittono 2020 (indirectly), and by amateur tests; see `filter-phase-and-ringing-audibility.md`.

Grades used throughout this folder:

| grade | meaning |
|---|---|
| A | controlled, adequately powered, preregistered or replicated by an independent group |
| B | sound single study: double-blind, level-matched, stated stimuli and system, appropriate statistics |
| C | blinded but weak: small N, uncontrolled playback, preference-only, uncorrected multiple comparisons, conflict of interest unmitigated |
| D | anecdote, unblinded, or self-administered with no audit trail |

## 2. Meyer and Moran 2007 [meyer-moran2007] [bas-mm-explanation]

**Design.** A 16/44.1 A/D/A loop (a professional HHB CD recorder in monitor mode) was switched in and out of the
analogue output of SACD and DVD-A players, with an ABX comparator, level-matched to under 0.1 dB per channel through a
custom line stage (flat within 0.02 dB, 20 Hz-20 kHz). About 60 Boston Audio Society members and others took part
over about a year on four systems: a living room (Adcom/Carver/Snell, ambient 19 dBA), a mastering facility, a
university studio, and an audiophile room with Quad ESL-989s. Reference gain: a 1-kHz octave band of noise
recorded at -16 dBFS gave 85 dB SPL at the listening position; some classical material was played 5-7 dB higher.

**Result (b).** 276 correct of 554 trials, 49.82 %. Subgroups: audiophiles/professionals 246/467 = 52.7 %;
women 18/48 = 37.5 %; listeners who could hear tones above 15 kHz (the same people as those aged 14-25) 116/256 =
45.3 %. Best single run 8/10; two runs of 7/10.

**Positive control (b).** With no signal and gain raised 14 dB above reference, two subjects scored 10/10 at
detecting the loop by its noise floor (paper). The BAS follow-up page adds 9/9 and 6/6 at +20 dB on a quiet passage
of room tone, and 15/15 by one author at +10 dB, where the loudest passage would have peaked near 111 dB SPL.
Their reading: "the vast majority of productions have a minimum noise level that swamps the residual noise in the
CD link" [bas-mm-explanation].

**Critiques.**
1. *Stimuli may not have contained high-resolution content* (Reiss, Dranove, Waldrep): many SACD/DVD-A releases of
   that era were made from PCM or analogue masters, SACD's DSD noise rises steeply above 20 kHz, and SACD players
   filter at 30-50 kHz [reiss2016 §2.2]. This is a fair point against "hi-res is never audible"; it is not a point
   against "a 16/44.1 bottleneck is inaudible on typical commercial hi-res releases", which is what was tested. In their reply the authors say none
   of the discs were reissues of old material, and give the score on recent demonstration-quality recordings alone: 109/240 = 45.4 % [dranove2010].
2. *Not a controlled experiment* (Reiss): variable numbers of trials per subject, no randomisation of which source
   was A and which B ("A was always the DVD-A/SACD"), mostly untrained listeners. The authors replied that they "did
   not set out to do a rigorous statistical study", that the total was better not cited because the trials are not independent, and that "the probability of a type II error in our
   results is too high for us to be able to state with authority that no difference can be heard" [dranove2010]. So the authors themselves do not claim proof of inaudibility.
3. *Implausible score distribution* (Dranove 2010, extended by Reiss): with at least 55 subjects doing 10-trial
   runs, chance alone predicts more than three runs of 7/10 or better (probability of three or fewer: 0.97 %), and
   non-audiophiles scored 30/87 (p = 0.0025, *below* chance), giving a significant audiophile/non-audiophile
   difference (χ² p = 0.0018) [reiss2016 Table 3]. Below-chance scoring means answers were not independent coin
   flips; it is a sign of something systematic in the procedure (for example a cue that some listeners read
   backwards), not evidence for either side. The reply [dranove2010] adds subgroups that are all near or below 50 %: hearing to 15 kHz 94/212 (the 2007 paper has 116/256 for
   it, unexplained), students tested together with Meyer switching 44/104, a quiet room mostly alone 50/108, first six trials 46 %, last six 53 % (so no sign of fatigue). None differs from 50 % by itself
   (two-sided p from 0.11 to 0.53, computed). (e)/(f): a sub-chance group in an ABX test usually means a real cue
   interpreted inconsistently, which if anything argues that *something* differed.

**Grade: B** for "a 16/44.1 loop inserted into typical commercial hi-res playback is not detected at normal levels";
C for any broader claim. The positive control is the study's strongest and least-cited part: it shows the
listeners and systems *could* detect the loop's 16-bit noise floor when the gain made it audible. (The paper says only that
the loop had no noise shaping; it does not say whether or how it was dithered.)

## 3. Reiss 2016 meta-analysis [reiss2016]

**What it did.** A systematic citation-chasing search found 80 relevant references, 51 describing perceptual
studies; 21 were direct discrimination studies, 18 had usable data (3 excluded for reporting: Ashihara and Kiryu,
Bulla 2015, Mortberg). Brain-response studies, perceptual-limit studies (thresholds, temporal resolution) and
format-against-format comparisons were excluded. Ratings studies (King 2012, Repp 2006) were *converted* into
two-alternative outcomes by rules fixed a priori (for King: a trial counts as correct if 192 kHz was ranked nearer
the live feed than 44.1 kHz). Meta-analysis by inverse-variance and Mantel-Haenszel, fixed and random effects,
continuous (per-participant mean) and dichotomous (trial count) forms. Published open access in JAES (read in full
from the Queen Mary repository copy).

**Per-study trial counts (Reiss Table 2C, b).**

| study | correct / trials | % | one-sided p | Reiss bias note |
|---|---|---|---|---|
| Plenge 1980 | 1367/2580 | 52.98 | 1.3e-3 | Type II |
| Muraoka 1981 | 542/1060 | 51.13 | 0.24 | neutral |
| Oohashi 1991 | 392/800 | 49.00 | 0.73 | neutral |
| Yoshikawa 1995 | 85/132 | 64.39 | 6.0e-4 | neutral |
| Theiss 1997 | 38/51 | 74.51 | 3.1e-4 | neutral |
| Nishiguchi 2003 | 489/920 | 53.15 | 0.030 | Type II |
| Hamasaki 2004 | 944/1848 | 51.08 | 0.18 | neutral |
| Nishiguchi 2005 | 418/864 | 48.38 | 0.84 | Type II |
| Repp 2006 | 42/86 | 48.84 | 0.63 | Type II |
| Meyer 2007 | 276/554 | 49.82 | 0.55 | Type II |
| Woszczyk 2007 | 54/114 | 47.37 | 0.74 | Type II |
| Pras 2010 | 368/707 | 52.05 | 0.15 | neutral |
| King 2012 | 34/61 | 55.74 | 0.22 | Type II |
| Kanetada A 2013 | 62/108 | 57.41 | 0.074 | **Type I** (undithered 16-bit) |
| Kanetada B 2013 | 135/224 | 60.27 | 1.3e-3 | **Type I** (undithered 16-bit, 48 kHz throughout) |
| Jackson 2014 | 585/960 | 60.94 | 6.4e-12 | neutral |
| Mizumachi 2015 | 86/136 | 63.24 | 1.3e-3 | **Type I** (undithered) |
| Jackson 2016 | 819/1440 | 56.88 | 1.0e-7 | neutral (then "under review", see §5) |
| **total** | 6736/12645 | 53.27 | 1e-13 | |

**Headline results (b, as reported).** Random-effects, continuous, 17 studies: 52.7 % [51.0, 54.4]; fixed effect
51.4 % [50.7, 52.2]. Dichotomous, 18 studies: random 54.4 % [52.1, 56.6], fixed 53.3-53.4 %. Treating the 32
conditions as separate studies: 54.8 % [53.0, 56.7]. Sample rate only (14 studies): 52.5 % [50.8, 54.3]. Every
variant p < 0.01 (Table 5). **Training** split the studies sharply: the trained subgroup was homogeneous (I² = 0 %,
p = 0.59) and strongly positive; the untrained subgroup's spread was also compatible with chance (I² = 23 %, p = 0.23:
"may still be attributed to statistical variation"); almost all the heterogeneity lies between the two groups (I² =
95.5 %, p < 1e-5).
The forest-plot values are in a figure, not in the text; press coverage quotes Reiss as saying trained listeners
were right "about 60 percent of the time" [qmul-press-2016] (secondary). Long stimuli/intervals (≥ 30 s): 57 %
against 52 % for short, p = 0.04 (confounded with training). Same/different (1IFC) against ABX-type tasks: 0.02 against
0.05 above chance, overlapping CIs. Funnel plot asymmetric overall (possible publication bias), largely explained
by the training split.

**Re-analysis (e, computed here, `scripts/reiss_reanalysis.py`, output `scripts/reiss_reanalysis.out`).** My
DerSimonian-Laird random-effects estimate on the Table 2C counts reproduces Reiss's dichotomous random-effects
figure (54.36 % [52.13, 56.59] against the published 54.4 % [52.1, 56.6]), so the table is internally consistent. Then:

| set | k | trials | pooled % | random-effects % [95 % CI] | I² |
|---|---|---|---|---|---|
| all | 18 | 12645 | 53.27 | 54.36 [52.13, 56.59] | 80 % |
| without Jackson 2014/2016 (authors employed by Meridian, which sold the MQA system the results were used to promote) | 16 | 10245 | 52.04 | 53.26 [51.19, 55.33] | 70 % |
| without the three undithered-16-bit studies | 15 | 12177 | 52.99 | 53.48 [51.17, 55.78] | 82 % |
| without both | 13 | 9777 | 51.64 | 52.03 [50.07, 53.98] | 65 % |
| 2000 and later only | 13 | 8022 | 53.75 | 54.13 [51.41, 56.85] | 80 % |

**Later studies added (e).** Reiss's table ends in 2016 and does not hold Waldrep 2020 (§8) or Nittono's ABX (§4). Adding Waldrep with tracks as the unit (equal to about 1,105 independent trials) and Nittono's 320/608
gives 54.2 % [52.2, 56.2] for all 20, and **52.3 % [50.6, 53.9]** without the Meridian and undithered studies (Hartung-Knapp [49.8, 54.7]). The picture does not change.

Two harder checks. With the Hartung-Knapp-Sidik-Jonkman interval, preferred when studies are few and
unequal, the five rows become [51.4, 57.3], [50.2, 56.3], [50.3, 56.7], **[49.1, 55.0]** and [51.1, 57.2]: the "without both"
row no longer excludes chance. And the 95 % *prediction* interval, the range in which the true score of a new study of this
kind would fall, is 46 to 63 % for all 18 and includes 50 % in every row: the pooled result does not say that the next good
experiment will find anything. With Kanetada's trial counts as printed in the papers (note 1 in §4) the overall estimate moves
from 54.36 to 54.24 %.

So the overall effect survives every single exclusion under the usual interval, but the pooled *size* is about 52 % once the studies most
open to a non-format explanation are removed, and its lower confidence bound then touches 50 %. Two further
caveats (f): (1) the dichotomous analysis treats every trial as independent, while trials within a listener are
correlated; that understates the standard errors, which is why Reiss also ran the per-participant (continuous)
analysis, and that one is weaker (52.7 %). (2) I² of 65-80 % means the studies are not measuring one common effect;
a pooled mean of heterogeneous experiments says little about any particular one.

**What it means in trials (e).** A true 52.7 % listener needs about 2,100 trials for 80 % power at one-sided
α = 0.05; a 55 % listener about 620; 60 % about 155; 70 % about 39. No home test ever runs 2,000 trials, so the
Reiss-sized effect is *undetectable* by any individual test of the usual size; the published individual "nulls" are
therefore uninformative about an effect of that size, and the positive individual results are informative only if
their effect is much larger (≥ 60 %) than the pooled mean.

**Critiques and reception.**
- Reiss's own limits: no study used headphones; bit depth effectively untested (the strongest bit-depth results
  used undithered requantisation, which adds signal-dependent distortion that a properly dithered 16-bit file does not
have); filter choice
  not examined; and "no research group has mirrored the test design of another team" [reiss2016 §4.4].
- The AES journal forum thread on the paper has one substantive question (how one trains for an unknown cue) and
  Reiss's answer that training meant practice with feedback and guidance on what to listen for, and quoting four
  studies' training procedures. One is Jackson 2014 (checked): listeners first heard a deliberately obvious filter "with a
  frequency transition band spanning 8-10 Hz"; the paper itself prints Hz, which can only mean kHz [aesforum-reiss-591]
  [jackson2014 §2.6]. That paper calls its listeners "non-expert" and the training "minimal", so Reiss's "trained" group is
  not a group of experts.
- (f) The training effect is the paper's most important and least robust finding: "trained" studies are few,
  small, mostly Japanese and Meridian work with long stimuli, and they are also the studies with the Type I risks
  above. Training on the *specific difference* is what makes a listener sensitive, but it also teaches cues that
  may be artefacts of the processing used to make the low-resolution version. Reiss's call for an independent
  replication of a high-profile positive result is still unmet as far as I could find (searched 2026-12-21).

**Grade: B** (method sound and reproducible from its table; conclusions about training and duration are
observational subgroup contrasts, not tested causes).

## 4. The laboratory studies, graded

Only those I could read at least in abstract or in a reliable secondary description are characterised beyond the
table above. Unread primaries are listed in [still to read](../still-to-read.md).

| study | design (as far as read) | result | grade | read |
|---|---|---|---|---|
| Plenge et al. 1980 [plenge1980] | bandwidth limitation of broadcast audio (15 kHz vs wider), German radio test | 52.98 % over 2580 trials; authors concluded no significant effect, Reiss's pooled binomial says p = 0.0013 | C | secondary (Reiss) |
| Muraoka, Iwahara, Yamada 1981 [muraoka1981] | low-pass at several cutoffs, short stimuli | 51.1 %; their oft-quoted conclusion is that 20 kHz suffices for almost all listeners | C | secondary |
| Yoshikawa et al. 1995 [yoshikawa1995] | 96 vs 48 kHz, AXY, trained with DAT tapes | 64.4 % of 132; several individuals significant | C (small N) | secondary |
| Theiss & Hawksford 1997 [theiss1997] | 24/96 vs 16/48, blindfolded subjects, phantom-source task | 74.5 % of 51 pooled: one subject 94.1 % on 96/24 vs 48/16; two subjects together 64.9 % on 96/16 vs 48/16 | C (n of subjects 1-2) | secondary |
| Nishiguchi/Hamasaki (NHK) 2003-2009 [nishiguchi-phd2009] [nishiguchi2009] | music with and without >21 kHz through separate amplifiers and super-tweeters, distortion measured; three experiments, note 2 | exp. 1: 36 people, no source significant, the one good listener (75 %) failed the retest; exp. 2: 13 people, 2 of 39 listener-source tests significant, not repeated with 20 s excerpts; exp. 3: 48k, 192k and DSD not told apart | B (the best-documented wide-band work found) | full (doctoral thesis, Japanese) |
| Woszczyk et al. 2007 [woszczyk2007] | which digital system best matches analogue | 47.4 % (below chance); condition-dependent | C | secondary |
| Pras & Guastavino 2010 [pras2010] | 16 expert listeners, ABX, 5 excerpts recorded at 88.2 and at 44.1 kHz with the same chain, plus 88.2 downsampled to 44.1 | abstract: overall discrimination of 88.2 vs its downsampled version, and of native 44.1 vs 88.2 for the orchestral excerpt; Reiss's pooled count 52.05 %, p = 0.15; 3 of 16 listeners anti-discriminated | B- | abstract + Reiss |
| King, Leonard, Levitin 2012 [king2012] | rank 44.1/96/192 kHz and a live feed | null as ranked; 55.7 % after Reiss's conversion | C | secondary |
| Kanetada, Yamamoto, Mizumachi 2013 A/B [kanetada2013] [yamamoto2013] | A: 27 people judge which of two versions sounds *better*, 192/24 jazz against 48/16 ("CD"), "same" counted as wrong; B: 28 people say same or different, 24 against 16 bit at 48 kHz; one piece of music, up to four listeners at a time; no mention of dither | A 57.4 %, B 60.3 % | C for both, B only just (note 1) | full (both the English conference paper and the Japanese journal paper; both open) |
| Mizumachi et al. 2015 [mizumachi2015] | in-car, hi-res vs CD; long intervals; training with group discussion of cues | 63.2 % of 136; undithered | C | secondary |
| Jackson et al. 2014, 2016 | see §5 | 61.3 % (Reiss: 60.9 %), 56.9 % | B- (COI) | 2014 full; 2016 secondary (Reiss) |
| Nittono 2020 [nittono2020] (not in Reiss: later) | 50-ms noise bursts at 192/24 vs the same through a 44.1 kHz round trip; preregistered; ABX 16 trials × 38 listeners | ABX mean 52.6 % (320/608), individuals 25-81 %, 4 of 38 at 12/16 or better (chance predicts 1.5; P(4 or more) = 0.057, computed); MMN dz = 0.22, one-tailed p = 0.094, BF₁₀ = 0.72, i.e. BF₀₁ = 1.39, which favours neither side; the 11 kHz positive control was heard 99.3 % of the time | B+ (preregistered, 38 of 44 recruited analysed, powered for dz = 0.3); **inconclusive**, leaning null | full |
| Ohwan and Nittono 2021 [ohwan2021] (later than Reiss) | 24 listeners, 0.1 ms clicks, uncut vs cut at 22 kHz and at 11 kHz, brainstem responses and discrimination | no effect of either cut on five brainstem waves or on the middle-latency response; ABX: 22 kHz cut not distinguished, 11 kHz cut distinguished. The first author's master's thesis [ohwan-master2021] adds 6 listeners with real 48 and 24 kHz sampling (same pattern) and an EEG experiment with forest sounds in which removing >22 kHz changed nothing, against the hypersonic claim | B (null, simple clicks only) | abstract + thesis summary (Japanese) |

**Note 1: Kanetada's numbers, checked against both published versions (b, e).** (i) A is a quality judgement scored as
"correct" when the listener preferred the richer format; it is not a discrimination test. (ii) B's trials are described in
two ways. The Japanese paper says 24 and 16 bit "in both orders, randomly repeated twice, four trials", which means every
pair was a *different* pair; then there is no false-alarm rate, and 60.3 % "different" answers cannot show that anybody
heard anything. The English paper says "four paired-stimuli patterns with permutation", which may mean two identical and
two different pairs. Only the authors can say. (iii) Both papers give 27 × 2 = 54 judgements for A and 28 × 4 = 112 for B;
Reiss's table has 108 and 224, twice as many, at the same percentages. Neither source is clean: 60.3 % is impossible with
112 trials (67 is 59.8 %, 68 is 60.7 %) and exact with 224 (135), so Reiss may have had better figures from the authors.
With the papers' counts, A is not significant (p = 0.17) and B is p = 0.015 instead of 0.0013. (iv) Listeners sat four at a
time and could talk to each other in training. The effect on Reiss's pooled result is small; the effect on "16-bit
truncation is audible" is large, because B was its only isolated test.

**Note 2: what the NHK thesis adds (b, e).** Its trial counts identify three of Reiss's rows: experiment 1 with its retest is
800 + 120 = 920 (Nishiguchi 2003), experiment 2 is 1248 + 600 = 1848 (Hamasaki 2004), and two arms of experiment 3 are 864
(Nishiguchi 2005). They are one research programme with one system, not three independent studies. In experiment 2 two
music students told apart a Japanese lute (chikuzen biwa) with and without its >21 kHz part (levels to 70 dB SPL, excerpts
of 85-120 s; two-sided p = 0.020 and 0.007). The thesis reads this as a possible effect of long exposure. But it made 39
such tests, so about two at p < 0.05 are expected by chance and p = 0.007 or better turns up somewhere in 24 % of such
sets (e); the same two people were at chance with 20 s excerpts (168/360 for three listeners), and neither could hear
22 kHz at 90 dB SPL.

(f) The single best-designed study in the whole set for *our* question (does a 44.1 kHz band limit and its
anti-alias filter's ringing matter on transients?) is Nittono 2020. It did not find an effect, and it does not exclude
one: its Bayes factor is near 1 and its confidence range includes the study's own smallest effect of interest
(dz = 0.3). It used one stimulus type at 62 dB(A), listeners aged 19-23 whose upper limits were 14-19 kHz, loudspeakers,
and an undithered requantisation in the round trip. The same laboratory's click experiment [ohwan2021] is the nearest thing
to a direct test of a steep 22 kHz filter's ringing on a transient, and listeners could not hear it.

## 5. The Meridian studies: Jackson, Capp and Stuart 2014 and 2016 [jackson2014] [jackson2016]

The 2014 paper has now been read in full (2026-12-22); this section replaces one written from its abstract, the authors' forum
reply and Reiss's table. Everything in it is from the paper unless marked. The 2016 paper is still unread.

**Status (b).** AES convention paper 9174, 12 pages, all three authors at Meridian Audio. It carries a "Best Peer-Reviewed Paper
Award", but its own first page says that only the abstract and a 750-word precis were reviewed: "The complete manuscript was not
peer reviewed." The authors call it "a small pilot study".

**What was compared.** Always the untouched 192 kHz/24-bit recording against the same recording with a low-pass filter in it, both
played at 192 kHz. No downsampling was done. Two linear-phase FIR filters, each with three endings:

| | 44.1k filter | 48k filter |
|---|---|---|
| transition band | 21,591-22,050 Hz (459 Hz) | 23,500-24,000 Hz (500 Hz) |
| taps at 192 kHz, total length | 1629, 8.5 ms (±4.25 ms) | 1496, 7.8 ms (±3.9 ms) |
| passband ripple, stopband | at most ±0.025 dB, 90 dB | the same |
| output word | 24 bit with TPDF dither; or 16 bit without dither; or 16 bit with RPDF dither | the same |

There was no 16-bit condition without a filter, no TPDF-dithered 16-bit condition, no minimum-phase filter, no apodizing filter and
no gentle filter. "Minimum-phase filters and apodizing filters" and TPDF are listed as future work.

**Playback.** MacBook Air, USB, Meridian 818v2, a pair of Meridian DSP7200SE digital loudspeakers, response to 40 kHz, measured at
2 m; a "silent and soundproof" listening room. 105 dB SPL for digital full scale; the loudest passage peaked at 102 dB SPL. Listeners could
adjust the level by a dB or so. The paper cites Ashihara and Kiryu's warning about loudspeaker intermodulation, but reports no
intermodulation measurement of its own system. **Music:** one recording, the finale of Haydn's string quartet op. 76 no. 5 (2L),
with content to at least 40 kHz, cut into 17 phrases of about 12 s.

**Listeners and task.** Eight listeners, seven of them men, aged 25 to 65, "most" audio engineers, hearing not tested. The summary calls them
"non-expert listeners who received minimal training". (Corrected: this file called them trained audio-engineer listeners.) The training
was: hearing the piece at most twice; labelled pairs with an obvious filter, printed as "8-10 Hz", which must mean kHz; and before each
block up to nine labelled pairs of that block's own condition. Each trial played the unfiltered phrase first, then X, which was either
identical or filtered; the answer was same or different, with free repeats and feedback after every trial. Twelve trials to a block,
the first two not counted; two blocks per condition per listener, so 160 trials per condition and 960 in all.

**Results per condition.** The paper gives the scores only as a figure; they were read here from its vector drawing, and all land on whole
numbers of trials. t and p are the paper's Table 2; the last two columns are computed here (e, `scripts/jackson2014_check.py`).

| # | condition | correct of 160 | % | t, p in the paper | exact binomial p against 50 % | Holm-corrected for six |
|---|---|---|---|---|---|---|
| 1 | 44.1k filter, 24 bit | 100 | 62.5 | 2.49, 0.012 | 0.0010 | 0.006 |
| 2 | 44.1k filter, 16 bit, no dither | 97 | 60.6 | 1.92, 0.037 | 0.0044 | 0.013 |
| 3 | 44.1k filter, 16 bit, RPDF | 97 | 60.6 | 2.00, 0.032 | 0.0044 | 0.013 |
| 4 | 48k filter, 24 bit | 96 | 60.0 | 1.58, 0.067 | 0.0070 | 0.013 |
| 5 | 48k filter, 16 bit, no dither | 99 | 61.9 | 2.12, 0.025 | 0.0017 | 0.008 |
| 6 | 48k filter, 16 bit, RPDF | 99 | 61.9 | 2.55, 0.011 | 0.0017 | 0.008 |

The total is 588 of 960, 61.25 %. (Reiss's table has 585, 60.94 %; the difference is unexplained and changes nothing.)

**What the result shows (b, e).**
- *Something in the filtered versions was detected.* All six conditions are above 50 % by an exact test, also after correction for six
  tests, which the paper itself does not make. The effect is small: 61 % here is d' of about 0.57 for a listener who judges X against a known
  reference.
- *It was the filter condition, not the 16 bits.* Over all sections the three word-length endings score 196, 196 and 196 of 320, and
  the two cutoffs 294 and 294 of 480. The paper's own analysis of the full data finds "no significant effects or
  interactions". The 95 % interval on such a difference is about ±7 points, so a small added effect is not excluded, only not seen.

**What it does not show.**
- *That 16-bit quantisation is audible.* The paper's conclusion 2 ("16-bit quantization with and without RPDF dither can have a
  deleterious effect") does not follow: every 16-bit condition also contained the filter, which scored the same alone.
- *That RPDF dither masks the difference.* The paper says so for three "high-yield" phrases, but its overall test there is not
  significant (p = 0.097), and the two differences (0.129 and 0.136) are *smaller* than its own least significant
  difference (0.1394).
- *That longer ringing is worse.* In the same three phrases the 48k filter, the one with the **shorter** ringing and the higher
  cutoff, was detected *more* often (p < 0.029). The authors call this "perhaps surprising". The phrases were chosen after seeing
  the scores (0.71, 0.71 and 0.77 correct; the worst was 0.46), and 17 equal phrases would spread that far by chance in about 6 % of
  such experiments (e). Conclusion 3, that the findings are "consistent with" blurring by long filters, was reduced by the authors on the
  forum: "we do not claim that our results support this hypothesis" [aesforum-9174].
- *Which property was heard.* See below.

**Weak points of the statistics (e).** (1) The paper says its t-tests are against 56.25 %, which it gives as the binomial's p < 0.05 point for 160 trials. The printed t values
do not fit that: with the means and error bars of its own Fig. 4 all six correspond to a null of 52.0 %. Against 56.25 % none would be
significant (p from 0.08 to 0.24); against 50 % all six are, condition 4 included. I cannot explain the 52. (2) The 16 blocks are treated as
independent although they come from eight people; no score per listener is given, so one or two able
listeners could carry everything. (3) The proportion of identical trials, hits and false alarms are not given. The 50 % chance
level holds only if identical and filtered trials were equally likely, which one would expect but the paper does not say. (4) One piece
of music.

**A candidate cue the paper does not discuss (e, inference).** Its tap counts are exactly what an *equiripple* design needs for ±0.025 dB and
90 dB (rebuilt here: ±0.0248 dB, -90.1 dB). Such a filter does not only cut above 21.6 kHz. Its passband ripple makes a pair of echoes
*inside* the audible band: -58 dB at ±4.2 ms for the 44.1k filter, -60 dB at ±3.8 ms for the 48k filter. The paper's Fig. 2 matches the
rebuilt filter as far as it is drawn (±3.7 ms), which is just short of the echo. Compare the candidates with what listeners are known to
detect: the content removed above 22 kHz peaks at about 52 dB SPL (at 23 kHz, read from the paper's Fig. 3), at least 23 dB below any measured threshold
above 20 kHz [ashihara2006]; the echo is about 18 dB below the threshold of a click 5 ms before a click [feth1977]. On those figures neither
should be audible, and the echo is no worse a candidate than the lost band. It is a property of this design, not of band limiting. Untested.

**Published criticisms, checked against the paper.**

| criticism | by | the paper's text |
|---|---|---|
| the abstract's conclusion ("audible signals that cannot be encoded transparently by a standard CD") goes beyond the data | Heinzmann [aesforum-9174] | holds. No downsampling and no properly dithered 16-bit version was tested; the authors later wrote that they "did not set out to examine the CD format as such" |
| conclusions 1 and 2 are supported, 3 and 4 speculative | Heinzmann | 1 holds for these filters. For 2 Heinzmann was too generous (see above). 3 and 4 as Heinzmann says |
| no TPDF dither in the 16-bit conditions | Heinzmann, Krueger [aesforum-9174] | holds; the paper says it "would normally recommend TPDF" and used the others "as a probe". It turns out not to matter, since 16 bits added nothing |
| transition band of about 500 Hz is atypical, real chips have about 2 kHz | Krueger, Heinzmann, [ha-107124-p425] | the width holds (459 and 500 Hz). The paper claims "a reasonable match" to good converters without data; its one example is a mastering resampler (Adobe Audition CS6, 4164 taps), which is longer still. So it speaks for steep mastering filters, not for typical chips |
| the criticism of ABX ("cognitive load") has no evidence behind it | Heinzmann | holds; conceded by the authors on the forum as "perhaps over-reaching" |
| 21-24 kHz ringing can matter only if something folds it into the audible band | Robinson [ha-107124-p425] | not addressed: no intermodulation measurement. But the removed content is so weak (about 52 dB SPL at most) that intermodulation of it is an unlikely cue too |

**Conflict of interest.** All three authors were Meridian employees, and the loudspeakers and processor were Meridian's; Stuart and Craven's
MQA, launched in the same period, rested on the argument that conventional filters "blur" the time structure of the signal and
that MQA's apodising, leaky filters reduce this (the "blur" concept is set out in Melchior's JAES review [melchior2019 §5.2]);
the Jackson papers were cited in that argument. A conflict does not make the data wrong; it makes independent replication
the precondition for relying on it, and none exists.

**What it means for an upsampler (f).** It is still the only controlled test found in which a steep digital low-pass near 22 kHz,
put into wide-band material, was detected above chance.
- *Our 12,207-tap filter against sinc-Mx: nothing changes.* The study never compares one filter with another at the same passband. It
  compares a filter with no filter, on material that has content above 22 kHz. A 44.1k file has none left, and the two filters give the same output below
  21 kHz (topic 02). The only comparison of ringing length in it is small (8.5 against 7.8 ms), confounded with the cutoff,
  null over the whole data and in the "wrong" direction in the chosen phrases. It supports neither "shorter is better" nor "longer is better".
- *It does not favour the shorter filter by resemblance either.* Between 0.5 and 3.5 ms the 12,207-tap filter's tail (-36 to -74 dB
  re the peak) is almost the same as that of the filter that was detected (-37 to -70 dB); an ideal sinc at 21.025 kHz decays more slowly (about -53 dB at 3.5 ms)
  (e). If band-edge ringing were the cue, both would have it. If the ripple echo were the cue, neither would: a long windowed sinc's is far below anything audible.
- *Apodizing: no evidence for or against.* It was not tested. Citing this paper for apodizing or minimum phase is wrong.

Grade: **B-**, unchanged, for "a steep equiripple filter in a wide-band chain is detectable" (blind, well-documented chain, exact filter
specification; eight listeners, one piece, in-house, unreplicated). **No support** for its claims on 16 bits, RPDF dither and long filters.

**Jackson 2016.** 819/1440 = 56.9 % (Reiss's table), "Further investigations of the audibility of digital audio filters in a
high-fidelity playback system", then under review; I found no published version, and AES's author page lists only the 2014 paper [aes-author-jackson]. The authors announced "different filters (including both
shorter and minimum-phase designs)" [aesforum-9174], so this is the one that could bear on length and phase.

## 6. DSD against PCM

- **Blech and Yang 2004** (Erich-Thienhaus-Institut Detmold, AES 116, paper 6086) [blech2004]: ABX of DSD64 against
  DVD-Audio PCM (Reiss states 176.4 kHz/16-bit; the paper's widely repeated description is 24-bit, unverified) on
  the same recordings; listeners "generally did not perceive a difference", the best results coming from those
  who used headphones [reiss2016 §1.3.2]. Waldrep's 2014 summary of the paper adds the design [realhd-p3797]: the
  paper's title gives 24-bit/176.4 kHz PCM; new stereo and surround recordings made for the test with Schoeps
  capsules (response to 50 kHz), one dCS 904 converter for both formats, chain otherwise identical; double-blind
  ABX; 145 tests by 110 participants (43 women, 67 men, aged about 20 to over 75, mean 32.9) over 28 days,
  including recording engineers, music students and musicians; "hardly any of the subjects could make a
  reproducible distinction" (abstract). Grade B- (design sound and N large; per-listener trial counts and power not
  seen; read via two secondary sources).
- **Marui et al. 2014** (AES 136) [marui2014]: significant discrimination between PCM 192/24 and DSD, but
  "closer inspection of the experimental set-up revealed that the two formats were subject to different processing,
  most notably, different filtering of the low frequency content" [reiss2016 §1.3.2]. Grade C (confounded).
- **Nishiguchi 2009, experiment 3 (NHK)** [nishiguchi-phd2009] (read in full): 48/24, 192/24 and DSD64 recorded in parallel
  from ordinary microphones (so almost nothing above 20 kHz), the same converter model with the same firmware for all
  three, levels within 0.05 dB; same/different with equal numbers of same and different pairs; four music students, a
  violinist from one of the recordings and a recording engineer; three pieces, 24 trials for each listener, piece and
  comparison (1,296 in all). Highest single score 66.7 % (75 % needed): no format told from another. Grade B (small panel,
  well controlled). It agrees with Blech and Yang.
- (f) No controlled test I could find isolates *the conversion* our chain would do (PCM upsampled and
  delta-sigma-modulated to DSD256/512 against the same PCM at 705.6k into the same DAC). Every DSD/PCM comparison
  confounds the modulator with the DAC's different internal paths for the two inputs. See `07-delta-sigma-dsd/`.

## 7. Brain-response studies

Oohashi's "hypersonic effect" and its replications measure EEG/PET/behaviour rather than discrimination; Reiss
excluded them on purpose. They are graded in `hearing-limits-and-ultrasound.md` §4.

## 8. Community blind tests

These are the tests most quoted on forums. Their common weaknesses: uncontrolled playback chains, self-selection,
one trial per excerpt per listener (so a rare able listener is invisible), preference rather than discrimination,
and files that can be analysed. Their strength: large N and real-world systems.

| test | design | result | grade |
|---|---|---|---|
| Archimago 2014, 24-bit vs 16-bit [archimago2014-24v16] | 3 classical excerpts from 24/96 masters; 16-bit by flat TPDF in Audition, stored in 24-bit container at the same rate; "which is 24-bit"; 140 respondents | exactly 50/50 on two tracks; Bozza n.s. the wrong way (p = 0.28); all-three-right 20 vs all-three-wrong 21 vs 17.5 by chance; high-end systems, headphones, confident listeners no better | C |
| Archimago 2015, linear vs minimum phase upsampling [archimago2015-linmin] | SoX `rate -v -s` vs `-v -s -M`, 44.1 → 176.4, three 60-s excerpts, RMS matched to 0.01 dB, canary spikes planted; 45 valid respondents | no preference beyond chance (55.6 % min, 55.6 % lin, 48.9 % min on the three); one uncorrected subgroup p = 0.032 among ~12 tests | C |
| Archimago 2017, MQA core decode + MQA-like render vs hi-res PCM [archimago2017-mqa] | 3 tracks from 2L, 83 respondents | coin flip pooled; an ABX 10/10 was traced to a differently placed end fade | C |
| AVS/AIX 2014 and Amir's ABX logs [wbf-amir2014] [realhd-p3499] | AIX 96/24 tracks vs AIX's own 44.1/16 round trips; foobar ABX | Amir: 13/13, 7/7, 10/11, 12/12, 25/30; critics found a ~10 ms time offset and a 0.2 dB gain patch in the down-converted files, and an IMD-diagnostic "keys" file | D for hi-res; C as evidence that ABX finds processing artefacts |
| Waldrep HD-Audio Challenge II 2019-20 [realhd-p6993] [waldrep2020] | 20 native 96/24 tracks vs 44.1/16 versions (gentle filter, TPDF) put back to 96/24; 427 respondents at home, median age 58; "which is hi-res" | read in full: 3364/6181 = **54.4 %** correct among answers given (23 % "no choice"). The paper calls this chance; its test is wrong, see below | C |
| Mound 2026, Audiophile Style [mound2026] | one listener, seven DACs compared in pairs through a hardware ABX box, levels matched to 0.1 dB, 96 kHz files so that the DACs' filters differ only above the audio band; 16 trials a pair, in-ear monitors | every pair significant, worst 13/16; the author: the differences are "small" and the result should not be generalised | D by this folder's scale (self-administered, one listener, trial logs in a table only), though better controlled than most; it says nothing about filters, which were taken out of the comparison on purpose |
| Hydrogenaudio TOS8, foobar ABX tradition [szynalski2009] | rule: claims need double-blind evidence and a sample | a norm, not a result | - |
| Krueger PCABX 1999-2008 [pcabx2006] | downloadable ABX training ladders and device-under-test files | no aggregate results published | - |

Two lessons from the community tests that matter for anyone testing at home (f):
1. **Tells beat format.** The most striking positive ABX results (Amir's, and the 10/10 in Archimago's MQA test)
   were traced to time offsets, level patches, or edit points, not to the format. A file pair must be sample-
   aligned, level-matched and produced by one documented process, with a published null difference.
2. **One trial per listener cannot find the rare able listener**, and the pooled 50 % is equally consistent with
   "nobody hears it" and "a few hear it and the rest guess".

**Waldrep 2020 is not a null (b, e; `scripts/reiss_reanalysis.py`).** The paper prints P = 0.72 for 3364 of 6181 and accepts the null hypothesis. The exact one-sided binomial is p = 2e-12.
That number is too good in turn, because the answers are not independent. By track the score runs from 41 % (123/301) to 69 % (221/318), far more than chance (p = 4e-14), and which file was A
or B was fixed for everybody, so a common leaning towards one file, for any reason, moves a whole track. With the 20 tracks as the unit the mean is 54.4 % [51.3, 57.6], p = 0.008. So there is a small,
real-looking excess of the usual size, and no way to say what caused it: files were at the listeners' homes, analysis tools were forbidden only on trust, and levels and lengths were matched by hand.
Experience, equipment price, room and age made no visible difference (figures only, no tests). It is evidence neither that hi-res is heard nor that it is not.

## 9. What the evidence shows and does not show

Settled (b, multiple studies):
- At normal listening levels with commercial music, untrained listeners do not reliably detect a 16/44.1
  bottleneck in a competent chain [meyer-moran2007] [archimago2014-24v16]. (Corrected: Waldrep 2020 was cited here as a third null; its score is 54.4 %, §8. "Not reliably" still fits.)
- The 16-bit noise floor *is* detectable at high gain in quiet passages [meyer-moran2007] [bas-mm-explanation];
  that is a level-dependent, computable effect (see `hearing-limits-and-ultrasound.md` §6).

Contested:
- Whether listeners given some training detect a 22 kHz band limit (with its filter) on wide-band music: positive in the
  Meridian work and in pooled trained-listener studies, not found in Nittono 2020 (inconclusive), Ohwan and Nittono 2021
  and NHK, no independent replication.
- Whether *undithered* 16-bit requantisation is audible on music at normal levels. One study isolates it, Kanetada B
  2013 (48 kHz throughout, 60.3 %), and its two published descriptions disagree about the trial count and about
  whether it had any identical pairs, without which its score cannot be interpreted (§4, note 1). Mizumachi 2015 changed rate and word length together. Jackson 2014
  put it on top of a filter and found nothing added: 196 of 320 correct at 24 bit, at 16 bit undithered and at 16 bit with RPDF alike (§5,
  read in the paper), although its conclusion 2 says otherwise. (An earlier version of this file listed it as
  settled and cited Jackson 2014 in favour: wrong.) The mechanism is certain, the audibility on music is not.
- Whether long stimuli help (Reiss's subgroup) or hurt (ITU's short-term-memory argument, BS.1116 practice).

Open:
- Which physical property is detected when a positive result occurs: content above 20 kHz (only for young
  listeners at high level), the filter's ringing or phase in the 18-22 kHz region, intermodulation of ultrasonic
  content into the audible band in tweeters and amplifiers (`artefact-audibility.md` §2), or residual processing
  tells, or, in Jackson 2014, the in-band echo of an equiripple filter's passband ripple (§5).
- Headphones: no study in the meta-analysis used them.

## 10. What would settle it

A preregistered, multi-site replication of a Jackson-type experiment by a group with no product interest: wide-band
192 kHz material with measured >20 kHz content, a measured playback chain with an IMD check (§2 of
`artefact-audibility.md`), filters specified exactly and published, the filtered and unfiltered files published
with their difference spectra, an ABX or 2AFC task with feedback training, a powered design (≥ 40 trials per
listener; enough listeners to estimate the proportion of able listeners, not only the mean), and a control
condition in which the same filter is applied at 30 kHz (out of band) so that a positive result can be attributed
to the band edge and not to the processing. Add the same cutoff with a ripple-free (windowed) filter, which separates the band edge from
the ripple echo, and report scores per listener with hits and false alarms: Jackson 2014 has neither. `listening-test-methodology.md` §7 gives the numbers.
