# 05 Psychoacoustics and audibility: what in a digital playback chain can actually be heard

Every study I could reach on whether listeners hear sample rate, word length, filter choice, phase, ringing,
jitter or DSD-vs-PCM was read, graded (design, number of listeners and trials, statistics, replication, conflict of
interest) and, where the paper gave numbers, re-computed. The claims were then checked a second time against the papers;
[`examination.md`](examination.md) lists what was wrong and what changed. The answer in one paragraph: the 44.1 kHz/16-bit
bottleneck is not reliably heard by ordinary listeners on music at ordinary levels; trained listeners, pooled, score
about 52-54 % instead of 50 % in direct comparisons (a real but tiny effect, never independently replicated in any
single study); the 16-bit noise floor *is* audible at high gain, which is a computable level effect; and for the
choices an upsampler makes (filter length, phase, apodizing, output rate, 24-bit dither or shaper) no independent
controlled test has shown an audible consequence so far, in most cases because nobody has run one. The physics computed
here says where each can act: two linear-phase filters with flat passbands differ only above 20 kHz, the 20-22 kHz
pre-ringing sits 50-80 dB below a transient and below hearing threshold, and the one proven route from ultrasound to
hearing is intermodulation in tweeters and amplifiers. Our main question (long against short filters) is open, because
it has not been tested properly yet; [`design-decisions-evidence-map.md`](design-decisions-evidence-map.md) §3 is a protocol to test it on our own chain.
Published thresholds are a reference, not the last word: listeners in blind tests sometimes hear more than they predict (18/20 and 20/20 on filters, one
listener each, [`listeners-and-filters.md`](listeners-and-filters.md) §1), so these pages state measured differences and listening decides.

## The ten things to know

1. **Pooled hi-res discrimination is 53-54 %, and about 52 % without the vendor-authored and undithered studies.**
   Reiss's meta-analysis reproduces exactly from its own table; removing the two Meridian studies and the three
   that compared undithered 16-bit gives 52.0 % [50.1, 54.0], I² = 65 % (with the interval now recommended for few, unequal
   studies, [49.1, 55.0], which includes chance). Two later studies change nothing: 52.3 % [50.6, 53.9]. One of them, Waldrep's
   2020 survey, reports chance but scored 54.4 %: its significance test is wrong. A 52.7 % listener needs about 2,100 ABX
   trials to be detected with 80 % power. The rows are not all independent or clean: three are one NHK research
   programme, and two have twice the trials their papers state. → [`hi-res-listening-evidence.md`](hi-res-listening-evidence.md) §3; [`scripts/reiss_reanalysis.py`](scripts/reiss_reanalysis.py).
2. **Training is the only factor that clearly matters**; untrained listeners are at chance, trained subgroups
   positive. Every community test with one trial per item per listener is structurally unable to find a rare
   able listener. → [`hi-res-listening-evidence.md`](hi-res-listening-evidence.md) §3, [`listening-test-methodology.md`](listening-test-methodology.md) §5, §7.
3. **Thresholds above 16 kHz are high and fall fast with age:** 40 dB SPL at 16 kHz, 73 at 18 kHz, above 75 dB SPL
   for every tone above 20 kHz, nobody hears 30 kHz in air; about half of ears aged 21-30 respond at 20 kHz, under
   10 % at 31-40. → [`hearing-limits-and-ultrasound.md`](hearing-limits-and-ultrasound.md) §1-3.
4. **The hypersonic effect is not established.** It rests on one group's pseudoreplicated statistics and on
   partial, weak replications; independent brain measurements find no response to tones above a listener's own limit. The
   often-quoted Nittono 2020 tested something else (automatic detection of a 22 kHz cut) and is inconclusive, not null:
   p = 0.094, Bayes factor 1.4 to 1. → [`hearing-limits-and-ultrasound.md`](hearing-limits-and-ultrasound.md) §4.
5. **The 16-bit noise floor can be heard at high gain; the 24-bit floor stays below hearing.** A TPDF 16-bit floor reaches the median threshold
   at a full-scale level of about 105 dB SPL (90 dB SPL for a listener 15 dB more sensitive); 20 bits holds to 129,
   24 bits to 153 dB SPL (computed). This reproduces Stuart's audible band (700 Hz-13 kHz at 120 dB SPL) and Meyer
   and Moran's positive control; a threshold-fitted 16-bit shaper (SoX f-weighted) moves the limit to about
   121 dB SPL. → [`hearing-limits-and-ultrasound.md`](hearing-limits-and-ultrasound.md) §6; [`scripts/noise_vs_threshold.py`](scripts/noise_vs_threshold.py).
6. **Microsecond hearing does not require microsecond sampling.** ITDs of 10 µs are heard, but 44.1k/16-bit
   carries a 0.1 µs inter-channel delay to within 10 ps; Kunchur's 4.7 µs result is a 0.18 dB / 12° in-band change
   at 7 kHz with no flat-attenuation control; one of the five listeners heard nothing above 9.4 kHz and still scored 10/10
   at 5.6 µs, which points to a level cue; and Kunchur's own explanation predicts a bandwidth test that was never run.
   → [`temporal-resolution-and-masking.md`](temporal-resolution-and-masking.md) §2-4; [`scripts/temporal_checks.py`](scripts/temporal_checks.py).
7. **Long and short linear-phase filters are the same filter below 20 kHz** (difference -105 to -112 dB, computed;
   an independent 16k vs 4M-tap null gives -124 dBFS). A shorter filter does not move band-limited transients
   (certain from theory, checked by computation), against Watts's "transient timing" claim. The differences live at
   20-24 kHz (transition, images, a 21 kHz pre-ring 34 dB below the click at 0.5 ms, 57 dB at 5 ms) plus one in-band effect:
   passband ripple makes broadband pre- and post-echoes, -65 to -75 dB in equiripple DAC-chip filters, -116 dB in a
   601-tap and -186 dB in a 32,767-tap windowed sinc (the window and the length both count). Nobody has tested echoes that
   small, but the nearest measured thresholds (-18 dB as coloration, -27 dB for the best listener; -12 to -22 dB as a click
   1-1.5 ms before a click) leave a margin of 40-60 dB. → [`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md) §1-2, §6;
   [`scripts/preringing_audibility.py`](scripts/preringing_audibility.py), `transient_timing.py`, `passband_ripple_echoes.py`, `pre_echo_bound.py`.
8. **A playback filter cannot remove the ringing already in a 44.1k file.** A non-apodizing filter passes it,
   an apodizing filter replaces it (shorter if its transition is gentler), minimum phase moves it after the event.
   → [`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md) §3.
9. **Phase is audible only at millisecond group-delay deviations with clicks** (0.5-2 ms from 0.5 to 12 kHz, about 2 ms near
   10-20 kHz cutoffs from one laboratory; pre-ringing slightly more audible than post-ringing). Ordinary minimum-phase 44.1k filters peak at
   0.4-0.9 ms; very steep ones (our 12,207-tap filter C1 made minimum-phase) pass 2 ms, but only above 20.6-21.1 kHz; linear phase has none. Linear-phase ringing *is* audible when the cutoff is in the middle of
   the band (3 kHz crossovers of 1000 taps and more), which is not our case. → [`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md) §4.
10. **Ultrasound reaches hearing through intermodulation.** Listeners detected >22 kHz components only through
    one loudspeaker (at 66 dB SPL per partial), never with the bands split over six (Ashihara and Kiryu). Two -20 dBFS ultrasonic tones through a
    tweeter with -40 dB HD2 make a -74 dBFS difference tone; a -60 dBFS 200-350 kHz shaper noise through any smooth
    nonlinearity lands below -160 dB (computed). → [`artefact-audibility.md`](artefact-audibility.md) §2; [`scripts/ultrasonic_imd.py`](scripts/ultrasonic_imd.py).

## Settled, contested, open

**Settled** (several independent controlled studies or certain physics):
- A 16/44.1 bottleneck in a competent chain is not reliably heard by untrained listeners on music at normal levels.
- The 16-bit noise floor is audible at high gain in quiet passages; 24-bit word length is below hearing at any domestic
  level.
- Long and short linear-phase filters with the same passband produce the same 0-20 kHz output, and the same
  transient timing.
- A playback filter cannot remove a recording's own ringing.
- Sighted comparisons are dominated by knowledge of what is playing (Toole and Olive 1994).
- Sampling period is not a limit on timing resolution.
- Jitter of a modern DAC clock (100 ps or less) is not heard: the lowest threshold found is about 2 ns rms at the clock, for a full-scale 20 kHz tone
  with sinusoidal jitter; random jitter of 250 ns on music was missed. → [`artefact-audibility.md`](artefact-audibility.md) §3.

**Contested** (evidence on both sides):
- Whether listeners with some training detect a 22 kHz band limit on wide-band music (Meridian and pooled trained studies
  positive; NHK and Ohwan and Nittono 2021 null; Nittono 2020 inconclusive; no independent replication).
- Whether *undithered* 16-bit truncation is heard on music at normal levels (one positive test isolates it, but its two published versions disagree on the design; in Jackson
  2014, read in full, it added nothing to a filter: 196 of 320 correct with and without it).
- Whether a very steep filter near 20 kHz is more audible than a gentle one (at 5 kHz it is, informally: Lagadec and Stockham 1984; near 20 kHz Putzeys's self-tests only; Jackson 2014 shows a steep
  filter told from *no* filter, 61 % correct, and tested no gentle one).
- Whether long exposure helps or rapid switching helps.
- DSD against PCM (Blech and Yang null, NHK's Nishiguchi null; Marui positive but confounded).

**Open** (no usable evidence):
- Long against short reconstruction filters at fixed passband: never tested blind and powered. A 2026 forum ABX of two clean 20 kHz filters, each against the
  *unfiltered* original, gave 45/82 (two listeners, p = 0.22) and did not compare the filters with each other. → [`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md) §5. The full text of Jackson 2014 changes
  nothing for our 12,207-tap filter against sinc-Mx: it has no such comparison, its material had content above 22 kHz that a 44.1k file
  lacks, and its two filter lengths (8.5 and 7.8 ms) scored the same. → [`hi-res-listening-evidence.md`](hi-res-listening-evidence.md) §5.
- Apodizing and minimum phase in a controlled test: not in Jackson 2014 either, which only announces them.
- Group-delay thresholds near 15-21 kHz cutoffs beyond NHK's 1983-86 work, and for slopes above 900 dB/oct at all.
- A direct test of a -60 to -80 dB broadband pre-echo 0.5-1.3 ms before a transient (asked for by Dunn in 1998); the
  bound above says it should be null. Ripple of ±0.5 dB (echoes at -31 dB) was heard on music, 51/72, by its effect on tone.
- What physical property is detected when a hi-res positive occurs (ultrasound, band-edge ringing, IMD, tells).
- Whether a NOS R-2R DAC folds high-order shaper noise into the audio band (a measurement, not a listening question).
- Intersample clipping audibility (two small blind tests, split: one vendor listener 61/100, 21 students null).

## What this means for our chain (ranked by consequence)

1. **Choose filters by the properties that can be measured**: flat passband to the chosen edge with
   ripple below about 1e-5 dB (so its echoes sit below -100 dB; the nearest thresholds are -12 to -27 dB), stopband deep enough to bury images below the DAC's
   noise, transition ending at 22.05 kHz for 44.1k input. Taps beyond that narrow the transition; in band the output stays the same ([`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md) §6).
2. **Offer apodizing and minimum phase as options**: they are the only ways to change the ringing already in a file
   (replace it, or move it after the event). No controlled test has settled whether that is heard, so the listener chooses (§3, §8
   there).
3. **Keep the output's ultrasonic content low and band-limited in the analogue path**; the one proven mechanism is
   IMD downstream. A low-order shaper at 705.6k is safe through smooth nonlinearities; for DSD output and for a NOS
   R-2R DAC, measure in-band noise and IMD ([`artefact-audibility.md`](artefact-audibility.md) §2, §7).
4. **Output 24 bits with TPDF or a low-order shaper; keep headroom before the oversampling filter**; neither costs
   anything audible ([`hearing-limits-and-ultrasound.md`](hearing-limits-and-ultrasound.md) §6, [`artefact-audibility.md`](artefact-audibility.md) §4, §6).
5. **Never let the two channels differ** in filter or timing; inter-channel delay is the one place where hearing
   is sensitive to tens of µs ([`temporal-resolution-and-masking.md`](temporal-resolution-and-masking.md) §1, [`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md) §4).
6. **If any choice is to be decided by ear, decide it with the blind protocol**, which needs one small player
   feature (hidden random A/B/X selection with a log) and at least 40 trials per condition
   ([`design-decisions-evidence-map.md`](design-decisions-evidence-map.md) §3, [`listening-test-methodology.md`](listening-test-methodology.md) §8).

## Deep documents

| file | what it covers |
|---|---|
| [`hi-res-listening-evidence.md`](hi-res-listening-evidence.md) | Meyer-Moran and critics; Reiss 2016 reproduced and re-analysed; every lab study graded; Jackson/Capp/Stuart 2014 from the full paper, with COI; DSD vs PCM; community tests (Archimago, AIX, Amir, Hydrogenaudio, PCABX); what would settle it |
| [`hearing-limits-and-ultrasound.md`](hearing-limits-and-ultrasound.md) | ISO 389-7 thresholds; upper limit by age; air- and bone-conducted ultrasound; the hypersonic effect graded; dynamic range vs 16/20/24 bits (computed); music above 20 kHz; level JNDs |
| [`temporal-resolution-and-masking.md`](temporal-resolution-and-masking.md) | ITD, gap detection, temporal window; what sampling carries (computed); Kunchur's experiments and five critiques; the "uncertainty principle" argument; pre- and post-masking |
| [`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md) | long vs short, apodizing, min vs linear phase (computed); group-delay literature; listening tests of filters; designer claims (Watts, Laako, Stuart/Craven, Putzeys, Lavry/Story) with evidence for and against |
| [`listeners-and-filters.md`](listeners-and-filters.md) | what listeners prefer in PCM filters, blind and sighted, with counts; droop and the words for it; four people who tuned by ear; folklore; what was not found |
| [`artefact-audibility.md`](artefact-audibility.md) | images and aliasing; ultrasonic IMD (computed); jitter thresholds and what they mean at the DAC clock; truncation and dither; noise modulation; intersample clipping |
| [`listening-test-methodology.md`](listening-test-methodology.md) | BS.1116, MUSHRA, ABX, AX, 2AFC; paradigm efficiency by signal detection theory (computed); power, pooling, multiple comparisons; level and time matching; tells; training; sighted vs blind |
| [`design-decisions-evidence-map.md`](design-decisions-evidence-map.md) | each chain decision → best evidence → confidence grade → recommendation; the home protocol; what would change the map |
| [`sources.md`](sources.md) | every source with URL, date and how much was read |
| [`examination.md`](examination.md) | a second check: claims corrected, numbers re-run, what stays unsettled |
| [still to read](../still-to-read.md) | the papers not read yet. The 2016 Meridian follow-up, announced with shorter and minimum-phase filters, was probably never published |
| `scripts/` | twelve scripts with their `.out` files: the 2026 forum filter test recounted; group delay against slope; Reiss re-analysis and power; Jackson 2014 checked; pre-echo bound; noise vs threshold (flat and shaped); temporal checks; pre-ringing and apodizing; transient timing; passband-ripple echoes; ultrasonic IMD; listening-test design |

The engineering notes already cover Meyer and Moran as a null, jitter thresholds, BS.1116 basics and an ABX power table
([engineering page on measurement](../../engineering/measurement-method.md)), intersample overs ([headroom](../../engineering/headroom-and-true-peak.md)) and the 705.6k
ultrasonic noise concerns ([noise shaping](../../engineering/noise-shaping.md)); this folder adds to those and does not repeat them.
