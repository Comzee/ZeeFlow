# Peaks moved above hearing: `limiter-ultrasonic`

`Status: built and measured by us` (digital measurements on synthetic music). Nobody has listened yet: every sentence about hearing here comes from a model or a textbook. Code: [`host/engine/crates/dsp-overs`](../../host/engine/crates/dsp-overs/src/lib.rs). Studies, tables and dead ends: [overs-notes.md](overs-notes.md).

A loud, clipped master goes over full scale as soon as it is upsampled ([why](level.md)). A limiter turns such music down, by 1 to 4 dB, and up again when it gets quieter. This one first adds short pulses that lie above 20 kHz and pull each peak back to full scale. Only what does not fit up there turns the level down: by 0.3 dB on average over eight loud test tracks and 1.0 on the worst at 352.8 kHz, 1.3 on the worst at 88.2. Within a track the level can move by 1 dB.

**Start:** `limiter-patient` stays the start, because it needs nothing from your DAC and amplifier. Take `limiter-ultrasonic` instead if you play loud masters near full volume at 176.4 kHz and above and want to keep their level. With the volume at −3 dB hardly any track goes over; then both do nothing, and you hear no difference. Which of the limiters for loud masters suits whom: [the table](level.md#loud-masters-who-picks-which).

## The choices

| Name | What you gain | What you pay |
| --- | --- | --- |
| **`limiter-ultrasonic`** | the most level of loud, clipped music, and a level that moves the least; one gain for left and right | ultrasound: up to about −17 dBFS for 3.5 ms; behind it is up to 26 dB more of it than behind `limiter-patient`; when a hard bass hit moves the level, some moments can have audible distortion; 15 ms of delay; 2 to 10 ns per sample at 705.6 kHz |
| `limiter-patient` ([level](level.md)) | no ultrasound of its own; works at every rate; less work | dense, clipped music plays 1 to 4 dB softer, and moves by up to 2 dB where it changes |
| none | no delay | peaks are cut off. Rare and small ones make no audible error; dense ones do |

**Measured at 352.8 kHz.** The six tracks of [`limiter_study.py`](../../host/engine/crates/dsp-level/design/limiter_study.py) and six nastier ones. "Distortion" is the error against what the music masks, 99th percentile over time: 0 dB is the threshold, below it the model hears nothing. "Level" is the mean loss, "Moves" how much the level goes up and down. The smallest change of level that people notice is 0.5 to 1 dB. Each cell: `limiter-patient` / `limiter-steady` / **`limiter-ultrasonic`**:

| Track, highest peak | Distortion, dB | Level, dB | Moves, dB |
| --- | --- | --- | --- |
| Pop, +1.4 dB | −15 / −34 / **−53** | −1.1 / −1.0 / **0.0** | 0.4 / 0.3 / **0.0** |
| Dance, clipped, +4.4 | −11 / −21 / **−53** | −3.6 / −3.5 / **−0.6** | 0.6 / 0.7 / **0.1** |
| Rock, clipped, +1.8 | −16 / −24 / **−53** | −1.6 / −1.5 / **0.0** | 0.4 / 0.3 / **0.0** |
| Electronica from a codec, +0.2 | −36 / −120 / **−95** | 0.0 / 0.0 / **0.0** | 0.0 / 0.1 / **0.0** |
| Acoustic, +0.5 | −33 / −47 / **−76** | 0.0 / −0.1 / **0.0** | 0.0 / 0.2 / **0.0** |
| Hardly touched, +0.7 | −31 / −117 / **−120** | 0.0 / 0.0 / **0.0** | 0.1 / 0.2 / **0.0** |
| Bass drops, +3.7 | −15 / −17 / **−35** | −3.0 / −3.0 / **−0.7** | 1.3 / 1.3 / **0.3** |
| Quiet, then a wall, +5.0 | −8 / −21 / **−41** | −1.9 / −1.6 / **−0.3** | 1.9 / 1.7 / **0.3** |
| Applause, +2.3 | −19 / −41 / **−60** | −0.8 / −0.8 / **0.0** | 1.0 / 0.9 / **0.0** |
| One voice over silence, +1.0 | −27 / −26 / **−43** | −0.6 / −0.6 / **0.0** | 0.4 / 0.3 / **0.0** |
| Square synths, clipped, +1.3 | −24 / −27 / **−54** | −1.0 / −1.0 / **0.0** | 0.2 / 0.2 / **0.0** |
| Brass, +1.8 | −17 / −18 / **−51** | −1.6 / −1.6 / **−0.1** | 0.2 / 0.2 / **0.0** |

- **What of this could be heard.** The level: 1 to 3.6 dB on seven of the twelve tracks. The movement: 1 to 2 dB on "bass drops", "quiet, then a wall" and applause.
- **Single moments can be worse than this table.** It shows 99 of 100 moments. On eight other tracks, with a stricter model, `limiter-patient` was over the threshold in up to 4.6 % of the moments, by up to 17 dB, and `limiter-ultrasonic` in up to 1.2 %, by up to 8 dB. It happens at 10 to 15 kHz, when a hard bass hit moves the level by about 1 dB within 0.1 s. `limiter-crest` stayed 3 dB below the threshold there.
- **These figures are not those of [level.md](level.md)**, which reads the same limiters up to 98 dB higher. Its ruler has [a fault](overs-notes.md#the-ruler) that we repaired here. By either ruler the new one is better than `limiter-patient` in all three figures on all twelve tracks at 88.2, 176.4 and 352.8 kHz.
- **`limiter-keep`** is the exception in one figure: it goes down once and never moves again, so on tracks that hardly go over its distortion is nil. It loses as much level as `limiter-steady`, and moves as much.
- **How much better could it be?** Nothing we can prove says that these twelve tracks must lose any level: [the bound](overs-notes.md#how-little-can-be-lost) is 0.0 dB. With 3 dB more ultrasound than we allow it would be 0.3 instead of 0.6 dB on "dance".

### By output rate

| Rate | What to expect |
| --- | --- |
| 44.1, 48 kHz | there is no room above hearing. It works as a patient limiter that holds longer: steadier, up to 0.6 dB softer. Take `limiter-patient` |
| 88.2, 96 | works, with less room: up to 1.3 dB of level lost |
| 176.4, 192 | works as at 352.8 |
| 352.8 to 768 | what the tables show |

### With a bass boost

Whole waves of a boosted bass that go over full scale fit nowhere: such music has to be turned down, by every limiter. With 6 dB more below 120 Hz and the volume at 0 dB, `limiter-ultrasonic` loses 0.1 to 5.7 dB, `limiter-patient` 0.7 to 6.3. Distortion is lower than with `limiter-patient` on eleven of the twelve tracks, by 2 to 34 dB, and 0.3 dB higher on brass. On three of them it is 0.01 to 0.16 dB softer. `limiter-steady` moves less there on dense music, by 0.2 instead of 0.3 to 0.5 dB. The better cure is to turn the volume down by the size of the boost.

## What it costs

**Ultrasound.** A clipped master has treble up to 22 kHz, and cutting its peaks makes more. Above 20.5 kHz, against a full-scale sine:

| | Worst 3.5 ms: cut off / patient / ultrasonic | Mean of the track |
| --- | --- | --- |
| Dance | −12.8 / −16.2 / −12.7 dB | −28.2 / −31.8 / −28.6 |
| Quiet, then a wall | −11.0 / −13.5 / −11.3 | −29.6 / −33.2 / −29.8 |
| Bass drops | −23.2 / −29.1 / −17.4 | −39.6 / −46.0 / −37.8 |
| Brass | −33.8 / −37.3 / −23.7 | −46.5 / −49.9 / −39.1 |

- In **watts**: on an amplifier that gives 50 W at full scale the pulses reach 1 W for a few milliseconds, and "dance" has 0.07 W above 20.5 kHz on average.
- **Amplifiers and tweeters that are not straight** mix ultrasound down into the music. We computed a bend with harmonics at −80 dB that grows with frequency, as in an amplifier short of feedback: the products stay 5 to 25 dB below hearing, up to 6 dB closer to it than behind `limiter-patient`. With harmonics at −50 dB everything the amplifier does to the music itself is at the threshold already, with either limiter within 4 dB. What the ultrasound alone adds through a tweeter with a second harmonic at −50 dB stays 20 dB below hearing; 33 behind `limiter-patient`, 31 behind `limiter-crest`.
- **A DAC that lets nothing above 24 kHz through** at a high input rate takes the pulses off again: the peaks come back, by 2 to 3 dB, and if it has no room for them they are cut off inside. Behind a cut at 50 kHz it is up to 1.8 dB. We know of no DAC that does this at 352.8 or 705.6 kHz, but could not check. If yours does, or a program between ours and the DAC brings the music down to 44.1 or 48 kHz again, take `limiter-patient`.

**Delay.** 14.5 to 15.2 ms, which the player takes off again. `limiter-patient` has 5.

**Work**, for both channels at 705.6 kHz: 0.2 to 1.4 % of a core on music, 7.5 % in the busiest 40 ms. With the nastiest signals we could make, at any rate: 2.4 and 23 %. The work is counted and has a limit. When it is used up, the level goes down as with a plain limiter; the sound never waits.

**What gets worse against `limiter-patient`:** the ultrasound, the delay, the work, and 0.02 dB (at most) of level on tracks that hardly go over. And a lone click, as from a damaged file, keeps the level down for longer, though less deep. One sample in soft noise that peaks at −6 dB, brought to 88.2 kHz; the time is that with the level more than 0.5 dB down:

| Peak of the click | `limiter-ultrasonic` | `limiter-patient` |
| --- | --- | --- |
| +0.7 dB | 0.0 dB | 0.7 dB for 0.07 s |
| +4.6 | 1.0 dB for 1.7 s | 4.6 dB for 0.17 s |
| +9.2 | 6.6 dB for 0.8 s | 9.2 dB for 0.22 s |
| +12.2 | 10.1 dB for 0.3 s | 12.2 dB for 0.23 s |

At 352.8 kHz it is 0.1 to 0.2 dB less deep, for about as long.

## What protects your speakers

Each line is held by a test ([`tests/`](../../host/engine/crates/dsp-overs/tests); `safety.rs` was written before the limiter).

- **Nothing passes full scale**, whatever comes in: noise at +40 dB, squares, clicks, 1e300. The last stage measures what is there and does not trust what was planned.
- **The pulses are limited too**, to −17 dBFS over 3.5 ms. More than that, and the level goes down instead. On music the most we saw was −15.4, for a moment in which the work ran out.
- **Between the samples** it is hardly over either: 0.24 dB at most on all tracks we tried, at every rate from 88.2 kHz. Cutting off leaves up to 1.6 dB at 88.2 kHz.
- **Broken samples** (not a number, infinite, or more than 36 dB over full scale) become silence before anything looks at them, one or many: the music around them is what it would be with silence there. A fault that is less far over is limited like music. A lone one 30 dB over is gone after 0.1 s; after a long overload it can take longer.
- **A jump of the volume** leaves nothing standing: once the loud music is gone, no sample is louder than it came.
- **At the start** comes silence, then music that is limited from its first sample. After a seek, `reset` clears the old music to the last bit.
- **Senseless settings** never make it louder. A ceiling that is no number lets nothing through.
- **What needs no limiter is not touched:** while no sample is over full scale, every bit passes.

## How it works

1. **Pulses.** Take a click and remove everything below 20 kHz from it. What is left is a pulse of about a hundredth of a millisecond, with small waves for 0.8 ms to both sides. Its energy lies between 20.5 and 100 kHz: below 19 kHz there is less than −108 dB of it. Pulled from a peak, it lowers the peak and adds next to nothing that can be heard.
2. **Which pulses?** Peaks stand close together, and each pulse moves its neighbours. The task "bring everything to full scale with the least ultrasound" has exactly one answer. A look-ahead of 3.5 ms is solved again every 0.5 ms, starting from the last answer.
3. **What pulses can not do.** A mean over about 0.1 ms, with the right weights, does not see the pulses at all. So where this mean of the music is over full scale, only a lower level helps, and this is taken first. It is only the case with tones and boosted bass.
4. **A little room.** A clipped master stands at full scale for many samples. There, a few hundredths of a dB of level save nine tenths of the work, so the level gives way a little when the work or the ultrasound gets too much.
5. **The level** then works as in [`limiter-patient`](level.md#the-patient-limiter): down before the peak along a smooth curve, held for 1 to 8 s, and back as slowly. It has one gain for all channels; the pulses are made for each channel by itself.
6. **Below 300 kHz** the peaks between the samples can be much higher than the samples. There the limiter works on a grid 2 or 4 times finer. The samples themselves stay on that grid, and only they go out.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Putting overs above 20 kHz of an upsampled signal; the pulse; the bound; room instead of rounds; the counted work | new here: [`design/`](../../host/engine/crates/dsp-overs/design), [notes](overs-notes.md) |
| The solver: one unknown at a time in the dual of a quadratic task | C. Hildreth, "A quadratic programming procedure", *Naval Research Logistics Quarterly* 4, 1957 |
| Going back and forth between looking for peaks and solving for them | the exchange algorithm of E. Remez, 1934, textbook |
| The mean that sees no pulse | H. Bohman, "Approximate Fourier analysis of distribution functions", *Arkiv för Matematik* 4, 1961; that none is better: L. Fejér, 1915, textbook |
| The smooth way down, the hold that grows | [`limiter-patient`](level.md#the-patient-limiter), ours |
| Raised-cosine edges, Kaiser window, windowed sinc | textbook |
| Threshold in quiet, in the second model | E. Terhardt, "Calculating virtual pitch", *Hearing Research* 1, 1979 |

We know of no patent on moving overs above hearing, but have not searched: check before you sell something with it.

## Open

- **Listening:** not done.
- **Recorded music.** The twelve tracks are synthetic: denser and more regular than real ones, with less in the top octave than many and no reverberation. `overs_study.py` can be run on real masters.
- **Real amplifiers and tweeters** with this ultrasound. We only computed two kinds of bending.
- **The inside of real DACs**: which of them cut above 24 kHz at a high input rate.
- **DSD output.** One trial of 1.7 s with four modulators had no overload. More was not measured.
- Speed on ARM boards.
