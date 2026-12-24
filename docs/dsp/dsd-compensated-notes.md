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

The shipped loops then ran 2²⁷ bits of each signal (the strong pairs 2²⁸): no loss but the one in the table. [measured]

The `strong` loops were designed by their poles, not by `A_min`, for an input of exactly 0 dBFS. As `A_min` they are 1.94 (one path) and 2.2 (two). Run louder, the one-path loops held +0.8 dBFS through 2²⁴ bits of everything, and lost hold up to five times at +1.6. So their limit is +0.8.

A plain loop with a peak gain of 1.5, the textbook value, loses hold thousands of times at +1.6 dBFS in fifth order, and at 0 dBFS already in seventh [earlier].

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

The lines lie at the input times the DSD rate, as theory says. The heavy versions need less: four and eight paths with 0.05 show 1.9 to 3.1 dB.

## Search

- **Cost of a path.** Janssen adds up the squared filter output; we add up `(bit − push)²`. At equal loops ours is 2 to 3 dB quieter below 200 kHz and 3 to 7 noisier above 500 kHz [earlier]. A third form takes the filter output after the step, with a small centring term; at that strength ours is 3 to 4 dB quieter in the audio band [earlier]. So neither is included.
- **Selection.** For each path one bit is the better, one the worse. The survivors are found with two sorted lists and a row of minima. Each continuation's number is written into the lowest bits of its cost, so that sorting the costs sorts the continuations; that changes a cost by less than 2⁻⁴⁸ of itself. A cheaper selection in two groups of four saved 18 % and lost hold 1,344 times where the exact one did once [earlier]. Rejected.
- **Block of 1,024.** Paths that disagree with the settled bits are put out. At 256 that still happened to eight paths 106 to 131 times in 1,000 blocks, at 512 up to 0.2, at 1,024 never [earlier].
- **How far more paths help** at equal range, seventh order, DSD256, audio-band noise with the band held: about −128, −142, −155, −160 dB for 1, 2, 4, 8 [earlier].

## Attacks and overload

A burst that starts at its peak: the worst 10 µs after it is at most 1 dB above the steady level, for every version. At +2 dBFS the `roomy` ones stay at −88 dB and the others clip, with errors around −20 dB. Loops made to lose hold on purpose were normal again within 80 µs [earlier]. After 1 ms at twice full scale the error is normal at once [measured].

## Open questions

- What the published program compensates, and how. Two passes would explain its public signs (3 dB more noise, three times the load); that is a deduction, not knowledge.
- The author's "EC makes a bigger difference than DSD256 against DSD512" cannot be seen in noise figures. For the repeating error it is plausible: compensation lowers it by 14 dB and more.
- "All errors are way below −300 dB" cannot mean the total error: one-bit streams measure −135 to −250.
