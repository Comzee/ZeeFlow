# Dither and noise shaping

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-dither`](../../host/engine/crates/dsp-dither/src/lib.rs). Derivations, other people's curves and dead ends: [dither-notes.md](dither-notes.md).

The host computes in 64-bit numbers, a DAC takes whole numbers of 16 to 32 bits. The last step is therefore rounding, and plain rounding is a distortion: a quiet tone comes out with harmonics or not at all.
**Dither** is a little random noise added before rounding. With triangular dither the distortion becomes a steady, very faint hiss. A **noise shaper** then moves that hiss: less of it where we hear, more of it above. The noise it takes away in one place comes up in another.

**What it is for.** Three kinds of DAC, three jobs:

- **A 24 or 32-bit delta-sigma DAC** (most DACs). Flat dither at 24 bits lies at −142 dBFS or lower, under the noise of [low-noise chips](../research/dsp/06-dither-noise-shaping/word-length-and-the-dac.md) (−127 to −132). Start: `triangular`, 10 dB or more under the chip's noise at 0.6 % of a core for stereo at 1536 kHz.
- **A resistor-ladder DAC.** Its lowest bits are often wrong. Send it fewer bits, 18 to 20, so that the bad ones are never used, and a shaper to make up for the lost ones, best at a high rate.
- **An old 16-bit chip.** Flat 16-bit noise is above the chip's own; at 176.4 kHz a shaper brings it below.

## The choices

| Your DAC and your music | Take | What you gain | What you pay |
| --- | --- | --- | --- |
| 24 or 32 good bits, any rate | **`triangular`** | no distortion, a steady hiss far under the DAC's own | nothing you can hear |
| 16 to 20 good bits, any rate | **[`ladder-quiet`](ladder.md)** | 1 to 9 dB less noise in all than the older shaper with the least audible hiss, at every rate, and at 44.1 and 88.2 kHz 8 to 9 dB less audible hiss too. From 352.8 kHz up some older ones go deeper, [far under hearing](#when-it-matters) | 3 dB more noise in all than `triangular` at 44.1 kHz |
| 16 good bits at 44.1 or 48 kHz, quiet music played loud | [`hearing-16`](dither-follow.md) | the least audible hiss of all: 3 to 4 dB less than `ladder-quiet` | 7 dB more noise in all than `ladder-quiet`, nearly all above 14 kHz |
| the same, and a shaper that uses the music to hide the hiss | [`mask-follow`](mask-follow.md) | the best worst case in our test with 11 pieces: at least 4 dB less audible than any older shaper | 2 dB more noise in all than `hearing-16`, three times the computing |
| the same, and only music that is held, such as strings | [`music-16`](dither-follow.md) | 6 dB less audible than `hearing-16` with quiet strings | for 5 to 10 ms after a sound stops its noise lies bare, in speech up to 6.5 dB over what the music hides; ten times the computing |
| 16 to 20 good bits, and a hiss that must not stop in silence | [`ladder-steady`](ladder-steady.md) | like `ladder-quiet`; at 352.8 kHz 6 dB less noise at 20 to 40 kHz | up to 1 dB more noise in all than `ladder-quiet` |
| an R2R ladder of 16 to 18 good bits, quiet music, and something behind it that blocks direct current | [`ladder-lifted`](ladder.md) | music under −57 dBFS misses the ladder's worst step: errors 13 dB lower at 44.1 kHz, almost 50 at 352.8 | direct current of 0.13 % of full scale at the output |
| an R2R ladder whose step across zero you have measured | [`ladder-measured`](ladder-steady.md#a-dac-you-have-measured) | takes that one error out, for loud and quiet music | a measurement for each channel; a wrong figure adds distortion |

### When it matters

At 16 bits, with a full-scale sine at 105 dB SPL, the noise in the worst hearing band lies this far from the threshold of hearing (dB, under 0 is not heard). "Older" is the one of the older shapers with the lowest figure at that rate. In brackets: noise in all, dBFS.

| kHz | Older | `ladder-quiet` | `hearing-16` | `mask-follow` |
| --- | --- | --- | --- | --- |
| 44.1 | `shelf-9` −6.4 (−87.9) | −14.3 (−90.5) | −17.0 (−83.4) | −16.1 (−81.4) |
| 88.2 | `peak-1` −15.2 (−87.3) | −24.7 (−89.9) | −31.7 (−85.3) | −29.9 (−82.3) |
| 176.4 | `deep-9` −43.0 (−83.6) | −42.4 (−88.7) | −54.9 (−84.3) | −53.8 (−82.4) |
| 352.8 | `slope-5` −60.3 (−83.8) | −51.3 (−91.1) | | |
| 705.6 | `clear-24` −141.5 (−77.8) | −90.0 (−86.8) | | |

So from 88.2 kHz up, or with more than 16 bits, nobody hears a difference between them; take the one with the least noise in all, `ladder-quiet`. If your ears or your tweeters mind treble, take it at 44.1 kHz too. Nobody has listened yet: all figures on this page come from measured words and from models of hearing.

**The older shapers** for 16 to 20 good bits stay as they were: `slope-4` (or `fir-4`) at 88.2 and 96 kHz, `shelf-9` (`deep-9` for more depth, `shelf-1` for the least ultrasound) at 176.4 and 192, `shelf-5` (`deep-5`) at 352.8 and 384, `slope-15` (`slope-5`, `shelf-5`) at 705.6 and 768.

**The bits to set** are those the DAC is truly straight to, not those it accepts. If in doubt take the lower number together with a shaper: in our ladder model one bit too many costs far more than one too few. To find it, play a 1 kHz tone at −120 dBFS through `slope-15` at the
highest rate, look at the DAC's output with an analyser, and take the longest word that shows no harmonics. The setting affects PCM only. Every word from 16 to 32 bits is left-aligned in a signed 32-bit integer. A 19-bit word leaves the low 13 bits zero. It cannot fix errors in the 19 bits that remain.

### The dithers, without shaping

| Name | Noise in all | What you gain | What you pay |
| --- | --- | --- | --- |
| **`triangular`** | 0 dB (the reference) | no distortion, the same hiss whatever plays; the quietest dither with both properties | 4.8 dB more noise than rounding |
| `triangular-high` | 0 dB; −2.7 in 0–20 kHz at 88.2, at best −4.8 | the same, tilted towards high notes | a little more hiss at the top |
| `bell` | +1.2 dB | as clean as `triangular`, almost bell-shaped | 1.2 dB more noise |
| `gaussian` | +3.1 dB | a true Gaussian, clean to 1/10,000 step | 3 dB and about 9 times the computing |
| `rectangular` | −1.8 dB on average | the quietest without distortion | the hiss comes and goes with the music, from nothing to 0 dB |
| `wide-rect` | +2.2 dB | two steps wide, continues on silence, for 24 bits or more | noise varies by 3 dB |
| `bell-narrow` | −1.1 dB; −2.7 in silence | no distortion, 1.1 dB quieter than `triangular` | the hiss moves by 2.8 dB with the music |
| `treble` | −1.7 dB | −3.7 dB to 20 kHz at 88.2, much quieter on silence | noise varies with the music |
| `rounding` | −4.8 dB | words that already fit pass bit for bit | distortion with everything else; a −110 dBFS tone vanishes at 16 bits |

These powers assume a busy signal with uniformly distributed fractions of a step. The [notes](dither-notes.md#dither-levels) give the figures on silence.

### The shapers

Measured on the running code, 16-bit words, dB against `triangular`. "Ear" weighs the noise by the threshold of hearing. "Peak" is the highest point of the noise, "After 100 kHz" what a DAC with a second-order 100 kHz output filter lets through. For `rise-1`, `tilt-4`, `step-5` and `step-9` the columns "Ear" and "After 100 kHz" are calculated from the filter ([`published.py`](../../host/engine/crates/dsp-dither/design/published.py)).

| Rate | Name | 0–10 kHz | 0–20 kHz | Ear | 20–40 kHz | Noise in all | Peak | After 100 kHz |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 88.2 | **`slope-4`** | −6.4 | −5.2 | −10.2 | +7.3 | +5.0 | +8 | +4.9 |
| | `fir-4` | −7.8 | −7.5 | −8.4 | +7.0 | +5.0 | +10 | +4.9 |
| | `shelf-1` | −7.8 | −2.2 | −10.9 | +4.8 | +3.0 | +6 | +3.0 |
| | `peak-1` | −10.5 | −6.0 | −11.8 | +6.4 | +5.9 | +14 | +5.8 |
| | `tilt-4` | −8.1 | −5.0 | −8.8 | +5.0 | +3.5 | +9 | +3.5 |
| | `rise-1` | −7.8 | −6.9 | −7.9 | +2.2 | +6.0 | +19 | +5.9 |
| 176.4 | `shelf-1` | −13.7 | −7.8 | −16.9 | +0.2 | +3.0 | +6 | +2.2 |
| | `peak-1` | −12.6 | −10.5 | −13.0 | −3.8 | +5.9 | +14 | +4.6 |
| | **`shelf-9`** | −23.3 | −23.1 | −21.2 | +7.6 | +6.8 | +8 | +6.2 |
| | `deep-9` | −34.8 | −30.3 | −37.4 | +10.9 | +9.7 | +12 | +9.2 |
| | `tilt-4` | −9.1 | −8.1 | −9.2 | −3.2 | +3.6 | +9 | +2.5 |
| | `rise-1` | −8.0 | −7.8 | −8.0 | −6.2 | +5.9 | +19 | +4.4 |
| 352.8 | **`shelf-5`** | −29.7 | −30.4 | −30.0 | +2.7 | +4.2 | +5 | +1.4 |
| | `deep-5` | −47.3 | −35.5 | −46.8 | +3.4 | +5.7 | +7 | +2.9 |
| | `slope-15` | −39.5 | −39.4 | −41.9 | −9.1 | +8.0 | +10 | +4.1 |
| | `step-5` | −39.8 | −11.8 | −39.3 | +4.8 | +3.7 | +6 | +1.3 |
| | `step-9` | −26.9 | −23.7 | −29.5 | +5.3 | +3.7 | +9 | +1.9 |
| 705.6 | **`slope-15`** | −53.1 | −49.1 | −56.0 | −33.8 | +8.0 | +10 | −3.0 |
| | `slope-5` | −68.5 | −48.1 | −70.8 | −26.6 | +9.5 | +16 | +0.3 |
| | `shelf-5` | −54.1 | −54.9 | −54.3 | −8.9 | +4.4 | +5 | −2.3 |
| | `deep-5` | −49.9 | −47.4 | −51.5 | −32.6 | +5.7 | +7 | −1.7 |
| | `step-5` | −46.1 | −39.9 | −52.1 | −8.8 | +3.7 | +6 | −2.3 |
| | `step-9` | −31.4 | −26.8 | −34.7 | −22.0 | +3.7 | +9 | −1.6 |

Every option at every rate, for your word length: `cargo run --release --example requantise -- --table --bits 20`.

**How to read it.**

- **Depth against the DAC's own noise.** With 16 bits at 176.4 kHz `shelf-9` leaves −123 dBFS, 13 dB under the noise of the 16-bit chip it is for (TDA1541A, −110). `deep-9` goes 7 dB lower for 3 dB more noise in all; at the chip's output the two differ by about 0.2 dB. With 20 bits at 705.6 kHz every shaper
  in the table is below −175 dBFS, 40 dB under any DAC, except `step-5` (−170) and `step-9` (−157). There the shapers differ mainly **above** 20 kHz.
- **Above 20 kHz.** `shelf` starts right at 20 kHz and has a flat upper band. `slope` keeps 20 to 50 kHz clean, where DAC filters and amplifiers still pass everything, and puts the noise above 90 kHz, where they do not. `slope-15` does that without the 16 dB
  peak of `slope-5`. In theory less noise just above 20 kHz leaves less for an amplifier's or a DAC's non-linearity to fold back into the audible band; how much depends on the model.
- **Following the rate or the ear.** `shelf-*`, `slope-4` and `slope-15` end their quiet band at 20 kHz at every rate, and at 44.1 and 48 kHz they shrink it to 10 kHz. `deep-*`, `step-*`, `tilt-4`, `peak-1`, `rise-1`, `fir-4` and `slope-5` keep their shape and stretch with the rate. The lowest rate each is offered at is one where it lowers the noise, or, for `step-*`, one with a published curve.
- **At 44.1 and 48 kHz there is no room above.** Every shaper then makes 0 to 20 kHz louder as a whole; `slope-4` still lowers what the ear hears by 5 dB. With 16 bits that is a change at −93 dBFS, with 24 bits at −142.

**For ladder DACs** and all others with 16 to 20 good bits there are newer shapers: [`ladder-quiet` and `ladder-lifted`](ladder.md), [`ladder-steady` and `ladder-measured`](ladder-steady.md), and up to 192 kHz [`hearing-16` and `music-16`](dither-follow.md) and [`mask-follow`](mask-follow.md).

One more shaper for 705.6 and 768 kHz has a page of its own: [`clear-24`](clear.md#the-shaper), 24th order, the deepest to 20 kHz, with more noise above 150 kHz; and `clear-24-even`, with the noise in all of `slope-5`.

### Fixed shapes

Four shapers follow published noise curves. Their shape is fixed in fractions of the sample rate, and they are offered from 88.2 kHz. The [notes](dither-notes.md#fixed-shapes) give the fits and uncertainties.

- **`rise-1`**: silent at digital zero, with noise that varies with the music. Its peak at half the rate is +19 dB. Avoid it on equipment sensitive to ultrasound.
- **`tilt-4`**: a gentle, even tilt from −9 to +9 dB. It makes 1.5 dB less noise in all than `slope-4` and `fir-4` at 88.2 kHz.
- **`step-5`**: a step at a seventeenth of the rate, flat above. At 705.6 kHz the step is at 40 kHz.
- **`step-9`**: a step at a thirteenth of the rate, with a 9 dB peak behind it. At 352.8 kHz the peak is at 36 kHz.

From 88.2 to 192 kHz `step-5` and `step-9` make 0 to 20 kHz louder than `triangular` does, by 3 to 4 dB at 88.2 kHz and 1 dB at 192. Use them from 352.8 kHz on. For depth to 20 kHz at 176.4 and 192 kHz there is `shelf-9`.

### Cost

Stereo at 1536 kHz, 32-bit words, blocks of 1024 frames on one core. These are the best times in short runs of an optimised build. The memory column includes both quantisers with their filters, generator and reset state. It excludes the caller’s buffers. There is no added delay or allocation in the sample loop.

| Modes | ns per channel sample | Stereo, share of one core | Stereo, bytes |
| --- | --- | --- | --- |
| `rounding` | 1.3 | 0.4 % | 32 |
| `rectangular`, `triangular`, `wide-rect` | 1.8–1.9 | 0.5–0.6 % | 160 |
| `triangular-high`, `treble` | 1.9 / 3.8 | 0.6 / 1.2 % | 192 |
| `bell`, `bell-narrow` | 3.7 | 1.1 % | 160 |
| `gaussian` | 18.2 | 5.6 % | 160 |
| Order 1 | 4.7 | 1.5 % | 256 |
| Order 4 | 5.9–6.1 | 1.8–1.9 % | 352 |
| Order 5 | 6.7 | 2.1 % | 448 |
| Order 9 | 8.5 | 2.6 % | 640 |
| Order 15 | 10.9 | 3.3 % | 928 |

Timings depend on the processor. `cargo run --release --example speed` times one channel at 768 kHz. A channel cannot be split over cores, but each channel can have its own. The registry designs the filter once and advances the generator by one jump between channels.

## How it works

### The loop

    owed  = what the filter makes of all earlier errors
    word  = round(x + owed + dither)
    error = word - x - owed

The music passes with a gain of exactly 1; only the error is filtered. The filter is a chain of second-order sections, each of which passes its present input unchanged, so `owed` is the sum of their first memories. Three rules make it safe with any input:

- **Clip the word outside the loop.** A clipped word cannot drive the filter into overload. At 176.4 kHz and above a shaper can [return up to four lost steps](dither-notes.md#clipped-crests) on the same crest. This takes no look-ahead and stops at a drop to silence.
- **NaN counts as silence, more than full scale as full scale.**
- **Independent generator streams per channel.** The shapers use triangular dither. Only `rise-1` uses a single rectangular draw, which lets its hiss follow the music.

**Leave 0.01 dB of headroom.** A full-scale 997 Hz sine clips a few words per crest. With `slope-15` and 20 bits at 705.6 kHz the audio-band error rises from about −179 to −171 dBFS. Without the return of lost steps it would be −152. The usual −3 dB covers it.

### The dithers

`triangular` is the difference of two random numbers one step wide. `triangular-high` is the difference of each number and the one before. `bell` adds the number of ones in 64 random bits to a triangle: the sum looks like a Gaussian and keeps the two exact properties of the triangle, which a Gaussian never
has. `bell-narrow` adds the same coins, in a smaller size, to one random number: this keeps the first property, no distortion, and gives up the second, steady noise. `wide-rect` is one random number two steps wide. `treble` repeats its last value with the sign turned five times out of eight and draws
a new one otherwise ([notes](dither-notes.md#alternating-dither)). `gaussian` has to be 0.65 step wide before its flaws are negligible ([`dithers.py`](../../host/engine/crates/dsp-dither/design/dithers.py)).

### The shapers

- **`shelf-*`** come from one short routine without tables: a Chebyshev type II high-pass. Order, band edge and height fix it. It is flat above the edge, which is the cheapest way to pay for a given depth, and comes within a few dB of the [limit no filter can pass](../research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md).
- **`slope-4`** and **`slope-15`** are two such shelves in a row, one with a low edge and one with a high.
- **`deep-*`** start as a shelf whose zeros, the frequencies of no noise, are pulled towards 0 Hz. That buys depth below 10 kHz, where the ear is keenest, and gives some up at 20 kHz.
- **`fir-4`** is a least-squares filter with four taps. **`peak-1`** is (1 − 0.65/z) / (1 + 0.65/z).
- **`slope-5`** follows the published noise curve of a well-known fifteenth-order shaper within 1.1 dB. It started with fifteen orders; ten of them only add depth below 1 kHz, where the noise is already 140 dB down, so we left them out.
- **`rise-1`**, **`tilt-4`**, **`step-5`** and **`step-9`** are fits to [published curves](dither-notes.md#beside-the-published-curves): one zero and one pole; four zeros; five zeros and five poles; nine zeros and two poles.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Triangular dither, two steps wide, is the quietest clean one | Wannamaker, [*The Theory of Dithered Quantization*](https://uwspace.uwaterloo.ca/items/3e8336cc-a6ea-43c9-bdbc-7256bfdbcca8), 1997, theorem 4.11; [our survey](../research/dsp/06-dither-noise-shaping/quantisation-and-dither-theory.md) |
| Differenced dither; triangular dither inside a loop | the same, corollaries 5.1 and 5.3; [our survey](../research/dsp/06-dither-noise-shaping/dither-in-noise-shapers-and-multichannel.md) |
| Rectangular dither; total error = dither + 1/12 step² | Lipshitz, Wannamaker, Vanderkooy, "Quantization and Dither: A Theoretical Survey", JAES 40(5), 1992 |
| Error feedback | C. C. Cutler, [US 2,927,962](https://patents.google.com/patent/US2927962A/en), filed 1954, granted 1960 |
| Gain in dB averages to zero; a flat shelf is cheapest | Gerzon and Craven, AES preprint 2822, 1989, through [our survey](../research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md) |
| Chebyshev type II as a noise shaper | R. Schreier, documentation of the Delta-Sigma Toolbox (`synthesizeChebyshevNTF`); the idea only |
| Random numbers: xoshiro256++, channels 2¹²⁸ values apart | Blackman and Vigna, [arXiv:1805.01407](https://arxiv.org/abs/1805.01407) and [their page](https://prng.di.unimi.it/); jump checked without their constants by `design/generator.py` |
| Seeding by SplitMix64 | Steele, Lea, Flood, OOPSLA 2014 |
| `bell`; width of `gaussian` | new here: `design/dithers.py` |
| Heights of `shelf-5`, `shelf-9`; splits of `slope-4`, `slope-15` | new here: [`design/choices.py`](../../host/engine/crates/dsp-dither/design/choices.py) states each rule and prints the search |
| `fir-4`, `peak-1`, pulled zeros of `deep-*` | new here: [`design/constants.py`](../../host/engine/crates/dsp-dither/design/constants.py) and the [notes](dither-notes.md) |
| Rule behind the poles of `slope-5` (each stage 2/k! of the one before) | new here: a guess that fits the published curve, see the notes |
| Threshold of hearing | ISO 389-7:2005, through [our survey](../research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md) |
| Which rate and word for which DAC | our figures, with [HQPlayer's manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.4, and its author's [public advice](https://community.roonlabs.com/t/261032/1430) on finding the bits |
| Curves behind `bell-narrow`, `tilt-4`, `step-5`, `step-9` | Archimago, [2019](http://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html) and [2022](http://archimago.blogspot.com/2022/02/using-mele-mini-pc-for.html); the designs are ours: [`design/published.py`](../../host/engine/crates/dsp-dither/design/published.py) |
| `wide-rect` and `treble` | new here, from the same two pages: [Dither levels](dither-notes.md#dither-levels) and [alternating dither](dither-notes.md#alternating-dither) |
| `rise-1` | new here: [fit](dither-notes.md#fixed-shapes) to Archimago 2019 |
| Return of lost steps at full scale | new here: [clipped crests](dither-notes.md#clipped-crests) |

Closest to the public measurements of the options in the manual are `rounding` (none), `wide-rect` (RPDF), `triangular` (TPDF), `bell-narrow` (Gauss1), `treble` (shaped), `rise-1` (NS1), `tilt-4` (NS4), `step-5` (NS5), `step-9` (NS9) and `slope-5` (LNS15). Apart from `rounding`, for which there is
no curve, they lie within 1.3 dB rms at every rate with a published curve ([comparison](dither-notes.md#beside-the-published-curves)). The internal designs of the public options are unknown.

## Other balances

For each order the choices also include two designs for depth or low total noise.

| | `shelf-1/5/9`, `slope-4/15` | `peak-1`, `fir-4`, `deep-5/9`, `slope-5` |
| --- | --- | --- |
| Aim | quiet to 20 kHz at every rate, least noise in all | deep at the rate each was made for |
| Design | from formulas at start, any rate | `deep-*` from formulas, the others fixed tables |
| Time per sample, 15th order | `slope-15` 11 ns | `slope-5` 7 ns; 21 ns with all fifteen poles |

Start: the first of each pair, with 1.5 to 3 dB less noise in all. The second is up to 18 dB deeper below 10 kHz, from 176.4 kHz on at levels under the noise of the chips named above. `slope-4` and `fir-4` make the same noise in all; weighted by the threshold of hearing `slope-4` is 2 dB lower at 88.2 kHz. All run in the same loop. For the twenty modes included in the 60-digit reference, all 264,000 words agree. Every mode is tested through the registry, and a pinned sum of its words shows any change.

## Open

- Measurements at the output of a DAC. The figures for ladder DACs come from a static model ([`ladder.py`](../../host/engine/crates/dsp-dither/design/ladder.py)) without glitches and settling. Errors of a ladder's **upper** bits stay with every setting here.
- The effect of ultrasonic noise at these levels in a given amplifier or DAC.
- Listening comparisons of all options.
- On another computer system the last digit of a coefficient could differ, which would change single words but not the noise.
