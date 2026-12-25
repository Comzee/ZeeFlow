# Human: a gentle edge, drawn after what listeners prefer

`Status: built and measured by us` (digital measurements). One listener has compared it. Code: [`host/engine/crates/dsp-human`](../../host/engine/crates/dsp-human/src/lib.rs).

- **`human`**, for files of 44.1 and 48 kHz. **Best at:** short ringing with all treble to 20 kHz. **Price:** it is not closed at half the file's rate. A CD's last 3 kHz fade, and a mirror of them passes between 22.05 and 25 kHz.
- **`human-hires`**, for files of 88.2 kHz and up: one edge for all of them, closed at 44.1 kHz. **Best at:** the shortest ringing here, 0.1 ms. **Price:** what lies above 25 kHz fades.
- **`human-r26`** and **`human-r26-hires`**: the same for one DAC, the Gustard R26, with the 0.2 dB back that it loses at 20 kHz. [For another DAC](#for-your-own-dac) put its own figure in.

**Listening so far:** one listener with a Gustard R26 fed at 705.6 kHz switched between [`clear`](clear.md) and `human-r26`, knew which one played, and liked `human-r26` better: "less sharp" and "more liquid", and easy to notice. It has up to 0.2 dB more treble than `clear`, so less treble is not the reason. That is one listener who knew the setting, not a blind test. The [blind test](listening-test.md) tells you about your own ears.

**To try them:** filter `human`, filter for hi-res `human-hires`. The recommended filters [stay as they are](../sound-settings.md).

## The figures

As the player runs them ([`compare`](../../host/engine/crates/zeeflow-host/examples/compare.rs)); ringing is counted from the click's main lobe:

| From a CD to 705.6 kHz | **`human`** | [`clear`](clear.md) | [`taper-20`](taper.md) | `deep-linear` | `least-ringing-44` |
| --- | --- | --- | --- | --- | --- |
| −0.1 / −3 / −100 dB at, kHz | 20.32 / 21.69 / 24.80 | 21.19 / 21.40 / 21.94 | 20.44 / 20.93 / 21.95 | 20.08 / 20.57 / 21.85 | 20.45 / 21.57 / 31.66 |
| At 20 kHz | −0.02 dB | 0.00 | 0.00 | −0.04 | +0.04 |
| At 22.05 kHz | **−5 dB** | −300 | −300 | −145 | −6 |
| Strongest image of a tone up to 20 kHz | **−43 dB** | −296 | −296 | −262 | −60 |
| Rings before a click, above −60 / −100 dB, ms | **0.24** / 0.70 | 1.92 / 3.41 | 0.65 / 1.97 | 1.05 / 1.80 | 0.38 / 0.46 |
| Rings after it, ms | 0.47 / 0.71 | 1.92 / 3.41 | 1.25 / 2.01 | 1.05 / 1.80 | 0.38 / 0.46 |
| A step overshoots | 15.1 % | 13.8 | 13.9 | 13.4 | 14.0 |
| Loud, clipped music comes out higher by | 3.4 dB | 3.6 | 3.5 | 3.3 | 3.6 |
| Music held back | 22 ms | 311 | 57 | 26 | under 1 |
| One core, both channels | 0.7 % | 0.8 | 1.0 | 0.4 | 0.3 |

| `human`, `human-hires` from | 48 kHz | 88.2 | 176.4 |
| --- | --- | --- | --- |
| to | 768 kHz | 705.6 | 705.6 |
| −0.1 / −3 / −100 dB at, kHz | 21.29 / 23.41 / 28.50 | 25.03 / 30.56 / 42.89 | 25.03 / 30.56 / 42.89 |
| Strongest image of a tone up to 20 kHz | −66 dB | −294 | −298 |
| Rings before / after a click, above −60 dB, ms | 0.18 / 0.29 | 0.10 / 0.12 | 0.10 / 0.12 |
| Loud, clipped music comes out higher by | 3.4 dB | 2.4 | 2.6 |
| Music held back | 11 ms | 14 | 6 |

- **To 19 kHz nothing changes:** the level is right within 0.001 dB and no frequency comes later than another. 20 kHz comes 5 µs late from a CD.
- **The samples of the file stay** (`human`, to a whole multiple of its rate): only the points between them are computed.
- **On music:** in 12 CD tracks what passed between 22.05 and 25.2 kHz lay 56 to 104 dB under the music. Through a stage bent on purpose, −80 dB at full scale, it added −129 dB at most below 20 kHz.
- **Limits:** up only, to at least twice the file's rate, `human-r26` from 352.8 kHz on. A mirror above half the file's rate needs a clean stage behind the DAC; if in doubt take a filter that is closed, such as [`taper-20`](taper.md) or [`clear-faint`](clear-faint.md).

## Why this shape

What listeners report was gathered first, blind tests before the others, and the shape drawn after it:

- **Flat, no "warm" droop.** Slow filters and no filter at all lose 1.7 to 3 dB between 15 and 20 kHz. Listeners call that relaxed about as often as dull or "a curtain".
- **A gentle edge about half the rate.** In Bruno Putzeys' own blind test the sharpest filter was the easiest to hear, 20 of 20, and one centred on half the rate was nearly transparent. Three others who tuned filters by ear, two of them in one community and on the same R2R DAC, came out near the same shape: flat to about 20 kHz, a few kHz of fall, straight or nearly straight phase. Another large camp prefers very steep, long filters.
- **Straight phase to 19 kHz, bent only in the edge.** A blind test with 45 listeners found no winner between linear and minimum phase; some who tune by ear like a little of the second. Here two thirds of the ringing above −60 dB comes after the sound.
- **Hi-res: one short edge.** There listeners hear no difference or prefer the shorter filter.
- **R2R or not does not matter:** nothing published ties steepness or phase to a kind of DAC.

## For your own DAC

Many DACs lose a little treble in their output stage. The only published measurement of the R26 shows one pole near 91.6 kHz, read from a graph to about ±0.05 dB at 20 kHz. With the steps it holds between two samples that is −0.05 dB at 10 kHz, −0.12 at 15 and −0.21 at 20.
`human-r26` gives it back with three more taps, alike on both sides, so the phase stays. **On any other DAC it is simply 0.2 dB too much at 20 kHz.** For yours, take the level it has lost at 20 kHz at a high rate, `d` dB, and put in `R26_HZ`' place 20,000 / √(10^(d/10) − 1).

## How it works

The fall is a sum of 88 small steps under one Kaiser window, each with a share for ringing that is alike on both sides and one for ringing of opposite signs, as in [`taper`](taper.md#how-it-works). New here:

1. **The edge is its own mirror about half the file's rate.** Then it and its first image add up to one, and at the file's own samples every tap but the middle one is nothing. The two mirror steps carry the same share, with the second part turned round.
2. **It begins at 19 kHz** and may end at 25.1 (from 48 kHz: 29). Twice the room is half the ringing.

Least squares finds the shares with the least ringing. It is weighed by how keen an ear is near 20 kHz and by what a click hides around itself. Papers on hearing are a guide there and not the last word: with both weights left out the ringing moves by 0.2 ms at most and the level at 20 kHz by 0.02 dB.
[`design/edge.py`](../../host/engine/crates/dsp-human/design/edge.py) does all three edges in under a second.

## Check it

In `host/engine`:

- `cargo test --release -p dsp-human`: level, delay, edges, ringing, the file's own samples, any blocks, what it refuses.
- `ZF_SENDER_ALLOW_FAKE=1 cargo run --release -p zeeflow-host --example compare -- 44100 705600 human clear taper-20 deep-linear least-ringing-44`: the first table.
- `python3 -I crates/dsp-human/design/edge.py`: the tables in `src/tables.rs`, to the last digit with the same NumPy and SciPy.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Steps under one window, two kinds of share, least squares with weights from hearing | [`taper`](taper.md) |
| An edge that keeps the samples | textbook: the Nyquist or "M-th band" filter |
| What listeners prefer | [our survey](../research/dsp/05-psychoacoustics-audibility/listeners-and-filters.md) |
| The R26's output stage | L7Audiolab, through [our notes on the R26](../research/dsp/08-dac-architecture/gustard-r26-evidence.md) |
| 19 and 20 kHz, 44.1 kHz for all hi-res files, 88 steps, the lift | our choices |

No patent search was made.

## Open

- A blind test, and other DACs.
- The R26's true response at 705.6 kHz: the graph is from 48 kHz.

## Ask your LLM

- "Read `docs/dsp/human.md` and `dsp-human/src/lib.rs`. My DAC is 0.35 dB down at 20 kHz when it gets 384 kHz. Add `human-mine` with that loss given back, and a test that it comes out flat."
