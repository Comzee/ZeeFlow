# Running a filter: the resampling engine

`Status: built and measured by us` (digital measurements, on one x86-64 machine). Code: [`host/engine/crates/dsp-convolver`](../../host/engine/crates/dsp-convolver/src/lib.rs).

A filter design is a list of numbers, the taps. This part applies such a list to music and changes the sample rate on the way: CD's 44.1 kHz to 705.6 kHz, 44.1 to 48 kHz, 192 to 44.1 kHz, or to the rate of a DSD modulator. Any list from 1 tap to
16 million, any ratio of whole numbers.

**It has no sound of its own.** The result equals the plain sum of products to 285 dB below the peak or better; a 32-bit file ends at 192 dB. What you choose here is the computing: how many stages, how long a block. If in doubt choose nothing: the
engine picks the fastest way by itself.

## The choices

| Choice | Setting | What you gain | What you pay |
| --- | --- | --- | --- |
| one stage | `Stages::One` (what `resamplers` does) | exactly the filter you chose, at every rate it offers | slow towards DSD rates and across the families |
| **two stages** | `TWO_STAGE`, `TWO_STAGE_FOR_DSD` | 6 to 50 times faster towards DSD256 | a difference of at most −225 dB from one stage, for any signal |
| **bridged** | `BRIDGED` | the filter need only offer doublings, and still goes from 44.1 to 48, 192 or 768 kHz; at 768 kHz it is also the fastest | up to half the speed of two stages at DSD rates; at most −277 dB from one stage |
| short blocks | `max_block` | the sound comes sooner: 93, 23 or 6 ms instead of 0.2 s and more | see "Short blocks" |

**Recommended:** one stage up to 705.6/768 kHz inside a family; `BRIDGED` from one family to the other; `TWO_STAGE_FOR_DSD` for DSD, or the stages of [the DSD part](dsd-oversampling.md) after 16x.

Times real time, one channel on one thread (a busy, shared i9-12900K; best of many rounds; `cargo run --release --example jobs`). Stereo needs twice the work. 100x means 1 % of a core per channel.

| Filter length, periods of the source | Conversion | One stage | Two stages | Bridged |
| --- | --- | --- | --- | --- |
| 128 | 44.1 → 48 kHz | 1826 | | 675 |
| 128 | 44.1 → 705.6 kHz | 571 | 343 | 344 |
| 128 | 44.1 → 768 kHz | 66 | 132 | **277** |
| 128 | 44.1 kHz → DSD256 | 16 | **92** | 43 |
| 128 | 44.1 kHz → DSD256 of the 48 kHz family | 1 | **51** | 18 |
| 128 | 44.1 kHz → DSD1024 | 2 | 26 | 18 |
| 1024 | 44.1 → 768 kHz | 9 | 17 | **218** |
| 65,536 (a million taps) | 44.1 → 705.6 kHz | 64 | 105 | 106 |
| 65,536 | 44.1 kHz → DSD256 | 2 | 40 | 36 |
| 256 | DSD64 → 44.1 kHz | 85 | 331 | |

**Memory** with one channel: 0.5 MB for 2048 taps at 16x, 9 MB for 65,536, 29 MB for a million (51 MB while it is being made). Channels share the tables. **Start-up:** below 0.1 s for a million taps, 2.5 s for one stage of 16.8 million.

### Short blocks

Above about 64 taps per output the engine works in blocks, by transform. A million taps to 705.6 kHz:

| `max_block`, source samples | Wait | Times real time |
| --- | --- | --- |
| none (it takes 10,240) | 232 ms | 64 |
| 4096 | 93 ms | 47 |
| 1024 | 23 ms | 11 |
| 256 | 6 ms | 2.5 |

This wait comes on top of the filter's own delay, which for that filter is 743 ms, so a short block only makes sense with a short or minimum-phase filter. Files play just as well with long blocks. If a long filter must answer in milliseconds, take [the adjustable convolver](convolver.md): the same million taps at 6 ms run at 35 times real time there.

## How it works

### Direct running

Between each two source samples the filter has one set of weights per output, a *phase*. Each output is one short sum: the last few source samples times the weights of its phase. Three things make that fast:

- The phases lie in memory in the order in which outputs use them. At 160/147 they jump about by number; read this way they run straight through.
- When the rate rises by a whole number, 8 or 16 neighbouring outputs share the same source samples and are computed side by side (*tiles*): 0.5 ns per output instead of 3 for 16 taps.
- The loops are written once over a vector of four numbers, for any processor and for AVX2 with FMA.

### By transform

A long filter is faster as a multiplication of spectra (overlap-save, cut into equal parts when the block is shorter than the filter). Putting L − 1 zeros between the samples only *repeats* their spectrum, so the forward transform can stay at the source rate. The same holds on the
way down: keeping every M-th sample *folds* the product M times. With blocks of F inputs and G = F·L/M outputs, F a multiple of M:

    Y[g] = sum over j = 0..M-1 of H[g + jG] · X[(g + jG) mod F]

So any L/M needs one transform at the input rate and one at the output rate, and none at the common rate, which at 44.1 → 768 kHz would be 113 MHz. The filter's spectrum is stored in the order this sum reads it, in pieces of 4 KB that fit the first-level cache.

**The choice between the two** is an estimate, not a stopwatch: ten constants fitted to 256 timings ([`cost_model.py`](../../host/engine/crates/dsp-convolver/design/cost_model.py)). It costs 0.8 % against always knowing the best, 13 % at worst. A stopwatch at start would fit every machine,
but the same track could then give different last bits on different days. Methods within 10 % count as equal, and the shortest block wins. A block holds at most 65,536 source samples, or a quarter of the filter if that is more; the filter's table at most 32 MB, or four times its taps.

### Exact time

Positions are whole numbers, so nothing drifts: after an hour of 44.1 → 48 kHz the tone is still in phase and the count exact. The filter's delay is taken off, so output m belongs to source time m·M/L, and n samples give exactly ⌈n·L/M⌉. The delay is seldom a whole number of outputs (at
160/147 it can end on any of 147 fractions); fewer than M zeros in front of the taps move it onto one. `Timing::Whole` keeps delay and tail, for measuring.

**Gapless:** tracks of one rate are fed one after the other without `flush`; the result is bit for bit that of one long track.

### The light second filter

After an 8x first stage the music fills at most 1/16 of the new rate. Any point between such dense samples follows from its neighbours. There are two filters for that; "error" bounds ripple and images together:

| | Light (`TWO_STAGE`) | Bridge (`BRIDGED`) |
| --- | --- | --- |
| Taps per output | 16 | 28 |
| Ratios | 2, 4 … 256 | any |
| Error up to the source's Nyquist (1/16 of the middle rate) | −231 dB | −301 dB |
| Error up to the source's *rate* (1/8) | −231 dB | −249 dB |
| Method | a perfect delay at 8 frequencies, spread so that the error between them is even | the polynomial through 28 points |

**Why up to 1/8:** a gentle first filter lets images through above the source's Nyquist frequency. They are treated as carefully as the music.

**How far two stages can be from one,** for *any* input within full scale: both are linear, so the difference is a filter too, and no signal can get more out of it than the largest column sum of its taps. [`certificate.py`](../../host/engine/crates/dsp-convolver/design/certificate.py) computes
that from the taps the program uses, behind a first filter with a −279 dB stopband: −225 dB for the light one, −277 to −280 dB for the bridge (−250 dB at 768 kHz, where the test filter's own sines are the limit).

**The condition:** two stages are only as equal as the first filter is good. What it leaks above 1/8 of the middle rate folds back: with a −117 dB filter the two forms differ by −145 dB. And both forms must sample one and the same curve; a design that changes its shape with the output rate differs by that change.

### The bridge

It asks the filter for 8x and computes the output instants from there, whatever they are: 352.8 → 768 kHz is 320/147, 352.8 → 48 kHz is 20/147. It does not filter. Going to 48 kHz it relies on the chosen filter having removed everything above 24 kHz; a gentle filter that still lets 26 kHz through would
put it at 22 kHz, as it would in one stage. Upwards only: for the way down the chosen filter must cut at the *new* limit.

### Going down

The stopband has to begin at the new Nyquist frequency. A design asked for (96,000, 44,100) can see to that. For a design that only offers the way up, `route::reversed` turns it round: the taps from 44.1 to 96 kHz cut at 22.05 kHz, which is what the way back needs.

### Garbage in

NaN, infinity, anything above +240 dBFS and anything below −2000 dBFS becomes silence at the entrance. Otherwise one NaN would silence a whole block, and denormal numbers would slow the processor down. Overshoots pass untouched: this part never clips.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| One set of weights per output phase | textbook: Crochiere and Rabiner, *Multirate Digital Signal Processing*, 1983; [our survey](../research/dsp/03-multirate-structures-and-src-code/multirate-theory.md) |
| Phases in order of use, tiles, sizes of buffers | new here: "Direct running", `examples/bench.rs` |
| Overlap-save, equal parts, a delay line of spectra | textbook fast convolution |
| Repeating the spectrum instead of transforming zeros | R. Sykes, libsoxr, as described in [our survey](../research/dsp/03-multirate-structures-and-src-code/fast-convolution-and-staging.md); the idea only, no code |
| Folding for any L/M | new here: the sum above follows from the definition of the transform |
| The estimate and its constants, limits, 10 % rule | new here: `design/cost_model.py` |
| Real transforms | the crates [realfft](https://crates.io/crates/realfft) (MIT) and [rustfft](https://crates.io/crates/rustfft) (MIT or Apache-2.0) |
| First stage at least 8x; one stage below 16x | HQPlayer's author, [Roon forum, 2018](https://community.roonlabs.com/t/14963/35), and the [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, p. 37, on "-2s" |
| At least 16x before DSD | the same manual, section 4.6 |
| The light filter: exact at Chebyshev points | new here: [`light_filter_study.py`](../../host/engine/crates/dsp-convolver/design/light_filter_study.py); that Chebyshev points spread an error evenly is textbook |
| The bridge: polynomial through equidistant points, binomial weights | textbook (barycentric Lagrange interpolation); 28 points: new here, from the error formula in the [notes](resampling-notes.md#the-bridges-error) |
| The bound for any signal | textbook in kind (the largest column sum); worked out here for two stages |
| Zeros in front to align the delay | new here: "Exact time" |
| Reversing a filter for the way down | textbook (transposition) |

## Two versions, and why this one

We made two versions with the same skeleton: dot products for short filters, spectra with repeating and folding for long ones, a cost estimate between them. Same input, same taps, per output sample, measured by one program:

| Taps, ratio | Version A | Version B |
| --- | --- | --- |
| 2048, 16/1 | 6.9 ns | 18 ns |
| a million, 16/1 | 23 to 44 ns | 43 to 59 ns |
| a million, 1/1 | 55 ns | 528 ns |
| a million, 160/147 | 218 ns | 754 ns |
| a million, 1/16 | 0.6 µs | 6.9 µs |
| a million, 2560/147 | 147 ns | 127 ns |
| Worst error, all cases | −292 dB | −291 dB |
| Tables shared by channels | yes | no |
| Delay taken off | yes, for every ratio | reported, may be a fraction |

The engine is version A: the sound is the same, and with an equal limit on the block it takes the same time and memory where B is at its best. B's bridge, its way of going between the families and its bound went in, because A had nothing like them. What else B taught us is in the [notes](resampling-notes.md).

Mended here: `flush` could stop the program for a filter with fewer taps than the ratio when delay and tail were kept. Added: filters at one rate as a `Process`.

## What is not known

- Speed on ARM, or on an x86 processor without AVX2. The loops for those are tested for correctness only.
- The bits are the same on every run, but not on every computer: the transform library and the vector type follow the processor. The differences lie below −290 dB.
- Transforms work in bursts: a million taps do 0.2 s of music at once. The host's buffer hides that.
- Tracks of different rates are joined at the next output sample; the ringing of one does not run into the other.
