# Correct your room

`Status: written from documentation, not yet tried` with a real microphone and room. The files and the host's part are [tried and measured](../correction.md#try-it-without-sound).

Below about 300 Hz the response at your chair is made mostly by the resonances of the room: some notes ring on, others nearly cancel. Above that, direct sound and reflections mix; ears separate them, a microphone adds them up ([Toole, 2015](https://www.linkwitzlab.com/Toole-Room%20calibration.pdf)).
So this page corrects peaks in the bass.

**Two ways.** This page does it by hand, with Room EQ Wizard: you see everything and decide. [The player can do it itself](../dsp/room.md) from recordings at the same places, up to the setup file. In rooms made by computer its bass was about as even as very good work by hand, with less bass taken away, but resonances rang longer. Steps 2, 3, 7 and 8 here are the same for both, and so are the places of step 4. Either way a limiter follows the correction.

**First without electronics:** measure with the chair and the speakers in two or three places. A dip that no filter can fill is often gone half a metre further on.

## What you need

- **A measurement microphone with its own calibration file.** A USB one is the simplest; [REW's help](https://www.roomeqwizard.com/help/help_en-GB/html/gettingstarted.html) names the miniDSP UMIK-1. The microphone of a phone or a headset has no such file, so its own error stays in the result.
- A stand. Never hold it in your hand.
- A laptop with **[Room EQ Wizard](https://www.roomeqwizard.com)** (REW; Windows, macOS, Linux; free of charge, [not open source](https://www.roomeqwizard.com/eula.html)).
- Your chain as it is: player, host, target, DAC. **REW does not play the sweep; your own player does**, from a file. So you measure exactly the way music takes, and later the correction with it.

## 1. Make the test files

In REW's signal generator:

| File | Settings |
| --- | --- |
| `noise.wav` | pink noise, "speaker calibration", 30 s |
| `sweep-left.wav`, `sweep-right.wav` | measurement sweep, 10 Hz to 20 kHz, length 256k, level −12 dBFS, **with timing reference**, the signal only in that channel |

All at 48 kHz, 24 bit. Put them into your music folder like any track. The timing reference is a chirp before the sweep; REW waits for it, and by it corrects the small difference between the clocks of DAC and microphone.

## 2. Microphone

- In REW: choose it as input, load its calibration file. For a UMIK-1 [the maker says](https://support.minidsp.com/support/solutions/articles/47000681633-which-direction-should-i-point-the-umik-1): point it at the ceiling and use the 90-degree
  file, to catch sound from all around. In the bass the direction makes no difference.
- Tip of the microphone where the middle of your head is, at ear height. Nobody sits in the chair. High chair back? Let the microphone stand a little in front of it.
- Windows closed, fridge and fan off, telephone silent.

## 3. Level

**Quiet first.** A sweep gets loud and piercing at the end.

1. No correction in the host yet, limiter and filter as always. Volume of the host at −50 dB.
2. Play `noise.wav` and come up in small steps, until REW's level meter shows about **75 dB SPL** at the microphone. That is [what REW recommends](https://www.roomeqwizard.com/help/help_en-GB/html/measurementlevel.html); it is not very loud, and more is bad for ears and speakers.
3. Play `sweep-left.wav` once at 10 dB less and listen. No rattling, no distortion? Then back to the level of step 2.
4. **From now on leave the volume alone**, amplifier included.

Too much noise in the result? Raise the microphone's gain or measure at night. Do not turn up the speakers.

## 4. Measure, in several places

In REW: *Measure*, *Playback* from file, load the sweep file, acoustic timing reference, *Start*. REW waits. Now play the same file in your player.

Measure in several places: the curve changes when the head moves, and more so the higher the tone. Part of what one point shows is true only there.

| Position | |
| --- | --- |
| 1 | middle of the head |
| 2 to 6 | 15 to 30 cm to the left, right, front, back, and 15 cm up |
| more | every other seat that counts, in the same way |

Left speaker at all places, then the right one: 12 measurements. The number is our suggestion; we found no study that fixes one. In the [blind test of room corrections](https://seanolive.blogspot.com/2009/11/subjective-and-objective-evaluation-of.html) the authors' two
prototypes used six microphones around one seat, and one at each of six seats. The listeners' preferences agreed more closely with the curves measured around their own seat.

Then, for each speaker, in *All SPL*: select its measurements, *Align SPL*, *RMS average*. That average is what you correct. Look also at the single curves: **what is in only one of them is not to be corrected.**

## What to correct and what not

| You see | It is | Do |
| --- | --- | --- |
| a peak below 300 Hz, in all places | a room resonance. It also rings on after the note | **cut it.** The ringing gets shorter too, since both are [one and the same thing](https://www.roomeqwizard.com/help/help_en-GB/html/minimumphase.html) |
| a narrow, deep dip | two sound paths that cancel | **nothing.** More level feeds both paths, and they cancel again. It costs headroom, and a hand's width further on the boost booms |
| a broad, shallow dip | often the place of speaker or chair | move them; at most +3 dB |
| the fall at the very bottom | the end of your speaker | **no boost.** 10 dB more need ten times the power, and below its limit a bass-reflex speaker has no hold on its cone |
| a comb of fine teeth above 300 Hz | reflections. The ear hears them as space, the microphone adds them up | nothing. No long filter, no undoing of echoes: it is right in one point only, and may be heard as a ring before the note |
| a gentle fall from bass to treble | normal in a room with a good speaker | **leave it.** Correcting it to a flat line makes music [too bright](https://www.linkwitzlab.com/Toole-Room%20calibration.pdf) |
| a broad hill or hollow in the midrange | perhaps the speaker | only with measurements made without a room, from the maker or a reviewer |

Where the limit of 300 Hz lies depends on the room: the smaller, the higher. How far a correction holds beside the microphone can be calculated: a reflection that is cancelled exactly is back at
[−10 dB from 170 Hz up](../research/dsp/11-level-headroom-eq-convolution/convolution-and-correction.md#1c-full-inversion-and-how-far-from-the-microphone-it-holds-b-a) after only 10 cm. That figure is for undoing a reflection; a cut that lowers a resonance does not depend on such an exact match.

## 5. Let REW make the filters

Select the average of the left speaker and open the *EQ* window.

| Setting | Value |
| --- | --- |
| Equaliser | **Generic** |
| Target | full range; lower the *LF cutoff* until the target falls where your speaker falls; set the target level so that it runs through the middle of the curve |
| Match range | 20 to 300 Hz, or to 200 Hz as REW advises |
| Individual max boost, overall max boost | **0 dB** |
| Allow narrow filters below 200 Hz | on |
| Smoothing | variable |

*Match response to target*. Look at the result: start with three to six filters. Delete those with less than 2 dB, those above your limit, and any that sits on a peak which not all places show. The same for the right speaker.

**Minimum or linear phase?** Minimum, the default, for this whole page. A resonance bends level and phase together, and such a filter bends both back. With linear phase the filter rings *before* the note: for a cut of 6 dB at 50 Hz with Q 4 we calculated
[67 ms above −40 dB](../research/dsp/11-level-headroom-eq-convolution/graphic-and-linear-phase-eq.md#4-pre-ringing-how-long-and-is-it-heard). For the bass we found no listening test of it.

## 6. Export

| | A filter list: recommended | An impulse response |
| --- | --- | --- |
| In REW | *Export filter settings as text* | *File*, *Export **filters** impulse response as WAV* |
| Files | `left-filters.txt`, `right-filters.txt` | `left.wav`, `right.wav`: mono, 32-bit float, 48 kHz, **not normalised** |
| `room.tone` | `pipe in0 > eq "left-filters.txt" > out0`<br>`pipe in1 > eq "right-filters.txt" > out1` | `options expand=yes`<br>`pipe in0 > wav "left.wav" > out0`<br>`pipe in1 > wav "right.wav" > out1` |

In a filter list numbers need a decimal point: the host refuses `1,928`, which could mean two things.

Two traps with impulse responses:

- *Export impulse response* without the word **filters** is the measured room. Loaded into the host you hear your room twice.
- *Normalise* turns the two channels up by different amounts, and the balance is gone.

`expand=yes` keeps the treble when music has a higher rate than the file. Files from Acourate, Audiolense or DRC are loaded in the same way.

**Without REW's filters:** the host can make the correction itself from the averaged curve. Export it with *Export measurement as text* and write:

```setup
correct out0 "room-left.txt"  lo=20 hi=300 boost=0
correct out1 "room-right.txt" lo=20 hi=300 boost=0
```

It cuts what stands above the mean of the range. It sees the average only, not which peaks are in all places: look at the single curves yourself. Set `lo=` to where your speaker begins to fall.

## 7. Load it and measure again

[Into the host](../correction.md#how-it-gets-into-the-host) as `processes = ["my-room", "limiter-patient"]`, restart, and bring the volume back to exactly the value of step 3, in steps. Cuts only, so nothing was taken off, and the level is the same.

Play the same sweeps at the same places. Compare, in REW, with the *predicted* curve:

| | Means |
| --- | --- |
| within 1 to 2 dB of the prediction in the bass | it works |
| nothing changed | the setup is not in this output's `processes`, or the music does not come through this host |
| a peak is still there, beside the cut | the filter is a few hertz off: measure with a longer sweep |
| right and left exchanged | `in0`/`out0` is left |
| good in the middle, worse 20 cm beside it | too much: fewer filters, lower Q |

In the *waterfall* graph the ridges in the bass should have become shorter.

## 8. Listen

A bass line should be even, note for note. With the peaks cut there is less bass in total. If you want more, raise the whole bass gently, with a shelf behind the filters. It costs the same amount of level:

```setup
pipe in0 > eq "left-filters.txt" > lshelf f=80 g=2 > out0
pipe in1 > eq "right-filters.txt" > lshelf f=80 g=2 > out1
```

In the blind test above the preferred corrections were smooth with **extended bass**, not flat. To compare with and without at equal loudness: [check by ear](headphones.md#6-check-by-ear).

Measure again when speakers, chair or large furniture have moved.

## Ask your LLM

- "Guide me through `docs/correction/room.md`, one step at a time. Before every test signal ask me for the volume of the host and whether it is low."
- "Here are the exported curves of all my positions (text). Which peaks below 300 Hz are in all of them? Write a filter list with cuts only and tell me which dips you left alone, and why."
- "Here are the curves before and after. Did the filters do what they should? Which one would you take out?"
