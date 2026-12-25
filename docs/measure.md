# Did it work? Measure

Do these in order. The first four decide whether your chain is right; the rest tell you how quiet the machine is.

| # | Question | How | Pass |
| --- | --- | --- | --- |
| 1 | Do the right samples arrive? | play a file with the DSP off and volume at 0 dB; compare a hash of the samples at the host's input and at the target's output buffer ([reference receiver](../protocol/reference/) writes a WAV) | identical |
| 2 | Is the DAC really getting that rate and depth? | the DAC's display; on Linux `cat /proc/asound/card*/stream0` and `.../pcm0p/sub0/hw_params` while playing | the rate and format you sent |
| 3 | Are there gaps? | the target's underrun counter after a few albums; then again while you copy large files over the same network | 0 |
| 4 | Is the DSP right? | feed test signals, compare with an exact calculation, look at the spectrum of the result (float64 in, before the last word length) | error where the design says |
| 5 | How far ahead is the host? | fill level of the target's buffer over time; DSP time per second of music | never near empty; well under 1 |
| 6 | How busy is the machine? | interrupts and context switches a second, per core: [verify](kernel/verify.md) | lower than before your change |
| 7 | How late does the output thread wake? | `cyclictest` or `rtla`, under the load of real playback: [verify](kernel/verify.md) | far less than what is buffered |
| 8 | What leaves the DAC? | an audio interface and a loopback: tone, noise floor, jitter test tone (J-Test) | no worse than before |

## Compare like with like

- Change **one thing at a time**, and measure before and after on the same track, rate and length.
- Repeat: a busy machine gives another figure each time. Give the spread, not only the best figure.
- Know the limit of the instrument: a loopback of the interface alone shows its own noise and distortion.
- Listening to two settings of the host: the player does it blind, with **Compare blind** in the sound panel. It matches loudness and time, draws the order, counts, and says what the result shows: [the blind listening test](dsp/listening-test.md).
- Listening to anything else, such as two DACs: match levels to 0.1 dB with a meter, let somebody else or a program choose, and write your answers down before you look. How many trials and how many right: [testing it yourself](concepts/what-matters.md#testing-it-yourself).
- The checks above show how quiet the machine is. What that does for the sound is the next question: an analyser at the DAC's output, or a comparison by ear in random order, answers it.

## Ask your LLM

- "Read `docs/measure.md`. Write a script for my target that records checks 3, 5 and 6 once a minute into a CSV, using less than 1 % of a core, and plots them."
- "Here are my figures from before and after. Which differences are larger than the spread between runs?"
