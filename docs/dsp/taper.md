# Taper: less ringing before a sound than after it

`Status: built and measured by us` (digital measurements and models of hearing). Nobody has listened yet. Code: [`host/engine/crates/dsp-taper`](../../host/engine/crates/dsp-taper/src/lib.rs).

- **`taper-20`**, for files of 44.1 and 48 kHz. **Best at:** ringing *before* a click. **Price:** more ringing after it than before, treble above 20.4 kHz from a CD, and a phase that is not quite linear above 20 kHz. How much of each depends on the file:

  | | From 44.1 kHz | From 48 kHz |
  | --- | --- | --- |
  | Ringing before a click, against [`clear`](clear.md) | 19 dB fainter | 28 dB fainter |
  | Ringing after it, against `clear` | only 2 dB fainter | 21 dB fainter |
  | Before / after, against [`clear-faint`](clear-faint.md) | 6 dB fainter / 15 dB stronger | 6 dB fainter / 3 dB stronger |
  | −0.1 dB at; `clear-faint`; `clear` | 20.44; 20.18; 21.19 kHz | 20.90; 20.43; 23.06 kHz |
  | 21 kHz comes later than the bass by | 0.17 ms, the most anywhere | 0.03 ms; the most is 0.08 at 22 kHz |

  From a CD a step overshoots by 13.9 % after it, with `clear` by 13.6.
- **`taper-hires`**, for files of 88.2 kHz and up. **Best at:** short ringing, under −100 dB after 0.24 ms from 88.2 kHz and 0.08 ms from 176.4. **Price:** treble fades from 28.2 kHz (files of 88.2), 29.0 (96), 34.3 (176.4) and 35.9 (192), and a step overshoots by 13.2 % after it, against 11.7 with `bell-gentle-linear` (88.2 → 352.8 kHz).

**Can you hear the difference? By every figure here, no.** The ringing of all these filters, `clear` included, is under the threshold of hearing. That less ringing before a sound is worth more after it rests on the ear being nearly deaf for some 10 ms after a loud sound. Nobody seems to have measured that at 20 kHz.

**Which one do I pick?** Both stand beside the others in [one table](clear-faint.md#which-one-do-i-pick).

**To try them:** filter `taper-20`, filter for hi-res `taper-hires`. The recommended filters [stay as they are](../sound-settings.md). They take every rate the host plays, 44.1 to 192 kHz, but no other, such as 32 kHz.

## The figures

As the player runs them ([`compare`](../../host/engine/crates/zeeflow-host/examples/compare.rs)); ringing is counted from the click's main lobe:

| | `taper-20` | `clear` | `taper-20` | `taper-hires` | `bell-gentle-linear` | `taper-hires` |
| --- | --- | --- | --- | --- | --- | --- |
| From / to, kHz | 44.1 / 705.6 | 44.1 / 705.6 | 48 / 768 | 88.2 / 705.6 | 88.2 / 705.6 | 176.4 / 705.6 |
| −0.1 / −3 dB at, kHz | 20.44 / 20.93 | 21.19 / 21.40 | 20.90 / 21.85 | 28.2 / 32.7 | 35.3 / 36.7 | 34.3 / 49.5 |
| Rings before a click, above −60 / −100 dB, ms | 0.65 / 1.97 | 1.92 / 3.41 | 0.49 / 1.08 | 0.13 / 0.23 | 0.38 / 0.64 | 0.04 / 0.07 |
| Rings after it, ms | 1.25 / 2.01 | 1.92 / 3.41 | 0.67 / 1.06 | 0.14 / 0.22 | 0.38 / 0.64 | 0.04 / 0.07 |
| Loud, clipped music comes out higher by | 3.5 dB | 3.6 | 3.5 | 2.3 | 2.8 | 1.8 |
| Music held back | 57 ms | 311 | 30 | 8 | 13 | 6 |
| One core, both channels | 0.9 % | 0.7 | 0.9 | 0.7 | 0.4 | 0.7 |

- **To 20 kHz nothing changes:** the level is right within 10⁻⁹ dB, and no frequency comes later than another. The bend in the phase lies wholly in the edge.
- At half the file's rate and above, everything is at −290 dB or lower.
- Like every filter that rings it puts peaks between the samples above them. [Headroom and the limiter](level.md) stand behind it.
- A broken sample, not a number or more than 24 dB over full scale, counts as silence.

## How it works

The fall from 20 kHz to half the file's rate is a sum of 88 small steps under one Kaiser window, as in [`clear`](clear.md#many-small-steps). Here the share of a step is a complex number `a + ib`: at the frequency `f` it adds to the click

```
[a sin(2π f t) + b (cos(2π f t) − 1)] / (π fs t)
```

The part with `a` is the same on both sides of the click, the part with `b` has opposite signs. So `b` can take from the ringing before the click and give to the ringing after it. The `b` of all steps add up to nothing, and that keeps the timing of everything below the edge.

What is made small is the ringing, weighed in two ways: at each frequency by the threshold of hearing there, and at each moment by what the click hides, for about 1 ms before it and 10 ms after. A small second term keeps the late ringing down, heard or not. This is a least-squares problem with one answer: [`design/edge.py`](../../host/engine/crates/dsp-taper/design/edge.py), a few seconds for all six rates.

By this ruler `taper-20` stands at −38.1 dB from a CD, 0 being just heard, and `clear` at −28.0. The same method with linear phase reaches −35.6. In this model no filter that keeps 20 kHz, closes at 22.05 and has no more late ringing gets below −39.2; the script prints these bounds. If a sound hides only 1 ms after it too, the lead over `clear` shrinks from 10 dB to 3.

Each stage runs in blocks of at most 1024 source samples, so the wait stays short ([short blocks](resampling.md#short-blocks)).

## Check it

In `host/engine`:

- `cargo test -p dsp-taper`: edges, ringing on both sides, exact sums at both ends of a track, tones across the families, blocks of any size, a reset, broken samples, and no memory allocated.
- `ZF_SENDER_ALLOW_FAKE=1 cargo run --release -p zeeflow-host --example compare -- 44100 705600 taper clear`: the figures above.
- `python3 crates/dsp-taper/design/edge.py`: scores and bounds; with `--write` it makes `src/tables.rs` anew. Another linear algebra library can change the last digits.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Low-pass as a sum of steps under a Kaiser window | [`clear`](clear.md#where-every-idea-comes-from) |
| Complex shares, level and phase of the edge found together | new here, as far as we know |
| Threshold of hearing near 20 kHz | Ashihara and others, 2006 and 2007, through [our survey](../research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md) |
| What a click hides | Feth and O'Malley, 1977, through [our survey](../research/dsp/05-psychoacoustics-audibility/temporal-resolution-and-masking.md); its reach at 20 kHz is our guess |
| 88 steps, window shape 36, where the edges begin, the weight of the late ringing | our choices |

**How it came about:** an LLM worked both filters out for this repo, from the public sources in the table and by its own calculation ([`edge.py`](../../host/engine/crates/dsp-taper/design/edge.py) does it again). No code and no filter table came from another program.

## Open

- Listening, real recordings, and the output of a DAC.
- How long a sound hides what follows at 20 kHz. The case for this filter hangs on it.

## Ask your LLM

- "Read `docs/dsp/taper.md` and `design/edge.py`. Make a version for files of 32 kHz that keeps everything to 14.5 kHz, show me its ringing before and after a click, and add it with a test."
