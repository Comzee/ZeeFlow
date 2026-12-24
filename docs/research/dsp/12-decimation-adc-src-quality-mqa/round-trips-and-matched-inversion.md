# Round trips, matched up/down conversion, and undoing a known recording filter

**Summary.** Measured on real music: a good SRC round trip (44.1 → 96 → 44.1 kHz, SoX `-v`) is transparent below
18 kHz (residual −95 to −137 dB) and loses only what its own transition band removes; after 16 trips the residual
is still −73 dB at 10-18 kHz. FFmpeg's default converter is not: one trip leaves −101 dB below 10 kHz but −24 dB at
18-20 kHz, and 16 trips erase everything above 18 kHz. Each trip's loss is set by the narrower of the two filters.
Undoing a known decimator is a small linear gain (≤ 4.6 dB at 21.9 kHz for a half-band ADC) that restores
magnitude but cannot remove the alias. A decimator can also be designed for a known later interpolator: that helps
a lot when the interpolator is short and not at all when it is long (computed). Phase correction of 1980s analog filters works only if the filter is known.

## Contents
1. Repeated SRC: measured
2. Matched up and down conversion; the best decimator when the later upsampler is known
3. Inverting a known decimation filter: what it can and cannot do
4. Phase linearisation of analog-era recordings
5. Consequences for our chain

---

## 1. Repeated SRC: measured

Test [calc-roundtrip, `scripts/round_trips.py` + `.out`]: 30 s of the 24/96 live recording made into a 44.1 kHz
file that fills the band (SoX `-v -s`, flat to ≈ 21.8 kHz), then taken 44.1 → 96 → 44.1 kHz N times in 32-bit
float. Residual (output − input) power relative to the input's power in each band:

| Converter | N | 0-10 kHz | 10-18 | 18-20 | 20-21 | 21-22.05 |
|---|---|---|---|---|---|---|
| SoX `-v` (95 % band, 175 dB) | 1 | −137.4 | −94.6 | −70.7 | −18.5 | −0.7 |
| | 4 | −131.4 | −84.4 | −58.7 | −11.2 | 0.0 |
| | 16 | −125.2 | −73.0 | −46.7 | −7.5 | 0.0 |
| SoX `-v -s` (99 % band) | 1 | −137.6 | −97.1 | −76.6 | −67.5 | −23.6 |
| | 4 | −131.6 | −89.3 | −64.7 | −55.5 | −18.3 |
| | 16 | −125.4 | −79.5 | −52.7 | −43.5 | −15.3 |
| FFmpeg swr default | 1 | −101.3 | −83.2 | −23.6 | −10.3 | −4.6 |
| | 4 | −89.2 | −71.2 | −13.1 | −2.6 | −0.3 |
| | 16 | −77.2 | −59.1 | −5.7 | −0.1 | 0.0 |

Reading (class (e) on one recording; the trends are general):
- Below 10 kHz the SoX residual is at the float32 file's numerical floor (−137 dB) and grows 6 dB per 4× trips
  (independent errors add in power). Transparent by any standard.
- The top band is lost once and then stays lost: SoX `-v` removes 21-22.05 kHz on the first trip (its passband
  ends at 95 % of 22.05 = 20.9 kHz). The 10-18 kHz residual of SoX `-v` (−95 dB, rising to −73) is passband ripple
  and phase error of the long filter compounding; `-s` is better there because its passband is wider.
- FFmpeg's default (`filter_size` 32, cutoff 0.97, Kaiser β 9) droops −1.3 dB at 20 kHz per conversion
  (`downsampling-and-mastering-src.md` §4); two conversions per trip, so after 16 trips the 18-20 kHz band is gone
  and the 0-10 kHz residual is −77 dB. A chain of default FFmpeg conversions (common in streaming and video
  pipelines) audibly dulls nothing in one pass but measurably erodes the top octave over many.
- The measured "transparency" of a round trip is therefore a property of the **filters' passband edge and ripple**,
  not of the sample rates. A 44.1 kHz file already band-limited by a mastering SRC (residual < −30 dB at 21.5 kHz,
  `spectral-forensics.md` §5) loses nothing further in a SoX-quality round trip.

## 2. Matched up and down conversion

When a chain must go up and come back down (e.g. process at 705.6 kHz, output at 44.1 kHz to a fixed-rate device),
the round trip's response is the product of the two filters' passbands (the images and aliases fall in each
other's stopbands). Two consequences (class (a)):
- **Perfect-reconstruction pairs exist** only for the trivial or the non-bandlimited cases (e.g. a polyphase
  interpolator that keeps the original samples, followed by plain decimation by the same factor: the output equals
  the input exactly). A half-band or any Nyquist (L-th band) interpolator has this property: its zero crossings at
  multiples of L leave the original samples untouched (dsp-01 `oversampling-and-reconstruction.md`;
  `../04-phase-time-domain-apodizing/apodizing.md` on Nyquist vs non-Nyquist filters). An apodizing (non-Nyquist)
  interpolator changes the original samples; taking its output back down does not return the input.
- Down then up (e.g. 96 → 44.1 → 96 kHz) can never be transparent above the lower rate's band: the
  content between 20.9-22 kHz and 48 kHz is gone (`spectral-forensics.md` §2 shows the measured cliff).

**The best decimator for a known later upsampling filter** (theory (a): sampling and synthesis as an orthogonal
projection, `../01-sampling-theory/generalised-sampling.md` §5-6; the audio case computed here (e)). Take 2:1 down and
1:2 up at high rate F. After the pair, the output at f holds `H(f)G(f)X(f)` plus the folded `H(F/2−f)G(f)X*(F/2−f)`.
- If the interpolator `G` is fixed, the decimator with the least total squared error, for every signal, is
  `H(f) = G*(f) / (|G(f)|² + |G(F/2−f)|²)`: the interpolator's own shape, time-reversed, divided by a correction that
  is periodic at the low rate. It is a short-looking, leaky filter when `G` is short.
- If the decimator `H` is fixed and the signal spectrum S is known, the best interpolator is the Wiener one,
  `G(f) = S(f)H*(f) / (S(f)|H(f)|² + S(F/2−f)|H(F/2−f)|²)`: it lifts what `H` drooped and backs off where the band is
  mostly alias. This is the design an "alias-aware" reconstruction filter would use, and the reason it needs both the
  converter and the spectrum.

192 → 96 → 192 kHz on a 12 dB/octave model spectrum [calc-matched, `scripts/matched_pair.py` + `.out`], error power
relative to the signal:

| Decimator → interpolator | error 0-20 kHz | error 0-96 kHz | folded part, 0-20 kHz | gain at 20 kHz |
|---|---|---|---|---|
| (1,2,1)/4 → (1,2,1)/4, uncorrected | −36.7 dB | −31.9 | −73.4 | −1.89 dB |
| least-squares match → (1,2,1)/4 | −65.9 | −35.4 | −72.1 | −0.11 |
| long half-band → (1,2,1)/4 | −42.5 | −34.1 | none | −0.95 |
| (1,2,1)/4 → Wiener interpolator | −72.0 | −38.5 | −72.0 | 0.00 |
| long half-band → long half-band | none | −38.9 | none | 0.00 |
| long half-band → Wiener interpolator | none | −39.0 | none | 0.00 |

**Conditions of the figures.** 192 → 96 → 192 kHz; error measured over 0-20 kHz only; a model spectrum falling 12 dB per octave; the interpolator
is linear interpolation. Under those conditions matching the decimator gains **29 dB** over the plain triangle pair (−36.7 to −65.9) and **23 dB** over a
long half-band in front of the same interpolator (−42.5 to −65.9). Over the whole band to 96 kHz the gain is only 3.5 and 1.3 dB. "23 dB" must not
be quoted without these conditions.

Reading: (1) matching is worth 23-29 dB in the audio band when the interpolator is as poor as linear interpolation, most
of it plain droop correction (the uncorrected pair is 1.9 dB down at 20 kHz; a fixed equaliser would recover most of the gain); (2) with a long filter on both sides there is nothing left to match in the audio band;
(3) once a leaky decimator has folded, its alias (−72 dB here) is the floor whatever the decoder does. MQA is the
shipped example of joint design: its patent designs the pair together, buys a short total impulse response, and pays
exactly that floor (`mqa.md` §3). For a player that owns only the upsampling half, the decimator is given: long
filters are optimal by this criterion, and only the 20-22.05 kHz band has anything to decide.

**What the literature says about matched pairs.** The idea is much older than MQA:
- *Joint design for a random signal.* Malvar and Staelin (1988) design FIR pre- and postfilters together for decimation and interpolation, minimising the mean square error for a given signal
  spectrum [malvar-staelin1988, abstract]. Their result has the form of the two rules above: each filter is optimal given the other and the spectrum.
- *Splines and consistent sampling.* Given a B-spline synthesis, the best analysis filter is its dual; the pair is an orthogonal projection (references in topic 01, `generalised-sampling.md` §5-6). The first rule above is that dual.
- *Filter banks.* Conjugate-mirror pairs make the decimator the time reverse of the interpolator, and cancel folding between bands (`controlled-aliasing-and-undersampling.md` §7). Here the "match" is exact, but needs both bands.
- *MQA.* The patent designs encoder and decoder filters "as a pair", but for a different goal: the shortest end-to-end impulse response, with aliasing limited to a stated level (`mqa.md` §3). It is not a least-squares match and is not claimed to be.

**"De-blurring" is a different operation.** It means correcting the response of a converter used **before** the encoder. Mathematically it is the inversion of §3 below with all its limits: phase and droop can be corrected if the filter is
known, the fold cannot, and a wrong guess makes things worse (§4: 40 → 77 µs). No published method, coefficients or
measurement of MQA's de-blurring was found. The one trace here is a dispersive phase difference between a 1× MQA encode and the
label's CD-rate file of the same recording (`mqa.md` §6.1), whose cause is not established.

## 3. Inverting a known decimation filter

If the ADC's (or mastering SRC's) final decimation filter `H` is known, its in-band magnitude and phase can be
inverted by a post-filter `1/H` up to the frequency where `H` becomes small. For the half-band ADC model
(0.4535/0.5465 fs) [calc-roundtrip]:

| Frequency (44.1k out) | `|H|` | gain an inverse needs | alias gain `1−H` there |
|---|---|---|---|
| 20.0 kHz | 0.00 dB | 0.00 dB | −100.7 dB |
| 21.0 kHz | −0.43 dB | +0.43 dB | −26.3 dB |
| 21.5 kHz | −1.93 dB | +1.93 dB | −14.0 dB |
| 21.9 kHz | −4.58 dB | +4.58 dB | −7.8 dB |

What it can do: restore the true level of 21-22 kHz content (≤ 4.6 dB) and, for a minimum-phase ADC filter, its
phase (a linear-phase ADC filter needs no phase inversion). What it cannot do: remove the alias. The alias is a
different signal folded onto the same output frequency, scaled by `1 − H`; any linear filter after the fact scales
the alias and the true content by the same factor, so alias/true is unchanged (the real-music figures of
`spectral-forensics.md` §1: −21 to −24 dB at 21-21.5 kHz, −6.5 to −7.4 dB at 21.5-22.05 kHz). Restoring the level of
the top band also restores the alias's level; an exact inverse of a half-band ADC thus **raises** the alias in
21.5-22.05 kHz by up to 4.6 dB in absolute terms. This is the strongest technical argument for an early or
apodizing roll-off on 44.1 kHz material, rather than "undoing" the ADC (class (e)).

dsp-04 computed the time-domain side: matched deconvolution gains 1-2.4 ms of shorter ring but is fragile to a
100 Hz error in the assumed edge (`../04-phase-time-domain-apodizing/decision-framework.md`). With the band-edge
fingerprint not recoverable blind (`spectral-forensics.md` §5), exact inversion is only for files whose converter
is known from provenance.

## 4. Phase linearisation of analog-era recordings

Pre-1988 digital masters used steep analog elliptic or Chebyshev anti-alias filters whose group delay rises sharply
in the top octave. Computed (`adc-and-decimation-chains.md` §7; `scripts/analog_aaf_phase.py`): a 9th-order
elliptic at 20 kHz delays 18 kHz by 81 µs and 20 kHz by 262 µs relative to 1 kHz; a 1023-tap FIR correction
designed for the exact filter reduces the 0.1-19 kHz spread from 116 µs to 0.05 µs, but designed for a filter
400 Hz off it leaves 17-28 µs, and applied to a different filter type it makes things worse (C7: 40 → 77 µs;
B9: 33 → 83 µs). So: correct only with the filter known (manufacturer's schematic, a measured calibration tone
of the era's machine). Sony PCM-1610/1630 era masters are the main candidates (`adc-and-decimation-chains.md` §7,
[still to read](../still-to-read.md) for the missing designs).

## 5. Consequences for our chain (class (f))

1. Our upsampler is a one-way trip (44.1k family ×16); round-trip transparency matters only where a stage goes
   down again (a DSD or 44.1k output path): use a SoX-`-v -s`-class filter there, never a short default.
2. Do not offer "undo the ADC" as a default. Offer it only where provenance names the converter and its filter;
   otherwise prefer the early roll-off that attenuates the alias region.
3. Treat analog-era phase correction as an opt-in per-album profile with a named filter model, never automatic.
