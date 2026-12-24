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
# Middle and side treated apart, as linear-phase filters that ring at most 5 ms early
options fir=linear prering=5ms
pipe 0.5*in0 + 0.5*in1 > peak f=2500 q=1 g=-2 > out0 + out1
pipe 0.5*in0 - 0.5*in1 > hp f=120 phase=minimum > gain 1.5dB > out0 - out1
```

```setup
# Vinyl through a flat pre-amplifier; a converter whose response was measured
pipe in0 > riaa subsonic=yes > out0
pipe in1 > riaa subsonic=yes > out1
correct out0 out1 "dac.txt" hi=20kHz boost=3 phase=minimum
```

How the host loads a setup: [tone.md](tone.md#in-the-player). It runs all of these but `loudness`, which needs the volume. Behind a setup that mixes channels (the second and third example) use `limiter-patient`. The program below runs all of them on files.

## Lines

| Line | Meaning |
| --- | --- |
| `pipe MIX > stage > ... > MIX` | A sum of inputs, through stages, to a sum of outputs. Several pipes may feed one output. A mix is `in0`, `0.5*in0 - -6dB*in1`, `out0 + out1`: put spaces round the `+` and `-` between channels. Channels 0 to 127, at most 128 pipes |
| `options` | see below |
| `crossfeed out0 out1` | `preset=1`, `2` or `3` (700 Hz 4.5 dB, 700 Hz 6 dB, 650 Hz 9.5 dB), or `f=` and `level=`; `middle=softer` (default) or `kept` |
| `loudness out0 out1` | `from=` the volume with the full effect, `to=` the volume with none; then, if you like, up to four bands of your own: `> lshelf f=110 q=0.4 g=22 > hshelf f=10000 q=0.7 g=6` |
| `correct out0 "file"` | A filter from a measurement: lines of Hz, dB and perhaps degrees. `lo=` `hi=` band, `boost=` `cut=` limits in dB, `smooth=` octaves, `strength=` 0 to 1, `target="file"`, `phase=minimum`, `linear` or `measured`, `prering=` |
| `level out0` | `gain=-1.5dB`, `distance=250cm`: the nearer speaker waits for the farther one |

## Options

The first value is the default.

| Option | Values |
| --- | --- |
| `trim=` | `auto`: takes off what the loudest steady tone would go over full scale. `off`: levels exactly as written |
| `curve=` | `analog`, `exact`, `bilinear` |
| `fir=` | `off`, `minimum`, `linear`: run the bands as one filter |
| `prering=5ms`, `strict=yes` | with `fir=linear`: a limit on ringing before the note |
| `expand=` | `no`, `yes`: go on with an impulse response above its own band |
| `edge=` | `gentle`, `sharp`: how an impulse response ends at the top |

## Stages of a pipe

| Stage | Settings |
| --- | --- |
| `peak` | `f=`, `g=` dB, and `q=` or `bw=` (octaves) |
| `lshelf` `hshelf` | `f=`, `g=`, and `q=` or `s=` (slope; 1 = steepest without overshoot); Q 0.707 without |
| `lp` `hp` | `f=`, and `q=` or `bw=`; Q 0.707 without |
| `lp1` `hp1` | `f=`: first order, 6 dB per octave |
| `bp` `ap` `notch` | `f=`, and `q=` or `bw=` |
| `biquad` | `b0= b1= b2= a0= a1= a2=`, and `rate=` if they are for one rate only |
| `gain` | `-6dB`, or a factor such as `-1` |
| `eq "file.txt"` | Room EQ Wizard ("Generic") or AutoEq, with its `Preamp:` line |
| `wav "file.wav"` | impulse response, `channel=0` |
| `delay` | `2.5ms`, `30cm` (`speed=343.956` m/s) or `12samples` |
| `riaa` | playback curve; `subsonic=yes` adds the 20 Hz pole |

`phase=minimum` on a band or an `eq` file keeps it out of `fir=linear`.

A mistake is named with its line: `line 2: peak needs q= or bw=`.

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
