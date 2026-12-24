# Up to a DSD rate

`Status: built and measured by us` (digital measurements, behind stand-in filters and modulators). Code: [`host/engine/crates/dsp-dsd-rate`](../../host/engine/crates/dsp-dsd-rate/src/lib.rs), run by the [resampling engine](resampling.md).

A DSD modulator wants its music at 2.8 to 98 million samples per second. The filter you choose does the part that can matter to the ear: it brings the music from the file's rate to 705.6 or 768 kHz. This part does the rest, up to 128 times more samples, and should add nothing
of its own. It is always needed for DSD output, and never for PCM.

## The choices

| | `SpreadComb` (**recommended**) | `Polynomial` |
| --- | --- | --- |
| How a point is computed | from 7 to 15 neighbours, by a filter that is deep only where the images are | from 8 to 40 neighbours, by the polynomial through them |
| Images of the music, by design | 300 dB down or more | 310 dB down or more |
| Level over the music band | within 10⁻¹⁰ dB | within 10⁻¹⁴ dB |
| What the chosen filter left at 176 / 250 / 340 kHz | lowered by 0.3 / 3 / 14 dB | lowered by 0 / 0.3 / 5 dB |
| .. and the image of that, at 530 / 456 / 366 kHz | −82 / −47 / −19 dB | −68 / −31 / −8 dB |
| Peak of a clipped square wave behind it | 1.19 | 1.24 |
| Delay, sources up to 192 kHz | 10 to 25 µs | 10 to 31 µs |
| One core, 44.1 kHz → DSD256 / DSD2048 | 0.8 / 4.5 % | 0.7 / 4.3 % |
| One core, 192 kHz → DSD2048 | 6.4 % | 14 % |
| Tables | 0.3 to 79 KB | 0.5 to 211 KB |

For scale: the last step of 24 bits is at −144 dB, the images of both methods are at −300 dB, and the methods differ mainly above 100 kHz. Take `SpreadComb`: it costs half for hi-res sources, and it removes more of what a gentle filter of yours lets through above 100 kHz. Take `Polynomial` if you
want every 16th (32nd, …) sample to be exactly the one your filter computed, or the simplest thing that works.

**Cost** of the recommended method for a 44.1 kHz source, one channel on one thread (i9-12900K, shared; best of three passes; `cargo run --release --example routes` prints all 120 routes):

| Output | Steps: ratio × taps per output | ns per output | One core |
| --- | --- | --- | --- |
| DSD64, 2.8224 MHz | 4 × 7 | 3.5 | 1.0 % |
| DSD128 | 8 × 8 | 0.8 | 0.4 % |
| DSD256 | 16 × 9 | 0.7 | 0.8 % |
| DSD512 | 32 × 9 | 0.6 | 1.3 % |
| DSD1024 | 64 × 9 | 0.5 | 2.3 % |
| DSD2048, 90.3 MHz | 128 × 9 | 0.5 | 4.5 % |
| DSD64 of the 48 kHz family | 640/147 × 9 | 3.2 | 1.0 % |
| DSD256 of the 48 kHz family | 640/147 × 9, 4 × 6 | 3.1 | 3.9 % |
| DSD2048 of the 48 kHz family, 98.3 MHz | 640/147 × 9, 32 × 7 | 0.4 | 4.4 % |

A one-bit modulator of order 7 costs [about ten times as much](../research/dsp/10-numerics-realtime-implementation/modulator-computation.md), so this part never decides whether a machine is fast enough.

## Using it

The host runs `SpreadComb`. For a program of your own both have names, `spread-comb` and `polynomial`, and a text for the listener: `dsp_dsd_rate::options()`.

`dsp_dsd_rate::filter(design, method, options)` makes the whole way, chosen filter included, one part for the registry: `design` to 705.6 or 768 kHz, then these steps. The delay is taken off and the length exact. The design is only ever asked for a doubling of its own source rate, also for
output in the other family. To other rates than DSD it runs the design alone. `steps(…)` gives the filters for a chain of your own.

## How it works

### The idea

At 705.6 kHz the music fills 1/32 of the rate on either side of zero. Its images are 15 times narrower than the gaps between them. An ordinary low-pass filter is deep in the gaps too, where there is nothing. A **comb** (a row of running averages) is deep only at the multiples of 705.6 kHz. Its zeros all sit
in the middle of each image band; **spreading** them over the band gives 48 dB more for the same work. A comb also lowers the top of the music a little, 0.13 dB at 22 kHz; a short filter before the step puts that right.

### One step

| Images down, 44.1 kHz source to DSD2048 | One ordinary low-pass | Seven half-bands (folded) | Plain comb | Spread zeros |
| --- | --- | --- | --- | --- |
| 180 dB | 14 | 14 (7) | 7 | 7 |
| 240 dB | 18 | 20 (10) | 9 | 7 |
| 300 dB | 26 | 22 (11) | 11 | 9 |

Multiplications per output. Half-bands come near, but need seven passes over the data. Half the time at DSD2048 goes into writing the output, which one step does once.

### The rate in between

**705.6 / 768 kHz** for sources up to 192 kHz, four times the source above that. HQPlayer's manual gives "minimum 16x" of the *source*, so 192 kHz goes to 3.072 MHz first, which its author says makes the first stage four times heavier than for 48 kHz. Here it is not needed: from 768 kHz the images are just
as far down for 6 more taps in the cheap step, and your long filter runs at a quarter of the rate. `steps` accepts 16x too. Below 4x it stops working well: at 2x the comb would lower the edge of the music by 20 dB. If a chain must stop at 2x, as with a 352.8 kHz source at 705.6 kHz, treat the source as a 176.4 kHz one: images of everything up to 88 kHz are then below −300 dB, of 120 kHz −228 dB, of 176 kHz −151 dB (polynomial: −261 and −145), and the level at 176 kHz falls by 0.03 dB.

### The other family

44.1 to 48 is exactly 160/147. The first step goes to the *lowest* DSD rate of the other family (640/147 or 147/40), a second one doubles from there. Going straight to DSD2048 would need 20,480 sets of weights, over a megabyte, too much for the fast cache.

### How deep, how flat

Five taps would do for every modulator we tried (see below). We took 300 dB all the same: it is the figure HQPlayer's author named as his aim, it lies at the rounding noise of 64-bit numbers, so the question is closed, and it costs 1.7 % of a core at DSD2048. Flat within 10⁻¹⁰ dB costs one more tap at the low rate than his 5·10⁻⁹.

### The polynomial

The number of neighbours is the smallest multiple of 4 whose error is below 3.2·10⁻¹⁶ (−310 dB) for the source's band: 16 for a 44.1 or 48 kHz source, 24 for 96, 40 for 192. Error formula: [resampling notes](resampling-notes.md#the-bridges-error).

## What should happen to images?

A stand-in one-bit modulator, fed by steps of rising quality ([`images.rs`](../../host/engine/crates/dsp-dsd-rate/examples/images.rs), all rates in the [notes](dsd-oversampling-notes.md#what-a-modulator-does-with-images)):

1. **In the music band images do nothing,** not even those of the crudest method, samples held. The noise is the same within the scatter of single runs, no difference tones appear.
2. **The modulator does not remove them.** It passes the image on to the DAC at full level.
3. **They matter more the faster the DSD:** up to DSD512 the modulator's own noise around 705.6 kHz hides all but the crudest. At DSD2048 that region is empty, and an image must be 93 dB down to disappear.

So they are removed here, where it costs next to nothing. The DAC and the amplifier should not have to deal with them: what is not linear there can turn two tones above hearing into one within it.

The same holds for what your *own* filter leaves above 22 kHz. This part keeps it, up to about 100 kHz unchanged, because it cannot know whether you meant it.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Two stages, the first to at least 16x | HQPlayer Desktop [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6; 192 kHz to 3.072 MHz: its author, [Roon forum, 2025](https://community.roonlabs.com/t/261032/1115) |
| Stopping at 705.6/768 kHz for hi-res sources | new here: "The rate in between", [`order_and_band.py`](../../host/engine/crates/dsp-dsd-rate/design/order_and_band.py) |
| The comb of running sums | E. B. Hogenauer, "An Economical Class of Digital Filters for Decimation and Interpolation", IEEE Trans. ASSP-29(2), 1981 |
| A comb with its zeros moved apart | M. Laddomada, ["On the Polyphase Decomposition for Design of Generalized Comb Decimation Filters"](https://arxiv.org/abs/0707.2436), 2007, eqs. (2)–(5), there for the way down |
| Zeros at the Chebyshev points; the formula for the depth; taps in closed form | new here: [notes](dsd-oversampling-notes.md#where-the-zeros-go), checked by [`check_tables.py`](../../host/engine/crates/dsp-dsd-rate/design/check_tables.py) |
| Undoing the droop at the low rate | A. Franck, thesis, Ilmenau 2011/2012, section 5.5.1 (for B-splines) |
| How that filter is found | new here: [notes](dsd-oversampling-notes.md#making-it-flat) |
| 300 dB, 5·10⁻⁹ dB | HQPlayer's author, [Roon forum, 2021](https://community.roonlabs.com/t/170320/29), of his PCM filters |
| Polynomial through the neighbours | textbook: Lagrange interpolation; number of points: new here |
| The modulator study | new here; the loop: [our survey](../research/dsp/07-delta-sigma-dsd/theory-linear-model-and-sqnr.md) |

## Two versions, both kept

Measured by one program, the spread comb and the polynomial both reach what they promise.

- **Run by the shared engine.** We first wrote separate loops for each. The shared engine gives the same output. From 8x up it is 1.3 to 4 times faster than the loops made for the comb and 2 to 8 times faster than those for the polynomial; at 4x (DSD64) it is 1.6 times slower than the comb's, where a whole channel costs 1 % of a core. With it comes exact alignment.
- **No split for the polynomial.** With slower loops it paid to go to 8x and then on with 8 taps. In one step the shared engine is faster.
- **16x of the source as the rate in between,** never above the output rate, needs no code: `steps` takes it. It is the dearer choice for hi-res sources, 192 kHz via 3.072 MHz.
- **Hi-res input at 768 kHz is too much for 16 points:** 192 kHz content would come out only 148 dB clean. That is why the number of points now follows the source.

## What is not known

- Behaviour with the real modulators of this project, and measurements at a DAC's output. The noise figures come from single runs of 1 to 5 million samples and compare steps, not modulators.
- How large an image a given DAC or amplifier takes in its stride. We found no published figure.
- Listening comparisons: open; both methods are there to try.
- Speed on ARM.
