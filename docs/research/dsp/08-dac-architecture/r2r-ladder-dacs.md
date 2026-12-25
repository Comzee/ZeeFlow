# Ladder (R-2R, segmented, sign-magnitude) DACs: linearity, glitch, rate, and what our chain can do about them

**Summary.**
1. A binary ladder's static error is a fixed function of the code: with relative bit-weight errors e_k, the output is Σ b_k 2^k (1 + e_k). Untrimmed resistors at 10 ppm (σ) give about −108 dB THD+N re full scale in band, at 100 ppm about −88 dB, *independent of signal level* in offset binary (computed here). Sign-magnitude coding (PCM1704, and the claimed coding of several discrete designs) makes the error scale with the signal: −147 dB at −60 dBFS where offset binary stays at −88 dB.
2. Ordinary noise shaping does nothing for this static error (the shaper does not know about it): NS3 at 705.6k gives the same −108 dB as flat TPDF on a 10 ppm ladder (computed here).
3. A noise shaper that knows the ladder's real bit weights moves the static error out of band: −207 dB with exact knowledge, −147 to −173 dB with weights known to 0.1 ppm, −127 to −133 dB at 1 ppm, from −88/−108 dB untreated (computed here, `scripts/known_level_shaping.out`). The ~24 weights are measurable through the DAC's own output with a lock-in on major-carry steps. The principle is published (Arias & Kiss 2005) and tested on a real 16-bit ladder DAC, where it gained 12 dB at 99 Hz but 3 dB at 999 Hz (Eielsen and Fleming 2017). It needs a correct model: one weight per bit makes quiet signals worse on that DAC's published levels (§5). Applying it to a NOS audio ladder is worth building only if that ladder has a large static error; the R26's data suggest a modest one (§6).
4. Glitch has two parts with opposite rate laws. A signed timing skew per bit (the classic major-carry glitch) is a first difference of a code function: its in-band error does not depend on the update rate. An unsigned per-toggle injection (charge injection, supply and reference bounce) is not shaped and grows with toggles per second: +15 dB from 44.1k to 705.6k, +21 dB to 1.536M for equal-size switches (computed here). A high-order shaper's ultrasonic noise makes the unsigned part worse in an offset-binary ladder (MSB toggles at every mid-scale crossing): +26 dB (−132 → −106 dB) with a −60 dBFS 200-350 kHz band, while sign-magnitude stays near −171 dB (computed here). That band is a stress case. Large ultrasonic noise can also dither a bad mid-scale step (§4b).
5. Static mismatch is rate independent only for low-frequency content: per-sample nonlinearity aliases its harmonics, so for a 19 kHz tone 705.6k gives 20-26 dB less in-band mismatch distortion than 48k NOS (computed here). The R26's large treble error at 48k NOS is *not* an example of this: it is dynamic (§3). Our Gustard R26 measures 95-96 dB SINAD at full scale but 116-117 dB dynamic range [l7-r26]: its error falls with level, so item 3 could win about 23 dB at full scale and nothing at low level (`gustard-r26-evidence.md`).

## Contents
1. The ladder as a weighted sum: definitions, INL/DNL, matching (pointer to the [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md))
2. Coding: offset binary, sign-magnitude, segmentation, and what the error looks like
3. Static mismatch: simulation, and why noise shaping alone cannot help
4. Glitch and per-transition errors: two models with opposite rate laws
4b. The practitioners' rule: fewer bits and a high-order shaper
5. Known-level (mismatch-aware) noise shaping: the idea, the numbers, the measurement it needs
6. Commercial discrete ladders: what is published, what is measured
7. What this means for 705.6k/768k into a ladder
8. Limits and open questions

---

## 1. The ladder as a weighted sum

An N-bit binary ladder (R-2R voltage or current mode, or binary-weighted currents) produces

```
y(c) = Σ_{k=0}^{N-1} b_k(c) · 2^k · Δ · (1 + e_k)  −  offset,         b_k(c) ∈ {0,1} the bits of the code
INL(c) = y(c)/Δ − c (after a best-fit gain and offset);   DNL(c) = y(c+1) − y(c) − Δ  (in LSB)
```

with Δ the nominal LSB and e_k the relative error of bit k's weight (resistor ratio error, switch on-resistance,
reference loading). The worst DNL is at the major carry (0111…1 → 1000…0): DNL ≈ e_{N−1}·2^{N−1} − Σ_{k<N−1} e_k 2^k.
The [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md) gives the matching needed for |DNL| ≤ ½ LSB at mid-scale (15 ppm at 16 bits,
0.95 ppm at 20, 0.06 ppm at 24) and the bits that 1000/100/10/1 ppm resistors support (10, 13.3, 16.6, 19.9). Those
are worst-case DNL limits; the in-band *distortion* that a mismatch produces on music is the more useful figure and is
computed in §3.

The ladder's superposition model above assumes each bit's contribution is independent of the others. In an R-2R
network with ideal switches and an ideal virtual-ground load this holds exactly; finite switch resistance, the
I/V stage's input impedance and self-heating break it slightly (established circuit theory; magnitude product
specific, unverified for any audio product).

## 2. Coding

- **Offset binary (OB) / two's complement**: one ladder; mid-scale is the major carry, so a quiet signal crosses the
  worst transition at every zero crossing and its error does not shrink with level.
- **Sign-magnitude (SM)**: two ladders (or one ladder and a sign switch) step "away from zero with small steps in
  both directions"; PCM1704: "avoids any glitching or large linearity errors, and provides an absolute current output",
  "true 24-bit resolution can be realized around the critical bipolar zero point" [ds-pcm1704]. PCM63 "Colinear" and
  PCM1702 are earlier forms ("No Glitch Around Zero") [ds-pcm63; ds-pcm1702]. Cost: two ladders whose gains must
  match, or the zero crossing gets a gain step (crossover distortion of the even kind). Soekris sells discrete ladders of
  this kind for audio, "dual R-2R networks, one for the positive signals and one for the negative signals" [soekris-sm]
  (vendor claim).
- **Segmented**: the top M bits are thermometer-decoded into 2^M − 1 equal elements (AD5791: six MSBs into 63
  segments plus a 14-bit R-2R [ds-ad5791]; TI's advanced segment: six upper bits as ICOB [ds-pcm1792a]). Segments make
  the major-carry step a single element switching, which cuts DNL and glitch, and they create *redundancy*: a code can
  be made from different subsets of equal segments, which is what dynamic element matching needs
  (`multibit-delta-sigma-and-dem.md`).

## 3. Static mismatch (computed here, `scripts/ladder_sim.out` A and B)

24-bit ladder, 997 Hz at 705.6k with 24-bit TPDF, Gaussian weight errors σ_w, in-band THD+N re full scale. "trim 8"
means the top 8 bits trimmed to 0.05 ppm (a laser-trimmed or compensated top section). One random draw per row, so
±2-3 dB between draws.

| σ_w | trim | OB −1 dBFS | OB −20 | OB −60 | SM −1 | SM −20 | SM −60 |
|---|---|---|---|---|---|---|---|
| 100 ppm | none | −87.6 | −88.0 | −88.1 | −88.7 | −109.7 | −147.4 |
| 100 ppm | top 8 | −136.9 | −138.4 | −135.1 | −143.3 | −144.4 | −145.0 |
| 30 ppm | none | −97.9 | −112.2 | −112.2 | −103.8 | −116.7 | −150.6 |
| 10 ppm | none | −114.9 | −123.2 | −123.1 | −112.7 | −124.9 | −153.8 |
| 10 ppm | top 8 | −147.1 | −149.9 | −147.1 | −153.4 | −153.6 | −153.2 |
| 1 ppm | none | −119.6 | −121.9 | −121.9 | −130.6 | −149.0 | −153.9 |
| ideal | | −154.0 (24-bit TPDF floor) | | | | | |

Reading: (i) in OB the error is a constant floor in dB re FS, so THD+N *relative to the signal* worsens 1 dB per dB
of level, which is what NOS-ladder measurements show as the "R2R sawtooth" of SINAD vs level (GoldenSound on
Denafrips, `discrete-and-fpga-dac-designs.md`); (ii) SM makes the floor fall with level; (iii) trimming or
compensating the top 8 bits recovers 40-50 dB: almost all the damage is in the upper bits, which is why PCM1704 is
laser trimmed and Holo adds a compensation ladder. A rough analytic check: with bits half-on at random, the
error variance is σ_w²·4^N/12 against a full-scale sine power 4^N/8, i.e. (2/3)σ_w² → −81.8 dB total for 100 ppm,
of which the signal-correlated part (upper bits) lands in band as harmonics (derivation, (e)).

**Ultrasonic shaped noise does not aggravate static INL** in this model: adding a −90, −75 or −60 dBFS noise band at
200-350 kHz to a −20 dBFS tone leaves the in-band THD+N at −95.8 / −116.4 / −130.5 dB for σ = 100/10/1 ppm
(`ladder_sim.out` B). The noise spreads the code over more of the error function but the error function is already
noise-like below the top bits.

**Rate independence holds only for low-frequency content.** A static nonlinearity acts on the *samples*, so its
harmonics are discrete-time and alias. At 48k NOS the harmonics of a 19 kHz tone fold into the band (38k → 10k,
57k → 9k, …); at 705.6k they stay between 38 and ~350 kHz. Same ladder, −1 dBFS (computed here,
`scripts/hf_tone_aliasing.out`):

| σ_w | Tone | 48k NOS | 705.6k |
|---|---|---|---|
| 10 ppm | 1 kHz | −112.5 dB | −113.2 |
| 10 ppm | 19 kHz | −114.0 | **−139.6** |
| 100 ppm | 1 kHz | −90.6 | −91.8 |
| 100 ppm | 19 kHz | −90.5 | **−110.2** |

So a high update rate removes 20-26 dB of static-mismatch distortion for treble content, and the same folding argument
applies to every nonlinearity that acts per sample (slew, glitch, injection).

**Measured examples, and one that is not.** In NOS at 48k a good ladder keeps a 20 kHz tone near −100 dB: the Holo Spring 3 and a second
ladder in the same laboratory do [l7-spring3; l7-osnos]. The Gustard R26 gives −55 dB, with folded lines at 4, 8, 12 and 16 kHz up to
−58 dBrA that its oversampling mode removes [l7-r26]. The folding is as described here, but the size is not static mismatch: a
fixed code error is at most about 5 dB worse at 20 kHz than at 1 kHz, and the R26 is 36 dB worse. Its excess is dynamic
(`gustard-r26-evidence.md` §2). A high rate keeps such lines out of band whatever their cause.

**The constant error of offset binary is measured too.** HiFiMan's HM901R and EF400 show it: a −100 dBFS tone comes out 13 to 16.5 dB too loud, and
one mid-scale step of 56 to 89 ppm explains that, the harmonics and the 94-96 dB dynamic range (`gustard-r26-evidence.md` §2). It is
the 100 ppm row above in a real product.

**Noise shaping alone does not help** (computed here, `scripts/known_level_shaping.out`, columns TPDF and
NS3-nominal): a 3rd-order shaper with nominal levels gives exactly the TPDF result on a mismatched ladder (−108.0 dB at
10 ppm, −87.2 dB at 100 ppm), because the INL is added after the loop.

## 4. Glitch and per-transition errors

Mechanisms (Analog Devices' tutorials MT-014/015/016, read in full [adi-mt014; adi-mt015; adi-mt016]; TI's notes via
the [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md)): a skew glitch arises when switches do not change "instantaneously and simultaneously"; charge-coupled
glitch grows with the voltage swing on the switches; current-mode R-2R ladders have "a larger switching glitch than voltage
mode since the switches connect directly to the output line(s)"; a thermometer (string) section switches only two
elements per step, so its glitch "is not code-dependent … the frequency content of the glitch is at the DAC update rate
and its harmonics—not at the harmonics of the fundamental", which is why segmented MSBs are used in low-distortion DACs;
code-dependent settling is inter-symbol interference, cured by returning the output to zero between samples. Two
models follow (computed here, `scripts/glitch_models.out`, `scripts/ladder_sim.out` C):

**(1) Signed skew.** Bit k switches τ_k late. The error area of transition n is Σ_k (b_k[n] − b_k[n−1])·w_k·τ_k
= z[n] − z[n−1] with z[n] = Σ_k b_k[n] w_k τ_k. So the error sequence is the first difference of a fixed (nonlinear)
function of the code. As an equivalent amplitude (area × fs) its in-band spectrum is
|1 − e^{−j2πf/fs}|·fs·Z(f) ≈ 2πf·Z(f) for f ≪ fs: the fs cancels. Result: in-band error independent of the update
rate (derivation, (e)). Simulation, 100 ps rms skew, OB ladder, −1 dBFS
997 Hz: −116.1 dB (44.1k), −116.4 (176.4k), −116.4 (705.6k), −116.4 (1.536M); SM −120.5 to −120.6. At −60 dBFS the SM
ladder's skew error falls to −176 dB while OB stays at −125.5 dB.

**(2) Unsigned injection.** Each toggle of bit k injects area q_k whatever its direction (charge injection, supply or
reference bounce). The error Σ_k |b_k[n] − b_k[n−1]|·q_k is not a difference, so it is not shaped, and it scales with
toggles per second. With equal q for all switches (a bus of identical switches): −143.0 dB (44.1k), −137.0 (176.4k),
−128.0 (705.6k), −122.1 (1.536M) for OB at −1 dBFS: **+15 dB from 44.1k to 705.6k, +21 dB to 1.536M**, close to
10·log10 of the toggle rate (4.8·10^5 → 6.3·10^6 → 1.3·10^7 toggles/s). With q_k ∝ w_k (switch size scaled with bit
weight) the upper bits dominate and they toggle with the *signal*, not the clock: −132.4 → −130.3 → −129.8 dB, nearly
rate independent.

**Shaped noise and injection.** A −60 dBFS 200-350 kHz band on a −60 dBFS tone at 705.6k:

| Model | OB, no noise | OB, + −60 dBFS band | SM, no noise | SM, + band |
|---|---|---|---|---|
| signed skew 100 ps | −125.5 | −129.5 | −175.8 | −179.1 |
| injection ∝ weight | −132.0 | **−106.2** | −189.8 | −171.0 |
| injection equal | −128.2 | −118.5 | −129.2 | −122.6 |
| toggles/s | 3.1·10^6 | 7.6·10^6 | 3.0·10^6 | 6.6·10^6 |

The absolute levels depend on the assumed q and τ (10 ps·weight, 4096 LSB·ns, 100 ps), which are illustrative, not
measured; the *differences* are the result: ultrasonic noise as large as −60 dBFS multiplies the MSB traffic of an offset-binary
ladder and raises weight-scaled injection by ~26 dB; a sign-magnitude ladder is far less exposed. The band is a
stress case; figures for a fifth-order shaper are in §4b. This gives a
concrete, measurable reason behind the [engineering page on noise shaping](../../engineering/noise-shaping.md)'s caution about high-N shapers into a NOS ladder
("It exercises the ladder") and says which ladders it applies to.

**Scale.** AD5791 (a precision segmented ladder, not audio): midscale glitch 1.4-3.1 nV·s, MSB-segment glitch 1.9-9.1
nV·s, digital feedthrough 0.4 nV·s [ds-ad5791]. A 2 nV·s event per sample at 705.6k is an average error of
1.4 mV if every event had the same sign (it does not; the point is the scale): equal to about −63 dB re a 2 V rms full
scale before the signal structure and in-band fraction are taken into account. Glitch energy of audio ladders is
not published ([still to read](../still-to-read.md)).

## 4b. The practitioners' rule: fewer bits and a high-order shaper (and why it can work)

GoldenSound's HQPlayer guide (b/d: a measurer's practice, graphs not published with it): for NOS R2R DACs, "setting
the noise shaping and bit depth correctly, you can actually measurably improve the linearity of the DAC beyond stock
performance", with the rule "a DAC with 96dB SINAD should be set to 16 bit", and LNS15 recommended [goldensound-hqpguide].
HQPlayer's author gives the same advice for the Holo May: "set DAC Bits to 20 and use LNS15, NS9 or NS5", at
1.4/1.5 MHz [roon-jussi2022]. For the R26 (95-96 dB SINAD) the rule gives 16 bits.

**First test.** (Computed here, `scripts/wordlength_on_ladder.out`; 24-bit offset-binary ladder,
705.6k, 997 Hz; the shaper is the binomial (1−z⁻¹)⁵, called NS5 here, standing in for any high-order shaper: a quieter
one does less of what the 16-bit rows show; "lvl" = error of the tone's level, the linearity test;
one random draw of weight errors per σ, so the −90 dBFS numbers depend on that draw's mid-scale step):

| Level | Output | σ 100 ppm: in-band error | lvl | σ 10 ppm: error | lvl | injection model |
|---|---|---|---|---|---|---|
| −1 dBFS | 24-bit TPDF | −89.6 dB | 0.00 | −105.9 | 0.00 | −130.3 |
| −1 dBFS | 16-bit NS5 | −89.6 | 0.00 | −105.9 | 0.00 | −130.3 |
| −60 dBFS | 24-bit TPDF | −98.2 | −0.24 | −108.3 | +0.07 | −131.9 |
| −60 dBFS | 16-bit NS5 | **−102.3** | −0.23 | **−112.3** | +0.07 | −106.5 |
| −90 dBFS | 24-bit TPDF | −98.2 | **−16.61** | −108.3 | +2.06 | −131.9 |
| −90 dBFS | 24-bit NS5 | −98.3 | −16.59 | −108.4 | +2.06 | −117.3 |
| −90 dBFS | 20-bit NS5 | −106.1 | −11.38 | −116.2 | +1.79 | −105.0 |
| −90 dBFS | 16-bit NS5 | **−109.8** | **−0.60** | **−119.8** | +0.18 | −115.6 |

Mechanism (e): an offset-binary ladder's mid-scale step is wrong by about σ·2^23 LSB (840 LSB at 100 ppm), larger than
a −90 dBFS signal (265 LSB peak), so a quiet signal is grossly distorted and its level is wrong (−16.6 dB here). A
16-bit high-order shaper produces ultrasonic noise thousands of 24-bit LSB wide; it sweeps the code across the bad
step many times per audio cycle and averages it out (large-amplitude dither linearises DNL), so the low-level error
falls 4-11 dB and the level error almost vanishes. At 24 bits the same shaper's noise is far too small to do this.
So the rule has a sound mechanism, and its benefit is at low levels, where the ladder is worst. Its cost is the one
in §4: more toggles of higher bits (the injection column, illustrative scale). Which side
wins on a real DAC depends on the ratio of its static DNL to its injection, which only measurement gives (E5). The
known-level shaper (§5) removes the same mid-scale error without the large noise, and the two combine.

**The theory is published.** Large high-frequency dither smooths element mismatch when it is wide enough to span the
bad step, with more than 10 dB of SINAD gained on a 16-bit converter in hardware [eielsen2017]. It reduces glitch error
too, but a small dither can make glitches worse [eielsen2020].

**Second test, over many ladders** (computed here, `scripts/shaper_on_ladder.out`; medians over 12 random ladders per
column, so no longer one lucky or unlucky draw; in-band error in dBFS / size of the level error in dB):

| Level | Output | Offset binary, 100 ppm | Offset binary, 10 ppm | Sign-magnitude, 100 ppm |
|---|---|---|---|---|
| −60 dBFS | 24-bit TPDF | −89.9 / 0.63 | −110.0 / 0.06 | −145.8 / 0.00 |
| −60 dBFS | 16-bit NS5 | −94.1 / 0.61 | −114.1 / 0.06 | −151.1 / 0.00 |
| −90 dBFS | 24-bit TPDF | −89.9 / 7.55 | −110.0 / 1.94 | −154.1 / 0.00 |
| −90 dBFS | 24-bit NS5 | −90.1 / 7.55 | −110.1 / 1.94 | −177.1 / 0.00 |
| −90 dBFS | 20-bit NS5 | −97.8 / 6.79 | −117.9 / 1.66 | −184.1 / 0.00 |
| −90 dBFS | 16-bit NS5 | −101.4 / 1.66 | −121.5 / 0.15 | −165.3 / 0.00 |

Reading: (i) at 24 bits the shaper does nothing for an offset-binary ladder; (ii) at 16 bits it lowers the error
by 11 dB at −90 dBFS and by 4 dB at −60 dBFS; (iii) the level error is repaired only as far as the noise spans the
mid-scale step, so a quieter shaper repairs less; (iv) a sign-magnitude ladder has no level error to repair. The price in the injection
model (−60 dBFS tone) is 26 dB, from −132.0 to −106.4 dBFS. The R26's data show no large
mid-scale step (§6), so on present evidence 16 bits would not help it.

**The DC-offset trick (Philips, 1980s).** Philips' SAA7220P/B filter "added a small value to each digital word before
sending it to the TDA1541A", moving the major transition "from zero to roughly −63 dB" (Stereophile's account, via
[headphonesty-siau], secondary; John Siau of Benchmark cites it as a way ladder designers improve figures). In the same
model (`scripts/wordlength_on_ladder.out`, row "24b+offs"): with a −63 dBFS offset the −90 dBFS tone becomes perfect
(−153.7 dB, level error 0.00 dB, the 24-bit floor), because a signal below the offset never crosses the main carry; at
−60 dBFS it is 3 dB worse than without (−95.4 vs −98.2 dB), and full scale is unchanged; no extra toggles. It costs a DC
offset of 0.07 % of full scale at the output (about 5 mV on the R26's 5 V rms XLR output), which a DC-coupled amplifier
would pass to the speakers multiplied by its gain: a smaller offset moves the protected region lower, and our
amplifier coupling must be known before trying it. Useful only for offset-binary ladders.

## 5. Known-level (mismatch-aware) noise shaping

**Prior art (found on a second search pass; the idea is not new).** The principle is published for multibit
delta-sigma DACs: Arias, Kiss et al., "Nonlinearity correction for multibit ΔΣ DACs", IEEE TCAS-I 52(6):1033, June
2005 [arias2005] (abstract and citations only, paper not reached), and the matching patent application: "The integral
nonlinearity (INL) error of the multibit ADAC is estimated (on line or off line) by a low-resolution calibration ADC
(CADC) and stored in a random-access memory (RAM) table. The INL values are then used to compensate for the ADAC's
distortion in the digital domain … for error-feedback modulators … the correction only needs a digital summation"
[us20080150773]. That is exactly the loop used here, there on a 5-bit unit-element DAC with DWA. Related: measured-level
RAM correction of the internal DAC of ΔΣ ADCs (Sarhang-Nejad and Temes 1993; Kiss et al. 2001 [kiss2001]) and
pre-distortion codes for mismatched DACs with redundancy (Oko-Odion et al. 2025 [okoodion2025]). 
**Tested on a real ladder (added after the examination, from topic 06).** Eielsen and Fleming ran this loop on a
commercial 16-bit ladder DAC (LTC2641, top four bits segmented) with its own 65,536 levels measured by multimeter, at
1 MS/s. SINAD rose from 93.9 to 105.8 dBc at 99 Hz but only from 93.7 to 97.0 dBc at 999 Hz [eielsen-rsi2017, Table I].
A second DAC adding the measured correction stopped at the same 97.0, so what was left at 999 Hz is error that static
levels do not describe. The demonstrated gain at 1 kHz is therefore about 3 dB, not 12.

**Shown on hardware with an induced error.** Adhikari, van der Rots, Leth and Eielsen put the known levels inside a
moving-horizon quantiser and measured a 16-bit converter used as an 8-bit one: SINAD 62.7 dB with plain dithered
quantising, 41.5 dB with a nonlinearity *added on purpose*, 47.1 dB with the optimal quantiser that ignores it, and
67.0 dB with the one that knows it [adhikari2024]. The rate was 1 MHz and the tone 1 kHz. They show the ordinary noise
shaper with known levels only in simulation, where it equals the optimal quantiser with horizon 1. Their 2025 paper adds
that, with an optimal noise filter, longer horizons gain little; it is simulation only [adhikari2025]. So a plain shaper
is the right form for us.

**One coefficient per bit is published too, and so is finding the weights while the signal runs.** Gagnon's thesis (2009, first
paper 2007) does both, for the 5-bit binary-weighted feedback DAC inside a delta-sigma *ADC* [gagnon2009, ch. 4-6, 8-9]:
- **What it corrects.** Static bit weights only, assumed to add up. The ADC's digital output is recomputed as Σ C_i·bit_i, so the
  numbers match what the DAC really did. The DAC's own analog output is not improved. Dynamic errors are left as future work.
- **How it finds the weights.** The noise shaper gets one extra notch outside the signal band. Wrong weights fill that notch with
  folded noise, so each C_i is moved until the noise there is lowest. No test signal and no separate measurement is needed.
- **Accuracy.** Steps of 2^-8 of the smallest bit, 126 ppm of full scale, for a 74 dB target. Our working figure is 1 ppm.
- **Measured** (0.13 µm chip, 1 MHz clock, oversampling 14): peak SNR 57.3 to 64.5 dB, and 47.2 to 62.7 dB with 1 % errors switched in on
  purpose. The best coefficients possible gave 65.6 and 64.8 dB. The correction ran in Matlab on the chip's output, not on the chip.
- **Simulated:** 47.1 to 73.9 dB with 1 % errors, after about 92 million samples; with 5 % errors it stuck 5.8 dB short.

**It cannot run on an external ladder without a sensor.** It works because the ADC loop digitises the DAC's analog output. Our
shaper's loop is closed in the digital domain and contains only the *assumed* weights: the ladder's real error never comes back, so
no quiet band in our own data can show it. With an ADC on the output the idea does carry over, but then topic 14's fit
(`../14-measurement-and-experiments/measuring-the-ladder.md` §4) is the better tool: it knows the codes and solves for all weights at once instead of
searching by noise power, and it can test other structures than one weight per bit (e/f).

Kennedy shows that N output measurements give all N weights of a linear ladder, and more
of them improve the estimate [kennedy2000].

**Bit errors need not add up.** Our plan of ~24 weights assumes that each bit adds the same amount whatever the other
bits are. On the published measured levels of Eielsen's 16-bit DAC that fails (computed here,
`scripts/bit_additivity_check.out`; what follows from it for a shaper is in `../06-dither-noise-shaping/known-level-shaper.md` §5):

| What the shaper feeds back | Model error, rms (channel 1 / 2) | N+D at −60 dBFS | N+D at −1 dBFS |
|---|---|---|---|
| the code (plain shaper) | 0.51 / 0.56 LSB | −115.1 / −120.8 dBFS | −94.3 / −93.5 |
| one weight per bit | 0.38 / 0.45 | **−100.2 / −99.9** | −97.2 / −95.6 |
| 15 top segments + 12 weights | 0.11 / 0.13 | −115.6 / −114.3 | −114.6 / −113.0 |
| the full table (ideal, not achievable) | 0 | −159.1 / −159.5 | −157.6 / −156.9 |

One weight per bit is 15 to 21 dB *worse* than a plain shaper on a quiet signal, because the model's error reaches the
output unshaped. The direct test shows it at once: the step of each of the top four bits changes by 0.4 to 0.8 LSB rms
with the setting of the other bits, as much as or more than its mean error. This DAC's top is segmented, so its failure
does not prove that a pure binary ladder fails too; it proves that additivity must be measured first (E4, step 1).
Gagnon's chip is a pure binary DAC on which one weight per bit did work, but only down to about 65 dB, and its output returns
to zero every clock, which hides code-to-code transitions. It says nothing about 1 ppm.

**What is left for our chain** is engineering, not a new principle: 20-24 bits instead of 16, a model that fits the
ladder's real structure, its parameters measured through the DAC's analog output, 705.6/768k in real time, and proof that the
DAC has a static error worth removing. We found no publication of that combination; that is "not found", not "novel".

**The idea as applied here (principle from [arias2005; us20080150773]; applied without redundancy, by knowledge instead
of by scrambling).** Measure the ladder's ~24 bit-weight
errors once. In the noise shaper, quantise each sample to the code whose *actual* output level is nearest the target
and feed back e = L_actual(c) − v instead of c − v. The loop then treats the ladder's INL as quantisation error and
shapes it out of band. It works with a binary ladder that has no redundancy at all (DEM cannot: Galton's segmented DEM
needs equal-weight groups [galton2010]); it needs the DAC to convert our codes exactly (true NOS, no internal DSP,
volume or interpolation, which rules out the Denafrips units GoldenSound measured, `discrete-and-fpga-dac-designs.md`).

**Simulation (computed here, `scripts/known_level_shaping.out`).** 24-bit OB ladder, untrimmed, 705.6k, NTF (1−z⁻¹)³,
TPDF in the loop, 997 Hz, in-band THD+N re full scale:

| σ_w | Level | Ideal ladder | Real ladder, TPDF | NS3 nominal | NS3 known, exact | known ±0.1 ppm | known ±1 ppm |
|---|---|---|---|---|---|---|---|
| 10 ppm | −1 dBFS | −153.9 | −108.0 | −108.0 | −207.2 | −156.8 | −132.2 |
| 10 ppm | −20 | −153.7 | −109.4 | −109.4 | −207.0 | −146.9 | −129.5 |
| 10 ppm | −60 | −153.9 | −109.3 | −109.3 | −207.7 | −172.6 | −129.9 |
| 100 ppm | −1 | −153.8 | −87.2 | −87.2 | −195.0 | −147.1 | −127.1 |
| 100 ppm | −20 | −153.9 | −89.2 | −89.2 | −185.8 | −152.0 | −127.8 |
| 100 ppm | −60 | −154.0 | −88.9 | −88.9 | −169.3 | −151.0 | −133.6 |

(The −207 dB "exact" column is below the flat 24-bit floor because the 3rd-order shaper also shapes the 24-bit
quantisation; "±x ppm" is a Gaussian error of that size on every weight's knowledge.) The residual is set entirely by
how well the weights are known: 1 ppm knowledge gives +20 to +45 dB over the untreated ladder, 0.1 ppm +40 to +60 dB.

**What the measurement needs (derivation, (e)).** Knowledge to δ (relative) on bit k means an absolute error of
2^k·δ LSB; for the MSB at δ = 0.1 ppm that is 0.84 LSB. So each major-carry step (code 2^k − 1 → 2^k) must be measured
to better than about one LSB. With a 2.9 V rms single-ended full scale the 24-bit LSB is 2·4.1/2^24 ≈ 0.49 µV. Method:
play a square wave alternating between codes c and c+1 at a carry (and, as reference, at a non-carry code) at ~1 kHz,
record the analog output with any good ADC, and lock-in detect the fundamental. An audio ADC with ~10 nV/√Hz input
noise integrated for 10 s (equivalent noise bandwidth ~0.05 Hz) resolves ~2 nV, i.e. 0.005 LSB. That input noise is
optimistic: a 120 dB converter with a 4 V rms range has about 28 nV/√Hz, so ~6 nV or 0.013 LSB. Both leave ample margin
for white noise; drift and 1/f noise, not modelled here, will set the real limit. 24 carries × 10 s is four minutes. The ratio carry-step/normal-step cancels the ADC's gain. Unknowns that the measurement must check:
superposition (measure a few carries with different higher bits set), drift with temperature (repeat after warm-up
and under load), and whether the DAC passes codes untouched (bit-exact NOS). Experiment E4 in
`experiments-for-our-chain.md`.

**Limits.** The table above and the four minutes assume one weight per bit; a ladder that fails E4's first step needs more
parameters or cannot be corrected this way. The method corrects only *static* errors that the model describes. Glitch, settling and injection are dynamic and not in the
model; a well-compensated ladder (Holo May: H2 and H3 at −120 dB at full scale, linearity error negligible to below −120
dBFS [stereophile-may]) leaves less to gain than a cheap untrimmed one.

## 6. Commercial discrete ladders: what is published and what is measured

Details, vendor by vendor, with the evidence class of each claim: `discrete-and-fpga-dac-designs.md`. The facts that
matter for a 705.6k feed:
- **Holo Audio (Spring, May)**: discrete R-2R driven by an FPGA, plus an "additional R2R resistor network … that
  compensates the main R2R ladder" (vendor claim, via review/retailer [holo-claims]). Stereophile measured the May in NOS
  as a true zero-order hold (square impulse, mirrored images, nulls at 44.1/88.2k), USB input to 1536 kHz, resolution
  "more than 22 bits", H2/H3 at −120 dB, 19+20 kHz IMD at −114 dB [stereophile-may] (measured, (b)).
- **Denafrips (Ares II, Terminator Plus)**: GoldenSound measured "NOS" to be linear interpolation (Ares II: "at
  768khz/705.6khz"; Terminator Plus: 8 steps per input sample, i.e. the ladders run at 352.8/384k although 1.536 MHz is
  advertised), heavy internal DSP that disturbs linearity and multitone tests, and an "R2R sawtooth" of SINAD near
  −40 dBFS [goldensound-ares2; goldensound-tplus] (measured, (b), by one reviewer).
- **Schiit multibit**: AD5791-class 20-bit precision DACs behind a "closed-form" filter at 352.8/384 kHz (vendor claim
  [schiit-ygg]); GoldenSound reports a spur at 192 kHz on the Yggdrasil, implying a lower internal rate (secondary).

- **Gustard DAC-R26** (our speaker DAC, fed 705.6/768k over I2S-HDMI): custom balanced discrete ladders with
  a CPLD/FPGA, discrete output stage (teardown, [soundnews-r26]). Measured [l7-r26]: SINAD 95-96 dB at 1 kHz full scale
  (≈ 15.7 effective bits), linear within 0.1 dB to about −85 dBFS and +0.5 dB at −103 dBFS, and an AES17 dynamic range of
  116.1/116.7 dB. **Corrected in the examination:** an earlier version called it a 100-ppm-class offset-binary ladder. By
  §3's table such a ladder would show −88 dBFS of error on a −60 dBFS tone, and the R26 shows −116 dBFS or less. So it is
  sign-magnitude, segmented, or trimmed at the top; which one is unpublished (`gustard-r26-evidence.md` §2). NOS is a true zero-order hold at 48k with
  a gentle analog roll-off, −3 dB near 92 kHz; its DSD-direct path measured 68 dB SINAD.

## 7. What this means for 705.6k/768k into a ladder (judgement, (f), from §3-5)
1. Static INL is rate independent for low-frequency content and not touched by ordinary noise shaping; it is the
   target of §5. For treble content a high rate keeps its harmonics out of band (§3, −20 to −26 dB at 19 kHz). On the R26 the
   larger treble error is dynamic; the high rate moves that out of band as well, but §5 cannot correct it.
2. Signed skew glitch is rate independent; unsigned injection grows ~3 dB per doubling. Between 705.6k and 1.536M the
   waveform gains (`zoh-nos-mathematics.md` §9) are already tiny, so a ladder's injection term is the reason not to go
   above 705.6/768k unless measured otherwise.
3. High-order shaping into an offset-binary ladder is a trade, not a rule either way: at a reduced word length its
   ultrasonic noise can dither a bad mid-scale step (§4b), and it multiplies higher-bit toggles (§4). For a
   sign-magnitude ladder there is little to gain. Which coding a DAC uses can be inferred from the SINAD-vs-level curve (OB: flat
   floor in dB re FS; SM: floor falling with level).
4. The useful word length is set by the ladder's noise and linearity (Holo May: ~22 bits by Stereophile's −90 dBFS test;
   Gustard R26: 116-117 dB dynamic range, about 19 bits [l7-r26]); a high-order shaper at 24 bits does nothing for
   the ladder, because its noise is too small to dither a step (§4b).
5. On the R26 known-level shaping (§5) has a bounded gain: from about −95 dB at full scale to its analog floor near
   −116 dB at best, and nothing at low level. Whether even that error is static is unknown (E4).
6. The best rate is not known. The R26's treble error at 48k should shrink with smaller steps, and 352.8k already makes a 20 kHz tone's steps 14.7 dB smaller than 48k does, 705.6k 20.7 dB (e).
   A per-update error grows with the rate, as one bench found on a Holo Cyan 2 at 1 kHz (`measured-evidence-external-oversampling.md` §3). Only E1 can weigh the two.
7. No measurement or mechanism was found that ties a filter's phase or steepness to a ladder. The ladder sees codes and transitions: phase type changes neither the update rate nor the
   ultrasonic content (it can change the peak level), and steepness changes only what is left at 22-26 kHz. Ladder owners' preferences point both ways
   ([listeners and filters](../05-psychoacoustics-audibility/listeners-and-filters.md) §2).

## 8. Limits and open questions
- No audio ladder vendor publishes glitch energy, settling or per-bit matching; all rate-dependence conclusions here are
  model results that need the measurements in `experiments-for-our-chain.md` (E1-E4).
- The known-level shaper assumes the codes reach the ladder unchanged and that 24 weights describe it. The second
  is false for the one real converter whose levels are public (§5); both must be verified on our DAC.
- References for DEM theory, which is the principled alternative where redundancy exists: `multibit-delta-sigma-and-dem.md`.
