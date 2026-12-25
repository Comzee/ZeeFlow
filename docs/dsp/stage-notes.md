# A stage for headphones: notes

Derivations, measurements and dead ends behind [stage.md](stage.md). Scripts are in [`host/engine/crates/dsp-tone/design`](../../host/engine/crates/dsp-tone/design); each says how long it takes, none over two minutes. There are no recordings: the music is made ([`programme.py`](../../host/engine/crates/dsp-tone/design/programme.py)), with the spectrum and the peaks of loud masters, but without a singer, with few instruments and exact repeats.

## What two loudspeakers do

[`head.py`](../../host/engine/crates/dsp-tone/design/head.py), a rigid sphere of 8.75 cm, loudspeakers at 2 m and 30 degrees. Ruler: at 0 degrees and 16 kHz the surface has +5.99 dB (6.02 is right), at 20 Hz 0; a source at 100 m differs from a plane wave by 0.8 %. The target is the mean of six heads (8 to 9.5 cm, ears at 90 and 100 degrees).

The time between the ears is 380 µs in the bass and 260 to 290 in the treble. Our page on cross-feed compared its 264 µs in the bass with the treble value; in the bass the loudspeaker is at 380.

**Why not exactly like loudspeakers.** With an untouched middle, near + far = 1. If far / near is that of the loudspeakers, near alone is fixed, and so is the tone of a sound at the side: −3 to +7 dB, with 9.8 dB of gain for tones out of step. Something has to give.

## The yardstick

J = the sum over auditory bands (60 Hz to 16 kHz) of the squares of: level between the ears / 1 dB; time between the ears / twice the threshold of Klumpp and Eady (11 µs at 1 kHz, 75 at 90 Hz, nothing above 1.4 kHz); tone at the side / 1 dB, as the mean of two views, both ears added as pressure and as power. Hearing adds nearer to pressure in the bass and to power in the treble. The fit also weighs the time of the outline above 1.5 kHz (200 µs a step); J leaves it out, because the bound cannot count it. The chosen filter is 1.07 steps off there.

**The bound** ([`stage_bound.py`](../../host/engine/crates/dsp-tone/design/stage_bound.py)): at every frequency by itself the whole plane of H is searched, so nothing can be better; whether a filter can follow is not asked.

| Most gain for tones out of step | 0.5 dB | 1 | 1.5 | 2 | 3 | no limit |
| --- | --- | --- | --- | --- | --- | --- |
| J | 15.3 | 8.1 | 4.6 | 2.8 | 1.47 | 1.28 |

## The filter of the side

[`stage_fit.py`](../../host/engine/crates/dsp-tone/design/stage_fit.py), 3 dB at most unless said:

| Form | J |
| --- | --- |
| `crossfeed` / `middle=kept` | 172 / 210 |
| one section, no wait | 16.0 |
| two sections in a row, no wait | 12.5: the bass comes out louder at the *far* ear, −3.5 dB |
| two / three in a row, all with the same wait | 6.0 / 4.0 |
| one that looks ahead + one that does not, 1 / 2 / 3 dB | 8.2 / 3.2 / 2.2 |
| **one that looks ahead + two that do not** | **1.73**; another seed ends at 1.77 |

**Why the wait.** For a filter that only looks back, level and phase are tied together (Kramers and Kronig). The time between the ears in the bass needs a side that is 90 degrees ahead of the middle and small; the treble needs one that is in step. A causal filter of this size cannot turn from one to the other without bending what lies between. A wait for the whole of H is worse: then the treble has to undo it. So the wait is given to one section only, which is a low-pass and says little in the treble.

**The trade.** Time above 1.2 kHz: 85 µs at 2 kHz in place of 293. It goes on purpose: from there on the ear follows level and outline.

### At low rates

The sections of this crate have the level of their analog curve at every rate, not its phase. For one equaliser band that does not matter. Here two paths are added, and at 44.1 kHz the second came 0.09 samples late: 1.5 dB too much between the ears at 10 kHz. Both paths look ahead by up to a sample more than they need, and an all-pass takes the rest back.

| Off the design between the ears, dB | to 5 kHz | to 10 kHz | to 20 kHz |
| --- | --- | --- | --- |
| 44.1 kHz | 0.03 | 0.5 | 6 (20 dB in place of 14) |
| 48 kHz | 0.02 | 0.3 | 4.8 |
| 96 kHz | 0.00 | 0.03 | 0.4 |
| 192 kHz and up | 0.00 | 0.00 | 0.03 |

J at 44.1 kHz, out of the running program, is 2.04.

### Other heads

Level and time only, J, from [`stage_compare.py`](../../host/engine/crates/dsp-tone/design/stage_compare.py). Radius, place of the ears, angle of the loudspeakers:

| | 8 cm, 90°, 30° | 8.75 cm, 90°, 30° | 9.5 cm, 100°, 30° | 8.75 cm, 100°, 22° | 8.75 cm, 100°, 40° |
| --- | --- | --- | --- | --- | --- |
| `crossfeed` | 185 | 182 | 161 | 198 | 142 |
| `middle=kept` | 222 | 217 | 193 | 238 | 169 |
| **stage** | 1.8 | 1.6 | 2.7 | 4.5 | 13.5 |

## Time first

The filter of `speakers-30-timed` and `speakers-30-timed-room` ([`timed/stage.rs`](../../host/engine/crates/dsp-tone/src/timed/stage.rs)). The middle passes; the side goes through S = (1 − r) / (1 + r), where r is far ear over near ear for two distant loudspeakers and a sphere of 8.75 cm with ears at 90 degrees. Then the ears have the ratio r.

**The limit.** Near 1.7 kHz near and far are almost opposite, and an untouched middle asks for a side of +12 dB. The sum of both is therefore held to 6 dB. With |r| = exp(−u) and phase p it is (cosh u + 1) / (cosh u + cos p), squared; solved for u this gives the least change of level that keeps the time. [`timed_design.py`](../../host/engine/crates/dsp-tone/design/timed_design.py), against its own sphere:

| Near and far add up to, dB | Level between the ears off, dB rms, 100 Hz to 10 kHz | Time off, µs rms, 100 Hz to 1.4 kHz | A sound on one side, both ears, dB |
| --- | --- | --- | --- |
| no limit | 0 | 0.0 | −4.0 to +8.2 |
| 7 | 1.00 | 0.1 | −3.5 to +4.2 |
| **6** | 1.46 | 0.1 | −3.4 to +3.6 |
| 5 | 2.14 | 0.1 | −3.2 to +2.9 |

**The filter** looks 6 ms ahead and 6 ms back, and 0.4 % of the side's energy comes before the sound itself. From 20 to 24 kHz the channels go apart again, at lower rates up to half the rate. A steady 0.40 dB is taken off so that music with half of its power shared stays as loud.

**The room** is three low-passed echoes of the side, at other times for each ear, 30 dB below the direct sound where the ears differ. That amount is an engineering choice; what is the least that does anything needs listeners.

## The room

[`room_study.py`](../../host/engine/crates/dsp-tone/design/room_study.py). All set to move the level between the ears by 2 dB rms, in 20 ms steps, for a voice in the middle. Largest change of tone in an auditory band, medians of random patterns, dB:

| | Level of the echoes | At the worse ear | Both ears together | A sound on the left |
| --- | --- | --- | --- | --- |
| a room of 6 × 4.6 m, first and second reflections | −10.9 dB | 4.6 | 4.5 | 4.1 |
| own echoes for each ear | −4.7 | 1.9 | 1.3 | 1.0 |
| turned round, ahead of the stage | −6.5 | 1.4 | 1.0 | 1.0 |
| **turned round, behind the stage** | −9.5 | 1.0 | 0.4 | 0.9 |
| the same, searched for the least ([`room_design.py`](../../host/engine/crates/dsp-tone/design/room_design.py)) | −15.5 | 0.26 | 0.19 | 0.23 |

Out of the running program, with narrower bands and measured from 0 dB, the voice moves by 0.48 dB at one ear and 0.31 dB at both together, the same at every rate. A steady tone can move more at one ear: the five echoes add up to 0.37 at worst.

**Why behind the stage.** A sound anywhere between the sides reaches the ears as a and b. Behind the room: |a + E·b|² + |b − E·a|² = (|a|² + |b|²)(1 + |E|²) − 4·Im(E)·Im(a*·b). The last part is 0 when a and b are in step, as in the middle. At the sides they are not, and it stays: by the design formula a steady tone hard left moves by −2.2 to +2.0 dB at both ears together, most near 1 kHz. It changes sign every 60 Hz or so, so over an auditory band −0.3 to +0.5 dB are left.

Not tried: chains of all-passes that make the ears unlike each other. To be flat and still ring for milliseconds only they would need many, and each smears sharp sounds.

## The correction

A measurement = the headphone + the ear of the measuring head + this seating + noise + a level that says nothing. Each is taken as a random curve: so many dB, hanging together over so many octaves ([`headphone_fit.py`](../../host/engine/crates/dsp-tone/design/headphone_fit.py)). K, E, S their covariances, r heads, n files:

    headphone  =  K (K + E/r + S/n + noise + level)⁻¹ (measurement − target)

How much of a measured bump is followed (width at half its height):

| | 100 Hz | 1 kHz | 3 kHz | 5 kHz | 8.5 kHz | 12 kHz |
| --- | --- | --- | --- | --- | --- | --- |
| 0.3 octaves wide | 92 % | 93 % | 69 % | 50 % | 29 % | 25 % |
| 1.2 octaves wide | 91 % | 95 % | 85 % | 75 % | 60 % | 56 % |

No limit in frequency has to be set by hand.

**The limit on boosts** is 4 dB: 2.532 dB off the target at other ears against 2.521 with 12 dB, for 0.8 dB more level. Cut-off boosts are made up for by the level of the rest, not by the shape. 3 dB gives another 0.65 dB of level for 0.02 dB; 2 dB costs 0.07.

**The bound** ([`headphone_bound.py`](../../host/engine/crates/dsp-tone/design/headphone_bound.py)) is the best linear guess when the sizes are known exactly, learned from the invented population itself:

| dB rms at other ears | One file | Three seatings | Three heads | Ten heads |
| --- | --- | --- | --- | --- |
| the best there is | 2.445 | 2.421 | 2.344 | 2.287 |
| `headphone` | 2.501 | 2.477 | 2.389 | 2.317 |

The ears' own spread is 2.249, and 3.093 is no correction at all. So between nothing and the best lie 0.65 dB, and the choice of method decides 0.05 of it. Sizes assumed twice or half as large cost up to 0.13 dB.

**Against ten parametric filters**, fitted by our own code after AutoEq's published method, 120 headphones: 0.02 dB nearer, standard error 0.01. A tie. Populations unlike the assumed one, `headphone` / parametric / `correct`: ears that differ half as much 1.60 / 1.60 / 1.81; 1.6 times as much 3.69 / 3.75 / 4.15; leaks 2.5 times as large 2.64 / 2.69 / 2.98; headphones half as far from the target 2.45 / 2.54 / 2.87, where no correction at all has 2.48. **A good headphone gains next to nothing by a correction, and following its measurement closely makes it worse.**

The population is invented with other shapes than the kernels assume (steps, resonances with random centre, leaks as filters: [`ears.py`](../../host/engine/crates/dsp-tone/design/ears.py)), so the method is not judged by its own assumptions.

## The correction that keeps the level

`headphone-level-kept` ([`timed/fit.rs`](../../host/engine/crates/dsp-tone/src/timed/fit.rs)) makes the same kind of guess with sizes of its own: a broad and a middle part that belong to the headphone everywhere, a narrow one only up to 7 kHz, against ears that differ more and more from 2.3 kHz on. Then:

1. Boosts end at 4 dB and cuts at 10 dB, and the whole is moved until pink noise is as loud as before by the weighting of ITU-R BS.1770-5.
2. Up to ten bands follow that curve. Above 2 kHz a band has a Q of 3.4 at most, above 3.5 kHz 2.1, above 5.3 kHz 1.2, so a dip in the ear of the measuring head cannot become a narrow boost.
3. The guard behind it works in blocks of 1 ms. At both ends of a block the gain is no more than the block's own peak allows, so it holds in between as well.

[`level_kept_fit.py`](../../host/engine/crates/dsp-tone/design/level_kept_fit.py), 64 invented headphones, before the bands are fitted, 100 Hz to 10 kHz at other ears; 2.57 dB without correction:

| Most boost | 3 dB | **4 dB** | 5 dB | 6 dB |
| --- | --- | --- | --- | --- |
| one measurement | 1.56 | 1.53 | 1.52 | 1.52 |
| three | 1.39 | 1.35 | 1.34 | 1.33 |

These headphones and ears are invented in another way than those above, so the figures of the two tables do not compare. Side by side on a third set the two corrections differ by 0.02 dB, with an uncertainty of 0.025.

## On and off, equally loud

`alike.rs` is the loudness model of Moore and Glasberg without the spread between bands, for music with a typical spectrum and a side 6 to 16 dB under the middle. One ear in place of two is worth 7.4 dB in it; the full model has about 6. With curves that differ by tenths of a dB this does not matter; on hard-panned records it does. With the spread, moment by moment, on six tracks: [`stage_compare.py`](../../host/engine/crates/dsp-tone/design/stage_compare.py), table on [the page](stage.md#equally-loud).

On and off run side by side, so that a program can fade from one to the other in 10 ms (`AllChannels::set_headphones`). A tone of 50 Hz at −3 dBFS leaves −107 dBFS above 1 kHz at a switch.

## Never loud

- **The limiter behind everything** is what holds in every case; `tests/stage.rs` sends in noise, clipped tones, tones a quarter turn apart, broken numbers and, for each setup, the signal made of the signs of its own response, which no other signal exceeds.
- **Why the stage has no trim.** For full-scale tones a quarter turn apart it would take 3 dB off all music for something music does not do. `design/stage_compare.py`, growth of the true peak on six tracks: −0.4, −0.5, 0.0, −0.6, −2.2 and, with microphones apart, +0.6 dB. The cross-feed with a kept middle takes 0.9 dB off.
- **+24 dBFS** is the most a sample may have; more is damage. Without this rule one damaged sample would be a click at full scale and a gap behind it, for as long as the limiter needs to let go.
- `trim=peaks` counts every signal there can be, stage included, and then the limiter never acts. That takes 11 dB off, for signals that no music comes near: not worth it here.

## Speed

705.6 kHz, ns per sample and channel, old and new measured in turns on a busy machine (its load doubles all figures at times):

- **Sections side by side.** The side goes through up to eight small sections, one after the other. Each has to wait for its own last sample, some 12 cycles. With all of them in one loop the processor works on the others in that time; the sums are the same, bit for bit (`side_by_side_is_the_same_bit_for_bit`). Stage 17 to 21 → 13 to 15.
- **The correction no longer than it has to be.** The transform of `correct` gives 0.36 s of filter, most of it nothing. Left out is what comes after 99.7 % of the absolute sum: a third of the length, and the curve moves by 0.025 dB at most (for a usual headphone and one with a steep bass). Alone, without limiter:

| | 0.2 s blocks at most | 0.1 s | 0.05 s | 0.025 s |
| --- | --- | --- | --- | --- |
| 252,000 taps: ns / delay | 36 / 46 ms | 32 / 46 | 42 / 34 | 51 / 17 |
| 88,000 taps | 25 / 69 ms | **20 / 17** | 26 / 17 | 24 / 14 |

The delay follows the length of the filter; with other headphones it is up to 0.1 s.

## Dead ends

- A filter with the exact ratio of the loudspeakers and an untouched middle: 9.8 dB of gain, sides coloured by up to 7 dB.
- A flat side with the exact level: no time difference in the bass.
- Longer filters for H: the bound is 1.47 and three sections have 1.73. There is nothing left to win.
- A finer correction from the same single measurement: see the bound.
