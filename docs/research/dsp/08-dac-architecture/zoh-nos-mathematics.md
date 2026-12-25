# Zero-order hold, settling and slew: the mathematics of a NOS DAC fed at 44.1k to 1.536M

**Summary.**
1. A NOS ladder is a zero-order hold at its update rate: droop 20·log10|sinc(f/fs)|, images at k·fs ± f weighted by the same sinc. The [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) has the droop and first-image tables; this file adds image *power*, the shaped-noise band, RTZ, chip-level "NOS", the full pre-compensation recipe and settling and slew.
2. At 705.6k the noise shaper's 200-350 kHz noise is not an image: it sits in the stream's own baseband and the hold removes only 1.2-3.9 dB of it. (The −60 dBFS band in §2 is a stress case; an earlier version called it LNS15's.)
3. Incomplete *linear* settling is not distortion: a code-independent exponential settling of time constant τ is an LTI filter 1/(1 + j2πfτ). It costs 0.034 dB at 20 kHz at 705.6k even for τ = T/2, and our FIR can pre-compensate it. Only code-dependent settling, glitch and slew are nonlinear.
4. Slew limiting is nonlinear, and its in-band distortion falls 6 dB per doubling of the update rate: steps shrink as 1/fs, the lost area goes as step², and the count of steps grows only as fs. At a 2 V/µs output stage, 6 kHz at −1 dBFS gives −51 dB at 44.1k NOS and −74 dB at 705.6k; at 10 V/µs, −65 and −88 dB (computed here).
5. Pre-compensation in our filter is cheap and exact for the linear parts: target 1/[sinc(f/fs)·H_a(f)·H_settle(f)] across the passband (+0.0115 dB at 20 kHz for the hold at 705.6k, +0.0069 dB for a 2nd-order 100 kHz Butterworth). It needs the board's analog filter measured, because a Butterworth adds 86-350 ns of group-delay variation that only a measured model can undo.

## Contents
1. The hold and its images: what the engineering page has, and what is added here
2. Image power and the shaped-noise band
3. Return-to-zero and fractional holds
4. Chip "NOS" and sample repeat: a hold at the input rate seen at the modulator rate
5. Settling: linear settling is a filter
6. Slew: the nonlinear part, and why it improves with rate
7. Pre-compensating hold, analog filter and settling in our FIR: the recipe
8. What analog filter is still needed at 705.6k/768k
9. The optimum rate for a ladder: the trade-off in one table
10. Limits, open questions, pointers

---

## 1. The hold and its images

Definitions. Sample values x[n] at rate fs = 1/T drive a DAC whose output is held for the whole period:
y(t) = Σ x[n]·p(t − nT) with p the unit rectangle on [0, T). Then

```
Y(f) = X(e^{j2πf/fs}) · P(f),   P(f) = T · sinc(f/fs) · e^{-jπ f/fs},   sinc(u) = sin(πu)/(πu)
```

X is periodic in fs, so every baseband component at f appears again at k·fs ± f, weighted by |sinc((k·fs ± f)/fs)|.
The hold is linear phase (a delay of T/2). The [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md), gives the droop at
10/20 kHz and the first-image gains at 44.1k-768k, and the image level after 1st-3rd-order Butterworth filters. The
same table extended to 1.4112M and 1.536M (computed here, `scripts/zoh_tables.out` T1):

| Update rate | Droop 20 kHz | First image of 20 kHz | First image of 1 kHz | Period |
|---|---|---|---|---|
| 1.4112 MHz | −0.0029 dB | −36.9 dB (at 1.3912 MHz) | −63.0 dB | 708.6 ns |
| 1.536 MHz | −0.0024 dB | −37.6 dB | −63.7 dB | 651.0 ns |

Each doubling of the rate divides the droop (in dB) by about 4, since sinc(u) ≈ 1 − (πu)²/6, and lowers the
first image of a tone at f by about 6 dB, since |sinc(1 − f/fs)| ≈ f/fs for f ≪ fs.

## 2. Image power and the shaped-noise band

**Image power for a flat band-limited signal (computed here, `zoh_tables.out` T2).** Signal: flat spectrum 0-20 kHz.
Ratio of total power above 20 kHz (all images, both sidebands, k up to 400) to in-band power, after the hold and an
analog filter:

| Rate | No filter | BW2 100 kHz | BW3 60 kHz | Bessel3 100 kHz | BW3 30 kHz |
|---|---|---|---|---|---|
| 44.1k | −6.2 dB | −7.4 | −8.2 | −7.6 | −11.3 |
| 176.4k | −18.5 | −30.3 | −47.7 | −29.7 | −65.7 |
| 352.8k | −24.5 | −48.4 | −72.6 | −51.1 | −90.6 |
| **705.6k** | **−30.6** | **−66.5** | **−96.8** | **−74.8** | −114.9 |
| 768k | −31.3 | −68.8 | −99.8 | −77.7 | −117.8 |
| 1.536M | −37.3 | −86.8 | −123.9 | −101.8 | −141.9 |

At 44.1k NOS a quarter of the output power of a full-band signal is image (−6.2 dB): this is the regime the classic
NOS designs lived in. At 705.6k the bare ladder leaves −30.6 dB, and any 2nd-order 100 kHz filter takes it below
−66 dB. Real music has far less energy near 20 kHz than a flat test band, so music images sit 20-40 dB lower still
(judgement, (f)).

**The shaped-noise band is baseband, not image (computed here, `scripts/zoh_noise_band.out`).** A noise shaper at
705.6k puts its noise in the stream's own band 0-352.8 kHz. The hold attenuates it only by |sinc(f/fs)|: −1.18 dB at
200 kHz, −2.29 dB at 275 kHz, −3.85 dB at 350 kHz. The table takes a −60 dBFS rms band at
200-350 kHz. **Corrected in the examination:** that level is the [engineering page on noise shaping](../../engineering/noise-shaping.md)'s figure for the *binomial* shaper
(1−z⁻¹)^15, which we do not use, so read this one as a
stress case:

| Analog filter after the ladder (705.6k) | Noise left (dBFS) | mV rms at 2 V rms FS | First music image of 20 kHz | Images of the noise band (fs − 350k…fs − 200k) |
|---|---|---|---|---|
| none | −62.3 | 1.54 | −30.7 | −66.1 |
| Butterworth 1st, 100 kHz | −71.2 | 0.55 | −47.5 | −78.6 |
| Butterworth 2nd, 100 kHz | −78.5 | 0.24 | −64.2 | −90.5 |
| Bessel 3rd, 100 kHz | −78.9 | 0.23 | −72.2 | −94.2 |
| Butterworth 3rd, 60 kHz | −99.1 | 0.022 | −94.2 | −115.7 |
| Butterworth 3rd, 40 kHz | −109.6 | 0.0066 | −104.8 | −126.3 |

A fifth-order binomial shaper, for comparison, totals −117.5 dBFS at 24 bits, −93.4 at 20 and −69.3 at 16
(`scripts/shaper_on_ladder.out`, before the hold and with no analog filter) (e).

So with such a shaper the ultrasonic output of a NOS ladder is the music's images, not our noise, at every word length down to
16 bits. Only a binomial shaper of very high order reverses that, and we do not use one. The conclusion drawn here
before, that the analog filter must handle the shaper's band, is withdrawn.

## 3. Return-to-zero and fractional holds

A pulse of width d·T (0 < d ≤ 1) has P(f) = d·T·sinc(d·f/fs). Shorter pulses lose gain (20·log10 d) and flatten
the droop, but raise the images: at 705.6k a 50 % RTZ pulse puts the first image of 20 kHz at −3.7 dB against −30.7 dB
for the full hold (`zoh_tables.out` T3). RTZ therefore removes almost no image at high rates; its use is
to make every pulse identical so that the error per transition no longer depends on the previous code (ISI;
`jitter-and-error-mechanisms.md` §3). It doubles the jitter sensitivity (both edges of every pulse carry signal),
so RTZ schemes trade ISI against jitter (`jitter-and-error-mechanisms.md` §2-3; which commercial designs use RTZ is
covered vendor by vendor in `discrete-and-fpga-dac-designs.md`).

## 4. Chip "NOS" and sample repeat

A chip that repeats each input sample L times into a modulator at L·fs (Cirrus CS43198 NOS = 1, TI and AKM
external-filter modes) has

```
|H_rep(f)| = |sin(π f L / f_o)| / (L |sin(π f / f_o)|) · |sinc(f / f_o)|,   f_o = L·fs
```

The first factor is a discrete hold at fs (nulls at multiples of fs, droop at 20 kHz identical to the analog hold
at fs); the second is the modulator's own hold, negligible in band. `zoh_tables.out` T4 confirms −3.1678 dB at
20 kHz for 44.1k repeated 8x or 64x, and −0.0115 dB for 705.6k repeated 4x or 8x. The CS43198 datasheet's NOS
droop figures (3.2, 0.73, 0.17 dB at 44.1/88.2/176.4k [ds-cs43198]) are this formula. So "NOS" on a ΔΣ chip and
"NOS" on a ladder have the same frequency response; they differ in everything after the hold.

## 5. Settling: linear settling is a filter

Model. After each code change the output approaches the new level exponentially with time constant τ that does not
depend on the code. The output is then

```
y(t) = Σ_n (x[n] − x[n−1]) · u(t − nT) · (1 − e^{−(t − nT)/τ})
     = (ideal ZOH output) * h_τ(t),   h_τ(t) = (1/τ) e^{−t/τ} u(t)
```

because the step response of the hold convolved with h_τ is exactly the exponential approach. It is linear and
time-invariant in x: **no harmonic or intermodulation distortion at all**, whatever τ/T is. The frequency response
gains a factor 1/(1 + j2πfτ). Extra droop at 20 kHz (computed here, `scripts/slew_settling.out` (a)):

| Rate | τ = T/4 | τ = T/2 | τ = T | (hold droop) |
|---|---|---|---|---|
| 44.1k | −1.78 dB | −4.81 | −9.60 | −3.17 |
| 705.6k | −0.0086 | −0.034 | −0.136 | −0.0115 |
| 1.536M | −0.0018 | −0.0073 | −0.029 | −0.0024 |

This corrects a common reading, also present in the [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md) ("the upper limit is reached
when settling plus glitch occupy a significant fraction of the hold time", and the "single-pole τ to settle 24 bits
within 25 % of the period" numbers): **a ladder whose settling is linear and code-independent needs no settling margin
at all**; the "settle to ½ LSB within the period" rule is a sampling-system rule (an ADC or a sample-and-hold that
captures the value at one instant), not a rule for a continuous-time audio output. What does matter:
- **Code-dependent settling**: different bits (or segments) with different τ_k. The error is then
  Σ_k (b_k[n] − b_k[n−1])·w_k·(τ_k − τ) per transition, which is the same mathematics as bit skew
  (`r2r-ladder-dacs.md` §4): a first difference of a nonlinear function of the code.
- **Nonlinear settling**: slew (next section), or a switch on-resistance that depends on the output voltage.
- **Settling past the next update**: harmless if linear (the convolution above already includes it).

## 6. Slew: the nonlinear part

If a stage (an I/V op-amp, a discrete output buffer) slews at S V/s, a step Δ that would be instant takes |Δ|/S,
and the area lost relative to the ideal step is Δ·|Δ|/(2S) (triangle), for |Δ|/S < T. As a sample-rate error
sequence (area divided by T): e[n] = Δ[n]·|Δ[n]|·fs/(2S). For a sine A·sin(ωt), Δ ≈ A·ω·T·cos(ωt), so

```
e(t) ≈ (A² ω² T / 2S) · cos(ωt)|cos(ωt)|
```

The waveform cos·|cos| has odd harmonics (3rd at 8/(15π) ≈ 0.17 of the fundamental's 8/(3π) ≈ 0.85). Its level is
proportional to T: **6 dB less slew distortion per doubling of the rate**. Simulated in-band distortion (the error's
component at the tone itself, a gain change, removed), 2.83 V peak (2 V rms) full scale, tone at −1 dBFS (computed here,
`slew_settling.out` (b)):

| Rate | 1 kHz, S = 2 V/µs | 1 kHz, 10 V/µs | 6 kHz, 2 V/µs | 6 kHz, 10 V/µs | 6 kHz, 50 V/µs |
|---|---|---|---|---|---|
| 44.1k | −81.3 dB | −95.3 | −50.7 | −64.7 | −78.6 |
| 176.4k | −93.3 | −107.3 | −62.3 | −76.3 | −90.3 |
| 705.6k | −105.4 | −119.3 | −74.3 | −88.3 | −102.3 |
| 768k | −106.1 | −120.1 | −75.1 | −89.0 | −103.0 |
| 1.536M | −112.1 | −126.1 | −81.1 | −95.1 | −109.0 |

A −60 dBFS 200-350 kHz noise band added to the 705.6k stream changes these by under 1 dB. Two consequences (judgement, (f)):
- Classic 44.1k NOS DACs with an op-amp I/V stage have a real slew problem at high frequencies; passive (resistor) I/V
  or a very fast stage is the cure, and it is why the NOS literature pays so much attention to the I/V stage.
- At 705.6k the slew problem shrinks by 24 dB, but does not vanish for a slow discrete output stage: 6 kHz through a
  2 V/µs stage is still −74 dB. Measuring the DAC's IMD (e.g. 18+19 kHz) against rate is the test.

## 7. Pre-compensation recipe

Our FIR is designed to a target passband response D(f) over 0 ≤ f ≤ f_p (f_p = 20 kHz, or 0.4535 of the source rate).
To make the *analog* output flat and linear phase in band, design to

```
D(f) = 1 / [ sinc(f/fs) · H_a(f) · H_τ(f) ]          (complex: magnitude and phase)
```

with H_a the board's analog filter, H_τ = 1/(1 + j2πfτ) the settling. Numbers (computed here, `zoh_tables.out` T5, T6):
hold +0.0115 dB at 20 kHz (705.6k), +0.0097 dB (768k); Butterworth 2nd 100 kHz: −0.0069 dB and 86 ns of group-delay
variation 0-20 kHz; Butterworth 3rd 60 kHz: −0.006 dB, 352 ns; Butterworth 3rd 30 kHz: −0.37 dB, 3.2 µs, 7.5° of phase
error at 20 kHz; Bessel 3rd 100 kHz: −0.11 dB, 0.02 ns (linear phase). The magnitude terms are trivial to fold into a
windowed-sinc design (multiply the ideal response in the frequency-sampling or least-squares design); the phase terms
need a complex target, i.e. a least-squares or frequency-sampling design rather than a pure windowed sinc. Whether
0.01 dB or 86 ns matters audibly is topic 05's question (`../05-psychoacoustics-audibility/`); the case for doing it is that
it costs nothing at run time once the analog filter is measured.

## 8. What analog filter is still needed at 705.6k/768k

Three things leave a NOS ladder above 20 kHz: music images (−30 dB re a full-band signal, bare), the noise shaper's
band (§2), and switching residue (glitch, clock feedthrough;
`jitter-and-error-mechanisms.md`). Reasons to filter them (established engineering, (a), with the levels from §2):
- Downstream amplifiers convert ultrasonic energy to in-band intermodulation through their own nonlinearity; the TI
  application note cited in the [engineering page on noise shaping](../../engineering/noise-shaping.md) (B-SLAA313) describes the same mechanism for class-D and ADC inputs.
- Measuring equipment: AES17 measurements need a band-limiting filter because analyzer inputs misread large
  out-of-band energy (the [engineering page on noise shaping](../../engineering/noise-shaping.md)).
- With the levels above, a 2nd-order 100 kHz filter is enough for music images, and the shaper asks for nothing more: its
  band is below the images at every word length down to 16 bits (§2). PCM1704's own test circuit used a "40kHz, 3rd-order GIC low-pass"
  [ds-pcm1704].
No primary source gives the analog filter of our speaker DAC, the Gustard R26. L7Audiolab's NOS white-noise response at 48k
[l7-r26] follows the hold with a gentle roll-off on top, one pole at about 92 kHz: −0.2 dB at 20 kHz, −3 dB near 90 kHz
(read from the graph's pixels, `gustard-r26-evidence.md` §2; an earlier reading by eye put the corner well above 90 kHz). If that slope continues, the first image of 20 kHz at 705.6k falls from −30.7 to about
−48 dB and the shaper's band at 200-350 kHz loses only 8-12 dB (e, extrapolated). At 24 bits that band is about 7 µV before this filter, with a fifth-order shaper and
5 V rms output, so it does not decide the shaper choice. The Holo May, by contrast, shows extra loss already at 19-22 kHz
(`discrete-and-fpga-dac-designs.md` §2.1).

## 9. The optimum rate for a ladder

| Mechanism | Trend with update rate fs | Source |
|---|---|---|
| Hold droop at 20 kHz | ∝ 1/fs² (in dB) | §1 |
| Image power | −6 dB per doubling (bare); −6(n+1) dB per doubling with an n-th order filter | §2 |
| Linear settling | irrelevant (a filter); its droop ∝ 1/fs² | §5 |
| Slew distortion | −6 dB per doubling | §6 |
| Bit-skew glitch (signed, linear in bits) | rate-independent in band | `r2r-ladder-dacs.md` §4 |
| Charge injection / supply bounce per toggle (unsigned) | +3 dB per doubling (more toggles/s), up to +6 dB | `r2r-ladder-dacs.md` §4 |
| White clock jitter, signal term (NRZ) | −3 dB per doubling | `jitter-and-error-mechanisms.md` §2 |
| White clock jitter on shaped noise | rises with the noise's step size | same |
| Static mismatch (INL/DNL) | rate-independent for low-frequency content; for treble content a high rate keeps the (aliasing) harmonics out of band: −20 to −26 dB for a 19 kHz tone, 48k → 705.6k; not made worse by shaped noise | `r2r-ladder-dacs.md` §3 |
| Weight-scaled injection with high-order shaped noise (offset binary) | +26 dB with a −60 dBFS 200-350 kHz band (stress case) | `r2r-ladder-dacs.md` §4 |

So every mechanism that is a property of the *waveform* improves with rate, and every mechanism that is a cost *per
transition* gets worse. The optimum is where the per-transition costs of the specific ladder overtake the waveform
gains; it can only be found by measuring the DAC (in-band THD+N and IMD at 176.4k, 352.8k, 705.6k, 1.4112M with the
same filter and word length; `experiments-for-our-chain.md` E1). Designers' published statements on this are
collected in `measured-evidence-external-oversampling.md` §4.

## 10. Limits, open questions, pointers
- The slew model treats the slewing stage as an ideal slew limiter followed by instantaneous settling; real op-amps
  also show input-stage overload and recovery, which this model does not capture.
- The settling model assumes code independence; whether a given ladder's settling is code dependent is a measurement
  (step response for major-carry and small steps; `experiments-for-our-chain.md` E3).
- Filter design for the pre-compensated target: topic 02 (`../02-fir-design-long-filters/`); time-domain consequences of
  phase compensation: topic 04.
