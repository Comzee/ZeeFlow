# Decimation as controlled aliasing; undersampling; alias cancellation

**Summary.** Every decimator aliases; the design question is where and how much. Allowing folds only into a band that is thrown
away or not promised makes the last filter of a 64 fs chain four times cheaper and the whole chain about three times (computed here; the
same factor of four is in Crochiere and Rabiner's 1981 tutorial). That saving, not carelessness, is why ADCs and good mastering converters
fold 22-24 kHz onto 20-22 kHz. Radio undersampling is the same arithmetic with an empty band to fold into; baseband audio has none.
Folding can be undone in one case only: when the other half of the split is kept (filter banks, MDCT codecs, MQA with its decoder).

## Contents
1. The rule, and the three targets a decimator can have
2. What permission to fold is worth, in taps and multiplications
3. CIC stages: folding into the nulls
4. The last stage: folding into the music
5. Where audio converters fold on purpose (table)
6. Undersampling: bandpass sampling, its price, and why baseband audio cannot use it
7. Folding that is cancelled: two-band splits, MDCT, MQA
8. Folding used as an effect
9. Consequences for our chain
10. Limits

Theory home: `../01-sampling-theory/bandpass-sampling.md` (bandpass theorem, Nyquist zones, allowed-rate windows,
noise folding, MQA folding as subband splitting). This file holds the decimation-design view. Computations:
[calc-ctrlalias, `scripts/controlled_aliasing.py` + `.out`] unless another key is given.

---

## 1. The rule, and the three targets

Decimating to the rate `fs` moves every input frequency f to |f − k·fs|, folded into [0, fs/2]. A decimation filter's job is therefore
not "remove everything above fs/2" but "remove everything that would land on a frequency we care about" (class (a)).
With a band 0-`f_p` to be protected, there are three targets:

| Target | Condition | Who uses it |
|---|---|---|
| **No fold at all** | stopband from fs/2 | CS5397, dCS FILT1, WaveLab, r8brain, SoX `-v -s` |
| **Fold only above f_p** | stopband from fs − f_p | half-band ADC stages, Saracon, RX default, SoX `-a`; every intermediate stage of a chain |
| **Fold, but keep it weak** | a limit on the alias at each frequency, set by the signal's spectrum | MQA's kernels, moving averages, dCS's higher filter numbers |

The first two protect 0-`f_p` equally well. They differ only in the band between `f_p` and fs/2: empty or attenuated in the first case, a mixture in the second.
Crochiere and Rabiner set out both choices in 1981 as aliasing "into the transition band" allowed or not [crochiere-rabiner1981].

## 2. What permission to fold is worth

**One stage, 88.2 → 44.1 kHz, flat to 20 kHz** (Kaiser-window designs):

| Stopband depth | no fold (stopband 22.05 kHz) | fold above 20 kHz (24.1 kHz) | the same as a half-band: nonzero taps |
|---|---|---|---|
| 80 dB | 217 taps | 109 | 56 |
| 100 dB | 277 | 139 | 71 |
| 120 dB | 337 | 169 | 86 |
| 150 dB | 427 | 215 | 109 |

Permission to fold doubles the transition band, which halves the length. The transition is then centred on fs/2, so the filter can be a true half-band, in which every second
tap is zero: another factor of two. **Four times cheaper, for any depth.** Crochiere and Rabiner's worked example (a 100:1 decimator)
shows the same: forbidding the fold raises its last stage from 16.25 to 65 multiplications per second, because the transition "is effectively reduced by a factor
of two and it can no longer be a half-band design" [crochiere-rabiner1981].

**A whole chain, 2.8224 MHz → 44.1 kHz in six 2:1 stages, 120 dB, 0-20 kHz kept:**

| Design | Multiplications per output sample |
|---|---|
| single stage, no fold | 10,747 |
| six stages, no stage folds | 2,603 |
| six stages, each folds only above 20 kHz, half-bands | **788** |

The early stages gain the most in comparison (11 to 17 nonzero taps against 35 to 59) and fold into bands that later stages remove, so there the
permission costs nothing. In the **last** stage nothing comes after to clean up. There it is a real trade: 86 taps
against 337, paid for with a mixed band above 20 kHz. A chip designer in 1990 had good reason to take it; a program on a modern
computer has none.

## 3. CIC stages: folding into the nulls

Hogenauer's integrator-comb filter (1981) needs no multipliers and no coefficient storage. It has nulls at the multiples of its output rate, exactly where the bands
that fold onto 0 Hz lie. He gives the design rule used since: the worst folding is at the lower edge of the first such band, f = 1 − f_c in units of the output rate
[hogenauer1981]. For 2.8224 MHz → 352.8 kHz, protecting 0-20 kHz:

| Order N | worst fold onto 0-20 kHz | droop at 20 kHz | modulator noise folded into 0-20 kHz, relative to what was there: 2nd-order / 3rd / 5th-order modulator |
|---|---|---|---|
| 2 | −48 dB | −0.09 dB | +8.5 / +41 / +107 dB |
| 3 | −73 | −0.14 | −21 / +8.5 / +73 |
| 4 | −97 | −0.18 | −48 / −21 / +40 |
| 5 | −121 | −0.23 | −74 / −48 / +8.5 |
| 6 | −145 | −0.27 | −100 / −73 / −21 |
| 7 | −170 | −0.32 | −125 / −99 / −47 |

The last column is the known rule "one order more than the modulator", with numbers. A CIC of order L leaves the folded noise 8.5 dB **above** the noise of an L-th order
modulator, order L + 1 puts it about 21 dB under, L + 2 about 47 dB under (ideal noise shaping (1 − z⁻¹)^L; real modulators flatten out at
high frequency, which makes the table pessimistic). The droop is smooth and is made up in a later stage.

## 4. The last stage: folding into the music

The size of the fold in the final stage is computed per chip in `adc-and-decimation-chains.md` §4 and measured on music in `spectral-forensics.md` §1. In short: a half-band puts the fold 21-24 dB under
the music at 21-21.5 kHz and 6.5-7.4 dB under it at 21.5-22.05 kHz; the wider "sharp" filters of current chips 10-14 and 3-4 dB. Dunn described this in 1998, with a table of six
parts and the judgement that the direct effect is inaudible to those who cannot hear above 18 kHz [dunn-1998]. The fold can matter indirectly, through intermodulation in what follows,
or if a later step brings the band down.

## 5. Where audio converters fold on purpose

| Stage | What folds where | Why it is accepted | Evidence |
|---|---|---|---|
| CIC (sinc^N) at 64-256 fs | shaped noise near multiples of the stage's output rate folds to its baseband | the nulls sit on those multiples | §3 |
| Intermediate half-bands (8 fs, 4 fs) | the transition band folds into the next transition band | the last stage removes it | §2 |
| **Final half-band (2 fs → fs)** | 22.05-24.1 kHz folds onto 20-22.05 kHz, −6 dB at fs/2 | cost and delay; music is weak there | datasheets, `adc-and-decimation-chains.md` §3 |
| Asymmetric "sharp" final stages (AKM 0.458/0.581, Cirrus 0.47/0.58) | onto 18.5-22.05 kHz, less attenuated | shorter filter, passband to 21 kHz | same |
| "Non-aliasing" modes (CS5397; ESS apodizing) | nothing | early roll-off is the price | same |
| Low-latency filters (AK5397 short delay, PCM4222 low delay) | like the asymmetric ones | latency in live use | same |
| Moving-average ADC decimator (Ayre QA-9 "Listen") | everything above fs/2, weakly attenuated | no ringing at all | maker's statement and an independent impulse capture, `adc-and-decimation-chains.md` §3 |
| MQA encoder, 2018 encodes | 22-34 kHz folds onto 10-22 kHz, only 14 dB down at 10 kHz | short kernels; the decoder can cancel it (§7) | measured, `mqa.md` §6.1 |
| Mastering SRCs with a half-band edge (Saracon, RX default, Pro Tools) | 22.05-23.6 kHz folds onto 20.5-22.05 kHz | less ringing, say the reviews | `downsampling-and-mastering-src.md` §3.1 |
| Fast SRC presets (SoX `-q`, `-a`; FFmpeg default) | −0.5 to −32 dB near fs/2 | speed | `downsampling-and-mastering-src.md` §4 |

## 6. Undersampling

**The theorem.** A band `f_L`-`f_H` of width B can be sampled without overlap at any rate in 2f_H/n ≤ fs ≤ 2f_L/(n − 1), for integer n up to f_H/B. Vaughan, Scott and White
(1991) made it a design tool, with three warnings: the minimum rate 2B is "pathological", since any error in the rate or the band position causes overlap, so guard bands are needed; noise
from all the folded zones adds up in the baseband; and practical filters leave alias noise that has to be budgeted [vaughan1991].

**The price** (computed):
- *Noise.* If white noise ahead of the sampler is not filtered to the wanted zone, n folded zones cost 10·log10(n): 3 dB for two, 10 dB for ten, 17.3 dB for the 54 zones that a
  200 kHz wide FM channel at 10.7 MHz allows at the minimum rate.
- *Jitter.* It acts at the input frequency, not at the output frequency. 10 ps rms limits a full-scale tone to 118 dB at 20 kHz, but to 63 dB at 10.7 MHz.

**Why baseband audio cannot use it.** For 20 Hz-20 kHz, f_H/B is 1.001, so n = 1 is the only choice: fs ≥ 40 kHz. A split band could: 10-20 kHz alone fits a 20 kHz
rate exactly, with the spectrum reversed, and 22.05-44.1 kHz alone fits 44.1 kHz. Both are the pathological minimum case, so a real filter always folds something at the band edges. That is where a filter bank comes in.

## 7. Folding that is cancelled

A two-band split sends the low and the high half of the spectrum to two streams at half the rate. Each stream alone is aliased around the split frequency. With matching filters (a power-complementary
pair, Smith and Barnwell's design) the two alias terms are equal and opposite, and vanish when the bands are joined. The time-domain version of the same idea (Princen and Bradley, 1986) is the MDCT in
MP3, AAC, Vorbis and Opus. Computed for 88.2 kHz split into 2 × 44.1 kHz:

| 24.1 kHz tone, 32-tap filters | Tone | Its alias at 20.0 kHz |
|---|---|---|
| low band played alone | (absent) | **−13.0 dB** |
| both bands joined, untouched | 0.00 dB | −293 dB |
| both joined, high band rounded to 8 bits | 0.00 dB | −91 dB |
| both joined, high band turned down 6 dB | −5.6 dB | −19.3 dB |
| high band lost | −26 dB | −13.2 dB |

With 64 taps the alias in the low band alone falls to −41 dB, and the other rows follow it. Three lessons:
1. **The folded content in one band is not damage as long as the other band is there.** This is the correct reply to "MQA's 44.1 kHz layer is aliased, so the decoded file is too"; it does not follow.
2. **Without the decoder the alias is simply there**, at the level the split filter sets. Short split filters give a loud one. That is what `mqa.md` §6.1 measured, and why the undecoded file is the one to criticise.
3. **Cancellation is as good as the match between the bands.** Any gain change, equaliser or heavy quantisation of one band brings the alias back. This is one reason why MQA forbids processing
   before decoding, and why lossy codecs produce alias-like artefacts when they quantise neighbouring bands differently.

## 8. Folding used as an effect

"Bit-crusher" and sample-rate-reduction effects decimate without a filter, or with a poor one, because the inharmonic folded partials are the wanted sound; early samplers did it by
necessity (class (f), general knowledge; no source read for this topic). For a player this means only that heavy, inharmonic folding inside a recording may be intended. It is part of the music
and nothing should try to repair it.

## 9. Consequences for our chain (class (f))

1. Our own decimators (DSD → PCM, any downward stage) should meet the first target, no fold at all, in their **last** stage; intermediate stages may fold freely into bands a later stage removes.
2. On playback of 44.1 kHz recordings, treat 20-22.05 kHz as possibly mixed (`adc-and-decimation-chains.md` §9). That is the case for offering an early roll-off, not for imposing it.
3. Never fold on purpose in our own path to save cost: topic 10 measured a 2^20-tap ×16 FFT convolution at 40-80× real time per core at 705.6 kHz
   (`../10-numerics-realtime-implementation/benchmarks-measured-here.md`).
4. If a split-band structure is ever used to save work, never equalise or change the volume between split and join.

## 10. Limits

- Kaiser-window lengths, not optimal equiripple ones (those are 10-15 % shorter); the ratios hold.
- Multiplications are counted without sharing symmetric taps, in both designs.
- The CIC noise table assumes an ideal N-th order noise shape.
- The two-band example uses one filter family; it illustrates the mechanism, and does not model MQA's lifting split.
