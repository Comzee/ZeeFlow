# Dynamic EQ: bands whose gain follows the level

Summary. A dynamic EQ is an ordinary bell or shelf whose gain is moved by the level of the signal. Three things decide whether
it is clean: the detector's speed, how the moving gain reaches the filter, and the sample rate. Fast detectors make harmonic
distortion on bass (a 10 ms time constant gives −31 dB of third harmonic on a 50 Hz tone here); a stepped gain clicks; and at 44.1k the products
of a fast detector fold back into the audio band, which at 705.6k they do not (46 dB lower here). All three have
cheap answers. What is missing is a reason to have one in a player: no listening test was found that shows a gain for finished
music, and the nearest evidence, on multiband compression, points to "slow or not at all". The one level-dependent EQ with
support is loudness compensation tied to the volume control, and that needs no detector.

Evidence classes (a)-(f) as in the topic [README](README.md). Script: `scripts/dyn_eq_modulation.py` (+ `.out`).
Contents: §1 structures · §2 moving a filter without clicks or instability · §3 distortion and aliasing · §4 real code · §5 evidence · §6 for a player

## 1. Structures (a)

- **Static part:** a bell or shelf at f₀, Q. **Side chain:** a detector, usually fed through a band-pass at the same f₀, so that
  the band reacts to its own content. **Gain law:** a map from detected level to band gain. **Ballistics:** attack and release.
- **Two gain laws are in use.** The compressor law: x dB of change per dB over a threshold. The two-gain law: the band moves
  between a resting gain and a target gain as the level crosses a window around the threshold (ZLEqualizer, §4). The second
  bounds the band's gain by construction, which matters for headroom.
- **Against a multiband compressor:** a crossover splits the whole signal, so its phase rotation is there even when nothing is compressed
  and the bands must sum back. A dynamic EQ at rest with 0 dB gain is a wire. That is the main argument for it (a).
- **Cheap form:** write the bell as H(z) = 1 + (G − 1)·H₁(z). With H₁ fixed only one multiplier moves and no coefficient is
  recomputed. A NeoFidelity patent does exactly this to keep a boost from clipping: the gain falls from G to 1 as the band's
  own output rises [us-9288579] (c). The catch: with H₁ fixed the bandwidth in a cut is not the mirror image of a boost (a).
- **Combining the two boxes** into one processor was set out by Wise in 2007 [wise-2007] (abstract only, [still to read](../still-to-read.md)).
- **Relation to loudness compensation:** that is also a level-dependent EQ, but the level is the volume setting, not the
  signal: `volume-loudness-normalisation.md` §5.1. A DTS patent joins them, driving equal-loudness correction from
  the running level of the programme [us-9391579] (c).

## 2. Moving a filter without clicks or instability

**Stability.** A filter that is stable at every fixed setting can still blow up while its settings move. The trapezoidal
state-variable filter (SVF) is proved stable for any movement of cutoff and damping within bounded positive ranges; the
direct form 2, lattice and normalised ladder have no such guarantee [wishnick-2014] (a). A later criterion covers more
structures [werner-2022] (a).

**Clicks.** Stability does not mean silence. Wishnick's listening test (21 people, one abrupt jump in filters at 80-120 Hz)
found the SVF good on average, a stabilised transposed direct form better, and the SVF worst exactly when a **peaking gain**
jumps, because its output weights jump [wishnick-2014] (b). For a dynamic EQ that is the case that matters. The same test found
that sideband energy predicts the rating and the size of the transient does not (r = 0.11), so "minimise the transient" is the wrong goal.

Computed here (e): a 100 Hz bell taken from 0 to +6 dB while a 100 Hz tone plays; energy above 1 kHz against the tone, in dB.

| movement | SVF | transposed DF2 | DF1 |
|---|---|---|---|
| one jump, at a crest | −36 | −60 | −104 |
| one jump, at a zero crossing | −61 | −83 | −82 |
| 20 ms straight ramp, updated every 0.73 ms | −51 | −75 | −98 |
| 20 ms straight ramp, updated every sample | −78 | −100 | −136 |
| 20 ms raised-cosine ramp, updated every sample | −108 | −129 | −162 |

- The SVF is the noisiest here in every row, as Wishnick's peaking-gain case suggests. Its virtue is stability and freedom of cutoff, not quiet gain steps: **smooth its gain**.
- Updating every sample instead of in blocks is worth 25-65 dB, and a smooth ramp shape another 25-30 dB, but only when the updates are that fine.
- What counts is the update interval in time. At 705.6k, updating every 16 samples gives the same figures as every sample at
  44.1k, so the tangent and exponential need computing only once per 16 samples.
- The table is one filter and one tone in double precision. It does not test DF1 or DF2 for stability under fast movement.

## 3. Distortion and aliasing from the detector

A gain that follows the wave inside its own period is a waveshaper. A one-pole detector on |x| leaves a ripple at twice the
tone's frequency, about (2/3)/√(1+(4πfτ)²) of the mean, and that ripple multiplies the tone into a third harmonic (a).
A steady 50 Hz tone 8 dB over threshold, 0.5 dB of cut per dB (e):

| time constant τ | 2 ms | 10 ms | 50 ms | 100 ms | 300 ms |
|---|---|---|---|---|---|
| 150 Hz product, detector on \|x\| | −19 dB | −31 | −45 | −51 | −60 |
| detector on x² | −20 | −32 | −46 | −52 | −62 |

So a bass band wants 100 ms or more, whichever detector. A decoupled smooth attack and release adds less than a branching one
[giannoulis-2012] (`limiting-and-clipping.md`).

**Aliasing.** The ripple at 2f puts products at 3f and up. For treble those pass half the sample rate and fold back as tones
that belong to nothing. A 13 kHz tone in a dynamic treble shelf, everything in the audio band except the tone (e):

| τ | 44.1k | 176.4k | 705.6k |
|---|---|---|---|
| 0.05 ms | −28 dB | −53 | −75 |
| 0.2 ms | −39 | −64 | −85 |
| 1 ms | −52 | −78 | −99 |
| 10 ms | −72 | −98 | −119 |

The high rate buys 46 dB with no oversampling inside the EQ. Sierra (2023) compares oversampling with the other cure, limiting the bandwidth of the
signals that enter the compressor [sierra-2023] (abstract only). The gain movement itself still makes in-band sidebands around
each tone at any rate; a high rate does nothing about those.

**Two traps in the ballistics (e).** (1) "10 ms attack" means a time constant of 10, 4.6, 2.2 or 1.6 ms depending on the author (§4
is a case of 1.6), so times cannot be copied between products. (2) A 32-bit one-pole follower stalls short of its target at a high
rate: with τ = 1 s it stops 0.02 dB short at 44.1k and 0.18 dB short at 705.6k. Keep the detector in double precision, or run it decimated.

## 4. A real implementation, read in the code

ZLEqualizer (AGPL, commit 0d20174) [zlequalizer] (b, by reading):

- Side chain: band-pass by default → |x| or squares summed over the channels, optional RMS window → level in dB → mapped to 0…1
  across threshold ± knee and **squared** → follower → band gain = resting gain + portion × (target − resting gain).
- One-pole branching attack/release, or a smooth decoupled one, or a mix. Defaults 50 and 100 ms. The coefficient is
  exp(−2π·1000/(fs·t)), so the real time constant is t/2π: 8 and 16 ms. By the table in §3 those defaults are fast for bass.
- The gain is recomputed and the filter updated **every sample**, in double precision, in SVF, transposed direct or parallel form.
- LSP's parametric equaliser, a common open-source alternative, has no dynamic mode in its source (b).

## 5. Do listeners want it?

No controlled test of a dynamic EQ on finished stereo music was found. What exists nearby:

- **Multiband compression of music, listeners with hearing loss** (the group it is meant to help): for classical, no compression and slow
  (1 s release) were equally liked and both beat fast (50 ms); for rock, no compression beat both, and 3 channels beat 18.
  Acoustically it "diminished amplitude contrasts and upset spectral balance", more with more bands and faster release [croghan-2013] (b).
- **Broadband limiting, normal hearing:** at equal loudness, mild limiting changed nothing and heavy limiting was liked less
  [croghan-2013] (b). Another group found no preference for less compressed originals over remasters, and answers that
  were not consistent from one hearing to the next [hjortkjaer-2014] (b, abstract).
- **Masking compensation in a mix:** 10 subjects, a plug-in that moves one track's EQ against another's; helped a vocal about as much as
  turning it up [presti-2024] (b). A mixing tool, not a playback one.
- **Loudness compensation:** 18 people set the bass at 40-80 dB SPL to match a reference; the 11 who were consistent landed on average on a first-order
  shelf derived from the equal-loudness contours [fierro-2019] (b). This shows the *law* is right for balance; it is not a preference test.
  Bose's 1982 patent says boosting only below 200 Hz sounds better than following the contours higher up, because voices go boomy [us-4490843] (c).

Judgement (f): the master already had its dynamics set by someone listening. A signal-driven EQ in a player undoes that, and
the evidence does not show that people want it. Its defensible uses are repair (a harsh master, a room mode that is only
trouble when loud) and protection of a small loudspeaker.

## 6. What this means for a player at 705.6/768 kHz

1. **Signal-driven dynamic EQ undoes the master's dynamics, and no evidence was found that listeners want it** (§5). If level-dependent EQ is wanted, build loudness compensation driven
   by the volume setting: static between volume moves, no detector, no distortion.
2. If one is built, put it after the upsampler with the other EQ. Aliasing is then not a design problem and needs no inner oversampling.
3. Double precision for filter and follower. Compute the gain every 16 samples and interpolate it, or per sample if cheap. Raised-cosine or
   two-pole smoothing, never blocks of 0.7 ms or more.
4. Time constants of 100 ms or more for bands below 100 Hz. State them as time constants.
5. Prefer the two-gain law with **cuts only**. A boost has to be paid for in headroom at its maximum, all the time, since the per-track
   gain (README item 5) cannot know the peak unless the scan runs through the dynamic stage too.
6. When static, the stage must be bit-identical to the static EQ. That is the test to write first.

Open: whether §3's −45 to −60 dB third harmonics on bass are audible on music. They sit where masking by the fundamental is strong, and no test was found.
