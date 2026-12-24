# DSD modulators that follow the loudness: notes

What was tried, measured and rejected, and where each constant of [`dsp-dsd-follow`](../../host/engine/crates/dsp-dsd-follow/src/lib.rs) comes from. The page to start with is [dsd-follow.md](dsd-follow.md).

Marks: **[measured]** measured on the code as it is; `cargo run --release -p dsp-dsd-follow --example follow_table -- <what> <rate>` repeats it, run in `host/engine`, unless it says otherwise. **[earlier]** measured during development, not repeated on the final code.

Levels of the music are "modulation" here: 0.5 is 0 dBFS, 0.707 is +3 dBFS, 1 is all ones. dB is against a sine of 0 dBFS, density in dB per Hz.

## The loop

With `e = input - output`, a chain of one integrator and two or three resonators:

    x0' = x0 + e                         a notch of the noise at 0 Hz
    p'  = c p - s q + (state before)     a pair of notches at the angle t: c = cos t, s = sin^2 t
    q'  = c q + p
    decision = sign(input + bend + sum of w x + dither)

**The notches are exact.** The matrix `[[c, -s], [1, c]]` has the characteristic polynomial `z^2 - 2cz + (c^2 + s) = z^2 - 2cz + 1`, so its roots lie on the unit circle. The usual resonator of two delayed integrators has `1 + g` as the last term: its roots drift off the circle and the notches fill up. Here both states are delayed, which is what makes eight samples at a time simple, and nothing is lost.

**The weights may move.** Each stage hands the next one its own error with numerator 1, so the last state is `e / Z(z)`, `Z` the polynomial of all notches. Turned round:

    output - input = -Z(z) (last state)

whatever the weights are or were. They only decide how large the last state gets. So everything that adapts here adapts the poles, never the notches.

**Double precision is enough** [earlier]: against the same loop in 32-digit arithmetic a fifth order gave the same first 1,048,576 bits, the deep seventh order the same first 294,000. After that a rounding decides one bit differently, and the noise is equal within 0.2 dB. Test `double_precision_is_enough`.

## The shapes

**What the published curves tell.** The [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/) (v1, 2026, CC BY 4.0) has the noise of each published modulator in silence from 20 Hz to half the bit rate. Two things can be read off it without a model:

- **The notches.** They are narrow and deep, and a notch of the curve is a zero of the noise. Per bit they are at the same angle at DSD256 and DSD512. At DSD128 those of ASDM5 and ASDM7 are not; see "The rates".
- **That the shape is one**, from DSD256 up: at equal angles the curves of two rates agree within 0.3 dB.

The two "256+fs" shapes have one wide notch from 0 Hz up. With zeros at 0 Hz itself our loop comes within 2 dB of the figures published for DSD5v2 256+fs (−185.1 dB in silence, −182.0 at −60 dBFS, −179.0 at −1 dBFS; published −183.3, −180.7, −179.1). Moved apart, to 0.0052 and to 0.0028 and 0.0066 radians per bit, they give 4 to 5 dB less noise in the audio band and lose nothing above it. So the deep shapes have them there **[measured]**.

| Ours | Target | Zeros, radians per bit |
| --- | --- | --- |
| `five-follow` | ASDM5 | 0.01077, 0.03524 |
| `five-follow-deep` | DSD5v2 256+fs | (0.005245), 0.01077 |
| `seven-follow` | ASDM7 | 0.01357, 0.02797, 0.0472 |
| `seven-follow-deep` | DSD7 256+fs | (0.002753, 0.006635), 0.02799 |
| `seven-follow-wide` | DSD7 | 0.0181, 0.03615, 0.0564 |
| `seven-twin` | AMSDM7 512+fs | 0.0143, 0.0288, 0.0456, per bit of one loop |

**The poles** are not visible in a curve, because the noise of a one-bit decision is not white: it depends on the loop. So [`fit.py`](../../host/engine/crates/dsp-dsd-follow/design/fit.py) looks for them by running the code itself (Nelder-Mead). A trial is scored by its excess over the published curve at 48 angles ([`masks.py`](../../host/engine/crates/dsp-dsd-follow/design/masks.py)) and over the published noise from 20 Hz to 20 kHz, in silence and at −60 dBFS. 0.5 dB of excess is free, and so are 2.5 dB of the other sign. The notches count half, since their bottoms are deep and narrow. A trial must also carry a slowly rising steady level and a rising 997 Hz tone up to a given modulation, with this one loop.

The results are in `design/fits/`, `design/constants.py` prints the constants from them, `design/run_fits.sh` repeats the search. It stops by the clock, so a repetition ends at slightly other numbers.

**Why 48 angles.** A fit at a few frequencies does not see what the noise does between them: it leaves a peak at 200 to 400 kHz at DSD256, which is a loop close to ringing.

**Why not a formula.** Risbo's model (the decision as a gain plus noise) says well enough which loops are hopeless, and is used for that. For the noise it is 7 to 10 dB too pessimistic [earlier]: in silence good loops do not behave randomly but follow a nearly regular pattern whose error is smaller.

**Silence flatters.** Such a pattern breaks when music plays. From silence to a −60 dBFS tone the published loops get 1.4 to 3.7 dB noisier, ours 1.1 to 5.6, `five-follow-deep` at DSD512 9 **[measured]**. A search that looks at silence alone picks loops that shine only there.

## The rates

From DSD256 up all angles per bit stay the same, so twice the rate gives twice the quiet band. Below that two of the published shapes change, and at DSD64 there is no published curve. **[measured]**, the shipped poles with either set of zeros, dB:

| | Zeros | Silence | −60 dBFS | −1 dBFS | At 27, 30, 35, 40, 50 kHz, dB per Hz |
| --- | --- | --- | --- | --- | --- |
| `five-follow`, DSD64 | as above | −122.1 | −118.4 | −114.5 | −129 −125 −116 −110 −99 |
| | **for 0 to 20 kHz** | −128.9 | −125.0 | −121.2 | −134 −126 −118 −110 −99 |
| `seven-follow`, DSD64 | as above | −140.0 | −138.5 | −131.9 | −143 −133 −120 −110 −96 |
| | **for 0 to 20 kHz** | −152.1 | −150.5 | −144.3 | −142 −132 −119 −109 −95 |
| `seven-follow`, DSD128 | as above | −161.9 | −160.3 | −154.8 | −197 −186 −178 −179 −154 |
| | **published for ASDM7 at DSD128** | −161.6 | −159.8 | −154.6 | −203 −198 −191 −181 −152 |
| `five-follow`, DSD128 | **as above** | −140.9 | −137.7 | −133.9 | −170 −176 −164 −153 −137 |
| | published for ASDM5 at DSD128 | −135.4 | −131.7 | −128.2 | −166 −163 −165 −169 −142 |

- **DSD64.** There is no room above 20 kHz to lose. The notches go to the roots of the Legendre polynomials P5 and P7 times 20 kHz, which make the noise from 0 to 20 kHz least: 7 and 12 dB for nothing.
- **DSD128, seventh order.** The published notches (13.6, 28.1 and 37.6 kHz) take 6 to 13 dB off between 27 and 35 kHz for 0.2 to 0.5 dB in the audio band. Taken over.
- **DSD128, fifth order.** Here the published ones would cost 5.5 dB in the audio band for a gain at 40 and 50 kHz alone. Not taken over.
- **`seven-follow-wide` at DSD64** keeps its zeros, at 8, 16 and 25 kHz. By the SACD rule its noise from 40 to 100 kHz is −24.4 dB, where −20 is allowed.
- **The deep ones from DSD256.** At DSD128 their quiet band would end inside the audio band.

Also tried: Legendre roots at every rate with a floor at 20 kHz, poles from a Butterworth filter or from a search that limits the noise's power gain (1.86 for the deep fifth order) and its peak. It gives very low audio noise and 8 to 12 dB more from 50 to 200 kHz than the published curves [earlier], so not included.

## Dither

**Singing.** A small steady input makes a loop repeat itself, with faint lines in the audio band. Dither in front of the decision (which gives ±1) lowers them, and takes room from the loop. The fifth orders get ±0.04 and ±0.05, the seventh orders ±0.03 in quiet music and half of that above −4.4 dBFS.

**[measured]** Worst line above the noise next to it, eight steady inputs, `idle`; pure noise gives up to 1.9 dB:

| | DSD64 | DSD128 | DSD256 |
| --- | --- | --- | --- |
| `five-follow` | 9 | 11 | 14 |
| `five-follow-deep` | | | 21 |
| `seven-follow` | 14 | 17 | 20 |
| `seven-follow-deep` | | | 19 |
| `seven-follow-wide` | 14 | 16 | 19 |
| `seven-twin` | | | 20 |

They come at inputs of 1/4096, 1/1024 and 1/256 of full scale. Each lies at least 5 dB below the noise of the audio band as a whole **[measured]**, with a program that is not in the repo:

| dB | `five-follow` | `five-follow-deep` | `seven-follow` | `seven-follow-deep` | `seven-follow-wide` | `seven-twin` |
| --- | --- | --- | --- | --- | --- | --- |
| DSD64, line / audio band | −138 / −125 | | −159 / −150 | | −153 / −136 | |
| DSD256 | −160 / −154 | −191 / −186 | −170 / −165 | none above −230 | −159 / −152 | −170 / −162 |

At inputs of 0.01 and more a line stands out only at DSD64, up to 10 dB at 14 kHz.

**Why not more** **[measured]** at DSD256, the same dither at all levels; overloads in 4.2 million bits each of five hard signals at 0 and at +2.9 dBFS:

| | dither | worst line, dB | noise at −60 dBFS | overloads |
| --- | --- | --- | --- | --- |
| `seven-follow` | ±0.03 | 20 | −166.1 | 0, 0 |
| | ±0.05 | 19 | −165.9 | 0, 0 |
| | ±0.08 | 16 | −165.6 | 0, 0 |
| | ±0.12 | 41 | −51.2 | 6949, 44 |
| `five-follow` | ±0.05 | 13 | −154.6 | 0, 0 |
| | ±0.08 | 11 | −154.7 | 1, 6 |
| | ±0.12 | 8 | −154.6 | 57, 235 |

**Why less when it is loud.** With ±0.03 at all levels the seventh orders lose hold more often, nearly always at a modulation near 0.4, −2 dBFS [earlier]; so they get half of it there. The plain fifth order cannot: at some steady loud levels it then freezes into a pattern. It keeps ±0.04 and has a calmer row instead.

Frozen steady levels remain at two places above full scale **[measured]**, with a program that is not in the repo, DSD256, 6 seeds, 3 seconds each: `seven-follow-wide` at exactly 1.2 times full scale, a modulation of 3/5, can write `11110…` with no error at all, and so can `seven-follow` and `seven-follow-wide` at exactly 4/3, with `111110…`. At exactly full scale `seven-follow-wide` stays in `1110…` for up to 4 ms at a time. Any movement of the level ends it.

**Falling asleep.** In digital silence a loop can drop into `1010…`. There the value in front of the decision stays 0.25 to 0.35 away from zero, the bits no longer react to it, and the loop is open. Its noise vanishes from one moment to the next and returns with the music. There is a second such pattern, `01101001…`. In both, all bytes are the same.

A dither of ±0.4 reaches across. If it comes whenever the input is near silence, it also hits loops that are awake, and there it threw the bolder seventh orders about once in 50 million bits [earlier]. So a loop counts how often its byte repeats. Only after 32 times does the push come, for one bit in 256, until the byte changes. The seventh orders never repeated a byte that often in the runs below, at most 31 times. **[measured]** In 500 million bits of silence for each shape no overload, and no byte repeated for more than 290 bytes in a row; the noise is the same. Test `silence_does_not_lock`.

**Limits.** A two-valued decision has no room for the dither that would make its error independent of the music (Lipshitz and Vanderkooy, [AES 5395](https://sjeng.org/ftp/SACD.pdf), 2001). This is partial dither.

Another way is to keep the loop fixed and let the dither follow the level, from 0.17 in silence to 0.07 at full scale [earlier]. That is done in [`dsp-dsd-compensated`](dsd-compensated-notes.md).

## Following the level

- **Detector.** The loudest sample of the byte, or the last value times `1 - 1/2048` per byte, whichever is more: down to 1/e in 16,384 samples. Anything from 1/2^9 to 1/2^15 gives the same noise within 3.5 dB. With 1/2^7 the seventh order follows the single waves of a 60 Hz tone at the limit and trips [earlier].
- **Calmer by one factor.** In the plane `s = (1 − z)/(1 + z)` of the bilinear transform the distance of a pole from zero is its frequency and its angle is its damping. All poles are multiplied by the same factor there and turned back: the loop reacts more slowly and rings no more than before. The notches stay. A row gives the factor for each modulation, in straight lines between:

| Modulation | to 0.3 | 0.4 | 0.5 (0 dBFS) | 0.6 | 0.7 | 0.8 |
| --- | --- | --- | --- | --- | --- | --- |
| fifth order | 1 | 0.94 | 0.84 | 0.68 | 0.56 | 0.5 |
| seventh order | 1 | 0.93 | 0.84 | 0.70 | 0.55 | 0.5 |
| `seven-follow-wide` | 0.97 | 0.90 | 0.82 | 0.68 | 0.55 | 0.5 |

- **How the rows were found** ([`row.py`](../../host/engine/crates/dsp-dsd-follow/design/row.py)). First every factor alone, under loud tones and hard signals: 0.8 runs away at full level, 0.65 above it, 0.5 carries +2.9 dBFS; 0.4 adds noise and holds no better [earlier]. Then thousands of millions of bits at each level, with steady levels, two sines, a square wave and random jumps whose edges last 2.6 µs, about the time constant of a filter for 768 kHz. **[measured]** as shipped, DSD256, at modulations 0, 0.1, 0.28, 0.36, 0.4, 0.44, 0.48, 0.52, 0.58, 0.65 and 0.7, at least 1.3 thousand million bits at each: none.
- **Slips on music.** Those hard signals do not show everything. A tone of 60 Hz or 997 Hz at 0 or −2 dBFS also throws a loop now and then, once in thousands of millions of bits. Between two peaks of the wave the envelope has fallen, and a bolder loop meets the next one. [`slips.rs`](../../host/engine/crates/dsp-dsd-follow/examples/slips.rs) counts this with four signals: noise of 240 sines from 30 Hz to 20 kHz with its peak at 0 dBFS, 60 Hz at 0 and at −2 dBFS, 997 Hz at −2 dBFS. DSD256, 6 seeds, 2^30 bits for each signal and seed. **[measured]** None in these 2.6·10^10 bits for each of the six options; `seven-follow-wide` was run over 12 seeds, 5.2·10^10 bits, with none. At DSD64 and at DSD128 `seven-follow` and `seven-follow-wide` had none in 1.3·10^10 bits each. The true rate can still be up to one in some 10^10. A slightly bolder row, 1, 0.96, 0.88, 0.74, 0.57, 0.5, does slip in such runs, `seven-follow-wide` 5 times in 6·10^9 bits [earlier]. With some seeds that comes within the first 4·10^7 bits; the test `holds_where_a_bolder_loop_slips` plays those.
- **Why the wide row starts below 1.** With 1 for quiet music `seven-follow-wide` still slipped, whatever the rest of the row. The loop for quiet music serves up to a modulation of 0.325, and it is the one in charge when the envelope has fallen. To compare rows in a short time the steady dither was doubled, to ±0.06 and ±0.03, which makes slips more frequent. **[measured]** in 3.2 thousand million bits of the three tones, with a program that is not in the repo:

| Row | Slips with double dither |
| --- | --- |
| 1, 0.93, 0.84, 0.70, 0.55, 0.5 | 33 |
| 1, 0.90, 0.80, 0.66, 0.54, 0.5 | 30 |
| 1, 0.86, 0.78, 0.66, 0.54, 0.5 | 20 |
| 0.99, 0.93, 0.84, 0.70, 0.55, 0.5 | 5 |
| 0.98, 0.93, 0.84, 0.70, 0.55, 0.5 | 1 |
| 0.98, 0.90, 0.82, 0.68, 0.55, 0.5 | 5, in twice the bits |
| **0.97, 0.90, 0.82, 0.68, 0.55, 0.5** | 0, in twice the bits |

  Against 1, 0.93, 0.84, 0.70, 0.55, 0.5 it costs 1 dB in silence and 1 to 2 dB with a full-level tone.
- **Poles of their own for each level**, a second and third search, were no better than the row [earlier]. One set of poles and a row of six numbers do the same.
- **Why it begins at 0.3.** Loops that stay bold up to 0.4 run away under steady tones of 0.35 to 0.45, though they pass short ramps [earlier]. The long hold is what counts, not the short peak.
- **Steps.** 21 loops, 0.025 of modulation apart. With steps four times as wide the jump itself upsets a loud loop; a quarter as wide is no better [earlier].
- **What it costs and gains** **[measured]**. Up to −3 dBFS the noise is within 3 dB of that at −60 dBFS. In exchange the loops hold up to +3 dBFS. A row that is calmer by 0.03 to 0.04 from 0.4 to 0.6 costs 1 to 2 dB from −1 dBFS up and nothing at −4 dBFS and below.

## Overload

**Input limit** 0.707, +3.01 dBFS: a sine whose samples just touch full scale can peak that high between them. With 0.8 or 0.9 the seventh order lost 30 to 80 dB on long tones at the top [earlier].

**Holding.** If a loop runs away all the same, every running sum but the first is held within 4.5 times the rms it has in normal use (linear model). An error put into sum `i` is still shaped by the sums before it, so the harm in the audio band is small; the first would let it through unshaped. 3.5 trips in normal use, from 6 up a trip can leave an error of −65 to −42 dB, with 4.5 the worst was −85 dB [earlier, without the bend]. Naus and Thurston switch the later stages off instead; holding keeps what they know.

**Calling the calmest loop.** The same moment sets the detector to the limit. Without that a bold loop thrown over in silence stayed down: the detector saw silence and kept choosing it [earlier].

**Tried and dropped** [earlier]: switching to a calm loop without holding the sums (too late, it does not come back); adding the offset of a slow signal to the limits (no effect); turning calmer as soon as the first sum grows beyond normal, before anything has to be held (the overloads came all the same).

**[measured]** `stress`: times caught in 16.8 million samples each of a steady level, 997 Hz, 20 kHz, a square wave and random jumps, all at +2.9 dBFS (without the bend: `Tables::new(shape, false)`):

| | without the bend | with it |
| --- | --- | --- |
| `five-follow`, DSD64 | 0 0 0 87 1,322 | none |
| `seven-follow`, DSD64 | 0 0 230,700 7,714 159,360 | none |
| `seven-follow-wide`, DSD64 | 0 0 238,653 8,233 208,394 | none |
| `five-follow-deep`, DSD256 | 278 721 10 215 192 | none |
| `seven-follow-deep`, DSD256 | 69,390 46,719 123,011 68,980 67,227 | none |
| `seven-follow`, DSD256 | 0 2 0 0 1 | none |
| `seven-twin`, DSD256 | 0 0 0 1,457 23,795 | none |

`five-follow` and `seven-follow-wide` at DSD256 had none either way. With the bend none is caught at 0, +0.8 and +1.6 dBFS either, nor at DSD128.

**An edge within one sample** can still throw a loop once in a long while at the highest levels [earlier]. Music cannot have one: the filters before the modulator leave nothing faster than about a microsecond.

**Recovery** **[measured]**, with a program that is not in the repo. 20 ms of a square wave of six times full scale, then a tone of −20 dBFS; noise from 2 to 20 kHz, average of 16 runs. At DSD256 it is within 2 dB of normal in the first 2 ms, `seven-twin` within 7, and normal after that. At DSD64 it is 16 to 23 dB higher in the first 1.5 ms, 4 to 9 dB in the next, and normal after 3 to 4.5. That is the detector falling: the calm loops stay in charge until then.

## Small inputs

Numbers below 2^-1022 are subnormal, and a processor may take many times as long for each operation on them. A fade to nothing or a filter that dies away can deliver them for a long time. **[measured]** With a plain multiplication at the input a steady 10^-310 takes `five-follow` 26 times as long as silence.

Samples smaller than 2^-256, −1,541 dBFS, therefore count as 0, which leaves room for the powers of the bend. The test looks at the bits of the number, and the halving that follows takes 1 from its exponent: a compiler may move a multiplication in front of a test, and then it is slow even where its result is thrown away. The detector stops falling at the same 2^-256; it would reach subnormal numbers after some 12 million samples of silence.

The same step makes a NaN silence before the peak of the byte is taken. The vector maximum can lose a clipped sample beside a NaN, and the clip would not be counted. Tests `tiny_inputs_are_silence_and_cost_no_more`, `the_envelope_stays_a_normal_number`, `nan_cannot_hide_a_clipped_sample`.

## The bend

The value in front of the decision must have some average that depends on the music, because a decision of two values has another gain at another level. That average has to come out of the filter, and it leaves an error: a small change of level, and distortion. The derivation is in [dsd-compensated.md](dsd-compensated.md#the-compensation). A simpler form, a line and a cube, one pair for each order, gained 16 to 23 dB on two full-scale tones [earlier].

Here every loop has a curve of its own, `u, u^3, u^5, u^7`, fitted at the start of the stream. [earlier]:

- A loop for silence must not be fitted on the small signals it serves. The high powers are then guesswork, and when the music rises quickly the loop is still in use: with a test tone of 0.05 the error under music rose to −72 dB. 0.25 and 0.4 are alike; the code takes at least 0.4.
- 32,768 samples do as well as 131,072.
- It costs 0.1 ns a bit, and most of the 12 ms at the start, for 21 loops.

**[measured]** What repeats in the error of 8 runs with different dither, a tone at 0 dBFS; with the tone itself / without it, which is distortion proper. `<`: below what 8 runs can show. Off: the same `false`.

| | bend | 997 Hz | 6 kHz | 19+20 kHz |
| --- | --- | --- | --- | --- |
| `five-follow`, DSD64 | off | −117 / −130 | −105 / −140 | −105 / −135 |
| | on | −135 / −135 | −137 / −137 | −134 / −135 |
| `seven-follow`, DSD64 | off | −138 / −152 | −130 / −148 | −127 / −149 |
| | on | −159 / −159 | <−168 | −162 / −163 |
| `seven-follow-wide`, DSD64 | off | −131 / −142 | −123 / −135 | −109 / −136 |
| | on | <−154 | <−153 | −143 / −146 |
| `five-follow`, DSD256 | off | −145 / −152 | −130 / −160 | −152 / −158 |
| | on | −167 / −167 | −167 / −168 | −167 / −167 |
| `five-follow-deep`, DSD256 | off | −176 / −184 | −165 / −184 | −172 / −180 |
| | on | −203 / −203 | −195 / −195 | −198 / −198 |
| `seven-follow`, DSD256 | off | −155 / −160 | −140 / −163 | −146 / −158 |
| | on | −175 / −175 | −178 / −178 | −179 / −179 |
| `seven-follow-deep`, DSD256 | off | −199 / −200 | −185 / −185 | −163 / −180 |
| | on | −204 / −204 | −203 / −203 | <−215 |
| `seven-follow-wide`, DSD256 | off | −143 / −147 | −127 / −147 | −128 / −142 |
| | on | −164 / −164 | −159 / −162 | −163 / −164 |
| `seven-twin`, DSD256 | off | −149 / −158 | −135 / −155 | −135 / −153 |
| | on | −174 / −174 | −166 / −166 | −177 / −177 |

Most of the gain at 6 kHz is the level of the tone, wrong by a few millionths at most. The distortion proper falls by 4 to 35 dB at DSD256, at DSD64 by 5 to 19 and by nothing for the higher tones of `five-follow`. The total error under music does not change: there it is noise.

## Two loops in turn

`seven-twin` is two loops at half the bit rate: one makes the even bits, the other the odd ones. If each shapes its error with N(z), the stream has N(z²).

**What speaks for it** in the published figures of AMSDM7 "512+fs" ([atlas](https://sautium.net/hqplayer/atlas/), CC BY 4.0):

- 0.50 changes of the bit per bit in silence, where the other published modulators here have 0.66 to 0.67. That is not printed there; it follows from the curve, as the mean of `sin²(ω/2)` over the spectrum ([why](dsd-words-notes.md#edges-and-spectrum)). Two loops that know nothing of each other must give one half.
- Its noise is the same at f and at half the bit rate less f: within 1 dB at DSD256, 3 at DSD512, from where 140 kHz is at DSD256. Those of the other loops differ there by 40 to 60 dB. A loop that sees every bit has no reason for such a mirror; N(z²) must have it.
- Its curve is that of ASDM7 at half the rate, notches included, 3 dB lower in the audio band: two independent errors of half the size add up to that.

What "AM" means is not published, and other structures may have the same three properties. The one with the suffix "EC" has 0.50 changes a bit and the same mirror, and 3 dB more noise in the audio band; how it differs cannot be read from the figures. [`seven-steady`](dsd-words.md) has the job of holding the changes at exactly one half when the music gets louder; `seven-twin` falls to 0.46 at a steady level of half full scale and 0.35 at full scale **[measured]**.

**[measured]** The poles of `seven-follow` serve here as they are: at DSD256 the curve is 1.6 dB from the published one on average.

**What it costs.** Ultrasound: the noise peaks at a quarter of the bit rate and rises as steeply as at half the rate. Behind a second-order filter at 100 kHz 9 dB more is left at DSD256 than from `seven-follow`. Not offered below DSD256, where that would reach into the audio band and break the rule for ultrasound.

**The delay.** Each loop takes eight samples at a time, so sixteen bits must come in before two bytes can go out; the interface asks for a multiple of 32. With 32, 64, 256 or 1,024 bits at a time it is equally fast, 3.7 to 4.3 ns a bit [earlier].

**Tried and left out.** Coupling the two loops, so that each also hears the other's error, would allow a lower noise. It would then no longer be the published curve, and the [words](dsd-words.md) do that already.

## Speed

The eight decisions of a byte depend on the sums at its start and on each other's bits only. The sums' part of all eight, the dither and the input are added up in two AVX registers; the bits of the byte before enter through tables of 16 patterns; then the eight decisions follow one after the other, each with one subtraction for every later one. The sums move on by eight samples in one step.

**[measured]**, ns per bit and channel, i9-12900K, on a machine busy with other work: 3.3 to 3.4, `seven-twin` 4.2. Without AVX2 6.8 to 7.9 [earlier]. The plain form rounds the last digit differently, so its bits differ after a while; the noise is the same.

## Also tried: fixed loops

Seven fixed loops, 11 ns a bit [earlier]. Two or three resonators in the form `a' = a + s - g(a + b)`, `b' = a + b`, also with exact notches. On `|v| >= 6` it clears all sums and decides again: the ones above hold them instead. Measured with another program, they show the same: silence flatters, lines remain at steady inputs near silence, and a bend costs no noise.

The fixed loop is bolder at full scale, so it is quieter there, clips at 0 dBFS and has more ultrasound. [`seven-strong`](dsd-compensated.md) sits at the same place in 40 % of the time, so they are not included.

## Remarks on published statements

- **"Quiet to 50, 100, 200, 400 kHz at DSD128, 256, 512, 1024"** (J. Laako, [Roon forum, 2021](../research/dsp/09-hqplayer-and-commercial-upsamplers/hqplayer-modulators-shapers-and-pipeline.md)) is what a shape with fixed angles gives.
- **"About 160 dB at DSD64"** (J. Laako, [Roon forum, 2021-09-09](https://community.roonlabs.com/t/171119/38)). `seven-follow` has −152.5 dB in silence **[measured]**. The published measurements have no DSD64.
- **"Adaptive"**: the statements say to the source and to the rate, not how. We follow the peak level.
- **Two tones at 0 dBFS** made one published modulator unstable at DSD256 ([measurements](../research/hqplayer-public/hqplayer-measurements.md)); the manual advises −3 dB. At DSD256 and DSD512 another has −98 and −109 dB there. These here go to +3.
