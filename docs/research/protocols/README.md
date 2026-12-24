# Network audio protocols

How other systems carry audio over a network: who owns the clock, what the buffers do, which formats pass, how devices are found, and what may be built on. Read in public specifications,
open source code and makers' own posts on 2026-12-23. We ran none of these systems for this survey; what we measured ourselves is in [ZeeFlow's design](../../../protocol/design.md).

For choosing a system, the short [comparison](../../../protocol/comparison.md) is enough. This topic is for building or improving one. Letters (a) to (f) grade the claims as in the [library's README](../README.md#how-claims-are-graded).

## The ten things to know

1. **There are three owners of the clock, and the choice decides the rest:** the DAC, the sender, or a shared network time. With one DAC, let the DAC own it: nothing has to be corrected. Several DACs in step always need a correction somewhere.
   → [clocks-and-sync.md](clocks-and-sync.md)
2. **"The DAC owns the clock" does not need a request for each portion.** Roon's core learns the DAC's clock from a few packets every few seconds and sends at that pace. ZeeFlow and PulseAudio ask. All leave the samples alone. → same, §2
3. **Every open multi-room system changes samples:** it drops or repeats single ones, resamples, or skips and pauses. The tolerated error ranges from about 0.1 ms to 10 ms. → same, §3
4. **Roon moved from UDP to TCP in 2017 and reported less work on the target,** because it wakes less often. The buffer grew from 2.5 to 10 s, and play still starts within a few hundred milliseconds. → [buffering.md](buffering.md) §1, §2
5. **A deep buffer is only pleasant if it can be thrown away.** Sendspin and PulseAudio can drop audio that has not been played; Roon keeps it through a pause. ZeeFlow v1 can only play it out or close. → same, §3
6. **A short loss at the end of a burst costs about 200 ms with Linux defaults.** Two timers in the kernel have that value. It is a setting, not a law. → same, §4
7. **DSD needs its own silence.** All five Linux DSD formats are filled with the byte 0x69. In DoP, one frame without the marker takes the DAC out of DSD. → [formats.md](formats.md) §2
8. **MQA needs nothing from a protocol except untouched bits.** → same, §3
9. **Discovery is nearly always multicast DNS, and it is the part that fails.** Keep a typed address as the way that always works. → [discovery-and-control.md](discovery-and-control.md)
10. **Open to read, open to use and free of patents are three different things.** → [licences-and-code.md](licences-and-code.md)

What we take from it: **[lessons for ZeeFlow](lessons-for-zeeflow.md)**.

## Settled, contested, open

**Settled**
- Two free oscillators drift apart; a system must follow one or correct the audio (a).
- TCP carries high-rate audio on a home network, if the buffer is longer than the repair (b, c; [our measurements](../../../protocol/design.md#what-we-measured)).

**Contested**
- Explicit requests or a model of the DAC's clock. Roon's designer built both and prefers the model, mainly because one design then serves one room and many (c).
- How exact several rooms must be. Roon aims at 1 ms, Sendspin demands 1 ms and aims at 0.5, Snapcast reports under 0.2, Lyrion corrects from 10 ms. We found no listening test behind any of these numbers.

**Open:** [open-questions.md](open-questions.md), with the list of what could not be read.

## Pages

| Page | Holds | Read it when |
| --- | --- | --- |
| [clocks-and-sync.md](clocks-and-sync.md) | the three clock models, how each system hides drift, how rooms start together | choosing push or pull; thinking about several rooms |
| [buffering.md](buffering.md) | depth, start, pause, seek, gapless, lost packets, TCP's timers | sizing a buffer; making skip and stop fast |
| [formats.md](formats.md) | rates and depths, DSD and DoP rules, MQA, what else changes bits | adding a format |
| [discovery-and-control.md](discovery-and-control.md) | how devices are found, where the queue lives, volume, security, versions | adding discovery or a control channel |
| [licences-and-code.md](licences-and-code.md) | which specification may be used, which code exists, patents | before you build on one |
| [systems.md](systems.md) | each system in one paragraph: what it is and what it teaches | looking up one name |
| [lessons-for-zeeflow.md](lessons-for-zeeflow.md) | what ZeeFlow does the same, ideas with sources, what not to copy | planning the next version |
| [open-questions.md](open-questions.md) | what is not known, what could not be read | judging how far to trust this topic |
| [sources.md](sources.md) | every source, its address and how far it was read | checking a claim |

Related: [clocking models](../engineering/clocking-models.md) (PTP, servo loops, formulas), [raw Ethernet and packet headers](../engineering/network-transport.md), [packet pacing](../engineering/packet-pacing.md),
[gapless through a long filter](../engineering/gapless-playback.md), [RAM preload](../../concepts/ram-preload.md).
