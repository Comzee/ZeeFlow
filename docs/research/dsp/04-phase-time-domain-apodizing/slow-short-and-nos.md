# Slow-rolloff, short and NOS reconstruction: what they leave, what they cost, and the case for them

**Summary.** A NOS (non-oversampling, zero-order-hold) DAC at 44.1k is a linear-phase low-pass with 3.2 dB of droop at
20 kHz and no image rejection: a 19 kHz tone's image at 25.1 kHz comes out only 2.4 dB below it. Slow and short
filters sit between: 8-22 dB of image rejection near 25 kHz and 0.3-3 dB of droop. Their in-band signal is exact
apart from the droop; the damage is ultrasonic and becomes audible-band distortion only through a nonlinear stage
downstream. Computed for a 19+20 kHz twin tone and a mildly nonlinear stage (−66 dB 2nd-harmonic class): NOS creates
new in-band intermodulation at 5.1 kHz at −72 dBFS, as large as the tones' own 1 kHz difference product; a slow
filter −86 dBFS; a sharp filter nothing above −170 dBFS. A gentle analogue post-filter does not help at 44.1k. The
time-domain gain they buy (no or ~1 cycle of ringing) exists only for content near the band edge, which is the same
content they image. Upsampling to 705.6k before a NOS stage removes the whole problem (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)).

**Contents**
1. The zero-order hold, exactly
2. Slow and short filters: what is on the market
3. Images and intermodulation downstream (computed)
4. The time-domain side: what slow/NOS filters really improve
5. The argument for them, and the argument against, separated by kind of evidence
6. Polynomial and spline interpolators (Wadia, HQPlayer polynomial, B-splines)
7. Consequences for our chain

Script: `scripts/imd_images.py` (`.out`); ZOH droop and image tables at every rate are in the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) and are not repeated.

---

## 1. The zero-order hold

A NOS DAC holds each code for `T = 1/fs`: output = sample train ∗ rect(T), so `H(f) = e^{−jπf/fs}·sinc(f/fs)`: a
pure delay of T/2 (linear phase) and droop `|sinc(f/fs)|`: −0.75 dB at 10 kHz, −3.17 dB at 20 kHz, −3.92 dB at
22.05 kHz for 44.1k [[engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)]. Images at `k·fs ± f` are only weighted by the sinc: the 24.1
kHz image of a 20 kHz tone is only 1.6 dB below it and the 25.1 kHz image of 19 kHz 2.4 dB (computed: `imd_images.out`
agrees), nulls only at exact multiples of fs. Cirrus's "NOS emulation" mode prints −3 dB at 0.443 fs
and 3.2 dB droop at 20 kHz, which is exactly the ZOH (a sample-repeat interpolation feeding the same oversampled
modulator, not a filterless path) [cs43198 Table 3-7; derived here: |sinc(0.443)| = −3.0 dB and |sinc(20/44.1)| = −3.15 dB]. Ayre's white paper gives
"−3.2 dB at 20 kHz" and images "reaching over 50% at 20 kHz unless additional analog filtering is employed"
[ayre-mp-wp]; dCS: "the frequency response at 20kHz is −3dB", "very little attenuation above 22.05kHz" [dcs-wp].

The ZOH's impulse response is one rectangle, T long: **no ringing at all**, before or after. That is the entire
time-domain case for NOS. Its step response has no overshoot (the kernel is non-negative,
`ringing-and-gibbs.md` §4).

## 2. Slow and short filters on the market (vendor data unless marked measured)

| Filter | −3 dB / −6 dB | gain at 20 kHz | stopband (start) | 25 kHz image of 19.1 kHz | group delay | source |
|---|---|---|---|---|---|---|
| AKM AK4497/4493 "slow" (44.1k) | −6 dB 21.0 kHz | (DF+SCF 0-20k: −5.0 dB) | 92 dB from 39.2 kHz | – | 6.5/fs (linear phase, `dac-chip-filter-menus.md` §3a) | [ak4497, ak4493] |
| AKM AK4490/4495S "slow" | −6 dB 18.2 kHz | −4.5 dB | 94 dB from 39.1 kHz | – | 6.63/fs (linear, measured [nihtila2019]) | [ak4490, ak4495s] |
| AKM AK4396 "slow" (2004) | −3 dB 18.2 kHz | 0/−5 dB | 72 dB from 39.2 kHz | – | 28/fs (linear) | [ak4396] |
| TI PCM1792A/94A slow | −3 dB 0.46 fs (20.3 kHz) | | −100 dB from 0.732 fs | – | 18/fs | [pcm1792a] |
| Cirrus CS43198 slow | −3 dB 0.482 fs | | 64 dB from 0.583 fs; 6.45 dB at fs/2 | – | 34.5/fs lin, 5.6/fs min | [cs43198] |
| ESS ES9038Q2M linear slow | −3 dB 0.450 fs (19.8 kHz) | | −82 dB from 0.639 fs | – | 8.75/fs | [es9038q2m] |
| ESS minimum-phase slow | −3 dB 0.435 fs (19.2 kHz) | | −97 dB from 0.634 fs | – | 3.5/fs | [es9038q2m] |
| Ayre "Listen" (MP, min-phase, 16x FPGA) | −6 dB at 22.05 kHz | −1.7 dB (QB-9, Measure) / **−3 dB** (Listen, DX-5, QX-5 meas.) | – | **9-10 dB** (meas.) | – | [ayre-mp-wp, sph-qb9, sph-dx5, sph-qx5] |
| dCS Filters 2-4 (44.1k, linear) | flat ±0.05 dB to 20 kHz | 0 | stopband 57 / 17 / 7.3 dB (Vivaldi APEX); 35 / 12 / 6 dB (Lina) | F4: 10 dB (meas.) | – | [hfn-vivaldi-apex, hfn-lina, sph-vivaldi] |
| Mytek Brooklyn "slow roll-off" (linear) | – | – | – | 10 dB (meas.) | – | [sph-brooklyn] |
| MQA renderer (min-phase, short) | – | – | null at 44.1 kHz | 17 dB (meas.) | – | [sph-brooklyn, sph-ultradac] |
| Wadia DigiMaster (spline) | −3 dB at 20 kHz (meas.) | −3 dB | "sacrifices ... initial stop-band attenuation" | – | – | [sph-wadia850] |

Two families hide under "slow": (a) **short, flat-to-20k filters with a leaky stopband** (dCS F2-F4, Brooklyn slow:
flat to 20 kHz, then little attenuation above fs/2: they leak but do not droop) and (b) **early, gentle roll-offs**
(AKM, ESS, Ayre, Wadia: −1.5 to −5 dB at 20 kHz, −6 dB near fs/2, tens of dB further out). Both are non-apodizing
(−6 dB or less at fs/2).

## 3. Images and intermodulation downstream (computed here)

Model (`imd_images.out`): twin tone 19 kHz + 20 kHz, each −6 dBFS, at 44.1k; reconstructed on a 2.8224 MHz grid;
then a weakly nonlinear stage `y = x + 10^{-3}x² + 10^{-3}x³` (full-scale 2nd and 3rd harmonics near −66 and −72 dB,
a modest power amplifier or tweeter class). Products of the tones themselves (present for any reconstruction):
1 kHz at −72 dBFS (second order), 18 kHz at −81 to −84 dBFS (third order).

| Reconstruction | droop at 19 kHz | images 24.1 / 25.1 kHz | images 63.1 / 64.1 kHz | new in-band spurs (strongest) |
|---|---|---|---|---|
| NOS (ZOH) | −2.84 dB | −10.8 / −11.3 dBFS | −19.3 / −19.3 dBFS | **5.1k −72.2**, 4.1k −78.2, 6.1k −78.3, 13.9k −82.0, 14.9k −82.3 dBFS |
| slow linear 15.7-28.2k (ESS-like) | −0.76 dB | −21.7 / −29.0 | −108 / −106 | 5.1k −85.7, 4.1k −89.5, 14.9k −91.2 dBFS |
| half-band 20-24.1k (chip "sharp") | 0.00 | −107 / −142 | −129 / −133 | below −170 dBFS |
| sharp 20-22.05k | 0.00 | −135 / −137 | −163 / −164 | below −195 dBFS |

With a 2nd-order Butterworth at 50 kHz after the DAC, the NOS images at 24-25 kHz drop by only 0.2 dB and the spurs
by ~2 dB: at 44.1k no analogue filter can separate a 25 kHz image from a 20 kHz tone (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) shows the
same filter is very effective at 705.6k, where the images start at 685 kHz).

**Why the NOS spurs fall exactly there.** A static nonlinearity g acts on a held value as on the sample itself, so
`g(ZOH(x)) = ZOH(g(x[n]))`: the output is the zero-order hold of the *distorted samples*. NOS image intermodulation is
therefore exactly the aliasing at 44.1 kHz of the harmonics and sums that g makes: 39 kHz → 5.1, 40 → 4.1, 38 → 6.1 kHz.
Computed on 44.1k samples alone, times the hold's sinc: −72.2, −78.2, −78.3 dBFS and −82.0, −82.3 at 13.9 and 14.9 kHz,
the table's first row to 0.1 dB (`tail_and_shape.out` §4b). It holds only for memoryless stages ahead of any filtering.

How to read this: (1) the new products (5.1 kHz = 25.1−20 = 24.1−19, 4.1 kHz, 6.1 kHz; 13.9/14.9 kHz from third
order) are *not* harmonically related to the music and fall where the ear is most sensitive; (2) their level scales
with the image level times the stage's nonlinearity, so a cleaner amplifier lowers them proportionally; (3) a test
with two full-scale tones near 20 kHz is a severe case: real music has its top-octave energy 20-40 dB below its
midrange (the reason the leaky-filter designers give, e.g. Atkinson on the Ultra DAC's short filter, "relies on the
fact that musical signals with full-scale content above 15kHz or so are rare" [sph-ultradac]). The image-driven IMD
is real, measurable and signal-dependent; whether it is audible at music levels is topic 05's question, and how
transducers and amplifiers respond to ultrasonic energy is topic 08's/topic 11's.

Leaky filters also alias in the other direction when a *downstream* resampler or ADC is involved (a DSP room-correction
box that resamples the analogue or digital output), but that is outside the playback chain modelled here.

## 4. The time-domain side: what slow/NOS filters really improve

- **Ringing duration.** A transition of width Δ rings for ~1/Δ (`ringing-and-gibbs.md` §1): ESS-like slow, 12 kHz
  wide, rings for ~0.2 ms above −100 dB (computed, `apodizing_examples.out` R6 0.21 ms) against 0.8-1.7 ms for sharp
  44.1k filters; NOS rings for 0 ms.
- **But only for content in the transition band**, which for these filters is 16-28 kHz: the same content whose images
  and aliases they leave in. Below the transition, all filters with flat passbands produce identical output
  (`ringing-and-gibbs.md` §5).
- **They do not remove the recording's ring.** −6 dB at fs/2 passes an ADC's or mastering SRC's 21-22 kHz ring almost
  unchanged (computed: the Audition-like recording keeps its 5.3 ms ring through R6/R7, `apodizing.md` §4).
- **Step overshoot hardly changes** for slow linear-phase filters (8.5 % instead of 8.9 %, computed; Gibbs is set by
  a sharp edge anywhere, and "slow" filters still have one relative to f_c), and minimum-phase slow filters overshoot
  21 % (`ringing-and-gibbs.md` §4). Only non-negative kernels (ZOH, B-splines, Gaussian) remove it, at the price of
  droop.
- **Timing of transients.** The bandwidth limits how *sharp* a transient can be, not how precisely it is placed in time; the 10-90 % rise is ~17-20 µs for every 20 kHz-wide design, slow or sharp, linear phase (computed). A slow
  filter's droop *lengthens* the rise slightly. Claims that a NOS DAC "keeps transients" or a sharp filter "loses"
  them (both directions are heard in forums) are statements about ringing envelopes, not about timing resolution,
  which for a band-limited signal is not limited by the sample period at all (topic 01 for the theory).

## 5. The argument for them, and against, by kind of evidence

**For (designer claims and opinion):**
- Ayre/Hansen: Listen "reduces the time smear by a factor of ~20x", the apodizer's "multiple cycles of post-ringing
  still created an artificial brightness"; 25 filter types incl. NOS were listening-tested and the slow min-phase
  chosen; NOS rejected for its droop and images [ayre-mp-wp] (vendor, no protocol).
- Wadia: brickwall filters driven by transients "generate overshoot, ripple and ringing"; a spline time-domain
  interpolation instead [wadia-us5226000] (vendor patent).
- MQA/Stuart: "temporal blur", leaky short minimum-phase reconstruction; images "need have no negative impact ...
  especially if the images are beyond the frequency range of associated electronics or transducers" [sph-mqa-bsplines]
  (vendor).
- NOS proponents (forum): no ringing, "analogue" sound (not cited further; opinion).

**Against (measurements, derivations, and designer claims on the other side):**
- Images and alias leakage, measured in every review cited in §2 (9-17 dB image rejection near 25 kHz for Ayre
  Listen, dCS F4, Brooklyn slow, MQA).
- Downstream IMD from images (computed §3).
- Droop of 1.5-5 dB at 20 kHz for the early roll-offs.
- No removal of the recording's own band-edge ring (computed, `apodizing.md` §4).
- HQPlayer's manual on polynomial-1 ("non-ringing" in some makers' words): "Poor stop-band rejection and will thus
  leak fairly high amount of ultrasonic distortion ... Not recommended" [hqp-manual-631] (vendor of the opposite
  philosophy). Laako's list of NOS problems (no proper reconstruction, transient level and timing errors, "jitter in
  your waveforms", images "into the MHz range" with intermodulation, HF roll-off) [laako-as-quote] names real effects (images,
  intermodulation, droop); the words "timing" and "jitter" stand there for what, in filter terms, is a fixed linear response.
- dCS: their own slow filters exist because "the DAC doesn't (and can't) know the filters which were used to create
  the signal"; their ADC's 44.1k filter is "around 100 taps", so "little to be gained from using a much longer filter
  on replay" [dcs-wp] (vendor; an argument for short filters *on matching recordings*).

What would settle it: a controlled listening test (topic 05) with the same recordings, levels matched, sharp vs slow,
*and* with the slow filter's images removed by a second sharp filter at a higher rate (so that the time-domain
difference and the image difference are tested separately). No such test was found in the sources read here.

## 6. Polynomial and spline interpolators

- **B-splines** of order n have `H = sinc^{n+1}(f/fs)`; they never ring (non-negative kernels) and their images fall
  as `f^{-(n+1)}`; their droop needs pre-emphasis (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) gives the numbers at 2x-16x). Stuart & Craven
  build their sampling/reconstruction hierarchy on them [stuart-craven2019] (`apodizing.md` §8).
- **Wadia DigiMaster / "French curve"**: a time-domain spline fit through a window of samples (Stereophile's
  description of the earlier algorithm: a curve through 13 samples [search summary of the Digital 1000 review, not
  read in full]); measured −3 dB at 20 kHz and reduced initial stopband [sph-wadia850]; the patent frames the
  method as replacing a frequency-domain brickwall [wadia-us5226000]. Atkinson later contrasted dCS's shortest
  filter with "the time-domain-optimized behavior of ... the famed Wadia Digimaster filter" [sph-vivaldi].
- **HQPlayer polynomial-1/-2, minringFIR, closed-form**: polynomial-1 "no apparent pre- or post-ringing", polynomial-2
  "only one cycle", minringFIR a linear-phase filter that "minimizes amount of ringing" between polynomial and
  poly-sinc-short; all "N" (non-apodizing) [hqp-manual-631].
- After a ×8-×16 FIR stage, a polynomial last stage is harmless and standard (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md), Niemitalo); as the *only*
  interpolator at 44.1k it is a slow filter with all of §3's consequences.

## 7. Consequences for our chain

1. Upsampling to 705.6/768k in software and feeding a NOS R-2R stage is exactly the cure for NOS's problems (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)
   §5): images start at ~685 kHz, droop 0.012 dB. The NOS stage's own zero-order hold is then harmless.
2. At 44.1k there is no slow filter that is also clean: everything a reconstruction filter passes above 22.05 kHz
   is an image of 0-22.05 kHz content. "Short ringing" and "no images" together require the transition to fit
   between a start well below 20 kHz and 22.05 kHz, i.e. droop (an early apodizer, like WM8741's 18.4 kHz start or
   lower, Craven's "15 kHz" remark). A "slow" option, if offered, should therefore be labelled as a trade: either
   leaky (images 8-22 dB below the tone near 25 kHz, as every commercial slow filter) or drooping (−1 to −4 dB at 20
   kHz). For 88.2k+ sources the trade disappears (a 20-40 kHz taper is both short and clean, `apodizing.md` §8).
3. Report, for every filter we ship, the 25 kHz image of a full-scale 19.1 kHz tone and the gain at 20 kHz, as the
   reviews do; it makes leaky designs visible.
