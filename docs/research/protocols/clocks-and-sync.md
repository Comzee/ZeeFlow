# Who owns the clock

Two oscillators never agree. At 50 ppm apart, two devices drift by 180 ms in an hour. Every system must therefore follow one clock or change the audio. The theory, the formulas and PTP are in
[clocking models](../engineering/clocking-models.md); this page says what each real system does.

## 1. The three owners

| Owner | How it works | Samples changed? | Systems |
| --- | --- | --- | --- |
| **The DAC** | the target asks, or lets TCP fill up, or the host learns the DAC's pace | no | ZeeFlow, PulseAudio's network stream, UPnP and any HTTP or NFS player, SlimProto with one player, Roon with one zone, NAA |
| **The sender** | audio leaves in real time, often with a time stamp; the target adapts | yes, or the target bends its clock | Snapcast, Sendspin, AirPlay, Songcast, Roc, VBAN, PipeWire's RTP in its default mode |
| **A shared network time** | all devices lock to one clock with PTP; a stamp says when each sample is due | no, if the DAC's own clock is steered | AES67, RAVENNA, Dante, AVB and Milan |

AirPlay 2 mixes the last two: it uses PTP for the time, but an open receiver on an ordinary DAC still has to stretch or shorten the audio [shairport-readme].

**The DAC owns the clock only as far as the last link allows.** With S/PDIF behind the target, the target's output clock is the master, not the DAC's. Both Roon's staff and NAA's author say so [raat-clock, naa-clock] (c).

## 2. Three ways to follow the DAC

**Ask for each portion.** ZeeFlow asks for 100 ms at a time. PulseAudio has done the same for many years: its server holds a target length, asks when there is less, and never asks for less than `minreq` bytes at once,
so that the client is not woken for crumbs [pa-attr] (a). ZeeFlow's burst is that `minreq`.

**Let the pipe fill.** An HTTP or NFS player reads when it has room; TCP's window stops the server. No audio message is needed. The server never learns how full the player is, unless a second channel tells it, as in SlimProto.

**Learn the DAC's clock.** Roon's core exchanges a few packets every few seconds, estimates the endpoint's clock, and sends at that rate. An error of up to about a second would be harmless, because the buffer absorbs it; the
usual error is given as hundreds of microseconds [raat-clock] (c). Its designer had built an earlier protocol with explicit requests, and judged this one better: the older had "about 2.5x as much surface area, a lot more chatter",
and separate paths for one room and for many, of which the second was never tested enough [raat-clock] (c).

*Our reading (f):* the argument is strong for a system with many rooms. ZeeFlow has one DAC for each stream, sends ten 16-byte requests a second, and needs neither a clock model nor a timer in the host. If several rooms ever became a goal, the model
would be the better base.

## 3. How the others hide drift

| System | Time reference | Correction | Limits in its code or text |
| --- | --- | --- | --- |
| **Snapcast** | client and server exchange time stamps over the same TCP connection | drops or repeats single samples | starts at 0.1 ms, speed change at most 0.05 %; a jump when the median error passes 2 ms [snapcast-stream] |
| **Sendspin** | bursts of at least 8 exchanges, at most 10 s apart; the best one feeds a Kalman filter for offset and drift | free choice; suggested: delete or repeat frames, 21 µs at a time | error within ±1 ms required, ±0.5 ms desired; speed within ±0.5 % over 150 ms [sendspin] |
| **AirPlay, in Shairport Sync** | NTP-like (AirPlay 1), PTP (AirPlay 2) | inserts or removes frames by interpolation, optionally with soxr | tolerance 2 ms, resync at 50 ms [shairport-conf] |
| **Roc** | the length of the receiver's queue | continuous resampling, ratio from a slow PI controller | the simplest setting drops or repeats, below 0.5 ms for each second [roc-resampler] |
| **PipeWire RTP** | queue length, or a shared clock with `sess.ts-direct` | a delay-locked loop adjusts the consumption; none with a shared clock | throws the buffer away when it runs empty or full [pw-rtp] |
| **Lyrion (SlimProto)** | each player reports its play position | tells one player to skip ahead or pause | looks about once a second, acts from 10 ms [lms-controller, lms-sb2] |
| **Roon, several zones** | one zone is the clock and pulls; the others get its pace | the others compensate themselves | aims at 1 ms [raat-kb] (c) |
| **NetJACK2** | the network stream itself | none, if the far machine has no sound card; otherwise a resampler | [netjack2] |
| **Songcast** | optional stamps in units of the sender's audio clock | left to the receiver | [ohm] |
| **VBAN** | none: a packet has a counter, no time | left to the receiver; its text asks the sender for "perfect time regularity" | [vban] |

Three things stand out.

- **A queue length is a poor clock, a stamp is a good one.** Systems that aim below a millisecond send time stamps and measure the round trip. Those that look only at the queue need slow controllers.
- **The best exchange beats the average.** Sendspin feeds its filter only the exchange with the shortest round trip of each burst, because delay is the error. That costs nothing and suits any measurement of time over a network.
- **None of these is bit-exact in several rooms,** by design. With time stamps and clocks that can be steered, as in AES67 hardware, the samples can stay whole; ordinary USB DACs cannot be steered.

## 4. Starting together

Starting is a separate problem from staying together. Every system answers it the same way: fill all buffers first, then give a moment in the future.

- Lyrion waits until every player reports a full buffer, then sends each the time on *that player's own clock* at which to begin, by default 200 ms ahead [slimproto, lms-controller].
- Sendspin lets each player say how long it needs before its first sound (`required_lead_time_ms`), and takes the largest value of the group [sendspin].
- Dante negotiates: the larger of the two latency settings counts [dante-latency].

A target must also know the delay behind it. Sendspin separates two parts: what the device can know (buffers, DAC) it corrects itself; what lies beyond its output (an amplifier with DSP) the user enters.
