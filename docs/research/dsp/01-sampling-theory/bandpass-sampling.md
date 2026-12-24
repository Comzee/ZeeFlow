# Undersampling and bandpass sampling: aliasing used on purpose, and where it bites in audio

**Summary.** A real signal confined to a band [fL, fH] can be sampled without loss at rates far below 2fH, as low as
2(fH - fL), provided the rate lies in one of a set of allowed windows `2fH/n ≤ fs ≤ 2fL/(n-1)`; the band then lands,
possibly mirrored, in the first Nyquist zone. Kotel'nikov proved a quadrature form of this in 1933 and Raabe noted it in
1939; Kohlenberg's interleaved scheme reaches 2B for any band position; Vaughan, Scott and White (1991) gave the
engineering theory (read), whose guard-band formulas Kwan (2024) found inconsistent. Its costs are noise folding (about
10 log10 n dB unless the band is filtered first), jitter sensitivity set by the carrier frequency rather than the band,
and rate tolerances that shrink with n (computed here). In audio, bandpass sampling is the mechanism of decimation, of
subband splitting (an 88.2k file is two 44.1k subbands, the upper one inverted), of the folding used by MQA, and of
every way ultrasonic content and DAC images can fall back into the audio band.

## Contents
1. The theorem, derived
2. History: Kotel'nikov's quadrature theorem, Raabe, Kohlenberg, Vaughan-Scott-White, Kwan
3. Nyquist zones and folding arithmetic
4. Allowed-rate zones in audio and radio numbers (computed)
5. The three penalties: noise folding, jitter, tolerance
6. Relation to decimation and subband splitting; the folding principle of MQA
7. Ultrasonic content and images in an audio chain: where they fold
8. Sub-Nyquist acquisition: Landau rate, multicoset, the modulated wideband converter
9. What this means for our chain
10. Limits

---

## 1. The theorem, derived (e)

Real band `fL ≤ |f| ≤ fH`, bandwidth `B = fH - fL`. Uniform sampling at fs replicates the spectrum at all multiples of
fs. The positive band copies `[fL - k fs, fH - k fs]` must not overlap the negative band `[-fH, -fL]` (copies of the
positive band among themselves are separated as soon as fs ≥ B). For a given k, no overlap means either
`k fs ≥ 2fH` (the copy passes completely to the left) or `k fs ≤ 2fL` (it stays to the right). The copies move left in
steps of fs, so there must be an integer n with `(n - 1) fs ≤ 2fL` and `n fs ≥ 2fH`:

```
2 fH / n  ≤  fs  ≤  2 fL / (n - 1),      n = 1, 2, ..., ⌊fH / B⌋                     (BP)
```

(n = 1 is ordinary low-pass sampling, fs ≥ 2fH.) The window for n is non-empty iff `n ≤ fH/B`. The lowest legal rate
is `2fH/⌊fH/B⌋`, equal to 2B exactly when fH is an integer multiple of B ("integer band positioning"), and below 4B in
every case. After sampling, the band occupies Nyquist zone n of the new rate and appears in the first zone mirrored
(spectrally inverted) when n is even. Reconstruction from such samples needs a bandpass interpolating kernel
(the sinc modulated to the band centre), not the low-pass sinc; Shannon notes that the bandpass case "can be proved by
a linear translation (corresponding physically to single-sideband modulation)" with an elementary pulse obtained "from
sin x/x by single-side-band modulation" [shannon1949 §II].

## 2. History

- **Kotel'nikov 1933.** Theorem IV: any function with frequencies from f1 to f2 can be written
  `F(t) = F1(t) cos((ω2 + ω1)t/2) + F2(t) sin((ω2 + ω1)t/2)` (his eq. 13, modulation at the band centre; F1, F2
  functions of band 0..(f2 - f1)/2; the "+" signs are lost in the translation's text layer and restored here from
  the structure of the proof),
  and Theorem V: it "may be continuously transmitted with an arbitrary accuracy by means of numbers transmitted one
  after another at 1/(2(f2 - f1))-second intervals", by alternately sampling at instants where the cosine is 1 and the
  sine 0 and vice versa, which picks out F1 and F2 [kotelnikov1933 Theorems IV-V]. This is quadrature (second-order)
  bandpass sampling at total rate 2B, twenty years before Kohlenberg.
- **Raabe 1939.** In his time-division multiplex study he "also found that band-pass signals ... can be sampled at a
  lower rate, the first time this had been noted" [ferreira-higgins2011 p. 1449] (Ferreira-Higgins did not credit
  Kotel'nikov's Theorem V with this; the two claims should be read together).
- **Kohlenberg 1953** (secondary, via [vaughan1991 §III]): two interleaved uniform sample streams, each at rate B, with a suitably chosen
  offset, reconstruct any band [fL, fH] at total rate 2B regardless of its position. This is the periodic nonuniform
  case of [generalised-sampling.md](generalised-sampling.md) §2.
- **Vaughan, Scott and White 1991** (read): the allowed-zone ("wedge") diagram; guard bands as a sampling
  rate away from the wedge tips, `B_GT = fs − 2B`; the relative clock precision needed near the minimum rate,
  `Δfs/2B ≈ 1/(n(n − 1))`, e.g. **5 ppm** for a 25 kHz band at 10.7 MHz (n = 428), and the warning that moving from
  the minimum rate to one with guard bands crossed 72 forbidden ranges [vaughan1991 §II, eqs. 21-30]; Kohlenberg's
  second-order sampling with its interpolant and a noise analysis showing the minimum noise at quadrature offsets,
  with "bits of resolution irrecoverably lost" for poor offsets [vaughan1991 §III, eqs. 55-58]; and the SNR loss
  from folded noise (§5 below) [vaughan1991 §IV].
- **Kwan 2024**: the relationship between specified guard bands and the actual guard bands implied by the formulas in
  Vaughan et al. and two textbooks is inconsistent ("these errors went un-noticed since 1991"); gives a corrected
  formula for the maximal zone index n with a sampling-frequency tolerance Δs and carrier guard bands [kwan2024
  §§1-4]. Practical point: design with tolerances on both the band and the clock, not on the ideal (BP).

## 3. Nyquist zones and folding arithmetic

Zone n is `[(n - 1)fs/2, n fs/2]`. A real tone at f appears at
`a(f) = |f - fs·round(f/fs)|`, folded into [0, fs/2]; odd zones keep orientation, even zones invert. Computed here
(`scripts/bandpass.py`):

| Tone | fs | Appears at | Zone |
|---|---|---|---|
| 30.0 kHz | 44.1 kHz | 14.1 kHz | 2 (inverted) |
| 24.1 kHz | 44.1 kHz | 20.0 kHz | 2 |
| 40.0 kHz | 48 kHz | 8.0 kHz | 2 |
| 704.6 kHz (a DAC image of 1 kHz at 705.6k) | 44.1 kHz | **1.0 kHz** | 32 (inverted) |
| 700.0 kHz | 705.6 kHz | 5.6 kHz | 2 |

The fourth row is the reason an unfiltered measurement or a downstream device sampling at 44.1k would see the DAC's
image of a 1 kHz tone exactly on top of the tone: images of a tone at f around k·fs_out fold to f at any rate that
divides fs_out.

## 4. Allowed-rate zones (computed here, `scripts/bandpass.py`)

| Band | B | fH/B | Allowed windows (n: fs range) | Zone width at the largest n |
|---|---|---|---|---|
| Upper octave of an 88.2k file, 22.05-44.1 kHz | 22.05 kHz | 2.000 | n=1: fs ≥ 88.2k; n=2: fs = 44.1k exactly (inverted) | 0 (no tolerance) |
| Ultrasonic band of a 192k file, 24-96 kHz | 72 kHz | 1.33 | n=1 only: fs ≥ 192k | — |
| 20-24 kHz strip | 4 kHz | 6.00 | 48k-∞; 24-40k (inv.); 16-20k; 12-13.33k (inv.); 9.6-10k; 8k exactly (inv.) | 0 at n=6; 4.2 % at n=5 |
| First DAC image band of 44.1k content at 705.6k, 685.6-725.6 kHz | 40 kHz | 18.14 | n=2: 725.6-1371.2k ... n=17: 85.36-85.70k; n=18: 80.62-80.66k | 0.045 % at n=18 |
| FM IF, 10.6-10.8 MHz | 200 kHz | 54 | n=2: 10.8-21.2 MHz ... n=53: 407.5-407.7 kHz; n=54: 400 kHz exactly | 0.036 % at n=53 |

The windows narrow as n grows, as `2fL/(n - 1) - 2fH/n`; at the lowest legal rates any clock tolerance or band edge
uncertainty pushes the copies into each other. That is Kwan's tolerance point and the reason practice stays a few
zones above the minimum.

## 5. The three penalties

1. **Noise folding (e).** If white noise of density N0 occupies [0, fH] at the sampler input (no bandpass prefilter),
   every zone folds onto the first: the in-band noise density becomes about `N0·2fH/fs ≈ n·N0`. Loss against an ideally
   prefiltered system: `10 log10(2fH/fs) ≈ 10 log10 n` dB (20 dB for n = 100). Hence the "high-Q bandpass filters
   are needed to remove out-of-band noises" [kwan2024 §2.1.3]. Vaughan, Scott and White give the same law, `D_SNR =
   10 log n` for equal in- and out-of-band noise and n ≫ 1, and measured it: an AM test signal with 0-20 kHz noise,
   sampled at 125 kHz (SNR ≈ 38 dB) and at 1,250 Hz (n ≈ 32, predicted loss ≥ 15 dB), showed ≈ 21 dB, a loss of
   17 dB [vaughan1991 §IV, eqs. 63-64, Fig. 9]. The same arithmetic governs any decimation that is not
   preceded by a good low-pass: the noise of all folded zones adds. For a deterministic signal the worst-case alias of quadrature sampling
   (f and f̂ at rate W) is (1/π) times the L¹ mass outside the band, as for low-pass sampling: [error-bounds.md](error-bounds.md) §3.1, (A-BP).
2. **Jitter.** The jitter error of a tone depends on its frequency, not on where it lands: SNR = -20log10(2π f σ_τ)
   ([error-bounds.md](error-bounds.md) eq. J1) with f the *carrier*, so undersampling a 10.7 MHz IF with 1 ps jitter
   gives 83 dB at best, however low fs is. In second-order (interleaved) sampling the same law appears as the
   interleave timing accuracy: Vaughan et al. need Δk ≈ 0.3 ns for 40 dB alias suppression of a 30 kHz band at
   10.7 MHz, but ≈ 7 ns at 455 kHz [vaughan1991 §III, eq. 62]: the requirement scales with the carrier.
3. **Tolerance.** §4: zone widths of 0.04-4 % at high n.

## 6. Relation to decimation and subband splitting; MQA's folding

- **Decimation is sampling.** Keeping every M-th sample of a sequence is sampling its underlying function at fs/M; the
  zones of the new rate fold onto the first. A decimator's anti-alias filter selects zone 1. A *bandpass* decimator
  selects zone k instead and delivers that band, mirrored if k is even, at the low rate (integer-band decimation);
  this is standard multirate practice (topic 03 owns the structures, `../03-multirate-structures-and-src-code/`).
- **An 88.2k file is two 44.1k files.** The upper octave 22.05-44.1 kHz has fH/B = 2, so (BP) allows exactly
  fs = 44.1k with n = 2 (zero tolerance): the upper band, mirrored, is a 44.1k signal. A two-band (QMF-type) filter
  bank splits a 2fs signal into a low and an inverted high subband, each at fs, and recombines them; with perfect
  reconstruction filters the split is lossless. Zero zone width is why the split needs the filter bank's alias
  cancellation rather than plain bandpass filters.
- **MQA's "folding" (principle; detail is topic 12's).** MQA splits a high-rate signal into a baseband and upper
  subbands and carries the upper band, coded lossily below the noise, in the low bits of a 44.1/48k stream: an "L"
  fold halves 96 → 48 kHz and an "E" fold 192 → 96 kHz, hierarchically [topic 12 `mqa.md` §3-4, from the 2016 public
  description and the patents]. The sampling-theory content is: each fold is (BP) with n = 2 per octave, which is
  lossless only with alias-cancelling filter banks, and any leakage between subbands is aliasing in the sense of
  [error-bounds.md](error-bounds.md) §3. Topic 12 found the measured behaviour to be exactly this kind of aliasing: in
  the undecoded 44.1k layer, 35 and 40 kHz tones of an 88.2k master appear at 9.1 and 4.1 kHz, "barely attenuated"
  (GoldenSound 2021, via topic 12) — the zone-2 fold of §3 (44.1 − 35 = 9.1; 44.1 − 40 = 4.1), which an
  alias-cancelling band-split leaves in the low band for the decoder's band-joiner to cancel; MQA's own texts accept
  aliasing in transition bands by design [topic 12 `mqa.md` §2, §6]. A player that does not decode should treat such
  a file as aliased 44.1/48k PCM (topic 12's recommendation).

## 7. Ultrasonic content and images in an audio chain: where they fold

An upsampling player puts three kinds of energy above 20 kHz: the source's own ultrasonic content (hi-res files), the
noise its shaper or modulator pushes up (topic 06, topic 07), and the DAC's images around multiples of the output rate
(705.6k, 1.41M, ...). Each folds back into the audio band wherever something *samples or mixes* it at a lower rate:

1. **A downstream resampler or decimator** (a device that accepts 705.6k but internally runs at a lower rate, a
   measurement interface, a DSP crossover) folds per §3 unless it filters first. Shaped noise rising to -60 dBFS at
   100-300 kHz folded by a careless 2:1 stage would land in-band with no masking (inference from §5.1 arithmetic).
2. **A DAC's own images** fold into the audio band only through a later sampler (row 4 of the table in §3: an image
   of 1 kHz at 704.6 kHz lands on 1 kHz at 44.1k). A sampling (FFT) analyser folds them; an analogue RMS analyser
   does not fold but integrates them. AES17's measurement low-pass (§4.2.1.1) exists for the second reason: TI's
   note gives "out-of-band components ... accentuated when making measurements on sigma-delta DACs" as the problem
   it solves [ti-slaa114 p. 5], and its spec, as reproduced by a filter builder, is ±0.1 dB to 20 kHz and ≥ 60 dB
   at 24 kHz [itsonlyaudio-aes17, class (d); the standard itself is sold and was not read].
3. **Nonlinearity mixes rather than samples**: intermodulation of two ultrasonic components f1, f2 produces f1 - f2,
   which can be in-band. Class-D amplifiers additionally *sample* their input at their switching frequency (hundreds
   of kHz), so energy near the switching frequency or its multiples folds (inference; topic 08 and topic 11 own the
   hardware side).

## 8. Sub-Nyquist acquisition

For multiband signals with known support, Landau's necessary density gives the minimal average rate as the **total
occupied bandwidth** (the Landau rate), achievable with nonuniform (multicoset) sampling; when the support is unknown
("blind"), the minimal rate is 2NB for N bands of width B, twice the Landau rate [mishali-eldar2009 §II, citing their
earlier work and landau1967]. Mishali and Eldar's modulated wideband converter (mixing with periodic sequences, then
low-pass and slow uniform ADCs) is a practical blind design [mishali-eldar2009 abstract]. Time-interleaved ADCs are
the same theory used the other way: N slow converters with staggered clocks form one fast one, and their timing skews
make the sampling periodic-nonuniform [strohmer-tanner2006 §1]. For audio acquisition none of this is needed: the band
is low and contiguous. Its relevance is conceptual: the minimal rate is set by *occupancy*, not by the highest
frequency, which is the theoretical floor under any scheme (MQA included) that codes sparse ultrasonic content at a
low rate.

## 9. What this means for our chain

1. Every stage that reduces rate (DSD → PCM, 705.6k analysis taps, 48k↔44.1k paths) is a bandpass-sampling event:
   its filter must suppress *every* zone that folds, including the shaped noise of our own modulators; budget the
   folded noise as Σ over zones (§5.1).
2. Do not feed an LNS15-shaped 705.6k stream, or a DSD stream, into anything that resamples internally without
   knowing its filter; the folded ultrasonic noise is the risk (inference).
3. For DAC images, the output rate makes them fall at k·705.6k ± f; they matter only to what follows the DAC
   (analogue filter, amplifier, measurement). Upsampling to 705.6k is what moves them far from the band (the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)
   has the case of a DAC without oversampling).

## 10. Limits
- Kohlenberg 1953 was not read ([still to read](../still-to-read.md)); its result is stated from Vaughan-Scott-White §III. Kwan's claim that
  Vaughan et al.'s guard-band formulas are inconsistent was not re-derived here: Vaughan's eqs. 24-28 are legible in
  the OCR only in part.
- The MQA paragraph (§6) is a principle-level description. Its facts come from topic 12's reading of the patents and
  public descriptions; no MQA primary source was read for this topic.
- The noise-folding and class-D statements are my arithmetic and inference, not measurements.
