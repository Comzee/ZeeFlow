# Clocks and buffers

Two questions decide whether a playback chain works: **whose clock sets the pace**, and **how much audio waits in line**. Read this
before you choose a protocol, an output or a buffer size.

## One clock is in charge

Digital audio is a list of numbers and a clock. The clock says when each number becomes a voltage. The clock that times that
conversion is the only one whose precision reaches the sound; every other clock in the chain only has to keep the line filled.

Who owns that clock depends on how the DAC is connected:

| Connection | Who sets the pace | What the sending side must do |
| --- | --- | --- |
| **USB, asynchronous** (nearly every USB DAC today) | the DAC's own oscillator | read the DAC's *feedback* and send exactly as many samples as it asks for |
| USB, adaptive or synchronous (older devices) | the computer | keep an even pace; the DAC follows it |
| **I2S, the DAC side is master** | the DAC's or the audio board's oscillators | deliver data on the clock it is given |
| **I2S, the computer is master** | the computer's audio clock | make the bit clock itself, so that clock's quality counts |
| S/PDIF, AES, optical | the sender; the clock is mixed into the data | send an even signal; the DAC recovers the clock from it |

"Master" is the side that drives the clock lines, "slave" the side that follows. Details: [USB output](../../target/usb-output.md) and
[I2S output](../../target/i2s-output.md).

**Asynchronous USB** in one paragraph: high-speed USB has a slot every 125 µs, 8,000 a second. At 768 kHz each slot carries 96 stereo
samples; at 705.6 kHz it must be 88 or 89, 88.2 on average. The DAC counts its own clock against those slots and reports the exact
figure, for example 88.1985. The computer adds it up and sends 88 or 89 to match. No sample is changed; only how many travel in each
packet ([USB 2.0 specification](https://www.usb.org/document-library/usb-20-specification), section 5.12.4.2). The report is a
measurement of the DAC's clock: on one USB interface we built on, it stayed 17 parts per million below nominal and moved by less than
0.1 in a second.

Many DACs also put their own buffer and clock behind the input, and then that clock, not the incoming one, times the conversion. Others, often in a
"NOS" or "direct" mode, convert straight from the I2S clock you send. Look it up for your DAC.

## Why a pull protocol follows the DAC

Two oscillators are never equal. Ordinary ones differ by 10 to 100 ppm (parts per million). If the sender goes by its own clock,
the receiver's buffer slowly fills or drains:

| Difference | Samples per second at 705.6 kHz | Drift in a 5 minute track | A 300 ms buffer is empty or full after |
| --- | --- | --- | --- |
| 10 ppm | 7 | 3 ms | 8 hours |
| 50 ppm | 35 | 15 ms | 100 minutes |
| 100 ppm | 71 | 30 ms | 50 minutes |

So something has to give:

| Design | How it deals with drift | Price |
| --- | --- | --- |
| **Pull**: the receiver asks when it has room | it asks a little more or less often; nothing else to do | the sender must be able to work ahead |
| Push, sender's clock | the receiver drops or repeats samples, or resamples | the samples are no longer the ones that were sent |
| Push with rate reports | the receiver reports its rate or fill, the sender steers its timing | a control loop to write and tune |
| Shared network time (PTP) | every device steers its clock to a common one | complex; its purpose is many devices in step |

ZeeFlow is a pull protocol. The chain of pulls runs from the DAC backwards: the DAC takes samples, the target's queue gets room, the
target asks for the next burst, the host answers. No clock crosses the network, and the host's clock plays no part. For several rooms
in step you need shared time as well, which this design does not provide. More: [comparison](../../protocol/comparison.md).

In a one-box chain it is the same: the sound driver takes samples at the DAC's pace and wakes your program when there is room.

## Buffers

A buffer is audio that waits. It turns "exactly on time" into "on time on average".

| A buffer fixes | A buffer does not fix |
| --- | --- |
| late answers, network hiccups, a busy host, garbage collection | a host that is too slow on average |
| uneven arrival: samples leave at the DAC's pace, however they came | a poor conversion clock |
| lost packets, together with TCP, which sends them again | electrical noise from the machine beside the DAC |
| clock drift, for a while; for good only with pull or feedback | wrong samples: bad DSP, clipping, an unwanted resampler |

There are several in a row, each with its own purpose:

| Buffer | Usual depth | Survives |
| --- | --- | --- |
| Host: finished samples ahead of the network | 0.1 s to minutes | bursts of other work on the host |
| Target: samples in RAM | 0.1 s to the whole track | network and host stalls |
| Output queue: handed to the USB or I2S hardware | 1 to 300 ms | late wake-ups of the target's own programs |
| Inside the DAC | well under 1 ms to about 1 s | whatever the maker chose |

Ours, as built: the target keeps 300 to 400 ms ahead of the DAC, of which 200 to 300 ms is already queued at the USB controller, and
asks for 100 ms at a time.

Size for the **longest stall**, not the average, and then add as much again. What depth costs is reaction time: a volume change made
in the host is heard only when the audio already in line has played, and so are pause and stop unless the target acts on them
itself. At a few hundred ms the change follows the slider by that much. From some seconds on, volume has to move ([RAM preload](ram-preload.md#volume-and-eq)).

## Bursts or a steady trickle

The same average can travel as one burst every 100 ms or as thousands of evenly spaced packets.

| | Bursts (ZeeFlow) | Steady trickle |
| --- | --- | --- |
| On the wire | 768 kHz, 32 bit: 614 kB every 100 ms, about 6 ms at 100 MB/s, then silence | a packet every 0.1 to 1 ms, always |
| Target | sleeps between bursts | wakes for packets all the time, unless the network chip groups them |
| Host | works ahead and answers when asked | must itself be punctual |
| Limit | the peak rate: a slow adapter can lose packets in a burst | every packet is a deadline, small buffers |

705.6 kHz needs at least 3,900 packets a second. On a Raspberry Pi CM4 they arrived in bursts and cost 84 network interrupts a second; the network chip
groups them. On a board with a USB 2.0 network adapter, full-speed bursts did cause lost packets. TCP repaired them, and limiting the
sender to 8 MB/s made them stop. That limit is a setting for each target, not a change of protocol.

What either pattern does at a DAC's analogue output is not measured yet, and we know of no published figure. Bursts let the target sleep longest; a steady trickle keeps its load most even ([what matters](what-matters.md)). We chose bursts, for simplicity and time asleep.

The next step beyond bursts is no traffic at all during play: [RAM preload](ram-preload.md).

## Underruns

An underrun is an empty line: the DAC wants a sample and there is none. You hear a click, a gap, or a mute and restart.

- The target plays silence, counts it and carries on. It never repeats old samples.
- Counting is essential. A single missing block in an hour is easy to miss by ear and obvious in a counter.
- An underrun is a fault, not a quality. Without one, a deeper buffer plays exactly the same samples.

| Pattern | Look at |
| --- | --- |
| Only at the start | the first fill is too small, or the DAC needs time to lock: begin with some silence |
| Regular, every few minutes | clock drift: something pushes, or ignores the feedback |
| When other work runs | shared cores, swap, disk ([isolation](../kernel/isolation-and-interrupts.md)) |
| Constant at the highest rate only | DSP slower than real time, a 100 Mbit link, a limit on the sending speed |
| None counted, clicks heard | the DAC or its cable: mute relay, lost lock, or clipping in the DSP |

## Gapless, and changes of rate

**Gapless**: the last sample of one track is followed directly by the first of the next. That is a job for the host: decode exactly the
right number of samples, and treat tracks of the same rate as **one stream**. The filter must run on across the join. If each track is
filtered separately and the results are put end to end, the filter's tail and lead-in land at the join, and you hear it on live albums.

**Rate changes**: digital audio has two families, multiples of 44.1 kHz and of 48 kHz. Many DACs have an oscillator for each.

| From, to | What happens |
| --- | --- |
| same output rate | nothing: one stream, gapless |
| 44.1 to 88.2 kHz files, both upsampled to 705.6 kHz | a different filter in the host, same output rate |
| 44.1 family to 48 family | the DAC changes its clock. A new ZeeFlow stream: play out, stop, new rate, a short silence, start |

DACs mute and lock again when the clock changes, and some click. Sending true silence just before and after helps. With I2S, letting
the clocks run on between tracks instead of stopping them is something to try if your DAC clicks at each start: it then keeps its lock.

## The bits are the same either way

Buffer size, bursts, protocol, kernel and cable do not alter the numbers. Ethernet and TCP check their data, and TCP repeats what was lost. The samples
that leave a correct target are the ones the host made. That is a claim you can test, so do:

1. Turn off random dither, or fix its seed, so that the host makes the same output twice.
2. Save what the host sends, and what the target is about to hand to its output.
3. Compare: `cmp host.raw target.raw`, or `sha256sum` of both. One differing byte is a bug, not a nuance.

So everything on this page can change only three things: whether a sample is late (an underrun), when it is converted (the DAC's
clock), and what electrical activity surrounds it. Keep those apart and most arguments about playback software become short.

## Ask your LLM

- "Read `docs/concepts/clocks-and-buffers.md` and `protocol/zeeflow-v1.md`. My DAC is (model), connected by (USB or I2S). Find out who
  owns the clock and tell me what my target must do."
- "I hear a click about every (N) minutes. Use the underrun table in `docs/concepts/clocks-and-buffers.md` and tell me which
  counters to read, in order."
