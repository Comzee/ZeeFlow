# Headphone correction: targets, measurement limits, and how much to correct

Summary. Correcting a headphone's broad tonal balance is the best-supported EQ in this topic: blind tests by several groups find that listeners
prefer a response like good loudspeakers in a room over a diffuse-field one and over most headphones as sold. Two limits decide how far to go. **Taste:** in the Harman studies about a
third of listeners want more or less bass than the target, and 35 people at a review site could not separate four sensible targets. **Measurement:** above about
8 kHz the response depends on the individual ear, the fit and the test rig, by 3-5 dB and up to 20 dB at single frequencies, so narrow corrections there
are aimed at someone else's ear. Use a published correction for broad features up to about 7 kHz, only gentle shelving above, and give the listener bass and treble controls.

Evidence classes (a)-(f) as in the topic [README](README.md). Script: `scripts/headphone_eq_uncertainty.py` (+ `.out`).
Contents: §1 targets · §2 criticism and the state of the evidence · §3 measurement limits · §4 how much correction · §5 AutoEq in its code · §6 for a player

## 1. Targets

- **Free field, diffuse field.** Older standards ask for the response a flat loudspeaker would make at the eardrum, from in front (free field) or from all directions (diffuse field). In Olive's
  review the free field does worst and plain diffuse field is beaten by in-room targets [olive-2022-at] (b). Lorho (2009) had 80 listeners who preferred the diffuse-field curve with its 12 dB
  peak at 3 kHz cut to 3 dB [olive-2022-at] (b, secondary).
- **Harman.** The response of flat loudspeakers in a reference room at the eardrum, then bass and treble as listeners set them. The steps [olive-2022-at] (b):
  - target chosen by 10 trained listeners: in-room curves beat two diffuse-field targets, two well-regarded headphones, Lorho's curve and free field, in about that order;
  - **283 listeners** in 4 countries, 4 headphones: the target was preferred across the groups. Most of the listeners were Harman employees;
  - **130 listeners, 31 headphone models** simulated on one headphone: the target beat 28 models and tied with the rest. The segmentation comes from this study: **64 %** like the target,
    15 % want 4-6 dB more bass, 21 % about 2 dB less;
  - the simulation agreed with the real headphones at r = 0.86-0.99; a group over 55 liked a brighter balance.
- **In-ear target.** "Almost identical … except it has an additional 4 dB of bass" [olive-2022-at].
- **On the newer B&K 5128 ear.** Two studies. Ravizza et al. (2023, FORCE and Aizu; not Harman): 56 listeners in Denmark and Japan, 32 curves on one over-ear headphone. An approximation of Harman 2018 and a variant with
  2-3 dB more at 3-9 kHz came out best, free field last [soundguys-validated] (b, secondary). Olive (2024): 32 listeners, five in-ear targets; two tied at the top, the plain diffuse field came last,
  and 28 % of listeners, older on average (39 against 29 years), wanted 2 dB less bass and 2 dB more treble. Scores of 100: SoundGuys 66.0, Harman 2019 65.7, a modified diffuse field 56.8, over-ear Harman 48.1, diffuse field 18.0 [olive-2024] (b, read in part).
- **A score from a curve.** Fitted to the 31-model test, over-ear: 114.49 − 12.62·SD − 15.52·|slope| of the deviation from target (50 Hz-10 kHz) [olive-2018 abstract; numbers as coded in AutoEq] (b).
  One dB of deviation SD is worth 12.6 points of 100, so halving a 4 dB SD is a large, audible change. It says nothing above 10 kHz.

## 2. Criticism, and how strong the evidence is

- **For:** double-blind, hundreds of listeners, broadly repeated by a group with no stake (Ravizza). The central claim, in-room-like beats diffuse field, is solid.
- **Funding and sample:** nearly all of the original work is Harman's, a headphone maker, with many employees among the listeners (b).
- **The winner is a region, not a curve.** RTINGS (2024) ran 35 employees, two songs, five curves on an equalised HD 650: a tilted diffuse field, the Ravizza average, their speaker target
  and a Harman variant were statistically tied (p = 0.05-0.82); only the bass-light anchor lost clearly. 63 % chose the same favourite for both songs [rtings-1.8] (b, not peer-reviewed). People are consistent with themselves, not with each other.
- **Bass is adjusted by programme, age and experience** (Olive and Welti 2015, in [olive-2022-at]) (b), so no fixed bass shelf can be right.
- **Targets belong to a rig.** Olive and Clark (2025) state that the Harman over-ear target is defined on a GRAS 45CA with a 711-type coupler and a particular pinna, is often misapplied to other fixtures, and give equivalents
  for two others [olive-clark-2025] (abstract). A curve measured on one rig compared with a target from another is an error of several dB in places.
- **Enthusiast critics** (c, d) add: the in-ear target ignores the acoustic impedance of the ear, rested on few listeners in 2016, and tilted diffuse-field curves are simpler and do as well [headphones-com-iems]. The RTINGS tie fits the last point.

## 3. What a measurement can and cannot say

- **People differ.** 14 headphones on 40 people, blocked ear canal [moller-1995] (b): smooth and alike to a few kHz; narrow peaks and dips above 8 kHz; spread between people
  3-5 dB SD at high frequencies, more for some models, up to 20 dB at single frequencies. One headphone's dip moved between 7.5 and 10 kHz from person to person. In the bass the spread was under 2 dB for one open model and
  7 dB or more for others, from leaks.
- **Reseating** moves the high-frequency notches; in one test this alone kept every correction audible against the real sound field [schaerer-2009] (b, authors' reading).
- **711 couplers** (IEC 60318-4) are specified to 8-10 kHz with a resonance of their own near the top. Against the mean of 32 human ears, the 711's impedance is about 40 % (3 dB) low at 1-5 kHz, a little over one
  standard deviation, and quite different above 9.4 kHz [jonsson-2018] (b, by B&K, who sell the alternative).
- **B&K 5128** (ITU-T P.57 type 4.3) is specified to 20 kHz (c). It is closer to an *average* ear; it does not remove the spread between ears. Differences between rigs reach 10 dB in the bass and 30 dB in the treble for some
  in-ear models [olive-2024] (b).
- **Unit and pad variation** adds to this; no controlled survey was found that we could read.

## 4. How much correction is justified

**Filling a dip that is somewhere else** (e). A rig shows a 10 dB dip, Q 5, at 8.5 kHz. The listener has the same dip at another frequency:

| listener's dip at | no EQ, rms error 6-12 kHz | dip filled: rms, new peak | fill capped at +6 dB | 1-octave smoothed |
|---|---|---|---|---|
| 8.5 kHz | 4.7 dB | 0, none | 1.3, none | 2.5, +1.7 |
| 9.0 kHz | 4.7 | 1.8, +3.4 | 1.7, +2.4 | 2.6, +2.1 |
| 9.5 kHz | 4.7 | 3.1, +5.8 | 2.6, +3.7 | 2.7, +2.4 |
| 10 kHz | 4.7 | 4.1, +7.2 | 3.4, +4.4 | 2.9, +2.6 |

The fill lowers the average error until the shift is about a third of an octave, which is a surprise. But it trades a dip for a **peak**, and peaks are heard more easily than dips. Møller et al. worked this out on their
40 people: a perfect correction of the *average* ear still leaves many listeners with peaks of about 7 dB, a few of 10 dB, all above 6-7 kHz; averaging power instead of decibels, which favours cutting, brings most of them down to about 4 dB [moller-1995] (b). A listener with no dip there at all gets the whole +10 dB. Smoothing gives most of the gain with a third of the peak.

**When a correction pays at all** (a, e). If a headphone deviates by D and the correction is estimated with error s, correcting fully helps only when s < D, and the best strength is D²/(D²+s²). The listener's own spread p stays either way.
With plausible figures: 200 Hz-2 kHz (D 5, s 1, p 1) error falls from 5.1 to 1.4 dB. At 8-16 kHz (D 5, s 4, p 4) from 6.4 to 5.7 at full strength, 5.1 at 60 %. For a small deviation (D 3, s 5) full correction makes it **worse**, 5.0 to 6.4.

| range | what to do (f) |
|---|---|
| below 200 Hz | correct the shape; treat the level as the listener's own setting. Seal decides the rest |
| 200 Hz-2 kHz | correct fully; every source agrees here |
| 2-7 kHz | correct broad features (Q ≤ 3); the ear's own resonance lies here and rigs differ by some dB |
| above 7-8 kHz | one shelf or a broad tilt, to taste. No narrow filters, no boosts to fill dips |

**Does correction pass a blind test?** For equalising to a preferred target, yes: three headphones as sold were generally rated below in-room targets made by EQ (Fleischmann 2012, in [olive-2022-at], secondary), and in a VR test of stereo music the generic Harman-type
EQ beat no EQ clearly [engel-2020] (b, 21 listeners, 16 kept). No blind test of the published AutoEq or Sonarworks corrections *as such* on many headphones was found.
**The target depends on the content:** in the same study binaural room renderings were best with a flat response calibrated to the *individual* ear, not with the Harman curve [engel-2020]. See [binaural-and-crosstalk.md](binaural-and-crosstalk.md) §3.

## 5. AutoEq, read in its code (commit 7ae0f56) [autoeq-code] (b, by reading)

1. Response on a 1 % grid, centred at 1 kHz. Error = measurement − target, with optional bass shelf (105 Hz, Q 0.7), treble shelf (10 kHz) and tilt.
2. Smoothing: 1/12 octave, going to **2 octaves** across 6-8 kHz. This is the project's answer to §3, and it is the right one.
3. Correction = minus the smoothed error; its rising slopes limited to 18 dB per octave from both sides, so that narrow dips are bridged and not filled; boost capped at **+6 dB** by default, cuts not capped.
4. Parametric fit: least squares over log f₀, Q and gain (20 Hz-10 kHz, Q 0.18-6, ±20 dB), shelves fixed at 105 Hz and 10 kHz. Above 10 kHz only the average counts.
5. FIR: minimum phase by default, 10 Hz grid (about 0.1 s), normalised to −0.2 dB peak.

Its weak points are in the inputs: databases from different rigs (each needs its own target) and usually one unit of each headphone. The parametric Q limit of 6 and centre limit of 10 kHz still allow a narrow filter at 9 kHz;
an importer should drop or widen those.

## 6. What this means for a player at 705.6/768 kHz

1. **Import AutoEq-style parametric sets and run them as double-precision biquads at the output rate.** They come as RBJ parameters, not coefficients: compute the coefficients for the real rate. Presets fitted at 44.1k with bilinear-squeezed treble
   filters differ slightly from the same numbers at 705.6k (up to 4.2 dB at 20 kHz in the worst bell, `iir-eq-design-and-numerics.md` §2); the high-rate result is the one the analogue parameters describe.
2. **Offer bass and treble trims next to the preset** (shelves at about 105 Hz and 2-10 kHz, ±6 dB). The evidence for a personal bass level is stronger than for any exact target.
3. **Offer a strength control, and a switch that ignores filters above 8 kHz with Q > 2** (f).
4. **Store the rig with the preset** and refuse to mix a target and a measurement from different rigs.
5. Headroom: a bass boost of 6 dB costs up to 6 dB; take it from the true-peak scan of the equalised signal where possible (`convolution-and-correction.md` §5).
6. The upsampler does nothing for the uncertainty above 8 kHz. That limit is in the ear, not in the rate.
7. A level-matched blind A/B in the player (EQ on against off at equal loudness) is worth more to one listener than any target.
