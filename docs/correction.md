# Correct your headphones or your room

`Status: built and measured by us` for the way through the host (one PC, a sweep, a file in the place of the DAC). Microphone, room and headphones: `written from documentation, not yet tried`.

Headphones and rooms change music by whole decibels, some notes by ten and more. A correction is a filter in the host that takes off what they add. You need a description of the error, and that is the only
real difference between the two cases:

| | [Headphones](correction/headphones.md) | [Room](correction/room.md) |
| --- | --- | --- |
| Where the error is known from | somebody measured your model and published it | you measure it, with a microphone |
| What you need | nothing | a measurement microphone with its calibration file, a stand, free software or [the player's own way](dsp/room.md) |
| What to correct | the broad shape up to about 7 kHz | peaks in the bass, up to about 300 Hz |
| What to leave alone | narrow features above about 8 kHz | dips, reflections, the lowest notes your speakers cannot play |
| Filter | minimum phase, which is the default | the same |

**In one line:** cut, do not fill; correct what is broad or low; leave a safety margin; compare at equal loudness.

## How it gets into the host

Three small files side by side:

1. **What to correct**, from the software you use: a filter list (text) or an impulse response (WAV).
2. **A setup**, two lines that say which file belongs to which channel. Here `room.tone`:

   ```setup
   pipe in0 > eq "left-filters.txt" > out0
   pipe in1 > eq "right-filters.txt" > out1
   ```

   `in0` and `out0` are left, `in1` and `out1` right. File names count from the setup's folder.
3. **The host's config**, `host.toml`, which gives the setup a name and puts it to work:

   ```toml
   [tone]
   my-room = "room.tone"                  # counts from the folder of host.toml

   [output.speakers]
   # address, max_rate_hz and so on stay as they are
   processes = ["my-room", "limiter-patient"]     # the correction, then the limiter
   ```

Then restart the host. It reads the setup and every file it names once, at its start: **a change does nothing until you restart the host**, and then the music begins at `volume_start_db`.
At its start the host says what level the setup takes off, for example `my-room: … takes 5.5 dB off so that nothing clips`. With a mistake in a file it does not start and says why; for a typing error it names the file and the line. The player cannot switch a setup on or off. Each output has its own list, so the headphones' correction never reaches the loudspeakers.
Everything a setup can do is in [writing a tone setup](dsp/tone-setups.md), what the choices mean in [tone](dsp/tone.md).

**Filter list or impulse response?** Take the list: it is text you can read and change, works at every sampling rate and needs the least computing. A very long impulse response can be too much for a small computer, and the host does not warn of that: watch `underruns` in its status. An impulse response is for programs that give nothing else, and for corrections that change
the phase in their own way. In our trial both gave the same curve within 0.002 dB.

## Headroom: what a boost costs

Digital music has a top, full scale, and much music already touches it. A boost of 6 dB on such music goes 6 dB over, and what is over is cut off. So a boost is made by turning down everything else:
**6 dB of boost cost 6 dB of level.** Cuts cost nothing.

We played a sweep at full scale through an invented headphone filter with +5.5 dB in the bass:

| | Highest level | Samples cut off |
| --- | --- | --- |
| as the host does it | exactly full scale; everything is 5.5 dB lower | none |
| the same with `trim=off` and no limiter | 5.5 dB too much | 3.7 million of 32 million |
| with `trim=off` and `limiter-patient` | full scale, because the limiter turns the music down and up again | none |

| Where it is set | What it does |
| --- | --- |
| in the setup: `options trim=auto`, the default | finds the loudest steady tone the setup can make and takes that much off all channels alike |
| in the setup: `options trim=peaks` | takes off enough for every signal there can be, not only for steady tones |
| in AutoEq's file: `Preamp:` | the same, by the file's author. The host counts it and takes off only what is still missing |
| in the config: the limiter behind the setup | catches what music does beyond steady tones |
| the volume | leave [3 dB](dsp/level.md#how-much-room-to-leave) for the peaks that upsampling makes real |
| in the config: `volume_max_db` | your ceiling, whatever the filters do |

**Never set `trim=off` to get the lost level back.** Turn up the amplifier or the volume instead, slowly.

### Nothing suddenly loud

- **Taking a correction away makes music louder**, by all that was taken off for it. Turn down before you remove a setup or change its boosts. Restart the host after the change: it then begins at `volume_start_db`.
- The first sound through a new setup is a [first power-on](first-power-on.md): start low, headphones off the head.
- **A test signal starts quietly.** Set the host to −50 dB, play it, and come up in small steps. A sweep sounds soft in the bass, where the ear is dull, and then gets piercing; a tweeter takes far less power than a woofer.
- Never raise the level because the microphone shows too little. Raise the microphone's gain.

## Try it without sound

A program invents a room and a headphone, writes the files that Room EQ Wizard and AutoEq would give you, plays a sweep through the real host and looks at what arrives. [Build the host](setups/try-on-one-pc.md#1-build-the-host) first, then:

```sh
uv run docs/correction/trial.py host/engine/target/release/zeeflow-host /var/tmp/zf-correction
```

It takes one to two minutes and uses the ports 29200 to 29202. No DAC takes part. In the folder you find all setups, configs and curves (CSV) to look at and change.

What we got, 44.1 kHz in, 705.6 kHz out:

| Setup | Peaks in the bass, left | Off from the wanted curve, 20 Hz to 20 kHz |
| --- | --- | --- |
| none | +9.3 dB | under 0.001 dB |
| `room-filters`: a filter list | **+0.3 dB** | 0.002 dB |
| `room-impulse`: the same as a WAV file at 48 kHz | +0.3 dB | 0.002 dB |
| `room-measured`: the host makes the filter from the measurement, cuts only | +1.3 dB | |
| `headphone`: a file in AutoEq's form | | under 0.001 dB |

The narrow dip of that room, −17 dB at 98 Hz, stayed as deep as it was. That is on purpose: [why](correction/room.md#what-to-correct-and-what-not).
This shows that the host does what the files say. Whether a file fits your room or your ears is not part of this trial; measuring again and listening show that.

## Correction and oversampling filter, side by side

The two act in different places and run in the same chain: the filter first, the correction behind it.

| | Correction | Oversampling filter |
| --- | --- | --- |
| What it changes | the frequency response at the ear | steepness, ringing, phase and images around the edge of the audio band |
| Where | headphones: 20 Hz to about 10 kHz. Room: about 20 to 300 Hz | around 20 kHz and above |
| By how much | in the trial above: 9 dB at the highest peak of the room, and 9 dB between the highest and the lowest point of the headphone file | long filters agree to better than −100 dB in the audio band; at its edge and above, [figures side by side](sound-settings.md) |
| Blind tests | Room: [Olive and others, 2009](https://seanolive.blogspot.com/2009/11/subjective-and-objective-evaluation-of.html), 8 trained listeners, mean preference of five corrections 6.95, 6.63, 5.97, 3.52 and 1.03, without correction 3.66 ([slides](https://dome-acoustique.fr/pdf/evaluation-piece.pdf)). Headphones: [Olive's review, 2022](https://acousticstoday.org/wp-content/uploads/2022/03/The-Perception-and-Measurement-of-Headphone-Sound-Quality-What-Do-Listeners-Prefer-Sean-E.-Olive.pdf), 130 listeners: the target curve was preferred to 28 of 31 models and tied with the rest | open: we found [no test large enough](concepts/what-matters.md#what-listening-tests-have-covered) |
| Not measured yet | AutoEq's files as such in a blind test; this chain with a real microphone or headphones | the DAC's analogue output with our filters |
| When it changes | with the headphones, or when speakers, chair or large furniture move | with one click, during the music |

In the test of 2009 the preferred corrections measured smooth and extended in the bass. It used one loudspeaker in one room, and two of the five corrections were the authors' own.

Moving the chair or the speakers changes the bass response as well, and costs no level. The [room page](correction/room.md) starts there.

## Sources

| What | Source |
| --- | --- |
| Rooms: what can be corrected | F. Toole, [The Measurement and Calibration of Sound Reproducing Systems](https://www.linkwitzlab.com/Toole-Room%20calibration.pdf), JAES 2015; more in [convolution and correction](research/dsp/11-level-headroom-eq-convolution/convolution-and-correction.md) |
| Headphones: targets and limits | [our review with all sources](research/dsp/11-level-headroom-eq-convolution/headphone-correction.md) |
| Room EQ Wizard: menus, advice | J. Mulcahy, [REW help](https://www.roomeqwizard.com/help/help_en-GB/html/index.html). The program is free of charge, also for commercial use, not open source, and may not be passed on ([licence](https://www.roomeqwizard.com/eula.html)) |
| AutoEq | J. Pasanen, [AutoEq](https://github.com/jaakkopasanen/AutoEq), MIT |
| Curves of the filters in the trial | R. Bristow-Johnson, [Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/) |

## Ask your LLM

- "Run `docs/correction/trial.py` as `docs/correction.md` says. Explain each line it prints, and stop if a figure is far from the page's."
- "Here are my `host.toml` and my filter files. Write the setup and the changed lines of the config, and tell me by how many dB everything gets quieter."
