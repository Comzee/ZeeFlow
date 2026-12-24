# 3D sound: binaural rendering over headphones, crosstalk cancellation from loudspeakers

Summary. Both techniques try to control what reaches each ear. **Binaural rendering** can be made almost indistinguishable from real loudspeakers, but for ordinary music
most blind tests find that listeners do not like it better than plain stereo, usually because of tone colour; even an individually measured, head-tracked system lost to the plain down-mix. **Crosstalk cancellation** gives a real and large effect from
ordinary stereo recordings, but in a small spot, and it costs level: undoing the crosstalk of two close speakers perfectly takes 36 dB of gain at some frequencies in the standard model. Every practical design is a way to give up separation where it is expensive.
For a hi-fi player both are options for listeners who want them, not improvements in general. Both are short 2×2 convolutions at the source rate.

Evidence classes (a)-(f) as in the topic [README](README.md). Script: `scripts/xtc_free_field.py` (+ `.out`). Simple crossfeed is in `crossfeed-matrix-bass-management.md` §1.
Contents: §1 HRTF rendering · §2 externalisation · §3 do people like it · §4 crosstalk cancellation, theory · §5 designs · §6 robustness · §7 evidence · §8 for a player

## 1. HRTF rendering: the filters

- **HRTF:** the filter from a point in space to an ear. With the room included it is a BRIR. A virtual stereo pair is four filters: two speakers × two ears (a).
- **Individual against generic.** With recordings from their own ears people localise as well as in life; with others' ears errors in the median plane and front-back confusions rise, distance hardly suffers [moller-1996] (b, 8 subjects).
- **Better localisation is not better sound.** 16 people rating a rendered jazz ensemble preferred two dummy heads' HRTFs to their own [armstrong-2018] (b); a second study likewise found that individual HRTFs do not necessarily get the highest quality ratings [schultz-2023] (b).
  Dummy-head sets are smooth and well measured; people's own sets carry measurement errors. That reading is ours (f).
- **Filter form:** minimum phase plus a pure delay per ear, usually inaudibly different from the full response; the exceptions are far-ear directions to the side [pike-2019 §2.6.1, review] (b, secondary).
- **Interpolation:** interpolate the minimum-phase filters and the delay separately, otherwise misaligned onsets make a comb filter. Measured steps of 8° in azimuth and 4° in elevation were indistinguishable from 2° after interpolation for static noise;
  24° sufficed for most moving sources (Minnaar et al. 2005 in [pike-2019 §2.6.2]) (b, secondary). Global methods use spherical harmonics.
- **Headphone equalisation is part of the filter.** A binaural signal needs a flat path to the ear, not the Harman curve ([headphone-correction.md](headphone-correction.md) §4). Generic EQ gave about the benefit of individual EQ when the HRTFs were not individual
  either, and beat no EQ in similarity to the reference, colour and, for some material, distance [engel-2019] (b, 12 subjects). Invert with regularisation in the treble: of seven inversion methods the two least-squares ones that hold back at high frequency were rated best [schaerer-2009] (b, 27 listeners).

## 2. What puts the sound outside the head

From the review by Best et al. [best-2020] and the tests it covers (b):
- **Reverberation that differs between the ears** is the strongest factor. The same reverberation in both ears hardly helps.
- **Head movement with tracking** helps, most for sources in front and behind, and the effect outlasts the movement [hendrickx-2017] (abstract).
- **Individual HRTFs** help in some studies and not in others.
- **The room must match.** A virtual room unlike the room one sits in is heard inside the head more; tracking helps but does not undo this [werner-2017] (abstract).
- Tracking delay: thresholds found are about 60 ms, higher for typical listeners [pike-2019 ch. 2, review] (secondary). A player with long filters and long buffers misses this easily, see §8.

Realism is reachable: with a *dummy head's* room responses and tracking, listeners told headphones from a real loudspeaker at 55 %, where guessing is 50 % [pike-2019 ch. 5] (b).

## 3. Do people like it better than stereo?

| study | what | result |
|---|---|---|
| Lorho et al. 2002 | nine enhancers, stereo music | plain stereo preferred in most cases (`crossfeed-matrix-bass-management.md` §1) |
| Lorho 2005 | enhancers, stereo music | none better than plain stereo; the best-liked were the closest to it; reverberation counted against [pike-2019 review] |
| Lorho and Zacharov 2004; Silzle et al. 2009 | 5.1 over headphones | no gain over the stereo down-mix; in the second, 38 % were "binaural lovers" [pike-2019 review] |
| Pike 2019, ch. 4 | 12 commercial systems, a dummy-head set, and an **individual, head-tracked** system; 5.1 broadcast items | no clear improvement, many worse; the individual tracked system too was below the down-mix, with an audible change of timbre |
| Iljazovic et al. 2012 | three systems, no stated reference | two better than the down-mix, by less than 10 points of 100 [pike-2019 review] |
| Abehsera Morell and Lee 2021 | binaural *mixes* of pop, rock, EDM; 21 people | full binaural mixes lowest in general; near-stereo best for pop and rock, less so for EDM [morell-2021] (abstract) |
| Pike 2019, ch. 6 | radio *drama* produced for binaural, on the web | binaural preferred over stereo |
| Lübeck et al. 2026 | concert-room array recordings; 50 people | plain stereo below a dummy-head recording in overall experience [luebeck-2026] |

The pattern (f): binaural wins when the content was made or recorded for it, and loses when a finished stereo mix is played through a virtual room. The complaint is tone colour, and the mix already contains its own room.
A test that names stereo as the reference may favour stereo, as Pike says. Not found: a blind test of a modern personalised, tracked system with music against plain stereo at matched tone.

## 4. Crosstalk cancellation (XTC): what it costs (a, e)

Idea: Bauer 1961; the first filter, Atal and Schroeder's "Apparent Sound Source Translator", US patent filed 1962 (cited in [choueiri-xtc]). The path from two speakers to two ears is a 2×2 matrix C(f); play the signals through its inverse.

At low frequencies both paths are almost equal, so C is almost singular and the inverse has to push the speakers hard in opposite phase. The same happens at every frequency where the path difference is a whole number of half waves.
Choueiri's free-field case (g = 0.985, path difference 68 µs), recomputed: peak gain 1/(1−g) = **36.5 dB**, condition number **132** (e, as printed).

Perfect inverse against the angle between the speakers (ears 15 cm apart, 1.6 m, **no head**) (e):

| span | gain at 100 Hz | at 1 kHz | first bad frequency above the bass | gain under 7 dB |
|---|---|---|---|---|
| 10° | 32 dB | 12 dB | 13.0 kHz | 1.9-11 kHz |
| 20° | 26 | 6.5 | 6.5 kHz | 0.9-5.6 kHz |
| 30° | 22 | 3 | 4.4 kHz | 0.6-3.8 kHz |
| 60° | 17 | −2 | 2.3 kHz | 0.3-1.9 kHz |

- That gain is lost **dynamic range**: the programme must be turned down by it. Takeuchi and Nelson give a range from over 70 dB for speakers side by side down to about 15 dB for opposite sides [takeuchi-2002] (e there).
- It is also **colour**: anywhere but the exact spot, and in the room's reflections, the peaks are heard as such [choueiri-xtc] (a).
- A real head shadows the far ear in the treble, which makes the true problem milder there than this table; the bass is as bad.

## 5. The designs are ways of giving up

- **Constant regularisation** (Kirkeby, Nelson): add β to the inverse. At 20° in the model, limiting the gain to 17 dB leaves 17 dB of separation at 250 Hz and 28 at 500 Hz; limiting it to 7 dB leaves 4 and 10 (e). Choueiri shows it also turns each peak into a pair and
  thins the bass [choueiri-xtc] (a).
- **Frequency-dependent regularisation, flat at the speakers** (Choueiri; sold as BACCH): cap the gain at a chosen level, 7 dB in the paper's example, with β varying with frequency; the patented form keeps the response at the speakers flat and cancels by phase alone, claiming no colour and little or no loss of range [us-9167344] (a, c).
  He puts practical measured-HRTF filters at seldom more than 13 dB of separation over a wide band, and wants over 20 dB for front-back cues.
- **Optimal source distribution** (Takeuchi, Nelson): vary the angle with frequency, bass drivers wide and tweeters close. The dynamic loss falls from about 40 dB (one pair) to 18 (two-way) and under 7 (three-way) [takeuchi-2002] (e there). It is the only route that removes the cause, and it needs special loudspeakers.
- **RACE** (Glasgal): each output has the other output subtracted, delayed 60-100 µs and 2-3 dB down, only between about 250-400 Hz and 5 kHz, speakers 20-25° apart [glasgal-2007] (c). Cheap and needs no measurement. Worst-case peak growth of the full-band recursion is
  10.7-13.7 dB for 3-2 dB of attenuation (e). In the no-head model −2.5 dB buys 7 dB of separation at 300 Hz-1 kHz and 15-17 above (e). The paper says it adds no audible colour; that is the designer's word, with no blind test.

## 6. Robustness

Filter made for the centre (gain bounded to about 17 dB), head moved, no-head model; median separation in dB (e):

| head | span 20°: 0.3-1k / 1-3k / 3-8k Hz | span 60° |
|---|---|---|
| centred | 29 / 50 / 49 | 48 / 50 / 52 |
| 1 cm to the side | 21 / 23 / 12 | 23 / 11 / −1 |
| 2 cm to the side | 17 / 16 / 4 | 16 / 3 / −5 |
| 5 cm to the side | 8 / 6 / −2 | 6 / −2 / −2 |
| 5 cm forward | 34 / 37 / 25 | 39 / 25 / 17 |
| turned 10° | 27 / 36 / 30 | 36 / 29 / 20 |

- Sideways movement is what kills it, and wide speakers are much worse. Takeuchi's thesis finds the same order: sideways and roll first, fore-and-aft last [takeuchi-thesis] (e, b).
- So the normal ±30° stereo triangle suits XTC badly on every count but the bass. 10-20° suits it, and spoils the same speakers for ordinary stereo.
- **Separation computed from real ears' measurements:** 68 dB when filter and ear match exactly; **about 15 dB** once the same person is measured again, and 15 dB with someone else's filters [majdak-2013] (b, 8 listeners, the loudspeakers simulated over headphones). An individual filter is therefore worth little by this measure unless the head is held.
- How much is needed: crosstalk below −15 dB for most signals and −20 dB for broadband noise [parodi-2011] (b, abstract).
- Head tracking fixes the position problem: a tracked array gave localisation comparable to headphones [ma-2019] (b, 20 subjects).

## 7. Evidence that it sounds better

Thin. On a vehicle seat with headrest speakers in a simulator, 10 retained listeners rated spatial impression against stereo: one multiband XTC slightly better (+1.4, not significant on soul, pop or rock), regularised fast deconvolution and RACE worse (−1.1, −1.9) [grossi-2025] (b). Reviews of BACCH are enthusiastic and sighted [stereophile-bacch] (d).
No blind preference test of XTC with ordinary stereo music in a domestic room was found. For stereo mixes there is also no "right" answer: they were made with the crosstalk present, so removing it widens the image beyond what was heard in the studio (f). For true binaural recordings it is the right tool (a).

## 8. What this means for a player at 705.6/768 kHz

1. **Both are one feature: a 2×2 (or 2×2 per head angle) FIR matrix before the upsampler**, at the source rate, in the convolver that room correction uses. A user can load a RACE, BACCH-like or HRTF set as four WAV files today if the player takes matrices. That is enough (f).
2. **Off by default, level-matched against bypass**, because louder or wider wins sighted comparisons.
3. **Headroom.** The worst case is the largest row sum of |h|: 10.7-13.7 dB for RACE and up to the chosen bound for regularised XTC. Scan the matrixed signal rather than reserving that. With programme that is mostly mono, XTC mostly *cuts* the bass.
4. **Delay precision is a non-issue if the filter is an FIR.** Only a RACE made of whole-sample delays cares about the rate: half a 44.1k step of error (11 µs) limits separation to 16-23 dB, half a 705.6k step (0.7 µs) to 41-47 (e). Fractional delays at 44.1k do the same job.
5. **Head tracking does not fit a buffered high-rate player.** It needs movement to reach the ear within about 60 ms, less than most network players' buffers. Without it, virtual loudspeakers have the evidence of §3 against them.
6. Do not combine a headphone target curve with binaural rendering: use the flat calibration for that path.

Open: blind preference for XTC or for personalised tracked rendering with stereo music; both would need a test of our own.
