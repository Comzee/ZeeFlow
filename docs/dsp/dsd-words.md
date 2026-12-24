# DSD modulators that write words

`Status: built and measured by us` (digital measurements, also behind a simulated DAC). Code: [`host/engine/crates/dsp-dsd-words`](../../host/engine/crates/dsp-dsd-words/src/lib.rs). Mathematics, studies, dead ends: [dsd-words-notes.md](dsd-words-notes.md).

A DAC that turns DSD straight into voltage switches between two levels. No switch is perfect: it rises a little later than it falls, or a little slower. Every edge then carries a tiny error, always the same one. That would do no harm if edges came at a constant rate. In an ordinary DSD stream they do not: there are fewer in loud passages than in quiet ones, so the error follows the music and becomes distortion.

Most choices here keep the number of edges steady through full scale. The two `double` choices aim for the fewest edges. They decide two, four or eight bits at once and choose each group, a **word**, from patterns chosen for their edges. Switching amplifiers have long worked this way; here it is done inside a DSD modulator. DSD512 and DSD1024 have bits to spare for it.

**When you want it.** Your DAC converts DSD directly and runs at DSD512 or DSD1024. Theoretically the gain is large there, because the error of its edges stops following the music.
**When you do not.** Behind a perfect converter there is no such gain: at DSD1024 the four and eight-bit ones have 3 to 27 dB more noise in the audio band than the [ordinary](dsd-compensated.md) `seven-pair`, and all of them have more above it. Many DAC chips turn DSD into something else first; there the pattern of the bits is lost, and with it this effect.

## The choices

| Your case | Take | Because |
| --- | --- | --- |
| DSD1024 or DSD2048 | **`seven-pulse`** | −146 dB with edges 100 ps late, 28 % of a core for stereo |
| DSD512 | **`seven-steady-deep`** | −108 dB with edges 100 ps late, an ordinary modulator −64 |
| DSD256 | `seven-steady` | aims at one edge per word on average |
| DSD1024, slow or cheap output stage, or a jittery clock | `seven-edge` | half the edges again, and in normal use no pulse shorter than two bits |
| DSD1024, low audio noise as well | `seven-swing-deep` | −169 dB against −151 for `seven-pulse`; no room above 0 dBFS |
| a DAC or amplifier with little filtering | `five-pulse` instead of `seven-pulse` | 8 dB less at 200 kHz |
| fewer edges for the jitter only, with low ultrasound | `seven-double` | half the edges of an ordinary one at DSD512, quiet to 100 kHz |

How a DAC's edges behave is seldom on its data sheet. To compare: `seven-pair`, then the one from this table.

### Side by side

dB against a sine of 0 dBFS; "audio" is everything wrong between 20 Hz and 20 kHz with 1 kHz at 0 dBFS. The four columns under "simulated DAC" have the same figure behind a converter with one fault. "Ultrasound" is the noise from 40 to 100 kHz by the rule of the SACD format, which allows −20. "Core" is one core of an i9-12900K for stereo.

**DSD1024** (45.16 MHz):

| Name | Bits per word | Edges per bit | Audio, perfect DAC | Rise 100 ps late | Jitter 5 ps | Slow edges, 1 ns | Slow edges, 7 ns | Ultrasound | Loudest peak | Core |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| *`seven-pair`, ordinary* | 1 | 0.62 | −172 | −59 | −91 | −59 | −43 | −132 | +1.6 dB | 105 % |
| `seven-double` | 2 | 0.35 | −174 | −68 | −93 | −68 | −51 | −110 | 0 | 63 % |
| `seven-double-deep` | 2 | 0.39 | −194 | −66 | −93 | −66 | −49 | −97 | +1.0 | 46 % |
| `seven-steady` | 2 | 0.50 | −174 | −81 | −92 | −81 | −61 | −108 | +3.0 | 60 % |
| `seven-steady-deep` | 2 | 0.50 | −193 | −109 | −92 | −109 | −64 | −98 | +2.5 | 46 % |
| `five-swing` | 4 | 0.25 | −149 | −129 | −95 | −129 | −78 | −80 | +0.5 | 44 % |
| `five-swing-deep` | 4 | 0.25 | −155 | −135 | −95 | −135 | −79 | −76 | 0 | 42 % |
| `seven-swing` | 4 | 0.25 | −149 | −134 | −95 | −134 | −78 | −75 | 0 | 44 % |
| `seven-swing-deep` | 4 | 0.25 | −169 | −137 | −95 | −137 | −82 | −65 | 0 | 42 % |
| `five-pulse` | 8 | 0.25 | −145 | −144 | −95 | −144 | −78 | −76 | +1.5 | 28 % |
| **`seven-pulse`** | 8 | 0.25 | −151 | −146 | −95 | −146 | −78 | −71 | +1.0 | 28 % |
| `five-edge` | 8 | 0.125 | −148 | −136 | −98 | −136 | −117 | −69 | +0.5 | 25 % |
| `seven-edge` | 8 | 0.125 | −157 | −137 | −98 | −137 | −118 | −56 | +0.5 | 25 % |

**DSD512** (22.58 MHz), where only the two-bit ones run:

| Name | Edges per bit | Audio, perfect DAC | Rise 100 ps late | Jitter 5 ps | Slow edges, 1 ns | Slow edges, 7 ns | Ultrasound | Core |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| *`seven-single`, ordinary* | 0.63 | −163 | −64 | −94 | −64 | −47 | −96 | 22 % |
| `seven-double` | 0.35 | −170 | −73 | −96 | −73 | −57 | −80 | 32 % |
| `seven-double-deep` | 0.39 | −183 | −72 | −96 | −72 | −55 | −67 | 23 % |
| `seven-steady` | 0.50 | −169 | −85 | −95 | −85 | −68 | −78 | 30 % |
| **`seven-steady-deep`** | 0.50 | −184 | −108 | −95 | −108 | −90 | −68 | 23 % |

"Slow edges, 1 ns" settles with a time constant of 1.1 ns upwards and 1.0 ns downwards; "7 ns" with 7.7 and 7.0. All rates and more columns: `cargo run --release -p dsp-dsd-words --example words_table -- converter 1024`.

**How to read it.**

- **Unequal edges.** An ordinary modulator falls from −172 to −59 dB, `seven-pulse` from −151 to −146.
- **Jitter follows the number of edges and nothing else.** An eighth of an edge per bit instead of 0.62 gives 7 dB.
- **Speed and slow edges.** At DSD2048 the 7 ns column gets 20 to 30 dB worse for all of them, because the edges have not settled when the next one comes. If your DAC has slow edges, a lower rate and `seven-edge` or `seven-steady-deep` measure lower there.
- **Fewer edges cost ultrasound.** The energy of a one-bit stream is fixed. With fewer edges it lies lower: a steady tone louder than the music, +7.5 dB at 5.6 MHz for `swing` and `pulse` at DSD1024, +8 dB at 2.8 MHz for `edge`, about +5 dB at 5.6 MHz for `steady` at DSD512. **The DAC must have an analogue filter.** An amplifier with a very wide bandwidth should not see this unfiltered.
- **For comparison:** the lowest-noise DACs reach about −130 dB.

`-deep` versions have less noise in the audio band and 25 to 47 dB (two-bit) or 2 to 20 dB (four-bit) more from 50 to 100 kHz.

Every one counts and clips input above +3.1 dBFS. Above "loudest peak" the noise rises. The loop can give up its edge rule during overload. No delay; at most 20 kB of tables per channel; each channel can have its own core.

**Rates.** Two-bit ones from DSD256 (the deep ones DSD512), the others from DSD1024. Below that there is not enough room above the audio band for the noise.

## How it works

    add the music of the next word, bit by bit, to the running sums of the error
    want = the level that would bring all sums back towards zero
    word = the pattern nearest to `want` that has the right number of edges
    take the word, bit by bit, out of the sums

The running sums are Fourier sums of the error, one at 0 Hz and three (fifth order: two) at frequencies in and above the audio band. A sum that never grows means no lasting error at that frequency, and in between it is small as well.

**The timing of every bit counts.** `00111100` and `11110000` have the same number of ones but are not the same signal. If the loop only knows the level, it misses that. The difference: −74 to −88 dB with levels only, −145 to −173 dB with every bit at its own time.

**The patterns.**

| Name | Word | Rule |
| --- | --- | --- |
| `double` | `00`, `01`, `10`, `11` | of `01` and `10` take the one that starts with the last bit: fewest edges |
| `steady` | the same | take the other one whenever fewer edges than one per word have been written |
| `swing` | `0011`, then `1110`, … | words rise and fall in turn, one edge in each |
| `pulse` | `00111100` | one pulse in the middle of each word |
| `edge` | `00000111`, then `11111000`, … | words rise and fall in turn, one to seven ones |

**Overload.** An ordinary modulator that loses hold is set to zero, which clicks. Here the sums do not depend on how hard the loop works. So when a loud passage drives it too far it switches to a calmer loop, down to 13 steps, and climbs back when it can. The noise rises for that moment; nothing jumps. At the loudest input allowed none gave up in an earlier test (16.8 million bits each of a steady level, two sines, a square wave and random jumps). That is a test, not a proof.

**Dither.** Most four and eight-bit ones add even random noise one step wide before the decision, which for a decision with many levels removes nearly all distortion on average. The two-bit words use 0.3 or 0.5 steps on music. With a very quiet, nearly steady input `seven-double` and `seven-steady` rise to a whole step. At DSD512, with a constant input of 1/1024, the line at 5.5 kHz in `seven-steady` falls by about 19 dB. The cost in digital silence is about 2 to 3 dB. The deep two-bit versions and `seven-swing-deep` keep their narrower dither.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| A loop with several levels, followed by patterns of bits | M. O. J. Hawksford, Proc. Institute of Acoustics 10(7), 1988 |
| A constant rate of pulses removes the error of unequal edges | A. J. Magrath, PhD thesis, King's College London, 1996, section 2.6 |
| Correcting the shape of the pulses inside the loop | P. G. Craven, [US 5,784,017](https://patents.google.com/patent/US5784017A) (expired) |
| Exact Fourier sums instead of Craven's moments; the weights from zeros and poles in closed form | new here: derivation in the [notes](dsd-words-notes.md), code [`shape.rs`](../../host/engine/crates/dsp-dsd-words/src/shape.rs) |
| `double` and `steady`; `edge` with eight bits | new here: [`words.rs`](../../host/engine/crates/dsp-dsd-words/src/words.rs) |
| `swing`, `pulse` | textbook pulse-width modulation; as words inside this loop new here |
| Making the loop calmer when it is loud | Yu 1992, as reported by Magrath 1996, section 2.5.1; that nothing jumps: new here |
| Shapes without `-deep` | new here: least noise gain under a mask, [`fit_shape.py`](../../host/engine/crates/dsp-dsd-words/design/fit_shape.py). The masks of the two-bit ones are two measured curves of the [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/), CC BY 4.0, lowered by 1.5 dB |
| Shapes with `-deep`, and of `edge` | new here: Butterworth poles, [`deep_shapes.py`](../../host/engine/crates/dsp-dsd-words/design/deep_shapes.py) |
| When the two-bit ones take a whole step | [Quiet two-bit words](dsd-words-notes.md#quiet-two-bit-words) |
| Dither one step wide | Lipshitz, Wannamaker, Vanderkooy, JAES 40(5), 1992 |
| Highest input, 20/28 of full scale | Scarlet Book part 2, annex D.3.1, by way of [our survey](../research/dsp/07-delta-sigma-dsd/dsd-format-and-processing.md) |
| Random numbers | SplitMix64: Steele, Lea, Flood, OOPSLA 2014 |

**Patents.** US 8,144,043 (Risbo and others, shaping the error of unequal edges in a loop) is listed as in force until 2030; we have read only its summary. It measures the edges and feeds their error back, we keep their number constant. This is not legal advice. US 5,784,017 and US 7,116,257 are listed as expired. See also Craven, US 6,232,899, priority 1991, granted 2001, on centred words with feedback. If you sell something, look first.

**The same job** as HQPlayer's publicly documented AMSDM7 "512+fs" (`double`), AMSDM7EC "512+fs" (`steady`), and AHM5EC and AHM7EC with 4B and 8B (`swing`, `pulse`, `edge`). What "hybrid" and "EC" mean inside is not published; this is our reading of the words. At DSD512 `seven-double` and `seven-steady` have 2.9 and 3.9 dB less audio-band noise in silence than the [published measurements](../research/hqplayer-public/hqplayer-measurements.md) of the first two and a similar rise above the band. No equivalent digital curves are available for the four hybrids.

## Quiet band or least noise

The options come in two sets. Both decide words and let every bit enter the loop at its own time.

| | Without `-deep` | `-deep`, and `edge` |
| --- | --- | --- |
| Shape | quiet to 50 to 100 kHz | least noise in the audio band |
| Audio, two-bit words, DSD512 | −169 and −170 dB | −184 and −183 dB |
| Ultrasound, the same | −78 and −80 | −68 and −67 |
| Time, two-bit words | 6.6 to 7.0 ns | 5.1 ns |
| Loudest peak at DSD1024 | 0 to +3 dBFS | 0 to +2.5 dBFS |

Also tried for the deep set: a loop of shifted integrators, and for four and eight bits two loops, a fine word first and then the pulse. The Fourier sums here measure within 3 dB of it in the audio band, clean and behind the simulated DAC, in 0.5 to 0.7 of the time, and take a calmer loop on overload where the other started afresh. So it is not included. Figures: [notes](dsd-words-notes.md#what-was-left-out).

All twelve agree with a reference in 40-digit arithmetic, 12,000 bits each. `steady` may owe 32 edges, which keeps the average close to the target at 0 dBFS. The highest input is +3.1 dBFS, because `seven-double-deep` lost hold at +3.5. A state that is not a number is thrown away.

## Open

- Measurements on a real DAC. The simulated one has one fault at a time and one output. Real ones have several elements, supplies that sag, and clocks that drift.
- What the strong tone at 2.8 or 5.6 MHz does to the stages after the DAC.
- Listening comparisons: open.
- Very faint lines on steady inputs. In 172 Hz bins the strongest line above the local noise at 1/1024 input in `seven-steady` measured −186 dBFS at DSD512.
- ARM: not run.
