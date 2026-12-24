# Software PCM-to-DSD modulators: open code read, third-party measurements, and our measurements of them

**Summary.** The most widely used open-source DSD modulator is the SoX fork by Måns Rullgård (`sdm` effect,
2015): 4th to 8th-order loops in two families per rate, "sdm-N" (Delta-Sigma Toolbox `synthesizeNTF`) and
"clans-N" (CLANS optimisation), plus an optional efficient-trellis (Harpe) search. We read the code, turned its
coefficient tables into NTFs and measured them: at DSD64 sdm-8 gives 141 dB in band but a maximum stable
amplitude of 0.59, so test tones at the SACD +3.1 dB limit (0.714) overload it, which is exactly what
Archimago found by measurement in 2021-2022; the CLANS filters trade 5-21 dB of SNR for more headroom at
DSD128 and up. Commercial encoders (Weiss Saracon, JRiver, Korg AudioGate) have only been compared through DACs
and ADCs, where the DAC's own floor (110-120 dB) hides the modulator; for HQPlayer a third-party bitstream atlas
(via topic 09) puts its best DSD256 idle floor at -191 dB re full-scale PCM, between our 100 and 200 kHz-corner
plain loops.

## Contents
1. SoX-DSD (mansr/sox `sdm.c`): structure, filters, trellis
2. Our measurements of the SoX filters (computed here)
3. Other open code (python-deltasigma; DSD decoders)
4. Third-party measurements of commercial software
5. How a software modulator should be measured
6. What this means for our modulator

---

## 1. SoX-DSD (`src/sdm.c`, LGPL 2.1, © 2015 Måns Rullgård) [SoX-sdm, read in full]

References in its header: the Reefman-Janssen Philips tutorial, Harpe's 2003 trellis report [Harpe03] and
the Delta-Sigma Toolbox [DST]. (Harpe's report is now read: `look-ahead-and-trellis-modulators.md` §2.)

**Where it lives now.** The maintained SoX fork sox_ng carries `src/sdm.c` (25,344 bytes, Codeberg API, 2026-12-21;
not diffed against the 2015 file) and its wiki has a user-written "DSD Encoding" primer [soxng-wiki]: per-rate advice CLANS-8 at DSD64, CLANS-7 DSD128, CLANS-6 DSD256, CLANS-5 DSD512; trellis options
`-t` (look-ahead depth, up to 64), `-n` (number of paths kept), `-l` (latency), with `-t 32 -n 32` "taking
hours for short audio segments" at DSD512; and the claim that "DSD128 is notably more challenging to encode"
(forum-grade, category (d); its numbers repeat Archimago's [Arch21, Arch22]). Lower orders are recommended at
higher rates, which matches the MSA results in §2 and the structures doc §6.

- **Input scaling.** `x = sample * 0.5 / full scale`: full-scale PCM becomes 50 % modulation, the SACD 0 dB
  level. Signals above 0 dBFS cannot be represented; +3.1 dB SACD is not reachable from PCM without overs.
- **Loop.** A chain of delaying integrators with resonator feedback `g` between neighbours and feed-forward
  weights `a` (a CRFF-like form): `d0 = s0 - g0 s1 + x - y_prev`, `d_i = s_i + s_{i-1} - g_i s_{i+1}`, output
  `v = x + Σ a_i d_i`, decision `y = sign(v)`. The input also enters directly, so the STF is near 1.
- **Filter table.** For each of 64x, 128x, 256x 44.1 kHz: `clans-4..8` and `sdm-4..8`, the two of each order
  sharing the zeros (`g`) and differing in poles (`a`). The filter is chosen as the first entry with the given
  name whose rate is at most the output rate; with no `-f` the first entry for the rate is used (clans-4).
  Archimago reports from the author that "SDM" filters come from `synthesizeNTF`, "CLANS" from `clans` [Arch21].
- **NTF of this structure (own derivation, (e)).** With state `s` and `s' = A s + b (x - y_prev)`,
  `b = e_0`, `A` = identity plus the sub-diagonal 1s and super-diagonal `-g_i`, and `v = x + a^T s'`, the loop
  gain from `y` to `v` is `-a^T (zI - A)^{-1} b`, so `NTF(z) = 1 / (1 + a^T (zI - A)^{-1} b)`. The computed NTF
  zeros land where resonators should be (e.g. clans-5/sdm-5: DC, 11.9, 20.0 kHz; sdm-7 at 64x: DC, 8.9, 16.3,
  20.9 kHz), which checks the derivation.
- **Trellis option** (`-t order -n paths -l latency`, max 32/32/2048): an efficient trellis after Harpe
  [Harpe03; J10 ch. 8]: each surviving path is extended by ±1, the cost is the running sum of squared filter
  outputs after the decision, the candidates are sorted, at most `n` kept (default 8) after removing duplicates
  whose last `t` decisions (default 13) are identical (a hash on the path bits), and the output is the oldest bit
  of the best path after `l` samples (default 1024). Non-convergence events are counted and warned about. Not
  used unless `-t` or `-n` is given. Archimago used `-t 32 -n 32` for his test signals, "hours for just 5 minutes
  of DSD512" [Arch22].

## 2. Our measurements of the SoX filters (`scripts/exp7_sox_filters.py`, computed here)

Coefficients parsed from the source file; the NTF run in our error-feedback simulator (same bits as SoX's plain
loop in exact arithmetic, apart from the STF). 1 kHz at A = 0.5 (= full-scale PCM in SoX), 20 kHz band; MSA by
bisection; ultrasonic noise in dB re the 0 dB SACD sine (Scarlet Book limit for 40-100 kHz: -20).

| rate | filter | H∞ | MSA | SNR (dB) | THD (dB) | 40-100 kHz | 100-200 kHz |
| --- | --- | --- | --- | --- | --- | --- | --- |
| DSD64 | clans-4 | 2.01 | 0.59 | 104.8 | -114.5 | -36.0 | -15.9 |
| DSD64 | sdm-4 | 1.55 | 0.60 | 106.6 | -115.8 | -33.9 | -14.3 |
| DSD64 | clans-5 | 1.79 | 0.62 | 112.7 | -122.2 | -32.4 | -14.8 |
| DSD64 | sdm-5 | 1.50 | 0.59 | 117.6 | -126.0 | -27.3 | -13.3 |
| DSD64 | clans-6 | 1.76 | 0.57 | 121.3 | -131.8 | -30.7 | -13.7 |
| DSD64 | sdm-6 | 1.50 | 0.57 | 128.2 | -138.1 | -22.0 | -12.7 |
| DSD64 | clans-7 | 2.07 | 0.60 | 115.4 | -121.9 | -33.1 | -15.5 |
| DSD64 | sdm-7 | 1.48 | 0.55 | 135.8 | -143.7 | **-18.9** | -13.2 |
| DSD64 | clans-8 | 1.88 | 0.53 | 119.5 | -127.6 | -30.9 | -13.1 |
| DSD64 | sdm-8 | 1.45 | 0.59 | 140.8 | -153.7 | **-17.7** | -13.9 |
| DSD128 | clans-7 | 1.60 | 0.69 | 158.9 | -163.1 | -49.2 | -27.6 |
| DSD128 | sdm-7 | 1.48 | 0.56 | 180.4 | -186.1 | -53.9 | -18.1 |
| DSD128 | sdm-8 | 1.45 | 0.58 | 169.1 | -174.0 | -46.4 | -16.5 |
| DSD256 | clans-5 | 1.82 | 0.72 | 164.1 | -167.6 | -79.2 | -53.6 |
| DSD256 | sdm-5 | 1.50 | 0.58 | 183.4 | -186.6 | -92.6 | -59.3 |
| DSD256 | clans-6 | 1.72 | 0.75 | 181.2 | -184.7 | -77.8 | -49.0 |
| DSD256 | sdm-6 | 1.50 | 0.55 | 206.1 | -209.9 | -97.1 | -57.9 |
| DSD256 | sdm-8 | 1.45 | 0.58 | 165.3 | -167.9 | -97.5 | -45.5 |

(Full table for all 30 filters in the script output; the 512x tables are not in this source, which tops out at
256x and uses the 256x filters above it.)

Readings:
1. **sdm-N** filters are `H∞ ≈ 1.5` designs (MSA 0.55-0.60), **clans-N** have `H∞` 1.6-2.1, yet at DSD128 and
   DSD256 a higher MSA (0.69-0.75) because CLANS optimises the loop for stability rather than for the Lee
   number. At DSD64 the CLANS advantage in MSA disappears (0.53-0.62) while their SNR is 5-21 dB lower.
2. This explains Archimago's field results quantitatively: sdm-8 at DSD256 "became unstable after a few seconds"
   on a high-level 1 kHz tone [Arch21], CLANS "show significantly less overloading" and clans-5 is "very good at
   controlling overload" at DSD256/512 [Arch22]. His test level, +3.1 dB SACD = 0.714, is above every sdm MSA
   and near the clans MSA (0.72-0.75 at DSD256).
3. At DSD64, sdm-7 and sdm-8 exceed the Scarlet Book's 40-100 kHz limit (-18.9 and -17.7 against -20), as did our
   own 7th and 9th-order designs (structures doc §6).
4. Odd quirk: sdm-8 at 128x and 256x has lower SNR than sdm-7 (169 vs 180, 165 vs 187 dB); its zeros (16 kHz
   pair at 128x, 14 and 35 kHz pairs at 256x) spread the band wider than 20 kHz, so the 20 kHz SNR is not what
   it was designed for.

## 3. Other open code

- **python-deltasigma** (a Python port of the Delta-Sigma Toolbox; `synthesizeNTF`, `ds_optzeros`, `clans`,
  `simulateDSM`, `realizeNTF`, `stuffABCD`, `scaleABCD`) [pyDS]: read the `synthesizeNTF` and `ds_optzeros`
  sources (the [engineering page on noise shaping](../../engineering/noise-shaping.md) cites them). We did not use it as a dependency; our `sdmlib.py` reproduces its
  5th-order example to three decimals (theory doc §2).
- **DSD decoders and other encoders** (dsf2flac, pcm2dsd, foobar2000's SACD plugin, the `dsd2pcm` reference
  code): source not read in this pass (judged lower value than SoX's modulator, the only open modulator in wide
  use). Archimago uses foobar2000's SACD plugin as an "ideal DAC" decoder (64-bit float, 352.8 kHz out) and sees
  DSD512 5th-order noise "down into -200 dB" [Arch22].
- **Commercial tools with no third-party measurement found**: Merging Pyramix (DSD/DXD workstation), Sony
  Sonoma, TASCAM Hi-Res Editor (a reader in [Arch14]'s comments calls it "very good"). Searches run: "Pyramix DSD modulator measurement noise floor DSD256 Merging", "measurement PCM to DSD
  conversion software modulator comparison HQPlayer JRiver foobar noise floor DSD256 FFT" (results: Archimago's
  posts only). A second search ("PCM to DSD conversion modulator comparison measurement
  Saracon Pyramix HQPlayer noise floor"): again Archimago, plus forum threads (Audiophile Style, Gearspace, Steve
  Hoffman, Audiogon) with listening opinions only, and PGGB's vendor page (below).
- **Merging Pyramix, what the vendor documents (category (c))** [Merging-guide, read: SDM types, Annex D checks,
  publishing]: four modulators. SDM B, "the oldest", cheapest, weaker "at higher volume levels"; SDM D, "the most
  used", the DSDIFF default, "good at loud volumes"; SDM E ("Trellis E"), not for real time, "the most
  transparent", for offline rendering and mixdown; and the Meco SDM (since v12), which runs "an intermediate
  multibit stage" at 64 or 128 fs when publishing one DSD rate from another (e.g. DSD256 to DSD128), whereas D and
  E go through DXD-rate PCM (x1/x2/x4) for that. Orders and NTFs are not published. When a DSD master fails the
  Scarlet Book's 40-100 kHz noise check (Annex D), the guide's remedy is a gentle low-pass at 40-50 kHz in DXD
  and a re-modulation: the trade our structures doc §6 quantifies at DSD64.
- **DIY hardware modulators (forum, category (d))** [DIYA-DSC2 #1, read]: a Spartan-6 FPGA "PCM to DSD" board
  for the discrete DSC2 DAC: x8 FIR (2048 taps, 32-bit coefficients, 100 dB stop band), two-stage CIC to x256,
  then a CRFB modulator in canonical-signed-digit arithmetic (no multipliers), coefficients from the Delta-Sigma
  Toolbox. The first firmware (2021) used a 7th-order loop; the 2023 firmware moved to a 5th-order loop "with noise
  shaping and dithering", chosen "after listening sessions" among "tens of different firmware configurations".
  Other contributors' firmwares in the same thread: DSD128 5th order, DSD256 4th order, DSD512 3rd order 1-bit.
  So the DIY hardware practice at DSD256-512 is low order and low `H∞`, i.e. the high-MSA corner of our
  structures doc §6, not the high-SQNR corner (judgement).

### New open modulators found in the second reading (2026-12-22)

| project | what it is | what is useful |
| --- | --- | --- |
| dsd-toolbox/dsd-upsample-rs (Rust, MIT/Apache) [dsd-upsample] | PCM/DSD to DSD64-1024; CRFB, order 6, `H∞` 1.36, zeros in 20 kHz, limit 0.51; no dither at the 1-bit quantiser | the best-documented open modulator we found: 60 s stability gate over 29 legal signals, per-order tables, rejected ideas with numbers. Its limits match ours (`stability-prediction.md` §6). It measures SoX `sdm-8` at 197.7 dB (DSD256) but unstable within 60 s at 0 dB SACD |
| mann1x/foo_dsd_trellis (C, foobar2000) [foo-trellis] | port of SoX-DSD's filters and trellis, plus "PreCorr", a greedy loop with an 8-bit-history correction table (not Philips' pre-correction) | splits a stream into segments in time and stitches where the bit patterns agree; the author still reports artefacts at DSD128. README and two headers read |
| jukkapoiko/Poikosoft-DSD-Encoder (C++, LGPL) [Poikosoft] | 8th-order CRFF from SoX's `sdm.c`, new coefficients per rate to DSD2048 | a 28-bit guard that forces bits and feeds the forced bit back, soft state limiting. README and tables read, not simulated |

Cutting a stream in time is contested between projects: `dsd-upsample-rs` found seams add 55 to 215 dB of noise whatever the warm-up, which agrees with topic 10's result.

## 4. Third-party measurements of commercial software

| study | what | finding | limit |
| --- | --- | --- | --- |
| Archimago 2014 [Arch14] | Korg AudioGate 2.3.3, JRiver MC 19, Weiss Saracon 01.61 (default: CRFB 8th order) encode, each decoded by all three | all > 120 dB dynamic range; Saracon lowest in-band noise, JRiver close, AudioGate noisiest; decoders differ mainly in low-pass (JRiver 24 kHz "Safe") | DSD64, through a DAC + ADC |
| Archimago 2019 [Arch19] | HQPlayer 3.25: DSD5, DSD5v2, DSD7, ASDM5, ASDM7, 256+fs, AMSDM7 512+fs, on an Oppo UDP-205 | DSD64 noise rises to about -75 dBFS at 80 kHz (DSD5); DSD7 keeps the floor flat past 25 kHz; ASDM7 "intermediate", peak about -65 dB at 75 kHz; AMSDM7 at DSD256 looks like a DSD128 modulator's floor; CPU 32 % + GPU 25 % for DSD512 | in-band dominated by the DAC |
| Archimago 2021 [Arch21] | SoX-DSD clans/sdm 4-8 vs JRiver 24 at DSD64-512 on Topping DX3 Pro (AK4493 "DSD direct") | 8th order lowest in band; JRiver ≈ sdm-8; sdm-8 unstable on 1 kHz at DSD256 within 10-15 s | same |
| Archimago 2022 [Arch22] | test tones at +3.1 dB SACD with clans-8/7/6/5 + trellis `-t 32 -n 32`; DACs from TEAC to RME | several DACs overload or rise in noise at DSD256/512; level matching PCM vs DSD varies (TI analog FIR gains -6.6 to +0.3 dB) | DAC-dominated |

The one bitstream-level study is a third-party "atlas" of HQPlayer 6.2.3's digital output that topic 09 extracted
(`../09-hqplayer-and-commercial-upsamplers/hqplayer-modulators-shapers-and-pipeline.md` §3, source key
[sautium-atlas] there; we did not read it ourselves). Its idle in-band noise, in dB re a full-scale PCM sine (=
our A = 0.5 sine, power 0.125), at DSD256: DSD5 -156.9, ASDM7 -166.7, ASDM7EC -163.7, AMSDM7 512+fs -163.3,
DSD7 256+fs -189.4, ASDM7EC-… 512+fs -191.1 (-222.7 at DSD512); all "highest stable tone" -1 dBFS (= A 0.45).
On the same scale our plain 7th-order loops at DSD256 give about -167 (corner 100 kHz, MSA 0.91), -209 (corner
200 kHz, MSA 0.76 undithered) and -233 (`H∞` 1.5, MSA 0.53) (structures doc §6, converted). So HQPlayer's best DSD256 floor
sits between our 100 and 200 kHz-corner designs: it buys stability and a low ultrasonic profile, not the last
40 dB of in-band floor, which is the right trade (judgement). Only the AHM families were not measured there.

**PGGB (Remastero), vendor claims [PGGB-how]:** its own 1-bit modulators "go up to 25th
order", in six orders grouped Low / Very Low / Ultra Low Noise; the ultra-low-noise ones reach "an audible-band
noise level equivalent to about 133 bits", and documented in-band figures go "down to -800 dB at DSD2048";
processing at up to 256-bit internal precision ("Adaptive Precision" for DSD). The vendor itself says these are
"calculated digital output, not a DAC's physical noise floor". **Check (computed here, `scripts/exp11_high_order.py`,
linear model as exp1):** a 25th-order loop with Butterworth poles at `H∞` 1.5 and optimal zeros gives 802.6 dB at
DSD1024 (133 bits) and 956 dB at DSD2048 (159 bits); at `H∞` 1.2, 631 and 785 dB. So the figures are what the
linear model of such a loop says, and reaching them in the bitstream needs arithmetic far beyond double precision
(double's own floor is about -310 to -320 dB in 20 kHz), which is why the precision setting exists. The cost is stability: real
1-bit simulations of these loops (double precision, 1 kHz sine, 2^18 samples) gave a rough MSA of 0.39 (DSD1024)
and 0.34 (DSD2048) at `H∞` 1.5, i.e. **below 0 dB SACD (0.5)**, against 0.83-0.84 at `H∞` 1.2 for orders 9-25;
a 25th-order `H∞` 1.5 loop cannot carry a full SACD-level signal (judgement: such a design is usable only with
-3 dB or more of headroom, or at lower `H∞` and about 170 dB less model SQNR, which is still far below any DAC's
floor). Whether PGGB's 133-bit modulators run at `H∞` near 1.5 is not stated. (At DSD256-512, orders 17-25 with
`H∞` 1.2 the corner bisection fails; those cells are not reported. The likely cause is that `max|NTF|` is not monotonic in the corner frequency, a fault that
`examcore.hpp` avoids; not checked in exp11.)

## 5. How a software modulator should be measured (judgement, (f))

1. **In software, on the bitstream**: decimate with a long linear-phase filter in double or wider precision,
   coherent sine at several levels, FFT with a window whose sidelobes are below the floor (our Kaiser β = 38).
2. **Levels up to the format's +3.1 dB SACD** (0.714 modulation), plus bursts above, to see the limiter.
3. **In-band SNR/THD, noise modulation (noise vs level), idle tones at small DC offsets, ultrasonic bands**
   (20-50 kHz, 40-100 kHz against the Scarlet Book limit, 100-200 kHz, 200-500 kHz), and the 28-bit window rule.
   For the DC test, use the form Putzeys describes for DACs: a held DC level plus a small tone, the tone notched
   out and the residual inspected (or listened to), swept over DC levels; a plain level sweep or a two-tone IMD
   sweep hides it, and a SINAD reading's notch can hide close-in sidebands 70 dB down [Putzeys-T2 09:10, 10:45,
   expert opinion]. On a modulator this is exactly the idle-tone test of DS96 (DC-input sweeps).
4. Only then through DACs, as a separate question (what the DAC does with the stream).
`scripts/sdmlib.py` (`measure`, `spectrum`) implements 1 and 3.

## 6. What this means for our modulator

- SoX-DSD is a correct baseline: plain loops plus a working efficient trellis. Our modulator should beat it on
  headroom (MSA ≥ 0.72 without losing SNR) and on rates above 256x.
- Publish our measurement method (§5) with the modulator so the comparison with HQPlayer can be made on
  bitstreams, not through DACs.
