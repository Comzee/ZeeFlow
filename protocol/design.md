# Why ZeeFlow is the way it is

The bytes are in [zeeflow-v1.md](zeeflow-v1.md). This page gives the reasons, helps you choose the one setting that matters (the pacing
rate), and says what the delay means for volume, video and several rooms.

## Pull, not push

The DAC's clock decides when each sample is played, and no two clocks agree exactly. So either the source follows the DAC, or somebody drops,
repeats or resamples audio. In ZeeFlow the target asks when it has room, so the source follows by itself: no rate reports, no control loop,
no clock on the network. The numbers are in [clocks and buffers](../docs/concepts/clocks-and-buffers.md#why-a-pull-protocol-follows-the-dac).

Pull also gives you, for free:

- **Flow control.** The host cannot overrun the target.
- **A simple host.** It needs no precise timer, only an answer in time. It may prepare audio ahead.
- **Any buffer depth.** 400 ms or a whole track is the target's decision; the host does not need to know.
- **Easy fault finding.** Every AUDIO belongs to a REQUEST, so "who was late?" has an answer.

Plain TCP without requests pulls too: when the reader stops, the sender blocks. Explicit requests add three things: the traffic comes in clean
bursts at a moment the target chose, the host learns how full the target is, and a deliberate end differs from a crash.

## TCP, not UDP

| Question | TCP | Your own UDP protocol |
| --- | --- | --- |
| Lost packet | sent again by the kernel | you write that, and test it |
| Order, checksums, flow control | there | you write them |
| Delay when a packet is lost | usually a few ms; about 200 ms when Linux has to wait for its timer | as good as your code |
| Works on every system and language | yes | yes |

UDP is right when the delay must stay at a few milliseconds, as on a stage. Here the queue holds several hundred ms, so a repair is always in
time. That is why the queue must be **longer than TCP's worst ordinary repair**: we saw repairs of 203 to 208 ms with no gap in the music.
100 ms would not have been enough. Keep 300 ms or more.

## Bursts of 100 ms

| Portion | Requests per second | Effect |
| --- | --- | --- |
| 1 ms | 1,000 | the target never sleeps; every millisecond is a deadline for the host |
| 10 ms | 100 | ten times the wake-ups of the next row; the queue still has to cover TCP's 200 ms repair |
| **100 ms** | **10** | about 3 wake-ups for each burst; the queue stays a few hundred ms |
| 1 s | 1 | rarer still, but the queue and all delays grow to seconds |

100 ms is a compromise between the rows above. The number of network packets is the same; they come in a group, with silence after it. To wake
only once for the header and once for the samples, a Linux receiver sets
[`SO_RCVLOWAT`](https://man7.org/linux/man-pages/man7/socket.7.html) to the number of bytes it still needs. What 10 bursts a second or a steady trickle do at the DAC's output is not measured yet.

## Pacing, and how to choose the rate

A burst from a fast host leaves at the speed of its network card. Something behind it may not keep up: a switch between a 10 Gbit/s host and a
1 Gbit/s target, or a USB network adapter. It throws packets away, TCP repairs them, and you see it only as late answers. **Pacing** makes the
host send the burst a little slower.

**Pick a start value for each target:**

| The target's network | Start with | Why |
| --- | --- | --- |
| Gigabit, built in (Pi 4, CM4, Pi 5, PC) | 100,000,000 bytes/s | 80 % of the line; measured by us on a CM4 |
| Gigabit behind USB 2.0 (USB adapters, Pi 3B+, some streamer boards) | **8,000,000** | measured by us on one such board, up to 192 kHz |
| 100 Mbit/s | 8,000,000 to 10,000,000 | the line carries under 12,000,000; not tried |
| Wi-Fi | twice the stream's rate, and a deeper queue | not tried |

**Two limits.** Above: 80 % of the slowest line on the way. Below: at least 1.3 times the stream, `rate x 8` bytes per second. A burst then
takes `burst bytes / pace`: at 768 kHz 6 ms at 100,000,000, and 77 ms at 8,000,000, which leaves little time to catch up after a stall.

**Then test it.** Play for a few minutes at your highest rate and watch:

```sh
ss -tin dst 192.168.1.50      # on a Linux host: "retrans" should stay the same, "pacing_rate" shows the limit
ip -s link show eth0          # on the target: RX errors and dropped should stand still
```

If retransmissions or errors grow, halve the rate. If the receiver's longest answer time comes near 200 ms, a TCP timer was involved: halve it
as well. A few losses may remain. On a Linux host (6.11 or later) `sysctl net.ipv4.tcp_rto_min_us=40000`, set before the host program starts,
brings a lost last packet back after about 50 ms in place of 210
([measured](../docs/research/protocols/buffering.md#why-a-repair-takes-about-200-ms-and-what-could-shorten-it)).

**How to set it.** On Linux the kernel does it for one socket: `SO_MAX_PACING_RATE`
([tc-fq](https://man7.org/linux/man-pages/man8/tc-fq.8.html)); since kernel 4.13 TCP does this
[itself](https://github.com/torvalds/linux/commit/218af599fa635b107cfe10acf3249c4dfe5e4123), without the `fq` scheduler. On Windows and macOS send
the burst in pieces of 16 KiB and wait between them, as the [reference sender](reference/zeeflow_sender.py) does.

## What we measured

All with our C++ sender on a Linux host, real music, and no underrun in any row.

| Target | Rate | Pace, bytes/s | Request to whole answer | Receive errors at the network adapter |
| --- | --- | --- | --- | --- |
| CM4 board, built-in gigabit | 705.6 and 768 kHz | 100,000,000 | 8 ms mean, 19 ms longest | - |
| Small streamer board, network behind USB 2.0 | 44.1 to 192 kHz | 25,000,000 | **209 ms** longest at 44.1 kHz, in every play | 41 to 254 in every play of about a minute |
| the same | 44.1, 48 and 192 kHz | 8,000,000 | 3.6 ms longest at 44.1, 23 ms at 192 kHz | 0 in eight plays of nine, 6 in the ninth; a few at the first fill |

- Losing packets did **not** make a gap: the queue was deeper than the repair. The low rate buys margin, not better samples.
- The adapter itself reports these errors, and each one is a lost packet (its driver counts some twice). Whether its buffer was full or USB fetched them too late, we do not know.
- Without pacing, a switch between 10 Gbit/s and 1 Gbit/s held about 320 to 350 kB of a burst and dropped the rest. A 768 kHz burst is 614 kB.
- On the CM4 the receiver woke about 30 times a second, and its queue to the DAC never fell below 200 ms.

## The delay, and what it means

| Part | Typical |
| --- | --- |
| Host: DSP, long filters, audio prepared ahead | tens of ms to seconds; look it up in your host |
| Network: one burst | 5 to 80 ms, inside the queue's time |
| Target's queue | 300 to 400 ms in ours; the whole track with preload |
| DAC | about 1 ms or less, up to 1 s in some |

- **Volume and EQ in the host** are heard after the whole chain: about half a second is normal. With a deep queue, move
  the volume behind it, to the DAC or the target.
- **Stop:** END plays out the queue. For instant silence close the connection without END.
- **Skip:** at the same rate the host can simply go on with other samples in the same stream; the change is heard after the queue. At another rate it is a
  new stream.
- **Position:** what is heard right now is about *all frames sent so far, minus `fill_frames` of the latest request*. Use that for a progress bar.

### Video

Delay is no problem if it is constant: the video player shows the picture later by the same amount. Its audio offset setting does this; in
[mpv](https://mpv.io/manual/stable/#options-audio-delay) a negative `--audio-delay` delays the picture. Take a clip of a clapping hand and adjust once. It stays right, because the queue
keeps its level. For games, and for playing an instrument, the chain is too slow; use a direct connection. We have not tried ZeeFlow with video.

### Several rooms

Not supported, on purpose. Two targets each follow their own DAC. Clocks 50 ppm apart drift by 180 ms in an hour, which is heard as an echo. To hold them
together, devices need a common time and must stretch or drop audio, or steer their clocks. That is what
[Snapcast, AirPlay 2 and AES67](comparison.md) are for. Different music in different rooms works: one stream for each target.

## Preload: asking until the end

The receiver may ask as fast as it likes. A target that asks until END has the whole track in RAM and then plays with a silent network. v1
allows this as it is; the consequences (how much RAM, volume, stop, gapless) are in [RAM preload](../docs/concepts/ram-preload.md). Three facts of the
protocol to keep in mind:

- the host should compute **faster than real time**; a slower one makes the [start later](../docs/concepts/ram-preload.md), and must still answer every request within 2 s;
- after END the connection is gone, so stop and pause need another way to reach the target;
- if the RAM fills up before END, ask for a small piece at least every second, or the sender gives up after 2 s.

### What the host must do, so that a target may ask at full speed

A host made for normal play is asked ten times a second and is always ahead. A preloading target asks again the moment an answer is in, so it finds the
host's buffer empty all the time. Four rules:

1. **Never fill up with silence.** To a target that stores the track, zeros in place of missing samples are part of the music: a hole, with no
   underrun counted on the target. Late is harmless, wrong is not.
2. **Answer short, or later.** Wait until a useful piece is ready, for example half of the request, but no longer than 1 s; then send what there is. At
   least one frame, and inside the receiver's 2 s. Do not answer with a few frames at a time, or the two ends flood each other with small messages.
3. **Send END after the last sample**, by itself, when the queue of tracks is over. Without it the target never knows that it has everything. A little
   true silence before END (the tail of a filter) does no harm.
4. **Do not take "sent" for "heard".** Position, track change and "finished" run ahead by all that the target has stored.

How our own host stands, from its code:

| Rule | An output with `preload = true` ([more](../docs/concepts/ram-preload.md#what-our-host-does)) | An ordinary output |
| --- | --- | --- |
| 1 | kept: when its buffer runs dry it waits. Only after 1.5 s without a single sample does it add silence, and counts an underrun | not kept, on purpose: it adds silence up to the size of the request and counts an underrun |
| 2 | not kept: the sender always fills the whole request before it answers. So the DSP must make 300 ms of music in well under 2 s, or the target gives up | does not arise: the silence of rule 1 fills the request |
| 3 | kept: END follows the last track and the filter's tail | the same |
| 4 | kept: position and end are reckoned by the clock, from END on | kept, from `fill_frames` |

Tracks of one rate are one stream; a change of output rate is END and a new one. The reference sender keeps rules 1 and 3; its source must simply deliver within 2 s.

The reference receiver shows the principle with `--preload`. On one machine, 2 s of 768 kHz audio (12.3 MB) from our C++ sender
were loaded in 0.14 s, at the sender's default pace. Our real targets do not preload.

## Ask your LLM

- "Read `protocol/design.md`. My host has (network), my target is (board) behind (switch or adapter), my highest rate is (rate). Choose a pacing rate and
  give me the commands to check it."
- "My receiver's longest answer time is (N) ms and I use (pace). Use the measurements in `protocol/design.md` to say what is likely wrong."
