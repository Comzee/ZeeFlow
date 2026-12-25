# Clear: a filter and a noise shaper made for each other

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-clear`](../../host/engine/crates/dsp-clear/src/lib.rs).

Four parts that also work alone:

- **`clear`**, a filter in linear phase for any two rates. From a CD it is flat to 21.1 kHz and closed at 22.05 kHz, and its ringing is under −100 dB after 3.4 ms.
- **`clear-hires`**, the same for files of 88.2 kHz and up: from 88.2 it is flat to 44.0 kHz and closed at 44.1.
- **`clear-24`**, a noise shaper of 24th order for 705.6 and 768 kHz.
- **`clear-24-even`**, a second one with 6 dB less noise in all, and more of it left below 20 kHz.

Together, at 705.6 kHz with 24-bit words, everything that is not the music adds up to **−287 dBFS** between 20 Hz and 20 kHz: noise, distortion and rounding, with 14 tones playing. For scale: plain dither at 24 bits leaves −154 dBFS there, and the quietest DAC chips have a noise near −130.

**To try it:** format `pcm768` (it plays CDs at 705.6), filter `clear`, filter for hi-res `clear-hires` or `clear` too, dither `clear-24` or `clear-24-even`, `bits = 24`.

## The filter

Run as the player runs it ([`compare`](../../host/engine/crates/zeeflow-host/examples/compare.rs)), 44.1 → 705.6 kHz. For 48 kHz multiply frequencies by 1.088, for 88.2 kHz by 2, and halve the times.

| | **`clear`** | `deep-linear` | `flattop-short` | `bell-gentle-linear` |
| --- | --- | --- | --- | --- |
| −0.1 dB at | 21.19 kHz | 20.08 | 20.97 | 17.63 |
| −3 dB at | 21.40 kHz | 20.57 | 21.01 | 18.37 |
| −100 dB at | 21.94 kHz | 21.85 | 21.11 | 20.44 |
| Level at 22.05 kHz | under −300 dB | −145 | −292 | −300 |
| Rings on each side, above −60 / −100 dB | 1.92 / 3.41 ms | 1.05 / 1.80 | 5.20 / 22.6 | 0.77 / 1.30 |
| Loud, clipped music comes out higher by | 3.6 dB | 3.3 | 3.6 | 2.8 |
| Music held back by the host | 311 ms | 26 | 232 | 26 |
| One core, both channels | 0.7 % | 0.4 % | 0.7 % | 0.4 % |

- **Fainter ringing for a little treble:** [`clear-faint`](clear-faint.md) and [`taper-20`](taper.md), side by side with `clear` and others in [one table](clear-faint.md#which-one-do-i-pick). By every figure there the ringing of all of them, `clear` included, is under the threshold of hearing.
- **What you gain:** treble to 21.1 kHz within 0.001 dB, nothing let through above 22.05 kHz, and a seventh of the ringing of `flattop-short` above −100 dB.
- **What you pay:** twice the ringing of `deep-linear`, and a third of a second of delay.
- Calculated from the taps, the strongest image is at −315 dB and the level up to 20 kHz is right to −313 dB. Running it in 64-bit numbers leaves noise and errors at −318 dBFS to 20 kHz.
- It never lifts any frequency above 0 dB.
- One design takes about 50 ms, when a stream starts.

### For hi-res files

`clear` scales with the file: from 88.2 kHz it begins to fall at 42.1 kHz. `clear-hires` puts the edge at the end of what the file holds. 88.2 → 705.6 kHz, from the taps:

| | `clear` | **`clear-hires`** |
| --- | --- | --- |
| −0.001 / −0.1 dB at | 42.11 / 42.38 kHz | 44.01 / 44.02 kHz |
| −3 / −100 dB at | 42.81 / 43.87 kHz | 44.04 / 44.09 kHz |
| Strongest image | −316 dB | −319 dB |
| Rings on each side, above −60 / −100 / −140 dB | 0.96 / 1.71 / 2.45 ms | 3.5 / 29.5 / 42 ms |
| Delay of the filter; music held back by the host | 30; 202 ms | 372; 488 ms |
| One core, both channels | 0.7 % | 1.5 % |

- **What you gain:** 1.6 kHz more, all of it far above hearing.
- **What you pay:** 17 times the ringing above −100 dB, at 44 kHz, and 0.3 s more wait. Of these two `clear` rings less; [`clear-faint`](clear-faint.md) and [`taper-hires`](taper.md) begin to fall near 30 kHz from 88.2 and ring less still.
- The steeper the edge, the longer it rings. The same search with the edge begun at 43.9 kHz gives 16 ms above −100 dB, at 43.8 kHz 11 ms, at 43.5 kHz 6 ms.

## The shaper

Noise in dB against plain triangular dither, at 705.6 kHz:

| kHz | 1 | 3 | 10 | 19 | 25 | 50 | 100 | 145 | 200 | 300 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **`clear-24`** | −155 | −130 | −134 | −131 | −37 | −16 | +3 | +15 | +18 | +18 |
| `slope-5` | −144 | −100 | −60 | −41 | −33 | −16 | +3 | +16 | +11 | +8 |
| `slope-15` | −66 | −67 | −46 | −46 | −41 | −17 | +4 | +9 | +10 | +10 |

| 24-bit words | `clear-24` | `slope-5` | `slope-15` | `triangular` |
| --- | --- | --- | --- | --- |
| Noise to 20 kHz | −287 dBFS | −202 | −203 | −154 |
| Noise in all | +15.5 dB | +9.5 | +8.0 | 0 |
| Time per sample | 10 ns | 7 | 11 | 3 |

- **What you gain:** the whole audio band. From 0.42 to 150 kHz it is at no frequency more than 0.1 dB above `slope-5`.
- **What you pay:** above 150 kHz the noise is 7 to 10 dB higher than with `slope-5`. With 24-bit words the noise in all is at −126 dBFS, with 20 bits at −102.
**`clear-24-even`** is the same search without the extra noise: in all it has the 9.5 dB of `slope-5`.

| | `clear-24` | **`clear-24-even`** | `slope-5` |
| --- | --- | --- | --- |
| Noise to 20 kHz, 24 bits | −287 dBFS | −210 | −202 |
| Noise in all, 24 bits | −126 dBFS | −132 | −132 |
| Highest point | +18 dB | +14 | +16 |
| At 145 / 200 / 300 kHz | +15 / +18 / +18 dB | +14 / +12 / +10 | +16 / +11 / +8 |

From 0.32 to 150 kHz it is nowhere more than 0.1 dB above `slope-5` (below 0.32 kHz both are more than 160 dB under plain dither); above that it has up to 2 dB more. Take it when a DAC or amplifier dislikes ultrasound. Both floors to 20 kHz are far below any DAC's own noise.

- **No headroom needed.** `clear-24` scales the music down by 0.00002 dB (24 bits), which leaves room for its largest swing, 21 steps. So no word ever clips, and a tone at exactly 0 dBFS has the same noise as silence. With 20 bits the scale is 0.0004 dB, with 16 bits 0.006 dB; `clear-24-even` takes two thirds of that. It is therefore not bit-perfect; nothing that shapes noise is.
- **Below 705.6 kHz it is refused:** the noise it moves up would come down into the audio band.
- **How many bits?** As with every shaper, the number the DAC is truly straight to: [dither](dither.md#the-choices).

## How it works

### Many small steps

A windowed sinc falls in one step. Its ringing dies away as fast as the window lets it, and a steeper edge always rings longer. Here the fall from 21 to 22 kHz is made of up to 124 small steps, each a sinc with its own cut under one 120 ms window. After a click the steps ring at slightly different pitches, drift apart and cancel: the ringing dies away long before the window ends.

How much each step takes of the fall is the only thing to choose. All demands are linear in these shares, so the best choice is a **linear program**, which has one answer and no guessing: the least ringing from 2.8 ms on, with −0.1 dB at 21,022 Hz or higher, −0.001 dB at 21,020 Hz or higher, and the last step finished at 22,050 Hz. 82 of the 124 steps are used. All shares are positive, so the response can only fall. Without that rule the solver finds a slightly shorter ringing by lifting the treble 1 dB just above 20 kHz.

[`design/edge.py`](../../host/engine/crates/dsp-clear/design/edge.py) does this in a few seconds.

### Where to put the noise

A shaper cannot remove noise. The mean of its gain in dB, over all frequencies, is zero: a floor lower by 100 dB up to 20 kHz has to be paid for elsewhere, and at 705.6 kHz there are 330 kHz to pay in. `clear-24` starts from three demands:

1. From 20 to 150 kHz no more noise than a [well-known fifteenth-order curve](dither-notes.md#slope-5-and-the-published-fifteenth-order-curve), the one `slope-5` follows.
2. 6 dB more noise in all than that curve has, and all of it above 150 kHz.
3. Everything this buys goes into 20 Hz to 20 kHz.

What the second number buys, with the same method: nothing extra −214 dBFS, 3 dB −258, **6 dB −290**, 10 dB −327 (here power 1 is 0 dBFS, 3 dB lower than the figures above).

These demands draw a curve, and a least-squares search fits 24 zeros and 24 poles to it: [`design/shaper.py`](../../host/engine/crates/dsp-clear/design/shaper.py), about a minute and a half. Different random starts end at the same floor.

### Twelve resonators

A floor that deep is lost if the filter is built the usual way, because its own rounding is louder. Here it is a chain of twelve resonators, one for each frequency where the noise shall be nothing, and what is owed to the next word is a weighted sum of their states. A rounding error in one resonator goes through those behind it and is shaped too.

## Check it

In `host/engine`:

- `cargo test -p dsp-clear`: edges, ringing, images, noise, 0 dBFS, broken input, and a pinned sum of the words.
- `cargo run --release -p dsp-clear --example figures`: the figures of this page.
- `python3 crates/dsp-clear/design/words.py target/release/examples/figures 44100`: the finished words against the exact answer in 80-bit arithmetic. It gives −286.8 dBFS from 44.1 kHz, −286.7 from 88.2 and −287.1 from 48.

The whole way was measured too: a 24-bit track from the player through the host to the [reference receiver](../../protocol/reference/README.md) arrives with the same −287 dBFS.

Without 80-bit numbers a check stops near −300 dBFS: then it measures itself.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Windowed sinc, Kaiser window | textbook; J. F. Kaiser |
| Low-pass as a sum of steps with shares ≥ 0, found by linear programming | FIR design by linear programming is textbook (Rabiner, 1972); this form is new here: `design/edge.py` |
| 60 ms, 2.8 ms, 21,022 Hz, 21,020 Hz | new here: 21.0 kHz kept, then the shortest ringing among the ones tried |
| Error feedback | C. C. Cutler, [US 2,927,962](https://patents.google.com/patent/US2927962A/en), 1960 |
| The mean gain in dB is zero | Gerzon and Craven, AES preprint 2822, 1989, through [our survey](../research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md) |
| Ceiling to 150 kHz, 6 dB more in all, everything into the audio band | new here; the ceiling is the published curve in the [dither notes](dither-notes.md#slope-5-and-the-published-fifteenth-order-curve) |
| 24 zeros and poles, their places | new here: `design/shaper.py` |
| Chain of resonators | textbook, usual in delta-sigma modulators |
| Triangular dither, random numbers | [`dsp-dither`](dither.md#where-every-idea-comes-from) |

No patent search was made.

## Open

- Listening, and measurements at the output of a DAC.
- What a certain DAC or amplifier does with −126 dBFS of noise above 150 kHz.
- `clear-hires` and `clear-24-even` have not been listened to.

## Ask your LLM

- "Read `docs/dsp/clear.md` and `crates/dsp-clear/design/edge.py`. Make me a version that is −0.1 dB at 20 kHz instead of 21, show me how much shorter it rings, and add it as a second filter with a test."
