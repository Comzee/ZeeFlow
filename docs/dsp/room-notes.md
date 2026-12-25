# Room: notes

How [room.md](room.md) decides, with all tables and what was dropped. Nobody has listened; all figures come from models. Scripts are in [`host/engine/crates/dsp-room/design`](../../host/engine/crates/dsp-room/design); the commands stand with the tables, each takes under two minutes. They need numpy and scipy, and make their rooms once, into `/var/tmp/zf-rooms`.

## The test rooms

[`rooms.py`](../../host/engine/crates/dsp-room/design/rooms.py). 3.0 to 5.5 m wide, 3.8 to 7.5 m long, 2.3 to 2.9 m high. Two loudspeakers with a true lower end (28 to 55 Hz, closed or ported), the walls' losses drawn for each wall, noise of a house 45 to 60 dB below the sweep and rising towards the bass.

- **Plain rooms:** the sum of all resonances to 900 Hz, each with its own decay.
- **L-shaped rooms:** the resonances of the plan by finite differences, times those of the height. Left and right are not alike there, and the resonances are not where a formula puts them.
- **Mirror rooms** (`trials.py images`): three million mirrored loudspeakers and no resonance written down anywhere, to see that the tool does not only undo our own formula.

Checked against each other ([`check_rooms.py`](../../host/engine/crates/dsp-room/design/check_rooms.py)): resonances against mirrors 0.54 dB in the median, 1.9 dB for nine in ten; the L-shaped solver, on a plain room, against the formula 0.37 dB in the median, 2.5 dB for nine in ten, its frequencies within 0.22 %.

Measured are 6 places as the [room page](../correction/room.md#4-measure-in-several-places) asks, up to 25 cm from the seat and off by 1.5 cm. **Judged are 40 others**, at random within 30 cm to the sides, front and back, and 15 cm up and down, without noise. The tool sees WAV files only and is judged by the text it writes.

The weights were chosen on rooms 1 to 6 (plain) and 201 to 204 (L-shaped). Rooms 101 to 108 and 205 to 208 were used for the figures only. That is not fully blind: they were judged several times while faults were mended, but no weight was chosen by them.

## The rulers

[`judge.py`](../../host/engine/crates/dsp-room/design/judge.py). One ruler is not enough; each of these caught something that the others did not show.

| In the tables | What it is | What it caught |
| --- | --- | --- |
| `d3` | rms deviation in third octaves, 20 to 250 Hz, one loudspeaker, mean of the places. The level is tied to 300 to 480 Hz | |
| `own d3` | the same at the level that fits best, as if the volume were turned | who lowers all the bass to make it look even |
| `d3w` | the worst of 40 places | |
| `d3LR`, `d3LRw` | the same music in both | a correction of each side alone can make both together worse |
| `fine`, `peak` | twelfths of an octave: rms, highest | |
| `ring` | until a tone that stopped is 30 dB **under the wanted level**, three longest resonances | |
| `T30` | until it has fallen by 30 dB from where it began | a mere cut makes `ring` shorter, not this |
| `L-R` | difference of the two filters from 150 to 300 Hz, level and phase | the voice in the middle would move |
| `hole` | how far a filter pushes a note under the wanted level at the best served place | cuts of 30 dB where a third of an octave looks fine |

**Below the loudspeaker's end** any level between its own curve and the wanted level counts as right: the room lifts the lowest notes, and that is bass for nothing. Without this rule a method was punished for leaving it.

## The bound, and the table of ideas

Rooms 1 to 6, then 201 to 204 (`python3 robust.py '{"name": dict(option=value)}' shoebox 1 2 3 4 5 6`, the prototype; the options stand in `DEF`):

| | d3 | d3LR | fine | T30 | ring | L-R | hole |
| --- | --- | --- | --- | --- | --- | --- | --- |
| nothing | 5.42 / 4.74 | 5.94 / 4.33 | 6.84 / 5.63 | 0.53 / 0.44 | 0.68 / 0.48 | 0 | 0 |
| bound: free curve, **told the unseen places**, +3 dB | 2.46 / 1.74 | 2.69 / 2.30 | 4.16 / 3.15 | 0.40 / 0.38 | 0.55 / 0.47 | 2.3 / 4.3 | 0.3 / 0.0 |
| person, level through the middle | 3.70 / 2.71 | 3.96 / 2.65 | 5.69 / 4.35 | 0.47 / 0.41 | 0.56 / 0.44 | 0.4 / 0.9 | 2.1 / 1.4 |
| person, level of the mids | 3.45 / 2.39 | 3.59 / 2.90 | 5.71 / 4.33 | 0.46 / 0.41 | 0.53 / 0.42 | 0.9 / 1.8 | 4.4 / 4.6 |
| **as chosen** | **2.88 / 2.12** | **2.75 / 1.87** | **5.31 / 4.22** | **0.38 / 0.33** | **0.44 / 0.34** | **0.3 / 0.5** | **4.1 / 4.2** |
| cuts without a limit | 2.85 / 2.05 | 2.65 / 1.84 | 5.60 / 4.40 | 0.38 / 0.34 | 0.43 / 0.34 | 0.4 / 0.4 | 7.8 / 7.1 |
| without the sum of both | 2.76 / 2.02 | 3.06 / 2.62 | 5.26 / 4.15 | 0.37 / 0.33 | 0.42 / 0.33 | 0.3 / 0.6 | 3.4 / 3.6 |
| without bands on resonances | 2.92 / 2.11 | 2.91 / 2.02 | 5.39 / 4.30 | 0.45 / 0.40 | 0.51 / 0.42 | 0.3 / 0.7 | 4.0 / 6.2 |
| and without the term for ringing | 2.82 / 2.08 | 2.76 / 1.88 | 5.34 / 4.32 | 0.50 / 0.43 | 0.56 / 0.44 | 0.4 / 0.5 | 3.7 / 6.1 |
| without the term for the image | 2.84 / 2.04 | 2.69 / 1.82 | 5.29 / 4.26 | 0.38 / 0.32 | 0.43 / 0.32 | 1.6 / 3.7 | 4.4 / 5.7 |
| a free curve from the measured places, 1/12 octave, +3 dB | 2.49 / 1.81 | 2.69 / 2.38 | 4.24 / 3.25 | 0.47 / 0.42 | 0.56 / 0.49 | 2.4 / 4.0 | 0.9 / 0.8 |
| places in between, made up from the measured | 2.89 / 2.09 | 2.78 / 1.88 | 5.28 / 4.30 | 0.38 / 0.34 | 0.43 / 0.34 | 0.3 / 0.5 | 2.7 / 5.2 |
| bass below 80 Hz shared by both loudspeakers | 2.92 / 1.94 | 2.76 / 1.86 | 5.35 / 3.79 | 0.38 / 0.35 | 0.43 / 0.35 | | |
| cuts only | 3.12 / 2.10 | 3.07 / 1.99 | 5.49 / 4.24 | 0.41 / 0.39 | 0.46 / 0.40 | 0.2 / 0.5 | 2.5 / 3.9 |
| boosts to 6 dB | 2.73 / 2.11 | 2.64 / 1.90 | 5.22 / 4.23 | 0.38 / 0.32 | 0.43 / 0.33 | 0.4 / 0.6 | 3.9 / 4.1 |
| 10 free bands instead of 6 | 2.83 / 2.07 | 2.68 / 1.82 | 5.28 / 4.18 | 0.38 / 0.32 | 0.43 / 0.32 | 0.5 / 0.5 | 4.2 / 3.9 |

What it says:

- **How far the places differ is the wall.** Even a curve told the truth leaves 2.5 dB for one loudspeaker: the 40 places are not alike, and one filter serves all of them.
- **A free curve comes near that bound in level**, 0.3 dB better than ours for one loudspeaker. It rings longer than ours by a tenth of a second or more, does nothing for both together, and gives left and right different filters where the ear finds direction. So bands on resonances were chosen, and the 0.3 dB are the price.
- **Both together is where most is to be gained.** Without that term one loudspeaker is 0.1 to 0.2 dB better and both are 0.2 to 0.9 dB worse (the rooms above, plain rooms 7 to 12, L-shaped 1 to 8). Most bass is in both.
- **Sharing the bass between the loudspeakers** (each plays part of the other's channel) brought nothing in plain rooms and up to 0.2 dB in L-shaped ones, cost up to 1.2 dB more level and twice the computing, and comes near a [patent](room.md#where-the-ideas-come-from). Dropped.
- **Made-up places** (drawn from what a sound field allows between two microphones) changed nothing with 3, 6 or 12 places. Dropped.

Also tried and dropped: many starts of the search (in three rooms the best of 12 was 0.2, 0.0 and 0.1 dB better at the unseen places, for one loudspeaker); a heavier weight for ringing without tied bands (it learned to lower all the bass); a level that the search may choose (the same); boosts below the loudspeaker's end.

## The tool

12 rooms for the figures only, 6 places, the loudspeaker's end told (`python3 try_tool.py ../../../target/release/zeeflow-host shoebox 101 102 103 104 105 106 107 108 low=told each=yes`, then `l 205 206 207 208 low=told each=yes`; the program may be built with `ZF_SENDER_ALLOW_FAKE=1`, since nothing plays):

| Plain / L-shaped | own d3 | own LR | d3 | d3w | d3LR | d3LRw | fine | peak | T30 | ring | hole |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nothing | 3.98 / 4.12 | 4.37 / 3.84 | 4.67 / 4.40 | 6.05 / 5.51 | 5.08 / 4.24 | 6.07 / 5.29 | 6.43 / 5.81 | 13.0 / 13.2 | 0.47 / 0.49 | 0.55 / 0.57 | 0 |
| person, middle | 2.49 / 2.84 | 2.95 / 3.16 | 3.59 / 3.12 | 5.30 / 4.59 | 3.93 / 3.59 | 5.26 / 4.92 | 5.78 / 5.00 | 5.1 / 6.8 | 0.45 / 0.46 | 0.49 / 0.50 | 1.8 / 1.8 |
| person, mids | 2.60 / 2.92 | 3.03 / 3.12 | 3.31 / 3.26 | 5.07 / 4.70 | 3.64 / 3.67 | 4.90 / 4.88 | 5.67 / 5.33 | 4.7 / 5.4 | 0.44 / 0.45 | 0.48 / 0.49 | 3.2 / 6.6 |
| **the tool** | 2.41 / 2.55 | 2.41 / 2.24 | 2.88 / 2.76 | 4.69 / 4.17 | 2.77 / 2.68 | 4.22 / 3.83 | 5.33 / 4.94 | 5.3 / 5.8 | 0.39 / 0.36 | 0.42 / 0.40 | 2.7 / 2.8 |

**Do not read this as better than work by hand.** These rooms come from the same formulas the tool was built with. In [seven rooms from a wave solver](room.md#what-it-brings), with furniture, the tool and the cuts by hand were equally even, for one loudspeaker and for both; the hand's peaks were lower and its notes ended sooner, and it took more bass away. That trial was made apart from this repo's scripts, with its own version of the hand's work. In our own rooms, too, one loudspeaker gains only 0.1 to 0.3 dB on the person with the level that fits best (`own d3`).

**Other cases** (`python3 trials.py PROGRAM CASE KIND SEED...`; four plain rooms 101, 102, 103, 105, or three L-shaped 205 to 207). Person, level through the middle / tool:

| Case | d3 | d3LR | ring | better in |
| --- | --- | --- | --- | --- |
| end not told, 8 plain | 3.59 / 2.84 | 3.93 / 2.74 | 0.49 / 0.43 | 8 of 8 |
| end not told, 4 L-shaped | 3.12 / 2.71 | 3.59 / 2.74 | 0.50 / 0.40 | 3 of 4 |
| 3 places (rooms 101 to 104) | 4.15 / 3.37 | 4.54 / 3.54 | 0.55 / 0.47 | 3 of 4 |
| 12 places (the same rooms) | 4.18 / 3.30 | 4.62 / 3.49 | 0.54 / 0.49 | 3 of 4 |
| air 4 °C warmer afterwards | 3.71 / 3.03 | 4.06 / 3.00 | 0.51 / 0.45 | 3 of 4 |
| one place with left and right exchanged | 3.87 / 3.11 | 4.16 / 3.00 | 0.50 / 0.46 | 3 of 4 |
| one place from another room | 3.76 / 3.00 | 4.10 / 3.05 | 0.55 / 0.44 | 4 of 4 |
| 20 dB more rumble, L-shaped | 3.09 / 2.62 | 3.12 / 2.35 | 0.50 / 0.37 | 3 of 3 |
| judged twice as far from the seat, L-shaped | 3.45 / 2.99 | 3.32 / 2.31 | 0.53 / 0.39 | 3 of 3 |
| `boost=0`, plain | 3.75 / 3.38 | 4.11 / 3.36 | 0.51 / 0.46 | 4 of 4 |
| mirror rooms 1 to 3 | 3.76 / 2.99 | 3.98 / 3.42 | 0.41 / 0.33 | 3 of 3 |
| mirror rooms 4 to 6 | 4.55 / 3.82 | 4.47 / 3.84 | 0.43 / 0.39 | 3 of 3 |

"Better in" counts rooms by `d3`; by `ring` it is 5 of the 6 mirror rooms. More than six places brought nothing for one seat.

## What is heard

We made no listening test. What the limits rest on:

- **Level.** The [survey](../research/dsp/05-psychoacoustics-audibility/temporal-resolution-and-masking.md) quotes 0.7 dB as the smallest change of a single level that is told apart in one laboratory setting. We take 1 dB in a third of an octave.
- **Ringing.** Published limits for the decay of single resonances (M. Avis, B. Fazenda, W. Davies, JAES 2007; B. Fazenda and others, 2015) say, **from memory and not looked up:** the lower the note, the longer it may ring; the time for 60 dB that is just noticed is near a second at 32 Hz and some 0.2 to 0.3 s above 100 Hz. From that comes only the *slope* of our goal: 0.25 s until 30 dB under the wanted level at 63 Hz, times (63/f)^0.8, between 0.15 and 0.45 s. The three longest resonances end at 0.41 s on average, so they are still above that goal: shorter, not gone.
- **A target.** Listeners in the blind test of the survey liked smooth bass that reaches far down, not flat bass; it gives no figure to copy. So the start is flat and `bass=` is there.

## Finding the resonances

A room rings at the same frequencies and dies away as fast at every place, whichever loudspeaker plays; only the strengths differ. So one set of poles is looked for in all responses together. The spectrum is cut into pieces of 24 Hz; each becomes 24 complex samples over one second, and ESPRIT finds up to six poles in all of them at once. Poles that two neighbouring pieces show are kept once. Their strengths in each response follow by least squares.

Against the truth (`poles.py shoebox 1 2 3 4 5 6`): of the strongest resonances of each room between a third and all are found within 1/s in frequency and damping together (0.16 Hz), two thirds on average. Missed are mostly those that have a neighbour within a few hertz, where one pole is found for both, and those above 130 Hz. A band on such a pole still shortens what rings there, but does not take it out.

**The band on a resonance.** A `peak` band with a cut has the zeros s² + sA/Q + 1 and the poles s² + s/(AQ) + 1, A = 10^(g/40). Let the zeros lie on the pole of the room: Q = A·Q_room. Then the old ringing is gone from the filtered sound, at every place, and the band's own takes its place, quicker by the factor 10^(−g/20). So the search has one freedom for it, the gain. A cut of 0.5 dB "takes out" the resonance too, and puts one back that lasts nearly as long: bands under 1 dB are thrown away. For a while the report took the wrong side of this and promised 0.1 s where 0.29 was true. Now it measures the filtered responses.

**The filter beside the resonance.** Any filter G changes the ringing of a pole s, at all places alike, by |G(s)|, its value at the complex frequency of the pole. That is how free bands count towards ringing, too.

## The target and its weights

One number adds squares of decibels, for left, right and both (weight 1.4), at each place: distance from the wanted level in third octaves, 0.4 of that in twelfths (0.8 of it below the level, nothing under −12 dB: no filter fills that), the time over the goal for each resonance, and small terms for modest filters. The worst places get more weight in three steps. It is a sum of squares of smooth functions, so Levenberg and Marquardt's method finds the lowest point in 1 to 4 s; bands are added one by one where slope and bend say they help most. The slopes are exact (`python3 robust.py derivatives`: 2·10⁻⁹; in the program `slopes_agree_with_small_steps`).

**The level** is tied to that at 300 to 480 Hz, which stays as it is. A search that may choose the level lowers all the bass by 7 dB, and calls that even.

## Boosts

Where *every* place lacks level, and by as much as the best served one lacks. Not below 40 Hz or 1.2 times the loudspeaker's end, never narrower than Q 3, 3 dB at most for all bands together: in the search the limit is soft and stands on a grid, in the file it is hard and holds between its points (tested at 44.1 and 96 kHz, with every setting at its end). A limit for single bands is not enough: three of 3 dB once added up to 9.

## Holes

Where left and right cancel, the search found that both together get better when one of them is silent. It cut 30 dB from 62 to 66 Hz in one loudspeaker, in which nothing was too loud. Third octaves did not show it. Now a cut goes no deeper than brings the loudest place to the wanted level, neighbouring points of the grid included. That costs 0.03 to 0.1 dB of evenness and takes the deepest hole from 7.5 to 4 dB on average, as deep as those of cuts made by hand. `no_cut_digs_a_hole` holds it there.

## The image

Above some 150 Hz the ear takes the direction from what arrives first, and any difference of the two filters changes that. So their difference counts, in level and in phase, from 100 Hz on and fully from 200. It costs 0.04 to 0.08 dB and takes the difference from 1.6 or 3.7 to 0.3 or 0.5 dB. Below it left and right are free: there both together matter more, and the ear is poor at direction.

**What can both do that one cannot?** Only where they are driven together. A hollow of one loudspeaker stays; the sum of both can be made even by the choice of cuts, by 0.2 to 0.9 dB more than when each is treated alone.

## Above the bass

`how_far_up.py`: levels at the unseen places, corrected from the measured ones:

| Hz | 50 | 99 | 157 | 250 | 315 | 397 |
| --- | --- | --- | --- | --- | --- | --- |
| before, dB | 6.7 | 5.8 | 5.1 | 3.7 | 4.3 | 4.4 |
| after | 3.4 | 3.9 | 3.1 | 2.2 | 2.4 | 2.2 |

So a steady tone still gets more even at 400 Hz: the limit of 285 Hz does not come from the places. It comes from hearing. Above 200 to 300 Hz the ear parts the direct sound from the reflections and a microphone does not; a curve of both together is no guide to what a loudspeaker does wrong ([survey, 1b](../research/dsp/11-level-headroom-eq-convolution/convolution-and-correction.md#1b-what-to-correct-and-what-to-leave-alone-a-b)). `high=300` is the most.

**The direct sound** from 1 to 8 kHz is measured apart: the first 3 ms, faded out by 6, before most reflections. The report tells its slope. In a computer trial with reflections from 5 ms on, a known slope was read within 0.15 dB per octave. It is turned only with `tilt=yes`, by one shelf (2.83 kHz, Q 0.4; 1 dB turns the line by 0.215 dB per octave), 3 dB at most, within `boost` together with the bands, only if all places agree on its sign, and not when nothing else is corrected. It stays off because a microphone pointed elsewhere shows the same slope, and because the survey asks for data made without a room. Below 1 kHz three milliseconds are too short to tell.

## The test file

10 Hz to 19 kHz in 12 s, −12 dBFS, twice: 1 kHz is reached after 7.3 s, three seconds after each sweep hold the ringing. Two chirps from the left loudspeaker, 0.8 to 6 kHz, 31.5 s apart, tell where the file begins and how the clocks differ: without that the right side would be off by up to 3 ms for a clock that is 0.02 % wrong. The sweep it is divided by is made at the recorder's clock; otherwise the treble comes out up to a millisecond late.

- **The law of the sweep is the same at every rate**, so 48 kHz played and 44.1 recorded fit. At first the top went with the rate, and they did not.
- **The chirps are looked for as a pair.** A slammed door can look more like a chirp than the chirp does, but no two noises come 31.5 s apart within 0.2 %.
- Against perfect responses: levels in twelfths of an octave from 25 to 280 Hz within 0.06 dB rms, with hiss 48 dB below the sweep's peak, a late start at each place and a clock 60 millionths off (`tests/recordings.rs`).

**The end of a response.** What comes after the ringing has sunk into the noise is cut off. The noise is taken from 2.2 to 2.9 s, so a room that rings audibly after 2 s would be cut short. For a time the search for the end met the pulse's own ripple at the end of the buffer and never cut anything; a test with a microphone's curve showed it, by 1 dB at 25 Hz.

## Wrong measurements

The limits come from `doubts.py`: 28 rooms, 168 right places, each spoiled in four ways. A right place lies 1.8 dB from the others in the median (third octaves, 31 to 315 Hz) and 4.6 at most. Left out is what lies over 7 dB away and over 2.5 times the median, or over 3.5 dB if exchanging left and right brings it under 0.6 of that. With three places the median says nothing, because an odd one drags the others with it: there the distance between the two others takes its place, and exchanged sides must also lie twice as far off as that (`doubts.py 3`: no right place blamed in 28 rooms; of 84 each, louder found 80 times, rumble 83, exchanged 5, another room 22).

| | Found |
| --- | --- |
| right places blamed | 0 of 28 rooms |
| 12 dB louder; rumble at +15 dB | 168 of 168 each |
| left and right exchanged | 72 of 168. Where it was missed, left and right differ by 2.5 dB only |
| from another room | 66 of 168 |

A lower limit would blame right places. If left and right are exchanged at **all** places nothing here can tell, and the correction can then be worse than none: 5.1 dB for one loudspeaker against 4.0 untreated in an L-shaped room, though 4.3 against 5.6 in a small one.

**Opposite polarity.** The first 2 ms of right and left are compared at each place, shifted by up to 1 ms. If they match upside down more than 1.5 times as well as upright at more than half of the places, the report warns; nothing is refused, for the correction still helped (3.3 dB against 4.0 and 4.5 against 5.6 in the same rooms). It needs the direct sound: a file that holds only the bass cannot tell, and then nothing is said.

Besides that: what one place alone shows 8 dB louder than all others is not believed there; what is less than 10 dB over the noise is not believed; a microphone's file with over 20 dB of error between 20 and 320 Hz is refused.

## When nothing is done

Each place is kept back once. If the corrections made without it bring less than 0.25 dB on average (left, right, and both 1.4 times), or make the worst place worse by over 1 dB, nothing is written but a setup that passes the music on. `refusals.py`, cases 1 5 9 13 17 of each:

| | Refused | At the unseen places it would be |
| --- | --- | --- |
| six places from six rooms | 4 of 5 | the fifth: 0.3 dB better, its worst place 0.4 dB worse |
| loudspeakers in the open, 0.7 dB of ripple | 5 of 5 | nothing to gain |
| a room corrected already | 3 of 5 | the other two rightly gained once more: 1.9 to 1.5 and 2.3 to 1.2 dB, worst place better too |
| mirror rooms | 0 of 5 | better by 0.3 to 1.1 dB in all five |

At first only one loudspeaker counted, and two mirror rooms were refused in which both together gained 0.7 dB.

## Where the loudspeakers end

Read from the curves (`low_end.py`) it is 0.73 times the truth in the median, 0.43 to 1.05 for eight in ten, because the room lifts the lowest octave. The curve that follows is right within 2.1 dB. For the evenness it did not matter. It matters for what is lifted, which is why the report asks for the data sheet.

## Peaks

`headroom.py`, 10 rooms: with the setup's trim no steady tone goes over full scale. Bass notes and drum strokes at full level, clipped, go 1.8 dB over on average and 3.3 at most (cuts by hand: 2.4 and 2.9). Music with the sign of the filter's own response at every moment goes 6 to 8 dB over, 9.3 at most (by hand 8, 8.9 at most). The host's test sends that music, with broken samples in it, through the setup and `limiter-patient`: nothing passes full scale.
