# Audibility of specific artefacts: images and aliasing, ultrasonic intermodulation, jitter, truncation and dither, noise modulation, intersample clipping

**Summary.** Content above 20 kHz becomes audible mainly by intermodulation in the analogue chain: Ashihara and Kiryu
found listeners detected >22 kHz components of a complex tone only through a single loudspeaker, never when the bands
were split over six; computed here, two -20 dBFS ultrasonic tones through a tweeter with -40 dB second-harmonic
distortion give a -74 dBFS difference tone (about 31 dB SPL at a 105 dB SPL full scale), while a high-order shaper's
-60 dBFS noise at 200-350 kHz through any smooth nonlinearity lands below -160 dBFS in band. Jitter: the lowest
measured threshold is about 10 ns rms at the digital input for a full-scale 20 kHz tone (about 2 ns at an ideal converter's clock, computed) and 20-370 ns on
music picked to reveal it; modern DAC clocks are at least 26 dB below the first (§3). Undithered 16-bit truncation was detected in one small study that isolates
it (its two published versions disagree on the design), and added nothing to a filter's detectability in another; at 24 bits its products lie near -141 to -144 dBFS, below the hearing threshold (§4). Intersample clipping is real and measurable; the two blind tests found are small and split (one
vendor listener 61/100, p = 0.018; 21 students, null).

## Contents
1. Imaging and aliasing products
2. Intermodulation of ultrasonic content: the mechanism, the evidence, the numbers (computed here)
3. Jitter: the measured thresholds and what they mean at the DAC clock
4. Truncation distortion and dither
5. Noise modulation
6. Intersample clipping
7. What this means for the chain

---

## 1. Imaging and aliasing products

- **Images** (playback): a reconstruction filter that is not fully stopped above the source Nyquist lets image bands
  through (a 601-tap DAC-chip-class filter is only -6 dB at 22.05 kHz; a non-oversampling DAC passes the full
  zero-order-hold image spectrum, -3.9 dB at 22.05 kHz for 44.1k sources; topic `08-dac-architecture/` derives these).
  Images of in-band music lie above 22.05 kHz, so like any ultrasound they are audible directly only at levels and to
  listeners that §2-3 of `hearing-limits-and-ultrasound.md` rule out, and indirectly through §2 below.
- **Aliasing** (recording or decimation): a half-band decimation filter that is -6 dB at fs/2 and reaches its stopband
  only at about 0.55 fs folds 22-24 kHz input energy back into 20-22 kHz. That lands in a region most adults cannot
  hear; Putzeys's EigenDAC tolerates "some aliasing" at 44.1/48k deliberately, finding it "less audible than the long
  ringing of an overly sharp filter" [putzeys2026] (c). A playback upsampler cannot undo aliasing already in a file.
- (f) No controlled study isolating images or aliasing at a 44.1k band edge was found. The question is therefore
  answered by the hearing thresholds plus §2.

## 2. Intermodulation of ultrasonic content

**Mechanism (a).** A memoryless nonlinearity y = x + a₂x² + a₃x³ driven by two components at f₁ < f₂ creates a
difference tone at f₂ - f₁ (amplitude a₂A₁A₂) and third-order products at 2f₁ - f₂ and 2f₂ - f₁ ((3/4)a₃A₁²A₂). Two
inaudible ultrasonic components 1 kHz apart produce an audible 1 kHz tone. For a full-scale sine the harmonic ratios are
HD2 = a₂/2 and HD3 = a₃/4, which is how the coefficients are set from data sheets below. Tweeters are the weak point:
their distortion at ultrasonic frequencies and high excursion is far worse than an amplifier's.

**Evidence (b).** Ashihara and Kiryu (AES 110th Convention, 2001, paper 5401; read in full) [kiryu-ashihara2001]: listeners had to
discriminate a complex tone with and without its components above 22 kHz. "All subjects distinguished between sounds
with and without ultrasounds only when the stimulus was presented through a single loudspeaker. When the stimulus was
divided into six bands of frequencies and presented through 6 loudspeakers in order to reduce intermodulation
distortions, no subject could detect any ultrasounds". *Details:* odd harmonics of 2 kHz; five below 20 kHz at 60 dB SPL each, five at 22, 26, 30, 34 and 38
kHz, switched on and off smoothly at 2 Hz; 13 students aged 19-26, forced choice with feedback, tracking 79 % correct. Through one speaker the ultrasonic
tones were detected at 66 dB SPL each (every listener below 70); through six, by nobody up to the 80 dB SPL limit. A stereo version with five listeners gave 62 dB SPL
and again nobody. A microphone at the seat showed new products at the even harmonics (4, 8 ... kHz) only with one speaker. No listener heard a single tone above
22 kHz below 85 dB SPL. So **66 dB SPL per partial is enough to give ultrasound away through a normal two-way speaker**, with a synthetic
signal made to reveal it; music was not tested. (e) With the smooth model below this needs a tweeter of about -40 to -50 dB HD2 at 105 dB SPL, the lowest two rows of
the table: those rows are realistic, not pessimistic. Reiss lists this and two related Ashihara papers as
noting "intermodulation distortion may result in aliasing of high frequency content" and rates IMD as a Type I risk
(false positives) in hi-res tests [reiss2016 §2.4-2.5]. Oohashi's group designed its playback with separate amplifiers
and super-tweeters for the >22 kHz band for the same reason [oohashi2000]; Kuribayashi and Nittono did not (shared
tweeter) [kuribayashi2017]. Grade: B for the mechanism's role (forced choice, clean
split-loudspeaker control, products measured at the seat; one speaker model).

**Numbers (e, computed here: `scripts/ultrasonic_imd.py`, output `.out`).**

Two ultrasonic tones at -20 dBFS each (e.g. 25 and 26 kHz partials of a loud cymbal in a hi-res file, or two images):

| stage | HD2, HD3 at full scale | difference tone (1 kHz) | in SPL at L_fs = 105 dB SPL |
|---|---|---|---|
| good DAC/preamp | -110, -110 dB | -144 dBFS | < 0 dB SPL (inaudible) |
| good power amplifier | -90, -100 dB | -124 dBFS | about -16 dB SPL (inaudible) |
| tweeter, moderate | -50, -60 dB | -84 dBFS | about 21 dB SPL (above the 1 kHz threshold of 2.4 dB SPL in quiet) |
| tweeter near its limit at ultrasound | -40, -50 dB | -74 dBFS | about 31 dB SPL |

(Simulation check of the HD2 -40 dB row: -74.0 dBFS, equal to the analytic value. An earlier run gave -75.3 because the
tone fell between the bins of the analysis.) Whether such a product is heard in
music depends on masking by the in-band music at the same moment: a cymbal crash that carries -20 dBFS at 25 kHz
also carries far more at 5-15 kHz, which masks a 31 dB SPL 1 kHz product only partly (masking spreads upward in
frequency, poorly downward). So difference tones from strong ultrasonic content are a plausible, physically
sufficient cue in a hi-res A/B through a single wide-band tweeter. This is a reason a positive hi-res result needs an
IMD control, and a reason a band-limited (≤ 30-40 kHz) analogue output is not a fidelity loss (f).

Ultrasonic *noise* (second-order products falling in 0-20 kHz; triangle-spread over the band's width):

| noise | stage HD2 -90 / -60 / -40 dB |
|---|---|
| strong shaper noise (a stress case), -60 dBFS rms over 200-350 kHz | -213 / -183 / -163 dB re FS |
| DSD64-class noise, about -40 dBFS rms over 30-100 kHz (order-of-magnitude assumption) | -170 / -140 / -120 dB |
| loud hi-res music ultrasonics, -30 dBFS rms over 20-40 kHz (assumption) | -147 / -117 / -97 dB |

So a high-order PCM shaper's ultrasonic noise at -60 dBFS cannot become audible through any *smooth* weak
nonlinearity: even a tweeter-grade -40 dB HD2 leaves the product 160 dB down. DSD64's much stronger and lower-
frequency noise is a different matter in a bad tweeter. The calculation does not cover *non-smooth* nonlinearity
(R-2R ladder DNL, glitch energy, slew limiting, class-D modulators), which is exactly the open risk the [engineering page on noise shaping](../../engineering/noise-shaping.md)
item 2 names for a NOS R-2R DAC; that must be measured, see `08-dac-architecture/`.

## 3. Jitter

The [engineering page on measurement](../../engineering/measurement-method.md) already gives the slope bound, Dunn's masking-based tolerance curve and Ashihara et al. 2005 (no detection of
random jitter at 250 ns on music; 500 ns detected by some) [ashihara2005]. The primary behind the other figures is now read in full.

**Benjamin and Gannon 1998 (Dolby) [benjamin-gannon1998] (b).** *Sinusoidal* jitter was added to the digital interface signal, before the receiver chip, and
heard through one consumer sigma-delta DAC ("DAC B") on Sony MDR-V6 headphones, "loud but not painful", level not given.

| signal (listeners) | jitter frequency | threshold, ns rms |
|---|---|---|
| 20 kHz full-scale tone (9) | 17 kHz (product at 3 kHz) | mean 10; subjects about 7 to 13 |
| 8 kHz full-scale tone (9) | 5 kHz (product at 3 kHz) | subjects about 5 to 25 (Fig. 18) |
| 4 kHz full-scale tone (9) | 2 kHz | mean 100; subjects about 40 to 170 |
| three single sustained instrument notes, chosen as the worst cases (8) | 1.7-1.85 kHz | 20 to 310 (the text rounds this to "about 30 to 300") |
| a synthesiser passage (8) | 1.53 kHz | 112 to 370; two people heard nothing |
| "nearly all program material" | any | nothing heard up to the level where the receiver lost lock |

How good is it? The listeners were colleagues, trained on the very signals, and those who had difficulty were excused, so the figures are for good listeners. The
method was self-adjustment (tracking for the tones, a knob with a sighted A/B switch for music), not forced choice, so there is no check on false
alarms. Grade B- for the order of magnitude, C for any exact figure. **Random jitter was not tested.**

The two second-hand summaries both hold: "none below 20 ns" (Dunn) is the lowest single entry of the table, "30 to 300" (Ashihara) is the
authors' own rounding. (Corrected: the "10 ns on a 17 kHz tone" quoted here and on the [engineering page on measurement](../../engineering/measurement-method.md) is a 20 kHz tone with 17 kHz *jitter*.)

**Converting to jitter at a DAC's own clock (e).** The figures are for the interface, and DAC B responded less than an ideal converter: at 20 kHz
with 17 kHz jitter about 14 dB less (their Fig. 12 against their formula, -107 + 20 log F[kHz] + 20 log J[ns] dB). So 10 ns there equals about **2 ns
rms at an ideal converter's clock**, and the best subject's lowest reversals (about 4.5 ns) about 1 ns. For the music notes the one spectrum shown is 10 dB below the formula:
20 to 300 ns becomes about 6 to 100 ns. Topic 08's clock figures are 1 to 100 ps. Against 2 ns that is a margin of 26 dB at 100 ps and 46 dB at 10 ps, for the
worst signal found, a full-scale 20 kHz tone; for music at least 36 dB at 100 ps. The products to fear are those of *discrete* jitter tones
at audio rates, because they fall far from the signal and escape masking; white jitter spreads the same energy into a floor.

For our architecture the DAC clock is the only audio clock, so this concerns the DAC's own clock and its supply coupling (topic
`08-dac-architecture/jitter-and-error-mechanisms.md`), not anything in the upsampler.

## 4. Truncation distortion and dither

- **At 16 bits (b): contested.** Only one study isolates word length on music: Kanetada B 2013 (24 against 16 bits, 48
  kHz throughout), 60.3 % correct [kanetada2013] [yamamoto2013]; but its two published versions disagree about whether any pair
  was identical (without which there is no false-alarm rate), and Reiss's table has twice the trials they state
  (`hi-res-listening-evidence.md` §4, note 1). Mizumachi 2015 was positive with rate and word
  length changed together [mizumachi2015]. Jackson 2014 (now read in full) added undithered and RPDF 16-bit requantisation to its
  filter conditions, never without a filter: 196 of 320 correct with the filter alone, 196 with undithered 16 bit added, 196 with RPDF.
  So 16 bits added nothing, at 105 dB SPL full scale, within about ±7 points. The paper's conclusion that 16-bit quantisation "can have a
  deleterious effect", and its remark that RPDF hid the difference, are not supported by its own figures
  (`hi-res-listening-evidence.md` §5) [jackson2014]. (Corrected: this file earlier cited Jackson 2014 as a detection.) Reiss notes that an older preference study [Reiss ref 81] found listeners
  at 10-12 bits did not prefer dithered over undithered (a preference, not discrimination, result) [reiss2016 §3.5].
  Lipshitz, Wannamaker and Vanderkooy's informal tests at 8 bits (the [engineering page on dither](../../engineering/dither.md)) show the classic picture: undithered
  gives audible distortion and noise modulation (Stuart 2004 predicts from a hearing model that the products of one undithered 16-bit step on a -90 dBFS tone are audible up to 15 kHz at
  120 dB SPL full scale; a prediction, not a test [stuart2004 §4.2]), RPDF removes distortion but leaves audible noise modulation, TPDF
  leaves only steady noise. TPDF-dithered 16-bit against 24-bit was not distinguished in the largest community test
  (140 listeners) [archimago2014-24v16].
- **At 24 bits (e).** The requantisation error of a 24-bit output, dithered or not, is near -141 to -144 dBFS;
  `hearing-limits-and-ultrasound.md` §6 shows a flat 24-bit floor stays below the median threshold up to a full-scale
  level of about 153 dB SPL (138 dB SPL for a listener 15 dB more sensitive). Truncation distortion products at 24 bits
  are of the same order. What dither brings at the 24-bit output is linearity and determinism (agrees with the [engineering page on noise shaping](../../engineering/noise-shaping.md) finding 12). The strongest report that more can be heard is an anecdote in Stuart and Craven 2019 [stuart-craven2019d §6.1, §7] (c): a 24-bit, 192 kHz
  recording "lost articulation and presence" after a small gain change in a workstation that did not dither properly, and listeners were content only with TPDF
  dither at the 23rd bit. No blind test, number of listeners or level is given, and the recording's own noise was equivalent to 14 bits. The authors say themselves that
  such errors would not "be detectable in isolation" and need "further confirming experiments". They sold the MQA system. Grade D: the mechanism is computed; whether it is heard at this depth is untested.

## 5. Noise modulation

Noise modulation (a noise floor whose level or spectrum follows the signal) is the audible failure of RPDF dither and
of undithered requantisation at low word lengths [the [engineering page on dither](../../engineering/dither.md)]. It is also a known failure of delta-sigma
modulators driven near overload and of noise shapers whose loop gain changes with signal (topic
`06-dither-noise-shaping/`, `07-delta-sigma-dsd/`). Watts names "noise-floor modulation" as a design target
in DAVE [stereophile-dave2017] (c). (f) The audibility of noise modulation depends on its in-band level: a modulation
of a floor that is itself 40 dB below threshold is inaudible however deep the modulation; at 24 bits with TPDF and a
low-order shaper the in-band floor is far below threshold, so this matters only for DSD output and for analogue
stages that turn ultrasonic noise into in-band noise (§2).

## 6. Intersample clipping

The [engineering page on headroom](../../engineering/headroom-and-true-peak.md) computes intersample overs (+3 dB and more on real masters) and recommends headroom before the
oversampling filter. Audibility evidence (two tests found, both small):
- **Siau (Benchmark), 2026** [benchmark-isp2026]: two identical DACs, one with 3 dB of extra headroom and one clipping
  at 0 dBFS, on a commercial track with hundreds of intersample peaks up to +1.8 dBFS; ABX 61/100 correct without
  looping (one-sided binomial p = 0.018, computed here); a short loop "should make this test much easier". Grade C:
  one listener, the designer of high-headroom DACs (conflict of interest), but a real blind result.
- **Strand 2023, Luleå bachelor thesis** [strand2023]: 21 students (12 sound engineering, 9 music), one uncompressed
  hard-rock master, overload produced by a current interface at maximum output; overload distortion "generally
  inaudible", no preference; the guitar-solo section came near significance; 19 of 21 rated the test extremely hard.
  The thesis also measured that modern converters lack the headroom to avoid overload, which occurs only at the
  device's maximum output level. Grade C (one track, one device, small N).
Not read: the Gearspace thread "Intersample clipping IS audible".
(e) What is certain is the size of the error when it happens: a clipped intersample peak produces a broadband error
whose in-band part is of the order of the overshoot amount (tens of dB below the signal for a 1-3 dB over), lasting a
fraction of a millisecond per event; on a loud, dense master it is masked by the music at the same instant, but it is
not a negligible-by-construction artefact like those in §4. (f) Because headroom costs nothing at 24 bits, the
chain should simply prevent it (the [engineering page on headroom](../../engineering/headroom-and-true-peak.md)).

## 7. What this means for the chain

1. Keep the analogue output band-limited above the audio band (e.g. a DAC's own analogue filter, or a digital filter
   that removes images and shaper noise above a few tens of kHz before a power amplifier), because the only proven
   route from ultrasound to hearing is intermodulation downstream. For PCM 705.6k output with a low-order shaper this
   is already satisfied in band (§2 noise table); for DSD output it is a measurement to make.
2. A high-order PCM shaper's ultrasonic noise is harmless through smooth nonlinearities; whether a NOS R-2R ladder's
   non-smooth nonlinearity folds it back must be measured (the [engineering page on noise shaping](../../engineering/noise-shaping.md); `08-dac-architecture/`).
3. Dither and word length at the 24-bit output serve linearity, with the floor already below hearing (§4); headroom against intersample overs costs level only.
