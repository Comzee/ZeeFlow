# Loudness: music that stays whole at low volume

`Status: built and measured by us` (digital measurements and models of hearing, on music-like signals). **Nobody has listened to it yet**, and every figure about balance comes from models. Code: [`host/engine/crates/dsp-loudness`](../../host/engine/crates/dsp-loudness/src/lib.rs). Derivations, tables, dead ends: [loudness-notes.md](loudness-notes.md).

Music is mixed loud, at about 75 to 85 dB SPL. Most people play it 20 to 40 dB softer. Then it is not only softer: the bass goes first, because the ear needs far more level there to hear anything, and then the finest treble, because it is the softest part of most music. This part takes the place of the volume and gives back what is lost.

1. Turn the music up until it sounds as loud as it should. Once.
2. In the sound settings choose **Loudness → This volume is right**.
3. Turn it down as you like. Bass and treble follow the volume, and you hear the choice at once. At the volume you named and above it nothing is changed, not one bit.

## The choices

| Choice | What you gain | What you pay |
| --- | --- | --- |
| **Off** | the plain volume, exactly as before there was a choice | 20 dB down the bass below 60 Hz is 9 dB short of its place in the music, the treble above 8 kHz 6 dB |
| **This volume is right** (`here`) | the same two are 2 and 1.5 dB short, and the middle stays as loud as the volume says | **peaks are higher than the volume suggests**: 20 dB down those of music fall by 16 dB, and 40 dB down a 30 Hz tone is 17 dB over it; 60 to 250 Hz can come out 1.7 dB too strong; phase turns by up to 44 degrees in the bass; the noise of a recording above 5 kHz comes up with the music |
| Right at −14.5 dB (`from-14.5`) | the same, as remembered over a restart | |

Start: off, because only you know what volume is right. It is meant for a DAC that goes into an amplifier or active speakers whose own volume stays where it is. If you turn the amplifier down instead, the host knows nothing of it, and nothing happens.

### What it does

Gain against the plain volume, dB, by how far you are under the right volume:

| | 20 Hz | 30 | 50 | 80 | 100 | 200 | 500 Hz | 1 kHz | 3 | 6 | 8 | 10 | 16 kHz |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10 dB | 8.6 | 7.4 | 5.3 | 3.2 | 2.4 | 0.8 | 0.1 | −0.1 | −0.5 | 0.4 | 1.7 | 2.8 | 4.6 |
| 20 dB | 13.4 | 12.1 | 9.6 | 6.8 | 5.4 | 2.2 | 0.4 | −0.1 | −0.9 | 1.7 | 4.0 | 5.6 | 8.0 |
| 30 dB | 16.4 | 15.0 | 12.4 | 9.3 | 7.8 | 3.7 | 0.7 | −0.1 | −1.1 | 3.4 | 6.2 | 8.0 | 10.5 |
| 40 dB | 18.6 | 17.2 | 14.5 | 11.4 | 9.8 | 5.1 | 1.1 | −0.2 | −1.2 | 5.0 | 8.0 | 9.9 | 12.4 |

If the right volume is close to the ceiling (`volume_max_db`), there is less room: less than this in the first 20 dB, for example 5.0 instead of 8.6 dB at 20 Hz and 1.2 instead of 2.8 at 10 kHz, 10 dB down. With 5 dB of room above the right volume nothing is held back.

### Does it fit music?

How much each band has too much (+) or too little (−) against the middle of the music, in dB of gain, compared with the same piece at the right volume. Mean over 18 music-like pieces that the curve was not fitted on, listening levels of 72 to 84 dB SPL and four views of hearing ([which](loudness-notes.md#the-ruler)). The last column is the error over all bands, pieces and models:

| | 20–60 Hz | 60–120 | 120–250 | 250–500 | 0.5–1 k | 1–2 k | 2–4 k | 4–8 k | 8–16 kHz | rms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **10 dB down**, nothing | −4.8 | −3.1 | −1.4 | −0.5 | 0.0 | 0.0 | 0.2 | −0.7 | −3.2 | 1.32 |
| shelves of [`dsp-tone`](tone.md#loudness) | −1.5 | −0.2 | 0.3 | 0.2 | 0.1 | −0.1 | 0.1 | −0.8 | −2.6 | 0.90 |
| this | −0.8 | −0.3 | −0.3 | −0.1 | 0.1 | −0.1 | −0.1 | −0.5 | −0.5 | **0.60** |
| **20 dB down**, nothing | −9.1 | −6.0 | −2.7 | −0.9 | 0.1 | −0.1 | 0.4 | −1.7 | −6.2 | 2.58 |
| shelves | −2.9 | −0.6 | 0.6 | 0.6 | 0.4 | −0.3 | 0.1 | −1.7 | −5.2 | 1.83 |
| this | −1.9 | −0.4 | 0.0 | 0.1 | 0.4 | −0.3 | −0.2 | −0.7 | −1.4 | **1.15** |
| **30 dB down**, nothing | −14.1 | −8.5 | −3.8 | −1.0 | 0.4 | −0.3 | 0.5 | −2.7 | −9.5 | 3.94 |
| shelves | −4.0 | −0.9 | 1.2 | 1.1 | 0.8 | −0.6 | 0.0 | −2.9 | −7.8 | 2.84 |
| this | −3.9 | −1.1 | 0.4 | 0.7 | 0.8 | −0.6 | −0.3 | −0.7 | −2.9 | **1.88** |
| **40 dB down**, nothing | −21.0 | −9.9 | −4.3 | −0.9 | 0.8 | −0.5 | 0.7 | −3.9 | −16.0 | 6.30 |
| shelves | −5.0 | −0.4 | 2.2 | 2.1 | 1.3 | −0.9 | −0.1 | −4.1 | −12.8 | 4.80 |
| this | −6.3 | −1.4 | 1.2 | 1.7 | 1.5 | −1.0 | −0.2 | −0.7 | −5.1 | **3.10** |

- **A second check**, written separately and with seven other pieces, 20 dB down: 1.3 to 1.6 dB of error by three views of hearing, 3.4 to 5.2 for doing nothing, 2.3 to 4.8 for the shelves. It found more in the bass than the table above: 60 to 250 Hz too strong by 1.7 dB.
- **How good could it be?** One curve for all music, free in 15 points and different at every volume, gets 0.56, 1.16, 1.83 and 2.81 dB. So down to 30 dB there is nothing left to win with a fixed curve. The rest is what music differs in: one piece needs more bass than the next.
- **In the bass the older shelves are as good**, 40 dB down 1 dB better. What they lack is treble, and the player cannot use them at all, because they need a program that waits with the volume until the bass has gone.
- **What other programs do**: two shelves of 10 dB, below 70 Hz and above 3.5 kHz, in full from 20 dB down on, as [CamillaDSP documents them](../research/dsp/11-level-headroom-eq-convolution/volume-loudness-normalisation.md). In our models that is 1.71, 3.36, 3.59 and 4.52 dB of error, at 10 and 20 dB down more than doing nothing: 2 to 8 kHz comes out 2 to 6 dB too loud.
- **Single pieces**, mean over the models, 20 dB down: at most 2.2 dB too much and 5.5 dB too little treble, 1.5 dB too much and 6.6 dB too little bass. Where a piece has only very soft treble or a trace of deep bass, that still goes.

**Where the models agree and where not.** The usual contours of equal loudness (ISO 226) compare single tones that are all equally loud. By that yardstick the older shelves are nearly perfect (0.6 dB off, 20 dB down) and this curve gives 4 dB too much at 8 to 10 kHz. Music is another case. Its top octave is some 27 dB closer to the threshold of hearing than its middle, and a sound near the threshold loses its loudness faster than a loud one as the volume goes down. Both kinds of model say so, and they have it from measurements with people. The contours cannot say it, since they compare only what is equally loud. We follow the models. If the treble seems too bright to you at low volume, this is the place where we would be wrong.

### Is the difference audible?

By the threshold of hearing in quiet, the loudest tenth of the time, mean of the pieces:

| dB over the threshold | 20–60 Hz | 60–120 Hz | 8–16 kHz |
| --- | --- | --- | --- |
| At the right volume | 26 | 47 | 37 |
| 20 dB down: nothing / shelves / this | 6 / 14 / 15 | 27 / 33 / 33 | 17 / 19 / 22 |
| 30 dB down | −4 / 8 / 8 | 17 / 26 / 25 | 7 / 9 / 14 |
| 40 dB down | −14 / 2 / 0 | 7 / 19 / 17 | −3 / 0 / 6 |

- **Against nothing: yes, plainly.** From 30 dB down on, the lowest octave cannot be heard at all without it.
- **Against the shelves: in the treble yes, from about 20 dB down**, by 4 dB above 8 kHz and 1 dB at 4 to 8 kHz. Elsewhere the two differ by about a decibel or less, which few people would notice in music.
- **A quiet room does not cover it.** Noise of 30 dB(A) that falls by 5 dB per octave is itself 9 dB under the threshold below 60 Hz, 2 dB under it above 8 kHz, and 4 dB over it at 60 to 120 Hz. At 40 dB(A) it is 1, 8 and 14 dB over, and covers most of what is left 40 dB down.

### If the volume you named is not the right one

| Error, dB rms | At your volume | 10 dB down | 20 dB down | 30 dB down |
| --- | --- | --- | --- | --- |
| Named right | 0 | 0.60 | 1.15 | 1.88 |
| 10 dB too low | 0 | 1.32 | 1.77 | 2.28 |
| 10 dB too high | 1.22 | 1.33 | 1.49 | 2.03 |
| Without loudness | 0 | 1.32 | 2.58 | 3.94 |

"Down" is from the volume that is right. Named too low it does too little, and is never worse than nothing. Named too high it does too much at the right volume: 4.6 dB in the lowest bass and 3 dB above 8 kHz. From about 10 dB down even then it is no worse than nothing. When in doubt, name a lower volume.

## What protects your speakers

What holds, in one sentence: **music never comes out louder than the highest volume you allow, or a guard, would let it.** It does come out louder than the volume you see. The rules are held by tests ([`tests/safety.rs`](../../host/engine/crates/dsp-loudness/tests/safety.rs), [`core/tests/loudness.rs`](../../host/engine/crates/core/tests/loudness.rs)).

- **Never over the highest volume allowed.** Volume and boost together are at most full scale at `volume_max_db`, or at the guard while one is set: for any signal up to full scale, however the volume moves, at any moment. This is [proved](#why-it-cannot-be-too-loud), not only tested. Peaks over full scale, which a filter ahead can make, stay as far over as they were; they are the limiter's work, as before. So set `volume_max_db` to what your speakers can take.
- **A steady tone is never louder than at the volume you named**, whatever its frequency, as long as the volume is not above that. The boost is at most what the volume has taken away.
- **Music is no steady tone.** A signal built for the purpose came out 4.9 dB over the volume you named with the volume at rest, and 6.3 dB over the higher of the named and the present volume while it moved. Both stay under the first line.
- **Peaks are higher than the volume suggests.** With −10 dB named and the volume at −50, a 30 Hz tone at full scale leaves at −33 dBFS: 17 dB more than the volume says. That is an example and not the most: at 20 Hz it is 18.6 dB, and for a built signal it was up to 26. In our pieces peaks were still about 5 dB lower than at the volume you named 10 dB down, and 11 dB lower at 20.
- **A boost cannot be left standing.** It has no clock of its own. When the volume jumps from −50 to 0 dB, the boost goes in the same samples in which the volume comes. The older shelves can be 18.9 dB too loud there if a program does not wait for them.
- **Broken samples** (not a number, infinite) are silence and leave nothing in the filters. A damaged one far over full scale counts as one of 12 dB over it: with the volume at −40 dB one sample of 10³⁰⁰ comes out at −21 dBFS (44.1 kHz, −10 dB named), −16 (768 kHz, −10 named) or −14 (768 kHz, 0 named), and not as a click at full scale. A volume that is no number is ignored, a reference that is no number adds nothing.
- **A lower guard** is refused with `retryable` while louder bass is still on its way out, and holds from the moment it is accepted. While a target loads a play into its memory, everything it has of that play counts. With loudness off nothing waits longer than before.
- **`max_level_db`** in the control API means the volume, as before, not the peaks with bass and treble.

The limiter stays where it was, behind this.

## Cost

Both channels, share of one core of an i9-12900K that did other work too:

| | 44.1 kHz | 192 kHz | 705.6 kHz | 11.3 MHz |
| --- | --- | --- | --- | --- |
| Volume at rest | 0.02 % | 0.09 % | 0.3 to 0.4 % | 5 % |
| Volume moving all the time | 0.05 % | 0.2 % | 0.7 to 2.2 % | 10 % |

No delay. A pause and the end of the music last up to 0.1 s longer, so that the lowest bass is not cut off. For DSD it runs ahead of the modulator, at the filter's rate. DSD that goes out untouched has no volume and no loudness.

## How it works

```text
music --+---------------- x volume --+--> out
        +-- low-pass 30 Hz ---- x l -+
        +-- high-pass 8 kHz --- x h -+
```

1. **The filters never change.** Two small filters run beside the music all the time, whatever the volume. Only how much of each is added changes. So there is no new filter to fade to, and nothing that can click or ring by itself.
2. **One clock.** Volume, l and h go to their new values together, sample by sample, in the smooth 100 ms of [`dsp-level`'s volume](level.md#the-volume). With l and h at zero it is that volume to the last bit.
3. **One rule each.** Per dB under the right volume, l grows by 0.23 and h by 0.09 of the volume's own gain. Then both are made smaller where the ceiling asks for it. From 50 dB down on they stay.
4. **The curve** comes from four models of hearing: the gain that each of 48 music-like cases needs to keep its balance at six volumes, and then the filters and slopes that come nearest to all. The contours for tones have a fifth of the vote.

Turning the knob by 1 dB turns the phase of a tone by 3.6 degrees at most, spread over 100 ms. That is a shift in pitch of 0.25 Hz while it lasts. A jump of 40 dB onto a 50 Hz tone leaves less than −200 dBFS above 1 kHz.

### Why it cannot be too loud

The largest that a filter can make of samples up to 1 is the sum of the absolute values of its impulse response. For the three ways these are 1, 1 and at most 2.622, and they are known exactly for every rate. So no sample is larger than *volume + l + 2.622 h*, and rule 3 keeps this sum under the ceiling at every volume.

While the volume moves, the three gains are always a mean of settings that were asked for. Each of these is under the ceiling, and a mean of numbers under a limit is under it. That holds for any number of commands, at any speed, in blocks of any length.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Compensate by the difference of two contours, not by one | textbook; T. Holman and F. Kampmann, "Loudness Compensation: Use and Abuse", JAES 26, 1978, quoted from memory |
| Leave the low voice alone: boost the deep bass, little above 200 Hz | the same finding in the text of US patent 4,490,843 (Bose, filed 1982, expired), [our survey](../research/dsp/11-level-headroom-eq-convolution/dynamic-eq.md); here it comes out of the models by itself |
| Loudness of music as it changes in time | Moore, Glasberg, Baer 1997 and Glasberg, Moore 2002 (ISO 532-2, -3); Zwicker and Fastl (ISO 532-1); written out from memory, [checked](loudness-notes.md#the-ruler) |
| Contours | ISO 226:2023 and :2003, tables from memory: the two differ by 0.32 dB at most where they matter here |
| The bound by absolute sums | textbook: the largest gain of a filter for bounded signals |
| Fixed filters side by side under one bound; the proof for moving gains; the two rules; all constants | new here: [`fit.py`](../../host/engine/crates/dsp-loudness/design/fit.py), [`law.py`](../../host/engine/crates/dsp-loudness/design/law.py) |
| 100 ms and the shape of the move | [`dsp-level`](level.md#the-volume) |

**Patents.** Two that we know of are probably in force: Dolby's US 8,090,120 and DTS's US 9,391,579. Both measure the loudness of the music as it plays and set the filter by it. Nothing here listens to the music: the curve follows from the volume alone. We made no legal search.

## Open

- **Listening.** Everything above comes from models. The first thing to compare is the treble 20 dB down: this, the shelves, and off, at one volume, blind.
- Recorded music. Our pieces have the spectra and rhythms of eight kinds of music, to some 3 dB, but no melody, no reverberation and no verse after a chorus. `Piece` in [`balance.py`](../../host/engine/crates/dsp-loudness/design/balance.py) takes any mono signal at 44.1 kHz.
- **Soft passages in a noisy room** are not lifted. A slow lift knows only the past: after a soft passage a loud entry would come too loud for a moment.
- Speakers and headphones that have no deep bass: 20 dB down, the 9.6 dB at 50 Hz move the cone three times as far as without them, though a third as far as at the volume you named.
- Speed on ARM boards.

## Change it

- "Read `docs/dsp/loudness.md` and `host/engine/crates/dsp-loudness/src/curve.rs`. I want less treble at low volume. Change `HIGH_PER_DB`, run `python3 design/compare.py` and the tests, and tell me what got worse."
- "The bass is too thick at low volume." That is 60 to 250 Hz, where the second check found too much. Lower `LOW_PER_DB` in the same file.
