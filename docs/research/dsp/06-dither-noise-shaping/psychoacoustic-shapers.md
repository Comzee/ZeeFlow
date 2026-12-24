# Psychoacoustic noise shapers for 44.1/48 kHz: what is published about each

**Summary.** At 44.1/48 kHz there is no room above 20 kHz, so word-length reduction shapers move noise *within* the
audio band toward frequencies where the ear is insensitive. The theory (Gerzon-Craven 1989; Lipshitz-Vanderkooy-
Wannamaker 1991; Wannamaker 1992; De Koning-Verhelst 2001-03) says the optimum noise spectrum is the inverse of the
weighting curve and the gain is the weighting's spectral flatness; the optimal finite-order FIR is a least-squares
(linear-prediction) solution. Commercial systems (Sony SBM, Apogee UV22, POW-r, iZotope MBIT+) publish descriptions,
not filters. For an upsampler that outputs 8x/16x none of them applies; they matter only for a 16-bit 44.1k output.

Contents
1. Why they exist (the 44.1 kHz problem in one line)
2. The academic line: Gerzon-Craven, LVW, Wannamaker, De Koning-Verhelst
3. The published coefficient sets (SoX's collection) and how they score
4. The commercial systems: what is and is not public
5. Fixed versus adaptive (signal-dependent) shaping
6. Relevance to our chain

---

## 1. Why they exist
At fs = 44.1 kHz the Gerzon-Craven bound allows at most 0.1 dB of *unweighted* 0-20 kHz noise reduction per dB of gain
above 20 kHz (`noise-shaping-theory-and-limits.md` §4). The only lever left is the ear's unequal sensitivity: a 16-bit
TPDF floor (−94 dBFS in band) is near the threshold of hearing at high playback gain in the 2-5 kHz region and far
below it at 15-20 kHz, so pushing noise from 3 kHz to 15+ kHz lowers *audibility* even though the noise power rises.

## 2. The academic line
| Work | Contribution | Read |
|---|---|---|
| Gerzon, Craven 1989, "Optimal noise shaping and dither of digital signals", AES 87th, preprint 2822 [GC89] | The noise-shaping theorem (log-area conservation; minimum phase optimal), the optimal spectrum ∝ 1/weighting, the gain = flatness of the weighting | not obtained ([still to read](../still-to-read.md)); theorem via [M96 Thm 2.2] |
| Lipshitz, Vanderkooy, Wannamaker 1991, "Minimally audible noise shaping", JAES 39(11):836-852 [LVW91; LVW91-scan] | Weighting = inverse of a low-level audibility curve. With Fielder's modified E-weighting (15-phon model) "a reduction of 10.9 dB in perceived noise is possible by the use of a simple second-order noise shaper … within 0.6 dB of the theoretical minimum set by information theory"; with a weighting that follows the ear's steep HF roll-off and a higher-order filter, "a 20-dB apparent reduction … with filters of modest order, but the penalty is a significant increase in the total noise power" | abstract in full (scan), body not obtained |
| Wannamaker 1992, "Psychoacoustically optimal noise shaping", JAES 40(7/8):611-620 [W92] | Optimal FIR shapers fitted to the threshold; the 3-, 5- and 9-coefficient designs; SoX's "f-weighted" 9-tap set is commonly attributed to it | not obtained; attribution unverified |
| Dunn, Sandler 1997, "Psychoacoustically optimal sigma-delta modulation", JAES 45(4):212-223 (and AES 1995 conv. paper, orders 2-5) [DS97] | Places the NTF zeros of an order-1…8 ΔΣ modulator so the noise follows the threshold of hearing; gives the optimal zero locations and the gain in perceived resolution or the saving in oversampling ratio/order; dither for idle tones, zero placement for audibility | abstract only |
| Verhelst, De Koning 2001 (WASPAA), 2002 (AES 22nd Conf.), De Koning, Verhelst 2003 (ICASSP) [DKV] | Optimal coefficients from "a simple least squares problem" given the masking curve; time-varying update for signal-adaptive shaping; relation to F-weighted and SBM | abstracts only |

Worked out here (class e, `noise-shaping-theory-and-limits.md` §5.2; not claimed as new, De Koning and Verhelst's least-squares theory
and Ohno et al. [Ohno16] rest on the same fact): the least-squares problem is the
linear-prediction normal equations of the weighting, so its infinite-order limit is the Kolmogorov-Szegő geometric
mean, i.e. exactly the Gerzon-Craven ceiling, and every LS solution is minimum phase. Computed: with the hearing
threshold as weighting, orders 2/5/9/20 reach −9.4/−16.5/−23.3/−30.8 dB of weighted noise against the −25 to −31 dB
ceiling (depending on how much gain above 20 kHz is allowed). LVW91's own figures (10.9 dB at order 2 within 0.6 dB of
their weighting's ceiling; ~20 dB with a steeper weighting and modest order) sit in the same range: the size of the
gain is set by the weighting's flatness, as the theory says.

## 3. The published coefficient sets
SoX ships the only widely available set, described in its source as a "collection of various filters from the net"
[SoX dither.c]: Lipshitz (5-tap, 44.1k), F-weighted, modified-E-weighted, improved-E-weighted (9-tap, tabulated for
"46000"), Gesemann (IIR, 4th order, 44.1/48k), Shibata (16-20-tap FIR for 8-48 kHz; the 8-32 kHz tables carry the
comment "dmaker … bestmax", a design tool; attributed to Naoki Shibata's SSRC, unverified). Provenance of individual
sets is not documented in SoX; the attributions are community knowledge (class d).

How they score (computed here, `scripts/weighted_shapers_44k.out`, NTF = 1 − Σc_j z^{−j−1}):

| Shaper | power gain | H∞ | threshold-weighted | 468-weighted | unweighted in band |
|---|---|---|---|---|---|
| Lipshitz 5 | 12.2 dB | 19.4 dB | −9.4 dB | −3.4 dB | +9.9 dB |
| F-weighted 9 | 18.4 | 27.0 | −11.4 | −4.5 | +14.8 |
| modified-E 9 | 7.6 | 13.9 | −10.7 | −4.3 | +5.9 |
| improved-E 9 | 23.1 | 31.8 | −12.3 | −3.3 | +19.4 |
| Gesemann IIR 4 | 14.0 | 20.0 | −14.0 | −6.8 | +12.5 |
| Shibata 20 | 24.2 | 32.9 | −15.4 | −2.8 | +22.9 |
| high-Shibata 20 | 29.2 | 38.3 | −17.1 | +0.3 | +27.0 |

Practical side effects (from the numbers and SoX's code):
- total noise power rises 8-29 dB and the peak error with it; SoX pre-attenuates by `(2·mult + 1)` LSB with `mult` the
  per-filter gain (`gain_cB` 210-383 cB, i.e. 21-38 dB) "chosen so clips are few if any, but not guaranteed none" [SoX];
- iZotope warns the same thing for MBIT+: shaped dither noise can reach "spurious peaks … up to −60 dBFS for 16-bit
  quantization" [iZ-Ozone9].

## 4. The commercial systems
| System | What is published | Evidence class |
|---|---|---|
| **Sony Super Bit Mapping (SBM)**, 1992 [SBM92] | 20-to-16-bit requantisation with an *adaptive* error-feedback filter that shapes the noise "into an optimal spectrum as determined by the short-term masking and equi-loudness characteristics of the input signal" (AES 93rd, preprint 3371). Sony patents by the same inventors (Akagiri, Akune) describe noise shapers "taking aural characteristics, such as equal-loudness characteristics or masking characteristics, into account" [EP0596663, abstract read], but no patent was confirmed to be SBM itself | c (vendor paper, abstract) |
| **Apogee UV22** (c. 1993) and UV22HR | No shaping of the in-band floor; an "algorithmically-generated 'clump' of energy around 22 kHz" added as a "bias", said to be "not a new flavor of dither noise" and to give "a constant white noise floor … no matter what the input source" [Apogee-AD1000 App. I]. Called patented by third parties; no patent number found | c (vendor manual) |
| **POW-r** (1997-98; consortium of Lake Technology, Weiss Engineering, Millennia Media, Z-Systems) | Three types: Type 1 "flattest … in the audible range, … accumulating the dither noise just below the Nyquist frequency"; Type 2 "psychoacoustically optimized low order"; Type 3 "psychoacoustically optimized high order" noise shaping [Avid-POWr]. No coefficients or patent found | c |
| **iZotope MBIT+** | Targets 24/20/16/12/8 bits; dither amount Strong/Medium/Low/Off (Low "can leave some non-linear quantization distortion or dither noise modulation"); shaping Off…Max "roughly 14 dB of audible noise suppression"; peak limiter for shaped dither; auto-blanking of dither after 0.7 s of digital silence [iZ-Ozone9] | c |

Readings (class f, own judgement):
- UV22's description (narrow-band noise near 22 kHz, "not dither", constant floor) is consistent with a dither whose
  spectrum is concentrated near fs/2, i.e. a coloured dither; by Wannamaker's Corollary 5.1 a filtered dither keeps the
  moment properties only under conditions on the filter's coefficients (`dither-in-noise-shapers-and-multichannel.md`
  §2). Whether UV22 meets them cannot be checked from the published text.
- POW-r Type 1 is described the same way (noise "accumulating just below the Nyquist frequency"): the same family.
- "Up to 14 dB" (MBIT+ Max) sits between the fixed 9-tap and 20-tap sets above and well under the −25 dB threshold
  ceiling: consistent with a fixed high-order shaper with an H∞ limit. The claim cannot be checked further.
- None of these publishes listening-test data of the kind that would separate them; the AES literature comparing them
  was not obtained ([still to read](../still-to-read.md)).

## 5. Fixed versus adaptive shaping
SBM and De Koning-Verhelst's scheme make the shaper follow the music's masking curve. A time-varying NTF raises two
issues the fixed theory does not: the Gerzon-Craven constraint holds per (quasi-stationary) frame, and the switching of
coefficients modulates the noise spectrum with the music, i.e. it is *deliberate* noise modulation, which dither theory
otherwise eliminates. Whether that is audible is a psychoacoustic question (`../05-psychoacoustics-audibility/`); no
public test was found.

## 6. Relevance to our chain
- At 352.8k-768k: none. The noise can be removed from the band entirely; weighting it changes nothing measurable
  (`high-rate-shaper-design.md`).
- At 44.1/48k output with a 24-bit DAC: none either; the 24-bit TPDF floor (−142 dBFS in band) is below every DAC.
- Only for a 16-bit 44.1/48k output (a TDA1541-class DAC fed at 1x, or a 16-bit transport) would a threshold-weighted
  shaper matter; then the LS method of `noise-shaping-theory-and-limits.md` §5.2 with an explicit H∞ cap is the way to
  design one, and the published sets are the baselines to beat.
