# Commercial reconstruction filters and their philosophies: Meridian, Ayre, Wadia, Pacific Microsonics, dCS, MQA, Chord, HQPlayer

**Summary.** Six philosophies, each measurable: (1) *apodize* (Meridian, ESS/Wolfson presets): minimum- or
linear-phase, full attenuation at 22.05 kHz, roll-off from ~19-20 kHz; (2) *short and slow* (Ayre Listen, dCS F2-F4,
MQA renderers, Wadia): a few cycles of ringing at the price of 7-57 dB stopbands and images 8-17 dB below the tone at
25 kHz; (3) *time-domain interpolation* (Wadia splines): −3 dB at 20 kHz, images 8-9 dB down; (4) *choice* (dCS:
six filters because "the DAC doesn't (and can't) know the filters which were used to create the signal"; Gaussian
only for 176.4k+); (5) *approach the ideal sinc* (Chord: 164,000 to 1,015,808 taps, full attenuation exactly at 22.05
kHz, "to simulate ... an infinite-tap filter"); (6) *both, labelled* (HQPlayer: long sincs, Gaussian windows,
apodizing and non-apodizing variants, minimum/intermediate phase); and a seventh, recent one, *flat to the
last 10⁻⁷ dB* (Purifi: linear phase, a widish transition, passband echoes below −160 dB). What each does in frequency and time is below,
with measurements; what each claims about sound is labelled as a claim and left to topic 05.

**Contents**
1. Comparison table
2. Meridian (apodizing, minimum phase)
3. Ayre (Measure/Listen, MP series)
4. Wadia (DigiMaster / Frenchcurve)
5. Pacific Microsonics (PMD100/PMD200, HDCD)
6. dCS (Filters 1-6, Gaussian)
7. MQA renderers
8. Chord (WTA, M Scaler)
9. HQPlayer (the families, as published)
10. Where this leaves the design space

---

## 1. Comparison table (measured unless marked V = vendor)

| Maker / filter | at 20 kHz (44.1k) | at 22.05 kHz | 25 kHz image of 19.1 kHz | impulse | source |
|---|---|---|---|---|---|
| Meridian 808i.2 apodizer | −0.2 dB | null (min-phase, "first null at ... Nyquist") | (full attenuation) | no pre-ring, ~1.5 ms post | sph-808-meas, sph-808-p1 |
| Meridian Ultra DAC Long/Medium | steep above 20 kHz | max attenuation at fs/2 | – | min-phase, post only | sph-ultradac |
| Meridian Ultra DAC Short (MQA-style) | gentle | – | "not much attenuation" (24.1/25.1k) | even less ringing | sph-ultradac |
| Ayre Measure (MP) | −1.7 dB (QB-9) / −0.5 dB (C-5xe) | "dropping like a stone" | ≤ −92 dB | min-phase, more post-ring than linear | sph-qb9, ayre-mp-wp |
| Ayre Listen / Music (MP) | −3 dB (DX-5, QX-5); −1 dB at 13 kHz | −6 dB | −9 to −10 dB | no pre, 1-2 post cycles | sph-qb9, sph-dx5, sph-qx5 |
| Wadia X-32 (DigiMaster) | > −3 dB | – | 24.1k image −8 dB, 25.1k −9.4 dB | "significantly less ringing" | sph-wadia-x32 |
| Wadia 850 (DigiMaster) | −3 dB | – | – | – | sph-wadia850 |
| dCS Vivaldi F1 (44.1k) | ±0.05 dB to 20k | "reaching the noise floor at Nyquist" | below 16-bit floor | linear, symmetric | sph-vivaldi |
| dCS F2 / F3 / F4 | flat to 20k | stopband 57 / 17 / 7.3 dB (APEX) | F4: −10 dB | progressively shorter, linear | hfn-vivaldi-apex, sph-vivaldi |
| dCS F5 (44.1k) | flat | same rejection as F1 | as F1 | minimum phase | sph-vivaldi |
| dCS F5 (192k input) | −1.6 dB (−6.5 dB at 40 kHz) | – | – | Gaussian, no overshoot (V) | hfn-vivaldi-one, dcs-vivaldi-manual |
| Mytek Brooklyn MQA filter | gentle, null at 44.1k | – | −17 dB | min-phase, short | sph-brooklyn |
| Chord DAVE | flat | "full attenuation by ... 22.05kHz" (JA); "only ~−100 dB at Nyquist" (GoldenSound) | eliminated | long, symmetric | sph-dave-meas, goldensound-2022 |
| Chord Hugo M Scaler | "flat to 22kHz" | "full attenuation at exactly ... 22.05kHz" | ≤ −140 dBFS images (digital) | linear; 3 samples at 1x, very long when upsampling | sph-mscaler-meas |

## 2. Meridian

Treated in `apodizing.md` §6: minimum-phase apodizer at 88.2k with its first null at 22.05 kHz and a "small, lower
level notch" for part correction of the recording's pre-echo (V) [colloms2009]; −0.2 dB at 20 kHz, no pre-ring,
~1.5 ms post-ring [sph-808-meas]; modelled as R5 there. Philosophy: Craven's apodizing, applied at playback to every
44.1k recording (his 2004 paper, which Meridian supported, covers only 88.2k and up, wants one apodizer per chain and prefers it at mastering, where his 2003 paper preferred the DAC, `apodizing.md` §1a), with minimum phase because "pre-echo was audible" (V). A user who extracted and analysed the
coefficients of a Meridian processor (2011 blog, forum-class evidence) reports that the earlier linear filter already
fell to −100 dB between 20 and 22 kHz and that the "apodizing" filter is its minimum-phase version, i.e. that the
change was phase, not magnitude; he built a variant that is linear phase below 10 kHz and minimum phase above
[mrapodizer-2011]. That is a frequency-dependent mixed phase, another construction than SoX-style interpolation
(`phase-and-minimum-phase.md` §6). Unverified against Meridian's own data.

## 3. Ayre (Charles Hansen; MP series, 2009-)

- **What (V, white paper):** four filters were compared: linear brickwall ("~20 Cycles of Both Pre- and
  Post-Ringing"), linear slow ("~2 Cycle"), NOS (−3.2 dB at 20 kHz, images over 50 % at 20 kHz), minimum-phase
  apodizer ("−200+ dB at 22,050 Hz, No Pre-Ringing, ~20 Cycles of Post-Ringing"; the Japanese copy says "more than
  −100 dB"), minimum-phase slow ("−6 dB at 22,050 Hz, No Pre-Ringing, ~2 Cycle of Post-Ringing"). Shipped: Measure =
  min-phase apodizer, Listen = min-phase slow. FPGA, 32-bit coefficients, 64-bit accumulators, single FIR stage at 16x
  ("26x" is a typo; Stereophile and the Japanese copy say 16x), "determined by listening tests" [ayre-mp-wp, sph-c5xe].
  Hansen's reason for Listen: the apodizer's "multiple cycles of post-ringing still created an artificial brightness".
- **Measured:** Measure −1.7 dB at 20 kHz, ≤ −92 dB images; Listen −6 dB at 22.05 kHz, 25 kHz image only 9 dB below
  the tone, "will not completely eliminate a recording's pre-ringing" [sph-qb9]; later Music/Listen −1 dB at 13 kHz,
  −3 dB at 20 kHz, image −10 dB [sph-qx5].
- **In our terms:** Measure is an R5-type apodizer, Listen an R7-type minimum-phase slow filter (`apodizing.md` §4):
  ring ~0.4 ms, but leaky and drooping, and a recording's own ring passes through it.
- Ayre's ADC (QA-9) uses the same philosophy on the recording side: moving-average decimation then "minimum-phase,
  slow-rolloff" FIRs with "a cycle or two of ringing" (V) [sph-qa9].

## 4. Wadia (DigiMaster, "Frenchcurve", 1988-2010s)

- **What (V):** a time-domain spline interpolation instead of a frequency-domain brickwall, because brickwalls driven
  by transients generate "overshoot, ripple and ringing" [wadia-us5226000]; the earlier Frenchcurve algorithm fitted a
  curve through 13 samples (Stereophile Digital 1000 review, via a search summary, not read in full).
- **Measured:** X-32 "down more than 3dB at 20kHz", "significantly less ringing before and after the pulse", and with
  19+20 kHz tones the 24.1 kHz image only 8 dB and the 25.1 kHz image 9.4 dB below the 19 kHz tone; the reviewer
  suspected those ultrasonic images for a "rather bright sonic signature despite its measured top-octave rolloff"
  [sph-wadia-x32]. Wadia 850: −3 dB at 20 kHz, "sacrifices both initial stop-band attenuation and upper passband
  response" [sph-wadia850]. Atkinson's footnote is the counterpoint: the linear-phase sinc response "is according to the
  textbooks actually the exact sine x/x impulse response required to accurately reconstruct" [sph-wadia-x32].
- **In our terms:** a short, non-negative-ish polynomial kernel, i.e. a slow filter with NOS-class images
  (`slow-short-and-nos.md` §3: such images produce in-band IMD in a nonlinear amplifier, which is a mechanism for
  exactly the "brightness" the reviewer heard; a hypothesis, not a test).

## 5. Pacific Microsonics (PMD100 / PMD200, HDCD)

- The PMD100 HDCD decoder doubled as an 8x interpolation filter used in many 1990s players and DACs (e.g. 8x in
  Harman Kardon and Parasound products per search results, not read). Its documented time-domain-relevant feature is
  headroom: it "attenuates all signals by 1dB" so that "the filter ring[s] naturally rather than clipping the
  overshoots"; Pacific Microsonics' Michael Ritter: "an HF transient, like a cymbal clash, even as low as −9dBFS but
  typically at −6dB, can overload conventional digital filters. These will then ring, with the ringing clipped"
  [sph-hdcd]. This is the inter-sample-over problem (Gibbs overshoot, `ringing-and-gibbs.md` §4; topic 11 for headroom).
- **PMD100, from its datasheet** [pmd100-ds, read in full]: passband ripple "within ±.0001 dB" from 0 to 20 kHz, stopband over 120 dB, group
  delay 83 input samples (1.9 ms, whole chip); the plot turns down at about 20.5 kHz and reaches −120 dB at about 23 kHz, so its
  transition straddles 22.05 kHz and it is not an apodizer. By the rule of `passband-ripple-echoes.md` §1 its echoes are at most −105 dB, and
  like the PMD200's its ripple grows only beside the edge.
- **PMD200 (2000), from its datasheet's plots** [pmd200, Figures 2-8 to 2-10, read from the graphs]: at 44.1k flat to
  about 0.47 fs (20.7 kHz) and below −123 dB from just above 0.5 fs; the passband ripple is invisible below 0.38 fs and
  grows only next to the edge, to about 0.0004 dB, so its distant echoes must be very low (the opposite of an
  equiripple chip filter, `passband-ripple-echoes.md` §5). The 96 kHz filter is wider, with a −132 dB stopband. The gain at exactly fs/2
  is not printed, so half-band or not is still open.
- **Alias correction filter (patent, 1999)**: a filter near Nyquist ahead of the half-band interpolator, selected by
  the hidden code: the first apodizer-like design found (`apodizing.md` §1) [pflaumer-ep1163721].

## 6. dCS (Filters 1-6)

- **Philosophy (V):** "the DAC doesn't (and can't) know the filters which were used to create the signal", so offer
  several; ADCs mostly use symmetric filters so "all digital recordings will include ringing ... even before they
  reach the DAC"; dCS's own 904 ADC at 44.1k reaches only 20 dB at Nyquist with a ~100-tap filter, so "there is little
  to be gained from using a much longer filter on replay"; long filters spend DSP reproducing "the transition band of
  the ADC" in an "area of uncertainty" [dcs-wp]. Half-band filters "only [reach] 6dB attenuation at the Nyquist
  frequency" and do not remove ADC aliases [dcs-wp].
- **What:** at 44.1k F1 is a steep linear-phase filter; F2-F4 trade stopband for shorter, still linear-phase impulses
  (108 / 57 / 17 / 7.3 dB, Vivaldi APEX; 125 / 35 / 12 / 6 dB on the Lina); F5 is minimum phase with F1's rejection; F6
  a very long linear (and in the Lina "fast apodising") filter [hfn-vivaldi-apex, hfn-lina, hfn-bartok-apex,
  sph-vivaldi]. At 176.4-384k F5 is Gaussian ("no overshoot on transients, with a relaxed roll-off") and F6
  asymmetrical; dCS recommends F5 (asymmetric) for 44.1k and F6 for 176.4-384k [dcs-vivaldi-manual].
- **Computed check:** F5 at 192k measures −0.4/−1.6/−6.5 dB at 10/20/40 kHz; a Gaussian predicts −0.40/−1.6/−6.40
  (`gaussian-and-time-frequency-optimal.md` §2). The dCS white paper's half-band examples at 44.1k: 32 taps leave
  20 kHz 2.8 dB down and images ~50 dB down; 256 taps give a ~4 kHz transition [dcs-wp].
- **Where the argument began.** Story (dCS, 1997) recast ringing as "energy dispersion": filters 0.1 dB down at 20 kHz
  and 120 dB down at fs/2 spread a transient's energy over 1 ms or more at 44.1/48k, about 100 µs at 96k and 50 µs at
  192k, and the ring of a sharp filter holds "12% (−9 dB) of the energy in the main lobe" [story1997, read in full]. That figure is right and general: our
  long filters hold −13.1 dB on each side, −10.1 dB in both (`ringing-and-gibbs.md` §7), because it belongs to the sinc, not to the length. That the
  spread is what listeners hear at higher rates is put forward there as a suggestion; the paper reports no test.
- **dCS's own test (1998).** Harris, Kelly, McLeod & Story ("Effects in High Sample Rate Audio Material") played eight ADC/DAC filter pairs at 192k, six near-minimum-phase and
  two linear-phase [harris1998, read in full]. The comments (bass weight, image width) followed the *corner and
  roll-off* of the pair: the linear- and minimum-phase versions of pair 1 were described alike ("lacking weight", "widened"), and
  so were those of pair 4 ("good"). The authors conclude that impulse response matters for image and bass; the table
  gives little support to phase as the cause (our reading). No blinding, listener count or statistics are reported.
- **The dCS 904 ADC's manual (June 2000)** offers four filters per rate as a trade of roll-off against "energy smear", with
  stopbands "typically below −110 dB and as low as −130 dB", and "zero ripple" filters whose ripple is "in the µdB to pdB region"
  [dcs904-manual, filter section]. This agrees with the white paper's 20 dB at Nyquist: one figure is the depth of the
  stopband, the other the gain at fs/2, where the stopband has not begun.
- **In our terms:** dCS is the clearest commercial statement of the "the recording's filter sets the limit" view
  (`ringing-and-gibbs.md` §5-6) and the only one to reserve a true Gaussian for high rates, where it is clean.

## 7. MQA renderers (time-domain side only; the codec is topic 12's)

Measured: short minimum-phase filters, leaky (25 kHz image of 19.1 kHz only 17 dB down on the Brooklyn), "null at
44.1kHz", overload with high-level HF near 0 dBFS [sph-brooklyn]; nine renderer filters, all short minimum phase, with
imaging into 50-96 kHz at 2x/4x [archimago-2017]; impulse of an MQA-decoded click short with no pre-ring, but a plain
linear slow filter "had very similar width and only a small amount of pre-ringing", and the same renderer filter is
applied to non-MQA PCM [sph-mqa-tested1]. Vendor framing: "temporal blur", B-spline roots, "first moment ... always at
exactly the right place" [sph-mqa-bsplines, sph-stuart-zen]. In our terms: an R7-class short minimum-phase filter at
44.1/48k (`apodizing.md` §8), fine at 4x rates, leaky at 1x.

## 8. Chord (Rob Watts: WTA filter; DAVE, M Scaler)

- **Philosophy (V):** the opposite of apodizing: get as close as possible to the infinite sinc. "If you have a
  conventional filter with 100 taps, you will recover some of the transient information ... Every time you increase
  the number of taps, you improve the perception of pitch ..."; the WTA filter was tuned by "extensive listening tests
  ... to simulate as closely as possible the results of an infinite-tap filter" [sph-dave-p1]. Tap counts: DAC64 1024,
  Hugo TT 26,368, DAVE 164,000 (166 DSP cores), M Scaler 1,015,808 taps at 16FS on 528 of an XC7A200T's 740 DSP cores
  at 56 bits [sph-dave-p1, sph-mscaler-p1, chord-mscaler]. DAVE: 16FS WTA, then a 256FS stage, linear interpolation to
  2048FS, two low-pass filters [sph-dave-p1]. The WTA is a *windowed sinc* whose window is "a closely guarded secret"
  [chord-howard-2018]. Watts's own account (Head-Fi, 2020): the window is an equation with five variables (tap length
  plus four tuned by listening, one "to 10 parts per million"), built to keep as many coefficients as possible close
  to sinc while avoiding an abrupt end; on a 1M-tap M Scaler test rig he measured the corner-to-−100 dB transition at
  about 6 kHz for a rectangular window, 12 Hz for WTA and 3 Hz for Kaiser, and preferred WTA by listening because
  Kaiser's coefficients are "almost all ... not sinc" [headfi-watts-p134] (designer claim; no protocol published).
- **Computed model (`scripts/wta_like_model.out`; a "mostly-sinc" Tukey window, not the WTA itself):** on 1,015,809
  taps at 705.6k, a rectangular window gives a 7.0 kHz transition (Watts: ~6 kHz, so the rig numbers are plausible);
  Tukey windows that keep 50-95 % of the sinc untouched give 28-118 Hz transitions and ring above −100 dB for
  496-689 ms before the peak; Kaiser windows give 6-9 Hz transitions and ring for 187-239 ms. **Keeping the
  coefficients "close to sinc" means, exactly, keeping the sinc's slow 1/t ring for most of the kernel's length**:
  WTA's stated aim and a long low-level ring are the same thing.
- **Measured:** DAVE: a long symmetric impulse that "hasn't finished decaying before the next impulse arrives"
  (pulses ~5 ms apart), full attenuation by 22.05 kHz [sph-dave-meas]; a blog measures about −100 dB at exactly
  22.05 kHz [goldensound-2022]. M Scaler: flat to 22 kHz, "full attenuation at exactly half the original sampling
  frequency, 22.05kHz", images at or below −140 dBFS in the digital domain; latency up to 600 ms; at 1x pass-through a
  short linear filter with three samples of ringing [sph-mscaler-meas, sph-mscaler-p1].
- **In our terms:** a sinc-Mx-class kernel (`ringing-and-gibbs.md` §7) whose ~10-50 Hz transition sits just below
  22.05 kHz instead of at 21.02 kHz. Its ring is at ~22.0 kHz, lasts hundreds of ms at low level, and is excited only
  by recording content within its transition; by attenuation at 22.05 kHz it is "apodizing" in the menu sense. The reconstruction is the closest to the sampling theorem's
  ideal for content up to 22 kHz; whether that is audible against a shorter filter is topic 05's question.

## 8b. Others: Meitner IDAT, Pioneer Legato Link, HDCD, Purifi

- **Meitner IDAT (1993)**: two reconstruction filters switched dynamically by the signal, a brickwall for steady
  passages and a short, less accurate one when the signal turned transient [sph-ringing-false] (secondary account;
  relevant to `decision-framework.md` §4). Meitner's patent
  US 5,388,221 (filed 1992) describes it: a detector compares successive sample differences, looks ahead, and
  switches from the "frequency optimized" to a "transition optimized" filter until the window time has passed
  [meitner-us5388221, read in part].
- **Pioneer Legato Link (1992, PD-65)**: a gentle, short reconstruction filter in a CD player, a decade before
  "apodizing" (cited from [purifi-preecho-2026]; the Audio review itself was not read).
- **HDCD / Pacific Microsonics (1995)**: the encoder chose the anti-alias filter by content and the PMD-100 decoder
  (8x, 27-bit coefficients [purifi-preecho-2026], 120 dB stopband [pmd100-ds]) applied the matching reconstruction filter; the patent of the matching idea is [pflaumer-ep1163721]. This is the one commercial system that *matched* the playback
  filter to the recording's filter, which is the idea of `decision-framework.md` §4 item 1, signalled in-band.
- **Purifi EigenDAC (2026)**: one filter, no menu: linear phase, a "widish" transition, −0.1 dB at 20 kHz, passband
  ripple ±1.5·10⁻⁷ dB (echoes below −160 dB), accepting some aliasing and imaging at 44.1/48k; the designer's own ABX
  of 88.2→44.1→88.2k round trips found an "ultrasharp" filter obvious (20/20) and a half-band at 0.45 fs barely
  distinguishable, and minimum phase "highly audible" [purifi-eigendac-wp, purifi-preecho-2026] (designer's informal
  DBT, class (c)). Its measurement of passband echoes is `passband-ripple-echoes.md`.

## 9. HQPlayer (as published; the catalogue is topic 09's)

Families (V, [hqp-manual-631 §4.6]): IIR/IIR2 (analogue-like, post-ringing only), FIR/asymFIR/minphaseFIR, poly-sinc
(lp/mp/ip; short, medium, long, xl, xla, ext, ext2, xtr, hb, mqa/mp3), poly-sinc-gauss (short ... xla, hires,
halfband), closed-form (up to 16M taps), polynomial-1/-2, minringFIR, sinc-S/M/Mx/MG/MGa/L family. The two filters our
chain uses, sinc-Mx (apodizing, −3 dB at 21.02 kHz) and sinc-Ll (non-apodizing, Nyquist-centred), are described from outside measurements in
`ringing-and-gibbs.md` §7. Laako on the
gauss family: "shape of the roll-off curve is different", "about 50 bits worth of reconstruction accuracy", a
prototype since 2015 [roon-gauss-2021]; what that wording points to is in
`gaussian-and-time-frequency-optimal.md` §5. The manual's Apod column and counter are discussed in `apodizing.md` §7. The one consistent
principle in the descriptions is that each family exists in "apodizing" and "non-apodizing" forms and in several
lengths and phases: the user is given the trade, not a doctrine.

## 10. Where this leaves the design space

Plot the philosophies on two axes: *where the stopband begins relative to fs/2* (apodizing ↔ half-band ↔ leaky) and
*transition width* (≈ ring length). Every commercial design at 44.1k sits on a line forced by `apodizing.md` §2: short
rings require wide transitions, which at 44.1k require either droop (Ayre Measure −1.7 dB, Wadia −3 dB) or leakage
(Ayre Listen, dCS F3/F4, MQA: images −7 to −17 dB); full attenuation at fs/2 with no droop requires a narrow transition
and a long ring (Chord, sinc-Mx, Meridian's 2-ms post-ring). No *fixed linear* filter can escape the line. For a 120 dB Kaiser edge the ring above −100 dB, both
sides together, times the transition width is 6-8 whatever the phase and the width (`phase-and-minimum-phase.md` §6): 1 kHz means 6-8 ms.
A different window or a shallower stopband moves the constant, not the law. Designs that switch filters with the signal (HDCD, Meitner's IDAT; US 5,388,221 [meitner-us5388221])
or use what is known of the recording are the only ones not bound by it. The one dimension the market has barely explored is *matching the transition to the
recording* (`decision-framework.md`).
