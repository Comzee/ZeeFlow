# Dither and noise shaping

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-dither`](../../host/engine/crates/dsp-dither/src/lib.rs). Derivations, other people's curves and dead ends: [dither-notes.md](dither-notes.md).

The host computes in 64-bit numbers, a DAC takes whole numbers of 16 to 32 bits. The last step is therefore rounding, and plain rounding is a distortion: a quiet tone comes out with harmonics or not at all.
**Dither** is a little random noise added before rounding. It turns the distortion into a steady, very faint hiss. A **noise shaper** then moves that hiss: less of it where we hear, more of it above. The noise it takes away in one place comes up in another.

**What it is for.** Three kinds of DAC, three jobs:

- **A 24 or 32-bit delta-sigma DAC** (most DACs). Flat dither at 24 bits lies at −142 dBFS or lower, under the noise of [low-noise chips](../research/dsp/06-dither-noise-shaping/word-length-and-the-dac.md) (−127 to −132). Start: `triangular`, 10 dB or more under the chip's noise at 0.2 % of a core.
- **A resistor-ladder DAC.** Its lowest bits are often wrong. Send it fewer bits, 18 to 20, so that the bad ones are never used, and a shaper at a high rate to make up for the lost ones.
- **An old 16-bit chip.** Flat 16-bit noise is above the chip's own; at 176.4 kHz a shaper brings it below.

## The choices

| Your DAC | At 44.1, 48 | 88.2, 96 | 176.4, 192 | 352.8, 384 | 705.6, 768 and up |
| --- | --- | --- | --- | --- | --- |
| takes 24 or 32 good bits | **`triangular`** | **`triangular`** | **`triangular`** | **`triangular`** | **`triangular`** |
| 16 to 20 good bits | `triangular`, or `slope-4` | **`slope-4`** | **`shelf-9`** | **`shelf-5`** | **`slope-15`** |
| the same, another balance | | `fir-4` | `deep-9`, more depth; `shelf-1`, least ultrasound | `deep-5`, more depth | `shelf-5`, least noise in all; `slope-5`; `deep-5` |

**The bits to set** are those the DAC is truly straight to, not those it accepts. If in doubt take the lower number together with a shaper: in our ladder model one bit too many costs far more than one too few. To find it, play a 1 kHz tone at −120 dBFS through `slope-15` at the
highest rate, look at the DAC's output with an analyser, and take the longest word that shows no harmonics.

### The dithers, without shaping

| Name | Noise in all | What you gain | What you pay |
| --- | --- | --- | --- |
| **`triangular`** | 0 dB (the reference) | no distortion, the same hiss whatever plays; the quietest dither with both properties | 4.8 dB more noise than rounding |
| `triangular-high` | 0 dB; −2.7 in 0–20 kHz at 88.2, at best −4.8 | the same, tilted towards high notes | a little more hiss at the top |
| `bell` | +1.2 dB | as clean as `triangular`, almost bell-shaped | 1.2 dB more noise |
| `gaussian` | +3.1 dB | a true Gaussian, clean to 1/10,000 step | 3 dB and about 9 times the computing |
| `rectangular` | −1.8 dB on average | the quietest without distortion | the hiss comes and goes with the music, from nothing to 0 dB |
| `rounding` | −4.8 dB | words that already fit pass bit for bit | distortion with everything else; a −110 dBFS tone vanishes at 16 bits |

### The shapers

Measured on the running code, 16-bit words, dB against `triangular`. "Ear" weighs the noise by the threshold of hearing. "Peak" is the highest point of the noise, "After 100 kHz" what a DAC with a second-order 100 kHz output filter lets through.

| Rate | Name | 0–10 kHz | 0–20 kHz | Ear | 20–40 kHz | Noise in all | Peak | After 100 kHz |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 88.2 | **`slope-4`** | −6.4 | −5.2 | −10.2 | +7.3 | +5.0 | +8 | +4.9 |
| | `fir-4` | −7.8 | −7.5 | −8.4 | +7.0 | +5.0 | +10 | +4.9 |
| | `shelf-1` | −7.8 | −2.2 | −10.9 | +4.8 | +3.0 | +6 | +3.0 |
| | `peak-1` | −10.5 | −6.0 | −11.8 | +6.4 | +5.9 | +14 | +5.8 |
| 176.4 | `shelf-1` | −13.7 | −7.8 | −16.9 | +0.2 | +3.0 | +6 | +2.2 |
| | `peak-1` | −12.6 | −10.5 | −13.0 | −3.8 | +5.9 | +14 | +4.6 |
| | **`shelf-9`** | −23.3 | −23.1 | −21.2 | +7.6 | +6.8 | +8 | +6.2 |
| | `deep-9` | −34.8 | −30.3 | −37.4 | +10.9 | +9.7 | +12 | +9.2 |
| 352.8 | **`shelf-5`** | −29.7 | −30.4 | −30.0 | +2.7 | +4.2 | +5 | +1.4 |
| | `deep-5` | −47.3 | −35.5 | −46.8 | +3.4 | +5.7 | +7 | +2.9 |
| | `slope-15` | −39.5 | −39.4 | −41.9 | −9.1 | +8.0 | +10 | +4.1 |
| 705.6 | **`slope-15`** | −53.1 | −49.1 | −56.0 | −33.8 | +8.0 | +10 | −3.0 |
| | `slope-5` | −68.5 | −48.1 | −70.8 | −26.6 | +9.5 | +16 | +0.3 |
| | `shelf-5` | −54.1 | −54.9 | −54.3 | −8.9 | +4.4 | +5 | −2.3 |
| | `deep-5` | −49.9 | −47.4 | −51.5 | −32.6 | +5.7 | +7 | −1.7 |

Every option at every rate, for your word length: `cargo run --release --example requantise -- --table --bits 20`.

**How to read it.**

- **Depth against the DAC's own noise.** With 16 bits at 176.4 kHz `shelf-9` leaves −123 dBFS, 13 dB under the noise of the 16-bit chip it is for (TDA1541A, −110). `deep-9` goes 7 dB lower for 3 dB more noise in all; at the chip's output the two differ by about 0.2 dB. With 20 bits at 705.6 kHz every shaper
  in the table is below −175 dBFS, 40 dB under any DAC. There the shapers differ mainly **above** 20 kHz.
- **Above 20 kHz.** `shelf` makes the least noise in all and starts right at 20 kHz. `slope` keeps 20 to 50 kHz clean, where DAC filters and amplifiers still pass everything, and puts the noise above 90 kHz, where they do not. `slope-15` does that without the 16 dB
  peak of `slope-5`. In theory less noise just above 20 kHz leaves less for an amplifier's or a DAC's non-linearity to fold back into the audible band; how much depends on the model.
- **Following the rate or the ear.** `shelf-*`, `slope-4` and `slope-15` end their quiet band at 20 kHz at every rate, and at 44.1 and 48 kHz they shrink it to 10 kHz. `deep-*`, `peak-1`, `fir-4` and `slope-5` keep their shape and stretch with the rate; they are offered only from the rate where they do no harm.
- **At 44.1 and 48 kHz there is no room above.** Every shaper then makes 0 to 20 kHz louder as a whole; `slope-4` still lowers what the ear hears by 5 dB. With 16 bits that is a change at −93 dBFS, with 24 bits at −142.

One more shaper for 705.6 and 768 kHz has a page of its own: [`clear-24`](clear.md#the-shaper), 24th order, the deepest to 20 kHz, with more noise above 150 kHz.

### Cost

One channel, one core of an i9-12900K, `cargo run --release --example speed`. The time per sample does not depend on the rate; memory is below 1 kB per channel, there is no delay, and nothing is allocated while it runs.

| | ns per sample | Share of a core at 768 kHz |
| --- | --- | --- |
| `rounding`, `rectangular`, `triangular`, `triangular-high` | 2 to 3 | 0.2 % |
| `bell` | 4 | 0.3 % |
| `gaussian` | 19 | 1.5 % |
| `shelf-1`, `peak-1`, `slope-4`, `fir-4` | 5 to 6 | 0.5 % |
| `shelf-5`, `deep-5`, `slope-5` | 7 | 0.6 % |
| `shelf-9`, `deep-9` | 9 | 0.7 % |
| `slope-15` | 11 | 0.9 % |

Measured on this processor only. A channel cannot be split over cores (each sample needs the one before), but each channel can have its own.

## How it works

### The loop

    owed  = what the filter makes of all earlier errors
    word  = round(x + owed + dither)
    error = word - x - owed

The music passes with a gain of exactly 1; only the error is filtered. The filter is a chain of second-order sections, each of which passes its present input unchanged, so `owed` is the sum of their first memories. Three rules make it safe with any input:

- **Clip the word outside the loop.** The filter never learns of clipping, so its errors stay below 1.5 steps and it cannot run away. The output is never further from the music than 3 to 16 steps, for ever.
- **NaN counts as silence, more than full scale as full scale.**
- **Triangular dither inside every shaper**, from an own random stream per channel. The theory asks for it: other dithers let the noise follow the music there.

**Leave 0.01 dB of headroom.** A sine at exactly full scale clips a few words per crest, and that error is not shaped: with `slope-15` and 20 bits at 705.6 kHz, the noise rises from −179 to −152 dBFS. The usual −3 dB covers it.

### The dithers

`triangular` is the difference of two random numbers one step wide. `triangular-high` is the difference of each number and the one before. `bell` adds the number of ones in 64 random bits to a triangle: the sum looks like a Gaussian and keeps the two exact properties of the triangle, which a Gaussian never
has. `gaussian` has to be 0.65 step wide before its flaws are negligible ([`dithers.py`](../../host/engine/crates/dsp-dither/design/dithers.py)).

### The shapers

- **`shelf-*`** come from one short routine without tables: a Chebyshev type II high-pass. Order, band edge and height fix it. It is flat above the edge, which is the cheapest way to pay for a given depth, and comes within a few dB of the [limit no filter can pass](../research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md).
- **`slope-4`** and **`slope-15`** are two such shelves in a row, one with a low edge and one with a high.
- **`deep-*`** start as a shelf whose zeros, the frequencies of no noise, are pulled towards 0 Hz. That buys depth below 10 kHz, where the ear is keenest, and gives some up at 20 kHz.
- **`fir-4`** is a least-squares filter with four taps. **`peak-1`** is (1 − 0.65/z) / (1 + 0.65/z).
- **`slope-5`** follows the published noise curve of a well-known fifteenth-order shaper within 1.1 dB. It started with fifteen orders; ten of them only add depth below 1 kHz, where the noise is already 140 dB down, so we left them out.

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

They do the same jobs as HQPlayer's publicly documented options: none (`rounding`), RPDF (`rectangular`), TPDF (`triangular`), Gauss1 (`bell`, `gaussian`), shaped (`triangular-high`), NS1 (`shelf-1`, `peak-1`), NS4 (`slope-4`, `fir-4`), NS5 (`shelf-5`, `deep-5`),
NS9 (`shelf-9`, `deep-9`), LNS15 (`slope-15`, `slope-5`).

## Two versions of each shaper

We made every shaper twice, with two different aims, and kept both:

| | `shelf-1/5/9`, `slope-4/15` | `peak-1`, `fir-4`, `deep-5/9`, `slope-5` |
| --- | --- | --- |
| Aim | quiet to 20 kHz at every rate, least noise in all | deep at the rate each was made for, close to the published shapes |
| Design | from formulas at start, any rate | `deep-*` from formulas, the others fixed tables |
| Time per sample, 15th order | `slope-15` 11 ns | `slope-5` 7 ns; 21 ns with all fifteen poles |

Start: the first of each pair, with 1.5 to 3 dB less noise in all. The second is up to 18 dB deeper below 10 kHz, from 176.4 kHz on at levels under the noise of the chips named above. `slope-4` and `fir-4` make the same noise in all; weighted by the threshold of hearing `slope-4` is 2 dB lower at 88.2 kHz. All run in the same loop. All 148 test cases (222,000 words) equal a separate 60-digit calculation.

## Open

- Measurements at the output of a DAC. The figures for ladder DACs come from a static model ([`ladder.py`](../../host/engine/crates/dsp-dither/design/ladder.py)) without glitches and settling. Errors of a ladder's **upper** bits stay with every setting here.
- The effect of ultrasonic noise at these levels in a given amplifier or DAC.
- Listening comparisons; all sixteen options are there to try.
- On another computer system the last digit of a coefficient could differ, which would change single words but not the noise.
