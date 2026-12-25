# A stage for headphones, and their correction

`Status: built and measured by us` (digital measurements on models of a head, of ears and of headphones; nobody has listened to it yet). Code: [`stage.rs`](../../host/engine/crates/dsp-tone/src/stage.rs), [`timed`](../../host/engine/crates/dsp-tone/src/timed/mod.rs), [`headphone.rs`](../../host/engine/crates/dsp-tone/src/headphone.rs), [`ears.rs`](../../host/engine/crates/dsp-tone/src/ears.rs) and [`alike.rs`](../../host/engine/crates/dsp-tone/src/alike.rs) in `dsp-tone`. Derivations, tables, dead ends: [stage-notes.md](stage-notes.md).

Music is mixed for two loudspeakers. In front of them both ears hear both sides, a moment apart. On headphones each ear hears one side only, so the sound sits in the head and hard left is hard to bear. Three things here:

- **The stage** gives each ear what it would get from two loudspeakers 30 degrees to the left and right. There are two: `speakers-30` leaves the voice in the middle bit for bit and hardly colours the sides, `speakers-30-timed` is nearer in time.
- **A little room**, as a separate choice: a few soft reflections, not alike for the two ears.
- **The correction** of the headphone, from measurements that others have made, also in two kinds. It follows them where they speak of the headphone, and not where they speak of somebody else's ear.

**Start:** `speakers-30`. It needs no file. If your headphone has been measured, add its correction with a [setup of your own](#with-a-setup-of-your-own).

## Which one

Measured apart from the design figures further down, with other signals and another head: a sphere with the ears at 100 degrees and the loudspeakers 2 m away; for the corrections, invented headphones on other people's ears.

| Take | When you want | What you pay |
| --- | --- | --- |
| **`speakers-30`** | the voice in the middle bit for bit, and the nearest level between the ears: 0.2 dB off up to 1.5 kHz, 0.6 dB above. A sound on one side keeps its tone, −3.0 to +0.3 dB | time between the ears 63 µs off (rms, 100 Hz to 1.4 kHz); 5.4 ms of delay |
| `stage … strength=0.5`, a line in a setup | the voice bit for bit and a milder effect: bass on one side only 2.4 dB softer at the near ear in place of 5.6 | level 7.8 and 6.8 dB off, time 123 µs |
| `speakers-30-timed` | the nearest time between the ears: 20 µs off | a sound on one side only gets a hump of up to 3.6 dB near 2 kHz (−3.4 to +3.6 dB), a voice in the middle is 0.40 dB softer; level 0.6 and 1.9 dB off; 10 to 11 ms of delay |
| [`crossfeed`](tone.md#cross-feed) | no delay, no level taken off, and the most even tone at the sides: −2.7 to −1.8 dB; with `preset=3` the mildest of all | a voice in the middle up to 1.7 dB duller; level 5 and 14 dB off, time 168 µs |
| `crossfeed middle=kept` | no delay and the least work: under half of the others | everything 0.9 dB softer; level 6 and 16 dB off, time 137 µs |
| `headphone`, a line in a setup | a correction from somebody else's measurement: 2.36 dB off the target at other ears, from three files 2.22; without correction 3.40 | 3.3 dB of level, about 30 ms of delay; on a clipped master its limiter takes 1.1 dB more for moments |
| `headphone-level-kept`, a setup of one line | as near to the target with only 0.2 dB of level lost, 2 ms of delay and less than half the work: 2.38 dB off, from three files 2.25 | on a clipped master its peaks are turned down by up to 2.9 dB for moments |
| [`correct`](tone.md#correction-from-a-measurement) | to follow a measurement closely, because it was made on your own ears, speakers or DAC; less work than `headphone`; also for rooms | from somebody else's measurement 2.67 dB off, from three 2.31, and 4.3 dB of level |

## The choices

| Name in `processes` | What you gain | What you pay |
| --- | --- | --- |
| **`speakers-30`** | level between the ears as from loudspeakers, within about one just noticeable step; time too, up to about 500 Hz; the middle untouched | above 500 Hz the time gets too short, by about 95 µs at 1 kHz; a sound on one side only changes its tone by about one just noticeable step; wide bass is up to 3 dB softer, as in a real room; 5.4 ms of delay |
| `speakers-30-room` | the ears differ from moment to moment, by 2 dB, as in a room: the cue that goes with sound outside the head | a voice in the middle changes by up to 0.5 dB at one ear and 0.3 dB at both together. No bit-exact middle |
| `speakers-30-off` | the plain sound, as late as `speakers-30` and [as loud on usual music](#equally-loud), for a fair comparison | |
| `speakers-30-timed` | the time between the ears as from loudspeakers, in the design to under 1 µs up to 1.4 kHz; other heads differ by 30 to 90 µs | up to 3.6 dB more near 2 kHz for a sound on one side only, which old recordings with hard left and right are full of; bass on one side only 6 dB softer at the near ear; a voice in the middle 0.40 dB softer, its tone unchanged; stereo from 32 kHz up only |
| `speakers-30-timed-room` | the same with three soft reflections of what is at the sides; the middle has none | the same, and the time is up to 10 µs less exact |

The player cannot change them during a track: write the other name into `processes` and restart the host. **One stage at a time**: not two of them, and no `crossfeed` beside one.

- `speakers-30`, its room and `-off` have the limiter of `limiter-patient` inside and stand alone: `processes = ["speakers-30"]`.
- The timed ones only keep the samples themselves within full scale, not what lies between them, and want it behind them: `processes = ["speakers-30-timed", "limiter-patient"]`.

### `speakers-30` against the cross-feeds

A sound on the left only, at 44.1 kHz, out of the running program ([`stage_compare.py`](../../host/engine/crates/dsp-tone/design/stage_compare.py)). Level: how much softer the right ear hears it, dB. Time: how much later, µs.

| | 100 Hz | 300 Hz | 700 Hz | 1 kHz | 2 kHz | 5 kHz | 10 kHz |
| --- | --- | --- | --- | --- | --- | --- | --- |
| two loudspeakers, level | 0.6 | 0.7 | 3.3 | 5.1 | 5.4 | 7.8 | 9.9 |
| **stage**, level | 0.8 | 0.7 | 3.1 | 5.3 | 5.3 | 7.9 | 10.2 |
| `crossfeed` / `middle=kept`, level | 4.6 / 4.7 | 5.5 / 6.2 | 8.4 / 9.9 | 11 / 12 | 16 / 18 | 24 / 26 | 30 / 32 |
| two loudspeakers, time | 381 | 396 | 381 | 340 | the ear no longer follows it | | |
| **stage**, time | 411 | 409 | 352 | 262 | | | |
| `crossfeed` / `middle=kept`, time | 264 / 343 | 248 / 306 | 199 / 220 | 166 / 176 | | | |

The same in steps that a listener just notices, over all auditory bands from 60 Hz to 16 kHz:

| | Level between the ears | Time between the ears | Tone at the side | The middle | Taken off the level |
| --- | --- | --- | --- | --- | --- |
| no part at all | endless | | | exact | 0 |
| `crossfeed` | 12.7 steps | 3.4 | 0.5 | up to 1.7 dB duller | 0 |
| `crossfeed middle=kept` | 14.1 | 2.9 | 0.7 | exact | 0.9 dB |
| **`stage`** | **0.6** | **1.0** | 0.9 | exact | 0 |
| the best any filter can do | 1.2 steps for the three together; the stage has 1.4 | | | exact | |

Twelve steps are not twelve times as bad as one: beyond about 20 dB of difference the ear hears "all on one side" and no more. The order holds, not the size.

**What it cannot do.** Loudspeakers also colour a sound that comes from the side, by −3 to +7 dB. The exact level and time, an untouched middle and an unchanged tone at the side are not possible together: that is geometry, not a lack of filter. The time between the ears falls short from about 500 Hz on, and above 1.2 kHz the stage gives it up, where hearing follows only the outline of the sound and this coarsely.

### The room of `speakers-30-room`

A real listening room bends the voice in the middle by 4.5 dB in single bands for the same effect at the ears. Here the left ear gets an echo of the right side and the right ear the same echo of the left side, turned round. For a voice in the middle one ear gains in a band what the other loses, so both together keep their tone. At the sides that holds for bands, within 0.5 dB, not for a single steady tone: hard left it can come out up to 2.2 dB softer or 2 dB louder.
2 dB is about the least that does anything by the published models: at 1 dB the ears become less alike by 0.014, and 0.04 is what can be noticed. Whether it brings *you* the sound out of the head is for your ears to say. Without head tracking no filter does it for everybody.

## With a setup of your own

The stage of `speakers-30` and a correction are two lines of a [tone setup](tone-setups.md):

```setup
stage out0 out1
```

```setup
# A headphone from one measurement, with the target of the same measuring head
stage out0 out1 room=yes
headphone out0 out1 "my headphone.txt" target="harman over-ear 2018.txt"
```

```setup
# Three people measured it, one of them twice: four files, three heads
headphone out0 out1 "a.txt" "b.txt" "c1.txt" "c2.txt" rigs=3 target="target.txt"
```

```setup
# A little more bass and half a stage. The correction without boosts costs no level, the two shelves cost their 2 dB
pipe in0 > lshelf f=105 g=2 > out0
pipe in1 > lshelf f=105 g=2 > out1
stage out0 out1 strength=0.5
headphone out0 out1 "my headphone.txt" boost=0dB
```

| Line | Settings |
| --- | --- |
| `stage LEFT RIGHT` | `strength=` 0 to 1, 1 if not said; `room=yes` |
| `headphone LEFT RIGHT "file" "file" …` | measurements as text: Hz and dB in columns, from 200 Hz or lower to 5 kHz or higher. `target="file"` in the same form; without it a flat line, **which is wrong for almost every headphone measured on an artificial ear**. `rigs=`: how many different measuring heads the files come from. `boost=` 0 to 12 dB, 4 if not said. A line for `out0` and another for `out1` if the sides were measured apart |

In [`host.toml`](../correction.md#how-it-gets-into-the-host) a setup with these lines, say `my-headphone`, also makes `my-headphone-off`: the plain sound, as loud and as late (not if it has a `testtone` line). The order inside: pipes, cross-feed, stage, correction, `level` and `correct` lines, limiter. `tone ears my.tone 44100` prints what each ear gets and what is taken off the level in all.

### The correction that keeps the level

A setup of its own, with this one line and no other:

```text
headphone-level-kept "a.txt" "b.txt" target="target.txt" stage=timed
```

One to sixteen measurements from 100 Hz or lower to 6 kHz or higher, all from the same measuring head as the target; without `target=` they are taken as errors. `stage=timed` or `timed-room` puts the stage of that name in front, without it there is only the correction. Give it `limiter-patient` as its neighbour: `processes = ["my-headphone", "limiter-patient"]`. It has no `-off`; the plain sound is about as loud. Stereo from 32 kHz up.

It fits at most ten equaliser bands and moves them until music on the average is as loud as before, in place of taking off the highest boost. So nothing is lost on usual music, and the peaks of loud masters have to give way.

### How good the correction is

There are no measurements here, so 40 headphones, 40 listeners for each, their ears, how the pads sit and the ear of the measuring head are invented, as large as the literature says they are. The question is the only one that counts: how far from the target is the sound **at another ear, with the pads put on again** ([`headphone_study.py`](../../host/engine/crates/dsp-tone/design/headphone_study.py)).

| From one measurement | Off the target, dB rms | 2 to 6 kHz | Highest peak | Level lost |
| --- | --- | --- | --- | --- |
| no correction | 3.09 | 2.74 | 6.2 dB | 0 |
| `correct` as it is | 2.87 | 2.24 | 7.3 | 5.4 dB |
| ten filters fitted the way AutoEq does | 2.52 | 2.15 | 5.8 | 4.3 |
| **`headphone`** | **2.49** | **1.99** | 5.8 | **3.3** |
| the best that one measurement allows | 2.45 | | | |
| the ears' own differences, which stay | 2.25 | | | |

- **Against `correct`** it is nearer for 98 of 100 headphones, by 0.4 dB, and 2 dB louder.
- **Against a good parametric file it is a tie:** 0.02 dB nearer, with an uncertainty of 0.01. What it brings is one decibel of level, and that three files are better than one.
- **Nobody can do much better.** What is left is your ear. Three measurements from three heads bring 2.39, ten heads 2.32.
- **A headphone that is good already** (half as far from the target) gains nothing: 2.45 against 2.48 without correction. `correct` makes it worse there, 2.87.

## Safe by default

- **Nothing passes full scale**, whatever goes in: noise, clipped tones, a signal made for the purpose, samples that are no number. A limiter for both ears stands behind everything, also with `trim=off`.
- **Damage is silence.** A sample over +24 dBFS on the way to a headphone counts as 0. The limiter alone would make it a click at full scale in quiet music.
- **The correction's boost is taken off in full** (`trim=auto`), 4 dB at most.
- **`speakers-30` takes nothing off, and this is a trade:** two full-scale tones a quarter turn apart would gain 3 dB, and the limiter turns those down. On six loud made-up tracks the peaks between the samples went from −2.2 to +0.6 dB; at full volume the limiter took up to 1 dB off for moments in three of them, at −3 dB of volume nothing. On a clipped master at full volume, measured apart, it took 0.2 dB off on average and 0.5 at most.
- **`speakers-30-timed` and `headphone-level-kept`** turn both ears down 1 ms ahead of a peak. The level comes back gradually, with a time constant of 40 ms: 64 % of the way after 40 ms, 90 % after 0.1 s. On the same master the stage gave way by 0.5 dB at most, the correction by 2.9 dB.
- Nothing in it follows the volume.

## Equally loud

`…-off` is turned to the loudness of the other by a model of hearing with two ears, for the average spectrum of music: −0.3 dB for `speakers-30`. One gain cannot fit every track. Louder than off, dB, three views:

| | Pop | Dance | A voice in the middle | A hall | 1960s, hard left and right | Microphones apart |
| --- | --- | --- | --- | --- | --- | --- |
| loudness for two ears (Moore and Glasberg) | −0.1 | 0.0 | +0.3 | −0.5 | +0.5 | −1.0 |
| loudness of the ears added up | 0.0 | 0.0 | +0.3 | −0.4 | +2.5 | −1.0 |
| the meter of broadcasting (ITU-R BS.1770) | +0.2 | +0.2 | +0.3 | −0.5 | −1.7 | −0.7 |

The views part where all sound sits at the sides: nobody agrees how much a second ear adds. A separate check found a whole band on the left 1.7 to 2.1 dB louder than `-off`. For such records set the level by ear. The cross-feeds, which have no such partner, are 1.5 to 2.3 dB softer than plain sound by the first view.

`speakers-30-timed` has no partner of its own: by such a model of two ears usual music is 0.1 to 0.4 dB softer with it than plain, a whole band on the left 2.6 dB louder.

## Cost

ns per sample and channel, one core of an i9-12900K, machine shared, the lowest of five runs, each the best of nine (`cargo run --release -p dsp-tone --example bench stage`):

| | 44.1 kHz | 192 kHz | 705.6 kHz | Stereo at 705.6 kHz | Delay |
| --- | --- | --- | --- | --- | --- |
| `speakers-30`, with its limiter | 19 | 13 | 10 | 1.5 % of a core | 5 ms |
| `speakers-30` and `room=yes` | 28 | 20 | 23 | 3.2 % | 5 ms |
| and a correction | 38 | 39 | 48 | 6.7 % | up to 0.1 s |
| a correction alone | 22 | 27 | 36 | 5 % | up to 0.1 s |

`speakers-30-timed` takes 1.2 % of a core for stereo at 705.6 kHz and 10 to 11 ms of delay, with its room 1.4 %; `headphone-level-kept` alone 2.4 % and 2 ms.

On a very busy machine we saw up to twice that. In `source_processes` it runs at the file's rate, for a fraction of it. The player takes the delay off.

## How it works

`speakers-30-timed` shares steps 1 and 3 and has [its own filter](stage-notes.md#time-first). `headphone-level-kept` starts from the same idea as step 5, [with other numbers](stage-notes.md#the-correction-that-keeps-the-level).

1. **Middle and side.** Middle = half the sum of left and right; it only waits. Side = half the difference; it goes through one filter H. A sound on the left then reaches the near ear as (1 + H)/2 and the far ear as (1 − H)/2. So H decides everything about the sides and cannot touch the middle.
2. **H is a compromise with one best answer.** Errors of level, time and tone are counted in just noticeable steps and added up over the auditory bands, with a limit on the peaks. A search of the whole complex plane at each frequency gives the bound, a fit of three small filter sections comes near it.
3. **The middle waits 0.35 ms.** No filter that only looks back has the time difference of the bass and the level difference of the treble at once. One section of H therefore hears the side earlier than the rest.
4. **The room** stands behind the stage: left + E·right, right − E·left. For a sound that reaches both ears in step, such as a voice in the middle, the power at both together is multiplied by 1 + |E|², which moves by 0.4 dB at most. At the sides the ears are out of step, and [more remains](stage-notes.md#the-room).
5. **The correction** is the best guess at the headphone alone: how much headphones, ears, seatings and noise vary, and how wide their bumps are, says at each frequency how much of a measured bump is the headphone's. The answer is one set of linear equations. It becomes a minimum-phase filter by the machinery of `correct`.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Each ear hears both loudspeakers | B. Bauer, "Stereophonic earphones and binaural loudspeakers", JAES 9, 1961 |
| Sound round a head | Rayleigh's sphere as in R. Duda and W. Martens, "Range dependence of the response of a spherical head model", JASA 104, 1998; bass value 3a/c: G. Kuhn, JASA 62, 1977 |
| Just noticeable steps | time: R. Klumpp and H. Eady, JASA 28, 1956, doubled away from the middle; level and tone: 1 dB. From memory |
| Width of auditory bands | B. Glasberg and B. Moore, Hearing Research 47, 1990 |
| Only the side is filtered | [`middle=kept`](tone.md#cross-feed) in this repo; middle and side: A. Blumlein, 1931 |
| The middle waits, the bound, the fit, the constants of H | new here: [`stage_bound.py`](../../host/engine/crates/dsp-tone/design/stage_bound.py), [`stage_fit.py`](../../host/engine/crates/dsp-tone/design/stage_fit.py) |
| Time first, held back by level: `speakers-30-timed` | new here: [`timed_design.py`](../../host/engine/crates/dsp-tone/design/timed_design.py); its loudness by the weighting of ITU-R BS.1770-5 |
| An echo turned round for one side | H. Lauridsen, 1954, for one source and two loudspeakers |
| Each side answers the other behind the stage; the five reflections | new here: [`room_study.py`](../../host/engine/crates/dsp-tone/design/room_study.py), [`room_design.py`](../../host/engine/crates/dsp-tone/design/room_design.py) |
| Level between the ears that moves goes with sound outside the head | J. Catic and others, JASA 2013 and 2015, as remembered |
| Best linear guess from a noisy measurement | N. Wiener, 1949; G. Matheron, 1963 |
| `headphone-level-kept`: ten bands, chosen one after the other and fitted again, as loud as before | new here: [`level_kept_fit.py`](../../host/engine/crates/dsp-tone/design/level_kept_fit.py). How much an error counts: threshold in quiet after E. Terhardt, 1979, and least step of level after W. Jesteadt and others, 1977 |
| How much headphones, ears and seatings vary | [our review with its sources](../research/dsp/11-level-headroom-eq-convolution/headphone-correction.md), rounded |
| Loudness for two ears | B. Moore and B. Glasberg, JASA 121, 2007; ANSI S3.4-2007, shortened and from memory |
| Limiter | [ours](level.md) |

No code of others is in it. We know of no patent in force on any of these ideas, and could not search for one.

## Open

- All steps and limits are published ones or remembered ones, not our own listening tests.
- The correction is proven on invented headphones only. A real check needs one model measured on several heads.
- A sphere has no outer ear. The stage counts on the headphone, or its target, to bring that: with a target such as Harman's it does.
- Turning the head turns the stage with it. Head tracking would help more than any filter here.

## Ask your LLM

- "My headphones are (exact model). Read `docs/dsp/stage.md` and `docs/correction/headphones.md`, find raw measurements and the target of the same measuring head, and write `my.tone` with a `headphone` and a `stage` line. Tell me how much level it takes."
- "I hear the voice from above instead of from the front. Read `docs/dsp/stage-notes.md` and tell me what could cause it before you change a number."
