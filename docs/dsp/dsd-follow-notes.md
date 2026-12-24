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

**Search.** [`fit.py`](../../host/engine/crates/dsp-dsd-follow/design/fit.py) moves poles and notches (Nelder-Mead) and scores each trial by running the code itself: silence, a tone of −60 dBFS, one of −3 dBFS, and slow ramps of a steady level and of 997 Hz that must reach full scale. Targets are the published idle-noise curves in [`masks.py`](../../host/engine/crates/dsp-dsd-follow/design/masks.py): the noise from 20 Hz to 20 kHz and the density at five frequencies, at three rates.

| Ours | Target |
| --- | --- |
| `five-follow` | ASDM5 |
| `five-follow-deep` | DSD5v2 256+fs |
| `seven-follow` | ASDM7 |
| `seven-follow-deep` | DSD7 256+fs |
| `seven-follow-wide` | DSD7 |

Not all of them come from the last form of the score: `seven-follow` and `seven-follow-deep` come from an earlier one without the tone of −3 dBFS, and `five-follow` was fitted again when long runs showed it losing hold at full scale [earlier]. The results are in `design/fits/`, `design/constants.py` prints the constants from them (**[measured]**: the same numbers as in `shapes.rs`), `design/run_fits.sh` repeats the search. It stops by the clock, so a repetition ends at slightly other numbers. **[measured]** A short run from the shipped wide shape found one of the same quality. The bench has the bend on; the original search did not.

**Why not a formula.** Risbo's model (the decision as a gain plus noise) says well enough which loops are hopeless, and is used for that. For the noise it is 7 to 10 dB too pessimistic [earlier]: in silence good loops do not behave randomly but follow a nearly regular pattern whose error is smaller.

**Silence flatters.** Such a pattern breaks when music plays. From silence to a −60 dBFS tone the published loops get 1.4 to 3.8 dB noisier, ours 0.3 to 2.8 [earlier]. A search that looks at silence alone picks loops that shine only there.

**One picture for all rates, but not at DSD64.** From DSD128 up the angles per sample stay the same, so twice the rate gives twice the quiet band. The published curves do that too, but for three of them not below DSD256. At DSD64 there is no room above 20 kHz to lose, and the notches go to the roots of the Legendre polynomials P5 and P7 times 20 kHz, which make the noise from 0 to 20 kHz least. Gain in the audio band 3 to 5 dB [earlier]. For the wide shape it was 18 dB, but with that shape the noise from 40 to 100 kHz is −18.4 dB [earlier], above the −20 the SACD format allows. So it starts at DSD128.

Also tried: Legendre roots at every rate with a floor at 20 kHz, poles from a Butterworth filter or from a search that limits the noise's power gain (1.86 for the deep fifth order) and its peak. It gives very low audio noise and 8 to 12 dB more from 50 to 200 kHz than the published curves [earlier], so not included.

## Dither

**Singing.** A small steady input makes a loop repeat itself, with faint lines in the audio band. Without dither the fifth order has them 14 dB above the noise; ±0.08 in front of the decision (which gives +−1) brings that to 5 or 6 dB. The seventh order gets ±0.04; more did not remove what is left [earlier].

**[measured]** Worst line above the noise next to it, eight steady inputs, `idle`; pure noise gives up to 1.9 dB:

| | DSD64 | DSD128 | DSD256 |
| --- | --- | --- | --- |
| `five-follow` | 8 | 9 | 12 |
| `five-follow-deep` | | | 5 |
| `seven-follow` | 10 | 13 | 16 |
| `seven-follow-deep` | | | 4 |
| `seven-follow-wide` | | 2 | 3 |

They lie at −147 dB and lower [earlier].

**Falling asleep.** In digital silence a loop can drop into `1010...`. There the value in front of the decision stays 0.25 to 0.35 away from zero, the bits no longer react to it, and the loop is open. Its noise vanishes from one moment to the next and returns with the music. With ±0.03 a wide fifth order did so in six silences of six; ±0.08 only made it rarer. One bit in 4,096 with a dither of ±0.4 reaches across. It is on only below a modulation of 1e-5 (−94 dBFS), because any signal ends the pattern by itself. With it none of 126 short and 56 long silences locked, against 16 and 6 without; the noise is the same to 0.1 dB [earlier]. Test `silence_does_not_lock`.

**Limits.** A two-valued decision has no room for the dither that would make its error independent of the music (Lipshitz and Vanderkooy, [AES 5395](https://sjeng.org/ftp/SACD.pdf), 2001). This is partial dither. Above about ±0.1 the highest stable level falls quickly [earlier].

Another way is to keep the loop fixed and let the dither follow the level, from 0.17 in silence to 0.07 at full scale [earlier]. That is done in [`dsp-dsd-compensated`](dsd-compensated-notes.md).

## Following the level

- **Detector.** The loudest sample of the byte, or the last value times `1 - 1/2048` per byte, whichever is more: down to 1/e in 16,384 samples. Anything from 1/2^9 to 1/2^15 gives the same noise within 3.5 dB. With 1/2^7 the seventh order follows the single waves of a 60 Hz tone at the limit and trips [earlier].
- **Steps.** Poles are given for a modulation of 0.4 and 0.8, for `five-follow` and `seven-follow` also for silence, and move in a straight line between them, in 16 steps. With 1 or 4 steps the jump itself upsets a loud loop; 64 are no better [earlier].
- **Why the calmer loops begin at 0.4**, below full scale. The first version began at 0.5. Short ramps passed, but at a steady 0 dBFS most loops ran away after 10^5 to 3 x 10^6 samples [earlier]. The long hold is what counts, not the short peak.
- **What it is worth** [earlier]. Against its own loop for full scale used at all levels: 3 to 4 dB less noise up to −20 dBFS, half to one dB at −3 dBFS. The other end gains more: +3 dBFS instead of 0.

## Overload

**Input limit** 0.707, +3.01 dBFS: a sine whose samples just touch full scale can peak that high between them. With 0.8 or 0.9 the seventh order lost 30 to 80 dB on long tones at the top [earlier].

**Holding.** If a loop runs away all the same, every running sum but the first is held within 4.5 times the rms it has in normal use (linear model). An error put into sum `i` is still shaped by the sums before it, so the harm in the audio band is small; the first would let it through unshaped. 3.5 trips in normal use, from 6 up a trip can leave an error of −65 to −42 dB, with 4.5 the worst was −85 dB [earlier, without the bend]. Naus and Thurston switch the later stages off instead; holding keeps what they know.

**Calling the calmest loop.** The same moment sets the detector to the limit. Without that a bold loop thrown over in silence stayed down: the detector saw silence and kept choosing it [earlier].

**Tried and dropped** [earlier]: switching to a calm loop without holding the sums (too late, it does not come back); adding the offset of a slow signal to the limits (no effect).

**[measured]** `stress`: times caught in 16.8 million samples each of a steady level, 997 Hz, 20 kHz, a square wave and random jumps, all at +2.9 dBFS (without the bend: `Tables::new(shape, false)`):

| | without the bend | with it |
| --- | --- | --- |
| `five-follow`, DSD64 | 0 0 0 0 1 | none |
| `seven-follow`, DSD64 | 0 0 0 14 33,469 | none |
| `five-follow-deep`, DSD256 | 7 1 0 8 1 | 1 0 0 1 1 |
| `seven-follow-deep`, DSD256 | 0 5 0 0 0 | none |
| `seven-follow-wide`, DSD256 | 0 1 0 0 0 | none |

At +1.6 dBFS and below none is caught with the bend. The other pairs of shape and rate had none either way.

**Recovery** [measured], with a program that is not in the repo. 20 ms of a square wave of six times full scale, then a tone of −20 dBFS; noise from 2 to 20 kHz in 2.5 ms, average of 8 runs. At DSD256 it is within 3 dB of normal at once and normal after 2 ms. At DSD64 it is 12 dB (`five-follow`) and 15 dB (`seven-follow`) higher at first, 3 dB after 2 ms, and normal after 5. That is the detector falling: the calm loops stay in charge until then.

## The bend

The value in front of the decision must have some average that depends on the music, because a decision of two values has another gain at another level. That average has to come out of the filter, and it leaves an error: a small change of level, and distortion. The derivation is in [dsd-compensated.md](dsd-compensated.md#the-compensation). A simpler form, a line and a cube, one pair for each order, gained 16 to 23 dB on two full-scale tones [earlier].

Here every loop has a curve of its own, `u, u^3, u^5, u^7`, fitted at the start of the stream. [earlier]:

- A loop for silence must not be fitted on the small signals it serves. The high powers are then guesswork, and when the music rises quickly the loop is still in use: with a test tone of 0.05 the error under music rose to −72 dB. 0.25 and 0.4 are alike; the code takes at least 0.4.
- 32,768 samples do as well as 131,072.
- It costs 0.1 ns a bit, and 34 ms at the start for 33 loops.

**[measured]** What repeats in the error of 8 runs with different dither, a tone at 0 dBFS; with the tone itself / without it, which is distortion proper. `<`: below what 8 runs can show. Off: the same `false`.

| | bend | 997 Hz | 6 kHz | 19+20 kHz |
| --- | --- | --- | --- | --- |
| `five-follow`, DSD64 | off | −119 / −132 | −107 / −140 | −108 / −138 |
| | on | −147 / −147 | −143 / −143 | −142 / −144 |
| `seven-follow`, DSD64 | off | −137 / −150 | −130 / −151 | −128 / −148 |
| | on | −161 / −161 | −159 / −160 | −170 / <−171 |
| `five-follow`, DSD256 | off | −145 / −151 | −130 / −161 | −149 / −156 |
| | on | −167 / −167 | −170 / <−177 | <−179 |
| `seven-follow`, DSD256 | off | −156 / −160 | −141 / −165 | −147 / −159 |
| | on | −177 / −177 | −175 / −176 | −185 / −185 |
| `seven-follow-wide`, DSD256 | off | −144 / −148 | −129 / −150 | −132 / −146 |
| | on | −167 / −167 | <−173 | −170 / −170 |
| `seven-follow-deep`, DSD256 | off | −203 / −204 | −188 / −188 | −166 / −186 |
| | on | −210 / −210 | −199 / −199 | −208 / −210 |

Most of the gain at 6 kHz is the level of the tone, wrong by a few millionths at most. The distortion proper falls by 10 to 26 dB, but only by 3 to 6 for the higher tones of `five-follow` at DSD64 and for 997 Hz in the deep ones. The total error under music does not change: there it is noise.

## Speed

The eight decisions of a byte depend on the sums at its start and on each other's bits only. The sums' part of all eight, the dither and the input are added up in two AVX registers; the bits of the byte before enter through tables of 16 patterns; then the eight decisions follow one after the other, each with one subtraction for every later one. The sums move on by eight samples in one step.

**[measured]**, ns per bit and channel, i9-12900K, on a machine busy with other work: 4.4 to 4.5 with 33 loops, 3.5 to 3.6 with 17, single readings up to 9.7 when it was very busy. Without AVX2 6.8 to 7.9 [earlier]. The plain form rounds the last digit differently, so its bits differ after a while; the noise is the same.

## Also tried: fixed loops

Seven fixed loops, 11 ns a bit [earlier]. Two or three resonators in the form `a' = a + s - g(a + b)`, `b' = a + b`, also with exact notches. On `|v| >= 6` it clears all sums and decides again: the ones above hold them instead. Measured with another program, they show the same: silence flatters, lines remain at steady inputs near silence, and a bend costs no noise.

The seventh order of these whose dither follows the level, against `seven-follow` before the bend, DSD256: silence −173 and −171, 19+20 kHz at 0 dBFS −174 and −157, 20 to 100 kHz −100 and −120 [earlier]. The fixed loop is bolder at full scale, so it is quieter there, clips at 0 dBFS and has more ultrasound. [`seven-strong`](dsd-compensated.md) sits at the same place in 40 % of the time, so they are not included.

## Remarks on published statements

- **"Quiet to 50, 100, 200, 400 kHz at DSD128, 256, 512, 1024"** (J. Laako, [Roon forum, 2021](../research/dsp/09-hqplayer-and-commercial-upsamplers/hqplayer-modulators-shapers-and-pipeline.md)) is what a shape with fixed angles gives.
- **"About 160 dB at DSD64"** (J. Laako, [Roon forum, 2021-09-09](https://community.roonlabs.com/t/171119/38)). Our best has −154.0 dB in silence, −157 A-weighted [earlier]. The published measurements have no DSD64.
- **"Adaptive"**: the statements say to the source and to the rate, not how. We follow the peak level.
- **Two tones at 0 dBFS** made one published modulator unstable at DSD256 ([measurements](../research/hqplayer-public/hqplayer-measurements.md)); the manual advises −3 dB. These here go to +3.
