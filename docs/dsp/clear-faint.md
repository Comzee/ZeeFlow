# Clear, faintest ringing

`Status: built and measured by us` (digital measurements and models of hearing). Nobody has listened yet. Code: [`dsp-clear/src/faint.rs`](../../host/engine/crates/dsp-clear/src/faint.rs).

**`clear-faint`** is a filter in linear phase for music of any rate. From a CD it keeps everything to 20 kHz, lets nothing through from 22.05 kHz, and falls between the two in a shape that leaves little ringing where an ear is keen. Hi-res files get gentler edges of their own.

- **Best at:** ringing that is faint on both sides of a click. From a CD it is 13 dB fainter than with [`clear`](clear.md) before the click and 17 after it.
- **Price:** a CD's treble begins to fade at 20.2 kHz, with `clear` at 21.2. Files of 88.2 and 96 kHz fade from 30.6 kHz, those of 176.4 and 192 from 39.8.

**Can you hear the difference? By every figure here, no.** The ringing of every filter in the tables below, `clear` included, is under the threshold of hearing.

**To try it:** filter `clear-faint`, and the same name for hi-res. The recommended filters [stay as they are](../sound-settings.md).

## Which one do I pick?

**For CDs.** 44.1 → 352.8 kHz, each filter run as the player runs it:

| Filter | Pick it for | Price | −0.1 dB at | Strongest from 22.05 kHz up | Ringing against the threshold, before / after a click | Above −60 dB, before / after | A step overshoots, before / after | Music held back |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`clear`](clear.md) | the most treble with nothing let through | the strongest ringing here, the longest wait | 21.19 kHz | −302 dB | −14 / −12 dB | 1.94 / 1.94 ms | 13.6 / 13.6 % | 402 ms |
| **`clear-faint`** | the faintest ringing after a click with all treble to 20 kHz | treble from 20.2 kHz | 20.18 | −300 | −27 / **−29** | 0.84 / 0.84 | 13.5 / 13.5 | 50 |
| [`taper-20`](taper.md) | the faintest ringing before a click, and a little more treble than `clear-faint` | from a CD only 2 dB better than `clear` after the click; bent phase above 20 kHz | 20.44 | −292 | **−33** / −14 | 0.67 / 1.27 | 13.1 / 13.9 | 57 |
| `deep-linear`, [the start](../sound-settings.md) | short ringing, light work, a short wait | −0.04 dB at 20 kHz, closed less tightly | 20.08 | −145 | −18 / −16 | 1.07 / 1.07 | 13.4 / 13.4 | 25 |
| [`bell-gentle-linear`](gauss.md) | a gentle fall that also calms ringing in the recording | treble from 17.6 kHz, 64 dB down at 20 | 17.63 | −302 | −21 / −21 | 0.79 / 0.79 | 12.4 / 12.4 | 26 |
| [`clean-edge-round`](source-care.md) | ringing as faint as `clear-faint` with a third of its wait | treble from 18.3 kHz, 21 dB down at 20 | 18.28 | −277 | −29 / −28 | 0.71 / 0.71 | 12.5 / 12.5 | 16 |

From 48 kHz `taper-20` does better: [its page](taper.md) has both. [`human`](human.md) rings shorter than all of these before a click, and pays with a faint mirror above 22.05 kHz.

**For hi-res files.** 88.2 → 352.8 kHz:

| Filter | Pick it for | Price | −0.1 dB at | Ringing above −60 / −100 dB, the longer side | Music held back |
| --- | --- | --- | --- | --- | --- |
| [`clear-hires`](clear.md#for-hi-res-files) | everything the file holds | the longest ringing and wait | 44.02 kHz | 3.30 / 29.5 ms | 497 ms |
| [`bell-gentle-linear`](gauss.md), the start | music to 35 kHz with short ringing | twice the ringing of the three below | 35.3 | 0.40 / 0.65 | 13 |
| **`clear-faint`** | the most treble of these last three | the longest wait of the three, though short | 30.6 | 0.18 / 0.26 | 8 |
| [`taper-hires`](taper.md) | the shortest ringing, by a hair | a step overshoots by 13.2 % after it, with `clear-faint` 11.6 | 28.2 | 0.16 / 0.24 | 7 |
| [`clean-edge-round`](source-care.md) | nearly the same with the shortest wait | treble from 27.6 kHz; closed at −279 dB, the others near −300 | 27.6 | 0.20 / 0.29 | 4 |

The last three are nearly the same filter. Their ringing lies more than 130 dB under the threshold.

**How "against the threshold" is measured.** A click of one full-scale sample goes in, the hardest case there is. What comes out is cut into pieces of 1.5 ms, and the strongest piece that does not hold the click itself is compared with what a keen ear can just hear: 75 dB SPL at 20 kHz, 88 at 22, with a full-scale tone at 108 dB SPL. 0 dB is just heard, less is not heard.
That a loud sound hides fainter ones around it is not counted. A tone of 20 kHz at the threshold reads +6 dB, so the ruler is too strict by that much. It was a separate check and its program is not in this repo; edges, lengths and waits you can repeat with [`compare`](#check-it), which leaves out the click's own main lobe (0.02 ms from a CD).

If a sound hides what follows for some 10 ms, also at 20 kHz, ringing after a click matters less and `taper-20` gains on `clear-faint`. Nobody seems to have measured that at 20 kHz.

## More figures

From `compare`, as the player runs them:

| `clear-faint` from | 44.1 kHz | 48 | 88.2 | 96 | 176.4 |
| --- | --- | --- | --- | --- | --- |
| to | 705.6 kHz | 768 | 705.6 | 768 | 705.6 |
| −0.1 / −3 / −100 dB at, kHz | 20.18 / 20.74 / 21.88 | 20.43 / 21.58 / 23.67 | 30.6 / 33.9 / 42.3 | 30.6 / 33.9 / 42.3 | 39.8 / 49.7 / 74.6 |
| Rings on each side, above −60 / −100 dB, ms | 0.82 / 2.45 | 0.61 / 1.30 | 0.17 / 0.25 | 0.17 / 0.25 | 0.06 / 0.08 |
| Loud, clipped music comes out higher by | 3.4 dB | 3.2 | 2.4 | 2.5 | 2.0 |
| Music held back | 50 ms | 26 | 8 | 5 | 6 |
| One core, both channels (`clear`) | 0.8 % (0.7) | 0.9 (0.8) | 0.6 (0.7) | 0.7 (0.7) | 0.6 (0.7) |

- Up to 20 kHz the level is right within 0.001 dB, and it never lifts any frequency by more than that. At half the file's rate it is near −300 dB.
- Above −100 dB it rings longer than `deep-linear` from a CD, 2.45 against 1.80 ms.
- Like every filter that rings it can put a peak between the samples above them: at most +8.4 dB from a CD, whatever the samples. [Headroom and the limiter](level.md) stand behind it.

## How it works

The response is a sum of narrow falling steps under one Kaiser window, as in [`clear`](clear.md#many-small-steps). Two things are new:

1. **What is made small is what an ear could come nearest to noticing.** The ringing at each frequency is weighed by the threshold of hearing there, and at each moment by what the click itself hides before and after it. At 20 kHz the ear is 7 dB keener than at 22, so ringing near the upper end counts less. A second, weak term keeps the plain ringing short, heard or not. For hi-res files, where nobody hears the edge, that term decides alone.
2. **A step may weigh less than nothing,** as long as the whole response never rises above +0.001 dB nor falls below nothing.

This is a sum of squares under linear limits. It has one answer, found exactly in a finite number of steps: [`design/faint.py`](../../host/engine/crates/dsp-clear/design/faint.py), a few seconds in all. Its ruler, [`design/ear.py`](../../host/engine/crates/dsp-clear/design/ear.py), is another one than that of the table: it does count what the click hides.

`clear` stretches one shape over all rates. That wastes room: a CD leaves 2 kHz between 20 kHz and the end of what it holds, a file of 48 kHz 4, one of 88.2 kHz 24. Here the lower of the two rates picks the shape:

| Lower rate | Within 0.001 dB to | −3 dB | Closed at | Window, each side | With the rate |
| --- | --- | --- | --- | --- | --- |
| below 48 kHz | 20.0 kHz | 20.7 | 22.05 | 36 ms | stretches |
| 48 kHz to below 88.2 | 20.0 kHz | 21.6 | 24.0 | 18 ms | stretches |
| 88.2 kHz to below 176.4 | 28.4 kHz | 33.9 | 44.1 | 4 ms | stays in Hz |
| 176.4 kHz and up | 33.4 kHz | 49.7 | 80 | 1.2 ms | stays in Hz |

The filter runs in blocks of at most 1024 source samples. With the long blocks the [engine](resampling.md#short-blocks) would choose, the host would hold back 319 ms of a CD in place of 50; the samples are the same within 2·10⁻¹⁵.

## Check it

In `host/engine`:

- `cargo test -p dsp-clear`: that no input makes it loud, the figures, any two rates, the wait, first and last sample, and no memory allocated.
- `ZF_SENDER_ALLOW_FAKE=1 cargo run --release -p zeeflow-host --example compare -- 44100 352800 clear taper deep-linear bell-gentle-linear clean-edge-round`: edges, ringing, waits.
- `python3 -I crates/dsp-clear/design/faint.py`: the weights in `src/faint.rs`, to the last digit.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Low-pass as a sum of steps under a Kaiser window | [`clear`](clear.md#where-every-idea-comes-from) |
| Least squares with linear limits | textbook; Lawson and Hanson, *Solving Least Squares Problems*, 1974, ch. 23 |
| Ringing weighed by hearing as the target, weights of any sign, one edge for each kind of file | new here, as far as we know |
| Threshold of hearing | ISO 389-7 to 18 kHz; above it the lowest found by Ashihara and others, 2006 and 2007, through [our survey](../research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md) |
| What a click hides | before: Feth and O'Malley, 1977; after: Jesteadt, Bacon and Lehman, 1982, through [our survey](../research/dsp/05-psychoacoustics-audibility/temporal-resolution-and-masking.md) |
| A gentle filter for hi-res files | P. G. Craven, 2004, through [our survey](../research/dsp/04-phase-time-domain-apodizing/apodizing.md) |
| 20 dB keener than the median, 110 dB SPL in the design, the windows, 28 and 33 kHz | our choices |

No patent search was made.

## Open

- Listening. By these figures nobody should hear a difference to `clear` or `deep-linear`; a blind test would check the ruler.
- Real recordings, and the output of a DAC and a tweeter.
- How long a sound hides what follows at 20 kHz.

## Ask your LLM

- "Read `docs/dsp/clear-faint.md` and `design/faint.py`. I am 60 and hear nothing above 12 kHz. Draw an edge that begins at 16 kHz, show me how much shorter it rings, and add it under a new name with a test."
