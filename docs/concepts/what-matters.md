# What matters: each link of the chain, and what is known about it

One row for each link of a playback chain: what it changes, by which path that can reach the sound, and which figures exist. "Not measured yet" means that we found no
published measurement and made none ourselves. It says nothing in either direction.

What we measured on our own boards: interrupts, lateness of the output, underruns, packets, and the samples bit for bit. What we did not measure: the analogue output of a DAC.

## The list

| Link | What it changes, and how that can reach the sound | Figures so far |
| --- | --- | --- |
| Loudspeakers, headphones, room, and their correction | the frequency response at the ear | differences of whole decibels; audible in controlled tests |
| Dropouts and clicks | samples missing or late | counted by the software; the aim is 0 |
| Bit-perfect path | whether a resampler, a mixer or a volume control changes the samples | yes or no, by checksum |
| Output word length and dither | the level and kind of the rounding error | 16 bit with flat dither: noise at −93 dBFS; 24 bit: −142 dBFS. Without dither the error is distortion |
| Oversampling filter in the host | steepness, ringing, phase and images around the edge of the audio band | [measured for every filter here](../../host/engine/README.md); in the audio band long filters agree to better than −100 dB |
| Noise shaping, DSD modulators | where in the spectrum the rounding noise lies | [measured in the digital signal](../dsp/dither.md): 53 dB less below 10 kHz at 705.6 kHz with one of our shapers |
| Electrical noise at the DAC | leakage and ground currents that reach the analogue stage through a cable's shield | measured on some DACs, see below |
| The clock that times the conversion | sidebands and noise beside each tone | 100 ps of random jitter: −104 dB at 10 kHz; 10 ps: −124 dB |
| Target: tickless or real-time kernel, isolated core, few interrupts | how often and how evenly the processor works, so the current it draws and the ground that the clock and the DAC share | in the machine: 226 interrupts a second at 705.6 kHz, output at most 13 µs late. At the DAC's output: not measured yet |
| Deep buffer, or the whole track in RAM | whether network, disk and decoding work during the music | in the machine: counted. At the DAC's output: not measured yet |
| Steady or bursty network traffic | how often a packet wakes the processor | in the machine: 84 network interrupts a second with bursts at 705.6 kHz. At the DAC's output: not measured yet |

## What is measured so far

**Bits.** A correct chain delivers exactly the samples the host made. This is yes or no and you can check it at home
([the test](clocks-and-buffers.md#the-bits-are-the-same-either-way)).

**Clock.** Timing errors at the converter put small sidebands or noise around each tone. Random jitter of 100 ps limits a full-scale 10 kHz
tone to about -104 dB, 10 ps to -124 dB. Only the clock that times the conversion counts. A DAC with asynchronous USB uses its own.
A DAC that converts straight from I2S uses yours, and there the output's clock is the one that counts ([I2S](../../target/i2s-output.md)).

**Noise and ground.** Two sources with identical bits can differ here. Leakage and ground currents run along USB,
HDMI and coax shields into the DAC.

- GoldenSound measured a DAC fed from a PC over USB with and without an isolator: without it, there was added ultrasonic noise and
  extra jitter spurs. The same page notes that isolation can make some DACs worse
  ([measurements](https://goldensound.audio/2022/04/14/gustard-x26-pro-measurements-f20-firmware-10mhz-clock/)).
- Archimago found that a busy, electrically noisy computer can add anomalies to a USB DAC's output
  ([PC and Raspberry Pi](https://archimago.blogspot.com/2018/12/measurements-intel-i7-pc-and-raspberry.html)), and that an isolator helped
  greatly on one unbalanced DAC with a ground loop
  ([isolator](https://archimago.blogspot.com/2023/02/intona-7055-c-usb-30-superspeed.html)).
- Where there is no ground loop, isolation changes little or nothing. It depends on the DAC and on the wiring.

**Small boards.** Measurements of a Raspberry Pi with a digital audio board: ([Pi2AES](https://goldensound.audio/2021/07/22/pi2aes-streamer-measurements-and-5v-psu-mod-instructions/)). The clock on such a board times the output, not the computer.

**Software activity.** The path: a change of load changes the supply current, that moves the ground voltage, and clock and converter share that ground. For a PC on a USB cable an
effect at the DAC's output has been measured (above). For a separate small target we found no published measurement. [Measure](../measure.md) shows how one could be made.

## What listening tests have covered

| Question | Source | Result |
| --- | --- | --- |
| Random jitter in music | [Ashihara et al. 2005](https://www.jstage.jst.go.jp/article/ast/26/1/26_1_50/_article), listeners' own systems and music | nobody detected 250 ns; six did at 500 ns. Modern DAC clocks are below 0.1 ns |
| Sinusoidal jitter | Benjamin and Gannon 1998, AES preprint 4826 | about 10 ns at the digital input for a loud 20 kHz tone; 20 ns and up on music chosen to reveal it |
| High-resolution against CD quality | [Reiss 2016](https://doi.org/10.17743/jaes.2016.0015), 18 experiments pooled | 52.3 % right where guessing gives 50 %; more with trained listeners. The analysis has been disputed |
| A 16 bit / 44.1 kHz step inserted in the chain | [Meyer and Moran 2007](https://bostonaudiosociety.org/explanation.htm), 554 trials | 49.8 % right: chance. The noise floor was heard at high gain without music |
| Long against short filters, equal below 20 kHz | none that is blind and large enough | open. Computed, they are the same below 20 kHz to better than -100 dB |
| Minimum phase, "apodizing" filters | no independent controlled test found | open |
| Two sources with identical bits into the same DAC | no controlled blind test found | open |
| Knowing what is playing | Toole and Olive 1994, AES preprint 3894 | changes what people report hearing, strongly |

*Open* means that we found no test large enough to answer the question. For scale: with 16 trials, a listener who is right 70 % of the time is missed more often than not.

## What the design here follows from

1. **Causes are removed where that is possible**, also where their effect at the DAC is not measured yet: small target, few interrupts, preloading.
2. **Everything that can be counted is counted**: underruns, lateness, packets, checksums.
3. **The signal is changed on purpose only in the DSP**, where the filter, the noise shaping and the correction are chosen by the listener and each has its figures.

## Testing it yourself

Two settings of our host you compare in the player, which does all of this by itself: [the blind listening test](../dsp/listening-test.md). For everything else, a comparison in random order, with the levels matched:

1. Change one thing only.
2. Match levels within 0.1 dB, with a tone and a meter, not by ear. If the bits are identical, the level already is.
3. Let software or another person pick A or B at random and keep the answers from you.
4. Decide the number of trials beforehand, at least 40, and do not stop early. 26 of 40 right is the usual line (5 % chance of luck).
5. Include something you *should* hear, such as a 1 dB level step. If you miss that, the test is too coarse.
6. Watch for giveaways: a click at the switch, a different delay, a different pause.

The professional version is [ITU-R BS.1116](https://www.itu.int/rec/R-REC-BS.1116/en). For measuring without ears, see
[measure](../measure.md).

## An order to work in

Links with a measured effect at the output first.

| Order | Step | Page |
| --- | --- | --- |
| 1 | no underruns, by the counter, in normal use | [clocks and buffers](clocks-and-buffers.md) |
| 2 | bits proved identical, no clipping in the DSP | [the test](clocks-and-buffers.md#the-bits-are-the-same-either-way) |
| 3 | no hum or noise at high gain; power and ground in order | [target](../../target/README.md) |
| 4 | room, speakers, headphones, level; correction in the host | [host](../../host/README.md) |
| 5 | filter, dither and noise shaping | [the host's engine](../../host/engine/README.md) |
| 6 | the clock, if your DAC runs on the source's clock | [I2S](../../target/i2s-output.md) |
| 7 | kernels, isolation, preload | [kernel](../kernel/README.md), [preload](ram-preload.md) |
