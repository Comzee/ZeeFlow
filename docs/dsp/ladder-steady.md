# `ladder-steady` and `ladder-measured`: noise that never stops, and one wrong step corrected

`Status: built and measured by us` (digital measurements and models of ladders). Nobody has listened yet, and no real DAC was measured. Code: [`host/engine/crates/dsp-ladder-steady`](../../host/engine/crates/dsp-ladder-steady/src/lib.rs).

Both are [noise shapers](dither.md) for DACs with 16 to 20 good bits, at 44.1, 48 kHz and their multiples up to 768 kHz. They share one filter for each rate.

- **`ladder-steady`** is a relative of [`ladder-quiet`](ladder.md) with another balance.
- **`ladder-measured`** also corrects the step across zero of an R2R ladder, **if you have measured it**.

**To start, take `ladder-quiet`.** These two are for the cases below.

## `ladder-steady` or `ladder-quiet`?

Measured on the running code, 16-bit words. "Ear": noise in the worst hearing band in dB over the threshold of hearing, full scale at 105 dB SPL. The others in dBFS. Each pair is `ladder-quiet` / **`ladder-steady`**.

| kHz | Ear | 0.1–10 kHz | 20–40 kHz | Noise in all |
| --- | --- | --- | --- | --- |
| 44.1 | −14.3 / −14.3 | −104.0 / −104.1 | | −90.5 / −89.4 |
| 88.2 | −24.7 / −24.8 | −112.8 / **−114.8** | −90.9 / −90.2 | −89.9 / −89.2 |
| 176.4 | −42.4 / −43.3 | −131.8 / −132.8 | −94.5 / **−96.3** | −88.7 / −87.8 |
| 352.8 | −51.3 / −53.1 | −141.2 / **−144.1** | −102.5 / **−108.6** | −91.1 / −90.2 |
| 705.6 | −90.0 / −90.1 | −179.3 / **−182.6** | −141.2 / −137.7 | −86.8 / −86.7 |

- **What you gain.** The hiss stands still: in digital silence it goes on as before, where `ladder-quiet` fades to nothing after a tenth of a second. Between 20 and 40 kHz there is 6 dB less at 352.8 kHz, and below 10 kHz 1 to 3 dB less from 88.2 kHz up.
- **What you pay.** Up to 1.1 dB more noise in all, 11 ns for each sample in place of 8.6 (1.6 % of one core for stereo at 705.6 kHz), and words that clip at full scale: leave 0.01 dB of headroom.
- **Can it be heard?** At 44.1 kHz the two are equal to the ear. Above that both are far under hearing.

It cannot mend the DAC's own errors. No shaper can that does not know them.

## A DAC you have measured

For an R2R ladder whose step across zero is not the right size, and whose owner has a bench to find out. **Whoever has not measured takes `ladder-quiet`.** There is no ready-made value: a guess of 1.25 on a DAC with another step was worse in our model than no correction.

**What to measure.** The DAC's settled output voltage for word −1 and for word 0, at the word length you will play with (16 to 20 bits), through a connection that passes direct current. For 16 bits sent as 24, word −1 has its lowest eight bits clear.

1. Send each word as a constant, back and forth many times, and average the difference of the two voltages, separately in both directions. It is small: with a DAC of 2 V rms the right step is 86 µV at 16 bits and 22 µV at 18.
2. Find the ideal step: send constant words over a wide range, draw a line through the voltages, and take its slope for one word.
3. The figure is the first divided by the second. 1.0 is right, 1.23 is a step 23 % too large. Do it for the left and the right channel.
4. Write both into the host's settings, here for 18 bits, and set `bits = 18` and `dither = "ladder-measured"` in that output:

```toml
[ladder]
measured = [18, 1.23, 1.16]
```

5. Check at the DAC's analogue output, with a tone of −60 dBFS and one of −100 dBFS: harmonics and noise must be lower than with `ladder-quiet`. If not, go back to that.

The host takes figures from 0.5 to 1.5 and refuses others, a missing section, and another word length than the measured one. Mono takes the left figure. Temperature, an analogue volume control or processing inside the DAC can make a measurement worthless; measure again when something changes.

**What it gains**, in our model of three ladders good to 16 bits whose steps across zero are 1.9, 0.6 and 0.6 times the right size (the first got 1.5, the most it takes). Error in the worst hearing band, mean of the three, in dB over the threshold of hearing with full scale at 105 dB SPL. Under 0 is not heard.

| 16 bits | Not corrected (`ladder-steady`) | [`ladder-lifted`](ladder.md) | `ladder-measured`, exact | ... 0.15 of a step too high |
| --- | --- | --- | --- | --- |
| Tone of −60 dBFS, 44.1 kHz | −1.2 | **−14.2** | −10.8 | −8.2 |
| The same, 352.8 kHz | −1.4 | **−50** | −36 | −9.6 |
| Tone of −45 dBFS, 44.1 kHz | −1.1 | −3.1 | **−10.8** | −8.3 |
| Speech, 44.1 kHz | −0.5 | **−10.0** | −6.3 | |
| Soft piano, peaks at −37 dBFS | −0.3 | −0.4 | **−6.6** | |

So it is the only one that helps music over −57 dBFS, and it puts no direct current on the output. The two rows of music are from three other ladders with steps of 1.7 to 2.1, which also got 1.5.

**What an error in the figure costs.** In the model, with a tone of −60 dBFS at 16 bits, a figure 0.15 of a step too high costs 2.6 dB at 44.1 kHz and 26 dB at 352.8 kHz. That is still 7 to 8 dB better than no correction. On a DAC without this fault, or with a figure for another DAC, the correction **is** a distortion.

**What else you pay:** a shaper in the player's list that is right for one DAC only, and computing: 15.7 ns for each sample, 2.2 % of one core for stereo at 705.6 kHz. `ladder-quiet` takes 8.6.

## How it works

**The filter** has 48 taps and no feedback of its own, so nothing in it can ring. [`shape.py`](../../host/engine/crates/dsp-ladder-steady/design/shape.py) finds it by least squares: the noise in each hearing band against the threshold of hearing, a small extra weight on the bands where the ear is less keen, and a price on ultrasound that falls towards higher frequencies.

**The rounding.** A small even dither, a quarter of a step wide, keeps the loop awake in silence. Then a second random number picks one of the two words around the wanted level, with the chances that make the mean right. So there is no distortion, and 1.6 dB less noise than with triangular dither.

**The measured step.** With the step across zero g times the right size and d = (g − 1)/2, word w comes out of the DAC as w − d below zero and as w + d from zero up. The loop picks the word with the chances that make the mean of these **levels** right, and feeds back the level it got minus the level it wanted.

**Safety.** One rounding is wrong by at most 1.5 + 1/8 steps, whatever comes in, and the sizes of the taps add up to less than 5.75. So no word is farther than 10 steps from the music. Words are clipped outside the loop; from 176.4 kHz up [lost steps come back](dither-notes.md#clipped-crests) on the same crest. Broken numbers count as silence. Nothing is allocated while music plays, and there is no delay.

**The tests** (`cargo test -p dsp-ladder-steady`) hold these bounds, the noise against the formula, idle tones, block sizes, both channels, 30 dB less harmonics with the right step, and the words against [60-digit arithmetic](../../host/engine/crates/dsp-ladder-steady/design/check.py).

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Error feedback; the mean gain in dB is zero; least squares | as in [dither.md](dither.md#where-every-idea-comes-from) and [the survey](../research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md) |
| Threshold and bands of the ear | ISO 389-7:2005, Terhardt, Glasberg and Moore, through [our survey](../research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md) |
| Feeding back the level the DAC really makes | [our survey](../research/dsp/06-dither-noise-shaping/known-level-shaper.md) |
| Rounding between unequal steps with the right mean; the weights and prices | new here |

US 2008/0150773, on taking the measured errors of a DAC into the loop, was granted as US 7,969,335 and has lapsed; its parent US 7,362,247 has expired.
