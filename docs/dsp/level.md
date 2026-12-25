# Level: volume, limiter, headroom

`Status: built and measured by us` (digital measurements on synthetic music). Code: [`host/engine/crates/dsp-level`](../../host/engine/crates/dsp-level/src/lib.rs). Studies, tables and dead ends: [level-notes.md](level-notes.md).

A CD can hold samples that all fit and a waveform between them that does not. Upsampling makes those hidden peaks real. About half of modern CD tracks then go over full scale, some by more than 4 dB. This part does three things about level:

- **Volume** without clicks, at any speed of the knob.
- **A limiter** at the end of the chain, so that no sample ever leaves above full scale.
- **Advice**: how much room to leave, so that the limiter stays idle.

**Start:** volume at **−3 dB** and `limiter-patient`. At −3 dB 99 of 100 tracks of our library stay under full scale, and the limiter leaves them unchanged.

## The choices

### The limiter

| Name | What you gain | What you pay | ns per sample, 705.6 kHz |
| --- | --- | --- | --- |
| **`limiter-patient`** | one gain for left and right, so the image stands still; back 0.2 s after one stray peak; steady level when peaks keep coming | dense, clipped music plays 1 to 4 dB softer; a peak on one side turns both down | 1.5 idle, 1.7 busy |
| `limiter-patient-separate` | the same, each channel by itself: 0.2 to 0.4 dB louder on dense music | the image leans by up to 2 to 3 dB while one side is turned down | 1.7 idle, 2.0 busy |
| `limiter-quick` | loses less level on loud music than the patient and the steady ones: 1.0 dB on average, not 1.6 | the level moves on every loud beat; 8 % of the moments are over the masking threshold, against 1.7 % with `limiter-patient` | 1.1 idle, 1.8 busy |
| `limiter-steady` | does not move with the beat; with `limiter-keep` the least distortion on dense music of those that add no ultrasound | one single peak turns its side down for 4 s | 1.1 idle, 1.8 busy |
| `limiter-keep` | goes down for the loudest peak so far and stays there: after that peak the level never moves again | one single peak turns its side down until the stream ends, over all its tracks (with `quick_pause = true` also only until a pause) | as `limiter-steady` |
| `limiter` ([basic parts](../../host/engine/crates/dsp-basic/src/limiter.rs)) | the simplest code, 1.5 ms delay instead of 5; 0.6 dB lost on average, the least of those that add no ultrasound | moves on every beat too; 20 % of the moments are over the masking threshold | 3.9 idle, 5.0 busy |
| none | no delay, no change of level | peaks are cut off, which is distortion | 0 |
| `limiter-ultrasonic` ([its own page](overs.md)) | keeps the most level of loud music, 0.3 dB lost on average: peaks move above 20 kHz | adds ultrasound; 15 ms of delay; a hard bass hit can bring audible distortion for a moment; no use below 88.2 kHz | 1.8 idle, up to 10 busy |
| `limiter-crest` ([how](#the-crest-limiter)) | the mildest worst moment in our comparison; 0.8 dB lost on average | adds ultrasound; volume and pause answer 0.16 s later; back up by only 0.7 dB a second; no use below 88.2 kHz | 3 idle, up to 12 busy |

The averages in this table are over the eight loud tracks of the [next one](#loud-masters-who-picks-which), by the same model.

Every limiter here lets nothing past full scale, changes no bit while nothing goes over, and allocates nothing while it runs. Those without a delay in the table have 5 ms. The player takes the delay off again, so the position it shows is right.

#### Loud masters: who picks which

Three of them for loud, clipped music at or near full volume. With the volume at −3 dB hardly any track goes over, and then all three do nothing.

| | **`limiter-patient`** | `limiter-ultrasonic` | `limiter-crest` |
| --- | --- | --- | --- |
| **Take it if** | you want the safe start; **always** if the output is 44.1 or 48 kHz, or the DAC cuts at 24 kHz | the level matters most to you | you want the mildest worst moment, and 0.16 s until the volume answers is no bother |
| Level lost, mean / worst track | 1.60 / 3.80 dB | **0.31 / 1.03** | 0.80 / 1.72 |
| Level moves, mean / worst track | 0.46 / 1.26 dB | **0.12 / 0.49** | 0.26 / 0.76 |
| Distortion against the masking threshold, 99 of 100 moments, mean / worst track | −6 / +15 dB | **−26** / −2 | −25 / **−6** |
| The same in the worst moment of all | +17 dB | +8 | **−3** |
| Ultrasound, worst 3.5 ms (cutting off: −20.8) | **−22.7 dBFS** | −19.2 | −22.1 |
| Peaks that come back behind a DAC that cuts at 24 kHz | **0 dB** | up to 2.7 | up to 2.2 |
| Delay | **5 ms** | 15 | 162 |
| Most work at 705.6 kHz, both channels | **0.3 % of a core** | 1.4 | 1.7 |

Eight synthetic tracks of 3 s at 352.8 kHz, other ones than below, and a model of masking: over 0 dB the model counts the error as audible. Nobody has listened yet.

- **Behind a DAC that cuts at 24 kHz** the pulses are gone and the peaks are back, 2 to 3 dB over full scale with both new limiters. If it has no room for them it cuts them off. There, and wherever something behind the host brings the music down to 44.1 or 48 kHz, take `limiter-patient`.
- **At 44.1 and 48 kHz output** there is no room above hearing: both new ones only turn down, like `limiter-patient`, but with more delay.
- **The "worst moment" depends on the music.** At 88.2 kHz it is +0.6 dB for `limiter-crest`, +10 for `limiter-ultrasonic` and +19 for `limiter-patient`. On twelve other test signals, with the older model of [the notes](level-notes.md#the-limiter-study), `limiter-crest` reached +5 dB and `limiter-patient` +17.
- **Between the samples** `limiter-crest` can be 0.7 dB over at 88.2 kHz and 0.07 at 352.8; `limiter-ultrasonic` 0.02 and 0.24; `limiter-patient` 0.33 and 0.04.

**Measured on music-like signals.** Three synthetic masters at 352.8 kHz. "Distortion" is the error that masking by the music does not cover, 99th percentile over time; above 0 dB the model counts it as audible. "Level" is the mean loss, "Moves" how much the level goes up and down.

| | Dance, clipped, peaks +4.4 dB | | | Pop, peaks +1.4 dB | | | Hardly touched, +0.7 dB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| | Distortion | Level | Moves | Distortion | Level | Moves | Distortion |
| **`limiter-patient`** | **−9.3 dB** | −3.6 dB | 0.6 dB | −15.2 dB | −1.1 dB | 0.4 dB | −19 dB |
| `limiter-patient-separate` | −8.8 | −3.2 | 0.7 | −15.5 | −0.9 | 0.5 | −20 |
| `limiter-steady` | −10.1 | −3.5 | 0.7 | −18.2 | −1.0 | 0.3 | −19 |
| `limiter-keep` | −11.1 | −3.6 | 0.8 | −18.2 | −1.0 | 0.3 | −19 |
| `limiter-quick` | +3.5 | −1.1 | 1.0 | −4.2 | −0.2 | 0.3 | −19 |
| `limiter` | +2.8 | −0.5 | 0.6 | −6.6 | −0.1 | 0.2 | −20 |
| cutting off | +3.9 | 0.0 | 0.0 | −16.1 | 0.0 | 0.0 | −40 |

- **Few and small overs** (pop, hardly touched): cutting off at the high rate leaves −16 and −40 dB, the limiters −4 to −20.
- **Dense overs** (dance): `limiter-patient` leaves about 13 dB less distortion than cutting off, for 3.6 dB of level.
- **Turning down by 3 dB** leaves no distortion at all in the last two tracks, and overs of 1.4 instead of 4.4 dB in the first.

**Left and right.** A limiter that works on each channel by itself turns down only the side that is over; for that time the music leans to the other side. `limiter-patient` gives both the smaller gain. Each cell: `limiter-patient` / `limiter-patient-separate`. "Apart" is the largest difference between the gains of the two channels:

| | Apart, dB | Apart by over 1 dB | Level, dB | Distortion, dB |
| --- | --- | --- | --- | --- |
| Dance, peaks +4.4 dB | 0.1 / 2.1 | never / 26 % of the time | −3.6 / −3.2 | −9.3 / −8.8 |
| Rock, +1.8 dB | 0.0 / 1.6 | never / 5 % | −1.6 / −1.4 | −16.0 / −14.8 |
| Pop, +1.4 dB | 0.0 / 1.0 | never / never | −1.1 / −0.9 | −15.2 / −15.5 |
| Dance, right side 3 dB softer | 0.1 / 3.0 | never / 97 % | −2.8 / −1.7 | −7.1 / −9.2 |
| Rock, right side 3 dB softer | 0.0 / 1.7 | never / 65 % | −1.2 / −0.6 | −14.4 / −18.7 |
| Pop, right side 3 dB softer | 0.0 / 0.8 | never / never | −0.6 / −0.3 | −16.0 / −18.9 |

With one side softer the separate limiter leaves 2 to 4 dB less distortion and up to 1.1 dB more level, because it does not touch the soft side; with one gain the balance stays. With mono, or one channel silent, `limiter-patient` does exactly what the limiter for one channel does. In the player it stands before the quantiser, and for DSD before the modulator.
The separate one suits two independent channels, such as two mono recordings side by side. The quick, the steady and the basic limiter work on each channel by itself; in the dance track their gains differ by up to 4.4, 1.6 and 3.1 dB.

### The volume

| Type | A change takes | A full mute of a loud bass note | ns per sample, still / moving |
| --- | --- | --- | --- |
| **`volume::Volume`** | 100 ms | 19 dB or more under the threshold of hearing | 0.2 / 5 |
| `fader::Fader` | 10 ms | a soft tick, 44 to 51 dB over the threshold in quiet | 0.3 / 1.4 |
| a jump, for comparison | 0 | a click, 58 to 61 dB over | |

Full scale at 100 dB SPL, tones of 40 to 300 Hz, masking by the note itself not counted. Above 1 kHz the fader's tick shrinks to 15 dB over, at 4 kHz it is 8 dB under. Start: `Volume`, for those 19 dB. `Fader` answers ten times faster, for example for a jog wheel or an automatic fade that sends its own steps.

Both follow any storm of commands without a click, never leave the range of what was asked for, and are one exact multiplication at rest. At 0 dB they change no bit. They are types for a programmer, not options in the player's list: the engine core has its own simple ramp of 20 ms
(a straight line, up to 44 dB over the threshold for a step of 20 dB; one of 30 ms measured 25 to 33 dB over it for tones up to 1 kHz), or, with `changes = "in-buffer"`, [a change of 6 to 90 ms](quiet-changes.md) that stayed under the threshold in our model. With [loudness](loudness.md) on, the volume in the player is `Volume`, with bass and treble moving along.

### How much room to leave

| Volume | 0 dB | −0.5 | −1 | −2 | −3 |
| --- | --- | --- | --- | --- | --- |
| Tracks still over full scale | 54 % | 26 % | 14 % | 3.7 % | 1.0 % |

One library of 1243 tracks, [measured by us](../research/dsp/11-level-headroom-eq-convolution/intersample-peaks-measured.md); another will differ. The highest peak known to us is +7.7 dB, one in [107,000 tracks](https://archimago.blogspot.com/2025/08/a-look-at-music-library-how-much.html).

1. **Nothing known about the track:** −3 dB. With a minimum-phase filter −5.4 dB, because it moves peaks. An equaliser that boosts needs its boost on top.
2. **A true peak known** (from a scan): minus the peak, minus 0.3 dB. `LevelSettings` does this by itself and turns down only the tracks that need it. The 0.3 dB is there because four filters gave the same track peaks up to 0.6 dB apart. A scan through your own filter needs no margin.
3. **The limiter was busy:** turn down by what `deepest_db()` says. Then the same music passes untouched.

`Analyser::new` estimates the true peak on an eightfold grid. `Analyser::through` measures the largest **output sample** of a chain you supply, including the tail. Allow room for reconstruction in the DAC.

`LevelSettings` accepts ReplayGain and Opus tags or a scan. Track and album each fall back to the other for missing loudness and for a missing peak, independently. One album gain preserves the differences between tracks. A peak guard using individual track peaks can still turn one track down further. The default target is −18 LUFS. A missing loudness gives −6.3 dB when levelling is on.

The fixed settings give −3.0523 and −6.0626 dB. Two zero ends bypass the gain stage, with mute still available. There are PCM offsets for ten DAC families, polarity reversal and a counter for finished DSD (`sacd::DsdWindows`) that checks the peak rule of the Super Audio CD.

## What protects your speakers

Each line is held by a test ([`tests/safety.rs`](../../host/engine/crates/dsp-level/tests/safety.rs)).

- **At the start** a limiter gives silence for as long as its delay, then music that is limited from its first sample. `fade_in` lets a volume come up from zero.
- **At a rate change** the program makes new parts for the new rate; they start empty. After a jump in the track, `reset` clears the old music to the last sample.
- **Broken samples** (not a number, infinite) become silence. Absurdly large ones are limited like any other (`limiter-crest` and `limiter-ultrasonic` make silence of what is more than 36 dB over), so the limiters never pass full scale. A volume may, so put it before the limiter.
- **Senseless settings** never make it louder. A ceiling that is no number lets nothing through; a volume ignores a command that is no number; a loudness figure or an end of the volume range that is no number mutes.
- **A damaged tag** cannot blast: no track is turned up by more than 12 dB, whatever its loudness tag says.
- **What it does not do:** full scale is still loud. If your amplifier has no volume of its own, set the upper end of the volume range so that full scale is bearable.

## How it works

### The patient limiter

1. The signal is cut into steps, 44,100 or more a second. For each step: by how many dB is its largest sample, of either channel, over?
2. The gain goes down **before** the peak, along a smooth curve of 5 ms, and is low enough when the peak comes.
3. It stays down for as long as the limiter has been busy lately, at least 50 ms, at most 5 s, and takes about as long to return. So a stray peak is over at once, and a track that is over on every beat gets one steady level. Being busy is forgotten ten times slower than it is learned.
4. A smooth curve (a cubic B-spline) through the gains of four neighbouring steps gives the gain of every sample.

**Why nothing gets past.** The gain of a sample is a mean of step gains, and every one of them has seen the sample's own step, so each is low enough. A mean of numbers that are low enough is low enough. The final clamp takes only the last bit of rounding.

**For a DSD modulator** the same limiter works with 1.0 read as 50 % modulation. `LimiterSettings::MODULATOR_WITH_PEAKS` lets peaks of up to about 20 ms pass to 20/28 of full modulation, the most the SACD book allows (+3.10 dB). Only for a modulator that is stable there.

### The quick and the steady limiter

The same idea with 1 ms steps, a fixed hold and a fixed return of 160 ms. `limiter-quick` holds the lowest gain that was needed in the last 40 ms. `limiter-keep` never forgets a reduction until `reset`. `limiter-steady` also looks back 4 s in blocks of 0.1 s, so every reduction holds for 4.1 to 4.2 s. The turn-down starts gently: a step just before a peak is already lowered a little, more so the higher the peak. The steps are fixed in time, so the cost per sample hardly depends on the rate.

A tone at a quarter of the source rate with every sample at full scale is 3.01 dB over between the samples. With faded ends `limiter-steady` turns it down by 3.01 dB, and a half-scale impulse 4 s later by 3.01 dB too. If the tone starts at once, a steep filter overshoots there, and the reduction is 3.15 dB at 16 times the rate and 3.21 dB at 8 times.

`KneeLimiter::meter` counts samples over full scale and runs of them. The patient limiter counts events that are its shortest hold apart, and reports the first over even if the block ends part way through a step. A channel that is left out of a call goes on in silence.

### The crest limiter

1. The music is cut into frames of about 10 ms, each cut up to 2 ms early if that spares a peak.
2. **Tips off.** For each channel by itself, pulses with next to nothing below 20 kHz are subtracted at the highest peaks. In each frame a correction may have 0.42 of full scale at any sample and 0.022 as root mean square (−33 dB). It takes at most 12 rounds and a fixed amount of work. What is left is measured, not assumed.
3. **One gain for all channels** does the rest: a cubic B-spline through one gain per frame. Each gain is low enough for its own frame and the three behind it. Peaks further ahead, up to 160 ms, count less the further away they are, so the way down is smooth.
4. **Back up** by 0.7 dB a second, at once only in silence. So after a loud passage, or after the volume was turned down, the music stays softer for some seconds; never louder.
5. If the gain is already low enough for a peak, only as much of the correction goes in as is still needed.

A long tone or a boosted bass over full scale is not a tip: there the gain does it all.

### The volume

`Volume`: gain = target minus what is still missing of each change under way. The way is a polynomial of degree 9 with four zero derivatives at both ends. Below 75 ms no shape helps with bass; a full mute of a 100 Hz tone in 100 ms measured, for a jump, a straight line and this curve: 76, 41 and 5 dB over the threshold
with full scale at 110 dB SPL. `Fader`: a B-spline through the averages of what was asked for in each 2.5 ms.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Highest peak in a window, then a smooth mean, then a matching delay | G. Luff, [*Designing a straightforward limiter*](https://signalsmith-audio.co.uk/writing/2022/limiter/), 2022; the article, not its code |
| Gain once per step with a B-spline; the proof; hold that grows with the busy spell; all times | new here: [`limiter_study.py`](../../host/engine/crates/dsp-level/design/limiter_study.py) |
| Pulses above 20 kHz with a limit for each frame, behind them one slow gain (`limiter-crest`) | new here; the pulse is a Kaiser-windowed sinc taken from a click, textbook. We know of no patent on it, but have not searched |
| Knee that acts only before a real peak; limiter-quick and -steady | new here, see the [notes](level-notes.md) |
| Shape and length of the volume ramp | smoothstep polynomials are textbook; the choice is new here: [`ramp_study.py`](../../host/engine/crates/dsp-level/design/ramp_study.py) |
| Fixed volumes −3.05 and −6.06 dB: a tone at a quarter of the rate peaks √2 over its samples | S. H. Nielsen and T. Lund, "0 dBFS+ Levels in Digital Mastering", AES 109, 2000; [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770), Annex 2, for the last 0.04 dB |
| 0 dB of DSD = 50 % modulation; peaks to 20/28; slow average to +1.51 dB | Philips and Sony, *Super Audio CD System Description, Part 2*, v2.0, 2004, Annex D |
| 20 ms of grace | new here: [`sacd_study.py`](../../host/engine/crates/dsp-level/design/sacd_study.py) |
| Loudness, gates, channel weights, true peak | ITU-R BS.1770-5, Annex 1 and 2; test signals from [EBU Tech 3341](https://tech.ebu.ch/publications/tech3341) |
| The loudness filter at other rates than 48 kHz | the bilinear transform there and back, textbook; within 0.017 dB of the printed curve up to 768 kHz |
| Tags, −18 LUFS, album as one long track | the ReplayGain 2.0 specification (Hydrogenaudio); [RFC 7845](https://www.rfc-editor.org/rfc/rfc7845), 5.2.1, for Opus |
| Room for unknown tracks, for sample peaks, for minimum phase | [our surveys](../research/dsp/11-level-headroom-eq-convolution/intersample-peaks-measured.md) |
| Level of DSD against PCM per DAC; the two fixed volumes and "both ends 0 = bypass" as settings | [HQPlayer's manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, sections 2.14 and 4.2 |
| Threshold of hearing; masking in the study | ISO 389-7:2005; Bark scale and straight slopes, textbook |

These parts do the same jobs as HQPlayer's publicly documented volume control, soft-knee limiter, limited counter, adaptive gain and PCM gain compensation. One [public measurement](https://sautium.net/hqplayer/atlas/) of it (the level still down 4 s after a tone) is matched by `limiter-steady`; `limiter-patient` is within 0.12 dB of full level by then.

## Which limiter, which volume

| | Limiter | Volume | Checked against |
| --- | --- | --- | --- |
| Recommended | `limiter-patient`, stereo link, SACD peaks | `Volume`, 100 ms | 80-bit direct calculation, within 4·10⁻¹⁴ |
| Quick | `limiter-quick`, `limiter-steady` | `Fader`, 10 ms | the limiters: a slow calculation from the rules, within 10⁻¹³; `Fader`: exact fractions, within 2·10⁻¹⁶ |

`limiter-patient` is the recommended start for two reasons: on dense overs it distorts 13 dB less than `limiter-quick`, and left and right have one gain. `limiter-steady` distorts 1 to 3 dB less on the dense tracks, on each side by itself. After a single peak it keeps the level down for 4.4 s, `limiter-patient` for 0.26 s. At 705.6 kHz each of them takes 0.12 to 0.14 % of a core per channel.

## Open

- Recorded music: the figures come from six synthetic tracks and a simple masking model. `limiter_study.py` can be run on real masters.
- Listening comparisons.
- Real DACs, amplifiers and tweeters with the ultrasound of `limiter-ultrasonic` and `limiter-crest`.
- Speed on ARM boards.
- The share of tracks over full scale in **your** library.
- Peaks between the samples inside the DAC. At 16 times the CD rate at most 0.04 dB is left to find; at lower rates more.
