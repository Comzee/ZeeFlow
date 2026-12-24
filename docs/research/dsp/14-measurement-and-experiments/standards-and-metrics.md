# Standards and metrics: what each number means and when it helps us

1. Every level needs its reference: dBFS (digital full scale), dBc (the test tone), dBV (1 V rms), or dB per hertz for noise.
2. One THD+N or SINAD figure mixes noise and distortion. On our DAC, distortion decides it at full scale and noise decides it below about −20 dBFS.
3. AES17 filters everything above 20 kHz away, so it hides exactly what an upsampler changes. Every rate comparison also needs a wideband reading.
4. The J-test provokes jitter only on links that carry no clock (S/PDIF, AES3). On our I2S links a plain high tone does the same job.
5. A noise-modulation test compares noise at several levels. It is the correct test of a dither; a distortion figure is not.

**Contents:** 1 Units · 2 The standard tests · 3 Intermodulation · 4 Multitone · 5 Linearity and low level · 6 Noise modulation · 7 Jitter ·
8 Impulse, step and sweep · 9 Which metric answers which of our questions

Evidence letters: (a) theory or standard, (b) independent measurement, (c) maker's claim, (d) forum, (e) computed or derived here, (f) judgement.

## 1. Units

| Unit | Reference | Use | Usual mistake |
|---|---|---|---|
| dBFS | the rms of a full-scale sine (AES17's convention, the one used here) | digital levels, DAC noise | some programs take the peak instead and read 3.01 dB lower |
| dBc | the test tone | spurs, sidebands, harmonics | comparing dBc figures taken at different tone levels |
| dBV, dBu | 1 V rms, 0.7746 V rms | matching a DAC to an ADC range | mixing them (2.2 dB apart) |
| dBFS/Hz, V/√Hz | noise in 1 Hz | noise floors | reading a noise floor straight off a spectrum plot |
| dB(A) | A-weighted | data sheets | setting it against an unweighted figure; for white noise to 20 kHz it is 2.05 dB kinder |
| CCIR-RMS (CCIR-2k) | ITU-R 468 curve, unity at 2 kHz | AES17 dynamic range | not noticing it: it is one analyser's default for that test [apx-manual], and reads white noise about 1.5 dB *worse* [hofer2003] (1.7 computed) |

A white floor of density d V/√Hz gives d·√B volts in bandwidth B. The Gustard R26's published dynamic range is
116.4 dB unweighted, mean of two channels, and the same A-weighted [l7-r26]. At 5 V rms full scale that is 7.6 µV in 20 kHz, or 54 nV/√Hz (e). It is an upper bound: equal figures with and without weighting mean that the residue is not plain white noise
(`instruments-and-floors.md` §3).

**SINAD** is signal over noise plus distortion, the inverse of THD+N when both use the same bandwidth.
**ENOB** = (SINAD − 1.76)/6.02. The R26's 95 to 96 dB is 15.5 to 15.7 bits at full scale, while its dynamic range is worth
about 19 bits. The two differ because the R26's distortion, unlike its noise, falls with level.

## 2. The standard tests

Settings as the public AES78id draft restates them from AES17-2020 and IEC 61606-3 [aes78id-draft]; the standards were not
read ([still to read](../still-to-read.md)).

| Test | Signal | Reading |
|---|---|---|
| THD+N | 997 Hz (also 41 and 6597 Hz) at −1, −10, −20 dBFS | everything but the tone, to 20 kHz, against the unfiltered signal |
| Dynamic range | 997 Hz at −60 dBFS | what is left after the notch, 20 Hz to 20 kHz |
| Idle noise | digital silence | noise only; many DACs mute, which makes it meaningless |
| Level linearity | 997 Hz, −5 to −105 dBFS in steps of 5 dB or less | level through a narrow band-pass |
| Frequency response | −20 dBFS, relative to 997 Hz | passband shape |
| Difference tones | 18 + 20 kHz | products at 2, 16 and 22 kHz |
| Modulation distortion | 41 Hz + 7993 Hz, 4:1 | sidebands at 7952 and 8034 Hz |

Three points decide whether a figure can be compared:

- **The low-pass.** The draft asks for at least 60 dB above 24 kHz. A NOS DAC at 48k puts an image of a 20 kHz tone at 28 kHz at about
  −3 dBc. Without the filter that image counts as distortion. L7Audiolab's R26 in NOS reads 1.6 % at 20 kHz through the
  analyser's gentle filter and 0.18 % through the AES17 one [l7-r26] (b).
- **−60 dBFS for dynamic range, not silence.** The tone keeps the converter working and defeats auto-mute.
- **The tone frequency.** 997 Hz shares no factor with 44.1k or 48k, so it visits many codes. 1000 Hz at 48k repeats every 48 samples and tests
  48 codes.

## 3. Intermodulation

A treble tone's harmonics leave the audio band, so THD+N at 10 or 20 kHz reads falsely well. Two tones bring the products back:

- **19 + 20 kHz (CCIF):** 2nd order at 1 kHz, 3rd at 18 and 21 kHz. This is the most useful single test for our chain. Images left by a
  short filter or by NOS also mix down here.
- **60 Hz + 7 kHz, 4:1 (SMPTE):** the small tone rides across the converter's whole range. On a ladder it reads the average local
  slope error.
- **DIM and square-wave tests** need edges a band-limited file cannot hold.

For two equal tones at −6 dBFS each, a 2nd-order product rises 2 dB and a 3rd-order one 3 dB for each dB of input. A product
that rises 1 dB per dB, or not at all, comes from a ladder's code errors or from the instrument. This slope check costs one more
capture and prevents most false conclusions.

## 4. Multitone

Thirty-two logarithmically spaced tones, all on exact FFT bins, excite the DAC much as music does. All bins that hold no tone
show noise and distortion together [metzler1993]. Its limits:

- The reading depends on tone count, crest factor and phases, so only captures of the *same file* compare. Metzler himself says the
  result does not map onto THD+N.
- Peaks are 10 to 13 dB above rms, so the converter works harder than its average level suggests.
- With ADC and DAC on separate clocks the bins drift. Use a strong window, or resample the capture to the DAC's clock.

## 5. Linearity and low level

A linearity sweep reads the tone's level through a narrow filter. Below −100 dBFS it mostly shows noise: a tone 0 dB above the noise in the
filter reads 3 dB high. The R26's +0.5 dB at −103 dBFS and +2 to +4 dB at −110 to −120 dBFS [l7-r26] could be such a bias. Topic 08 fitted both explanations: a coherent addition at −127.4 dBFS, an error of about 5.6 LSB at the zero crossing, fits better
(misfit 0.05 against 0.16 dB). Neither is proven (e). A coherent, longer average would decide.

The dithered −90 dBFS sine at several word lengths is Stereophile's resolution test. It is easy to read by eye, and a power-averaged spectrum of the same
file says more.

## 6. Noise modulation

Correct TPDF dither keeps the noise power independent of the signal. RPDF does not, and a truncated chain does not (topic 06). The test:
play the same small signal at several DC offsets or levels and compare the noise spectra, in third octaves, taking the largest difference
[dunn-an5]. Dunn notes that averaging is needed, because small changes drown in the spread of the FFT floor.

In our chain a *digital* capture answers this for our own dither exactly. The analog version tests only the DAC.

## 7. Jitter

A sine of frequency f and amplitude A, sampled with sinusoidal jitter of peak J seconds, gets two sidebands, each at
20·log10(π f J) relative to the tone (a) [dunn-an5]. At 10 kHz, 100 ps peak gives −110 dBc and 10 ps gives −130 dBc.

- **J-test:** a tone at fs/4 plus a 1 LSB square wave at fs/192. The square wave flips nearly all data bits together. On a link
  that carries the clock inside the data, that disturbs the receiver's clock. Audio Precision states that it induces nothing over HDMI or
  I2S [ap-tn118]. It is worth running on an S/PDIF output, not on I2S.
- **A NOS or slow filter spoils the J-test.** The undithered pattern relies on a sharp filter; GoldenSound shows apparent jitter from the
  filter setting alone [goldensound-trust] (b).
- **Tell jitter from amplitude modulation** by moving the tone: jitter sidebands rise 6 dB per octave of tone frequency; hum and reference noise do
  not.
- **Random jitter** fills the skirt round the tone. The ADC's own clock adds to it, and one capture cannot separate them.

## 8. Impulse, step and sweep

- An impulse file shows the filter's shape at a glance but holds little energy: one full-scale sample in 1 s carries about 43 dB less
  than a full-scale sine at 44.1k (e). Average many, or do not use it for attenuation.
- **The exponential sweep** [farina2000] puts each harmonic's response at its own time before the linear one, so one capture gives response and distortion against
  frequency. The synchronised form [novak2015] also keeps harmonic phase right; `scripts/make_signals.py` writes that form.
- **White noise with a long average** gives a filter's stopband and the DAC's images in one plot. It is what the reviewers' "filter" graphs show.
- **Our own filters need no DAC.** Their response is exact from the coefficients. A DAC measurement of them tests the DAC.

## 9. Which metric answers which of our questions

| Question | Reading | Why the usual single figure fails |
|---|---|---|
| Does a higher output rate help the R26? | 19+20 kHz products, multitone floor, 10 kHz tone | SINAD at 1 kHz hardly changes with rate |
| Is the shaper harmful on the ladder? | noise and harmonics at −60 and −90 dBFS | at 0 dBFS static distortion hides it. Needs 16-bit words |
| Is there static ladder error? | THD+N against level, bit regression | one level cannot separate it from analog distortion |
| Does C19's divider clock matter? | sidebands of a 10 kHz tone | THD+N at 1 kHz is 20 dB less sensitive |
| Do two filters differ? | digital null in bands, before the quantiser | analog noise hides anything below about −113 dBFS |
| Is a difference audible? | blind test | no metric answers this |
