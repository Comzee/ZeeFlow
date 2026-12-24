# Each design decision in the chain against the best audibility evidence, and a home protocol to test it

**Summary.** For most design decisions in an upsampling chain fed from 44.1k-and-up sources the listening question is open:
an audible consequence has been *demonstrated* in independent, controlled tests only for the large ones (a 16-bit noise floor at very high gain,
intermodulation of strong ultrasound in a tweeter, linear-phase ringing at a cutoff in the middle of the audio band). The strongest positive evidence (Jackson et al., Putzeys)
points at *very steep* filters near 20-24 kHz being detectable, against no filter, when inserted into a wide-band stream (which a 44.1k file is not); the strongest
negative evidence (Meyer and Moran, Ohwan and Nittono's clicks, NHK, community tests; Nittono 2020 is inconclusive) says the 44.1k band limit itself is not heard on normal
music at normal levels. The table grades each decision; §3 is a protocol you can run on the real chain to find out more.

## Contents
1. The map: decision → evidence → grade → what to do
2. Confidence grades used
3. A home protocol (powered, blind, on the real chain)
4. What would change the map

---

## 1. The map

| decision | options | best evidence on audibility | confidence that the difference lies below hearing | recommendation |
|---|---|---|---|---|
| Reconstruction filter length (taps) at fixed passband and linear phase | 1k ... 1M taps | Below 20 kHz long and short outputs identical to 105-112 dB (computed, `filter-phase-and-ringing-audibility.md` §1); no controlled test of length found (Jackson 2014 is not one: filter against no filter; its 8.5 and 7.8 ms filters scored the same; a 2026 forum ABX of two clean 20 kHz filters against the original, 45/82, is not one either); designer claims both ways (Watts more taps; Laako/Putzeys shorter ringing) | high for the audible band; the only physical differences are 20-24 kHz response and image rejection | choose length for stopband depth, transition placement and passband ripple, not for "transients" (no fixed filter of any length moves transients in the audio band; images above 22 kHz shift the full-band peak by 46 ns at 601 taps, computed); enough taps that the passband is flat (< 0.01 dB) to 20 kHz and images are below the DAC's noise |
| Cutoff / transition placement (44.1k input) | flat to 21+ kHz (sinc-Mx, measured cutoff 21.02 kHz) vs gentle from 19-20 kHz | thresholds: most adults over 40 hear nothing above 14-16 kHz at music levels, though 39 % of ears aged 41-50 still respond at 16 kHz at the audiometer's limit; young listeners 18-20 kHz only at 70-100 dB SPL (`hearing-limits-and-ultrasound.md` §1-3); Putzeys: slight roll-off below 20 kHz less audible than an over-sharp filter (c) | high for listeners over 35; moderate for young listeners at high level | either is defensible; a transition of 1-2 kHz ending at 22.05 kHz removes the long ringing tail (-100 dB at 5 ms) at no cost in 0-19 kHz |
| Passband ripple (equiripple vs windowed-sinc design) | ±0.005-0.01 dB vs < 1e-6 dB | ripple of d makes broadband echoes of d/2 at ±τ (Wheeler 1939; Dunn 1998); equiripple DAC-chip filters measured at -73 dB, 0.58 ms early (Purifi 2026); computed: 225-tap equiripple -75.5 dB, 601-tap Kaiser -116 dB, 32,767-tap Kaiser -186 dB; not tested at these levels (±0.5 dB, echoes at -31 dB, was heard on music in a forum ABX, 51/72), but the nearest thresholds are -18 dB (comb filter, mean; -27 dB best listener, Brunner 2007) and -12 to -22 dB (click 1-1.5 ms before a click, Feth 1977) | moderate-high for -65 to -75 dB echoes (margin 40-60 dB, by extrapolation); high below -100 dB | keep passband ripple below about 1e-5 dB: this echo then lies below -100 dB; a Kaiser or Hann window does this from about 600 taps at 352.8 kHz (a Lanczos window needs about 1,200); check any equiripple or apodizing design for its echo level with a probe |
| Apodizing vs non-apodizing | replace the file's ringing vs pass it | signal processing certain (computed §3 of the filter file); audibility of either ringing open: no controlled test yet, and the Meridian group in 2014 only announced one | high | apodizing is the only way to change ringing already in a 44.1k file; offer it as a choice |
| Phase: linear vs minimum vs intermediate | | measured group-delay thresholds 0.5-2 ms at 0.5-12 kHz with impulses, about 2 ms near low-pass cutoffs of 10-20 kHz (NHK 1986, abstract; permissible slope about 900 dB/oct at 20 kHz); a min-phase 44.1k filter deviates < 0.2 ms to 15 kHz; at its cutoff 0.4-0.9 ms up to 900 dB/oct, but 4 ms (C1) and 24 ms (32k taps) for steep ones, over 2 ms only above 20.6-21.1 kHz (computed); Archimago 2015 blind preference null (C); Putzeys prefers linear (c) | high to 18 kHz; at the cutoff moderate for transitions of 2 kHz or more, untested for steeper ones | default linear phase (no deviation at any length); offer minimum phase as an option that moves baked-in pre-ring later, with a transition of about 2 kHz (at most 900 dB/oct), not as a minimum-phase million-tap filter |
| Output rate (705.6/768k vs 88.2-384k) | | no listening evidence either way; rate only moves images and shaper noise further out; the hearing side is indifferent above ~40 kHz | high for hearing; the DAC's behaviour per rate is a measurement question (`08-dac-architecture/`) | choose by DAC measurements (in-band noise, IMD, ultrasonic output) |
| Dither / noise shaper at the 24-bit output | TPDF flat, low-order, LNS15 | 24-bit floor below threshold up to L_fs ≈ 153 dB SPL (computed); shaped ultrasonic noise at -60 dBFS cannot reach the audio band through a smooth nonlinearity (-160 dB, computed); non-smooth ladder effects unknown | high for audibility of the floor; unknown for R-2R folding | TPDF or low-order shaping; high order only if a measurement on the actual DAC shows no in-band rise |
| Bit depth delivered | 16 vs 20 vs 24 | 16-bit TPDF floor audible above L_fs ≈ 105 dB SPL in quiet (computed; Meyer and Moran's +14 dB positive control); 20 bits enough to ≈ 129 dB SPL; community test 16 vs 24 null at normal levels (C) | high for ≥ 20 bits | 24-bit output; it is free |
| DSD vs PCM output | DSD64-512 vs PCM 705.6k | Blech and Yang 2004 ABX null between formats, 110 listeners, one converter for both (B-, secondary); Marui 2014 positive but confounded (C); no test of PCM-to-DSD conversion within one chain | low evidence either way; DSD64's ultrasonic noise is a real IMD risk in weak tweeters (computed) | decide by measurement of the specific DAC's two paths; prefer ≥ DSD256 if DSD |
| Sources above 44.1k (hi-res) | pass all vs band-limit | Reiss 2016 pooled 52-54 % (B); trained-listener studies positive, unreplicated; IMD through a single tweeter is a sufficient mechanism (Ashihara and Kiryu 2001, 66 dB SPL per partial, B) | moderate | pass the band (the chain does); band-limiting the analogue output to a few tens of kHz is not a loss |
| Inter-channel consistency | same filter, same clock | lateralisation from a one-ear all-pass at 35 µs low-frequency delay (Møller 2007, B) | high, if both channels share the chain | never let the two channels' filters or timing differ |
| Headroom before the oversampling filter | 0 vs -3 dB | intersample overs are real (the [engineering page on headroom](../../engineering/headroom-and-true-peak.md)); no controlled audibility data | n/a | keep headroom; it costs nothing at 24 bits |

## 2. Grades

High: physics plus measured thresholds put the effect at least 20 dB below threshold for all published listeners.
Moderate: below threshold for most listeners; the evidence has a gap (frequency region not measured, young
listeners at high level). Low: controlled evidence absent or contradictory.

## 3. A home protocol

The test should run on the real chain (player → engine → sender → receiver), so the comparison is made by the engine
switching its own filter/shaper, not by pre-rendered files on another machine. That needs one small feature: a **blind A/B/X control** in the player that, per trial, selects
the configuration at random from a hidden key, logs the choice and the answer with a timestamp, and never shows the
filter name. Everything else is procedure.

**Question first.** One variable per test (e.g. "sinc-Mx linear phase vs the same filter minimum phase", or "long vs
short linear-phase filter with identical 0-20 kHz response"). Write the hypothesis and the analysis before listening.

**Preparation.**
1. *Null the configurations.* Render 60 s of the test track through both configurations with the engine's own code
   and subtract after delay compensation; record the difference spectrum. If the difference below 20 kHz is under
   -100 dB (as computed for long vs short linear-phase), the test is a test of the 20-24 kHz band and of the DAC's
   behaviour with it; say so in the write-up.
2. *Level.* Match to 0.1 dB at the DAC output, measured (RMS of the track; check also the quietest 10 s).
3. *Delay.* The two configurations must start the music at the same instant (pad the shorter filter's delay);
   otherwise the switching time is a tell.
4. *Positive control.* A configuration known to be just audible to this listener: e.g. the same filter with a
   0.5 dB shelf at 10 kHz, then 0.25 dB. Find the level the listener detects at 75 % in a few runs; if they cannot
   detect the positive control, the test cannot detect anything smaller.
5. *Negative control.* The same configuration as A and B (catches tells in the switching itself).
6. *Material.* Short loops (5-15 s) chosen for the hypothesis: for ringing, sharp transients with content near
   20 kHz (cymbals, harpsichord, castanets, glockenspiel); for noise floors, fades and silence at the intended level.

**Run.**
1. Training: labelled A and B with free switching until the listener names a difference they believe they hear.
2. ABX with feedback after each trial, 20 trials; if above 14/20, switch to 2AFC ("which is A?") without feedback.
3. Main run: 2AFC (or ABX if no direction was found), **at least 40 trials per condition**, in blocks of 10
   with a rest between blocks (BS.1116 practice); a new loop each block is allowed. 40 trials detect a listener who is truly 70 % correct with power
   about 0.8 at α = 0.05 (26/40 needed); a 60 % listener needs about 155 trials (`scripts/reiss_reanalysis.out`).
4. Stop rule fixed in advance (number of trials, not "until significant").

**Analysis.** Exact one-sided binomial on the main run; report d' and bias; report the positive and negative controls
and every condition tried. A pass is the pre-registered criterion (e.g. ≥ 26/40) on the main run *and* the negative
control at chance. A fail with the positive control passed means "not audible to this listener at a sensitivity
better than the positive control", which is a useful, bounded statement.

**Cheap first tests (ranked by value to the design).**
1. Long vs short linear-phase filter with identical passband (our question): expected null if the 20-24 kHz
   band is inaudible to the listener; if it is not null, repeat with a 16 kHz low-pass applied in front of both (the
   result should vanish if the cue is band-edge content) and with the tweeter replaced by headphones (IMD check).
2. Linear vs minimum phase on 44.1k material with strong transients.
3. Apodizing (transition 19.5-21 kHz) vs non-apodizing.
4. LNS15 vs TPDF at the 24-bit output into the actual DAC (first by measurement: in-band noise with and without the
   shaper; listen only if the measurement shows a difference).

## 4. What would change the map

- An independent replication of Jackson-type filter insertion results with an IMD control, a 30 kHz-filter control and a ripple-free filter
  of the same cutoff (Jackson's filters had in-band ripple echoes near -58 dB, `hi-res-listening-evidence.md` §5)
  (would raise "steep filters near 20 kHz" to a real design constraint).
- A second measurement of group-delay thresholds at cutoffs of 15-21 kHz (one laboratory did it, NHK 1983-86, about 2 ms; the full 1986
  paper is unread), with slopes above 900 dB/oct; it would settle *steep* minimum phase against linear phase at 44.1k.
- A published, blind, powered test of filter length at fixed passband (none exists).
- A threshold for ripple-induced pre-echoes: the same filter with its passband ripple scaled so the echo pair steps
  from -40 to -100 dB at 0.5-1.5 ms, on castanets and piano, 2AFC with feedback (Dunn asked for this in 1998; the
  stimuli can be built exactly with the method in `scripts/passband_ripple_echoes.py`). It would confirm or refute the
  extrapolation of `scripts/pre_echo_bound.py`, which puts equiripple DAC-chip filters (-65 to -75 dB) some 45-60 dB
  below detection.
- Measurements of the actual DAC's in-band noise and IMD with each shaper and output rate (decides the dither and
  rate rows by measurement rather than by hearing).
