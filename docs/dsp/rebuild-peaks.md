# Rebuild peaks: giving back what clipping took

`Status: built and measured by us` (digital measurements, on music and damage we made ourselves, where the truth is known). Nobody has listened yet, and no commercial recording was tried. Code: [`host/engine/crates/dsp-rebuild-peaks`](../../host/engine/crates/dsp-rebuild-peaks/src/lib.rs). Derivations, studies, dead ends: [rebuild-peaks-notes.md](rebuild-peaks-notes.md).

Many masters were made louder by cutting their peaks off, or by bending them over. What was above is gone, and what is left in its place crackles, gets hard, and loses its punch. This process finds out what was done to the file and puts back the peaks that fit best to the music around them. Where it is not sure, it does nothing.

- **It repairs** tops that were cut flat, tops that were rounded, and both when the file was turned down, equalised, filtered, clipped once more or coded as MP3 or AAC afterwards.
- **It leaves alone** most sounds that were made flat on purpose, as long as they play in a mix: square waves, clipped synthesizers, distorted guitars.
- **It can be wrong with an instrument alone in the file** that was driven into a clipper: it changed 36 of 72 such sounds audibly ([below](#what-it-leaves-alone)). A distorted guitar, synthesizer or tube organ playing solo may come out cleaner than it was meant.

**Start:** this is the repair we recommend for a master you know or suspect to be clipped: `source_processes = ["rebuild-peaks"]`, and the volume 6 dB lower. It takes the place of `declip` and the `declip-adaptive` pair; use one of them: [which one](source-care.md#which-repair-for-clipped-peaks).

## What it does for the sound

Twelve kinds of made music, 44.1 kHz, 16 bits, seed 31. It was used for one decision only, the last, which left these two damages as they were ([a slight, broad curve](rebuild-peaks-notes.md#rounded-tops)); seed 71, used for none on damaged music, gives −21.2 → −29.3 dB for peaks cut by 6 dB and −15.4 → −31.5 for rounded ones. The peaks go 1, 3 or 6 dB over the ceiling. Error at the damaged samples, relative to the music there, in dB; lower is better. Mean of the twelve; none is left out. A second check, with nine other kinds of music and other seeds, gave −35.2, −31.2 and −26.3 dB for 1, 3 and 6 dB cut flat at full scale: the table beside the other repairs is [here](source-care.md#which-repair-for-clipped-peaks).

| What was done | Over | The file | `declip` | `rebuild-peaks` |
| --- | --- | --- | --- | --- |
| cut flat | 1 dB | −23.9 | −30.6 | **−33.8** |
| | 3 dB | −17.7 | −26.1 | **−34.5** |
| | 6 dB | −13.6 | −21.2 | **−28.6** |
| rounded from 0.6 up | 1 dB | −25.2 | −25.2 | **−33.1** |
| | 3 dB | −20.9 | −20.9 | **−37.5** |
| | 6 dB | −15.8 | −15.8 | **−32.1** |
| rounded all the way (three other curves) | 3 dB | −20.3 | −20.3 | **−27.7** |
| | 6 dB | −15.7 | −15.7 | **−23.9** |
| cut, then a low-pass, equaliser or DC blocker, or cut at four times the rate | 3 dB | −17.5 | −17.5 | **−25.9** |
| | 6 dB | −13.7 | −13.7 | **−25.3** |
| cut, then MP3 at 320 kbit/s (one channel) | 6 dB | −14.1 | −14.1 | **−26.1** |
| cut, then AAC at 256 kbit/s (one channel) | 6 dB | −17.6 | −17.6 | **−23.5** |

**Can you hear it?** Two rough models of hearing, over the whole signal with full scale at 100 dB SPL. The first weighs the error against what the music masks: above 0 dB it is plainly audible, below −10 hardly, below −20 not. The second counts how much of the time the level changes by more than 1 dB somewhere along the ear.

| | Over | Error to masking: file, `declip`, this | Time changed: file, `declip`, this |
| --- | --- | --- | --- |
| cut flat | 1 dB | −24, −29, −31 dB | 1.5, 0.4, 0.2 % |
| | 3 dB | −13, −21, −27 dB | 6, 3, 2 % |
| | 6 dB | −3, −11, −18 dB | 31, 17, 9 % |
| rounded from 0.6 up | 1 dB | −22, −22, −26 dB | 5, 5, 3 % |
| | 3 dB | −14, −14, −26 dB | 12, 12, 3 % |
| | 6 dB | −6, −6, −21 dB | 39, 39, 9 % |
| filtered after cutting | 6 dB | −3, −3, −13 dB | 34, 34, 12 % |

- **At 1 dB** you hear the damage only on a voice alone, speech and bass, and both repairs remove it. With full arrangements nobody hears it, before or after.
- **At 6 dB** the file is audibly damaged with nearly every kind of music. Chords, strings, piano, plucked strings, cymbals and jazz come back to where hardly anything is heard (−14 to −36 dB to masking; plucked strings and jazz still differ 5 to 6 % of the time). Rock, drums and electronic music gain little by ear: the noise-to-mask figure falls by 1 to 4 dB, from −15 to −22 dB, where little was heard to begin with.
- **Bass is the hard case.** At 6 dB over, 14 % of its samples are gone, in gaps longer than anything around them can fill: −12 → −19 dB, the same as `declip`. The first view puts the rest near the edge of hearing (−4 dB, from +10); the second says 58 % of the time still differs. We believe the second.

By kind, 6 dB over, error at the damaged samples:

| | Cut flat: file, `declip`, this | Rounded: file, this |
| --- | --- | --- |
| chords | −14.9, −23.8, **−42.8** | −18.2, **−35.0** |
| strings | −14.0, −19.9, **−40.5** | −15.6, **−32.2** |
| piano | −13.7, −22.0, **−40.3** | −16.0, **−53.1** |
| speech | −12.4, **−38.8**, −36.6 | −13.9, **−34.4** |
| cymbals over chords | −15.5, −19.5, **−30.1** | −17.9, **−30.2** |
| plucked strings | −13.3, −19.2, **−28.1** | −15.3, **−51.1** |
| jazz | −14.4, −18.2, **−26.7** | −16.2, **−32.8** |
| a voice alone | −11.1, **−28.8**, −24.4 | −12.3, **−30.6** |
| rock | −14.6, −16.4, **−19.6** | −16.7, **−21.0** |
| electronic | −14.3, −15.1, **−19.2** | −17.2, **−22.9** |
| bass | −12.0, **−19.6**, −19.0 | −13.2, **−21.2** |
| drums | −13.1, −13.3, **−15.8** | −17.4, **−20.2** |

## What it leaves alone

A synthesizer that was driven into a clipper, alone in a file, **is** the same signal as a recording clipped by a few dB. No program can tell them apart. In a mix it hardly happens, because the ceiling of one instrument is not the ceiling of the mix.

| Sounds with nothing to repair, 44.1 kHz | `declip` | `rebuild-peaks` |
| --- | --- | --- |
| 49 sounds: music, limited music, synthesizers, mixes with a clipped guitar, a square lead or a clipped drum bus | 7 changed audibly | 3 changed audibly, 2 more by less than can be heard. The three are instruments alone |
| the hardest: 72 distorted instruments alone in the file | 35 changed audibly | 36 changed audibly |

"Audibly" is a model's word: the change rises over what the music masks. None of the clean music, the limited masters or the mixes was changed audibly.

- **How hard it was driven decides.** Hard clippers: 23 of 24 instruments were changed at a drive of 1.5 to 3 times, 2 of 12 at 8 times. Round ones (tanh): 10 of 24 and 1 of 12.
- **A lone tube organ** was "repaired" by up to 5.7 dB. Neither `declip` nor `declip-adaptive` touched that one.
- **A sample one step under a flat ceiling stays as it is**, bit for bit. Where a dither spread the ceiling over some steps, or too few samples were cut to tell, samples that near to it count as cut.

Every decision carries a confidence and its reasons (`RebuildPeaks::evidence`, `tally`): ceiling found or not, how many tops, how straight, the curve, the part of the sound that lies there, and how many windows spoke for and against it.

## What you pay

- **Headroom.** Peaks come back up to as high as they were, never more than 6 dB over the sample in the file. Turn the volume down by as much as the master was cut: 1.1, 3.0 and 6.0 dB over the file's largest sample for damage of 1, 3 and 6 dB, the same between the samples. **6 dB is enough for all.** Without the room the [limiter](level.md) or the last step takes the peaks down again: no louder than before, but nothing gained.
- **A wait of 1.7 s.** It listens to the music around a peak before it judges. The start and a jump take a moment longer, because 1.7 s are worked through first: 0.1 to 0.6 s for stereo on our machine, most for rounded peaks at 192 kHz. Two tracks at the same rate follow without a gap. Where the next track has another rate, the last 1.7 s are worked through in blocks of 40 ms while the music before them still plays.
- **Work.** 5 to 20 % of a core for each channel, most for rounded peaks at high rates: [cost](#cost). `declip` takes 0.2 %, `declip-adaptive` 1 %.
- **Where `declip` is better:** steady test tones. One, two or three pure tones that lie at the ceiling for more than 22 % of the time look like a clipped synthesizer, and are left alone; `declip` restores them (−7 → −31 dB for one tone at 6 dB over). Voice and speech cut hard: `declip` is up to 4 dB nearer, both inaudible except a voice cut by 6 dB, where both leave the same rest (−6 dB to masking).
- **What it does not do:** peaks that a *limiter* turned down without bending them; damage under about 0.4 dB, or 0.7 dB from a curve that is soft all the way, because voices nobody clipped look like that; a curve in drums, rock and bass that was mild (3 dB) or soft all the way: it is not sure there and leaves them. Bass behind a DC blocker that was cut a second time.

## Cost

Processor time of one channel in % of one core of an i9-12900K; mean of twelve kinds of music, and the dearest kind (at 705.6 kHz four kinds). A second run, on a busy machine and without the last step of optimisation, gave 12 % on average and 25 at worst.

| | 44.1 kHz | 96 kHz | 192 kHz | 705.6 kHz |
| --- | --- | --- | --- | --- |
| clean music | 5, 10 | 7, 11 | 7, 12 | 8, 11 |
| cut flat by 6 dB | 6, 12 | 9, 16 | 9, 16 | 10, 12 |
| rounded, 6 dB | 10, 12 | 14, 15 | 17, 20 | 14, 16 |
| cut at four times the rate | 9, 14 | | | |

The worst we could build, a bass cut by 14 dB with every top tilted, takes 21 % (`cargo test --release -p dsp-rebuild-peaks --test realtime -- --nocapture`). So stereo needs 10 to 50 % of a core.

Each hop of 23 ms is worked on when it is complete; its longest call took 10 to 18 ms, 25 to 33 ms while other programs ran. The engine's buffer must hold at least 100 ms, as it does. Nothing is allocated while it runs. Memory: about 25 MB for a channel, the program included.

## In the player

```toml
[output.speakers]                            # with its other settings
source_processes = ["rebuild-peaks"]         # ahead of the filter, on the samples of the file
processes = ["limiter-patient"]              # behind it: the volume makes room, the limiter catches the rest
```

- It stands in `source_processes` only; the host refuses it in `processes`, where no top is flat any more.
- It works at 44.1 and 48 kHz, at 2, 4, 8 and 16 times these, and at lower rates from 8 kHz on. It refuses others, such as 64 or 144 kHz; the host passes music of such a rate through untouched. It works on what a file has in common with 44.1 or 48 kHz first; from 88.2 kHz on the peaks are rebuilt at 88.2 or 96, and the samples between them follow.
- Each channel judges for itself.
- By hand on raw 64-bit files of one channel: `cargo run --release -p dsp-rebuild-peaks --example rebuild -- 44100 in.f64 out.f64 why`.

## How it works

1. **Look.** Windows of 1.7 s, one decision every 0.56 s.
   - *Was it cut?* A natural top is round. It looks for tops that are straight, asks whether they lie at one level where samples crowd, and if they do not, whether a gentle filter brings them to one: that was the equaliser. A second ceiling at full scale is looked for beside the first.
   - *Was it bent?* It asks which curve, undone, makes the spectrum of the loudest moments most like music: a curve fills the valleys between the partials with distortion, and the right one empties them.
   - *Was it meant?* Sounds that lie at their ceiling most of the time, or always for the same part of it, or consist of steps, were made so.
   - Windows that agree build trust, one that speaks against it takes twice as much away.
2. **Undo the curve**, sample by sample.
3. **Rebuild what was cut.** A short piece of music is a random signal with a certain spectrum. That spectrum, the samples that are left, and the fact that the cut ones were at least as large as the ceiling give a probability for every way the music could have gone. It takes the **mean** of them all. The most probable one, which `declip` takes, lies on the ceiling too often.
4. **Choose the model.** A fine spectrum with single partials suits chords; a smooth one suits speech, bass and drums. Now and then it hides a few tops of the same music that were *not* cut, lets both models restore them, and believes the one that does better.
5. **Bounds, whatever the above says:** a rebuilt sample is never smaller than the one in the file, never on the other side, never more than twice as large. Samples that are not a number, infinite or above 16 are silence.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Music as a Gaussian signal with a spectrum, found by turns with the missing samples | A. Dempster, N. Laird, D. Rubin 1977 (EM); for clipped sound Ç. Bilen, A. Ozerov, P. Pérez 2015 |
| The mean under bounds, by expectation propagation | T. Minka, UAI 2001; J. Cunningham, P. Hennig, S. Lacoste-Julien, [arXiv 1111.6832](https://arxiv.org/abs/1111.6832) |
| The most probable values by prediction, for comparison | A. Janssen, R. Veldhuis, L. Vries 1986, as in `declip` |
| Undoing an unknown curve by what the signal should look like | A. Taleb, J. Solé, C. Jutten, IEEE Trans. Signal Processing 49(5), 2001 |
| Non-negative least squares; Levinson's recursion; conjugate gradients with a preconditioner | C. Lawson, R. Hanson 1974; textbooks |
| Straight tops, levelling them, two ceilings, the convex basis of curves and its price, trust and doubt, hiding whole tops to choose a model, the mean in place of the most probable value | new here: [notes](rebuild-peaks-notes.md) |
| The survey of declipping methods | P. Záviška and others, [arXiv 2007.07663](https://arxiv.org/abs/2007.07663), 2021 |
| Masking, level differences | E. Terhardt 1979; J. Johnston 1988; H. Fastl, E. Zwicker, "Psychoacoustics": [`score.py`](../../host/engine/crates/dsp-rebuild-peaks/design/score.py) |

**Left out on purpose:** a model that shares spectral shapes between all moments of a piece. There may be patents on restoring sound that way. We could not search for patents.

## Open

- **Real recordings and listening.** Everything here is made music. Real masters pass several clippers, limiters and converters; start with an album that exists in a loud and a quiet edition.
- **Left and right together.** Both channels are usually cut by the same machine; judging them together would settle doubtful moments and keep the image steadier. The engine has the interface for it (`LinkedProcess`).
- **Bass and drums.** Told the true spectrum, the same method would come to −27 dB where it now reaches −21 to −23: the room is in knowing the spectrum.
- **The holes that MP3 and AAC leave** above 16 kHz and their swirling: not looked at.
- **ARM boards:** not measured.
