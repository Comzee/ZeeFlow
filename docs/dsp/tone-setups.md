# Writing a tone setup

The text format of [the tone part](tone.md). One line, one thing. `#` starts a comment. File names are relative to the text's own folder; put them in quotes.

```setup
# Room correction for two loudspeakers, a little less treble, right speaker 20 cm nearer
options expand=yes
pipe in0 > wav "left.wav"  > hshelf f=9000 g=-1.5 > out0
pipe in1 > wav "right.wav" > hshelf f=9000 g=-1.5 > out1
level out0 distance=270cm
level out1 distance=250cm gain=-0.5dB
```

```setup
# Headphone: an AutoEq file, cross-feed, loudness that follows the volume
pipe in0 > eq "my headphone.txt" > out0
pipe in1 > eq "my headphone.txt" > out1
crossfeed out0 out1 preset=1
loudness out0 out1 from=-50 to=-10
```

```setup
# Middle and side treated apart, as linear-phase filters with a soft limit of 5 ms on ringing before the note
options fir=linear prering=5ms
pipe 0.5*in0 + 0.5*in1 > peak f=2500 q=1 g=-2 > out0 + out1
pipe 0.5*in0 - 0.5*in1 > hp f=120 > gain 1.5dB > out0 - out1
```

```setup
# Vinyl through a flat pre-amplifier; a converter whose response was measured
pipe in0 > riaa subsonic=yes > out0
pipe in1 > riaa subsonic=yes > out1
correct out0 out1 "dac.txt" hi=20kHz boost=3 phase=minimum
```

```setup
# 5.1 to stereo: centre and bass to both sides, the surround channels to their own side
pipe -7.8dB*in0 > hshelf f=200 s=1 g=-3 > out0
pipe -7.8dB*in1 > hshelf f=200 s=1 g=-3 > out1
pipe -12.6dB*in2 - -2.6dB*in3 > out0 + out1
pipe -13.8dB*in4 > out0
pipe -13.8dB*in5 > out1
```

```setup
# To set the levels: pink noise from each speaker in turn, two seconds each
testtone level=-50dB each=2s
level out0 gain=-1.5dB
level out1 gain=0dB
```

How the host loads a setup: [tone.md](tone.md#in-the-player). It runs all of these but `loudness`, which needs the volume; the player has [its own](loudness.md). Behind a setup that mixes channels (the second, third and fifth example) use `limiter-patient`. A setup that names more than two channels works on tracks with that many. The program below runs all of them on files.

## Lines

| Line | Meaning |
| --- | --- |
| `pipe MIX > stage > ... > MIX` | A sum of inputs, through stages, to a sum of outputs. Several pipes may feed one output. A mix is `in0`, `0.5*in0 - -6dB*in1`, `out0 + out1`: put spaces round the `+` and `-` between channels. Channels 0 to 127, at most 128 pipes |
| `options` | see below |
| `crossfeed out0 out1` | `preset=1`, `2` or `3` (700 Hz 4.5 dB, 700 Hz 6 dB, 650 Hz 9.5 dB), or `f=` and `level=`; `middle=softer` (default) or `kept` |
| `loudness out0 out1` | `from=` the volume with the full effect, `to=` the volume with none; then, if you like, up to four bands of your own: `> lshelf f=110 q=0.4 g=22 > hshelf f=10000 q=0.7 g=6`. A shelf written with `s=` keeps its slope at every volume, one with `q=` its Q. One loudness line for an output, no more; one whose boost would pass full scale at any volume is refused |
| `stage out0 out1` | Each ear gets what two loudspeakers would give it: `strength=` 0 to 1, `room=yes`. All about it: [stage.md](stage.md) |
| `headphone out0 out1 "file"` | The correction of a headphone for ears that were not measured. Several files, `target="file"`, `rigs=`, `boost=`: [stage.md](stage.md#with-a-setup-of-your-own) |
| `headphone-level-kept "file"` | Another correction of a headphone, which keeps the loudness. A setup of this one line only: [stage.md](stage.md#the-correction-that-keeps-the-level) |
| `correct out0 "file"` | A filter from a measurement: lines of Hz, dB and perhaps degrees. `lo=` `hi=` band, `boost=` `cut=` limits in dB, `smooth=` octaves, `strength=` 0 to 1, `target="file"`, `phase=minimum`, `linear` or `measured`, `prering=`. `rate=352.8kHz`: for this output rate only; an output with such lines needs one that matches |
| `level out0` | `gain=-1.5dB`, `distance=250cm`: the nearer speaker waits for the farther one |
| `testtone` | Pink noise in place of the music. `level=` its mean level, −20 dB at most; **the volume control does not turn it down**. `each=2s`: one output after the other; without it, all at once |

## Options

The first value is the default.

| Option | Values |
| --- | --- |
| `trim=` | `auto`: takes off what the loudest steady tone would go over full scale. `peaks`: takes off enough for every signal there can be. `off`: levels exactly as written |
| `curve=` | `analog`, `exact`, `bilinear` |
| `fir=` | `off`, `minimum`, `linear`: run the bands as one filter |
| `prering=5ms`, `strict=yes` | with `fir=linear`: a limit on ringing before the note, which goes before `phase=` of the bands; a negative time is no limit |
| `expand=` | `no`, `yes`: go on with an impulse response above its own band |
| `edge=` | `gentle`, `sharp`: how an impulse response ends at the top |

## Stages of a pipe

| Stage | Settings |
| --- | --- |
| `peak` | `f=`, `g=` dB, and `q=` or `bw=` (octaves) |
| `lshelf` `hshelf` | `f=`, `g=`, and `q=` or `s=` (slope; 1 = steepest without overshoot); Q 0.707 without |
| `lp` `hp` | `f=`, and `q=`, `bw=` or `s=` (slope; 1 = Butterworth, level to the corner); Q 0.707 without |
| `lp1` `hp1` | `f=`: first order, 6 dB per octave |
| `bp` `ap` `notch` | `f=`, and `q=` or `bw=` |
| `biquad` | `b0= b1= b2= a0= a1= a2=`, and `rate=` if they are for one rate only |
| `gain` | `-6dB`, or a factor such as `-1` |
| `eq "file.txt"` | Room EQ Wizard ("Generic") or AutoEq, with its `Preamp:` line. UTF-8 or UTF-16 |
| `wav "file.wav"` | impulse response, `channel=0` |
| `delay` | `2.5ms`, `30cm` (`speed=343.956` m/s) or `12samples` |
| `riaa` | playback curve; `subsonic=yes` adds the 20 Hz pole |

`phase=minimum` on a band or an `eq` file keeps it out of `fir=linear`, as long as no `prering=` of 0 or more is given.

A mistake is named with its line: `line 2: peak needs q= or bw=`.

## The same in HQPlayer's words

Its [manual](https://signalyst.com/hqplayer-desktop/) (6.3.0, section 7) gives a process as `name:argument=value;argument=value`. Channels count from 1 there and from 0 here.

| There | Here |
| --- | --- |
| Source Ch 1, Gain −3 dB, Mix Ch 2; a negative linear gain | `pipe -3dB*in0 > ... > out1`; `pipe -0.5*in0 > ... > out1` |
| `iir:type=peak;f=1000;q=1.4;g=-3`, and the same for every other type | `peak f=1000 q=1.4 g=-3` |
| `s=` on a shelf, `lp` or `hp` | `s=` |
| `bw=` | `bw=` in octaves; the manual calls it "factor" and does not say of what |
| `p=m` / `p=l` | `phase=minimum` / nothing |
| `delay:t=0.0025` / `d=1.2;v=331` | `delay 2.5ms` / `delay 1.2m speed=331` |
| `delay:s=100` | `delay 100samples`; there they count at the source rate, here at the rate the setup runs at, in the player the output rate |
| `riaa:subsonic=1` | `riaa subsonic=yes` |
| IIR to FIR, box grey / checked | `options fir=minimum` / `fir=linear` |
| its time: bands that ring longer stay minimum phase | `fir=linear prering=5ms strict=yes`; without `strict` a band can also be linear in part. In both the time overrides `p=` or `phase=` |
| a negative time | the same, or no `prering=` |
| Expand HF | `options expand=yes`; with `edge=sharp` it goes on from the very last point |
| DAC correction for one output format | `correct out0 out1 "file" rate=352.8kHz` with a measurement of your own |
| Cross-feed, presets Default and Jan Meier | `crossfeed out0 out1 preset=1`, `preset=3`, which have these names in libbs2b; whether the numbers are the same is not published |
| Loudness, parameters 1 to 8 | `loudness out0 out1 from=P7 to=P8 > lshelf f=P1 s=P2 g=P3 > hshelf f=P4 s=P5 g=P6` |

## Try it on files

```sh
cd host/engine
cargo build --release -p dsp-tone --example tone
alias tone=$PWD/target/release/examples/tone
tone show setup.tone 44100                          # what became of each pipe, and what is taken off
tone plot setup.tone 44100 from=0 to=0 > curve.csv   # Hz, dB, degrees
tone run setup.tone 44100 in.f64 out.f64 volume=-30  # pipes, cross-feed, loudness
tone output setup.tone 705600 up.f64 out.f64         # levels, distances, correct: at the output rate
```

Audio files are raw little-endian 64-bit floats, channels interleaved. Without arguments the program lists everything.

## Ask your LLM

- "Here are my Room EQ Wizard export and the distances of my speakers. Read `docs/dsp/tone-setups.md` and write a setup. Cut only, below 300 Hz only."
- "Read `docs/dsp/tone.md`. My headphone is a … Find its AutoEq file, write the setup, and tell me what level I lose."
