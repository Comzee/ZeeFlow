# DSD modulators with compensation

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-dsd-compensated`](../../host/engine/crates/dsp-dsd-compensated/src/lib.rs). Studies and dead ends: [dsd-compensated-notes.md](dsd-compensated-notes.md).

A DSD stream knows two values, +1 and −1, millions of times a second. The program that turns music into it, the **modulator**, is wrong by almost full scale on every single bit. It remembers each error and lets the next bits pay for it, so that the error ends up far above hearing. What stays in the audio band is of two kinds:

- **noise**, random, the only thing a measurement in silence shows;
- **distortion**, the same every time the same music plays. An ordinary modulator has it because a two-valued decision treats loud and soft differently.

The modulators here measure that difference once, when a track starts, and add the opposite. The repeating error falls by 7 to 40 dB, at no cost in noise or time. Most of that is a level error of the tone itself, at most one part in a hundred thousand; overtones and mixing products fall by up to 20 dB. The heavier ones also try several bit streams side by side and keep the best.

**When you want it.** Your DAC takes DSD and the host has the time to compute it. For PCM at a high rate see [dither](dither.md); it needs a small part of the computing.

## The choices

**Start: `seven-pair`**, −130 dB in the audio band at DSD64, −162 at DSD256, peaks to +1.6 dBFS, 26 % of a core for stereo at DSD256. With one path and 8 % of a core, [`seven-follow`](dsd-follow.md) has −141 and −160 dB with a full-level tone and peaks to +3 dBFS, and 1 dB less ultrasound at DSD64. Then:

| Your case | Take | Because |
| --- | --- | --- |
| DSD64, or DSD128 | **`seven-quad`**, `five-quad` | 14 and 8 dB less audio-band noise than the pairs of their order at DSD64 |
| DSD64, and a limiter or quiet masters | `seven-calm`, `five-hush` | −147 and −125 dB, within 2 dB of the octets for half the computing; peaks only to +0.8 dBFS |
| noise that stays the same whatever plays | `seven-even`, `five-even`; from DSD256 up their `-deep` versions | within 1.5 dB from silence to full level, no idle tones, and at DSD256 the least noise around 100 kHz (`seven-even`, −156 dB per Hz) |
| hi-res music at DSD256 and up | `five-flat` | the noise stays below −167 dB per Hz from 20 Hz to 80 kHz at DSD256, twice as far at DSD512 |
| DSD64 into a DAC or amplifier with little filtering | `five-octet` | 5 dB less from 40 to 100 kHz than `seven-quad` |
| DSD256 and up | `seven-pair`, `seven-single` | −160 dB and lower in the audio band, 30 dB under the noise of the lowest-noise DACs, at the least computing |
| loud masters without a limiter | [`seven-follow`](dsd-follow.md), or `seven-roomy`, `five-roomy` | peaks to +2.9 dBFS pass unclipped; the `roomy` ones keep the same noise at every level, for four times the computing |
| little computing, DSD64 or DSD128 | `seven-strong`, `five-strong` | 7 to 20 dB less audio noise than the plain single path for the same time; headroom only +0.8 dB |
| least noise in the audio band, DSD256 and up | the `-deep` ones | −157 to −219 dB at DSD256, for up to 38 dB more noise at 50 kHz |

**Fifth or seventh order?** Seventh is quieter to 20 kHz. Fifth has 3 to 5 dB less noise from 40 to 100 kHz at DSD64, up to 8 dB at 200 kHz at DSD256, and forgets an error sooner. So up to DSD128 a DAC with a steep filter suits seventh, one with a simple filter fifth.

### Side by side

dB against a sine of 0 dBFS. "Audio" is everything wrong between 20 Hz and 20 kHz while music plays at full level; "ultrasound" the noise from 40 to 100 kHz by the rule of the SACD format, which allows −20. "Core" is one core of an i9-12900K for **stereo**. For comparison: the lowest-noise DACs reach about −130.

| Name | Paths | Loudest peak | Audio, DSD64 | DSD128 | DSD256 | Ultrasound, DSD64 | DSD128 | DSD256 | Core, DSD64 | DSD256 | DSD512 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `five-single` | 1 | +1.6 dB | −109 | −132 | −136 | −26 | −45 | −71 | 2 % | 9 % | 19 % |
| `five-strong` | 1 | +0.8 | −116 | −149 | −156 | −26 | −47 | −75 | 2 % | 9 % | 19 % |
| `five-pair` | 2 | +1.6 | −116 | −136 | −138 | −29 | −50 | −77 | 6 % | 23 % | 46 % |
| `five-strong-pair` | 2 | 0 | −122 | −155 | −162 | −28 | −51 | −80 | 6 % | 24 % | 48 % |
| `five-roomy` | 4 | +2.9 | −114 | −137 | −140 | −26 | −46 | −73 | 9 % | 37 % | 75 % |
| `five-quad` | 4 | +1.6 | −124 | −152 | −156 | −30 | −53 | −82 | 9 % | 37 % | 75 % |
| `five-octet` | 8 | +1.6 | −127 | −136 | −139 | −31 | −56 | −85 | 21 % | 84 % | 169 % |
| `seven-single` | 1 | +1.6 | −122 | −157 | −160 | −23 | −39 | −66 | 3 % | 11 % | 22 % |
| `seven-strong` | 1 | +0.8 | −133 | −177 | −177 | −22 | −39 | −68 | 3 % | 11 % | 21 % |
| **`seven-pair`** | 2 | +1.6 | −130 | −159 | −162 | −25 | −44 | −72 | 7 % | 26 % | 52 % |
| `seven-strong-pair` | 2 | 0 | −142 | −186 | −187 | −22 | −44 | −73 | 6 % | 26 % | 52 % |
| `seven-roomy` | 4 | +2.9 | −129 | −160 | −163 | −22 | −39 | −66 | 10 % | 41 % | 81 % |
| `seven-quad` | 4 | +1.6 | −144 | −165 | −168 | −25 | −47 | −76 | 10 % | 42 % | 83 % |
| `seven-octet` | 8 | +1.6 | −148 | −159 | −160 | −26 | −50 | −79 | 22 % | 90 % | 180 % |
| `five-even` | 4 | +1.6 | −108 | −119 | −135 | −29 | −47 | −72 | 9 % | 37 % | 75 % |
| `five-calm` | 4 | +0.8 | −123 | −129 | −152 | −32 | −54 | −82 | 9 % | 37 % | 75 % |
| `five-hush` | 4 | +0.8 | −125 | −132 | −155 | −32 | −54 | −82 | 9 % | 37 % | 75 % |
| `five-flat` | 4 | +0.8 | −125 | −132 | −135 | −32 | −54 | −83 | 9 % | 37 % | 75 % |
| `seven-even` | 4 | +1.6 | −139 | −149 | −156 | −24 | −39 | −67 | 10 % | 42 % | 83 % |
| `seven-calm` | 4 | +0.8 | −147 | −156 | −163 | −26 | −44 | −74 | 10 % | 42 % | 83 % |

`-deep`, from DSD256 up, all but the quads, `calm`, `hush` and `flat`: the audio figure falls to between −157 and −219 at DSD256 (−173 to −263 at DSD512), and the noise at 50 kHz rises by up to 38 dB. Little else changes. All rates and more columns: `cargo run --release -p dsp-dsd-compensated --example table -- noise 256`.

**How to read it.**

- **Against the DAC's own noise.** At about −130 dB it covers the differences between figures below −140. At DSD256 what reaches the analogue side is mostly the noise **above** 100 kHz, and there all modulators of one order are within a few dB: 1 bit has a fixed amount of noise, and it must go somewhere.
- **The rate and the modulator.** From DSD64 to DSD128 the ultrasound falls by 15 to 25 dB, from one path to eight by 2 to 11.
- **More paths buy strength.** A loop that shapes harder is quieter and falls over sooner. The search keeps it standing, which is why the heavier ones are quieter at the same headroom. The `strong` ones buy the same thing with headroom instead of computing.
- **Headroom is for peaks between samples.** Oversampled music can pass 0 dBFS even when no sample of the file does. What is above the limit is clipped and counted. Lower the volume by 3 dB, or use the [limiter](level.md).
- **DSD512 and up:** two paths need half a core for stereo. In one core per channel eight paths just run in real time at DSD512 (86 to 99 % of the core), two and four up to DSD1024, one up to DSD2048. At DSD2048 the four-path options need 1.5 to 1.8 cores per channel, the one-path options 0.4 to 0.5.

### Delay, memory, other machines

One path has no delay, the others 2,048 bits: 0.7 ms at DSD64, 0.2 ms at DSD256. The host must feed that much silence after the music to get its end. 9 kB per channel, 30 to 50 ms and 2 MB at the start of a stream, nothing allocated while it runs. A channel cannot be split over cores; each channel can have its own.
The times need AVX2 (Intel since 2013, AMD since 2015). Without it, on ARM too, plain code gives the same bits, half as fast for two and four paths and a quarter for eight. ARM is not measured.

## How it works

### The loop

    push = music + what the filter makes of all earlier errors + compensation(music) + a little noise
    bit  = +1 if push is positive, else -1
    error for the filter = music - bit

The filter is one integrator and two or three resonators in a chain. Where they resonate, the error is pushed down without limit; those are the notches, spread over the band to be kept clean, or, in `even`, `calm`, `hush` and `flat`, placed where a published curve has them. The music itself passes with a gain of exactly 1.

### The compensation

Let `u` be the music, `y` the bit, `w` the filter's output, `d` the dither, `NTF` the noise shape. From the loop's equations

    y - u = NTF * (y - u - w)

Average over the dither while `u` changes slowly. The loop holds the average of `y` at `u`, so the average of the bracket is `-W(u)`, with `W(u)` the average push the filter must hold to get `u` out of a two-valued decision. `W` is a bent curve, so the output contains `-NTF * W(u)`: a distorted copy of the music. Add `c(u) = W(u)` in front of the decision,
and the filter's average falls to zero, and with it the repeating error: a tiny change of level and the distortion. The noise does not change, because `c` depends on the music alone.

`W` is measured by running the loop once on three tones and fitting `u, u³, u⁵, u⁷` to the filter's output. At DSD128, 6 kHz at 0 dBFS, the repeating error with the tone itself / without it, which is the distortion proper:

| | without | with compensation |
| --- | --- | --- |
| `five-single` | −119 / −146 | −154 / −154 |
| `five-strong` | −135 / −170 | −164 / −164 |
| `seven-single` | −141 / below −184 | −180 / below −184 |
| `seven-strong` | −165 / −187 | both below −204 |

So most of the change is level. The distortion proper is low to begin with, and falls by 0 to 17 dB here; in `five-strong` at 6 kHz it is 6 dB higher. The curve costs 0.1 ns a bit, and it gives a loop more room at high levels.

### The search

With `M` paths, every path tries both bits, and the `M` cheapest of the `2M` live on. The cost is the sum of `(bit − push)²`, all that the filter will have to shape. Bits are settled 1,024 at a time, one block late, from the path that is cheapest then.

### Safety

Input beyond the limit is clipped; NaN counts as silence. If the loop loses hold all the same (the filter's output passes 3, or 6 in `even`, `calm`, `hush` and `flat`, which come back by themselves from more), it starts afresh and is normal again within 0.1 ms, a small click. Both are counted. Run at the loudest allowed level with a steady level, two sines, a square wave and random jumps, 134 million bits each, no modulator lost hold, except `seven-strong-pair`: once in 1.3 billion bits, on the square wave. How much room each has above its limit: [notes](dsd-compensated-notes.md#placed-shapes).
That is a test, not a proof.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Feedback of the error; notches at Legendre roots; the chain of resonators | R. Schreier, documentation of the [Delta-Sigma Toolbox](https://www.mathworks.com/matlabcentral/fileexchange/19-delta-sigma-toolbox); [our survey](../research/dsp/07-delta-sigma-dsd/structures-and-ntf-design.md). The solution for the weights: new here, in [`design.rs`](../../host/engine/crates/dsp-dsd-compensated/src/design.rs) |
| The decision's average curve is bent | S. Lipshitz, J. Vanderkooy, "Towards a better understanding of 1-bit sigma-delta modulators, part 2", AES preprint 5477, 2001, section 6 |
| Cancelling it with a fitted curve in front of the decision | new here: derivation above, [`fit.rs`](../../host/engine/crates/dsp-dsd-compensated/src/fit.rs), test `compensation_removes_the_repeatable_error` |
| Strength: the least noise gain at which the loop is stable (`A_min`) | L. Risbo, [PhD thesis](https://orbit.dtu.dk/files/5274022/Binder1.pdf), DTU 1994, section 6; that it predicts the stable range across order, band and pole shape: new here |
| Following several bit streams, dropping the worst | E. Janssen, [PhD thesis](https://doi.org/10.6100/IR691188), TU Eindhoven 2010, chapter 9; before that H. Kato, AES preprint 5615, 2002 |
| Cost `(bit − push)²`; sorting by costs that carry their own number | new here: [notes](dsd-compensated-notes.md) |
| Poles drawn towards the real axis | new here: notes |
| Strengths, bands, ranges, dither | new here: `cargo run --release -p dsp-dsd-compensated --example choose` repeats the experiments; notes |
| Restart at 3.0 | [our survey](../research/dsp/07-delta-sigma-dsd/one-bit-stability-and-nonidealities.md), section 4 |
| Of eight paths, two that reach the same filter state count as one, the dearer is put out | the aim: Harpe, Reefman, Janssen, "Efficient trellis-type sigma delta modulator", AES 114, 2003, preprint 5845; by the state: new here, [notes](dsd-compensated-notes.md#search) |
| Restart at 6.0 for the loops with strong dither | new here: [notes](dsd-compensated-notes.md#restart-limit) |
| Zeros and poles of `even`, `calm`, `hush`, `flat` | fitted here ([notes](dsd-compensated-notes.md#placed-shapes)) to idle spectra of the [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/), v1, 2026-11-19, CC BY 4.0 |
| Trading bandwidth for a lower floor at high rates (`-deep`) | Jussi Laako, [2025-07-20](https://community.roonlabs.com/t/292696/10) |
| Random numbers | SplitMix64: Steele, Lea, Flood, OOPSLA 2014 |
| Published figures in the tests | [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/), v1, 2026-11-19, CC BY 4.0 |

**Patents.** Choosing bits by looking ahead has been patented several times: US 6,373,416 (McGrath, 1999), US 7,148,830 and US 7,187,312 (Melanson, 2005), US 7,330,142 (Janssen and Reefman, 2004), US 7,868,801; dither against idle tones by US 5,144,308 (Norsworthy). We have read some of them in part; this is not legal advice. If you sell something, look first. One path uses none of this.

## The same job elsewhere

HQPlayer's publicly documented one-bit modulators with "extended compensation", and its first DSD5, have a counterpart here. What "extended compensation" means there is not published; the compensation above is our reading of the words. The noise curves are published as [measurements](../research/hqplayer-public/hqplayer-measurements.md), and the options in this table were made after them.

| There | Here | Silence, 20 Hz to 20 kHz, there / here at DSD128 | DSD256 | DSD512 | DSD512 × 48 kHz |
| --- | --- | --- | --- | --- | --- |
| ASDM5EC-ul, -light, -fast, -super | `five-even` | −118.9 / −119.0 | −135.2 / −135.1 | −139.4 / −139.1 | −140.2 / −140.0 |
| the same, 512+fs | `five-even-deep` | | −157.5 / −157.4 | −173.3 / −173.3 | −175.7 / −175.6 |
| ASDM7EC-ul, -light, -fast, -super | `seven-even` | −149.2 / −149.4 | −156.0 / −155.4 | −161.1 / −160.6 | −162.0 / −161.5 |
| the same, 512+fs | `seven-even-deep` | | −191.1 / −190.6 | −222.7 / −222.4 | −226.7 / −226.3 |
| DSD5EC, ASDM5EC, ASDM5ECv2, ASDM5ECv3 | `five-calm` | −130.1 / −130.3 | −153.9 / −154.0 | −157.2 / −157.6 | −155.9 / −158.5 |
| ASDM7EC, ASDM7ECv2, ASDM7ECv3 | `seven-calm` | −157.1 / −156.9 | −163.7 / −163.6 | −169.0 / −169.2 | −169.9 / −170.1 |
| DSD5 | `five-hush` | −133.4 / −133.2 | −156.9 / −156.9 | −159.8 / −160.3 | −160.5 / −161.1 |
| DSD5v2 | `five-flat` | −126.1 / −133.2 | −136.6 / −137.0 | −144.3 / −144.5 | −145.3 / −145.6 |

Under a tone of −1 dBFS ours lie between 1 dB above and 3 dB below the published noise (further below where that is the floor of the measurement), and in silence at 100, 200 and 500 kHz within 3 dB of it; the test `noise_follows_the_published_curves` holds them to that. The one exception is DSD5v2 at DSD128, which the test leaves out: in silence its published noise is 4 dB higher than under a tone and up to 8 dB higher than here, from the audio band to 200 kHz. Under tones it is that of DSD5, and `five-flat` has the same shape as `five-hush` there. The difference tones of DSD5 (−153 dB at DSD128, 19 + 20 kHz at full level) are not copied: `five-hush` has all of them at −177 or lower.
The four versions -ul, -light, -fast and -super of a group measure the same within 0.1 dB and differ in computing, so one option stands for all four. At DSD64 and above DSD512 nothing is published.

The older options lead elsewhere. With one or two paths they cost a quarter to two thirds as much, `seven-quad` and the octets have 2 to 13 dB less noise from 40 to 100 kHz at DSD128 and DSD256, and the `-deep` and `strong` ones less in the audio band.

## Three sets

The catalogue has three sets of settings, from three aims. They run in the same loop, with the same compensation.

| | The plain ones: `single` to `octet` | The `strong` ones | `even`, `calm`, `hush`, `flat` |
| --- | --- | --- | --- |
| Aim | headroom: hold +1.6 dBFS with any signal, `roomy` +2.9 | least audio-band noise that holds 0 dBFS | the published noise curves |
| Paths | 1, 2, 4, 8 | 1, 2 | 4 |
| Seventh order, DSD64: audio / ultrasound | one path −122 / −23 dB, two −130 / −25 | one path −133 / −22, two −142 / −22 | `even` −139 / −24, `calm` −147 / −26 |
| Loudest peak | +1.6 dBFS | one path +0.8, two 0 | `even` +1.6, the others +0.8 |
| Notches from DSD256 up | together | the last ones moved out, to 47 kHz at DSD256 | the last one out to 63 to 95 kHz at DSD256, `-deep` 24 to 41 |
| Time, seventh order | 4.9 ns, 11.6 with two paths | 4.7, 11.5 | 18.4 |

Also tried for the strong ones: a loop with a compensation of two terms, fitted once and written down. It took 7.3 and 14.3 ns and measured within 1 dB of the loop here in every column with one path, so it is not included. Also tried: the strong single path without a taper in the dither, with a linear and with a cubic curve, undamped. All lay within 2 dB of the damped one, so only that is included.

A limit under +1.6 dBFS once made the fit run on clipped tones, which spoiled the loop; now the fit stays inside the limit.

## Open

- Measurements behind a real DAC. Chips that turn DSD into something else first will show less of the differences.
- Listening comparisons: open.
- One path keeps faint tones at some steady inputs in silence, 3 to 7 dB above the noise next to them (−130 dBFS or lower at DSD64). More dither removes them for 1.5 dB of noise. At DSD256 `roomy` has them at 7 to 8 dB and the octets at 3.5 to 5, near −160 dBFS.
- The compensation is derived for music that is slow compared with the loop. Above 20 kHz we measured no effect.
- DSD1024 and DSD2048: no published figures to compare with. `even`, `calm`, `hush` and `flat` ran there without a loss, with tones, square waves, jumps and clipped music. ARM: not run.
- Why the published DSD5v2 is noisier in silence than under a faint tone at DSD128.
