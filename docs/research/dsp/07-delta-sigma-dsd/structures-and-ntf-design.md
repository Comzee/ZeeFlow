# Loop structures and NTF design for software DSD modulators

**Summary.** In a digital-to-digital modulator the structure (error feedback, CIFB, CIFF, CRFB, CRFF) does not
change the bitstream for a given NTF and STF; it matters for numerics, for state-based stabilisers and for cost.
Cascaded (MASH) structures cancel the first stage's error digitally but always end multi-level, so they cannot make
DSD by themselves. NTF design for a 1-bit loop is a choice of zeros (all at DC, Legendre-optimal, psychoacoustic)
and poles (Butterworth/"maximally flat", inverse Chebyshev, CLANS, min-max FIR), under a `max|NTF|` constraint.
Computed here: at audio OSRs inverse Chebyshev and Butterworth-pole designs with the same `max|NTF|` are within
1 dB of each other in SNR, MSA and ultrasonic noise; the real design choice at DSD256+ is the **corner
frequency**, which trades in-band SNR (130 to 300 dB, all inaudible) against ultrasonic noise, stability margin and
the Scarlet Book's 40-100 kHz limit, which aggressive 7th- and 9th-order designs **violate at DSD64**.

## Contents
1. Structures: error feedback, CIFB/CIFF/CRFB/CRFF, what changes and what does not
2. MASH and multi-stage structures, and why they do not give 1-bit output
3. Zero placement
4. Pole placement: Butterworth / maximally flat, inverse Chebyshev, CLANS, min-max (Nagahara-Yamamoto)
5. Psychoacoustic NTFs for DSD64
6. Design families compared (computed here)
7. A design recipe for each DSD rate

---

## 1. Structures

The Delta-Sigma Toolbox realises an NTF in four canonical forms [DST realizeNTF]: CRFB (cascade of resonators,
feedback), CRFF (cascade of resonators, feed-forward), CIFB, CIFF (cascade of integrators, feedback / feed-forward).
Feedback forms inject the fed-back output into every integrator; feed-forward forms feed it only to the first and
sum weighted integrator outputs before the quantiser. Resonators (local feedback `g` around a pair of integrators)
place the optimised zeros; with one delaying and one non-delaying integrator (LDI) the pair's poles are exactly on
the unit circle [Sch-slides "Topological implication"]. `stuffABCD` turns the coefficients into a state-space ABCD
matrix and `scaleABCD` scales states to a chosen maximum, returning the maximum stable input as a by-product
[DST p. 11-12].

Error feedback (LV01's "noise shaper" form, `W = X - H·E` with `NTF = 1 - H`) is the same system as a
sigma-delta loop with that NTF [LV01 Fig. 3].

**What changes with the structure, in software:**
- *Nothing in exact arithmetic* for a DD modulator with the same NTF and STF (theory doc §1).
- *STF*: feedback forms have an all-pole STF sharing the NTF poles (the toolbox restricts the NTF so this STF is
  maximally flat [Sch-slides "NTF synthesis"]); feed-forward forms give STF ≈ 1 (Janssen: the STF of a
  feed-forward trellis SDM is unity as predicted, a feed-back one deviates [J10 §7.7]). For a DD converter STF = 1
  (feed-forward or error feedback) is preferable: no in-band ripple or phase from the modulator.
- *State-based stabilisers* (clip/reset integrators, drop to lower order) act on structure-specific states; a
  reset of all states is structure-independent (stability doc §4).
- *Numerics*: integrator chains have large internal state growth at high OSR (each integrator scales roughly by
  the OSR); a direct-form polynomial realisation of an NTF whose zeros cluster near `z = 1` is badly conditioned.
  Our simulator uses monic second-order sections of the NTF in transposed direct form II (poles well inside the
  circle, zeros on it) and reaches the double-precision floor (about -310 to -320 dB noise in 20 kHz, theory doc §4) (theory doc §4).
  Recommendation (judgement): error feedback with SOS for a software modulator; an LDI/CRFF form only if
  integrator-clipping stabilisation is wanted.
- *Cost*: all forms cost about `2N` multiply-adds per sample for order N; ours runs at 11 ns/sample scalar
  (look-ahead doc §5).

## 2. MASH and multi-stage structures

A MASH (multi-stage noise shaping) cascades low-order loops: stage 2 quantises the quantisation error of stage 1,
and a digital cancellation network combines the outputs so that only stage 2's error remains, shaped by the
product of the NTFs: `V = STF1·U + NTF1·NTF2·E2` when the digital cancellation filters match the stages
[Sch-slides "Solutions to the stability problem" lists MASH as the third route]. Each stage is low order and
therefore much safer (a 1st-order loop never leaves its bounds for inputs within ±1; a 2nd-order 1-bit loop only for smaller inputs).

Why it is not a DSD solution: the combined output is the sum of several one-bit (or multi-bit) outputs passed
through difference filters, so it has more than two levels (a 1-1 MASH already produces values from -3 to +3
(inference from `V = V1 + (1 - z^-1)V2`)). A MASH can serve as the *first stage* of a multi-level-to-1-bit chain,
but its output still needs a 1-bit requantiser, which brings back the 1-bit stability problem. In hardware the
cancellation needs analog/digital matching; in a DD modulator matching is exact, which is why DD MASH modulators
(e.g. MASH 1-1-1 in fractional-N synthesisers) are common outside audio (general knowledge, not sourced here).

Two-stage **multi-level → 1-bit** structures (a multi-bit modulator followed by a 1-bit modulator or a mapping of
each multi-level sample to a group of bits) are the closest published idea to what HQPlayer's descriptions call "pseudo-multi-bit" and
"hybrid multi-level"; see `hqplayer-modulators.md` §5.

## 3. Zero placement

- **All at DC** (MODN-like): simplest; the noise rises from DC with `20N` dB/decade.
- **Legendre-optimal** zeros over the band: +3.5 to +34 dB for orders 2 to 8 [Sch-slides]; positions are roots of
  `P_N` scaled to `fB` (the [engineering page on noise shaping](../../engineering/noise-shaping.md) lists them; `ds_optzeros` in the toolbox).
- **Where to put the band edge at DSD256+**: the "band" can be wider than 20 kHz (HQPlayer's AHM descriptions talk
  of "enough flat noise floor bandwidth for practically all hires content" [HQP6man]). Our ultrasonic table (§6)
  shows how far a -160 dB/Hz clean band reaches for each design.
- **Resonators near the band edge** (Janssen's 12 and 20 kHz): +14 to +16 dB SNR for a 5th-order 100 kHz loop
  (99.3 → 113.9 dB, computed here `val1b_corner_scan.py`) and better stability at a given corner (the 120 kHz
  version is stable with resonators, unstable with all zeros at DC).

## 4. Pole placement

- **Butterworth / maximally flat** (`synthesizeNTF`): poles chosen so the NTF approaches unity smoothly; the free
  parameter is tuned to hit `max|NTF| = H∞` (default 1.5). Our implementation (digital Butterworth high-pass poles,
  corner bisected for `H∞`) reproduces the toolbox example `synthesizeNTF(5,32,1)` to three decimals (theory doc §2).
  The toolbox notes it is "not optimal" when OSR or `H∞` is low [DST synthesizeNTF "Bugs"].
- **Inverse Chebyshev** (`synthesizeChebyshevNTF`, a type-2 high-pass): equiripple in-band attenuation, "fares
  better than synthesizeNTF if OSR or H_inf is low" [DST]. Computed here at DSD64 and DSD256 (`exp6`): with
  `H∞ = 1.5` it gives 120.1 vs 121.1 dB (5th, DSD64), 142.7 vs 142.3 (7th), 185.4 vs 186.9 (5th, DSD256), same MSA
  within 0.02 and the same ultrasonic noise within 0.5 dB. At audio OSRs the two are interchangeable.
- **CLANS** (closed-loop analysis of noise shapers, Kenney and Carley 1993): constrains `‖h‖₁ - 1 = Q`, the maximum
  number of quantiser levels the fed-back noise can use, with a pole-radius limit; meant for multibit loops,
  where it guarantees no overload [DST clans].
- **Min-max (Nagahara and Yamamoto 2012)**: minimise `max|NTF|` over the band(s), FIR NTF, solved as an LMI via
  the generalised KYP lemma; multi-band versions exist; MATLAB code is published (File Exchange 36187,
  `NTF_MINMAX`, `NTF_MINMAX_MB`) [NY12]. Their argument: the max-norm in band bounds the worst-case reconstruction
  error. For audio the in-band power (not the max) is the usual target; a min-max NTF is the natural tool when the
  goal is a guaranteed flat ceiling over a wide band (e.g. "below -160 dB/Hz to 100 kHz" at DSD512). Not computed
  here (it needs an SDP solver; open item).
- **Output-filter-aware NTFs (Callegari and Bizzarri, IEEE TCAS-I 2013)** [CB13, read in part]: minimise the
  noise power left after the actual reconstruction filter (not the in-band NTF power) over FIR NTFs of order
  30-50, with the Lee condition `‖NTF‖∞ ≤ γ` as the stability constraint, as an SDP via the KYP lemma; only the
  zeros are optimised. Their binary-modulator examples (γ = 1.5, a 1st-order and an 8th-order Butterworth output
  filter) gain 2-6 dB over `synthesizeNTF` and over a direct "filter-weighted" design, confirmed in time-domain
  simulation (42.4 vs 40.3 dB, 48.2 vs 42.3 dB). For DSD the "output filter" is the DAC's analogue filter plus the
  ultrasonic limits of the chain, so this is the formal tool for the 40-100 kHz trade in §6 (judgement).
- **Optimisation against simulated MSA**: no closed form exists, so serious designs iterate NTF → simulate → MSA
  (`scaleABCD` does this for the scaling).

## 5. Psychoacoustic NTFs for DSD64

At DSD64 the shaped noise at 20 to 50 kHz is 50 to 60 dB above the in-band floor; designers therefore sometimes
shape within the band. LV01's Lip7ZP puts zeros at DC, 4, 12, 20 kHz to "suppress the noise spectral density in
the 3-4 and 12 kHz regions where the human ear is most sensitive", poles "approximate Butterworth" shelving above
70 kHz; noise rises 140 dB/decade above 20 kHz [LV01 §2]. Computed here: `H∞` 1.40, MSA 0.66, SNR 122.3 dB (flat
20 kHz weighting), 40-100 kHz noise -19.8 dB re 0 dB SACD (just inside the Scarlet Book limit). At DSD256+ the
in-band floor is so low that in-band psychoacoustic shaping has no purpose; PCM in-band weighting is topic 06's
subject.

## 6. Design families compared (computed here, `scripts/exp6_designs_ultrasonic.py`)

Noise powers are in dB relative to the 0 dB SACD sine (power 0.125); the Scarlet Book limit on signal + noise in
40-100 kHz is **-20 dB** on this scale [SB2 D.4]. "Floor to" = the frequency where the shaped noise density first
exceeds -160 dB/Hz on the same scale. SNR in 20 kHz at A = 0.5 (or 0.25 where marked *).

**DSD64**

| design | H∞ | MSA | SNR | 20-50k | 40-100k (limit -20) | 100-200k |
| --- | --- | --- | --- | --- | --- | --- |
| 5th, Butterworth + opt zeros, corner 112k | 1.50 | 0.59 | 121.1 | -61.2 | -27.2 ok | -13.3 |
| 5th, inverse Chebyshev (100 dB) | 1.50 | 0.57 | 120.1 | -61.3 | -27.7 ok | -13.1 |
| 5th, Janssen SDM2-like, 100k + resonators | 1.43 | 0.67 | 113.5 | -57.9 | -25.5 ok | -14.6 |
| 7th, Butterworth + opt zeros, corner 81k | 1.50 | 0.53 | 142.3 | -57.3 | **-18.5 fails** | -12.7 |
| 7th, inverse Chebyshev (122 dB) | 1.50 | 0.52 | 142.7 | -58.5 | **-18.2 fails** | -12.3 |
| 7th, Butterworth, corner 53k | 1.30 | 0.78 | 121.6 | -34.7 | -22.3 ok | -16.9 |
| 7th, LV01 Lip7ZP (psychoacoustic) | 1.40 | 0.66 | 122.3 | -49.7 | -19.8 marginal | -14.9 |
| 9th, Butterworth + opt zeros, corner 63k | 1.50 | 0.52 | 159.8 | -48.5 | **-15.5 fails** | -12.5 |

At DSD64 the in-band SNR is bought with noise in exactly the 40-100 kHz band the format limits: a 7th-order loop
at `H∞ = 1.5` already exceeds the SACD limit; a 5th-order loop or a lower corner complies. (Our band sum is a plain
rectangle; the specified 30 dB/oct Butterworth band-pass passes a little less, so "marginal" cases are uncertain.)

**DSD256** (the rate where most DACs accept DSD natively)

| design | H∞ | MSA | SNR | 40-100k | 100-200k | 200-500k | floor to |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 5th, corner 100k | 1.09 | 0.95 | 131.4 | -47.0 | -37.6 | -26.1 | 21 kHz |
| 5th, corner 200k | 1.20 | 0.86 | 157.2 | -66.8 | -36.3 | -23.6 | 32 kHz |
| 5th, corner 449k (H∞ 1.5) | 1.50 | 0.58 | 186.9 | -93.0 | -59.1 | -20.1 | 53 kHz |
| 7th, corner 100k | 1.13 | 0.91 | 167.3 | -39.9 | -33.9 | -25.4 | 29 kHz |
| 7th, corner 200k | 1.28 | 0.76 | 209.3 | -76.8 | -29.6 | -20.5 | 49 kHz |
| 7th, corner 324k (H∞ 1.5) | 1.50 | 0.53 | 226.6* | -99.8 | -54.6 | -15.7 | 70 kHz |

**DSD512 and DSD1024**, 7th order

| rate, corner | H∞ | MSA | SNR | 40-100k | 100-200k | 200-500k | 500k-1.5M | floor to |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| DSD512, 200k | 1.13 | 0.91 | 210.2 | -86.5 | -39.2 | -31.8 | -20.2 | 56 kHz |
| DSD512, 400k | 1.28 | 0.78 | 252.8 | -122.1 | -76.1 | -25.0 | -17.0 | 100 kHz |
| DSD512, 647k (H∞ 1.5) | 1.50 | 0.52 | 271.8* | -145.2 | -99.6 | -39.7 | -12.6 | 146 kHz |
| DSD1024, 200k | 1.06 | 0.95 | 216.3 | -93.3 | -48.0 | -42.3 | -30.0 | 58 kHz |
| DSD1024, 400k | 1.13 | 0.91 | 253.0 | -131.2 | -86.4 | -35.3 | -28.3 | 116 kHz |
| DSD1024, 1295k (H∞ 1.5) | 1.50 | 0.53 | 305.6* | -190.4 | -144.9 | -85.2 | -18.4 | 305 kHz |

Readings:
1. **Above DSD128 the trade-off inverts.** A low corner (100-200 kHz) gives near-unconditional stability (MSA
   0.9-0.95, `H∞` 1.02-1.2) and still 130-216 dB in-band SNR, but spreads noise at -20 to -45 dB from 100 kHz up.
   A high corner (`H∞` 1.5) pushes the noise above 200-500 kHz, clears a -160 dB/Hz band to 70-300 kHz, but
   halves the stability margin. Where the noise goes matters for the DAC's analog filter and the amplifier
   (`dsd-format-and-processing.md` §5, `dsd-dacs.md`).
2. A ±1 stream's total (signal + noise) power is always 1 (+9 dB re 0 dB SACD), simply because every sample is ±1; design only decides
   where it sits. (The Gerzon-Craven theorem is a different statement: it bounds the average of the noise spectrum's logarithm.) The 500k-1.5M column shows it accumulating near the top of the band at every rate.
3. This is the design space HQPlayer's families sit in: the "512+fs" and "256+fs" variants are "optimized for"
   higher rates [HQP6man], and the AHM descriptions speak of "flat noise floor bandwidth". Which corner and `H∞`
   they use is not published.

## 7. A design recipe per rate (judgement, from §6 and the stability doc)

- **DSD64**: 5th order, `H∞` 1.4-1.5 with resonators near 12/20 kHz (Janssen's SDM2 type), or 7th with a lower
  corner (`H∞` ≈ 1.3); check 40-100 kHz ≤ -20 dB SACD and MSA ≥ 0.6. Expect 113-122 dB.
- **DSD128**: 5th-7th order, corner 150-200 kHz, `H∞` ≈ 1.3-1.45; 150-190 dB.
- **DSD256**: 7th order, corner **140 to 160 kHz** (`H∞` 1.19-1.22, slow-ramp MSA 0.85-0.82 with level-fading dither, 190-197 dB, clean to 42-46 kHz). The earlier
  default, 200 kHz, was judged on an undithered short run; with constant ±0.15 dither it fails at the SACD peak in milliseconds (`stability-prediction.md` §4).
  5th order corner 200 kHz for robustness (MSA 0.86, about 157 dB).
- **DSD512/1024**: 7th order, corner 200-280 kHz at DSD512 (MSA 0.90-0.85, 217-235 dB, clean to 63-84 kHz) and 200-400 kHz at DSD1024 (`own-modulator-path.md` §2);
  the in-band numbers are below the double floor anyway, so choose by ultrasonic profile and MSA.
- Always: error-feedback SOS realisation, input limiter at MSA minus margin, reset stabiliser, in-loop dither
  (stability doc §8), and the 28-bit window rule if the target DAC is SACD-derived.
