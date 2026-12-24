# Very long sinc filters

`Status: built and measured by us` (the filters; digital measurements). Code: [`host/engine/crates/dsp-long-sinc`](../../host/engine/crates/dsp-long-sinc/src/lib.rs).

A CD holds 44,100 numbers per second. An upsampling filter computes the points in between, and has one job: keep the music, which ends near 20 kHz, and remove its mirror images, which begin just above 22.05 kHz. The filters here do that in the
extreme way: each new point is computed from thousands of source samples, up to a second and a half of music.

**What they do:** the fall from −0.1 to −100 dB takes 9 to 141 Hz. Ripple up to 20 kHz is below 10⁻¹² dB, images are at −267 dB or less. They delay by 46 to 743 ms at 705.6 kHz, and ring at the edge for 23 to 164 ms on each side above −100 dB.
**Start within this family: `flattop-short`**, −100 dB from 21.11 kHz with 46 ms of delay at 0.4 % of a core. What we tried and left is in [long-sinc-notes.md](long-sinc-notes.md).

## The choices

| Name | Taps | Window | −6 dB at 44.1 kHz | What sets it apart |
| --- | --- | --- | --- | --- |
| `flattop-short` | 4096 per source sample | flat-top | 21,025 Hz | edge 141 Hz wide, 46 ms of delay |
| `flattop-fixed` | 1,048,576 in all | flat-top | 21,025 Hz | the same count at every rate; from CDs to 705.6 kHz it is the same filter as `flattop-long` |
| `flattop-long` | 65,536 per 44.1/48 kHz sample | flat-top | 21,025 Hz | the edge within 11 Hz at every output rate |
| `gauss-late` | as `flattop-long` | Gaussian | 21,794 Hz | the latest edge: −0.1 dB at 21,790 Hz |
| `gauss-early` | as `flattop-long` | Gaussian | 20,512 Hz | the earliest edge: −100 dB from 20,520 Hz, below the ringing a recording's own filter may have left near 22 kHz |

Measured from the taps, 44.1 → 705.6 kHz (`cargo test -p dsp-long-sinc -- --nocapture` prints all of it, and the other rates):

| Name | −0.1 / −3 / −100 / −240 dB at, Hz | Highest lobe | Ringing each side above −60 / −100 / −140 dB, ms | Delay | Tables |
| --- | --- | --- | --- | --- | --- |
| `flattop-short` | 20,971 / 21,009 / 21,112 / 21,141 | −267 dB | 5.2 / 22.6 / 32.6 | 46 ms | 0.5 MB |
| `flattop-fixed`, `flattop-long` | 21,022 / 21,024 / 21,030 / 21,032 | −267 dB | 7.5 / 160 / 441 | 743 ms | 8 MB |
| `gauss-late` | 21,790 / 21,793 / 21,801 / 21,806 | below −300 dB | 7.2 / 161 / 307 | 743 ms | 8 MB |
| `gauss-early` | 20,509 / 20,512 / 20,520 / 20,525 | below −300 dB | 7.7 / 164 / 309 | 743 ms | 8 MB |

Ripple from 20 Hz to 20 kHz is below 10⁻¹² dB for all. For scale: one step of 24 bits is −144 dB, and the data sheet of a [PCM1792A converter](../research/dsp/08-dac-architecture/chip-dac-signal-chains.md) states 127 dB of dynamic range, 132 in mono. "Below −300 dB" is where 64-bit arithmetic stops seeing; the
formula gives −327.

**With another rate.** The edges are shares of the source's Nyquist frequency: at 96 kHz `flattop-short` is 6 dB down at 45.8 kHz, far above the audible band, and the five edges lie between 44.6 and 47.4 kHz. `flattop-short` gets shorter with the source rate, `flattop-fixed`
with the output rate, the other three always last 1.49 s (44.1 kHz family) or 1.37 s (48 kHz family).

**`flattop-fixed` changes with the output rate.** At low rates it is long in time: 5.9 s of delay at 88.2 kHz and 11.9 s at 44.1 kHz (1:1). At DSD2048 it is the other way round, 5.8 ms, and its edge widens to 20.6 to 21.95 kHz: flat to 20 kHz
and closed 100 Hz before Nyquist.

### What they cost

One channel; share of one core, and what one channel holds and waits for. Channels are independent, so each can have its own core.

| Name | 176.4 kHz | 705.6 kHz | DSD256 | Memory at 705.6 kHz / DSD256 | To start | Music held back |
| --- | --- | --- | --- | --- | --- | --- |
| **`flattop-short`** | 0.1 % | 0.4 % | 1.6 % | 9 / 10 MB | 5 ms | 46 ms |
| `flattop-fixed` | 0.4 % | 1.1 % | 19 % | 29 / 139 MB | 40 to 120 ms | 3 s, 0.74 s, 46 ms at the three rates |
| `flattop-long`, `gauss-` | 0.2 % | 1.2 to 1.3 % | 2.6 to 2.9 % | 29 / 38 MB | 40 ms | 0.74 s |

All measured on one core of an i9-12900K that was busy with other work, best of several runs, with [our convolver](convolver.md); print them with `cargo run --release -p dsp-fir-tools --example options -- cost`. Memory is for one channel alone; the program prints the share of each of two channels, which is lower, because they share the tables. Not measured on a small ARM board or an old PC. "Music held back" is also the wait after pressing play or skipping.

Above 16 times the source rate all but `flattop-fixed` run in [two stages](edge-sinc.md#two-stages): the filter itself to 16x, then a short one. In one piece `flattop-long` needed 877 MB, 1.4 s to start and 32 % of a core for an output that differs by −243 dB.
`flattop-fixed` stays in one piece, because its length depends on the final rate.

**Headroom.** Loud, clipped music comes out 3.4 to 3.8 dB higher, as with every linear filter here; a jump overshoots by 13 to 14 %.

### Which conversions

Up by 2, 4, 8 and so on inside one family (44.1 or 48 kHz times a power of two), sources to 768 kHz, output to 98.304 MHz (DSD2048). Also 1:1, where `gauss-early` for example only removes what lies above 20.5 kHz. Not offered: down, and from
one family to the other.

### Ringing, and what "apodizing" does here

A recording made with a sharp filter carries that filter's ringing, a faint tone near 22 kHz around every click. A player filter that closes below that pitch removes it; this is called apodizing. But a sharp filter rings at its own edge. A click, recorded through
three made-up converters and then upsampled ([`listener.py`](../../host/engine/crates/dsp-long-sinc/design/listener.py)); milliseconds before the click during which ringing is above −100 dB of its peak:

| Recorded with | `flattop-short` | `flattop-long` | `gauss-late` | `gauss-early` | an ordinary half-band filter |
| --- | --- | --- | --- | --- | --- |
| a half-band filter, 20 to 24.1 kHz | 22.5 | 159 | 150 | 164 | 1.1 |
| a sharp filter, 21.5 to 22.05 kHz | 22.6 | 160 | 124 | 164 | 5.5 |
| a filter closed by 20.5 kHz | 2.1 | 2.1 | 2.1 | 2.1 | 2.1 |

So these filters **replace** a short ringing by a longer one of their own, as [Craven warned](../research/dsp/04-phase-time-domain-apodizing/apodizing.md) for any sharp filter at 44.1 kHz. In exchange the images are at −267 dB or less. On hearing the ringing: by
[the arithmetic of our survey](../research/dsp/05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md) even a full-scale click played at 110 dB SPL stays below the hearing thresholds measured above 20 kHz. That is an estimate from thresholds; the comparison by ear is open.

## How it works

Every tap is `edge · sinc(edge · t) · window(t)`, with t in source samples from the peak. The sinc is the ideal low-pass, endless in time; the window fades it out. The length sets how sharp the edge is, the window how deep the stopband is and how the ringing dies.

### The windows

65,536 source samples; one bin is 0.67 Hz ([`windows.py`](../../host/engine/crates/dsp-long-sinc/design/windows.py)):

| Window | −0.1 / −100 / −240 dB, bins from the −6 dB point | Highest lobe | Ringing above −100 / −140 / −180 dB, ms |
| --- | --- | --- | --- |
| **flat-top HFT248D** | 5.1 / 8.1 / 10.8 | −267 dB | 160 / 441 / 565 |
| **Gaussian, 8 sigma** | 5.8 / 10.9 / 18.0 | −327 dB | 163 / 308 / 412 |
| Gaussian, 7 sigma | 5.1 / 9.6 / 15.7 | −260 dB | 180 / 348 / 467 |
| Gaussian, 9 sigma | 6.6 / 12.3 / 20.2 | −353 dB | 149 / 277 / 368 |
| Kaiser, beta 33 | 4.1 / 7.3 / 10.2 | −304 dB | 208 / 405 / 527 |

- The **Gaussian** has the shortest ringing below −140 dB. It has to be cut off somewhere, and the cut leaves a residue. 8 sigma is the smallest whole number whose residue (−327 dB) drowns in the rounding of 64-bit taps.
- The **flat-top** was made for measuring spectra. As a filter window it crosses zero once, so its ringing falls early and returns as a second, quieter wave (about −115 dB, a quarter of a second from the peak). A Kaiser window is a little sharper
  but rings 30 % longer above −100 dB. The table has both, for a design of your own.

### The edges

At 44.1 kHz there are 2.05 kHz between 20 kHz, the top of hearing, and Nyquist. The −6 dB point goes 1/2 (flat-tops), 7/8 (`gauss-late`) or 1/4 (`gauss-early`) of the way. Other sources use the same share of their Nyquist frequency.

### The lengths

The lengths are those HQPlayer's manual states for its very long filters. It says "65536 × ratio"; published measurements show that this counts per 44.1 or 48 kHz sample, not per source sample: at 88.2 kHz the response is as long as at 44.1. Read literally the rule
misses 6 of 16 published times, by up to 551 ms; read this way, none.

### Details

- The peak is at tap N/2, a whole number of source samples, so the delay can be removed exactly by dropping samples.
- The flat-top's eleven cosines cancel to zero at the ends, which costs precision. Rewritten as a polynomial it is exactly zero there. The polynomial in cos² amplifies rounding 11 times near the centre and the one in sin² does near the ends, so each is used
  where it is good; with the change at 1/8 of the span the factor stays below 2.2 ([`constants.py`](../../host/engine/crates/dsp-long-sinc/design/constants.py)).
- Angles are reduced as whole numbers, and sine and exponential use only `+ − × ÷`. So the last of 134 million taps is as exact as the first and the table has the same bits on every machine. Largest error against 40-digit values: 2.2·10⁻¹⁶ of full scale.
- The taps sum to the ratio by themselves (to 10⁻¹⁸), so nothing is normalised.
- `plan()` gives any single tap on demand. `design()` returns all of them: 14 ms for 2²⁰ taps.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Windowed sinc | textbook: Oppenheim and Schafer, *Discrete-Time Signal Processing* |
| Flat-top window, 11 coefficients | Heinzel, Rüdiger, Schilling 2002, [equation (194)](https://holometer.fnal.gov/GH_FFT.pdf), checked digit by digit |
| Using it on a long sinc | new here: of the windows tried it is the one that reproduces the published ringing times of filters that do the same job (0 of 32 missed; its two neighbours in the paper and a Kaiser miss 12 to 16 of each 16): `windows.py`, part 2 |
| Gaussian window | textbook; that such a filter is of use: the word "Gaussian" in the [HQPlayer manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, p. 36 |
| 8 sigma | new here: the residue argument above; 7.9 and 8.1 sigma each miss 24 of 32 published times, 8 misses 2 by 0.15 ms at most |
| Edges 1/2, 7/8, 1/4 | new here: simple fractions, checked against the [Sautium atlas](https://sautium.net/hqplayer/atlas/) to 1 Hz at four source rates (`tests/figures.rs`) |
| 4096, 65,536, a million taps; ratios of 2ˣ | HQPlayer manual 6.3.0, section 4.6, p. 36; the count per base rate: Sautium atlas |
| Edge curve of a long windowed sinc | [our survey, the tail integral](../research/dsp/02-fir-design-long-filters/window-method.md#1-the-tail-integral-law) |
| Exact angles for long tables | [our survey, design numerics](../research/dsp/02-fir-design-long-filters/design-numerics.md) |
| Two polynomials for the window, peak at N/2, no normalising | new here: "Details" above |
| Taylor series, reduction of the exponential, Neumaier sum | textbook |
| How the figures are defined | [method page of the Sautium atlas](https://sautium.net/hqplayer/atlas/method/); its figures are used under CC BY 4.0 |

They do the same job as HQPlayer's publicly documented sinc-S, sinc-M, sinc-Mx, sinc-MG and sinc-MGa, in the order of the first table. How that program does it is not published; this is our own design, checked against public measurements of its output.

## Two versions, one table

There were two versions of these filters, with the same windows, widths, edges and lengths; the tables differ by at most 7·10⁻¹⁶ of the peak. One is here: the one with its own sine and exponential, which gives the same bits on every machine, any single tap on
demand, and 1:1. The [notes](long-sinc-notes.md) compare them.

## What is not known

- Only four rate pairs have published figures. Elsewhere we rely on the length rules above.
- Recordings of 32 bits end near −165 dB. That the lobes lie at −267 and −327 dB follows from the formulas; a measurement at a DAC is open.
- Listening comparisons: open; all five are there to try.
