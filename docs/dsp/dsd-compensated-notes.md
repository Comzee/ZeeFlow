# DSD modulators with compensation: notes

What we tried, measured and rejected, and where each constant of [`dsp-dsd-compensated`](../../host/engine/crates/dsp-dsd-compensated/src/lib.rs) comes from. The page to start with is [dsd-compensated.md](dsd-compensated.md).

Marks: **[measured]** measured on the code as it is; `cargo run --release -p dsp-dsd-compensated --example choose` and `cargo run --release -p dsp-dsd-compensated --example table` repeat it, run in `host/engine`. **[earlier]** measured during development, not repeated on the final code.

"Strength" is Risbo's `A_min`. "Paths" is the width of the search. dB is against a sine of 0 dBFS, density in dB per Hz.

## Ways to lower distortion that were tried

| Way | Source | Result |
| --- | --- | --- |
| More dither | Lipshitz and Vanderkooy, [AES 5395](https://sjeng.org/ftp/SACD.pdf), 2001 | needed against idle tones, does not remove distortion: a one-bit decision has no room for enough of it. Rectangular, two-valued and differenced dither gave −120.2 to −120.4 dB of total residue where compensation gave −132 [earlier] |
| Two passes: find the error with a first modulator, subtract it, modulate again | Reefman and Janssen, AES preprint 5616, 2002 | works, but costs 3 dB of noise and twice the time [earlier] |
| Search over several bit streams | Kato 2002, Janssen 2010 | works, mostly by allowing a stronger loop; used |
| Looking two steps ahead without a search | worked out here | 3 dB at best; left out [earlier] |
| A fitted curve in front of the decision | worked out here | 0.1 ns a bit; used |
| The same with terms in the music's slope | worked out here | nothing gained [earlier] |

Read about and not tried: trellis with convergence tests, stack search, bit flipping, noise shapers that change with the signal, back-stepping (Risbo).

## Compensation

The fit runs on three tones that reach 0.6 (or the range, if that is lower) together, 262,144 bits. Eight times as long, or a second fit on what is left, changed nothing [earlier]. [measured], DSD128, 0 dBFS, all of the audio-band error and the part that repeats in 16 runs with other dither:

| | 1 kHz | 19+20 kHz | music |
| --- | --- | --- | --- |
| `seven-single`, off | −150 / −151 | −146 / −146 | −157 / −174 |
| `seven-single`, on | −157 / −186 | −157 / −180 | −157 / below −187 |
| `five-strong`, off | −144 / −146 | −135 / −135 | −149 / −171 |
| `five-strong`, on | −149 / below −178 | −149 / −172 | −149 / −169 |

**What the repeating part consists of** [measured]. Leave out 100 Hz around the tones and most of it is gone: it is the level of the tone, wrong by a few millionths. What remains is distortion proper, 8 runs, 0 dBFS, off / on:

| | DSD64, 1 kHz | 6 kHz | DSD256, 1 kHz | 6 kHz |
| --- | --- | --- | --- | --- |
| `five-single` | −128 / −128 | −128 / below −136 | −158 / below −162 | −146 / −159 |
| `five-strong` | −134 / −142 | −138 / below −142 | −169 / −180 | −165 / below −182 |
| `seven-single` | −141 / −144 | −140 / below −149 | −178 / below −187 | −184 / −183 |
| `seven-strong` | −148 / −153 | −146 / −157 | −196 / below −203 | −181 / below −203 |

So with steady tones the repeating error is the larger part of an ordinary loop's error, and with our music signal it is not. With a drum recording the gain was in between [earlier]: total error 0.7 to 1.6 dB lower, the repeating part 7 dB lower. With eight paths the repeating error is hardly measurable even without compensation; it stays on because it is free.

**The copy of the filter must round like the filter** [measured]. The fit reads the filter's output from a copy that is fed with the finished bits. Nothing corrects that copy: a difference in the last digit stays and is summed again by every integrator. With one zero at 0 Hz that is harmless. With five (`seven-even-deep`) it grows with the fourth power of time:
after 262,144 bits a copy that added in another order read 44,534 where the loop held 2.5, the curve was useless, and the loop lost hold 260,000 times in 2²² bits. In the loop's own order the copy stays at 2.4 to 2.5, and nothing is lost.

Another way to the same curve: fit `e ≈ αx + βx³` to the error of the loop and move the decision by the opposite. That is its first two terms, with the same result.

## Stability

The usual yardstick, the highest gain of the noise shape, fails here: the safe value moves with order, band and pole shape. `A_min`, the least noise gain over all gains of the decision at which the linear loop is stable, predicts the stable range within about 0.03 [earlier]. The design routine is given `A_min` and finds the corner of the poles that yields it, by bisection.
A gain counts as stable when the mean log magnitude of the closed loop's denominator is zero (Jensen's formula). The minimum lies between 0.67 and 0.87 for every loop in the catalogue; ten times finer steps change it by 0.0003 [earlier].

How often loops lost hold in 2²⁴ bits each of a steady level, 997 Hz, 20 kHz, a 1 kHz square and random jumps, at the loudest allowed level [measured]:

| Loop | Strength: result | Shipped |
| --- | --- | --- |
| `seven-single`, +1.6 dBFS | 1.7, 1.8, 1.9: none; 2.0: 78, 10, 0, 120, 56; 2.1: does not work | 1.80 |
| `seven-quad`, +1.6 | 2.1, 2.15, 2.2: none; 2.3: 5, 0, 0, 1, 1 | 2.15 |
| `seven-octet`, +1.6 | 2.3, 2.4, 2.5: none. In a longer study 2.4 failed twice in 2 × 10⁸ bits | 2.30 |
| `five-roomy`, +2.9 | 1.8, 1.9, 2.0: none | 1.80 |
| `seven-strong`, +0.8 | 1.9, 1.94: none; 2.0: 0, 0, 0, 1, 2 | 1.94 |
| `five-strong`, +0.8 | 1.9, 1.94, 2.0: none | 1.94 |
| `seven-strong-pair`, +0.8 | 2.1: none (1 on the square in 2²⁷); 2.15: 0, 0, 0, 5, 0; 2.2: 7, 0, 0, 3, 8 | not at this level |
| `seven-strong-pair`, 0 dBFS | 2.2: 1 on the square in 2²⁸ | 2.20 |

The shipped loops then ran 2²⁷ bits of each signal (the strong pairs 2²⁸): no loss but the one in the table. How much room is left shows 0.4 dB above the limit, in 2²⁶ bits of each at DSD256: 20 of the 26 lose nothing there; `seven-roomy`, `seven-roomy-deep` and the four seventh-order `strong` ones 6 to 30 times in 10⁹ bits. Exactly at the limit these six lost nothing in 2²⁸ to 2²⁹ bits of each signal, except `seven-strong-pair`, twice, on the square wave. [measured]

The `strong` loops were designed by their poles, not by `A_min`, for an input of exactly 0 dBFS. As `A_min` they are 1.94 (one path) and 2.2 (two). Run louder, the one-path loops held +0.8 dBFS through 2²⁴ bits of everything, and lost hold up to five times at +1.6. So their limit is +0.8.

A plain loop with a peak gain of 1.5, the textbook value, loses hold thousands of times at +1.6 dBFS in fifth order, and at 0 dBFS already in seventh [earlier].

## Restart limit

The filter's output is looked at once per byte; beyond a limit the loop starts afresh. Too low a limit throws healthy loops away, too high a one lets a lost loop drift. Restarts and the largest mean error over 512 bits, DSD256, 2²² bits of a steady level and of a square wave, each louder than the loop is meant for [measured]:

| Loop, level | Limit 3 | 4 | 6 | 10 | 30 |
| --- | --- | --- | --- | --- | --- |
| `five-even`, +2.9 dBFS: steady | 10 / 0.005 | 0 / 0.007 | 0 / 0.007 | 0 / 0.007 | 0 / 0.007 |
| the same, square | 13 / 0.006 | 1 / 0.006 | 0 / 0.006 | 0 / 0.006 | 0 / 0.006 |
| `seven-even`, +2.9: steady | 74 / 0.009 | 13 / 0.009 | 6 / 0.011 | 9 / 0.015 | 8 / 0.044 |
| `seven-calm`, +1.6: steady | 3 / 0.006 | 1 / 0.006 | 0 / 0.006 | 0 / 0.006 | 0 / 0.006 |
| `seven-single`, +2.9: steady | 331 / 0.020 | 321 / 0.028 | 332 / 0.052 | 334 / 0.048 | 360 / 0.071 |
| `seven-quad`, +2.9: steady | 691 / 0.020 | 670 / 0.024 | 629 / 0.032 | 704 / 0.052 | 712 / 0.075 |
| `seven-strong-pair`, +0.8: steady | 4 / 0.013 | 5 / 0.019 | 3 / 0.023 | 5 / 0.023 | 2 / 0.019 |

The designed loops, with little dither, fall over once they have passed 3, whatever the limit, and only the error grows with it: 3 stays. The placed ones, with two to ten times the dither, pass 3 in good health and come back: they get 6.

## Placed shapes

`even`, `calm`, `hush` and `flat` take their zeros and poles from a table, not from the design routine. The table is fitted to published idle spectra of modulators with the same job.

**The curves.** The [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/) (v1, CC BY 4.0) gives medians per 1/24 octave from 10 Hz to half the rate, at DSD128, 256 and 512, and at 512 times 48 kHz. Two things in them made the work possible. Their total power is that of a one-bit error, so the scale is known. And with the frequency divided by the rate, the curves
of a modulator at all its rates are one curve, within 0.1 dB; the older generation has other zeros at DSD128. So one set of zeros and poles, as shares of the rate, stands for all rates.

**The fit.** A noise shape of order 5 or 7 has as many zeros on the unit circle, one of them or more at 0 Hz, and as many poles. Free: zeros, poles and level. Least squares in dB over all points, deviations above 8 dB held down, points at the floor of that measurement left out, many starts from the dips that can be seen. What came out [measured]:

| Table | Published for | Deviation, rms | `A_min` |
| --- | --- | --- | --- |
| `EVEN_5` | ASDM5EC-ul, -light, -fast, -super | 0.55 dB | 1.99 |
| `EVEN_5_DEEP` | the same, 512+fs | 0.40 | 1.93 |
| `EVEN_7` | ASDM7EC-ul, -light, -fast, -super | 0.65 | 2.12 |
| `EVEN_7_DEEP` | the same, 512+fs | 1 | 2.09 |
| `CALM_5`, `CALM_5_LOW` (DSD128) | DSD5EC, ASDM5EC, v2, v3 | 0.40, 0.53 | 2.64, 2.61 |
| `CALM_7`, `CALM_7_LOW` (DSD128) | ASDM7EC, v2, v3 | 0.59, 0.69 | 2.50, 2.48 |
| `HUSH_5` | DSD5 | 0.61 | 2.86, reduced to 2.67 |
| `FLAT_5` | DSD5v2, and DSD5 at DSD128 | 0.54 | 3.03, reduced to 2.68 |

As fitted, the last two lost hold once in 8 × 10⁷ bits at 0 dBFS. They were moved to the nearest shape with a smaller `A_min`: 0.2 dB more noise up to 1.2 % of the rate, 0.8 more from there to 5 %, 0.5 less up to 20 %. The finished loops are as close to the published curves as before, 1.8 and 1.7 dB rms. A first, smaller step, to 2.76 and 2.78, was not enough: see "Limit" below.

**Paths.** With two paths all but `EVEN_7` lost hold at 0 dBFS, `CALM_7` for good; with four they hold. One path with the zeros of `HUSH_5` and an `A_min` it can hold, 1.8 to 2.05, is 4 to 13 dB noisier.

**Dither.** The noise of the published newer generation is the same in silence and at full level, within 1 dB. In our loop with 0.05 of dither it is 6 to 8 dB lower in silence and rises with the music. From about 0.5 on, curve and evenness are those published; 0.7 is too much for one path, 1.0 for all. The older generation rises by 3 to 5 dB with the music; with 0.25 to 0.3 of dither ours rises by 2 to 4 up to 0 dBFS.

**Limit.** None of the eight loses hold in 2²⁷ bits each of a steady level, 997 Hz, 20 kHz, a square wave and jumps at its limit, at DSD64 (not the `-deep` ones), 128, 256 and 1024, nor in 2²⁹ at DSD256. That alone says little: the first version of `five-hush`, with an `A_min` of 2.76, passed all this at DSD64 to DSD256 and then lost hold twice at DSD1024. So the losses were also counted above the limit, where they are frequent. Per 10⁹ bits, from 0.8 to 3.4 × 10⁸ bits each, DSD256 [measured]:

| Option | Dither in silence, at the limit | Limit | +0.8 dBFS | +1.2 | +1.6 | +2.3 | +2.9 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `five-even`, `five-even-deep` | 0.60, 0.45 | +1.6 dBFS | | | 0 | 0 | 0 |
| `seven-even` | 0.50, 0.35 | +1.6 | | | 0 | 0 | 900 |
| `seven-even-deep` | 0.50, 0.35 | +1.6 | | | 0 | 6 | 4,000 |
| `five-calm` | 0.30, 0.20 | +0.8 | 0 | 3 | 3 | 500 | |
| `seven-calm` | 0.30, 0.20 | +0.8 | 0 | 0 | 4 | 3,000 | |
| `five-hush` | 0.25, 0.15 | +0.8 | 0 in 8 × 10⁹ | 3 | 20 | 700 | |
| `five-flat` | 0.25, 0.15 | +0.8 | 0 in 8 × 10⁹ | 0 | 6 | 400 | |
| `five-hush` with `A_min` 2.76 | 0.25, 0.15 | | 1 | 10 | 40 | 1,800 | |

A loss is a real one: with a restart limit of 30 instead of 6 there are as many. The cause is the width of the search. With eight paths the last row has none up to +2.3 dBFS, for twice the computing. Less dither does not help (0, 0.05 or 0.10 at the limit: 30 to 50 losses at +1.2), more hurts (0.25: 90). A smaller `A_min` does, and costs nothing in closeness.

**DSD64.** Nothing is published there. As shares of the rate the zeros of `EVEN_7` would lie at 6, 12 and 24 kHz, those of `EVEN_5` at 5 and 17, of the others at 7 to 19. Moved to the Legendre places for 20 kHz, with the poles of DSD128, the audio-band noise falls by 20 dB for `seven-even`, 4 for `five-even`, 1.5 to 2.5 for the others, and the noise above 40 kHz stays the same.

## Pole damping

Poles at Butterworth angles ring: a seventh-order loop remembers an error for 25 to 32 bits. Drawing the angles towards the real axis shortens that. At equal stable range, DSD256 [earlier]:

| Damping | One path: audio, 200 kHz, memory in bits | Four paths |
| --- | --- | --- |
| 1.00 (Butterworth) | −166, −83, 32 | −168, −97, 25 |
| 0.80 | −165, −88, 15 | **−171, −103, 11** |
| 0.65 | −164, −91, 11 | −169, −102, 8 |
| 0.50 | **−162, −91, 9** | −168, −103, 7 |

At equal strength instead [measured], `seven-quad` at DSD128: 1.0, 0.8, 0.65, 0.5 give −169, −165, −162, −160 dB in the audio band, but the noise at 200 kHz falls from −66 to −71, −73, −75. For the `strong` loops 0.8 was chosen by the shorter response to attacks (56 bits instead of 72 for 60 dB in fifth order, 96 instead of 134 in seventh).

## Bands

The notches sit at the roots of the Legendre polynomial, which gives the least noise up to the band's edge. The edge is a share of the DSD rate, never under 20 kHz.

- **The plain ones:** as wide as they can be with 0.5 to 6 dB less audio-band noise than the published figures of the modulators they are compared with: 0.40 to 0.65 % of the rate. This is why the plain options do not get much quieter in the audio band from DSD128 up: they widen instead, to 45 to 73 kHz at DSD256.
- **`-deep`:** 28 kHz at any rate.
- **The `strong` ones:** 1/384 of the rate (29 kHz at DSD256, 59 at DSD512), `-deep` 1/896. From DSD256 up the last notch goes to 1/240 (47 and 94 kHz), the middle one of the seventh order to 1/352, `-deep` 1/448. In a trial at DSD512 this raised the audio noise by 16 dB (−200 to −183) and took 18 dB off the band from 40 to 100 kHz [earlier]. At DSD128 it would cost 11 dB, so it is not used there.

## Dither

At silence a weak loop repeats itself and sings; strong dither at all levels costs range and noise. So the dither is strong in silence and falls with the square of the music to 0.05 at the loudest level. Highest line above the noise beside it, worst of eight steady inputs, 43 Hz bins, 64 averages; pure noise gives up to 1.9 [measured]:

| Dither in silence | `seven-single`: line, audio noise | `seven-strong` |
| --- | --- | --- |
| 0.05 | 24.4 dB, −158.6 dB | 18.9, −178.9 |
| 0.10 | 19.2, −157.9 | |
| 0.16 | | 3.4, −177.1 (shipped) |
| 0.20 | 3.9, −156.9 (shipped) | |
| 0.22 | | 1.9, −176.2 |
| 0.30 | 1.8, −155.7 | 1.9, −175.2 |

The lines lie at the input times the DSD rate, as theory says. The heavy versions need less: four and eight paths with 0.05 show 1.9 to 3.1 dB up to DSD128, the octets 3.5 to 5 at DSD256.

## Search

- **Cost of a path.** Janssen adds up the squared filter output; we add up `(bit − push)²`. At equal loops ours is 2 to 3 dB quieter below 200 kHz and 3 to 7 noisier above 500 kHz [earlier]. A third form takes the filter output after the step, with a small centring term; at that strength ours is 3 to 4 dB quieter in the audio band [earlier]. So neither is included.
- **Selection.** For each path one bit is the better, one the worse. The survivors are found with two sorted lists and a row of minima. Each continuation's number is written into the lowest bits of its cost, so that sorting the costs sorts the continuations; that changes a cost by less than 2⁻⁴⁸ of itself. A cheaper selection in two groups of four saved 18 % and lost hold 1,344 times where the exact one did once [earlier]. Rejected.
- **Block of 1,024.** Paths that disagree with the settled bits are put out. At 256 that still happened to eight paths 106 to 131 times in 1,000 blocks, at 512 up to 0.2, at 1,024 never [earlier].
- **Twins** (eight paths). Two paths can reach practically the same filter state by different bits. From there on they only repeat each other, and a search of eight has seven left, or fewer. The closer the zeros lie to 0 Hz, the less the filter can tell such paths apart. Counting states as one that differ by less than 0.01 in the filter output, `five-octet-deep` was down to two paths for 0.08 % of the time at DSD1024, 0.2 % at DSD2048, sometimes to one; `five-octet` never to fewer than five. A loop this strong does not hold on two paths: at its limit it lost hold 3 times in 10⁹ bits from DSD1024 up, whatever the restart limit, and at every level from +1.6 to +2.3 dBFS alike. So every 64 bits the dearer of two twins is put out. Since then no loss in 1.1 × 10¹⁰ bits at DSD1024 and 2048 [measured]. The bound for a twin is 0.003 in every state: at 0.01 the noise of the same loop on random jumps rose from −274 to −265 dB at DSD2048, at 0.003 it stays. It costs 2 % of the time in fifth order, 5 in seventh. With four paths or two nothing is done: twins are rare there (at most 0.1 % of the time down to two paths, in `five-roomy-deep`), and those loops hold on the paths that are left.
- **How far more paths help** at equal range, seventh order, DSD256, audio-band noise with the band held: about −128, −142, −155, −160 dB for 1, 2, 4, 8 [earlier].

## Attacks and overload

A burst that starts at its peak: the worst 10 µs after it is at most 1 dB above the steady level, for every version. At +2 dBFS the `roomy` ones stay at −88 dB and the others clip, with errors around −20 dB. Loops made to lose hold on purpose were normal again within 80 µs [earlier]. After 1 ms at twice full scale the error is normal at once [measured].

## Open questions

- One published figure is not explained: at DSD128 the idle noise of DSD5v2 is 4 dB higher than its noise under a faint tone, which is that of DSD5. We follow the figures under tones.
- What the published program compensates, and how. Two passes would explain its public signs (3 dB more noise, three times the load); that is a deduction, not knowledge.
- The author's "EC makes a bigger difference than DSD256 against DSD512" cannot be seen in noise figures. For the repeating error it is plausible: compensation lowers it by 14 dB and more.
- "All errors are way below −300 dB" cannot mean the total error: one-bit streams measure −135 to −250.
