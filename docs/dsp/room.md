# Room: a correction made from your measurements

`Status: built and measured by us` in invented rooms (computed, with noise) and with recordings made by computer. Not yet tried with a real microphone in a real room, and nobody has listened to it: every figure here comes from a model. Code: [`host/engine/crates/dsp-room`](../../host/engine/crates/dsp-room/src/lib.rs). How it decides, all tables, what was tried and dropped: [room-notes.md](room-notes.md).

A room makes some bass notes 15 dB louder than others and lets them ring for half a second. This part takes sweeps you recorded at 3 to 12 places around your seat and writes a [tone setup](tone-setups.md) that the host loads, with a report in plain words of what it did and what it left alone. It works while nothing plays; during the music only a dozen ordinary equaliser bands run on each side.

- **It cuts what rings.** A resonance is the same at every place in the room. The bands sit on the resonances themselves, so a note does not only get softer, it stops sooner.
- **It evens out what all places share**, for the left loudspeaker, the right one, and both together. Most bass is in both, and then they add up or cancel.
- **It leaves alone** hollows from two sounds that cancel, whatever one place shows alone, and everything above 285 Hz.
- **It says no** if a trial at places it was not told about shows no gain.

**Best at:** bass about as even as very good work by hand, with less bass taken away, and no curves to read. **Price:** all music is 1.3 dB quieter on average, and resonances ring longer than behind good cuts by hand.

**A limiter has to follow it.** Loud drums and bass reach up to 3 dB over full scale behind the correction. Put `limiter-patient`, or [another limiter](level.md), after it in `processes`. The host does not check that.

## Do it

1. Make the test file: `zeeflow-host --room-sweep sweep.wav` (48 kHz; another rate behind the name). 34 seconds: a chirp, a sweep on the left, one on the right, a chirp. The chirps tell the program where the file begins and how much the clocks of microphone and DAC differ. The first sweep must come from the left loudspeaker: if it does not, mend that first.
2. Set up microphone and level as in [Correct your room](../correction/room.md#2-microphone). **Start quietly:** the sweep gets piercing at the end.
3. Play the file through your chain with no correction in it, and record it in one go at each place: the middle of the head, then 15 to 30 cm left, right, front, back, and 15 cm up. Any recorder will do. Save as `place-1.wav`, `place-2.wav` and so on in one folder.
4. `zeeflow-host --room FOLDER low=45 mic=umik.txt`, with the lower −3 dB limit of your loudspeakers from their data sheet, and the microphone's calibration file in the same folder.
5. **Read the report.** Then put the lines it ends with into the config, with `processes = ["my-room", "limiter-patient"]` for the output, and restart the host at a low volume.
6. Measure again, at the same places and at two others.

Impulse responses from another program do as well: `left-1.wav`, `right-1.wav` for each place. Or your own sweep, recorded for each loudspeaker under these names, with the file that was played as `reference.wav`. WAV files of 1 to 768 kHz, 8 to 64 bits; the first channel is read.

## The choices

| Setting | Start | What you gain | What you pay |
| --- | --- | --- | --- |
| `low=45` | read from the curves | the right idea of where your loudspeakers end | nothing: **give it.** Read from the curves it comes out too low (0.4 to 1.05 times the truth), and then the tool may try to lift what the loudspeaker cannot play. How even the bass was did not change |
| `boost=3` | 3 dB, only where every place lacks level | more even, by 0.1 to 0.3 dB | all music 1.3 dB quieter on average, 3 at most |
| `boost=0` | | full level | as above |
| `boost=6` | | 0.0 to 0.15 dB more even | up to 6 dB of level, 1 more on average |
| `bass=0` | none (0 to 6 dB) | more bass below 100 Hz. In a [blind test](../research/dsp/11-level-headroom-eq-convolution/convolution-and-correction.md#1a-does-it-help-the-blind-evidence-b) listeners preferred that to flat. It comes mostly from cutting less, so it costs little level | resonances stay a little longer |
| `target=house.txt` | flat, down to your loudspeakers' end | any curve, lines of `Hz dB`, counted from its value at 380 Hz | yours to judge |
| `high=285` | 285 Hz (80 to 300) | a lower limit touches less | less evenness above it |
| `bands=6` | 6 on each side (2 to 16), besides up to six on resonances | 10: 0.05 dB more even | a third more computing |
| `tilt=no` | | `yes` turns the treble with one broad shelf when the direct sound at every place slopes the same way. `boost` limits it too, so with `boost=0` it only lowers | wrong if that slope belongs to your microphone or its direction. Look at the maker's or a reviewer's curve first |
| `timing=auto` | | `same`: your impulse responses of left and right count from one moment. Then both together are corrected too | a wrong `same` spoils the bass of both together |
| `mic=file.txt` | none | the microphone's error is taken off | only its shape counts. A file with more than 20 dB of error in the bass is refused |

An unknown setting is an error. File names count from the folder.

## What it brings

Tried in 7 rooms computed with a solver for sound waves: walls and furniture that absorb, one L-shaped, one with an absorbing side. Each was measured at 6 places, with noise and a microphone's error, and **judged at 36 others**. None of them was used to build this part. The rival is very good [work by hand](../correction/room.md#what-to-correct-and-what-not): up to six cuts for each side, only on peaks that all places show, fitted together by computer. Its two figures are two ways to set the level.

| Mean of the rooms, third octaves from 31 to 250 Hz, dB | Nothing | By hand | **This part** | With `boost=0` |
| --- | --- | --- | --- | --- |
| unevenness, one loudspeaker | 4.95 | 3.38 / 3.44 | **3.31** | 3.53 |
| the same at the worst place | 6.98 | **5.15** / 5.34 | 5.26 | 5.56 |
| the same music in both | 5.39 | **3.53** / 3.66 | **3.53** | 3.73 |
| level against the midrange | 5.29 | 5.59 / 4.68 | **4.14** | 4.40 |
| highest peak, twelfths of an octave | 11.9 | **2.5** / 4.0 | 5.2 | 5.9 |
| what still rings 0.1 to 0.25 s after a note (lower is better) | −11.7 | **−22.6** / −20.9 | −18.6 | −15.4 |
| bass taken away on average | 0 | 3.7 / 2.5 | **1.7** | 1.8 |
| all music quieter by | 0 | 0 | 1.3 | 0.0 |

- **Against nothing** the gain is plain: 1.6 to 1.9 dB more even, the highest peak 7 dB lower, ringing 7 dB lower.
- **Against very good work by hand it is a tie:** about as even, less bass taken away, but single peaks stay higher and notes ring longer.

In 12 rooms made with our own formulas it did better than the hand, by 0.5 to 1 dB and in ringing too ([notes](room-notes.md#the-tool)). The seven rooms above do not confirm that, so do not count on it.

**Can you hear it?** We have not listened; this is an estimate. About 1 dB in a third of an octave is the least that is noticed in a direct comparison. So the step from nothing to this part is probably plain, on single bass notes, and the difference in evenness to good work by hand is not.

## What it costs

- **Level.** 1.3 dB on average, 3 at most with the start settings, taken off everything so that no steady tone goes over full scale. `boost=0` costs none.
- **Peaks.** Bass and drums at full level still go 2 to 3 dB over behind it, and up to 9 dB with music built to do that; behind cuts made by hand it is much the same. So [a limiter has to follow](#room-a-correction-made-from-your-measurements). If you cannot have one, write `options trim=peaks` into the setup: nothing can go over then, and all is 8 to 9 dB quieter on average.
- **Less bass in all.** The loud notes are gone: 1.7 dB less on average. `bass=3` brings some back.
- **The worst place** got worse than without any correction in one of our own 12 rooms, by 0.5 dB.
- **Nothing before the note.** All bands are minimum phase: they ring after a sound only, and less than what they take away.
- **Computing:** about 4 % of one core of an i9-12900K for stereo at 705.6 kHz, 6 % with `bands=16`, 0.2 % at 44.1 kHz. In [`source_processes`](tone.md) it costs a sixteenth. Making the correction takes 1 to 4 seconds. No delay.
- **A room that changes.** With air 4 °C warmer than at the measurement it was as good as before within 0.1 dB. Move the chair, the loudspeakers or a sofa, and you measure again.

## When a measurement is bad

| What went wrong | What happens |
| --- | --- |
| recording stopped too early | the place is left out and named. If fewer than 3 whole ones remain, those that hold both sweeps up to 1 kHz serve, but then no place is corrected for both loudspeakers together, and the report says so |
| a door slams | the place still counts if the chirps can be told; the noise between is averaged with the others |
| not a number, infinite, 1e300, silent, empty, not a WAV | the place is left out and named |
| a piece lost by the sound card (over 8 ms) | the place is left out |
| one place 12 dB louder, or with a loud rumble | left out: found in 168 of 168 trials with six places; with three, in 163 of 168, and then too few are left |
| left and right exchanged at one place, or a place from another room | found in 4 of 10 with six places; with only three, exchanged sides in 1 of 17 and another room in 1 of 4. In four rooms with one such place the result was the same within 0.1 dB on average |
| **the sides exchanged at all places** (files named the wrong way round, or cables changed after the measurement) | **not noticed, and the result can be worse than no correction.** In an L-shaped room: 5.1 dB of unevenness for one loudspeaker, where 4.0 was there without any and 3.0 with the right files. In a small room it was still better than nothing, 4.3 instead of 5.6. With the test file it happens only if the cables change afterwards |
| one loudspeaker wired the wrong way round (plus to minus) | the report warns, and the correction is made: 3.3 dB in the L-shaped room, still better than nothing. Mend the cable and measure again |
| all files say a wrong sampling rate | **not noticed.** 3.5 dB on average in the L-shaped room, but the worst place got worse than without a correction: 6.3 dB instead of 5.3 |
| too near the noise | nothing is lifted there, and the report says where |
| fewer than 3 places left | no correction |
| the places have nothing in common, or there is nothing to mend | "nothing is corrected": in 4 of 5 rooms made of strangers (in the fifth the worst place became 0.4 dB worse), 5 of 5 loudspeakers with nothing to mend, 3 of 5 rooms that were already corrected (the other two gained once more) |

A lost piece of less than 8 ms passes for the clocks' drift. We have not tried what it does.

## How it works

1. **Responses.** Each recording is divided by the sweep. The noise behind the end of the ringing is cut off.
2. **Doubt.** Places unlike the others are left out.
3. **Resonances.** One set of frequencies and decay times that fits all places and both loudspeakers. What is not common to all does not come in.
4. **Bands.** Up to six on resonances, each with its zero on the resonance, so that this ringing is gone at every place and a quicker one takes its place. Six more for the broad shape. All are found at once, for all places, left, right and both, as the lowest point of one number.
5. **Limits.** No boost but where every place lacks level, 3 dB at most, none below 1.2 times the loudspeakers' end. No cut deeper than the loudest place is too loud. Above 150 Hz both sides get nearly the same filter, or voices in the middle would move.
6. **Trial.** Each place is kept back once, a correction is made from the others and judged there. The report's figures are from this trial. In our rooms they were right within 0.3 dB on average (six places).

## Where the ideas come from

| Idea | From |
| --- | --- |
| Below 200 to 300 Hz correct in the room, above it only with measurements made without a room | Toole, 2015, in the [survey](../research/dsp/11-level-headroom-eq-convolution/convolution-and-correction.md#1b-what-to-correct-and-what-to-leave-alone-a-b) |
| A resonance is taken out by a zero on its pole and a quicker pole | modal equalisation: Mäkivirta and others, JAES 2003, in the same survey |
| One set of poles for many places | Y. Haneda, S. Makino, Y. Kaneda, IEEE Trans. Speech and Audio Processing 2(2), 1994 |
| Finding poles from samples | ESPRIT: R. Roy, T. Kailath, IEEE Trans. ASSP 37(7), 1989 |
| Sweep and its inverse | A. Farina, AES 108th Convention, 2000 |
| Finding the chirp under a louder noise | C. Knapp, G. Carter, IEEE Trans. ASSP 24(4), 1976 |
| Holding places back to judge | common practice in statistics |
| Weighing both loudspeakers together, slack below the loudspeaker's end, the limits on boosts and cuts, the refusal | our own; we know of no source |

The papers outside the survey are quoted from memory; we could not look them up while writing this.

**Patents.** We made no legal search and had no network. From memory: Genelec's on modal equalisation (US 7,742,607, first filed 2001) should have run out in 2022. Dirac's on using one loudspeaker to help another (US 9,781,510) is probably in force: that idea is **not** used here, each loudspeaker plays its own channel only. Harman's on weighing several subwoofers over several seats (US 7,526,093) concerns separate gains and delays for subwoofers, which are not used either. If you want to sell this, have it checked.

## What is open

- **A real room, a real microphone, real ears.** Everything here is computed. Seven of the rooms had furniture; none had doors or rattling lamps.
- Subwoofers of their own, more than two channels, several seats far apart. Several seats can be measured as places, but the figures here are for one.
- A house curve made by listening. Flat is not what listeners liked best; [how much bass](room-notes.md#what-is-heard) is yours to choose.
- A quicker way to give the correction to the host than the config and a restart.

## Ask your LLM

- "Guide me through `docs/dsp/room.md` one step at a time. Ask me for the volume before every test signal."
- "Here is my `room-report.txt`. What was wrong with my room, what was left alone and why, and which of it could I mend by moving the chair or the loudspeakers?"
- "Read `docs/dsp/room-notes.md` and `host/engine/crates/dsp-room/design`. Make a room of my size (…) and tell me how much a correction can do there."
