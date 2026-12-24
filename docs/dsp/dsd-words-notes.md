# DSD modulators that write words: notes

The mathematics of [`dsp-dsd-words`](../../host/engine/crates/dsp-dsd-words/src/lib.rs), where its constants come from, and what was tried and left out. The page to start with is [dsd-words.md](dsd-words.md).

Marks: **[measured]** measured on the code as it is; `cargo run --release -p dsp-dsd-words --example words_table` and `cargo run --release -p dsp-dsd-words --example words_choose` repeat it, run in `host/engine`. **[earlier]** measured during development, not repeated on the final code.

Notation: `x*` is the conjugate, `Re` the real part. A bit is +1 or −1. Bit rate `f_b`, word length `N` bits, word rate `f_w = f_b / N`. dB is against a sine of 0 dBFS, density in dB per Hz.

## Running Fourier sums

The loop keeps, for each frequency `f_i` that is to be silent, the running sum of input `u` less output `b`

    x_i[n] = λ_i · x_i[n−1] + (u[n] − b[n]) / N ,   λ_i = exp(j·2π·f_i / f_b).

`|x_i|` is the size of the error's Fourier sum at `f_i` so far. If it stays bounded for ever, the mean error at `f_i` is zero: the noise transfer function has a zero there. One sum sits at 0 Hz, the others stand for the pairs ±f_i.

Over one word the recursion can be done in one step. With `turn_i = λ_i^N`,

    x_i[after] = turn_i · x_i[before] + Σ_n (u_n − b_n) · e_{i,n} ,   e_{i,n} = λ_i^(N−1−n) / N ,   n = 0 … N−1.

This is exact. Each bit enters with the turn that belongs to its own time. A multi-bit loop followed by a table of patterns has only the height of a pulse, not its place. What that costs, 5 kHz at −6 dBFS, 20 Hz to 20 kHz [earlier]:

| | heights only | every bit at its own time |
| --- | --- | --- |
| `seven-double`, `seven-steady` | −74, −77 | −173, −170 |
| `five-swing`, `seven-swing` | −87, −86 | −149, −150 |
| `five-pulse`, `seven-pulse` | −88, −87 | −145, −151 |

The same test on a loop of shifted integrators (below, "What was left out"): 66 to 109 dB worse without the timing [earlier].

## From sums to a level

Before the word is chosen, let `w_i = turn_i · x_i + Σ_n u_n e_{i,n}`. The wanted level is

    want = Σ_i Re(K_i · w_i) + d · ū ,   ū = mean of the word's input,

and a word of mean level `y = want + q` is written, `q` being the error of the decision. For the design, take the word as flat; it then enters sum `i` with `Γ_i = Σ_n e_{i,n}`. The difference between the true pattern and the flat one enters like a further small error, which the loop shapes, since the sums hold it exactly.

With no input and `z` counting words, `x_i = −Γ_i y / (z − turn_i)`, thus

    want = − y · Σ_i K_i Γ_i turn_i / (z − turn_i)        (the sum runs over both members of each pair)

    NTF(z) = 1 / (1 + Σ r_i/(z − turn_i)) = Π(z − turn_i) / Π(z − p_j) ,   r_i = K_i Γ_i turn_i.

The poles `p_j` can be chosen freely. The middle expression is a partial-fraction expansion, so

    r_i = Π_j (turn_i − p_j) / Π_{j≠i} (turn_i − turn_j) ,   K_i = r_i / (turn_i · Γ_i).

A conjugate pair gives twice the real part of one member, which is why the code doubles `K_i` for `f_i > 0`.

## The direct share

With input, flat over the word, `L = Σ r_i/(z − turn_i)` and `c = Σ_i Re(K_i Γ_i)`:

    y = q·NTF + ū·(1 − NTF) + (c + d)·ū·NTF.

The signal passes unchanged if `d = 1 − c`. Then `want = y − q` holds `ū` plus shaped error only, with no peaking.

## Rounding

`K_i` reaches 10⁷ for seven zeros close to each other, and the terms of `want` nearly cancel. An error in `want` is only an error of the decision's input, near 10⁻⁹ of full scale, and is shaped like the noise. An error in `x_i` itself, about 10⁻¹⁶ per word, is not shaped and adds noise around −300 dB. `design/reference.py` computes the loop in 40-digit arithmetic, written apart from the Rust code; all twelve give the same 12,000 bits.

## The writers

- **Which end.** `double` starts `01` or `10` with the last bit, which makes one edge instead of two. `steady` counts edges and takes the other one while it owes any. One edge per word is the only count that both silence and full level can keep; about 0.9 was tried first and cannot be held [earlier].
- **How much may be owed.** We tried 8 and 32. With 8 the count fell to 0.498 per bit at 0 dBFS [earlier]; with 32 it is 0.500 [measured]. 32 owed edges are paid back within 32 words of silence, 3 µs at DSD512.
- **`pulse`.** Seven ones start at the first bit of the word, so that they never touch the next pulse. Odd widths cannot sit in the middle; half a bit early and half a bit late take turns.
- **`swing`** may use all five levels, but not two empty or two full words in a row, which would lose a pulse. Moving the decision by ±0.18 in turn also keeps a loop standing that falls over without it [earlier]. Here the ladder below does that job.
- **`edge`** allows one to seven ones. Two edges are always at least two bits apart. That is why it has the least error behind slow output stages: the voltage has settled by the time of the next edge. `pulse` can write a single 1, `swing` a single 0 or 1.

Also tried: `edge` with the shapes of `pulse`. 4 to 6 dB more error with late edges, 0.5 to 1 dB less headroom [earlier], so not included.

## Edges and spectrum

Let `ρ` be the number of edges per bit. `(b[n] − b[n−1])²` is 4 at an edge and 0 elsewhere, and in the frequency domain the difference has the power response `4·sin²(ω/2)`. Hence

    (1/2π) ∫ S(ω) · sin²(ω/2) dω = ρ ,     while     (1/2π) ∫ S(ω) dω = 1.

`ρ` is the mean of `sin²(ω/2)` over the spectrum. **Fewer edges mean that the noise lies lower in frequency**; there is no way round it. The strongest line: `steady` +4.8 dB at 1/4 of the bit rate, `swing` and `pulse` +7.5 dB at 1/8, `edge` +8 dB at 1/16 [earlier]. All of the stream together has +9 dB.

## Unequal edges

A stage whose rising edges come `τ` late loses the area `2τ` at each of them. Rising and falling edges alternate, so the slow part of that error is `−τ·f_b·ρ(t)`, with `ρ(t)` the running density of edges. If the number of edges per word is constant, this is a constant, and a constant is no sound. What remains comes from *where* in the word the rising edge lies; moving an impulse by a few bits changes the signal by a difference, which is small at low frequencies.
`pulse` keeps its pulses centred and has the smallest remainder; in `swing` and `edge` every rising edge moves with the level.

**The simulated DAC** ([`Fault`](../../host/engine/crates/dsp-dsd-meter/src/lib.rs)) works out the mean voltage over each bit. A late edge costs its share of the step; jitter moves each edge at random and alone; slow edges settle exponentially, with one time constant up and another down, and an unfinished edge is carried into the next bit. Slow edges that are alike do nothing but filter; only the difference does harm.
The steady offset is taken out before the audio band is summed. Without that, all modulators with few edges seem to stop at −75 dB. A second simulated DAC, a different program, gives the same figures within 1 dB for the six modulators and the two pairs of time constants we compared.

## The wide shapes

A program places zeros and poles freely so that the noise power gain is least under a mask of noise levels ([`fit_shape.py`](../../host/engine/crates/dsp-dsd-words/design/fit_shape.py), which holds the masks). Against textbook shapes tuned by hand, at a slightly lower gain, it took 5 dB off the audio noise of `five-swing`, 1 dB off `seven-swing`, 9 dB off `five-pulse` and 17 dB off `seven-pulse`; part of the last was bought with a band of 70 instead of 80 kHz [earlier].

- `seven-double`, `seven-steady`: two published curves, lowered by 1.5 dB, with an extra demand in the audio band.
- The others: a flat floor to 50 kHz (order 5) or 70 to 80 kHz (order 7), at most −75 dB per Hz at 500 kHz. The floor was lowered until the noise began to depend on the level. For `seven-pulse`, a floor 13 dB lower gives −165 dB in silence, but −150 dB at 0 dBFS with 6 % of the words on a calmer loop [earlier].

## The deep shapes

Butterworth poles; their corner follows from the highest gain of the shape ([`deep_shapes.py`](../../host/engine/crates/dsp-dsd-words/design/deep_shapes.py)): 1.48 for two bits, 1.44 and 1.38 for four, 1.8 and 1.65 for eight. The gain was raised in steps of 0.05, and kept 0.1 or more under the first one that failed in two million decisions. Zeros at 9, 18 and 140 kHz (two bits), 15 and 55 kHz (fifth order), 15, 37 and 58 kHz (seventh).
Ones around 15 kHz make the noise under 20 kHz least; the others hold down the worst peak up to 60 kHz; the one at 140 kHz holds the curve down for longer above 100 kHz.

At DSD256 the two-bit deep shapes shrink with the rate and their quiet band ends inside the audio band: −135 dB against −167 for the wide ones [earlier]. They are offered from 20.48 MHz.

## Overload

The poles appear in `K_i` and `d` only. The sums are the error so far, whatever loop is in charge. So the loop can change its poles between two words and nothing jumps. It steps down a ladder of 14 loops, each with its poles 10 % lower, whenever `want` passes the outermost level by half a step and a margin; it stays about one period of the lowest pole frequency on a rung, and climbs back.

A tone of +3 dBFS in `seven-pulse` [earlier]: without a ladder 15,642 restarts and −19 dB of error; with one calmer loop −37 dB; with the ladder none and −117 dB. The values lie in the flat part of each column of that study. Two depend on the words:

- *Margin*: 0.2; the two-bit ones do better with 0.8, because their steps are larger. For the long words 0.5 and 0.8 gave the same or more noise [earlier].
- *Free*, the rung from which a word may drop its edges to reach full level: 5.

**The ceiling.** At first +3.5 dBFS was let through. `seven-double-deep` loses hold there on a sudden steady level. +3.1 dBFS is the limit the SACD format sets for peaks, and all twelve hold it, for 0.5 million bits of steady level and in the stress table at +2.9 dBFS.

**The last resort**, zeroing the sums when even the calmest loop wants a level beyond 5, was never reached with input under the ceiling; a test breaks the sums on purpose. The comparison is written so that a sum that is not a number fails it and is thrown away; input cannot cause one.

## Dither

`swing`, `pulse` and `edge` get even random noise one step wide. For a decision with many levels, that makes its mean error zero for any input. Half a step would give 1 to 2 dB less noise and 0.5 dB more headroom in all of them [measured]:

| at DSD1024, 1 kHz at 0 dBFS | 0.3 | 0.5 | 0.75 | 1 |
| --- | --- | --- | --- | --- |
| `seven-pulse` | −153.2 | −153.2 | −152.6 | −150.9 |
| `seven-swing` | −151.5 | −151.9 | −150.6 | −148.9 |
| `seven-edge` | −159.2 | −159.3 | −158.3 | −157.3 |
| `seven-swing-deep` | −165.4 | −169.1 | −170.9 | −159.5 |

But less dither brings idle tones: `seven-pulse` with 0.75 has a line 15 dB above the noise next to it, with 1 only 2 dB. So the full step stays. `seven-swing-deep` is the exception: with full dither it already runs on calmer loops at 0 dBFS, which also spoils the cure of late edges (−112 instead of −137 dB).
At high levels the two-bit ones cannot afford a full step. The noise at 0 dBFS would rise from −170 to −152 dB [earlier]. Half a step is the balance, 0.3 for `steady`, which holds its edges best with that.

Idle lines [measured], the two-bit ones at DSD512, the others at DSD1024. Highest of eight steady inputs above the neighbouring noise in bins of 40 to 60 Hz. Noise alone gives up to 1.9 dB.

| | dB | | dB |
| --- | --- | --- | --- |
| `seven-double` | 2.6 | `seven-swing` | 1.6 |
| `seven-double-deep` | 1.9 | `seven-swing-deep` | 2.3 |
| `seven-steady` | 7.6 | `five-pulse` | 4.4 |
| `seven-steady-deep` | 5.8 | `seven-pulse` | 2.1 |
| `five-swing` | 1.8 | `five-edge` | 2.1 |
| `five-swing-deep` | 2.1 | `seven-edge` | 1.8 |

Those of `seven-steady` and `seven-steady-deep` are at 5.5 kHz, with an input of 1/1024. See [Quiet two-bit words](#quiet-two-bit-words) below.

Tried and left out [earlier]: dither that swaps `01` and `10`, fading the dither in overload (no benefit), triangular dither (calms the eight-bit loop 2 % of the time at 0 dBFS instead of 0.05 %).

## Lowest rates

40.96 MHz for words of four and eight bits, 10.24 MHz for two (20.48 for the deep ones). Shapes are fixed in Hz at one rate and scale with the rate: at half the rate the quiet band is half as wide. Four-bit words at DSD512 would have the noise of DSD1024 at half the frequency, thus reach into the audio band.

## What was left out

- **A loop of shifted integrators.** Integrators in the variable `z − 1` with a matrix power for the time of each bit; exact as well, less memory (168 bytes), 1.4 to 2 times slower. In the four and eight-bit modes it runs two loops: one makes a word of 4 or 8 bits, dithered fully; the second writes that as a pulse. This separates the dither from the overload of the pulse decision. The one loop here measures within 3 dB of it, so it is not included:

| at DSD1024, audio with 1 kHz at 0 dBFS / rise 100 ps late / 7.7 and 7.0 ns | shifted integrators [earlier] | here [measured] |
| --- | --- | --- |
| `five-edge` | −149 / −137 / −120 | −148 / −136 / −117 |
| `seven-edge` | −159 / −139 / −121 | −157 / −137 / −118 |
| `five-swing-deep` | −157 / −136 / −80 | −155 / −135 / −79 |
| `seven-swing-deep` | −170 / −136 / −80 | −169 / −137 / −82 |
| `seven-steady-deep`, DSD512 | −185 / −108 / −90 | −184 / −108 / −90 |

- **Plain one-bit loops** were written to compare with; the ones we keep are in [dsd-compensated.md](dsd-compensated.md).
- **Looking ahead** over several words was not tried.

## Quiet two-bit words

| DSD512; dither at rest 0.5 step (`double`) or 0.3 (`steady`) / a whole step, as it is | Local peak at an input of 1/1024, dB above median | Audio band at that input, dBFS | Audio band in silence, dBFS |
| --- | --- | --- | --- |
| `seven-double` | 17.9 / 2.5 | −169.1 / −171.0 | −173.2 / −171.3 |
| `seven-steady` | 18.0 / 3.6 | −162.6 / −168.4 | −170.9 / −168.6 |

The DC sum increases by 1/2048 per word, less an integer. Its fractional part therefore repeats every 2,048 words. That predicts a possible line at 5,512.5 Hz, precisely where it was found. At DSD256 it moves down an octave. These readings use 32 spectra of 131,072 bits, sine-to-the-eighth window, median of the 13 bins around each bin including itself. In `seven-steady` the 5,512.5 Hz bin is at −186.3 dBFS with the whole step, at −167.7 without. In `seven-double` the highest relative peak moved to another frequency. The test `small_constant_does_not_make_a_strong_line` checks the predicted frequency against both sides.

A two-level decision has no middle. A two-bit word has one. There is room to dither the middle of this three-level decision more heavily at low levels. On `seven-double`, widths of 0.7, 0.8, 0.9 and 1 step left peaks of 12, 8, 5 and 2 dB over the local noise on the same input in a shorter run of 16 spectra. On a 0 dBFS sine a whole step cost about 16 dB of audio noise. So the two wide shapes take a whole step only at low levels. The deep shapes had much smaller peaks and keep 0.5 and 0.3 of a step.

Level alone is a poor test. At −60 dBFS on a 997 Hz tone the full step missed the 50 kHz noise limit of the two-bit test by 0.29 dB. Narrowing the width to 0.8 step left a line nearly 7 dB above the local floor on the steady input and still gave more noise around 100 and 200 kHz on the tone.

**Drift.** If the modulation changes by r per byte, over B bytes the four words per byte add about 4rB²/2 of a turn to the DC sum above what a steady level would give. For B = 2,048 a half turn gives r = 2 to the power −24. Beyond that a line will already be spreading. We use the last sample of successive bytes to estimate the change. This simple test can miss faster motion repeating every byte.

One byte entirely below 1/256 modulation (1/128 input, −42.1 dBFS) with less than this change increases the share of the extra dither by 1/2048 up to one. Any louder or faster byte removes it immediately. This leaves room for inputs up to twice 1/256 and leaves the width unchanged at 0.0137 input, where the peak was already under 2 dB. The rise takes four periods of the 5,512.5 Hz line, or about 0.73 ms at DSD512. Starting in silence gives full width immediately. Neither the detector nor the generator restarts at caller block boundaries. No independence of quantisation error is assumed.

## Small inputs

Magnitudes below 2 to the power −256 are treated as silence before scaling. The same exponent cutoff as in [the following loops](dsd-follow-notes.md#small-inputs) keeps multiplication by the small Fourier weights out of subnormal arithmetic. A steady input of 10 to the power −310 took 71 to 141 ns per bit on a shared x86 machine with these writers and no cutoff. With the cutoff it costs about as much as silence.
