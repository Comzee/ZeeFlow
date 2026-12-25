# Peaks moved above hearing: notes

What we found out beyond [overs.md](overs.md). Scripts are in [`host/engine/crates/dsp-overs/design`](../../host/engine/crates/dsp-overs/design); they build and run the crate itself through `examples/overs.rs`, and each takes less than two minutes, or five for all twelve tracks. Each says at its top how it is used.

## How little can be lost

The task: y = g·x + c with |y| ≤ 1, and nothing of c below W = 20 kHz. How large can the gain g be?

Such a c exists **exactly if** g·⟨x, h⟩ ≤ Σ|h| for every h that has nothing above W. (The c without anything below W and the h without anything above it are each other's annihilators; this is the theorem of Hahn and Banach.) So every h tells of a level that is necessary, and the worst of them all is enough. For an h that is nowhere negative the condition is about a **mean** of the music with the weights h: where the mean is over full scale, nothing helps but a lower level.

Which h that is nowhere negative sees the most? Its transform is an autocorrelation of something that fits into W, and by Fejér's theorem on such polynomials the least that a slow tone of frequency f can lose is π²/2 · (f/W)². The square of a cosine lobe's transform reaches that (Bohman's window). The limiter computes this mean for the peaks that come in and takes the necessary level at once.

`bound.py need`, at 352.8 kHz, dB:

| | Peak | Necessary | The limiter took: deepest, mean |
| --- | --- | --- | --- |
| Dance | 4.38 | 0.000 | 0.654, 0.601 |
| Bass drops | 3.71 | 0.000 | 0.860, 0.687 |
| Quiet, then a wall | 4.95 | 0.000 | 0.821, 0.257 |
| Brass | 1.83 | 0.000 | 0.068, 0.050 |
| The other eight | 0.2 to 2.3 | 0.000 | 0.003 to 0.043, 0.000 to 0.026 |

So the overs of a clipped master are never means: the best possible loss is 0 dB by this family of h, on all twelve tracks. (Other h, with both signs, could ask for more; the exact solver with unlimited work and ultrasound went down to 0.2 dB on "dance", and what is left there is its own room for rounding.) What keeps the limiter from 0 is the limit on ultrasound and on work.

`bound.py price`, "dance", first 6 s, with a hundred times the work allowed:

| Most ultrasound | 0 and −8 dBFS | −14 | **−17** | −20 | −23 | −26 | −32 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Level lost, dB | 0.18 | 0.28 | **0.55** | 0.82 | 1.19 | 1.51 | 2.23 |
| Distortion (NMR), dB | −32 | −31 | **−24** | −20 | −23 | −19 | −18 |

−17 is where the pulses are about as strong as the treble that the track itself has above 20.5 kHz in its worst moment (−12.7 dBFS). The Super Audio CD allows −20 dB of noise above hearing all the time.

**Hiding the error under the music**, below 20 kHz, does not do instead: on 2 s of "dance" the least audible error of that kind was still 10 dB over the threshold at full level, and 1 dB over it 2 dB down.

## The ruler

- **NMR** is the model of [`limiter_study.py`](../../host/engine/crates/dsp-level/design/limiter_study.py): frames of 46 ms, 99th percentile.
- **It has a fault.** Before measuring, that script cuts off everything below 20 Hz with a wall. Where the level of loud bass changes, the wall rings for a second, and softer frames that follow read the ringing as distortion. `limiter-patient` on "bass drops" reads +7.9 dB, audible; without the wall it is −15.1. `limiter-steady` on "hardly touched" reads −19 instead of −117.
- **fixed** is the same model without the wall, and with soft edges at 19 to 21 kHz. It is the column "Distortion" on [the page](overs.md). NMR stays in the tables, so that they can be compared with [level.md](level.md).
- **It looks at 99 of 100 moments.** A third model, with other tracks and no wall at 20 Hz, put the worst moment 17 dB over the threshold behind `limiter-patient` and 8 dB behind this limiter: [the page](overs.md#the-choices).
- **strict**: our second model. Frames of 12 ms, which see what comes before a loud moment; tones mask less than noise; steeper slopes; the threshold of hearing in quiet, with a full-scale sine at 100 dB SPL.
- **plain**: no model. Error against the music, octave by octave, the worst one.

352.8 kHz, seed 0, dB. Loss and movement are on [the page](overs.md#the-choices):

| Track | | clip | patient | steady | keep | **ultrasonic** |
| --- | --- | --- | --- | --- | --- | --- |
| Pop | NMR | −16 | −15 | −18 | −18 | **−44** |
| | fixed | −16 | −15 | −34 | −35 | **−53** |
| | strict | +1 | −17 | −109 | −115 | **−46** |
| | plain | −34 | −32 | −50 | −51 | **−68** |
| Dance | NMR | +4 | −9 | −10 | −11 | **−33** |
| | fixed | +4 | −11 | −21 | −28 | **−53** |
| | strict | +20 | −6 | −36 | −115 | **−41** |
| | plain | −16 | −28 | −38 | −45 | **−66** |
| Rock | NMR | −9 | −16 | −18 | −18 | **−53** |
| | fixed | −9 | −16 | −24 | −24 | **−53** |
| | strict | +10 | −15 | −113 | −117 | **−43** |
| | plain | −28 | −34 | −39 | −39 | **−67** |
| Bass drops | NMR | +10 | +8 | +8 | +8 | **−6** |
| | fixed | +10 | −15 | −17 | −25 | **−35** |
| | strict | +26 | −12 | −32 | −116 | **−36** |
| | plain | −9 | −31 | −33 | −43 | **−48** |
| Quiet, then a wall | NMR | +3 | +7 | +4 | +4 | **−9** |
| | fixed | +3 | −8 | −21 | −21 | **−41** |
| | strict | +19 | −7 | −102 | −102 | **−42** |
| | plain | −16 | −25 | −36 | −36 | **−55** |
| Applause | NMR | −21 | −7 | −8 | −8 | **−47** |
| | fixed | −31 | −19 | −41 | −46 | **−60** |
| | strict | −112 | −25 | −52 | −119 | **−65** |
| | plain | −45 | −37 | −57 | −63 | **−78** |
| One voice | NMR | +19 | −10 | −8 | −8 | **−30** |
| | fixed | +20 | −27 | −26 | −26 | **−43** |
| | strict | +13 | −23 | −35 | −35 | **−41** |
| | plain | +14 | −24 | −29 | −29 | **−42** |
| Square synths | NMR | −17 | −22 | −26 | −26 | **−55** |
| | fixed | −17 | −24 | −27 | −29 | **−54** |
| | strict | +6 | −20 | −21 | −33 | **−42** |
| | plain | −32 | −36 | −40 | −42 | **−67** |
| Brass | NMR | +3 | −14 | −12 | −12 | **−36** |
| | fixed | +2 | −17 | −18 | −18 | **−51** |
| | strict | +12 | −11 | −32 | −120 | **−40** |
| | plain | −7 | −31 | −31 | −31 | **−47** |

**Where the views disagree.** In the strict view `limiter-keep`, and on some tracks `limiter-steady`, leave less than the new one, by `fixed` only where hardly anything goes over, because for 99 of 100 short frames their gain does not move at all. The new one always has a little of something: leaks of the pulses at 19 to 20 kHz and tiny moves of the level. All of it is 36 dB or more below the threshold, 27 on the worst track of the other seeds. In the plain view the new one is lowest on every one of these tracks. On the three tracks not shown (electronica, acoustic, hardly touched) everything is below −27 dB in both views.

**The hard clip** on rare, small overs is as good as anything: −112 dB on applause in the strict view, −120 on the three tracks not shown. That agrees with [our earlier study](../research/dsp/11-level-headroom-eq-convolution/limiting-and-clipping.md) of 33 real masters. It is 1 to 26 dB over the threshold on the other eight.

## Other music, other rates

How often `limiter-ultrasonic` is no worse in distortion, level **and** movement than each older one, of twelve tracks; first by NMR, then by `fixed`. Errors below −100 dB count as none. "Seed" makes other music by the same recipes; the limiter was tuned on seed 0 with looks at 1 and 2:

| | patient | steady | keep |
| --- | --- | --- | --- |
| 352.8 kHz, seed 0 | 12, 12 | 12, 11 | 12, 10 |
| seed 1 | 12, 12 | 12, 11 | 12, 9 |
| seed 2 | 12, 12 | 12, 12 | 12, 10 |
| seed 3 | 12, 12 | 12, 12 | 12, 11 |
| seed 4 | 12, 12 | 12, 11 | 12, 9 |
| 88.2 kHz, seeds 0 and 1 | 12, 12 | 12, 11 | 12, 9 |
| 176.4 kHz, seeds 0 and 5 | 12, 12 | 12, 11 | 12, 9 to 10 |
| 705.6 kHz, seed 0 | 10, 10 | 12, 11 | 12, 10 |
| 352.8 kHz, bass +6 dB, seed 0 | 9, 8 | 7, 5 | 6, 4 |
| 44.1 kHz, bass +6 dB, seed 0 | 0, 0 | 1, 1 | 1, 1 |

- **Where `fixed` puts `limiter-steady` or `limiter-keep` first**, it is nearly always on a track that hardly goes over: their gain does not move in 99 of 100 frames, so nothing is left, −65 to −120 dB, and the new one reads −37 to −95. By the model all of these are far below the threshold.
- **The worst reading of the new one** (99 of 100 moments) over all these tables without a boost: −24 dB by `fixed` ("bass drops", 88.2 kHz), −27 by `strict` (the same, seed 2). The most level it lost: 0.8 dB from 176.4 kHz up, 1.0 dB at 88.2. The most movement: 0.4 dB, and 0.5 at 88.2.
- **705.6 kHz**: the two misses are among the three tracks that hardly go over, by less than 0.01 dB of level.
- **Bass +6 dB**: against `limiter-patient` it misses by 0.01 to 0.16 dB of level, and on brass by 0.3 dB of distortion. `limiter-steady` and `limiter-keep` drop to the level of the loudest peak at once and stay there. The new one goes down in steps as larger waves come, and loses 0.1 to 1.3 dB less level.
- **44.1 kHz**: no room for pulses. The longer hold gives 2 to 14 dB less distortion than `limiter-patient` and takes 0.01 to 0.6 dB more level.

## The pulse

`pulse_study.py`. The band is 20.5 to 100 kHz with raised-cosine edges, under a Kaiser window of ±0.8 ms with beta 6.

- **From 20 or from 22 kHz.** 20 to 24 kHz costs the same level and leaks 21 dB more just below 20 kHz: "brass" gets 19 dB more distortion (NMR). 22 to 30 kHz leaks nothing and loses 0.1 to 0.2 dB more level.
- **Up to 100 kHz.** Up to 50 kHz needs three times the energy for a lone peak, and on "bass drops" it loses 0.3 dB more. Up to 170 kHz needs half, yet is no better on music, where the peaks stand in groups, and it reaches where amplifiers are at their worst.
- **Length.** ±0.4 ms leaks 23 dB more at 20 kHz. ±1.6 ms costs up to 1.5 times the work; a little less distortion on tones, more on dense music.
- **Window.** With beta 10 the pulse leaks 11 dB more at 19 to 20 kHz than with beta 6; further down it leaks less, but there both are under −108 dB. "One voice" and "brass" gained 5 to 11 dB by the change.

## Steps and look-ahead

A step is 0.5 ms, the look-ahead seven of them: a pulse reaches 0.8 ms to each side, and the 2.4 ms beyond that are enough for the answer to settle. The smooth way down needs 10 ms more. A longer look-ahead of 20 to 80 ms for the level gained nothing on the twelve tracks: the level hardly moves.

## Never aim below full scale

To save rounds the solver aims 0.15 % under its limit. Where the limit is full scale itself that is a mistake: a clipped master stands at full scale for milliseconds, and pulses can not lower a plateau. So it never aims below 1.0. With 0.02 dB of room, given after six rounds, there is something to aim for.

What is left over after the last round, 0.004 dB at most, is taken by the smooth gain and not cut off. Cut off, it could be heard: on "bass drops" the edge of such a cut was the loudest error of all.

## When the work runs short

Each channel may spend 20 units a microsecond (a unit is about a nanosecond, on our machine in fact less) and can save 0.2 s of that. Room is what makes the rounds cheap: a few hundredths of a dB save 10 to 50 times the work, because half of the points that touch the limit no longer do. So each round after the sixth gives a little room, up to 0.1 dB, the more the less is saved.

If all is spent in the middle of a step, the limiter goes back to the last state that was sound and takes 3 % of the way down to a plain limiter; 8, 20, 50 and 100 % if the next steps run short as well. On our music this happened in none to seven steps of a track, of 20 thousand.

Counting work and not time keeps the output the same on every computer.

## Hold and return

`limiter-patient` holds for 50 ms to 5 s. Here the reduction is shallow, 0.02 to 1 dB, and a level that is down by so little is not heard while one that moves might be. So it holds for 1 to 8 s. Holds of 0.3, 0.6 and 2 s were tried: shorter ones move more, longer ones lose more level.

**Beyond 4 dB** the shortest hold falls with the cube of the depth. A lone sample 30 dB over is gone after 0.1 s. The price is on [the page](overs.md#what-it-costs): a lone click 4.6 dB over takes the level down by 1 dB for 1.7 s. A limit of 2 dB with the square of the depth ends that sooner, but with boosted bass it moves more (0.76 instead of 0.67 dB on average) and leaves 2 dB more distortion. Telling lone peaks from repeated ones got back a third of that, and was not worth its code.

## Between the samples

`price_study.py between`: the largest value on a grid eight times finer, dB over full scale. Cut off / patient / ours, before and after we made the grid finer below 300 kHz:

| | 88.2 kHz | Before | 176.4 kHz | Before | 352.8 kHz | 705.6 kHz |
| --- | --- | --- | --- | --- | --- | --- |
| Dance | 1.32 / 0.17 / **0.05** | 1.65 | 0.57 / 0.09 / **0.05** | 1.00 | 0.24 / 0.06 / **0.04** | 0.11 / 0.01 / **0.01** |
| Bass drops | 0.90 / 0.00 / **0.05** | 2.86 | 0.43 / 0.01 / **0.06** | 1.35 | 0.20 / 0.01 / **0.11** | 0.11 / 0.01 / **0.00** |
| Quiet, then a wall | 1.61 / 0.23 / **0.08** | 1.84 | 0.59 / 0.19 / **0.07** | 0.91 | 0.22 / 0.03 / **0.11** | 0.12 / 0.01 / **0.02** |
| Brass | 0.52 / 0.01 / **0.04** | 0.58 | 0.17 / 0.01 / **0.03** | 0.54 | 0.09 / 0.01 / **0.03** | 0.04 / 0.00 / **0.00** |

The first version looked at samples only. Every table was fine, and a DAC that interpolates would have cut off up to 2.9 dB. The points between the samples come from a windowed sinc of 32 taps. The samples are one of its branches, so they pass unchanged, and since the pulses end at half the real rate, handing out every 4th point folds nothing back.

These points count for one second after a real sample was over. A file whose samples all fit stays bit for bit as it is, even if it is over between them.

## Behind the limiter

- **Filters** (`price_study.py behind`, dB over full scale, cut off / patient / ours, the worst of six tracks): one pole at 50 kHz 0.07 / −0.06 / 0.01; two poles at 100 kHz 0.16 / 0.04 / 0.19; a wall at 50 kHz 0.61 / 0.00 / 1.20; a wall at 24 kHz 1.99 / 0.00 / 3.26 (untouched music: 4.51).
- **Bent amplifiers** (`bent`): the figures are on [the page](overs.md#what-it-costs).

## Tried and left out

| Idea | Why not |
| --- | --- |
| All local maxima at once, one unknown each, until nothing moves | the same answer for 10 to 50 times the work |
| Stronger over-relaxation (1.9 instead of 1.5) | swings where points stand close |
| Aim below full scale | the pulses run away on plateaus |
| Points already below the limit as candidates | more points, no fewer rounds |
| Fejér's own kernel (sinc²) for the mean | sees less of a slow tone than Bohman's: boosted bass came out too low |
| Drop all pulses when the work is gone | the ones on their way out lose those that balance them |
| All the way down at once when the work is gone | one short step cost a second of level |
| Fixed room for every round, 0.03 or 0.08 dB | takes level where there is work to spare |
| A limit of 3 on each push instead of 5 to 30 | took level for no reason: the limit on ultrasound does that job |
| Clamp the last 0.004 dB | audible on loud bass |
| A first pass over the whole track that plans the level | up to 0.14 dB more level lost on three of four tracks, less distortion on one, and every track runs twice |

## Safety, what the tests found

Written first, they found that a step of 1e300 could use four times a core for 40 ms (the limit on work was looked at only between rounds), that a lone broken sample took the music away for ten seconds (the hold), that an unfinished state could be kept and then returned to, and that the tail of a pulse came out ahead of the first sample.

A random search of 46,000 runs, with odd rates, settings, channels and blocks, found one more: next to the largest number there is, 1.8·10³⁰⁸, the sums became infinite, infinite less infinite is not a number, and that passes every comparison with a limit. Now nothing that is no number gets out, and what is more than 36 dB over full scale does not get in: silence takes its place. Before that, such samples were limited like music: a burst of them came out at full scale, and a single one after an overload took the music away for 0.2 s. Tests hold both cases.

With signals that are no music (tones of every pitch cut into squares and clicks, up to +12 dB) the level can go down further than the loudest peak needs, by 3 dB at most and by more than 0.5 dB in fewer than 2 of 100: pulses that are on their way out add to a peak that comes in. It is towards quiet, never towards loud.

## Open

- Listening, recorded music, real amplifiers: see [the page](overs.md#open).
- Below 88.2 kHz there is nothing here that `limiter-patient` does not do as well.
- A limit on ultrasound that knows the amplifier: with −14 dBFS "dance" would lose half as much level.
- No patent search was possible. We know of none on this idea.
