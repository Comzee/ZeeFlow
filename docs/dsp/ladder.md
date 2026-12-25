# Shapers for DACs with 16 to 20 good bits

`Status: built and measured by us` (digital measurements and models of ladders). Nobody has listened yet, and no real DAC was measured. Code: [`host/engine/crates/dsp-ladder`](../../host/engine/crates/dsp-ladder/src/lib.rs).

A resistor-ladder (R2R) DAC takes 24 bits and is straight to 16 to 20. It needs a [noise shaper](dither.md) for the bits it does not get, and it has a fault of its own: in the middle of its scale all switches turn over at once, and there its largest step is wrong. Loud music hides that. Quiet music swings around the middle and crosses the step in every wave.

- **`ladder-quiet`**: one filter for each rate from 44.1 to 1536 kHz, fitted to the ear. Less noise where we hear, less from 20 to 100 kHz and less in all than the shapers it is [compared with below](#the-noise). At 352.8 kHz and up some older ones have less noise where we hear, [far under hearing](dither.md#when-it-matters). It works with any DAC, and leaves the DAC's own errors as they are.
- **`ladder-lifted`**: the same noise, and the music runs 0.13 % of full scale above the middle. Music under −57 dBFS no longer crosses the step. The price is that much **direct current** at the DAC's output.

Two more shapers for the same DACs have [a page of their own](ladder-steady.md): `ladder-steady`, whose hiss never stops, and `ladder-measured`, which corrects the wrong step if you have measured it.

**To try it:** the highest PCM format, dither **`ladder-quiet`**, `bits` = the bits your DAC is [truly straight to](dither.md#the-choices).

| You | Take |
| --- | --- |
| have any DAC with 16 to 20 good bits, or do not know | **`ladder-quiet`** |
| have an R2R ladder, know that something behind it blocks direct current (a capacitor or a servo), and play quiet music loud | `ladder-lifted`, after reading [the price](#what-you-pay) |
| have measured the step across zero of your own DAC, left and right | [`ladder-measured`](ladder-steady.md#a-dac-you-have-measured) |

**Can any of this be heard?** Only with few good bits, a loud system and quiet music. With 20 good bits our two models disagree: in one a quiet tone's errors were up to 6 dB over the threshold of hearing with the older shapers and full scale at 110 dB SPL, in the other 26 dB under it at 105.

## The noise

Calculated from the filters ([`shapes.py`](../../host/engine/crates/dsp-ladder/design/shapes.py)), 16-bit words. "Silent to": so loud may a tone at full scale be, in dB SPL, before the noise reaches the threshold of hearing in any hearing band. Each bit more adds 6 dB. The others in dB against one step²; plain triangular dither has −6.0 in all.

| Rate | Name | Silent to | 0–10 kHz | 0–20 kHz | 20–40 kHz | 20–100 kHz | In all | Peak |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 44.1 | **`ladder-*`** | 119 dB SPL | −16.7 | −4.2 | | | −3.3 | 1.5 |
| | `slope-4` | 108 | −14.6 | −1.9 | | | −1.0 | 2.0 |
| 88.2 | **`ladder-*`** | 130 | −25.0 | −16.3 | −3.8 | | −2.7 | 0.4 |
| | `slope-4` | 118 | −18.9 | −14.6 | −2.2 | | −1.0 | 2.0 |
| 176.4 | **`ladder-*`** | 147 | −44.3 | −37.5 | −7.1 | −1.3 | −1.3 | 0.1 |
| | `shelf-9` | 131 | −38.7 | −35.6 | −4.9 | 0.7 | 0.7 | 2.0 |
| 352.8 | **`ladder-*`** | 156 | −53.7 | −47.7 | −15.1 | −7.0 | −3.8 | −2.9 |
| | `shelf-5` | 143 | −48.2 | −45.9 | −12.8 | −4.9 | −1.8 | −1.0 |
| 705.6 | **`ladder-*`** | 191 | −91.8 | −75.1 | −53.9 | −20.0 | 0.5 | 2.6 |
| | `slope-15` | 171 | −74.5 | −67.6 | −52.3 | −16.2 | 2.0 | 3.7 |
| | `clear-24-even` | 184 | −91.1 | −75.0 | −46.8 | −17.7 | 3.5 | 7.9 |

The running code gives the same within the accuracy of the test (0.3 dB). Up to 96 kHz add 0.13 dB for the second dither, see below.

**The noise alone:** at 44.1 kHz with 16 bits it can just be heard: `slope-4` reaches the threshold when full scale is played at 108 dB SPL. From 176.4 kHz on neither noise can be heard at any level people listen at. There the gain is 2 dB less ultrasound for the DAC's filter and the amplifier.

## The ladder's errors

From the [model](../../host/engine/crates/dsp-ladder/design/ladder.py): a tone of 1 kHz, the hearing band in which harmonics and noise stand highest over the threshold of hearing, with full scale at 110 dB SPL, which is loud. Medians of 8 random ladders, each good to as many bits as the words have. Masking by the tone is left out. Over 0 can be heard in a silent room.

| | −60 dBFS: before | **lifted** | −100 dBFS: before | **lifted** |
| --- | --- | --- | --- | --- |
| 16 bits, 44.1 kHz | +17.6 | **−8.7** | +8.8 | **−8.7** |
| 16 bits, 88.2 | +17.3 | **−16.6** | +4.4 | **−18.9** |
| 16 bits, 176.4 | +17.1 | **−16.2** | +1.7 | **−23.8** |
| 16 bits, 352.8 | +17.0 | **−12.5** | −0.4 | **−20.6** |
| 16 bits, 705.6 | +16.9 | **−4.5** | +0.8 | **−16.8** |
| 18 bits, 44.1 to 705.6 | +9.2 to +9.6 | **−18.4 to −6.1** | +0.7 to +9.7 | **−21.3 to −6.7** |
| 20 bits, 44.1 to 352.8 | +5.6 to +5.7 | **−21.7 to −3.8** | +4.5 to +7.9 | **−25.8 to −14.5** |
| 20 bits, 705.6 | +5.7 | **+0.2** | +16.4 | **−2.3** |

"Before" is the shaper from the table above; at 705.6 kHz the better of the two. The harmonics of the tone at −60 dBFS fall from about −95 to −117 … −130 dBFS with 16 bits. `ladder-quiet` leaves the ladder's errors where they were: a shaper cannot reach them.

**Music**, 16 bits at 176.4 kHz, 3 ladders, threshold and masking counted: a fading note of plucked strings (−30 dBFS and falling) has an error that can be heard in 5.8 % of all moments and hearing bands with `ladder-quiet` and in none with `ladder-lifted`; speech 4.4 % and none; a loud master none with either. With full scale at 100 dB SPL instead of 110 all of them come to under 1 %.

### Another model of a ladder

Resistor networks solved as such, good to 16 bits, with a step across zero of 1.9, 0.6 and 0.6 times the right size. A tone of 1 kHz, full scale at 105 dB SPL, mean of the three, in dB over the threshold of hearing in the worst hearing band. Under 0 is not heard. The two rows of music are from three other ladders with steps of 1.7 to 2.1.

| 16 bits | Older shapers | `ladder-quiet` | `ladder-lifted` |
| --- | --- | --- | --- |
| Tone of −60 dBFS, 44.1 kHz | −0.6 | −1.1 | **−14.2** |
| The same, 352.8 kHz | −1.4 | −1.4 | **−50** |
| Tone of −45 dBFS, 44.1 kHz | −0.5 | −1.1 | **−3.1** |
| Speech, 44.1 kHz, 99 % of the time | +1.4 | −0.8 | **−10.0** |
| Soft piano, peaks at −37 dBFS | +2.0 | −0.1 | −0.4 |

The soft piano shows the limit of the lift: its peaks are over −57 dBFS, and with `ladder-quiet` and with `ladder-lifted` an error can be heard in 1 to 2 % of the moments.

## What you pay

- **Direct current** (`ladder-lifted`): 0.13 % of full scale, 3.6 mV at a DAC with 2 V. An amplifier that passes direct current and amplifies 20 times makes about 70 mV of it at the loudspeaker, whatever the volume in the host. A capacitor or a servo on the way takes it out. If you do not know whether there is one, take `ladder-quiet`.
- **Level:** the music is 0.013 dB softer (`ladder-lifted`) or 0.002 dB (`ladder-quiet`), at 16 bits. That is the room for the lift and the noise, so no word ever clips.
- **Louder music gains little** (`ladder-lifted`). A tone over −57 dBFS reaches the middle again. In the model it is then as wrong as before, not worse.
- **`ladder-quiet` in the ladder** is up to 2.5 dB worse than the better of the older shapers for a tone of −100 dBFS at 705.6 and 768 kHz with 16 and 18 bits, and up to 0.6 dB at 44.1 to 192 kHz with 18 bits. Elsewhere it is within 0.1 dB of them or better.
- **Some places above 20 kHz.** `slope-15` has a notch near 28 kHz. In one strip of 5 kHz the new filter is up to 12 dB above it, at −142 dBFS with 16 bits; at 1411 and 1536 kHz up to 19 dB near 60 kHz. At 22 to 26 kHz it is up to 0.6 dB above the older ones at 88.2, 96 and 384 kHz.
- **Another ladder.** With ten times the charge at each switch, the lift still gains 12 to 17 dB but leaves 3 to 15 dB over the threshold.
- **A small step** of −58 dBFS remains in one case: a file goes out without filter and correction, and the volume is moved back to exactly 0 dB. Then the file's own bits take over at once.
- **A ladder of the sign-and-magnitude kind** (one ladder for each half of the wave): how much the lift gains depends on the model. In our first it makes quiet tones up to 9 dB worse than `clear-24-even` at 20 bits; in the second it is 28 dB better than `ladder-quiet` at 16 bits.
- **Time:** 8.6 ns for each sample, 1.2 % of one core for stereo at 705.6 kHz. `slope-15` takes 10.8, `triangular` 1.9.

**More than 20 bits:** half the lift, so that a 24-bit word stays within 0.1 % of the music. It works for music under −64 dBFS: in the model, a ladder with 24 good bits still has switches that turn late, and a tone of −100 dBFS goes from +5 dB to between −2 and −21. At −60 dBFS nothing is gained there at 705.6 kHz.

## How it works

### The filter

What a shaper takes away in one place comes up in another: the mean of its gain in dB is zero. So the noise power S(f) can have any shape whose mean of ln S is fixed. Everything we ask for is a weighted sum of S: the noise in each hearing band against the threshold, to 10 and 20 kHz, 20 to 40, to 100 kHz, in all. Such sums are convex in ln S, and the task "beat the older shaper in each of them, by the same margin, as large as can be" has **one answer**. It is a limit for filters of any order.

[`shapes.py`](../../host/engine/crates/dsp-ladder/design/shapes.py) finds that limit, 1.7 to 2.7 dB better than the older shapers in everything at once, and fits eight poles and eight zeros to it. They come within 0.07 to 0.3 dB of the limit, from different random starts. If only hearing counted, with the noise in all of the older shaper, any filter would end at 121.5 dB SPL at 44.1 kHz and 135.7 at 88.2 (`shapes.py ear`).

The ear is counted by two curves, ISO 389-7 and Terhardt's, and the lower one holds at each frequency. A first filter for 44.1 kHz, fitted to ISO 389-7 alone, was only 4 dB better than `slope-4` by the other curve; this one is 11 dB better by the first and 9 dB by the second.

### The dither

Rounding needs dither. The usual triangular one is two steps wide and leaves noise of 1/4 step². Inside the loop an even dither of exactly **one** step does the job with 1/6 step², 1.8 dB less at every frequency: it rounds so that the mean error is zero whatever came before, so there is no distortion and nothing repeats. What it does not hold by itself is the power of the noise, which follows the music. The filter's memory of past errors hides that. Only a constant that lands on a whole step lets the loop fall asleep, and the noise with it. A second dither keeps it awake: a quarter of a step up to 96 kHz (0.13 dB more noise), a sixteenth above (0.01 dB). The noise then stays within 0.8 dB at 44.1 kHz, 0.2 dB at 88.2 and 0.05 dB from 176.4 kHz on ([`rest.py`](../../host/engine/crates/dsp-ladder/design/rest.py)).

### The lift

4/3 · 2⁻¹⁰ of full scale is ...0101 in binary: the next large switch is a third of its own weight away on either side. Quieter music then moves small switches only, and their errors are small. Smaller lifts, for example a plain power of two, leave a tone of −60 dBFS at +14 dB. The exact place is one step above a multiple of 8: there the noise itself keeps the lowest switches busy, and the charge they leave is steadier. At 705.6 kHz that is 3.5 dB better in the worst case than the plain value, by the same rule at 16, 18 and 20 bits.

The lift comes in over 50 ms when the music begins, and goes after 100 ms of digital silence. Its own sound is 33 dB under the threshold; at once it would be 11 dB over it. Silence in the file is silence on the wire. Before a stream ends, before a quick pause and when another dither takes over, the [player core](../../host/engine/crates/core/src/chain.rs) waits until the lift is gone: `Quantiser::settle` in [`dsp-api`](../../host/engine/crates/dsp-api/src/api.rs) says how long.

## Tried and left out

| Idea | Result in the model (16 bits, 705.6 kHz) |
| --- | --- |
| Random ultrasonic dither of 2 or 8 steps | 0 to 9 dB worse, and 8 to 19 dB more noise in all |
| Lift that changes sign with every sample | works at −100 dBFS; at −60 dBFS +4.9 dB remain, for 32 dB more noise in all |
| Another noise shape because of the ladder | at most 3 dB, from the switches' charge |
| Twice the lift | gains only between −57 and −51 dBFS, and costs twice the direct current |
| A ready-made correction of the step across zero, without measuring | 0 to 4 dB worse than none on a DAC with another step |
| Taking the measured errors of **all** switches into the loop | needs many measurements of each DAC |
| Choosing words so that the number of turning switches is shaped | patents on this exist for delta-sigma DACs (US 8,144,043, as we remember), probably in force. Not used |

## Check it

In `host/engine`:

- `cargo test -p dsp-ladder`: full scale, broken input, volume jump, silence, block sizes, noise against the formula and against the older shapers, a small ladder, idle tones, both channels, and a pinned sum of the words.
- `python3 crates/dsp-ladder/design/shapes.py check`: the first table.
- `cargo build --release -p dsp-ladder --example words`, then `python3 crates/dsp-ladder/design/ladder.py tones 16` (or 18, 20) and `... ladder.py music`: the other two. `SPL=100` in front of it plays 10 dB softer.
- `target/release/examples/words` alone prints the time per sample.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Error feedback; the mean gain in dB is zero | as in [clear](clear.md#where-every-idea-comes-from): Cutler 1960; Gerzon and Craven 1989 |
| One answer for all demands together, the limit for any order, the fit of zeros by least squares | convex optimisation and least squares are textbook; this use is new here: `design/shapes.py` |
| Even dither of one step removes distortion | Lipshitz, Wannamaker, Vanderkooy, JAES 1992 |
| ... and its power is hidden by the loop, with a small second dither | new here: `design/rest.py`, `tests/noise.rs` |
| Threshold of hearing | ISO 389-7:2005 through [our survey](../research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md); E. Terhardt, 1979 |
| Hearing bands; masking in the music table | Glasberg and Moore, 1990; Schroeder, Atal, Hall, 1979 |
| A small constant keeps quiet music off a ladder's main switch | Philips SAA7220 for the TDA1541A, 1980s, through [our survey](../research/dsp/08-dac-architecture/r2r-ladder-dacs.md) |
| The size of the lift, its place, its ramp | new here: `design/ladder.py` |
| Faults of ladders | the mechanisms are in the same survey; the sizes in the model are ours |

No patent search was made.

## Open

- **A real ladder.** The model's sizes are guesses of the right order: a half-scale step of 67 millionths of full scale at 16 bits, where one real DAC measured 56 to 89. The charge of the switches decides what is left at 705.6 kHz with 20 bits, and we have no measurement of it. Measure a tone of −60 and −100 dBFS with both shapers.
- A gain between −57 and −30 dBFS would need more direct current, or a DAC that says where its own errors are.

## Ask your LLM

- "Read `docs/dsp/ladder.md` and `crates/dsp-ladder/design/ladder.py`. Here are the measured harmonics of my DAC with a tone of −60 dBFS at several levels of direct current: (list). Fit the model to them, and tell me whether another lift suits it better."
