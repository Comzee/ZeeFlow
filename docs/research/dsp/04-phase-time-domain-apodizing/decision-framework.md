# Choosing a reconstruction filter's time-domain behaviour: a decision framework, the research front, and experiments

**Summary.** The choice has three independent knobs: where the stopband begins relative to the source's Nyquist
(apodizing or not), how wide and how smooth the transition is (which sets the ring's length and tail), and the phase
(where the ring goes). The right setting depends on the source rate and on the recording's own band edge, which is
measurable from the file. At 44.1k every option is a trade that this doc lays out with numbers; at 88.2k and above a
gentle 20-40 kHz apodizer is better on every time-domain measure at no audible-band cost. The research front is
*matching the reconstruction to the recording* (fingerprint the ADC/SRC edge, then set the apodizer's edge and width
from it; computed, exact deconvolution of a sharp ADC edge shortens the system ring 1-2.4 ms further than a plain
apodizer but fails badly if the edge estimate is 100 Hz low), plus less pre-response by
intermediate phase, and phase-linearising minimum-phase recordings. Of eight offline experiments (A-H), A has been
run on a local library: real tracks do excite the band edge (90 % have signal at 21.0 kHz).

**Contents**
1. The three knobs and what each costs (one table)
2. Decision procedure by source
3. What not to do (common errors in the literature and on menus)
4. The research front: ideas that would advance the state of the art
5. The experiments, in priority order
6. Questions this topic cannot answer (pointers)

---

## 1. The three knobs

| Knob | Options | Time-domain effect | Cost | Where shown |
|---|---|---|---|---|
| Stopband start vs source Nyquist | half-band (−6 dB at fs/2) / apodizing (full attenuation at fs/2) / leaky | apodizing removes the *recording's* band-edge ring only if its edge lies below the recording's transition | apodizing at 44.1k: 0.5-3.6 dB at 20 kHz or a ring as long as the transition is narrow; leaky: images 8-22 dB below the tone near 25 kHz | `apodizing.md` §2-4; `slow-short-and-nos.md` §3 |
| Transition width and shape | narrow (10 Hz-2 kHz) / wide (4-20 kHz); linear ramp, raised cosine, Kaiser, erf (Gaussian window) | ring length ~ 1/width; tail law set by the shape's smoothness; corners beat | narrow = long ring; wide = droop or leakage at 44.1k; Gaussian shape = 1.5-1.6x the taps of Kaiser | `ringing-and-gibbs.md` §1-3; `gaussian-and-time-frequency-optimal.md` §4 |
| Phase | linear / minimum / intermediate p | linear: symmetric ring, 8.9 % step overshoot; minimum: no pre-ring, ~2x post-ring and 21-24 % overshoot; intermediate: in between | minimum at 44.1k: 0.18-0.52 ms extra delay of 20 kHz vs LF, 65-95° at 15 kHz; latency differs by up to the half-length | `phase-and-minimum-phase.md` §6-7; `ringing-and-gibbs.md` §4 |

The knobs are independent: every phase choice exists for every magnitude (a minimum-phase or intermediate version of
any linear-phase design, `phase-and-minimum-phase.md` §4-6).

## 2. Decision procedure by source

**Source at 88.2 kHz or above.** The audio band and the source's band edge are an octave apart. Use an apodizing
reconstruction with a 20-40 kHz (or 24-44 kHz at 96k) transition: computed, the chain's ring above −100 dB falls from
0.44 to 0.18 ms (linear) or 0.05 ms pre-response (minimum phase), at no cost below 20 kHz
(`apodizing.md` §8). Phase: linear and minimum differ by a few µs in band; minimum phase shortens the (ultrasonic)
pre-ring further. Craven's published filters are ready-made and better than our taper: 31 taps at 96k (0.06 / 0.24 ms, −0.10 dB at 20 kHz) or 19 symmetric taps
(0.13 ms, −0.14 dB), 15-17 taps at 192k (`apodizing.md` §1a, §8). The best balanced at 96k is his numerical one, 33 taps
(0.06 / 0.17 ms, −0.04 dB, half the delay variation of the 31-tap one, a pre-swing at −49.5 dB). Use one apodizer per chain: a recording already apodized gains nothing from a second.
The only other trade is that genuine content above 20-40 kHz is removed; state it on the menu. A long
Nyquist sinc (sinc-Ll) at these rates is the most faithful reconstruction *of the file* and the longest ring; offer
both.

**Source at 44.1/48 kHz, recording's band edge unknown.** Measured on one library (`ringing-and-gibbs.md` §6), the likeliest case by far is
a file occupied to Nyquist with no sharp edge (70 % of tracks); a sharp edge at 20.5-21.5 kHz comes second (24 %). No option dominates (`apodizing.md` §4 table):
- *Nyquist sinc, very long* (sinc-Ll, Chord): reproduces the file exactly up to 22.05 kHz, half the image at 22.05 kHz,
  rings at 22.05 kHz for hundreds of ms but only with what the recording put there.
- *Apodizing at ~21 kHz, very narrow* (sinc-Mx): removes the recording's 21-22 kHz content and ring, adds its own
  21.02 kHz ring of hundreds of ms when the recording has content at 21.0 kHz (`ringing-and-gibbs.md` §7-8).
- *Apodizing from ~19-20 kHz, 2 kHz wide* (Meridian, ESS/WM8741 presets): ring ~1-2 ms, −0.2 to −1 dB at 20 kHz.
- *Apodizing from 18.4 kHz*: the shortest ring of the full-attenuation filters for sharp-edged recordings (5.4 → 0.9 ms above −100 dB; for a 20-22.05 kHz
  edge only above −60 dB, 1.04 → 0.65 ms), no gain for a half-band one, at −3.6 dB at 20 kHz. (It was said to help every type; it does not.)
- *Slow / leaky*: short ring, images 8-22 dB below the tone, image IMD in nonlinear stages, no removal of the recording's ring.
Default recommendation (own judgement): the long Nyquist sinc as the reference, an early-apodizing option as the
alternative, and minimum or intermediate phase as a separate switch. No 44.1k apodizer that keeps the band to 20 kHz meets the condition of the paper that defined the
idea (zero from the start of the recording's own transition; `apodizing.md` §4): on nearly every real track it trades one ring for another. A leaky filter only with a clean post-filter
at a high rate (i.e. never as the only reconstruction).

**Source at 44.1/48 kHz, band edge measured from the file (Experiment B).** Set the apodizer's stopband edge just
below the measured transition start (this is Craven's own condition [craven2004 §1.9]) and its width no narrower than the recording's: the system then rings like the
apodizer alone, which is the shortest ring possible without discarding band below the recording's own edge. If the
recording is clean to 22.05 kHz (sharp modern ADC, no alias band), prefer the Nyquist sinc: no apodizer can shorten
a ring that the reconstruction itself creates at the recording's edge without moving the edge down.

**Upsampling for a NOS / R-2R DAC.** Reconstruct fully in software to 705.6/768k; the DAC's zero-order hold then
costs 0.012 dB and leaves images from 685 kHz (`slow-short-and-nos.md` §7; the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)). Nothing in the DAC's
behaviour argues for a slow filter in software.

**Output rate 176.4k-768k or DSD64-1024: only the first stage matters for time.** Computed (`research_front.out`
§3, Kaiser 150 dB, linear phase, pass to 20 kHz): the 44.1k → 88.2k stage rings above −100 dB for 1.9 ms each side;
every later ×2 stage has a transition from 20 kHz to (input rate − 20 kHz) and rings for 96 µs (88.2k → 176.4k),
31 µs, 13 µs, 6 µs and 3 µs (1411.2k → 2822.4k), at ultrasonic frequencies that the first stage has already emptied,
so those rings are not excited by the signal at all. The phase and apodizing choices of this topic therefore apply to
the first (or single long) stage; the later stages can be short linear-phase half-bands whatever the output, PCM or
DSD (topic 03 for the structures, topic 07 for the modulator, whose signal transfer is flat in band).

## 3. What not to do

1. **Judge a filter by its single-sample impulse response.** The impulse is a full-band signal hardly any
   44.1k recording contains; ringing in real output scales with the recording's density at the transition (`ringing-and-gibbs.md` §5).
2. **Equate "apodizing" with "short ringing".** On menus it means only full attenuation at fs/2; sinc-Mx is apodizing
   and rings for hundreds of ms (`apodizing.md` §7).
3. **Equate "slow" with "apodizing".** Slow filters are −6 dB or less at fs/2: they pass the recording's ring and
   add images (`slow-short-and-nos.md` §4).
4. **Call a minimum-phase filter "shorter".** It is as long; it moves the ring after the peak and lengthens it
   (`ringing-and-gibbs.md` §4; `phase-and-minimum-phase.md` §1).
5. **Count taps instead of describing the transition.** Ring length follows the transition; taps follow both
   transition and stopband (`ringing-and-gibbs.md` §1).
6. **Judge the passband by its ripple in dB alone.** ±0.005 dB is inaudible as a level change and can also be a pair of
   −71 dB echoes 0.3-1.3 ms either side of every transient (`passband-ripple-echoes.md`).
7. **Build minimum phase from a coarse cepstrum.** The tail "beyond N" is cepstral aliasing; use an FFT ≥ 256x N, or lift the
   stopband first and use 64x (`phase-and-minimum-phase.md` §3, §5).

## 4. The research front: ideas that would advance the state of the art

1. **Recording-matched apodizing (from Experiment B + D).** Commercial apodizers are fixed; HQPlayer counts "errors"
   and leaves the choice to the user (`apodizing.md` §7). A filter whose stopband edge and width are set per track
   from a fitted model of the recording's ADC/SRC transition would realise Craven's system argument exactly, at 44.1k,
   with the least in-band cost. The nearest prior art: HDCD (1995) matched the playback filter to an encoder-chosen
   anti-alias filter, signalled in the stream, and Meitner's IDAT (1993) switched filters by signal content
   (`commercial-filter-philosophies.md` §8b). No system found estimates the edge *from an ordinary file* (to the
   extent of the sources read here; topic 09 holds the commercial survey).
2. **Transition fingerprinting** as an analysis tool in its own right: the band-edge pre-tail of each isolated
   transient carries the ADC's transition centre, width and shape (beating for ramp-like edges,
   `ringing-and-gibbs.md` §3). The library survey (Experiment A) says how often there is an edge to find: about 30 % of tracks.
3. **Less pre-response without minimum phase's in-band cost**: intermediate phase with p = 0.25 (SoX `-p 12.5`) gives most of the
   pre-ring reduction; a band-limited all-pass that only acts above 21 kHz (so the audio band is untouched) is an open design problem.
4. **Gaussian-transition long sincs** (sinc × Gaussian window, `gaussian-and-time-frequency-optimal.md` §7): for a
   million-tap kernel the transition can still be a few Hz while the tail ends cleanly; "length" and "ring duration"
   become separable.
5. **Per-recording deconvolution of the ADC's transition** (computed, `scripts/research_front.out` §1). With the
   ADC's magnitude `A` known, a reconstruction `R = T·A/(A² + ε²)` makes the system exactly a chosen gentle target
   `T` (here a raised cosine 19.5-22.05 kHz), with no boost anywhere if `T` lies under `A`. System ring above −100 dB:

   | recording's ADC | Nyquist brickwall R | plain apodizer R = T | deconvolving R = T/A | T alone |
   |---|---|---|---|---|
   | sharp, linear ramp 21.5-22.05 kHz | 19.4 ms | 5.2 ms | 2.8 ms | 2.8 ms |
   | half-band 20-24.1 kHz (alias band ignored) | 418 ms | 2.5 ms | 2.8 ms | 2.8 ms |
   | Audition-like 21.8-22.05 kHz | 12.9 ms | 4.1 ms | 2.8 ms | 2.8 ms |

   (−60 dB extents: 0.52 ms for every apodized case; ring times are each side, linear phase.) So deconvolution buys
   1-2.4 ms over a plain apodizer, and only for recordings with sharp edges. It is fragile: with the ADC model's
   edge 20 Hz off the system ring is 3.3-4.0 ms; 100 Hz too high 6.1 ms; **100 Hz too low 299 ms** (the division
   boosts a band the model thinks is empty, recreating a sharp edge at 22.05 kHz). Rule: if the edge is estimated,
   bias it upward or skip the division; a plain apodizer below the estimated edge is robust. Aliases folded into the
   band by a leaky ADC cannot be deconvolved at all (topic 12).
6. **Phase-linearising a minimum-phase recording chain** (computed, `research_front.out` §2). A minimum-phase
   half-band decimator (20-24.1 kHz) delays 20 kHz by 146 µs more than 100 Hz (15 kHz: 34 µs, 19 kHz: 96 µs); a
   recording of a click carries pre 0.06 ms / post 4.1 ms of ring above −100 dB. A reconstruction with the conjugate
   phase makes the system linear phase (flat delay) and turns the ring into 2.2 ms each side. Detecting a minimum-phase
   ADC from the file (asymmetric band-edge tails around transients, Experiment B) and offering the correction is
   unpublished as far as the sources read here go; the trade is exactly the minimum-phase one in reverse (in-band phase
   exactness against pre-ring), and both directions are a listener's choice (topic 05).
7. **A published, reproducible metric set** for reconstruction filters on real tracks: system ring above −60/−100 dB
   (pre and post), the paired-echo probe's largest pre/post residual, step overshoot, gain at 20 kHz, 25 kHz image of 19.1 kHz, in-band group delay at 15/19/20 kHz. The
   literature and the reviews each report a subset; a full table per filter would make the trade in §2 visible.

## 5. The experiments, in priority order (all offline, real tracks, no device)

| Id | Question | Method | Where |
|---|---|---|---|
| A (**done**, one library) | How much energy do real 44.1k tracks have at 21.0-22.05 kHz, and what shape? | `scripts/library_census.py`, 164 tracks: median −55 dB at 21.0 kHz and −62 dB at Nyquist re 1 kHz; 70 % have no sharp edge | `ringing-and-gibbs.md` §6 |
| B | Can the recording's filter be fingerprinted? | fit centre/width/shape to pre-tails of isolated transients | `ringing-and-gibbs.md` §9 |
| C | How big is the ring of a million-tap filter cutting at 21.02 kHz in real music? | the same corner with a 10 Hz and a 1 kHz edge, difference before the transients | `ringing-and-gibbs.md` §9 |
| D | Does a matched apodizer beat fixed ones? | per-track edge from B; system ring metrics before/after | `apodizing.md` §9 |
| E | Attenuation vs intermediate phase for pre-response | same tracks, equal magnitude, metrics of §4.5 | `apodizing.md` §9 |
| F | Hi-res: 20-40 kHz apodizer vs Nyquist sinc | same tracks at 88.2/96k | `apodizing.md` §9 |
| G | Does ring *shape* matter at equal frequency and level? | Kaiser- vs Gaussian-windowed sinc, difference | `gaussian-and-time-frequency-optimal.md` §7 |
| H | Image IMD on real music | `imd_images.py` with real tracks in place of the twin tone, leaky vs clean | `slow-short-and-nos.md` §3 |

A has been run: real tracks do have energy there, so D and E are not empty questions; C gives the size of the effect. B matters for the third of tracks that have a sharp edge. Listening tests built on C-H belong to
topic 05's protocol.

## 6. Questions this topic cannot answer

- Whether any of these time-domain differences is audible, at what level, for which listeners: topic 05.
- Which window and design method gives a given transition with the fewest taps: topic 02.
- How SoX, r8brain and libsamplerate implement phase and intermediate phase in code: topic 03.
- HQPlayer's filter catalogue: topic 09 (its Apod column and counter, as published, are in `apodizing.md` §7).
- MQA's folding and its time-domain claims in the codec, and ADC decimation filters as measured: topic 12.
- Reconstruction beyond fixed LTI filters (consistent/sparse/learned reconstruction): topic 13.
- Headroom for inter-sample overs and Gibbs overshoot: topic 11.
