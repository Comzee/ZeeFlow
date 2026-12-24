# The premise: player, host, target

```
PLAYER ── files, addresses ──> HOST ── finished samples ──> TARGET ── USB or I2S ──> DAC
library, queue, web page       DSP: upsampling,             small computer beside the DAC:
streaming service, UPnP        noise shaping, volume        receives, buffers, delivers on time
```

Playback is three jobs with different needs. This guide keeps them apart, so that each can run on the machine that suits it.
You can still put two or all three in one box. This page says what each job needs, and how to choose a split.

## The three jobs

| | Player | Host | Target |
| --- | --- | --- | --- |
| Work | finds music, keeps the queue, shows a web page, hands over a file or an address | decodes, does all the DSP, hands over finished samples | keeps a buffer, feeds the DAC |
| Load | light, irregular, lots of software | heavy (depends on the DSP) | almost none |
| Deadline | none: a second late is a slow button | must stay ahead of the music on average | hard: the next samples must be there every time |
| Typical machine | NAS, container, Windows, macOS, anything | PC, mini PC, virtual machine | Raspberry Pi or a small x86 board |
| Chapter | [player](../../player/README.md) | [host](../../host/README.md) | [target](../../target/README.md) |

The player never touches a sample. It has no deadline, so other work on the same machine does no harm, provided it does not share a box with a job that has one.

The DAC is the fourth part, and it owns the time: its clock decides when each sample is converted
([clocks and buffers](clocks-and-buffers.md)).

## What "clean" means here

"Clean" here is a short list of things you can count:

| Property | How you see it | Why it matters |
| --- | --- | --- |
| Few programs | `ps`, on a small image a dozen of your own | fewer things that can run at the wrong moment |
| Few interrupts, and none on the audio core that do not belong there | `/proc/interrupts`, read twice | an interrupt stops whatever that core was doing |
| Wake-ups on time | worst lateness of the output thread, against the depth of its buffer | late by more than the buffer is a dropout |
| Nothing waits for a disk | the system and the music are in RAM, no swap | one slow read can take longer than a small buffer lasts |
| Quiet electrically | own power supply, no fans or disks, no ground loop | the only way a machine with correct bits can still reach the analogue output |

For scale, two targets of ours, playing, whole board:

| Target | Output | Interrupts per second | Of those, network | Latest wake-up of the output thread |
| --- | --- | --- | --- | --- |
| Raspberry Pi CM4, our kernel, module and image | USB, 705.6 kHz | 226 (47 on the audio core) | 84 | 13 µs, with at least 200 ms queued |
| Raspberry Pi CM3+, same software | USB, 192 kHz | 18,428 (47 on the audio core) | in the USB figure: its network adapter is on USB | 25 µs, with at least 200 ms queued |

Both played without an underrun. The difference is the USB controller of the older chip, not the software
([boards](../../target/raspberry-pi.md)). 13 µs is less than a ten-thousandth of the 200 ms in hand. From there on, cleaning is no longer about dropouts but about electrical activity beside the DAC; its effect at the DAC's output is not measured yet
([what matters](what-matters.md)).

## The rule that decides what must be clean

**The less a machine has to do while music plays, the less its cleanliness matters.**

So ask of each box: *what must it do on time, during the music?*

| Split | Must do something on time during play | So keep clean | May be dirty |
| --- | --- | --- | --- |
| Player / host / target, three boxes | target: every few ms. Host: an answer every 100 ms or so, with a few hundred ms of slack | the target; the host reasonably | player |
| Same, large buffer on the target (seconds) | target; the host only on average | the target | player, and the host if it never stalls for longer than the buffer |
| Same, **whole finished track in the target's RAM** | target only | the target | player and host: a busy Windows PC will do, or one that is switched off once the track has arrived |
| Player + host in one box, target apart | as in the first three rows | the target; keep the player's bursts off the DSP cores | nothing else is in the box |
| Host + target in one box, player apart | that box: heavy DSP and the exact output together | the whole box: separate cores for DSP, output and the rest | player |
| Host + target in one box, whole finished track in RAM first | only the output, once the DSP has finished | the output path; the DSP cores then sleep | player |
| All in one | everything, in one box | as far as you can: isolated cores, no disk or screen work on them | nothing |

Two things follow.

- **RAM can replace cleanliness.** Preloading removes the network and the host from the time that matters. It costs memory and a
  short wait, and makes volume and seek harder: [RAM preload](ram-preload.md).
- **The target cannot be excused.** Something has to hand samples to the DAC during the music. That is why it is the smallest part, and why this guide has pages on its [kernel](../kernel/README.md), its image and its power.

## Why split at all

| Reason | What changes | What it costs |
| --- | --- | --- |
| The heavy computer leaves the DAC's side | no fans, large power supply or graphics card on the DAC's cable and ground | a second small computer, a network link |
| Each job gets the system it needs | the player may be an ordinary app; the target can be a kernel and a few programs | an interface between them, here [ZeeFlow](../../protocol/README.md) |
| One host can serve several rooms | one place for the DSP | the host must know each target's limits |

If the box already sits outside the listening room, is quiet, and has no ground loop with the DAC, the reasons in the first row do not apply, and one box does the job. A split does not change one bit of the music.

## How to choose

1. **What do you own?** Start with that. Every split below can grow into the next without throwing work away.
2. **How heavy is the DSP?** None or light: a Raspberry Pi can be host and target. Long filters at 705.6/768 kHz, or DSD modulators:
   a PC-class host ([sizing](../../host/sizing.md)).
3. **Is the PC beside the DAC, or noisy?** Then put a target between them.
4. **Must the PC keep doing other work** (games, video, backups)? Then use a target with a deep buffer or preload. Do not try to make
   the PC clean.
5. **Do you change the volume in the DSP all the time?** Then prefer a buffer of some hundred ms over preload, or move the volume to
   the DAC or amplifier.

| You have | Take |
| --- | --- |
| one PC and a USB DAC | [player and host in one box](../setups/player-host-one-box.md), the DAC on that box; add a target later |
| a PC that is always busy | the PC as player and host, a Raspberry Pi as target, deep buffer or [preload](ram-preload.md) |
| a NAS or home server, a spare PC | player in a container, the spare PC as [clean host](../../host/README.md), a Raspberry Pi as target |
| one small silent PC beside the DAC | [host and target in one box](../setups/host-target-one-box.md) |
| as few boxes as possible | [all in one](../setups/all-in-one.md) |

The full list of combinations is the [setups matrix](../setups/README.md).

## What goes wrong

| Mistake | Instead |
| --- | --- |
| Cleaning the player's machine for weeks | it has no deadline; clean the target |
| A target that also runs the web page, a database and a file share | move them to the player |
| DSP sized to just reach real time | leave a wide margin; preload needs clearly more than real time |
| Not being sure whether a change helped | count first ([measure](../measure.md)), then compare in random order ([what matters](what-matters.md)) |
