# Correct your headphones

`Status: written from documentation, not yet tried` with real headphones. The files and the host's part are [tried and measured](../correction.md#try-it-without-sound).

You need no microphone: others have measured thousands of models. You take the filters made from such a measurement, load them, and finish by ear.

## 1. Find your model

| Project | What you get | Licence |
| --- | --- | --- |
| **[autoeq.app](https://autoeq.app)** ([AutoEq](https://github.com/jaakkopasanen/AutoEq)) | choose headphones, target and kind of equaliser; it computes the filters. Over 6000 models from several measurers | MIT for the project; the measurements come from the people it names |
| [oratory1990](https://www.reddit.com/r/oratory1990/wiki/index/list_of_presets/) | sheets made by one acoustics engineer from own measurements, with notes on what to adjust | none stated that we found: for your own use, do not republish |
| [OPRA](https://github.com/opra-project/OPRA) | a collection of such filters for player software | data CC BY-SA 4.0, code MIT |

- Take **exactly** your model, with the pads you use. "Pro", "2nd generation" and "noise cancelling on" are other headphones.
- If several people measured it, look at two. Where they agree the error is the headphone's; where they differ by 3 dB, it is the measurement's.
- Is your model missing? Do not take a similar one. Use the two shelves of step 4 by ear.

## 2. Choose a target

The target is the curve a headphone *should* have. A flat line would be wrong: outer ear and room are part of normal hearing.

| Target | Take it |
| --- | --- |
| **Harman, over-ear 2018 or in-ear 2019** | to start with. In blind tests about [two thirds of the listeners](https://acousticstoday.org/wp-content/uploads/2022/03/The-Perception-and-Measurement-of-Headphone-Sound-Quality-What-Do-Listeners-Prefer-Sean-E.-Olive.pdf) liked it as it is; 15 % wanted more bass, 21 % less |
| the same without bass, plus a bass shelf of your own | when you know that you like more or less |
| a tilted diffuse field | if Harman sounds hollow or sharp to you |

A target belongs to the *measuring device* it was made for. autoeq.app offers the matching ones; never mix a curve from one device with a target from another. With 35 listeners in a blind test,
[four of five targets were tied](../research/dsp/11-level-headroom-eq-convolution/headphone-correction.md#2-criticism-and-how-strong-the-evidence-is). Choose one and change the bass to taste.

## 3. Load it

In autoeq.app choose an equaliser whose export is a **parametric** text of this form (Equalizer APO's is):

```text
Preamp: -5.6 dB
Filter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70
Filter 2: ON PK Fc 200 Hz Gain -2.4 dB Q 0.60
```

Save it as `headphone.txt`, and beside it `headphone.tone`:

```setup
pipe in0 > eq "headphone.txt" > out0
pipe in1 > eq "headphone.txt" > out1
```

In `host.toml` (all about it: [how it gets into the host](../correction.md#how-it-gets-into-the-host)):

```toml
[tone]
my-headphone = "headphone.tone"

[output.headphones]
processes = ["my-headphone", "limiter-patient"]
volume_start_db = -50
```

To see what you have before you listen ([build the tool](../dsp/tone-setups.md#try-it-on-files)):

```sh
tone eq headphone.txt              # the filters as the host reads them
tone show headphone.tone 44100     # what is taken off so that nothing clips
```

The `Preamp:` line stays: it makes room for the boosts, and the host takes off no more than is still missing (then it says "keeps the level"). Expect the music to be about 6 dB quieter, and turn up slowly.

AutoEq computed its filters for a digital equaliser at 44.1 or 48 kHz. Ours follows the analog curve, which can differ in the top octave: in [one real file](https://github.com/jaakkopasanen/AutoEq/tree/master/results/oratory1990/over-ear/Sennheiser%20HD%20650) by 1.3 dB at 13 kHz. That is less than what the measurement
itself is uncertain by there. For exactly AutoEq's curve add `options curve=bilinear`, but only if the output runs at 44.1 or 48 kHz too.

## 4. How far to trust it

The measurement was made on another pair of your model, on an artificial ear. Three things differ on your head:

| | How much | What follows |
| --- | --- | --- |
| **Seal**: glasses, hair, worn pads, ear tips of the wrong size | under 2 dB in the bass for one open model, [7 dB and more](../research/dsp/11-level-headroom-eq-convolution/headphone-correction.md#3-what-a-measurement-can-and-cannot-say) for others | first the fit, then the bass filter. A leak cannot be filled with a boost |
| **Your ear**, above about 8 kHz | 3 to 5 dB between people, at single frequencies up to 20 dB | nothing narrow up there |
| **Your pair** and its age | no survey we could read | do not chase single decibels |

So go through the list of filters:

| Range | Keep | Take out or soften |
| --- | --- | --- |
| below 200 Hz | the shape | set the amount by ear |
| 200 Hz to 2 kHz | everything | |
| 2 to 7 kHz | broad filters, Q up to 3 | halve the gain of narrower ones |
| above 7 kHz | one shelf | narrow filters and **boosts that fill a dip** |

An example for the last row: AutoEq's list for the [Sennheiser HD 650](https://github.com/jaakkopasanen/AutoEq/tree/master/results/oratory1990/over-ear/Sennheiser%20HD%20650) holds a boost of 5.1 dB at 8.8 kHz. If your ear has no dip there, or has it at 10 kHz, the boost makes a peak, and peaks are easier to hear than dips
([worked through with figures](../research/dsp/11-level-headroom-eq-convolution/headphone-correction.md#4-how-much-correction-is-justified)). Listen with half of it, and with none.

To take a filter out, write `OFF` in place of `ON`. If the boosts changed, change `Preamp:` too, or delete that line: the host then finds the right amount. A change of the file counts from the next start of the host, which begins at its low start level.

**Or let the host decide what to trust.** If you have the measurement itself, as text with Hz and dB in columns, and the target of the same measuring head, one line in place of the two pipes does what this section says by hand: it follows the measurement where it speaks of the headphone, and hardly where it speaks of the ear on the measuring head.

```setup
headphone out0 out1 "measurement.txt" target="target.txt"
```

On invented headphones it lands as near to the target at other ears as a good parametric file, and takes about 1 dB less level. It can use several measurements at once, which helps more than any method: [the figures](../dsp/stage.md#how-good-the-correction-is). [`headphone-level-kept`](../dsp/stage.md#the-correction-that-keeps-the-level) in its place takes no level off usual music and turns down the peaks of loud masters.

**Taste, in two bands** behind the file, for each channel:

```setup
pipe in0 > eq "headphone.txt" > lshelf f=105 g=-2 > hshelf f=8000 g=-1 > out0
pipe in1 > eq "headphone.txt" > lshelf f=105 g=-2 > hshelf f=8000 g=-1 > out1
```

## 5. Get the sound out of the middle of your head

Music is mixed for loudspeakers. `speakers-30` in `processes` gives each ear what two loudspeakers would; `speakers-30-off` is the plain sound, about equally loud, to compare. `speakers-30-timed` is nearer to loudspeakers in time and colours instruments at the sides more; it wants `limiter-patient` behind it. Or write `stage out0 out1` into your own setup. What it changes and what it costs: [a stage for headphones](../dsp/stage.md).

## 6. Check by ear

**Equal loudness first**: a small difference in level is easily taken for a difference in sound. Make a second setup that only turns down, `level-only.tone`:

```setup
pipe in0 > gain -5.6dB > out0
pipe in1 > gain -5.6dB > out1
```

Begin with the `Preamp:` value and change it until pink noise is equally loud with both. Then compare the two on music you know well. Changing over means another name in `processes` and a restart, so the host begins at its low start level each time.
For a blind comparison somebody else changes over and does not tell: [testing it yourself](../concepts/what-matters.md#testing-it-yourself).

| Listen to | Right | If not |
| --- | --- | --- |
| a voice you know, spoken | a person, neither in a box nor in a telephone | the range from 200 Hz to 3 kHz: another target, or another measurer |
| a bass line | every note equally loud | one note booms: the filters around 100 Hz, or the seal |
| "s", cymbals | clear, without a sting | lower the filters above 5 kHz, try without boosts there |
| noise in mono | a point in the middle of the head, same at all pitches | the two sides differ: fit, dirt, or a fault. The filters are the same for both |

**Find a sting.** Make a slow, quiet sweep (−40 dB), start at a low volume and listen for a place that jumps out:

```sh
ffmpeg -f lavfi -i "aevalsrc=0.01*sin(2*PI*3000*20/log(4)*(exp(t/20*log(4))-1)):s=44100:d=20" -sample_fmt s32 sweep-3k-12k.flac
```

It runs from 3 to 12 kHz in 20 seconds; the frequency at `t` seconds is 3000 × 4^(t/20). Put the headphones on again and repeat. A place that moves is the fit, not the headphone: leave it. For one that stays, try
`peak f=… q=3 g=-3`, and keep it only if music gains too.

## What goes wrong

| | Cause |
| --- | --- |
| thin, no bass | leak; or the `Preamp:` applied twice, by another program as well |
| the bass crackles | boost beyond what the driver can do: lower the shelf |
| the host does not start | its message names the file, and for a typing error the line. Files that begin with "GraphicEQ:" are another format: export "parametric" |
| wireless or noise-cancelling headphones sound odd | they equalise themselves, often differently by mode. Take a measurement of the same mode |

## Ask your LLM

- "My headphones are (exact model, pads). Read `docs/correction/headphones.md`, look at the measurements that AutoEq lists for them, tell me where the measurers disagree, and write `headphone.txt` and `headphone.tone` without narrow filters above 7 kHz."
- "Here is my `headphone.txt`. Which of these filters are worth keeping by section 4, and how much level do I get back?"
