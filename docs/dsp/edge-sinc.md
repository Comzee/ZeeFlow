# Sinc filters that keep the band to its edge

`Status: built and measured by us` (the filters; digital measurements). Code: [`host/engine/crates/dsp-edge-sinc`](../../host/engine/crates/dsp-edge-sinc/src/lib.rs).

The textbook way to compute the points between samples is the sinc function, which would have to be endless. Every filter here is a sinc that is faded out at both ends. It cuts at half the lower sampling rate or a hair below, so it keeps everything the recording has.
Three things tell the six apart: how long they are, how they are faded, and where exactly they cut.

**What they do:** from a CD they are within 0.1 dB to 21,976 Hz or higher, and take any ratio, up or down (44.1 to 48 or to 768 kHz too). The [long sincs](long-sinc.md) close 0.25 to 1.5 kHz earlier.
**Start within this family: `hann-16k`**, images of 0 to 20 kHz at −199 dB for 0.5 % of a core and 0.19 s of wait. `lobe-1k` waits 0.10 s, with images at −97 dB. What we tried and left is in [edge-sinc-notes.md](edge-sinc-notes.md).

## The choices

| Name | Fade | Delay at 44.1 kHz | Images of 0 to 20 kHz | Under −100 dB for good from | Table at 16x | What sets it apart |
| --- | --- | --- | --- | --- | --- | --- |
| `lobe-1k` | lobe | 12 ms | −97 dB | 24,466 Hz | 0.13 MB | ringing above −100 dB for 11 ms, the shortest here |
| `lobe-4k` | lobe | 46 ms | −121 dB | 22,654 Hz | 0.5 MB | images 24 dB under those of `lobe-1k`, for 0.13 s more wait |
| `lobe-16k` | lobe | 0.19 s | −145 dB | 22,201 Hz | 2 MB | images at one step of 24 bits |
| `lobe-64k` | lobe | 0.74 s | −169 dB | 22,088 Hz | 8 MB | −100 dB 38 Hz past Nyquist |
| `lobe-128k` | lobe | 1.49 s | −181 dB | 22,069 Hz | 17 MB | −100 dB 19 Hz past Nyquist, the narrowest here |
| `hann-16k` | Hann | 0.19 s | −199 dB | 22,096 Hz | 2 MB | the lowest images here; returns the original samples unchanged at whole ratios |

More figures, 44.1 → 705.6 kHz (`cargo test -p dsp-edge-sinc -- --nocapture` prints them, and those from 88.2 kHz):

| Name | −0.1 dB / −3 dB at, Hz | At Nyquist | Ripple 20 Hz to 20 kHz | Ringing each side above −60 / −100 / −140 dB, ms |
| --- | --- | --- | --- | --- |
| `lobe-1k` | 21,976 / 22,013 | −13 dB | 0.0002 dB | 5.1 / 11.4 / 11.6 |
| `lobe-4k` | 22,032 / 22,041 | −13 dB | 0.00001 dB | 6.9 / 43.7 / 46.4 |
| `lobe-16k` | 22,045 / 22,048 | −13 dB | below 10⁻⁶ dB | 7.2 / 152 / 185 |
| `lobe-64k` | 22,049 / 22,049 | −13 dB | below 10⁻⁷ dB | 7.2 / 410 / 736 |
| `lobe-128k` | 22,049 / 22,050 | −13 dB | below 10⁻⁷ dB | 7.2 / 563 / 1457 |
| `hann-16k` | 22,046 / 22,049 | −6 dB | below 10⁻⁸ dB | 7.2 / 133 / 180 |

- **Up to 20 kHz** the shortest is flat within 0.0002 dB. Longer ones change what happens at 22 kHz and above, and ring longer there: 11 to 563 ms above −100 dB.
- **For the converter**, weaker images mean less ultrasonic signal to intermodulate in its analogue stage. `hann-16k` has them 18 dB lower than `lobe-128k` at an eighth of the length. At the last hertz it is the other way round: −6 against −13 dB at Nyquist, so music between 21.9 and
  22.05 kHz keeps a mirror image just above.
- **Ringing left at the edge** by the recording's own filter passes through all six.
- **From 88.2 kHz up** the same filters cut at 44.1 kHz or higher and ring half as long or less. `lobe-1k` delays by 6 ms there.
- **Down**, the cut follows the lower rate. What lies within a few hertz above the new Nyquist folds back only 6 to 13 dB weaker, further up it is removed as in the table. Filters that close earlier are on the [classic](classic-sinc.md) and [plateau](plateau.md) pages.
- **Equal rates**: the samples pass through untouched.

### What they cost

One channel; share of one core, and what one channel holds and waits for. Channels are independent, so each can have its own core.

| Name | 176.4 kHz | 705.6 kHz | 768 kHz from 44.1 | DSD256 | Memory, PCM / DSD256 | To start | Music held back at 705.6 kHz |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `lobe-1k` | 0.1 % | 0.3 % | 0.7 % | 1.6 % | 4 / 5 MB | 2 ms | 0.10 s |
| `lobe-4k` | 0.1 % | 0.6 % | 1.2 % | 1.9 % | 9 / 10 MB | 6 ms | 0.23 s |
| `lobe-16k` | 0.1 % | 0.7 % | 0.9 % | 2.3 % | 10 / 12 MB | 8 ms | 0.19 s |
| `lobe-64k` | 0.3 % | 2.3 % | 2.7 % | 4.1 % | 29 / 38 MB | 60 ms | 0.74 s |
| `lobe-128k` | 0.2 % | 1.1 % | 1.3 % | 2.5 % | 78 / 99 MB | 100 ms | 1.5 s |
| **`hann-16k`** | 0.1 % | 0.5 % | 0.8 % | 1.7 % | 10 / 12 MB | 7 ms | 0.19 s |

All measured on one core of an i9-12900K that was busy with other work, best of several runs, with [our convolver](convolver.md); print them with `cargo run --release -p dsp-fir-tools --example options -- cost`. Memory is for one channel alone; the program prints the share of each of two channels, which is lower, because they share the tables. Not measured on a small ARM board or an old PC. `lobe-64k` costs more than the filter twice its length because the convolver runs it in smaller blocks, with half the wait and less memory.
The wait is the filter's delay and the convolver's block; `lobe-1k` alone delays by 12 ms.

**Headroom.** Loud, clipped music comes out 3.9 dB higher, a jump overshoots by 14 %.

## How it works

With t in samples of the lower rate, each tap is `sinc(c·t) · window(2t/span)`, scaled so that a constant keeps its level.

### Window and edge

- **Lobe**: the main lobe of a wider sinc (Lanczos' window). It ends in a corner, so images fall by 12 dB per octave of distance from the edge, and by 12 dB with every doubling of the length.
- **Hann**: cos². It ends smoothly: 18 dB per octave.
- **The edge** of the lobe filters lies half a bin under Nyquist (a bin is the lower rate divided by the span, 43 Hz for `lobe-1k`, 0.3 Hz for `lobe-128k`). That turns −6 dB at Nyquist into −13 dB. The Hann filter sits exactly on Nyquist, which makes every tap at
  a source sample 0 except the centre one: original samples come back exactly at whole ratios. The lobe filters change them, by −34 dB (`lobe-1k`) to −55 dB (`lobe-128k`) for full-band noise, nearly all of it within a few bins of Nyquist where music has next to nothing.

Windows at equal length, in bins from Nyquist ([`windows.py`](../../host/engine/crates/dsp-edge-sinc/design/windows.py)):

| Window, edge | −0.1 dB | At Nyquist | Under −100 dB for good | Under −120 dB |
| --- | --- | --- | --- | --- |
| **lobe, half a bin under** | −1.70 | −13 dB | 56 | 179 |
| **Hann, at Nyquist** | −1.45 | −6 dB | 17 | 36 |
| Kaiser, beta 6 | −1.60 | −6 dB | 150 | beyond 400 |
| Kaiser, beta 10 | −2.15 | −6 dB | 3.3 | 35 |
| none | −8.0 | −6 dB | beyond 400 | beyond 400 |

At equal length Hann is lower everywhere but at Nyquist and in the first few bins past it. The lobe filters are here because public measurements exist for them. A longer Hann is one line in `ALL`: at a span of 65,535 it is under
−100 dB 11.5 Hz past Nyquist, the lobe 37.7 Hz.

### Two stages

A single table for 44.1 → 768 kHz (ratio 2560/147) would need 42 million taps for `hann-16k`. So the named filter only runs between the lower rate and a power-of-two multiple of it, at most 16x, and a short second filter does the rest
([`stages.rs`](../../host/engine/crates/dsp-fir-tools/src/stages.rs)). That takes 262 thousand and 2,861 taps. The second filter has room: the band it must keep ends at 22 kHz and the first thing it must remove lies near 684 kHz. It is a Kaiser-windowed sinc, 240 dB down, with a
ripple below 10⁻¹⁰ dB. Kaiser's own formulas for 240 dB reach only 223, so its length and shape were found by measurement ([`second_stage.py`](../../host/engine/crates/dsp-fir-tools/design/second_stage.py)).

Two stages against one: the images of a 19,997 Hz tone, 44.1 → 48 kHz, are as low as with one table or lower (tested). Refused are only rates a few hundred hertz apart, such as 44,100 to 44,101 Hz, where the second filter would need more than 4 million taps.

Taps are computed with angles reduced as whole numbers and with `+ − × ÷` and square roots only, so a table has the same bits on every machine. Largest error against 40-digit values: 1.1·10⁻¹⁶ of full scale.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Windowed sinc; Lanczos and Hann windows | textbook; Harris's 1978 survey of windows |
| What the Lanczos window does to a long sinc | [our survey](../research/dsp/02-fir-design-long-filters/window-method.md#46-the-lanczos-window) |
| Spans of 4096, 16,384, 65,536 and about 131,072 samples | [HQPlayer manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6, p. 36 |
| Span of 1024 | [Sautium atlas](https://sautium.net/hqplayer/atlas/): 1023 source samples that are not zero |
| Half a bin under Nyquist for the lobe, exactly on it for Hann | new here: it gives −12.95 and −6.02 dB at Nyquist, where the atlas shows −13.0 and −6.0; "Window and edge" says what each is good for |
| Span = the round number minus 1 | new here: the window's zero ends then need not be stored |
| At most 16x in the first stage | HQPlayer manual, p. 37, "two stages with minimum 16x intermediate rate" |
| The steep filter at the lowest rate | textbook: Crochiere and Rabiner, *Multirate Digital Signal Processing* |
| Second filter: length 16.75, beta 26.3 | new here: `second_stage.py` |
| Neumaier sum, series for sine and Bessel I0 | textbook |
| Published figures in the tests | Sautium atlas, CC BY 4.0 |

They do the same job as HQPlayer's publicly documented sinc-short and sinc-L family: sinc-short (`lobe-1k`), sinc-Ls and sinc-medium (`lobe-4k`), sinc-Lm and sinc-long (`lobe-16k`), sinc-Ll (`lobe-64k`), sinc-L (`lobe-128k`), sinc-Lh and sinc-long-h (`hann-16k`).
How that program computes them is not published; this is our own design, checked against public measurements of its output. All 84 published edges, levels at Nyquist and ringing times in `tests/figures.rs` are met to the last printed digit, or one unit beside it.

## Two versions, one table

There were two versions of these filters, with the same windows, edges and (but for two samples in 131,071) the same lengths. Their figures are equal, apart from 0.5 dB on the images of the longest. Here is the version that splits odd ratios into two stages: 2.1 MB of taps for 44.1 → 768 kHz
where the other needed 336 MB. From the other come the single tap for equal rates and the measurements in the [notes](edge-sinc-notes.md).

## What is not known

- Ratios other than 8x and 16x have no published figures to compare with; they are checked against the design only.
- How the published filters go down, or to DSD rates, inside. Ours is our own choice.
- Listening comparisons: open; all six are there to try.
