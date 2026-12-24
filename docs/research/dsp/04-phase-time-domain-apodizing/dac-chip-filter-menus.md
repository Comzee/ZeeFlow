# DAC chip filter menus: what "sharp, slow, short delay, super slow, brickwall, apodizing, hybrid" actually are

**Summary.** Read from the datasheets (all numbers are the vendors' "by design" figures), the menus reduce to four
kinds: (1) half-band "sharp" filters, −6 dB at fs/2 with the stopband starting at 0.546-0.55 fs, i.e. non-apodizing
and leaving 22.05-24.1 kHz images only partly attenuated (AKM, TI, Cirrus, ESS "linear fast", WM8741 R1); (2) the same
magnitudes made minimum-phase ("short delay", "low latency", "minimum phase"), group delay 3.5-11/fs instead of
29-55/fs; (3) slow roll-offs, −3 dB at 0.43-0.46 fs and 64-100 dB stopbands from 0.58-0.89 fs, linear or minimum
phase; (4) filters that reach the stopband at or before fs/2: ESS "apodizing" and "brick wall", WM8741 "apodising"
(linear and minimum phase), ESS "hybrid" (mixed phase). AKM's "super slow" is described by AKM itself as a "Digital
Filter bypass mode", and Cirrus's NOS mode is an exact zero-order hold. Only ESS and Wolfson use the word apodizing,
and in both it means "full attenuation at fs/2". When the chip is fed at 705.6/768k most of the menu does not apply.

**Contents**
1. How to read a datasheet filter table
2. The menus, chip by chip (tables with Hz and µs at 44.1k)
3. What each label means, mapped to this topic's categories
4. What remains of the menu when we feed 705.6k / 768k

Sources: the datasheets listed in `sources.md`, "DAC chip datasheets". Values copied as printed;
conversions to Hz and µs at fs = 44.1 kHz are mine. A measurement-based cross-check of a few chips' slow filters is in
`slow-short-and-nos.md` §2.

---

## 1. How to read a datasheet filter table

- **Passband** is given at a ripple tolerance (±0.0001-0.075 dB) or at −3 dB; **stopband** is the frequency from which
  the attenuation holds; "attenuation at fs/2" (Cirrus, Wolfson) tells half-band from apodizing at once: −6 dB =
  half-band, > 100 dB = apodizing.
- **Group delay (GD)** in 1/fs is the latency of the filter. For a linear-phase FIR it is half its length at the input
  rate; for a minimum-phase design it is the low-frequency delay. AKM never writes "minimum phase": its "short delay"
  filters are identified by GD (5-9/fs against 29/fs).
- **A short delay does not by itself mean minimum phase.** A linear-phase filter with a very wide transition is short
  too. The test used here: compute the shortest equiripple linear-phase filter that meets the printed specification; a
  printed delay clearly below half its length proves the filter is not linear phase; a longer one proves nothing
  (`scripts/chip_phase_bound.py`; results in §3a). Cirrus labels its rows "Group delay (linear phase)" and "(minimum
  phase)" [cs43198 Table 3-7].
- The tables describe the first (×2 or ×4) interpolation stage plus the following stages; "Note 27/28" in AKM: the
  passband ripple is "the first stage of the Interpolator ... 4 times oversampling filter" [ak4497, ak4493].

## 2. The menus

### AKM (AK4490 2014, AK4495S, AK4493 2017, AK4497 2020; AK4191 2022; AK4396 2004)

Selection by SD / SLOW / SSLOW bits or pins [ak4497 Table 28; ak4493 Table 25].

| AK4497/AK4493 filter | passband | −6 dB | stopband | atten. | GD | GD at 44.1k |
|---|---|---|---|---|---|---|
| Sharp | 0.4535 fs (20.0 kHz) ±0.005 dB | 22.05 kHz | 0.546 fs (24.1 kHz) | 100 dB | 29.2/fs | 662 µs |
| Short delay sharp (default) | same | same | same | 100 dB | 6.0/fs | 136 µs |
| Slow | 0.181 fs (8.0 kHz) | 21.0 kHz | 0.889 fs (39.2 kHz) | 92 dB | 6.5/fs | 147 µs |
| Short delay slow | same | same | same | 92 dB | 5.0/fs | 113 µs |
| Low-dispersion short delay | 0.418 fs (18.4 kHz) ±0.05 dB | 22.5 kHz (AK4497) / 22.05 kHz (AK4493) | 0.582 fs (25.7 kHz) | 80 dB | 10.0/fs, ΔGD ±0.035/fs | 227 µs |
| Super slow | no table; register: "Super Slow Roll Off (Digital Filter bypass mode) Enable" | | | | | |

- AK4490/AK4495S: sharp GD 29.4/fs; SD sharp 6.25/fs; slow −6 dB 18.2 kHz, SB 39.1 kHz, 94 dB, GD 6.63/fs; SD slow
  5.3/fs; super slow a separate bit with no table [ak4490, ak4495s].
- AK4396 (2004): only sharp and slow, **both GD 28/fs** (both linear phase), 75/72 dB; slow −3 dB at 18.2 kHz
  [ak4396]. The delay fell from 28 to 6.6/fs by 2014, but **AKM's "slow" is still linear phase**: its specification needs only
  about 3/fs, and a measurement of an AK4490 and AK4493 found sharp and slow symmetric and both short-delay filters
  asymmetric, with the low-dispersion filter close to linear [nihtila2019]. (Corrected: the text called it minimum-phase-like.)
- AK4191 (2022, the front end for AK4499EX): 256×/128×, 64-bit, "Ripple: ±0.001 dB, Attenuation: 150 dB (Sharp)",
  SD sharp GD 9.0/fs, SD slow 5.4/fs, sharp, slow, super slow, low dispersion, and a **programmable filter**; full
  datasheet behind a login [ak4191-brief].
- Note the AKM default is the *short-delay* (minimum-phase-like) sharp filter.

### TI / Burr-Brown (PCM1792A/94A, PCM1795/96/98, DF1704; PCM5122/5142/5242)

| Filter | passband | −3 dB | stopband | atten. | delay | at 44.1k |
|---|---|---|---|---|---|---|
| PCM1792A/94A sharp | 0.454 fs ±0.00001 dB | 0.49 fs | 0.546 fs | −130 dB | 55/fs | 1247 µs |
| PCM1792A/94A slow | 0.254 fs ±0.04 dB | 0.46 fs | 0.732 fs | −100 dB | 18/fs | 408 µs |
| PCM1795/96/98 sharp | 0.454 fs ±0.0002 dB | 0.49 fs | 0.546 fs | −98 dB | 38/fs | 862 µs |
| PCM1795/96/98 slow | 0.21 fs | 0.448 fs | 0.79 fs (0.732 in the SA row) | −80 dB | 38/fs | 862 µs |
| DF1704 sharp / slow | 0.454 fs / 0.254 fs | 0.493 / 0.460 fs | 0.546 / 0.732 fs | −115 / −100 dB | 45.125/fs | 1023 µs |
| PCM5x42 Normal x8 | 0.45 fs ±0.01 dB | | 0.55 fs | −60 dB | 20/fs | 454 µs |
| PCM5x42 Low latency | 0.45 fs ±0.001 dB | | 0.55 fs | −52 dB | 3.5/fs | 79 µs |
| PCM5x42 High attenuation | 0.45 fs ±0.0005 dB | | 0.55 fs | −100 dB | 33.7/fs | 764 µs |
| PCM5x42 Asymmetric FIR | 0.40 fs ±0.05 dB | | 0.72 fs | −50 dB | 1.2/fs | 27 µs |

The PCM179x/DF1704 slow filters have the same or a third of the sharp delay: linear phase (symmetric impulse plots).
The PCM51xx/52xx "Normal" filter is only −60 dB from 0.55 fs: a modest stopband by audio standards; at 384 kHz input
the interpolation filter is bypassed ("Octal Rate 384 → 1 (Bypass)") [pcm5242 Table 8]. The PCM5242 can load user
coefficients ("RAM program") [pcm5242 Table 7]. All TI chips offer an external-filter input (DF bypass / "Internal DF
Bypass Mode"), the route used by the PMD100/200 and DF1704 era [pcm1792a].

### Cirrus Logic (CS43198/CS43131/CS43130, CS4398) and Wolfson WM8741

Cirrus CS43198 (single speed) [cs43198 Table 3-7; same in CS43131/CS43130]:

| Filter | passband −0.01 dB | −3 dB | at fs/2 | stopband | atten. | GD linear / minimum | at 44.1k |
|---|---|---|---|---|---|---|---|
| Fast | 0.4535 fs | 0.482 fs | 8.44 dB | 0.547 fs | 110 dB | 39.5/fs / 6.3/fs | 896 / 143 µs |
| Slow | 0.417 fs | 0.482 fs | 6.45 dB | 0.583 fs | 64 dB | 34.5/fs / 5.6/fs | 782 / 127 µs |
| NOS | 0.026 fs | 0.443 fs | – | – | – | 2.7/fs | 61 µs; droop 3.2 dB at 20 kHz |

Register 0x90000: FILTER_SLOW_FASTB, PHCOMP_LOWLATB (**default 0 = low latency, i.e. minimum phase**), NOS.
CS43130 lists 110 dB for the minimum-phase and 105 dB for the linear-phase fast filter: the two are separate designs,
not one converted into the other [cs43130]. At 352.8/384k ("octuple speed") there are no options [cs43198 §4.7].
CS4398 (2005): fast GD 9.4/fs and slow 6.65/fs with 102/64 dB stopbands; a 102 dB, 0.454-0.547 fs filter with a
9.4/fs delay cannot be linear phase, so both are minimum-phase or mixed (computed in §3a: a linear-phase one needs 25 and 10.5/fs; Cirrus does not say)
[cs4398].

WM8741 at 32-48k [wm8741 Tables 39, 64]:

| Response | type (Wolfson's words) | passband | stopband | atten. | at fs/2 | GD |
|---|---|---|---|---|---|---|
| 1 | "Linear phase half-band filter for backward compatibility" | 0.454 fs | 0.546 fs | −111.8 dB | −6.02 dB | 43/fs |
| 2 | "Minimum phase 'soft-knee' filter" | 0.408 fs | 0.522 fs | −111.1 dB | −28.07 dB | 8/fs |
| 3 | "Minimum phase half-band filter" | 0.454 fs | 0.546 fs | −110.3 dB | −6.43 dB | 7/fs |
| 4 | "Linear phase apodising filter" | 0.417 fs | 0.500 fs | −110.4 dB | −116.19 dB | 47/fs |
| 5 | "Minimum phase apodising filter" | 0.417 fs | 0.500 fs | −111.8 dB | −112.45 dB | 8/fs |

At 96k and 192k the set changes (soft-knee, brickwall, apodising), e.g. Response 4 at 192k: passband 0.104 fs,
stopband 0.400 fs, GD 6/fs [wm8741 Tables 65-66]. An external 8fs input bypasses the filters (Table 67).

### ESS Sabre (ES9038Q2M v0.9; ES9038PRO v3.5)

Register 7 `filter_shape`: 000 linear fast, 001 linear slow, 010 minimum fast, 011 minimum slow, **100 apodizing fast
(default)**, 101 reserved, 110 "corrected minimum phase fast", 111 brick wall [es9038q2m reg 7]. Characteristics
[es9038q2m p. 53, re-extracted in reading order; the ES9038PRO datasheet prints the same table, labelled "Pass band
Ripple and Bandwidth", and adds −67.5 dB at 0.531 fs for minimum phase fast, es9038pro-ds]. On the ES9038PRO the
register names are explicit and the **default is minimum phase fast** (010), with 110 = "hybrid, fast roll-off,
minimum phase" and 100 = "apodizing, fast roll-off, linear phase" [es9038pro-ds reg 7]; on the Q2M the default is
apodizing fast and 110 is "corrected minimum phase fast". The hybrid's group delay (18.5/fs, about half the linear
presets' 35/fs) shows it is a mixed-phase design despite the "minimum phase" in its name:

| Filter | passband | −3 dB | stopband | GD | at 44.1k |
|---|---|---|---|---|---|
| Linear phase fast | 0.453 fs @0.002 dB | 0.484 fs | < −120 dB from 0.55 fs | 35/fs | 794 µs |
| Linear phase slow | 0.357 fs @0.01 dB | 0.450 fs | < −82 dB from 0.639 fs | 8.75/fs | 198 µs |
| Minimum phase fast | 0.453 fs @0.005 dB | 0.491 fs | < −100 dB from 0.547 fs | 5.4/fs | 122 µs |
| Minimum phase slow | 0.363 fs @0.015 dB | 0.435 fs | < −97 dB from 0.634 fs | 3.5/fs | 79 µs |
| Apodizing fast | 0.409 fs @0.075 dB | 0.461 fs | < −80 dB at 0.5 fs, < −100 dB from 0.66 fs | 35/fs | 794 µs |
| Hybrid fast | 0.404 fs @0.01 dB | 0.430 fs | < −94.5 dB at 0.504 fs, < −106 dB from 0.513 fs | 18.5/fs | 420 µs |
| Brick wall | 0.435 fs @0.015 dB | 0.451 fs | < −100 dB from 0.5 fs | 35/fs | 794 µs |

The 8x interpolation is two stages; custom coefficients can be loaded (stage 1 up to 128, stage 2 with 27 or 28
coefficients, sine or cosine symmetric; 24-bit coefficients), and the oversampling filter can be bypassed for 8x input [es9038q2m regs
40-44, §"Custom Oversampling FIR Filter"]. The ES9038PRO brief lists "eight preset" filters and a user-programmable one
[es9038pro-pb]. (A blog claims the 9038PRO filter has "only 128 taps" [goldensound-2022]; that matches the stage-1
coefficient count but was not verified for the presets.) No "corrected minimum phase" table is printed.

## 3. The labels, mapped

| Label on a menu | What it is | Apodizing? | Phase |
|---|---|---|---|
| sharp / fast / normal / "linear phase fast" | half-band-like: flat to 0.45 fs, −3 to −8 dB at fs/2, stopband from 0.546-0.55 fs | no | linear |
| short delay sharp / low latency / minimum phase fast | same magnitude class | no | minimum-phase-like (GD 3.5-11/fs) |
| slow / soft-knee | −3 dB at 0.43-0.46 fs (or −6 dB at 0.41-0.48 fs), stopband from 0.58-0.89 fs, 52-100 dB | no (−6 to −28 dB at fs/2) | either |
| super slow (AKM) | "Digital Filter bypass mode" | no | – |
| NOS (Cirrus) | zero-order hold, droop 3.2 dB at 20 kHz | no | linear (T/2 delay) |
| low dispersion short delay (AKM) | short delay with specified passband GD flatness (±0.035/fs) | no | mixed: linear in band |
| asymmetric FIR (TI) | very short, 0.40-0.72 fs, −50 dB | no | mixed/minimum |
| hybrid (ESS) | stopband at 0.504-0.513 fs, GD 18.5/fs | nearly | mixed |
| apodizing / apodising (ESS, WM8741) | passband ends 0.409-0.417 fs, stopband at 0.500 fs (−80 to −116 dB) | **yes** | linear or minimum |
| brick wall (ESS) | passband 0.435 fs, −100 dB from 0.5 fs | **yes** | linear |

So the industry uses "apodizing" for "reaches full attenuation at fs/2 by starting the roll-off near 18 kHz", which
is at most half of Craven's idea. His paper wants zero where the *other* filters' transitions begin (about 20 kHz at this rate, not fs/2) and a
gentle fall before it, and offers no filter for 44.1k; both together are impossible there without losing the top octave (`apodizing.md` §1a, §4). The rest of the menu varies two things: transition width (sharp vs slow) and phase (linear vs
minimum vs mixed). Measured differences between such presets are in the reviews cited in `slow-short-and-nos.md`.

## 3a. Which menu filters cannot be linear phase (computed, `chip_phase_bound.out`)

Delay in 1/fs. The printed delay also contains the later stages, so the test is conservative.

| Filter | shortest linear-phase delay | printed | result |
|---|---|---|---|
| AK4497 short delay sharp | 25.8 | 6.0 | not linear |
| AK4497 slow / short delay slow | 3.1 | 6.5 / 5.0 | undecided by delay; measured on AK4490/4493: linear / not linear |
| AK4497 low dispersion | 10.5 | 10.0 | at the limit; specified nearly flat in band; reproduced as a passband-linear design (`phase-and-minimum-phase.md` §6a) |
| CS4398 fast / slow | 25.0 / 10.5 | 9.4 / 6.65 | not linear |
| CS43198 minimum fast / slow | 26.0 / 10.5 | 6.3 / 5.6 | not linear (as labelled) |
| PCM5x42 low latency / asymmetric | 18.3 / 4.0 | 3.5 / 1.2 | not linear |
| ES9038Q2M hybrid | 21.8 | 18.5 | not linear, but close: mixed phase |
| ES9038Q2M minimum fast / slow | 25.5 / 8.3 | 5.4 / 3.5 | not linear (as labelled) |
| WM8741 R2 / R5 | 21.8 / 29.5 | 8 / 8 | not linear (as labelled) |
| AK4497 sharp, PCM1792A sharp, ES9038Q2M brick wall | 25.8, 42.0, 33.5 | 29.2, 55, 35 | consistent with linear |

## 4. What remains of the menu when we feed 705.6k / 768k

Our chain sends 705.6/768 kHz PCM. At that rate the chips' choices mostly disappear: Cirrus "octuple speed" has "no
options" and minimal processing, −3 dB at 0.263-0.302 fs, GD 17/fs [cs43198, cs43130]; the PCM5x42 bypasses
interpolation at 384k; AKM and ESS run their x8 filters only on 1x-2x input and offer an external-filter / bypass path;
the AK4191 accepts up to 1536 kHz [ak4191-brief]. What is left is the chip's high-rate stages (often a short
half-band or linear interpolation) and the modulator, whose effect on the 20 kHz band is negligible but whose
behaviour near 350-400 kHz is topic 08's subject. The filter choice for the audio band is then entirely ours.
