# ADCs and their decimation chains: what the recording converter did to the band edge

**Summary.** A modern audio ADC is a delta-sigma modulator at 64-256× the output rate followed by a digital
decimator (a CIC or comb stage, then half-band FIR stages); the last ×2 stage sets the band edge. Most chips made
since the late 1980s use, at 44.1/48 kHz, a final filter that is a half-band (passband 0.4535 fs, stopband 0.5465 fs)
and so is exactly −6.02 dB at fs/2, or an asymmetric one that is only −1.6 to −3 dB at fs/2 (Cirrus, current AKM,
TI PCM186x). Computed here: such a file's 20-22.05 kHz band holds aliased 22-26 kHz content 9-19 dB below the true
content, and no filter after the fact can separate them. Classic studio converters (dCS 904, Pacific Microsonics,
Sony PCM-1610) give the provenance by era; modern chips also offer minimum-phase decimators (ESS defaults to one).

## Contents
1. Architecture: modulator, analog pre-filter, CIC, half-band stages
2. The half-band identity and why it aliases
3. The chips: datasheet evidence (table)
4. Computed: what each filter leaves in 18-22.05 kHz at 44.1 kHz
5. Double and quad rate: the slow filters of 96/192 kHz modes
6. Linear against minimum phase ADC decimators
7. Studio converters: dCS 904, Pacific Microsonics Model Two, Sony PCM-1610/1630 and the analog era
8. History by era, and what an upsampler can infer about provenance
9. Consequences for "perfect reconstruction" of a 44.1k file
10. Limits of this analysis

Pointers: sampling theory of the mixed band → `../01-sampling-theory/oversampling-and-reconstruction.md` §4 (which
computed the same 13-16 dB alias figure from a different model); ringing a recording already carries →
`../04-phase-time-domain-apodizing/ringing-and-gibbs.md` §5-6; CIC and half-band design in general →
`../03-multirate-structures-and-src-code/multirate-theory.md` §6-8; modulator theory → `../07-delta-sigma-dsd/`.

---

## 1. Architecture

A delta-sigma ADC samples the analog input at `f_mod = OSR · fs` (OSR = 64, 128 or 256 at 44.1/48 kHz; the
modulator rate is typically 5.6448 or 6.144 MHz, i.e. 128 fs at 44.1/48k) with a coarse quantiser (1 bit in the
first chips, 3-5 bit or tri-level in later ones) inside a feedback loop that pushes quantisation noise above the
audio band (theory: `../07-delta-sigma-dsd/`). The digital decimator then has two jobs: remove that shaped noise
before it folds into the audio band, and remove input content between fs/2 and the modulator's own Nyquist
`f_mod/2` before it folds. Typical chain [ds-cs5368, ds-ak5397, ds-es9822, akm-ds-history; (a) established]:

```
analog in -> 1st-order RC (anti-alias for f_mod only) -> ΔΣ modulator @ 64-256 fs
          -> CIC / comb decimator (e.g. sinc^N, /8 or /16)    removes bands around k·f_mod/R
          -> FIR half-band(s) /2 ... /2                        cheap: every other tap is zero
          -> final FIR /2 (the "decimation filter" of the datasheet) -> fs
          -> optional HPF (DC removal, ~1 Hz)
```

The analog filter only has to reject content near multiples of `f_mod` (a few MHz): Cirrus says so explicitly,
"no rejection of input signals at N × 6.144 MHz ± passband" by the digital filter [ds-cs5368]; AKM's first audio
ΔΣ ADC (AK5326, 1988, 4th order, 1 bit, 64×) was presented as needing "no anti-alias filter (until 3 MHz)"
[akm-ds-history, slide 13]. That is the whole point of oversampling ADCs: the steep anti-alias filter moved from
analog (with its phase distortion, §7) to digital.

**The CIC stage.** `H(z) = [(1 − z^{−R})/(R(1 − z^{−1}))]^N` with decimation R and order N. Its magnitude
`|sin(πfR/f_in)/(R sin(πf/f_in))|^N` has nulls at the multiples of `f_in/R` exactly where the bands that fold onto
baseband sit. Computed here for N = 5, R = 8 from 64 fs to 8 fs at 44.1k [calc-adcalias]: droop −0.23 dB at 20 kHz
(−0.28 dB at 22.05 kHz), which the following FIR compensates, and the bands that fold onto 0-20 kHz are attenuated
≥ 121 dB (around 352.8 kHz), ≥ 149 dB (705.6 kHz), ≥ 162 dB (1058 kHz). So the comb stages do not decide the
band edge; they are a solved problem at 120+ dB.

**The half-band stages.** A half-band FIR (odd length, every other coefficient zero except the centre) costs half
of a general FIR and is the standard ×2 decimator (`../03-multirate-structures-and-src-code/multirate-theory.md` §6).
The intermediate ×2 stages have wide transition bands (they only protect 0-fs/2 after the later stages), so their
choice is free; the **last** ×2 stage, from 2fs to fs, is the one whose transition straddles fs/2 and decides what
the file holds between 20 kHz and fs/2.

## 2. The half-band identity and why it aliases

A zero-phase half-band filter satisfies `H(f) + H(F − f) = 1` where `F` is its input rate (2fs here), for all f
(the defining symmetry: its impulse response is ½ at the centre and zero at every other even offset) [standard;
(a)]. Two consequences at the output rate fs:

1. `H(fs/2) = ½`, i.e. −6.02 dB exactly at the output Nyquist frequency. Every symmetric chip filter (passband edge
   `p`, stopband edge `1 − p` in units of fs, equal ripples) is a half-band: AK5394A/AK5383 (0.4535/0.5465), PCM4222
   (0.4535/0.5465 and the low-latency 0.4167/0.5833), TI PCM1804 (its plots mark −6.04 dB at 0.5 fs) [ds-ak5394a,
   ds-pcm4222, ds-pcm1804]. Computed: the Remez model of each has `|H(f)| + |H(fs − f)| = 1.000` to three decimals
   [calc-adcalias].
2. After decimation, input at `fs − f` lands on `f`. With the identity, the alias gain at output frequency f is
   `1 − H(f)`. In the passband (H ≈ 1) the alias is at the stopband level; in the transition it is not: at
   21.5 kHz (44.1k), a 0.4535/0.5465 half-band passes the true 21.5 kHz at −1.9 dB and the 22.6 kHz input that
   folds onto it at −14.0 dB. At 22.0 kHz: −5.5 dB true, −6.6 dB alias. The two are equal at fs/2 by symmetry.

So "a half-band ADC filter aliases 20-22 kHz content" is not a defect of a particular chip; it is the price of
the cheapest filter that is flat to 20 kHz with 100-120 dB stopband at 0.5465 fs. A designer who wanted no alias in
the band would place the stopband at fs/2 (Crystal's CS5397 did, §3) and lose 20-22 kHz instead.

The corners are also a specification, not only an economy. Mike Story, then managing director of dCS, wrote in 2004 that the CD format
"looks for a flat frequency response to 20 kHz, but filtering to about 100 dB by 24.1 kHz (aliases back to 20 kHz)" [story-2004]. In units
of 44.1 kHz that is 0.4535 and 0.5465, exactly the chips' corners: keep folding out of 0-20 kHz and accept it above.

## 3. The chips: datasheet evidence

Final decimation filter at single rate (44.1/48 kHz), from the datasheets saved for this topic (edges in units of
fs; "GD" = group delay in output samples). Read levels in `sources.md`.

| Chip (year class) | Filter | Passband edge | Stopband edge | Stopband | Gain at fs/2 | GD | Phase | Key |
|---|---|---|---|---|---|---|---|---|
| Crystal CS5394 (1990s) | single | 0.4604 (22.1 kHz @48k) | 0.5542 (26.6 kHz) | 117 dB | ≈ −6 dB (near half-band) | 34 | linear | ds-cs5394 |
| Crystal CS5396 (1997) | normal | 0.4604 | 0.5542 | 117 dB | ≈ −6 dB | — | linear | ds-cs5396 |
| Crystal CS5397 (1997) | "non-aliasing" | 0.3958 | 0.4979 | 117 dB | full (−117 dB) | — | linear | ds-cs5396 |
| Crystal CS5396/97 | low group delay option (ripple 0.015 dB) | — | — | 86 dB | — | 10 | — | ds-cs5396 |
| AKM AK5394A (to 2005 rev.) | single | 0.4535 (21.768 kHz @48k) | 0.5465 (26.232 kHz) | 120 dB | −6 dB (half-band) | 63 | linear, ±0.001 dB | ds-ak5394a |
| AKM AK5397 | sharp | 0.4546 (21.82 kHz) | 0.5452 (26.17 kHz) | 100 dB | −6.0 dB (printed: at 23.99 kHz of 24) | 41.5 | linear | ds-ak5397 |
| AKM AK5397 | short delay | 0.4629 (22.22 kHz) | 0.5819 (27.93 kHz) | 93 dB, +0.055/−0.015 dB | between −3 (23.70 kHz) and −6 dB (24.28) | 12.5 (±0.1) | nearly linear | ds-ak5397 |
| AKM AK5397 | minimum phase | 0.4531 (21.75 kHz) | 0.5827 (27.97 kHz) | 93 dB, +0.04/−0.02 dB | between −3 (23.49 kHz) and −6 dB (24.12) | 3.5 (±1.5) | minimum | ds-ak5397 |
| AKM AK5578/AK5558 | sharp | 0.458 (22.0 kHz) | 0.581 (27.9 kHz) | 85 dB | about −3.8 dB (refitted, §4); −6 dB at 24.4 kHz | 19 | linear | ds-ak5578 |
| AKM AK5578/AK5558 | slow / short-delay sharp / short-delay slow | 0.26 (slow, 12.5 kHz @48k) | 0.76 (slow, 36.5 kHz) | 85 dB | slow: about −11 dB (refitted, §4); −6 dB at 21.9 kHz | 7 / 5 / 5 | lin / short | ds-ak5578 |
| Cirrus CS5361/CS5381/CS5368 | single speed | 0.47 (−0.1 dB) | 0.58 | 95 dB | −1.7 dB (computed model) | 12 | linear | ds-cs5361, ds-cs5368 |
| TI PCM4222/PCM4220 | classic | 0.4535 | 0.5465 | 100 dB, ±0.00015 dB | −6 dB | 39 | linear | ds-pcm4222 |
| TI PCM4222/PCM4220 | low group delay | 0.4167 | 0.5833 | 90 dB | −6 dB | 21 | linear | ds-pcm4222 |
| TI PCM1804 | single/dual | — | — | — | −6.04 / −6.02 dB (datasheet plot) | 37 | linear | ds-pcm1804 |
| TI PCM1865 | filter 1 / 2 | 0.454 | 0.583 / 0.546 | — | −3.4 dB (model, filter 1) | 30 / 10 | — | ds-pcm1865 |
| ESS ES9822PRO | minimum phase (default) | — | — | — | — | delay 109 µs @44.1k | minimum | ds-es9822 |
| ESS ES9822PRO | linear phase apodizing | −3 dB 0.44 | 0.50 (−108 dB) | 108 dB | full | 33 | linear | ds-es9822 |
| ESS ES9822PRO | linear fast / fast low-ripple | −3 dB 0.49 / 0.50 | 0.54 (−115 / −82 dB) | | ≈ −6 dB / −3 dB | 33 | linear | ds-es9822 |
| ESS ES9822PRO | linear slow | −3 dB 0.49 | 0.81 (−81 dB) | | | 5.6 | linear | ds-es9822 |
| ESS ES9822PRO | min fast / min slow / min slow low-dispersion | −3 dB 0.49 / 0.48 / 0.48 | 0.54 / 0.81 / 0.81 | 96 / 83 / 83 dB | | 3.25 / 2.1 / 12 | minimum | ds-es9822 |

Observations (class (b)/(c): datasheet values are the vendor's simulations):
- **The half-band at 0.4535/0.5465 is the industry standard of the 1995-2010 professional chips** (AK5383, AK5392,
  AK5393, AK5394A, PCM4202, PCM4222): one design pattern across two vendors and a decade of the converters used in most
  studio interfaces of that period [ds-ak5394a, ds-ak5392, ds-ak5393, ds-pcm4202; search snippets only for AK5383 and AK5385B].
- **Several current chips are not even half-bands**: Cirrus 0.47/0.58 and AKM 0.458/0.581 put the stopband 1.6-1.8 kHz
  above fs/2 at 44.1k, so 22.05-25.6 kHz folds onto 18.5-22.05 kHz with only partial attenuation (§4).
- **Crystal's CS5397 (1997) is the documented exception**: a "non-aliasing" filter whose stopband is at 0.4979 fs,
  the ADC counterpart of an apodizing filter [ds-cs5396].
- **ESS's ES9822PRO defaults to a minimum-phase decimator** and offers eight shapes including a linear "apodizing"
  one, plus custom coefficients [ds-es9822]. A recording made on such a converter carries post-ringing only, provided its maker left the default.

**A studio converter whose chip is documented: the Benchmark ADC1.** It runs an AK5394A at a fixed 221.2 kHz and makes
every output rate with an AD1896 asynchronous converter chip [sos-adc1; sph-adc1 confirms the ADC chip]. The AD1896's
filter is again 0.4535/0.5465 of the output rate, ±0.016 dB, 125 dB [ds-ad1896], so its 44.1 kHz output has the classic
half-band edge although the ADC itself ran at five times the rate. The pattern of the table is thus not confined to ADC
chips: hardware SRCs and the leading mastering SRCs use the same edge (`downsampling-and-mastering-src.md` §3.1).

**Which chip is in which studio converter.** A thread on a recording forum lists the ADC chips of several hundred interfaces; its author calls the list
unconfirmed [adda-chips-list] (class (d); pages 1-11 of 23 read). The left columns below are datasheet values (class (b)/(c)); the right one is the forum's word.

| Chip | Edge (fs), stopband, delay at single rate | at fs/2 | Converters listed with it |
|---|---|---|---|
| CS5394, CS5396 | 0.4604/0.5542, 117 dB, 34 samples | ≈ −6 dB | Digidesign 888/24; Benchmark AD2402-96 (AD2K), Lucid AD9624, Mytek 8X96 |
| CS5390 | datasheet not found | ? | Genex GX8000 |
| AK5391 | not seen; the AK5392's datasheet lists what changed from the AK5391 and the filter is not in that list [ds-ak5392] | −6 dB (inferred) | Apogee AD-8000SE |
| AK5392, AK5393 | 0.4535/0.5465, 110 dB, 38.7 [ds-ak5392, ds-ak5393] | −6 dB | Lucid ADA8824; RME ADI-8 DS |
| AK5394A | 0.4535/0.5465, 120 dB, 63 | −6 dB | Benchmark ADC1, Digidesign 192, Lynx Two, Mytek Stereo192, Burl B2, Genex GXA8 |
| PCM4202 | 0.453/0.547, 100 dB, 37 [ds-pcm4202] | −6 dB | Mytek 8x192, and the Mytek Stereo96 from version 6 |
| CS5361, CS5381 | 0.47/0.58, 95 dB, 12 | −1.7 dB | Apogee Rosetta 200, AD-16X, Symphony Mk I; Avid HD I/O; Lynx Aurora; Prism Orpheus and ADA-8 (one unsourced reply); Crane Song HEDD 192 |
| AK5388A | 0.450/0.581, 80 dB, 12.6 [ds-ak5388a] | −3.9 dB (−3 dB printed at 23.8 kHz, −6 at 24.4, of 24) | Apogee Symphony Mk II, RME UFX+ |
| ES9112P | no filter data found | ? | Mytek Brooklyn ADC |

If the list is right, professional converters of about 1995-2015 fall into two groups by the way they fold at 44.1 kHz: a **half-band group** (Crystal CS539x, AKM AK539x, Burr-Brown PCM4202: fold 9.9 dB
under the music at 21-22.05 kHz by §4's model) and a **leakier group** (Cirrus CS5361/81 and AKM AK5388A: about 4 and 6 dB under). The second is the newer one: the change from the
half-band chips to the CS5381 made the top kilohertz of direct 44.1 kHz recordings worse, not better. The leak is not new either: Crystal's early 18-bit CS5389 was only 3 dB down
at fs/2, with its stopband at 0.583 fs [ds-cs5389].

Story's 2004 survey of audio ADC design [story-2004] does not help here: it treats modulators, DACs and jitter, and names no product's decimation filter.

The list does not name the ADC of the Apogee AD-500, AD-1000 or PSX-100, the Prism AD-1 or AD-2, any Lavry or Weiss ADC, any dCS, or the Pacific Microsonics units.

**A chip's filter is not proof of the product's filter**: a maker can run the chip fast and decimate in its own logic, as Benchmark does with a separate
SRC chip and as dCS and Ayre say they do. Only dCS, RME and Ayre were found to say anything about the filter itself:
- **Weiss ADC2 and ADC1-MK2**: ±0.3 dB to 20 kHz at 44.1/48 kHz; no stopband, no alias figure [weiss-adc2]. The stated delay of the ADC1-MK2 at
  44.1 kHz, 0.82 ms, is 36 samples. That is in the range of the half-band chips (34 to 39) and far from the CS5381 (12) and the AK5394A (63): a hint of a
  half-band edge, not proof (inference, class (f)).
- **Mytek Stereo192-ADC and 8x192**: noise, distortion and a frequency range only [mytek-adc].
- **RME ADI-2 Pro**: prints its AD filter curves and names four filters, short-delay sharp by default [rme-adi2pro, §34.7 and §34.10]. At 44.1 kHz the "Sharp" curve is
  flat to 20 kHz and falls to −9 dB at 21.8 kHz; "Slow" is −1.5 dB at 16 kHz and −9 dB at 21 kHz (read here from the figure). The "Slow" curve passes
  −6 dB at 20.08 kHz, where the datasheet of the same filter family puts 20.12: the one independent check of an ADC datasheet curve found. "Sharp" passes −6 dB at 21.55 kHz against 22.42, so that
  curve probably includes the DAC's own sharp filter, which acts only above 20 kHz. RME's manual calls the short-delay filters IIR; the datasheet does not.
- **RME M-32 AD Pro II**: switches on its own from a sharp filter at 44.1/48 kHz to a **slow** one at 88.2 kHz and above [rme-m32ad2]. Its files at 96 kHz
  therefore fold more than §5's general rule says.
- **Ayre QA-9**: "instead of using the normal low-pass Finite Impulse Response (FIR) filter ... we use a moving-average filter", with "no ringing whatsoever"
  (C. Hansen); Stereophile's captured impulse at 96 kHz agrees with that for the "Listen" setting [sph-zen-ad]. A moving
  average is a B-spline sampler: MQA's sampling idea, sold in 2012 without the name, and with the same folding (§4's method gives a
  2:1 average only 3 dB at fs/2 and slow growth above it).
- Stereophile's captures at 96 kHz of a Metric Halo MIO2882 (AKM chip) and a dCS 904 (filter F1) show symmetric ringing at 48 kHz; the
  dCS's F4 shows far less [sph-zen-ad]: the only independent measurements of ADC decimators found.

**An early paper with the same table.** Julian Dunn's 1998 AES preprint, now open on his company's site, lists six unnamed ADC and DAC parts with their attenuation at
fs/2: 3, 6, 10, no data, 117 and 6 dB [dunn-1998]. It names the half-band's symmetry as the cause ("it cannot provide adequate rejection to avoid images or
aliases close to that frequency"), says that "most digital audio ADC sub-systems have poor alias rejection at close to the folding frequency",
and judges the direct effect "inaudible for those who cannot hear above 18kHz". It also derives the pre- and post-echo
that passband ripple stands for (±0.005 dB of ripple is an echo pair near −68 dB, ±0.3 ms away). So the finding of §2-4 is old and public; only the numbers on music are new here.

What was not found: any maker's own filter specification for Apogee, Prism, Lavry, Weiss, Mytek and Pacific Microsonics converters ([still to read](../still-to-read.md)).

## 4. Computed: what each filter leaves in 18-22.05 kHz at 44.1 kHz

Method [calc-adcalias, `scripts/adc_filter_aliasing.py` + `.out`]: each chip's final stage modelled by an equiripple
(Remez) design at 2fs = 88.2 kHz meeting the datasheet corners and stopband (equal ripples where the spec is
symmetric, so the design is a true half-band). "Passband" is `|H(f)|`; "alias" is `|H(fs − f)|`, the gain with
which input at `44.1 − f` kHz lands at f. The last columns use a crude music model (flat to 4 kHz, then falling
6/12/24 dB per octave; an assumption, class (e)) and report the ratio of folded energy to true energy.

| Filter model | 20 kHz pass / alias | 21 kHz | 21.5 kHz | 22 kHz | gain at fs/2 | alias/signal 19-22.05k (12 dB/oct) | 21-22.05k |
|---|---|---|---|---|---|---|---|
| Half-band 0.4535/0.5465, 100 dB | 0.00 / −100.7 | −0.43 / −26.3 | −1.93 / −14.0 | −5.51 / −6.6 | −6.02 | −17.0 dB | −9.9 dB |
| Cirrus 0.47/0.58, 95 dB | 0.00 / −23.3 | −0.06 / −8.5 | −0.45 / −4.4 | −1.56 / −1.9 | −1.73 | −9.8 dB | −4.3 dB |
| AKM AK5578 sharp 0.458/0.581 (refitted) | 0.00 / −27.8 | −0.50 / −12.2 | −1.55 / −7.4 | −3.50 / −4.0 | −3.75 | −12.3 dB | −5.9 dB |
| AKM AK5578 slow 0.26/0.76 (refitted) | −5.79 / −28.1 | −7.86 / −16.7 | −9.25 / −13.7 | −10.98 / −11.4 | −11.17 | −12.6 dB | −4.9 dB |
| AKM AK5388A 0.450/0.581 (refitted) | −0.01 / −26.3 | −0.63 / −11.9 | −1.70 / −7.3 | −3.60 / −4.1 | −3.85 | −12.2 dB | −5.7 dB |
| AKM AK5397 short delay (refitted) | 0.02 / −27.8 | −0.62 / −13.1 | −1.88 / −8.3 | −4.11 / −4.7 | −4.39 | −13.0 dB | −6.4 dB |
| TI PCM4222 low delay 0.4167/0.5833 | −0.35 / −28.0 | −1.86 / −14.3 | −3.43 / −9.7 | −5.74 / −6.3 | −6.02 | −13.9 dB | −6.4 dB |
| TI PCM1865 0.454/0.583 | 0.00 / −23.9 | −0.53 / −10.6 | −1.47 / −6.5 | −3.16 / −3.6 | −3.38 | −11.5 dB | −5.2 dB |
| Crystal CS5397 non-aliasing | −16.1 / −137.6 | −41.5 / −119.5 | −64.5 / −120.2 | −122 / −120 | −117 | −110.8 dB | −70.3 dB |
| ESS linear apodizing | −6.5 / −110.3 | −27.2 / −109.2 | −47.9 / −113.3 | −93.2 / −110.6 | −108 | −107.9 dB | −76.1 dB |
| ESS linear fast | 0.00 / −119.9 | −0.15 / −35.5 | −1.34 / −16.9 | −5.39 / −6.7 | −6.03 | −18.1 dB | −11.3 dB |

**Refitted rows.** A design from two corners leaves the shape between them to the design method. AKM's datasheets also print the −3 or −6 dB frequency, and the first models missed those points: by
1.4 dB for the AK5578's sharp filter and by far more for the slow one, whose row said −2.4 dB at 20 kHz where the filter is −5.8 dB down. The four AKM rows now pass through the printed
points [calc-adcfit, `scripts/adc_corner_fit.py` + `.out`]; the slow one also through RME's measured curve. The half-band rows are fixed by their symmetry. **The Cirrus and TI PCM1865 rows
still rest on two corners** and may be too leaky by 1-2 dB in the same way.

Reading the table:
- With the classic half-band, aliasing is negligible below 20.5 kHz and grows to equality at 22.05 kHz; over
  19-22.05 kHz the folded energy is ~17 dB below the true energy for a 12 dB/oct spectrum, and only ~10 dB below in
  21-22.05 kHz. dsp-01 computed 13-16 dB for the same question with its own model
  (`../01-sampling-theory/oversampling-and-reconstruction.md` §4): consistent.
- The asymmetric modern filters (Cirrus, AKM AK55xx/AK5578 sharp, TI PCM1865) are **worse**: alias only 10-12 dB below
  signal over 19-22.05 kHz and 4-6 dB in the top kHz, because their stopband edge sits 1.5-1.8 kHz above fs/2.
- The music-slope assumption hardly matters (±1-2 dB across 6-24 dB/oct): the alias/signal ratio is set by the
  filter shape, because the folded band (22-25 kHz) and the true band (19-22 kHz) are adjacent.
- Real recordings at 44.1k made directly by such an ADC therefore carry, between ~20.5 and 22.05 kHz, a mixture in
  which the alias is a few dB to ~15 dB below the music. Recordings made at 88.2k+ and converted with a good SRC
  do not, if that SRC was sharp; several of the best-known mastering SRCs are not (`downsampling-and-mastering-src.md` §3.1).

## 5. Double and quad rate

At 88.2/96 kHz the same chips keep a sharp filter (the band edge is now 40-48 kHz, inaudible). At 176.4/192 kHz
**many, not all,** switch to short, slow filters because the decimation ratio is small: CS5361 quad-speed mode 0.24/0.78 fs
(i.e. passband to 46 kHz, stopband from 150 kHz at 192k) [ds-cs5361]; PCM1804 quad rate −3.9 dB at 0.5 fs
[ds-pcm1804]; PCM1865 and AK5578 similar short filters [ds-pcm1865, ds-ak5578]. The exceptions are AKM's flagship parts: the AK5394A keeps
its half-band shape at 192 kHz (passband 87.07, stopband 104.93 kHz) [ds-ak5394a], and the AK5397's sharp filter is still −6.0 dB at 95.97 kHz
[ds-ak5397]. A 192 kHz recording may thus hold
aliased modulator noise and input content between ~50 and 96 kHz (class (b), datasheet). This matters for
downsampling such files (a good SRC removes it) and for spectral forensics (the "hump" above 50-60 kHz in many
192k files is the ADC's shaped noise, see `spectral-forensics.md` §3), not for audibility.

## 6. Linear against minimum phase ADC decimators

The 1990s-2010 pro chips are linear phase with 34-63 samples of delay (0.8-1.4 ms at 44.1k) [ds-ak5394a, ds-cs5394,
ds-pcm4222]. Low-delay variants exist for live monitoring (PCM4222 GD 21, AK5397 short-delay 12.5, CS5396 option 10)
and true minimum-phase ones appear in AKM's AK5397 (GD 3.5) and ESS's ES9822PRO (default) [ds-ak5397, ds-es9822].
Consequences for the recording (derivations in `../04-phase-time-domain-apodizing/phase-and-minimum-phase.md` §6):
- A linear-phase decimator leaves a symmetric ring at the transition frequency (≈ 22 kHz at 44.1k) before and after
  every transient that has energy there; a minimum-phase one leaves only a post-ring of larger amplitude and a
  frequency-dependent delay in the top octave (180-520 µs more at 20 kHz than at LF for sharp 44.1k designs, dsp-04).
- An upsampler cannot undo a minimum-phase ADC's phase without knowing it, but could if it did (an all-pass phase
  equaliser, as for the analog filters in §7; same mathematics, computed there). The magnitude transition is common
  to both and cannot be undone beyond fs/2.
- Whether a minimum-phase ADC decimator is audible is not established in any source read here (dsp-05).

## 7. Studio converters and the analog era

**dCS 904 (manual for software 1.5x, June 2000)** [dcs904-manual]: four selectable linear-phase FIR anti-alias
filters "on most sample rates", affecting only 20 kHz upwards. The manual states the trade in so many words: FILT1
"the sharpest roll off, with no aliasing, but the worst energy smear"; higher numbers give "increasingly good energy
smear performance, and consequently have increasingly relaxed roll off", with more aliasing; the sharp filter's
ringing "can be up to 1 ms". dCS argues some aliasing "may not matter" to the ear above some frequency (class (c)).
This is the trade later sold as "apodizing" and "MQA", stated plainly by a converter maker in 2000.

**Pacific Microsonics Model Two (manual Rev. C, January 2002)** [pm-model-two]: the HDCD encoder's A/D modes use
"normal HDCD dynamic decimation filtering"; two fixed filters (FIXED_1, FIXED_2) exist, FIXED_1 to be used for
frequency-response testing and for re-digitising an HDCD-converted recording; the same choices apply to its
88.2→44.1 and 176.4→44.1 decimation modes. HDCD's "time domain encoding" is the switching between decimation filters,
signalled in the hidden LSB code so a decoder can apply a complementary interpolation filter; "time domain decoding
is automatic with HDCD decoder filtering and cannot be turned off" [pm-model-two, §"16-bit decoding"]. The filters
are not described in the manual, but the patent describes three types and the rule that switches them
(`legacy-and-lossy-sources.md` §4): a steep low-alias one, a duller compromise for quiet passages, and a short one with
"poor alias rejection" for transients. So a 44.1k file made through a Model Two at its default carries a
**signal-dependent** band edge, which no fixed "matched" filter can mirror (class (c) for the purpose; the shipped
coefficients are unpublished).

**Prism Sound ADA-8XR (manual, 2005) and Lavry AD122-96 MkIII (manual)** [prism-ada8xr, lavry-ad122]: neither
manual states its decimation filter's passband, stopband or phase. Prism's manual argues (class (c)) that the
benefit heard at higher rates comes from the "very sudden high-frequency roll-off" of off-the-shelf converter
filters, "significant ripple in the passband (and sometimes inadequate attenuation in the stop-band)" and "discrete
pre- and post-echo effects", and that "'no-compromise' filter designs (at traditional sample rates) which eliminate
these echoes" made the result "subjectively indistinguishable from the original analogue"; it cites Dunn, AES
preprint 4734 (1998), on 96 kHz anti-alias and anti-image filtering. Lavry's gives noise (−126 dB unweighted at
44.1/48 kHz) and THD+N only. The filters of the era's high-end studio converters thus remain unpublished.

**Sony PCM-1610/1630 and the first CD masters (1980s)** [sony-pcm1610]: the processor quantised with a 16-bit
successive-approximation converter after an analog anti-alias filter ("frequencies above half the sampling frequency
are cut off by an anti-aliasing filter"), at 44.056 or 44.1 kHz; specified frequency response 20 Hz-20 kHz
+0.5/−1.0 dB; optional emphasis ("an approximate 10 dB lift at around 20 kHz"). Forum and trade sources say the
filters were passive LC designs of 9 or more poles (Murata modules preferred) and that Apogee sold replacement
filters from the mid-1980s (class (d), [gearspace-1610, as-80s-phase]; the actual designs were not found).

**Computed: what such an analog filter does to phase, and what correcting it takes** [calc-aafphase,
`scripts/analog_aaf_phase.py` + `.out`]. Assumed designs (the real ones are unknown): a 9th-order elliptic with
0.1 dB ripple to 20.0 kHz and 80 dB stopband (E9), an 11th-order elliptic to 20.5 kHz (E11), a 7th-order Chebyshev
(C7) and a 9th-order Butterworth (B9).

| Model | 20 kHz gain | alias rejection at 24.1 kHz (folds to 20 kHz) | GD at 1 kHz | excess GD at 15 / 18 / 19 / 20 kHz | step overshoot |
|---|---|---|---|---|---|
| E9 @ 20.0 kHz | −0.10 dB | −55.7 dB | 44 µs | 35 / 81 / 117 / 262 µs | 20 % |
| E11 @ 20.5 kHz | −0.05 dB | −85.0 dB | 50 µs | 39 / 90 / 130 / 222 µs | 21 % |
| C7 @ 20.0 kHz | −0.10 dB | −16.1 dB | 44 µs | 14 / 27 / 40 / 66 µs | 18 % |
| B9 @ 21.0 kHz | −1.51 dB | −11.1 dB | 44 µs | 13 / 26 / 33 / 37 µs | 17 % |

An elliptic brickwall of the era delays 19-20 kHz by 120-260 µs more than 1 kHz: a dispersive "chirp" in the top
octave, with a 20 % step overshoot, all after the transient (causal). A phase-correcting FIR at 44.1 kHz (unit
magnitude, phase = minus the filter's excess phase, Kaiser-windowed, N taps) removes it if the model is exact:
group-delay spread over 0.1-19 kHz falls from 116 µs to 0.85 µs (N = 255), 0.05 µs (N = 1023); up to 19.9 kHz it
needs N ≈ 1023 (0.55 µs). The correction is fragile to the model: with the edge off by ±400 Hz the residual is
17-28 µs (a 4-7× improvement, not a cure), and applied to the wrong family (a Chebyshev or Butterworth recording) it
makes things worse (40 → 77 µs, 33 → 83 µs). The correction also turns the post-transient chirp into a symmetric
(pre- and post-) ring, as any linear-phase result must. Whether 100-250 µs of top-octave dispersion is audible is
dsp-05's question; the numbers say it is the largest phase error any 44.1k source is likely to carry.

## 8. History by era, and what an upsampler can infer

| Era | Typical converter | Band edge of a 44.1/48k file | Phase | Tell-tale in the file |
|---|---|---|---|---|
| 1977-1985 (Soundstream 50k, 3M 50k, Sony PCM-1600/1610/F1, Denon) | SAR or dual-slope ADC, analog anti-alias filter of 7-11 poles | 20-21 kHz, steep; sometimes 14-16 bit; emphasis common | dispersive top octave (100-260 µs, computed for assumed designs) | emphasis flag; steep cutoff a little above 20 kHz; asymmetric (post-only) ring on transients |
| 1985-1990 | same, better filters (Apogee replacements); first oversampling ADCs (AK5326 1988) | 20-21 kHz | mixed | as above |
| 1990-2010 | ΔΣ chips: Crystal CS53xx, AKM AK538x/539x, Burr-Brown PCM17xx/18xx; studio boxes (Apogee, Prism, dCS, Lavry, Pacific Microsonics) | half-band: −6 dB at 22.05 kHz, alias in 20.5-22.05 kHz | linear (some studio boxes selectable: dCS 4 filters, PM Model Two dynamic) | symmetric ring near 22 kHz; flat to ~20 kHz; possible HDCD code |
| 2000-today, high-rate capture | same chips at 88.2-192k, SRC to 44.1k in mastering | set by the SRC: −6 to −7 dB at 22.05 kHz with folding (Saracon, RX default, Pro Tools), empty above 21-21.5 kHz (SoX default, Logic) or steep and full (WaveLab, r8brain) | linear mostly | SRC fingerprint (see `downsampling-and-mastering-src.md`) |
| 2010-today, 44.1/48k capture | AKM AK55xx/AK5578, Cirrus CS53xx, TI PCM186x, ESS ES982x | −1.7 to −4 dB at fs/2, alias 18.5-22.05 kHz; ESS min phase default | linear or minimum | top band with partial alias; post-only ring for ESS default |
| DSD capture (1999-) | 1-bit / multi-bit ΔΣ at 64 fs | set by the DSD→PCM decimator in mastering | — | shaped noise above 20-25 kHz in high-rate PCM from DSD |

How much of this a player can actually detect from a file is the subject of `spectral-forensics.md` §5-6 and
`ideas-and-open-questions.md` (fingerprinting); a single file seldom tells its era with certainty, because mastering
EQ, limiting and SRC sit on top (the point Laako makes against 1980s phase-correction filters: "big question remains
what happened to the recording after initial A/D conversion" [as-80s-phase]).

## 9. Consequences for "perfect reconstruction" of a 44.1k file

- A long Nyquist-centred reconstruction filter (sinc-Ll) reproduces the file's 20-22.05 kHz band exactly: that band
  holds the music attenuated by the ADC transition **plus** an alias 21-24 dB below it at 21-21.5 kHz and 6.5-7.4 dB below at 21.5-22.05 kHz (half-band ADC, two real recordings, `spectral-forensics.md` §1) **plus** the ADC's own ring at
  the transition frequency. "Perfect" means perfect reproduction of that mixture (dsp-01 §4).
- An apodizing reconstruction (sinc-Mx at 21.02 kHz, or anything at 20-21 kHz) removes most of the mixed band and
  replaces the ADC's ring with its own (dsp-04 `apodizing.md` §2-4 computes when that is shorter).
- No linear filter can separate alias from signal in the same band; dsp-01 computed that a Wiener-optimal transition
  buys 0.5-0.7 dB. A nonlinear or model-based method (sparse, harmonic continuation) could in principle (dsp-13).
- An upsampler that knows the ADC filter can (a) equalise its in-band droop (≤ 0.5 dB at 21 kHz, mostly above
  20.5 kHz) and (b) undo a known phase (§7 computation); it cannot recover anything that the decimator removed or
  folded. This bounds every "matched filter" idea in `ideas-and-open-questions.md`.

## 10. Limits of this analysis

- The chip filters are Remez **models** meeting datasheet corners, not the chips' coefficients; real filters differ
  in transition shape (a datasheet gives two corners and a depth), so the alias numbers are good to a few dB.
- Datasheet values are vendor simulations (class (c)); no independent measurement of an ADC's decimator was found
  except through spectra of recordings (`spectral-forensics.md`).
- The analog-era models are assumptions; no published design of the Sony/Murata/Apogee filters was found.
- Which ADC made which recording is almost never published; this is the largest gap for any per-track policy.
