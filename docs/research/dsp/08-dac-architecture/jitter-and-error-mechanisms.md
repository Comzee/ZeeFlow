# Error mechanisms by format and rate: jitter, ISI, glitch, feedthrough, reference and thermal noise, ultrasonic IMD

**Summary.**
1. For white (sample-to-sample independent) clock jitter of rms σ on an NRZ DAC, the in-band error power is 2B·fs·σ²·E[(x_n − x_{n−1})²]: jitter matters in proportion to the *step size*. For a PCM signal the steps shrink as 1/fs, so the error falls 3 dB per doubling: a 10 kHz full-scale tone with 100 ps jitter gives −105 dB at 44.1k NOS and −116.5 dB at 705.6k (computed here, checked by Monte Carlo to 0.03 dB).
2. One-bit NRZ is the worst case (full-scale steps at 65 % of clocks): DSD64 with a 2nd-order modulator −76 dB at 100 ps, −96 dB at 10 ps; a 32-tap semi-digital FIR brings it to −108/−128 dB. Multibit 64 fs (PCM1792-like steps of FS/64) is −109 dB at 100 ps. RTZ doubles the edge count and gives −92 dB at 100 ps at 705.6k.
3. Our shaped noise adds steps far below the signal term: even a −60 dBFS 200-350 kHz band at 705.6k gives only −150 dB at 100 ps. Jitter is therefore not a reason to avoid a high-order shaper.
4. Low-frequency (correlated, close-in) phase noise acts on the waveform, x'(t)·φ(t), and does not depend on the update rate at all; the rate law in (1) is for white jitter of a *fixed rms value*. At a fixed phase-noise density the in-band error does not depend on the rate either (§1). "Higher rates are more jitter sensitive" is true for per-edge errors in one-bit and RTZ designs and false for multibit NRZ PCM.
5. Thermal noise of the ladder's own resistance sets a floor: √(4kTRB) in 20 kHz is −130 dB re 2 V rms for 1.25 kΩ (Denafrips' measured output impedance), −141 dB for 100 Ω. The best measured ladders reach about 22 bits (≈134 dB) of low-level resolution [stereophile-may]; 24-bit output word length exceeds every DAC's analog floor.

## Contents
1. Jitter: the model and its derivation
2. Jitter by format and rate: the table
3. ISI, glitch, clock feedthrough (rate laws)
4. Reference noise and multiplicative errors
5. Thermal and analog noise: the real ENOB
6. Output-stage intermodulation from images and shaped noise
7. Pointers

---

## 1. Jitter: the model and its derivation (derivation, (e))
Let the NRZ DAC change from x_{n−1} to x_n at time nT + d_n instead of nT. The output differs from the ideal by a
rectangle of height (x_{n−1} − x_n) and width d_n: an error impulse of area a_n = −(x_n − x_{n−1})·d_n (to first order in
d_n/T). With d_n white, rms σ, independent of x, the sequence a_n is white with E[a²] = σ²·E[Δx²]. As an equivalent
amplitude u_n = a_n·fs it has variance V = fs²σ²E[Δx²]; a white sequence at rate fs has two-sided PSD V/fs, so the
power in |f| < B is 2B·V/fs:

```
P_jit(|f| < B) = 2B · fs · σ² · E[Δx²]           (Δx = x_n − x_{n−1}; amplitudes in full-scale units)
```

For a sine A·sin(2πf₀t): E[Δx²] = 2A²·sin²(πf₀/fs) ≈ 2A²(πf₀/fs)², so P_jit ≈ 4π²·B·σ²·A²·f₀²/fs: it falls as 1/fs.
Monte Carlo check (705.6k, 10 kHz, 100 ps): simulated −116.47 dB, formula −116.50 dB re full-scale sine
(`scripts/jitter_by_format.out`). RTZ with independent jitter on both edges of every pulse: a_n = x_n·(d_rise − d_fall),
so E[...] = 2σ²·E[x²], independent of rate and of the signal's frequency: much worse.

Periodic (sinusoidal) jitter produces sidebands instead of a floor; the [engineering page on clocking](../../engineering/clocking-models.md) has the sideband table
(1 ps peak → −150 dBc at 10 kHz) and the [engineering page on measurement](../../engineering/measurement-method.md) has Dunn's model, the J-test and the audibility literature.
That material is not repeated here.

**Correlated jitter.** If the timing error is a slow phase noise φ(t) (bandwidth ≪ fs), every sample of a smooth
waveform is displaced by the same φ, the output is x(t − φ(t)) ≈ x(t) − x'(t)·φ(t), and the update rate does not enter.

**White against close-in phase noise (corrected in the examination).** An earlier version said that the rate law covers
the part of the jitter "above roughly fs/2". That is wrong: jitter sampled at the clock edges has no content above
fs/2. In general the error spectrum is the convolution of the spectra of Δx and of the jitter, divided by T²
[lokken2008, eq. 130], so three cases follow:

| Jitter | What it does to a tone | Rate law |
|---|---|---|
| White, rms σ held fixed | flat floor | −3 dB per doubling, because σ² spreads over a band fs/2 that doubles |
| White, density held fixed (the same clock's wideband floor) | flat floor | none: σ² grows as fs and cancels the gain |
| Close-in (1/f², 1/f³) | skirts around the tone, masked by it | none |

Computed for a 10 kHz full-scale tone (`scripts/jitter_colour_and_mash.out`, A): at a fixed 100 ps rms, −105.2, −110.6
and −116.5 dB at 44.1k, 176.4k and 705.6k; at a fixed density (100 ps in 22 kHz), −105.3, −104.6 and −104.4 dB.

Which of the first two applies depends on the clock. Løkken takes jitter variance as inversely proportional to the
clock frequency, which favours high rates further. A jitter figure in ps without its bandwidth decides nothing. The
shaped noise only matters for coarse words: with few bits it dominates Δx, and each bit removed costs 6 dB
[lokken2008, eq. 136].

## 2. Jitter by format and rate (computed here, `scripts/jitter_by_format.out`)
In-band (20 kHz) error re a full-scale sine of the format (PCM amplitude 1; DSD 0 dB SACD = 50 % of the rail), white jitter:

| Format / signal | Rate | 1 ps | 10 ps | 100 ps |
|---|---|---|---|---|
| PCM NRZ, 10 kHz 0 dBFS | 44.1k | −145.2 | −125.2 | −105.2 |
| | 176.4k | −150.5 | −130.5 | −110.5 |
| | 705.6k | −156.5 | −136.5 | −116.5 |
| | 768k | −156.9 | −136.9 | −116.9 |
| | 1.536M | −159.9 | −139.9 | −119.9 |
| PCM NRZ 705.6k, flat 24-bit TPDF term only | 705.6k | −274 | −254 | −234 |
| PCM NRZ 705.6k, (1−z⁻¹)⁹ shaped 24-bit noise term | 705.6k | −224 | −204 | −184 |
| PCM NRZ 705.6k, −60 dBFS band 200-350 kHz (a stress case) | 705.6k | −190 | −170 | −150 |
| PCM RTZ, 10 kHz 0 dBFS, independent edges | 705.6k | −132.5 | −112.5 | −92.5 |
| DSD64 1-bit NRZ, 2nd-order modulator, 1 kHz 0 dB SACD | 2.8224M | −116.3 | −96.3 | −76.3 |
| DSD64 through 8-tap boxcar semi-digital FIR | 2.8224M | −136.3 | −116.3 | −96.3 |
| DSD64 through 32-tap boxcar FIR | 2.8224M | −148.3 | −128.3 | −108.3 |
| DSD256 1-bit NRZ | 11.29M | −110.3 | −90.3 | −70.3 |
| DSD512 1-bit NRZ | 22.58M | −107.3 | −87.3 | −67.3 |
| Multibit 64 fs, 3rd-order, step FS/64 | 2.8224M | −148.9 | −128.9 | −108.9 |

Notes: (i) for one-bit streams the error *rises* 3 dB per doubling of the rate (transition density stays ~0.65 while
fs doubles): this is the sense in which "higher rates are more jitter sensitive"; (ii) for multibit PCM it falls 3 dB
per doubling; (iii) the second-order modulator stands in for real DSD modulators (topic 07), whose transition statistics
are similar (65 % transitions). Chord's designer states the same principle qualitatively: "with 8Fs data, the steps are
large and are much more susceptible to jitter" [stereophile-dave].

**Which DACs the one-bit rows describe.** Only a stage that switches the bitstream itself, unfiltered. Sending DSD to a
DAC chip usually does not end there: the chip low-passes the bits and converts multibit words
(`multibit-delta-sigma-and-dem.md` §6), so its jitter follows the multibit rows.

**Practical scale.** Modern audio clocks and PLLs reach a few ps rms of wideband jitter (vendor claims, not verified
here); at 10 ps a 705.6k NRZ ladder's jitter floor is −136 dB, below its thermal floor (§5). That holds for a DAC that
retimes. In NOS the R26's own clock does not time the I2S input, by the maker's answer as a user quotes it, so for our chain the receiver's clock counts
(`gustard-r26-evidence.md` §3). Jitter is still no reason to prefer one PCM rate over another, and it is a strong reason
not to convert PCM to one-bit DSD for an NRZ one-bit output stage (judgement, (f)).

**Three ways to trade jitter** [lokken2008, ch. 5; simulation and theory, no hardware]. Return-to-zero removes
inter-symbol interference but adds edges, and with many levels its jitter error no longer falls with more bits, so it
wastes a multibit DAC. A semidigital FIR of multibit sub-DACs lowers jitter sensitivity instead.
The third is a switched-capacitor filter as the last sampled stage: it removes out-of-band noise *before* the step into
continuous time, so jitter only meets what is left. Wolfson's designers gave this as the cure for one-bit converters, and
its price as a hard slew-rate demand on the op-amps, because a one-bit step is large. Current-output DACs have neither that
protection nor freedom from inter-symbol interference [hayes2004, §1; 2004, qualitative].

## 3. ISI, glitch and clock feedthrough
- **ISI** (the error of a transition depends on the previous state): error ∝ transitions per second. For unit elements
  with unequal on and off error areas, a sine A gives even harmonics of amplitude 2|e_off − e_on|·Aω/(π(k² − 1)); with
  DWA the factor ω drops out, so the harmonics become far larger at low frequency [lokken2008, eq. 141, 146]. Rate law
  and the DEM interaction in `multibit-delta-sigma-and-dem.md` §4-5 (DWA made ISI 14 dB worse in our model).
- **Glitch**: signed skew is rate independent, unsigned injection rises ~3 dB per doubling (`r2r-ladder-dacs.md` §4).
- **Clock and digital feedthrough**: the data and clock edges couple capacitively into the output; AD5791 quotes 0.4 nV·s
  digital feedthrough [ds-ad5791]. Data-dependent feedthrough is a per-transition unsigned error (rises with data rate);
  a clock-only component is a tone at fs and harmonics, out of band but present at the amplifier input.
- **Data-dependent supply/reference load**: an R-2R ladder's reference current depends on the code, so a finite
  reference impedance makes the output a nonlinear function of the code (static) plus a code-dependent transient
  (dynamic). Mitigation in designs: low-impedance references, separate references per ladder, sign-magnitude (fewer
  big transitions near zero).

- **Switching noise of the digital part on the same chip** (missing here before). Logic current spikes reach the analog
  part through the shared silicon, the supplies and the bond wires, and alias down in switched-capacitor stages. In a 2004
  simulation of 500,000 gates at 67 MHz in 0.18 µm next to an ADC, the analog supply saw 80 mV peak to peak, and 11 mV
  with isolating wells and an extra ground pin. For spurious products at −100 dB re 1 V the circuit must then reject about
  50 dB more, and for −120 dB about 70 dB, which the authors call the limit of what is practical [hayes2004, §5]. Today's
  datasheets claim better than that, so take the mechanism from this source, not the limit. Separate dies avoid the coupling
  through the silicon [hayes2004, §5]. A discrete ladder, and AKM's split into modulator and DAC chips, get that by
  construction; coupling through board, supply and ground remains (inference, (f)).

## 4. Reference noise and multiplicative errors
The ladder output is code × V_ref, so reference noise n_ref(t) appears as code × n_ref: amplitude modulation of the
signal. At full scale it adds noise sidebands at the reference noise level relative to the signal; at −60 dBFS it is 60
dB lower. So in-band reference noise limits *signal-to-noise under signal* (noise modulation) but not the idle noise floor.
There is one exception, missing here before: *ultrasonic* reference noise multiplies the ultrasonic part of the code and can
fold it into the audio band even when the music is silent. Hayes et al. name it for the tones of one-bit modulators near
fs/2 [hayes2004, §1]. For our chain it is negligible: with reference noise at −100 dB (assumed), a fifth-order shaper's −69 dBFS at 16 bits
folds to about −169 dBFS, and less at 24 bits. For a one-bit stream, whose noise is near full scale, the same reference would
give about −100 dB before counting how little of it lands in band (estimate, (e)).
In sign-magnitude ladders with separate positive and negative references, the two references' noise and drift differ,
which adds a crossover component at zero (inference from the structure, (e)).

## 5. Thermal and analog noise: the real ENOB
Johnson noise of the ladder's output resistance R over B = 20 kHz: v_n = √(4kTRB) (T = 300 K):

| R | v_n | re 2 V rms |
|---|---|---|
| 100 Ω | 0.18 µV | −140.8 dB |
| 500 Ω | 0.41 µV | −133.8 dB |
| 1.25 kΩ (Denafrips Terminator Plus output impedance [goldensound-tplus]) | 0.64 µV | −129.9 dB |
| 5 kΩ | 1.29 µV | −123.8 dB |

(computed here, by hand). With DR = 6.02N + 1.76 dB, 20 bits = 122 dB, 22 bits = 134 dB. Published measurements:
Holo May noise floor drop of 38 dB from 16 to 24 bits on a −90 dBFS dithered tone, "more than 22 bits"; Tambaqui 33 dB
("almost 22 bits") at 6 V, 24 dB at 2 V [stereophile-may; stereophile-tambaqui]; DAVE AES17 dynamic range 117.6 dB;
Terminator Plus 124.3 dB [goldensound-dave; goldensound-tplus]. PCM1792A: 127 dB A-weighted [ds-pcm1792a]. So the analog
floor of the best DACs is 20-22 bits, and the last 2-4 bits of a 24-bit word are dither and shaped noise below it
(judgement, (f)). This sets the useful word length of our output (`experiments-for-our-chain.md` E2).

## 6. Output-stage intermodulation from images and shaped noise
Ultrasonic energy that reaches the DAC's output stage and the amplifier (images; the shaper's band; switching residue)
intermodulates into the audio band through any nonlinearity. Levels at the ladder output with no analog filter at
705.6k: a full-scale 20 kHz tone's first image at −30.7 dB; a −60 dBFS 200-350 kHz shaped band at −62 dBFS
(`zoh-nos-mathematics.md` §2; a stress case). A 2nd-order intermodulation product of two components at levels L1, L2 (dB re FS)
through a stage with second-order intercept IP2 (dB re FS) lies at L1 + L2 − IP2; for the shaped band against itself
(L = −62 dBFS) a stage with IP2 = +40 dBFS (a modest analog stage, assumed) puts its in-band product near −164 dBFS less
the fraction of the difference spectrum that falls below 20 kHz (estimate, (e)). For music images (L1 ≈ L2 ≈ −30 dB for
full-scale 20 kHz content) the same stage gives −100 dB.

**Corrected in the examination: this is not yet a risk.** The same stage turns the in-band tones themselves, at 0 dBFS,
into a product at −40 dB, 60 dB above the images' product. So with a nonlinearity that is the same at all frequencies,
images add nothing. They matter only where nonlinearity rises with frequency, as in a feedback stage whose loop gain is
falling or which nears its slew limit. That can be real, and only a measurement shows it (E1). Shaped noise is smaller
still. Stereophile's 19+20 kHz IMD test of the
Holo May in NOS at 44.1k shows a 1 kHz difference tone at −114 dB with images nearly as high as the tones; at 96k it
"revealed the presence of very-low-level intermodulation products" [stereophile-may].

## 7. Pointers
Jitter audibility: about 2 ns rms at the converter's clock on a full-scale 20 kHz tone, by calculation from Benjamin and Gannon
1998; home `../05-psychoacoustics-audibility/artefact-audibility.md` (older survey: the [engineering page on measurement](../../engineering/measurement-method.md)). Clock recovery over USB and the
network: the engineering pages on [clocking](../../engineering/clocking-models.md) and [USB audio](../../engineering/usb-audio-class-2.md). Interface limits: `interfaces-and-rate-ceilings.md`.
