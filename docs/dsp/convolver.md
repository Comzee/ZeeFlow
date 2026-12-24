# Choosing the lengths yourself: the adjustable convolver

`Status: built and measured by us` (digital measurements, on one x86-64 machine). Code: [`host/engine/crates/dsp-fast-fir`](../../host/engine/crates/dsp-fast-fir/src/lib.rs).

A filter is a list of numbers, the taps. Every output sample is a sum over all of them. With a million taps and 705,600 outputs a second no computer can do that directly. *Fast convolution* takes a detour through the Fourier transform and needs about two thousand times less work.

The engine has two parts for this. **For every day take [the resampling engine](resampling.md)** (`dsp-convolver`): it needs no choices and is always part of the chain. This one is for three wishes that it cannot fulfil:

- a **long filter that must answer at once**: a room correction for a live source, a film, a turntable;
- **extra precision** using double-double arithmetic;
- **setting the lengths by hand**: transform, block, overlap-add or -save, blocks per cycle, threads.

**None of these settings changes the sound.** Every plan gives the exact sum to about −313 dB of full scale (rms); the last step of a 32-bit file is at −187 dB. What changes is the wait, the load and the memory.

## The choices

| You want | Take | What it costs |
| --- | --- | --- |
| nothing special | [`dsp-convolver`](resampling.md) | |
| the lowest load for a wait you allow | `Settings { wait, .. }` (**recommended** here): measures the machine for a second, takes the cheapest plan | a second at start-up; another plan, and other last bits, on another day |
| the same bits every day | `plan: Some("save:16384:8192:1".parse()?)` | you choose |
| an answer after 0.4 to 23 ms with a long filter | `graded-save:16:8` to `graded-save:1024:8` | 2 to 5 times the load of the cheapest plan |
| exact sums | `exact: true` | 2 to 5 times the load, twice the memory |
| one channel too heavy for one core | `threads: 2` | a helper thread; 1.2 to 1.8 times faster at best, nothing at 1:1 |

The host runs the everyday engine; this one is there for a program of your own. Two settings have names: `short-wait` (256 source samples, 6 ms at 44.1 kHz) and `exact` (`dsp_fast_fir::options()`). `convolver(settings)` fits into the registry in place of `dsp_convolver::convolver`: same types, delay taken off, exact lengths.

**Against the everyday engine,** one channel on one thread, by one program (times real time from 44.1 kHz; a busy, shared i9-12900K, best of up to three runs):

| Filter | Wait up to | Everyday engine | This one, plan by measuring |
| --- | --- | --- | --- |
| a million taps, to 705.6 kHz | 6 ms | 3.7 | **35** |
| | 23 ms | 17 | **30** |
| | 186 ms | 63 | 62 |
| | seconds | 53 | **101** |
| a million taps at one rate | 6 ms | 2.0 | **104** |
| | seconds | 463 | 434 |
| 65,536 taps at one rate | 6 ms | 79 | **370** |
| 65,536 taps, to 705.6 kHz | 23 ms | 156 | 226 |
| 327,680 taps, 44.1 → 48 kHz | 186 ms | 178 | 134 |
| a million taps, 44.1 → 768 kHz | | 8.5 | 6 |
| a million taps, 705.6 → 44.1 kHz | seconds | **52** | 26 |
| 2048 taps, to 705.6 kHz | 23 ms | 310 | 399 |

So it wins where the wait is short or the filter long and the rate goes up. Down, and between the 44.1 and 48 kHz families, the everyday engine is as good or better.

## The trade

A million taps, 44.1 to 705.6 kHz, one channel, one thread (`cargo run --release --example trade 3 16 1 1048576 44100`; the fastest of several runs). "Wait" is the time to fill the first block; the filter's own delay (here 743 ms) comes on top, so for such a filter a short wait only makes sense in minimum phase.

| Plan | Wait | ns per output | Times real time | Filter / channel, MB | Error, dBFS rms |
| --- | --- | --- | --- | --- | --- |
| `save:256:128:1` | 2.9 ms | 529 | 3 | 17 / 1 | −313.0 |
| `save:1024:512:1` | 12 ms | 121 | 12 | 17 / 1 | −312.9 |
| `save:4096:2048:1` | 46 ms | 31 | 45 | 17 / 1 | −312.6 |
| `save:16384:8192:1` | 186 ms | 12 | 118 | 17 / 2 | −313.5 |
| `save:65536:32768:1` | 743 ms | 8.8 | 162 | 17 / 4 | −313.3 |
| `save:262144:196608:1` | 4.5 s | 6.7 | 211 | 36 / 14 | −313.2 |
| `add:65536:32768:1` | 743 ms | 10 | 139 | 17 / 13 | −313.3 |
| `save:1024:512:4` | 46 ms | 44 | 32 | 17 / 1 | −312.9 |
| `save:1024:512:16` | 186 ms | 31 | 45 | 17 / 2 | −312.9 |
| `graded-save:16:8` | 0.4 ms | 41 | 34 | 19 / 7 | −313.3 |
| `graded-save:256:8` | 5.8 ms | 34 | 42 | 21 / 11 | −313.5 |
| `graded-save:1024:8` | 23 ms | 27 | 52 | 19 / 5 | −313.4 |

In words:

- **Transform and block length.** Blocks of 0.2 to 4 seconds cost least. Longer ones gain little. Halving a short block doubles the load.
- **Graded blocks** break that rule: short blocks for the first taps only, longer ones for the later taps, which have time. Below 0.1 s they win, tenfold at 3 ms. The load is less even: with 6 ms blocks the busiest one takes 1.6 times the average, with 0.4 ms 5 times.
- **Blocks per cycle** reads the filter from memory once for several blocks. With many short partitions that saves up to three quarters of the time, with few long ones nothing, and it multiplies the wait. A graded plan does better.
- **Overlap-add or overlap-save** is the same sum in another order. Equal at one rate; going up, `add` is 10 to 40 % dearer, because it must add the overhang at the high rate.

The automatic choice tries 1, 2, 4, 8 and 16 blocks at a time with overlap-save. One can be useful with a short wait. For an exact count or overlap-add set the plan, for example `add:512:256:3` for a 512-point transform, a hop of 256 and three blocks at a time. A hop counts frames of the **reduced** ratio in the aligned interface. One such frame takes as many input samples as the denominator.

With `threads: 1` the engine makes no system calls while it runs. Each further thread is a helper of one channel. It looks for work for some tens of microseconds after a block and then sleeps until the next one, so a pause costs no processor time and each block costs one wake-up call per helper. Make the channels before playback and dispose of them off the audio thread.

## How it works

**The transform** is our own: no crate, every number type through one source. It treats K real samples as K/2 complex ones and evaluates them at points that have no special first or last bin, and it leaves the bins unsorted, since a convolver multiplies bin by bin and does not care which is where. From 2¹⁴ points on it is 1.1 to 1.6 times faster than the crate `realfft`, below about equal; its rounding error is 1.2 to 1.8 times smaller.

**Branches.** To go up 16 times, the usual way is one long transform at the high rate. Here the filter is taken apart into 16 filters at the low rate, with one short transform in and 16 short ones out. The products are the same in number; the short transforms stay in the cache, which makes them 1.2 to 1.6 times faster. For 160/147 there are 23,520 branches, each output needs 147 products, and this turns into the weak side.

**Exact sums.** In double-double a number is the unevaluated sum of two 64-bit ones, about 32 digits. All steps run in it, and the result is rounded once. Of all samples compared with sums made without any rounding, every one was equal to the last bit. This is a measurement. Finite precision can still miss a tie or a sum with extreme cancellation.

**Alignment.** The player interface reduces common factors after moving the centre onto the output grid. At the end it stops once the last required block has arrived. The raw `FastFir::converter` keeps the original factors and the complete response. See [dimensions and tails](convolver-notes.md#dimensions) for the limits.

**Bad input.** Not-a-number, infinity, anything above +385 dB and below −2408 dB counts as silence.

Derivations, tuning values and everything tried: [notes](convolver-notes.md).

## Where every idea comes from

| Idea | Source |
| --- | --- |
| The transform without a special bin ("right-angle convolution") | C. Percival, "Rapid multiplication modulo the sum and difference of highly composite numbers", *Math. Comp.* 72, 2003, section 3, after Crandall and Fagin 1994 |
| Going depth first; large tables from products of small ones | S. G. Johnson, M. Frigo, "Implementing FFTs in Practice", 2008, sections 3 and 6 |
| No recurrences for the roots | M. Frigo, S. G. Johnson, [FFT accuracy comments](http://www.fftw.org/accuracy/comments.html) |
| Partitions with a line of past spectra; the cost model | A. Torger, A. Farina, "Real-time partitioned convolution for Ambiophonics surround sound", 2001 |
| Blocks that grow, each with a block of time to compute | W. G. Gardner, "Efficient Convolution without Input-Output Delay", *JAES* 43(3), 1995, section 3.2 |
| Double-double arithmetic | M. Joldes, J.-M. Muller, V. Popescu, *ACM TOMS* 44(2), 2017, algorithms 1, 2, 5, 11, 15 |
| Putting a sum aside every 32 products | P. Blanchard, N. Higham, T. Mary, *SIAM J. Sci. Comput.* 42(3), 2020 |
| One signal to start the helpers, a counter to finish | E. Battenberg, R. Avizienis, DAFx-11, 2011, section 3.3 |
| Exact reference sums | U. Kulisch, V. Snyder, KIT preprint 10/01, 2010; own layout |
| Splitting by input and output phase | textbook (polyphase); one short transform per phase: new here |
| Order of the filter in memory, tuning values, what is measured for a choice, taps transformed in double-double | new here: [notes](convolver-notes.md) |
| Which settings to offer | HQPlayer Desktop [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, pp. 38 to 43: overlap-add and -save, blocks per cycle, partitioned and not |

**Patents.** We made no legal search. A US application, 2010/0293214, is described on a mailing list as covering equal partitions that keep past spectra; the paper by Torger and Farina, and one by B. D. Kulp from 1988, are earlier. Torger and Farina say that growing blocks were "patented by Lake Technology"; a patent from the early 1990s has run out, but we did not look up its number.

## What is not known

- Speed on ARM or AMD. Without AVX2 and FMA it gives the same bits, 2 to 10 times slower.
- No proven bound for the rounding error in double; measured only. Whoever needs proof takes double-double.
- More than two threads. Transforms above 2²⁴ points are accepted, but not yet tried.
- The measured choice can be off by a factor of 2 in its estimate, mostly for short blocks and on the way down.
