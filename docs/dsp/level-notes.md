# Level: notes

What we found out beyond [level.md](level.md). Scripts are in [`host/engine/crates/dsp-level/design`](../../host/engine/crates/dsp-level/design); they build and run the crate itself through `examples/level.rs`.

## The limiter study

[`limiter_study.py`](../../host/engine/crates/dsp-level/design/limiter_study.py), 352.8 kHz, 20 Hz to 20 kHz. Error = output minus gain times input. **err**: one gain for the whole track. **fast**: one gain per 46 ms, which leaves distortion and not mere level. **NMR**: the loudest `fast` error against the
masking of the music in the same band, 99th percentile of the frames. **heard**: share of frames with NMR over 0 dB. **loss**, **ride**: mean and spread of the level. **image**: largest difference of the two channels' gains. Rows without "unlinked" have one gain for both channels, but for the last three, which are per channel.

**Known fault:** NMR reads too high where the level of loud bass has just changed, because the wall at 20 Hz in this script rings. Without it `limiter-steady` on the dance track is at −21 dB and not −10, `limiter-patient` at −11 and not −9; on "hardly touched" they are at −117 and −31 and not −19. The order stays. [The repaired ruler](overs-notes.md#the-ruler).

Dance, clipped by 3 dB, true peak +4.38 dBFS:

| Form | err | fast | NMR | heard % | loss | ride | image |
| --- | --- | --- | --- | --- | --- | --- | --- |
| hard clip | −39.1 | −39.4 | +3.9 | 3.0 | −0.01 | 0.02 | 0.09 |
| soft clip, tanh from −1 dB | −37.1 | −37.8 | +4.4 | 4.4 | −0.02 | 0.04 | 0.09 |
| look-ahead 1.5 ms, no hold | −23.0 | −27.1 | +6.0 | 15.6 | −0.23 | 0.40 | 0.31 |
| look-ahead 5 ms, no hold | −21.2 | −26.4 | +4.1 | 5.9 | −0.33 | 0.55 | 0.44 |
| 5 ms, hold and release 50 ms | −18.3 | −28.6 | +4.2 | 3.5 | −1.34 | 1.03 | 0.64 |
| 5 ms, 200 ms | −19.3 | −35.4 | +0.4 | 1.2 | −2.43 | 0.94 | 0.45 |
| 5 ms, 1 s | −22.9 | −43.4 | −9.8 | 0.1 | −3.54 | 0.54 | 0.16 |
| 5 ms, 5 s | −24.7 | −45.6 | −9.8 | 0.1 | −4.17 | 0.31 | 0.08 |
| 1.5 ms, patient 50 ms to 5 s | −22.0 | −38.9 | −7.9 | 0.2 | −3.62 | 0.61 | 0.13 |
| **5 ms, patient** (`limiter-patient`) | −22.1 | −39.3 | −9.3 | 0.2 | −3.63 | 0.60 | 0.13 |
| 15 ms, patient | −22.5 | −40.2 | −10.4 | 0.1 | −3.64 | 0.58 | 0.10 |
| 5 ms, patient, unlinked (`limiter-patient-separate`) | −21.1 | −39.7 | −8.8 | 0.1 | −3.24 | 0.71 | 2.14 |
| `limiter-quick` | −18.4 | −31.5 | +3.5 | 2.7 | −1.05 | 1.04 | 4.38 |
| `limiter-steady` | −21.0 | −45.9 | −10.1 | 0.1 | −3.52 | 0.68 | 1.60 |
| `limiter` (basic parts) | −21.4 | −29.2 | +2.8 | 3.0 | −0.52 | 0.63 | 3.09 |

NMR on the other five tracks:

| Form | Pop +1.4 | Rock +1.8 | Electronica +0.2 | Acoustic +0.5 | Hardly touched +0.7 |
| --- | --- | --- | --- | --- | --- |
| hard clip | −16.1 | −9.4 | −77.7 | −59.4 | −39.6 |
| 5 ms, 50 ms | −3.7 | −3.7 | −35.8 | −29.5 | −18.7 |
| 5 ms, 5 s | −18.0 | −21.3 | −36.9 | −33.3 | −19.0 |
| **`limiter-patient`** | −15.2 | −16.0 | −35.8 | −29.5 | −18.7 |
| `limiter-patient-separate` | −15.5 | −14.8 | −40.4 | −34.3 | −19.5 |
| `limiter-quick` | −4.2 | −4.8 | −42.4 | −33.1 | −19.4 |
| `limiter-steady` | −18.2 | −18.4 | −41.9 | −35.1 | −19.0 |
| `limiter` | −6.6 | −4.4 | −45.6 | −36.8 | −20.2 |

- **The measure decides the order.** By plain error (`err`) the hard clip is lowest on every track, as in [our earlier study](../research/dsp/11-level-headroom-eq-convolution/limiting-and-clipping.md) on 33 real excerpts. That measure counts a slow change of level as error. Against masking the clip is higher than the patient limiters where overs are dense, and
  lower where they are rare.
- **A soft clip leaves more distortion than a hard one** on all six tracks: it also bends samples below full scale.
- **Forgetting.** After a busy spell the limiter could forget at once. Forgetting at a tenth of the speed gains 6.5 dB NMR on the pop track and 4.3 dB on the rock track, and changes nothing on the two others tried. Slower than a tenth gains nothing more.
- **Look-ahead.** 1.5 ms has up to 3.4 dB more NMR than 5 ms. 15 ms ranges from 0.5 dB worse to 2.8 dB better, for three times the delay and memory.

### A second comparison, with simple signals

[`simple_signals.py`](../../host/engine/crates/dsp-level/design/simple_signals.py): two seconds each at 705.6 kHz, error from 20 Hz to 20 kHz after one constant gain, dB. It asks whether the gain stands still, so a slow change of level counts in full:

| Method | 997 Hz, +3.01 dB | 7001 Hz, +1.25 dB | One over | 5 Hz swell | Clipped noise |
| --- | --- | --- | --- | --- | --- |
| hard clip | −18 | −82 | −43 | −26 | −35 |
| tanh from −1 dB | −18 | −121 | −42 | −25 | −35 |
| fixed quadratic knee, ±1 dB | −18 | −108 | −43 | −26 | −35 |
| moving maximum and two means, 1 ms | −125 | −135 | −35 | −23 | −23 |
| the same, 5 ms | −159 | −139 | −29 | −22 | −24 |
| `limiter-patient` | −258 | −238 | −20 | −70 | −31 |
| `limiter-quick` | −184 | −174 | −19 | −26 | −28 |
| `limiter-steady` | −257 | −238 | −15 | −128 | −46 |
| `limiter` (basic parts) | −120 | −132 | −24 | −24 | −26 |
| one gain from a scan | −315 | −313 | −281 | −303 | −281 |

The last row is the lowest: a scan of the track, one gain from it, and the limiter idle behind.

## Holding a tone

[Published measurements](https://sautium.net/hqplayer/atlas/method/) of one player's limiter (CC BY 4.0) play a tone at a quarter of the source rate, 3.01 dB over between the samples, then 4 s of silence and one single sample. The tone and the sample both come out 3.01 dB lower. So the reduction lasts at least 4 s. How much longer is not known.

`limiter-steady` keeps the lowest gain of each block of 0.1 s and applies the lowest of the present block and the 41 before it. Every reduction therefore holds for 4.1 to 4.2 s from the last step that needed it. A single higher sample at the start of a tone sets the gain for that time and then drops out, and the rest of the tone still holds its own.

| | Tone, from 44.1 / 88.2 kHz | Single sample after 4 s |
| --- | --- | --- |
| published | −3.01 dB | −3.01 dB |
| `limiter-steady`, ends faded over 10 ms | −3.01 | −3.01 |
| `limiter-steady`, hard start and stop | −3.15 / −3.21 | −3.15 / −3.21 |
| `limiter-patient`, hard start and stop | −3.11 / −3.11 | −0.11 / −0.12 |
| `limiter-quick`, hard start and stop | −3.01 | 0.00 |

A tone that starts and stops at once makes a steep filter overshoot at both ends, 0.14 dB at 16 times and 0.20 dB at 8 times the rate. `limiter-steady` holds that too. `limiter-patient` renews its hold with every peak within 0.1 dB of the reduction, so a lasting tone gets a constant gain, but after such a start one that is 0.1 dB lower than the tone needs.

## Three proofs

**No smooth curve can leave everything below 0 dB alone.** Let y(x) be a fixed transfer curve with y = x up to 1. Its slope from the left at 1 is 1. If y may not pass 1, its slope from the right is at most 0. So there is a corner. A "soft knee" is therefore either a curve that also bends music below full scale, or, as in all
limiters here, softness in **time**.

**Patient limiter.** Steps k; o(k) = dB over in step k. h(k) = max of o over the last n + 3 steps. d(k) ≥ h(k) always. m(k) = weighted mean of the last n values of d, weights positive with sum 1. The gain of a sample in step k is a B-spline mean of four neighbouring values of 10^(−m/20). The delay is n + 3 steps, so all
d that enter have step k in their window: each is ≥ o(k). Means of such numbers are ≥ o(k) in dB, and a mean of gains each low enough is low enough. An independent slow calculation in 80-bit arithmetic, without the final clamp, peaks at 1.000000000000000.

**Quick limiter.** Steps i of 1 ms, peak p(i), needed gain g(i) = 1/q(i) with

    w = min(1/8, max(0, p(i+1) − 1))
    q = max(1, p(i)) + max(0, w − |p(i) − 1|)² / (4w)

The knee is as wide as the **next** step's over, so without a coming over there is none, and for a steady peak q = p exactly. At most it adds 1/32 (0.27 dB). Each spline point is at most the lowest needed gain of four steps, so all four points under step i are ≤ g(i). A trap on the way: holding only the lowest gain seen
so far misses a smaller peak that arrives during the return. `tests/quick.rs`, `four_knots_protect_a_peak_during_release`, holds that case.

The hold is the lowest gain needed in the last 41 steps, looked up anew at each. Starting a clock at the lowest gain is not enough: the crests of a tone of 31 Hz differ by a millionth from one to the next, a slightly lower crest does not restart the clock, and after 40 ms the gain would begin to return between the crests. With the lookup the error of tones from 20 Hz to 20 kHz, 1 and 12 dB over, is −174 dB or lower.

Release: s + (1 − s) t²(3 − 2t) over 160 steps, from the last gain s that was needed. The hold of 40 ms is longer than the 25 ms between the crests of a 20 Hz tone.

## The volume ramp

[`ramp_study.py`](../../host/engine/crates/dsp-level/design/ramp_study.py). A gain change of a tone puts energy on other frequencies: at distance v from the tone (g1 − g0) K(vT) / (2πv), K the spectrum of the slope, T the length. Loudest auditory band against the threshold in quiet, full scale = 110 dB SPL, full mute, worst of six tones from 30 Hz to 4 kHz:

| Shape | 5 ms | 10 | 20 | 50 | 100 | 200 |
| --- | --- | --- | --- | --- | --- | --- |
| straight line | 68 | 62 | 54 | 46 | 41 | 35 |
| raised cosine | 69 | 66 | 54 | 35 | 22 | 10 |
| degree 5 | 69 | 67 | 58 | 32 | 13 | −5 |
| **degree 9** | 70 | 68 | 62 | 39 | **5** | −26 |

- Under 50 ms a softer shape measures the same as a straight line or higher; for bass the length sets the figure. For the 5 ms way down of the limiter the shape matters only from 1 kHz up.
- What any curve could do, and one that needs 80 ms: [quiet changes](quiet-changes.md#the-bound).
- A step of 1 dB in 100 ms is 14 dB **below** the threshold.
- Ramps run through zero in linear gain, so mute and polarity need no special case.
- One curve aimed anew at every command would be cheaper than eight overlapping ones, but can overshoot.
- Our own measurement on the running code, by a different method (spectrum of 0.5 s around the change, full scale 100 dB SPL, bands more than 2.5 ERB from the tone), worst band against the threshold:

| Tone | `Volume`, 100 ms | `Fader`, 10 ms | straight line, 30 ms | jump |
| --- | --- | --- | --- | --- |
| 40 Hz | −21 | +44 | +25 | +58 |
| 100 Hz | −19 | +49 | +33 | +58 |
| 300 Hz | −22 | +51 | +33 | +61 |
| 1 kHz | −39 | +15 | +25 | +61 |
| 4 kHz | −58 | −8 | +15 | +60 |

## The guard for DSD

[`sacd_study.py`](../../host/engine/crates/dsp-level/design/sacd_study.py). The SACD book limits peaks to 20/28 of full modulation and a slow average (peak hold with 258 ms decay, then a 64 ms low-pass) to +1.51 dB. Bursts of 1 ms to 2 s, 6 and 20 dB too loud:

| Grace | 5 ms | 10 | **20** | 30 | 50 |
| --- | --- | --- | --- | --- | --- |
| highest average, dB | 0.56 | 0.97 | **1.26** | 1.37 | 1.60 (too much) |

- The often quoted "+3.15 dB" for the SACD peak limit is 20/28 = +3.10 dB in the book.
- The rule counts bits of the finished stream, the modulator's noise included. No limiter in front can promise it, therefore `sacd::DsdWindows`.
- Many published modulators are not stable at 71 % modulation. Ask the modulator's page before you use `MODULATOR_WITH_PEAKS`.

## Peaks and filters

[`peak_by_filter.py`](../../host/engine/crates/dsp-level/design/peak_by_filter.py): peak of the same track after 8 times upsampling, dB against ideal interpolation:

| Filter | Pop | Dance | Rock | Electronica | Acoustic | Hardly touched |
| --- | --- | --- | --- | --- | --- | --- |
| 20.0 to 22.05 kHz | +0.23 | −0.81 | +0.32 | 0.00 | +0.14 | −0.08 |
| 21.0 to 22.05 kHz | +0.26 | −0.60 | +0.21 | 0.00 | +0.22 | −0.09 |
| 21.8 to 22.05 kHz | −0.01 | −0.19 | +0.07 | 0.00 | +0.05 | −0.07 |
| 20.0 to 24.1 kHz | −0.05 | −0.50 | +0.16 | 0.00 | +0.10 | −0.11 |
| our scanner | −0.04 | −0.41 | +0.12 | 0.00 | +0.10 | −0.08 |

They differ only above 20 kHz. The real filters read at most 0.30 dB above the scanner: that is the margin of `Peak::True`. Synthetic masters have more content up to 22 kHz than most music; three real tracks agreed within 0.04 dB in an earlier study.

## Fixed volumes

A tone at a quarter of the sample rate, sampled at ±1, peaks at √2: 3.0103 dB. At exactly −3 dB it is still 0.0103 dB over, enough for the counter. We add 0.042 dB for what can hide between the samples of a 16 times oversampled output, −3.052 dB in all. We also tried
exactly 1/√2, and found that the rounded 1/√2 times the rounded √2 gives 1.0000000000000002; the reciprocal of the stored √2 gives exactly 1.

−6.06 dB covers the whole library measured (worst +4.83 dB) but not the worst of a survey of 107,000 tracks (+7.72 dB). By genre, 99 of 100 tracks stay below +0.8 dB (classical) to +4.2 dB (electronica).

## Loudness

- **The filter at other rates.** The standard prints coefficients for 48 kHz only. We tried two ways: rebuilding the analogue filter behind them with the method of [libebur128](https://github.com/jiixyj/libebur128) (0.049 dB off the printed curve at 768 kHz, 0.04 dB on pink noise), and moving the printed filter (0.017 and 0.004 dB). We kept the second.
- EBU Tech 3341 cases 1 to 6 pass within 0.1 LU at 44.1, 48 and 96 kHz (3 to 5 at 44.1 only, 6 at 48), cases 15 to 19 within 0.01 dB. Cases 7 to 14 (real programmes and short-term meters) and 20 to 23 were not run.
- An album is its tracks end to end, not the mean of their figures.
- A stereo scan runs at 55 to 90 times real time.

## Cost

`cargo run --release --example level -- speed`, one core of an i9-12900K shared with others, ns per sample and channel:

| Rate | `Volume` still, moving | `Fader` moving | patient idle, busy | patient, separate | quick or steady | basic `limiter` |
| --- | --- | --- | --- | --- | --- | --- |
| 44.1 kHz | 0.2, 1.3 | 0.4 | 11, 17 | 14, 25 | 1.6, 2.1 | 3.9, 5.0 |
| 192 kHz | 0.2, 4.6 | 0.8 | 3.5, 4.8 | 4.5, 6.5 | 1.2, 1.9 | 4.0, 5.1 |
| 705.6 kHz | 0.2, 5.1 | 1.4 | 1.5, 1.7 | 1.7, 2.0 | 1.1, 1.8 | 3.9, 5.0 |
| 22.6 MHz | 0.6, 6.7 | 1.5 | 1.4, 1.4 | 1.6, 1.8 | 1.4, 1.9 | 4.1, 5.1 |
| 98.3 MHz | 0.7, 4.1 | 0.8 | 1.8, 2.1 | 2.1, 1.8 | 1.3, 2.3 | 4.2, 6.1 |

Lowest of three runs. The patient limiter with one gain works that gain out once for both channels, so it is cheaper per channel. It updates the control path once per step, about 45,000 to 90,000 steps a second, so its share of a core hardly depends on the rate until the MHz range: 0.05 to 0.14 % per channel. Memory is the delay line: 29 kB per channel at 705.6 kHz, 4 MB at 98.3 MHz.

## What the safety tests found

Written last, they found four gaps, now closed: a ceiling that is not a number switched the limiter's last stop off; `LinkedLimiter` left a channel too many, or the longer end of one, untouched and unlimited; `Volume` made infinity of 1e308 times 3; and a tag of +100 dB was believed. The limit of 12 dB for turning a track up is our choice:
it brings music at −30 LUFS to −18.

## Incomplete tags

A file may hold an album peak and only a track gain. Loudness and peak are therefore looked up separately, preferred record first. With the volume at −3 dB, an album peak of 1 and a track gain of −2 dB, album mode gives −5 dB. With a true peak of +6 dB the guard wins at −6.3 dB. Negative extra room counts as zero.

An infinite requested boost must not end at the +12 dB cap, so finiteness is checked first, also on the peak allowance. An end of a range that is no number is dangerous too: floating-point min and max both select the other end, so a damaged lower limit with 0 dB above would give full scale. Both ends are kept, swapped only on an ordered comparison, and a broken range gives silence. A missing knob reading with two sound limits still selects the lower one.

## Analysis boundaries

A parabola through three samples needs a following one, so it cannot see a peak in the last sample. Every absolute value counts, including the last one and the flush: the sequence 0, 0.1, 1 passed through unchanged has a peak of 1. Parabolas are fitted only on the built-in eightfold grid, where the input samples themselves set a lower bound even with rounding in the interpolator. A real chain may attenuate or delay them.

As in the [library scan](source-care-notes.md#safety), values above 10⁶ in magnitude (+120 dBFS), infinities and missing numbers are read as silence. Even one largest finite double overflows when squared. Each channel accumulates in time order to a 100 ms boundary (nearest whole sample, at least one), then the weighted powers are added in channel order. A stereo half-second in one block or in single samples gives identical numbers at the ten PCM rates from 44.1 to 768 kHz.

## Missing lanes

Every channel shares the write position. If a lane is omitted for two turns of the delay line, unwritten positions would play a second time, so zeros are written there. Events are counted on the first crossing of a step, while the preceding quiet time is known. The running peak can cross only once, including when input stops before the end of the step.

## Constant windows

The maximum survives a shift unless we remove a sample equal to it and the new sample is smaller. Only then it is searched again. When the number of successive equal reductions reaches the weight count, all subsequent equal reductions give exactly the same dot product and gain. Both are kept until a change, and clearing the deepest reading still works. At zero reduction the release formula with no further demand is nonpositive before the zero floor. Its exponential is skipped. These shortcuts save the most work on silence and long steady overs.

## Open

- One gain for both channels in the quick, the steady and the basic limiter. The engine works on left and right on two cores; for `limiter-patient` they meet once per block (`LinkedProcess`), so the others could do the same.
- Other people's limiters: knee, look-ahead, hold and what one count of the counter means are not published for the commercial players we know of.
- US 5,579,404, "Digital audio limiter" (Fielder and others, Dolby, 1996), up-samples the control path of a limiter. It ran out in 2013. We know of no other patent on what is done here.
