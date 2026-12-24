# The host

The host is the box that computes. It fetches a track, decodes it, does the DSP (upsampling, volume, noise shaping, room
correction) and sends finished samples to the [target](../target/README.md), the small computer beside the DAC. You want a separate
host when the DSP is too heavy for the target, or when you want fans, disks and other programs away from the DAC. If you want
no DSP at all, one small box can be host and target together ([setup](../docs/setups/host-target-one-box.md)).

## Does your host need to be clean?

"Clean" means: few other programs, processor cores kept for the audio, everything in RAM. It does not change a sample. It makes the host *punctual*. How punctual it has to be depends on the buffer in the target:

| The target holds | The host must | So the host may be |
| --- | --- | --- |
| **the whole finished track** in RAM ([preload](../docs/concepts/ram-preload.md)) | deliver correct samples, at any time | anything: a gaming PC, a laptop on Wi-Fi. During play it may even be off |
| **0.3 s or more**, and asks for more when it wants it (ZeeFlow as we run it) | answer each request within a few tens of ms | an everyday PC, if the underrun counter stays at 0; otherwise a clean VM or PC |
| **a few ms**, filled by packets paced by the host's clock | wake up on time thousands of times a second | only a clean host with a real-time thread |
| **nothing**: host and target are one box | leave the output's core alone | see [one box](../docs/setups/host-target-one-box.md) |

Our own chain is the second row. We measured lateness, underruns and interrupts: a clean host is built to answer evenly, so that
the target can work evenly too ([what matters](../docs/concepts/what-matters.md)).

## Which kind to build

| Kind | Take it when | Effort | Page |
| --- | --- | --- | --- |
| **Everyday PC or Mac** | you want music tonight; the target has a large buffer | an hour | [windows.md](windows.md), [macos.md](macos.md) |
| **Clean VM** | you already run a server that is always on (Proxmox, unRAID, TrueNAS) | an evening | [clean-vm.md](clean-vm.md) |
| **Small x86 PC** | you have no server, or want one silent box for this only | an evening | [bare-metal.md](bare-metal.md) |
| **ARM board** | short filters, little power, no fan; or a big ARM server you own | an evening | [arm.md](arm.md) |

Then read [sizing.md](sizing.md) to see what your DSP needs, and [ram-image.md](ram-image.md) if you want a system that is two files
and lives in RAM. That last step fits the VM, the PC and the ARM board alike.

What we run ourselves: a VM with four virtual processors and 4 GB of RAM, no disk, on a shared home server: [`vm-image/`](vm-image/README.md).

## What happens inside

Our program is in [`engine/`](engine/README.md); [`zeeflow-host`](engine/crates/zeeflow-host/README.md) is how to build, configure and start it, also on an ordinary Linux PC.
`zeeflow-host --bench` prints what every filter and modulator costs on your computer.

```
 player                                 HOST                                              target
┌───────┐  HTTP   ┌────────┐  samples  ┌─────────┐  finished   ┌──────┐          ┌────────┐  ZeeFlow
│ file  │ ──────> │ loader │ ────────> │   DSP   │ ──────────> │ ring │ ───────> │ sender │ ────────> buffer, DAC
└───────┘         │ decode │ whole     │ workers │ samples     └──────┘          └────────┘ on request
                  └────────┘ track     └─────────┘             under a second       real-time
                             in RAM                            of audio             thread
                       control: play, pause, seek, volume
```

A **thread** is a part of a program that the processor runs independently. Ours, with four processors:

| Thread | Processor | Priority | Job | Must never |
| --- | --- | --- | --- | --- |
| control, loader, all the rest | first | normal | answers the player; fetches and decodes this track and the next | hold a lock that the sender needs |
| DSP workers, one per channel | one each, the middle ones | normal, as a batch job | compute blocks of finished samples into the ring | wait for the network |
| sender | last, alone there | real-time (`SCHED_FIFO`) | copies samples from the ring to the network when the target asks | wait, allocate memory, write logs |

The buffers, in the order the music passes them:

1. **The whole track, decoded, in RAM.** From here on neither disk nor player nor internet can disturb the music. Play starts when the
   first 3 s are decoded; the rest arrives while it plays. The next track loads as soon as this one is complete, which is what makes
   gapless albums possible.
2. **The ring**: a circular buffer between DSP and sender, about 0.4 s full in ours. One thread writes, one reads, without locks.
3. **The target's buffer**, outside the host: 0.3 to 0.4 s in ours.

The rules it follows, each with its reason:

- **The DAC's clock is the only clock.** The host computes ahead and the target asks for more. The host never paces by its own clock
  ([why](../docs/concepts/clocks-and-buffers.md)).
- **If the ring is short, send silence and count it.** A counted underrun can be found; a stuck stream cannot. Not for a target that preloads: there silence
  becomes a hole in the stored track, so [answer short or later](../protocol/design.md#what-the-host-must-do-so-that-a-target-may-ask-at-full-speed).
- **Lock the memory** (`mlockall`) and allocate everything before play, so no sample ever waits for the memory manager.
- **Never read a frame that is not decoded yet.** If the download is slower than the music, pause the DSP; do not skip.
- **Refuse, never guess.** An unknown word in the config, a rate the DAC cannot take, a processor that does not exist: stop with a
  reason. Never send another rate "that is close".
- **Volume at 0 dB passes samples unchanged**, bit for bit. Test it ([ours](engine/crates/zeeflow-host/tests/whole_host.rs)).

## Interfaces

| In or out | What | Notes |
| --- | --- | --- |
| **Track in** | an HTTP address, such as `http://192.168.1.10:8878/t/123.flac` | The host *fetches*. Plain HTTP on the home network, with `Content-Length`. Allow only addresses you list in the config: a host that fetches anything it is told is a hole in your network |
| **Control in** | play, pause, stop, seek, volume, queue the next track, status | A small HTTP service: the [control API](../player/control-api.md), served by [`engine/crates/control`](engine/crates/control/README.md), or [UPnP](../protocol/upnp/as-host-input.md) if you want ready-made apps to drive it |
| **Audio out** | [ZeeFlow](../protocol/README.md) over TCP, port 18900 on the target | The host connects; the target asks for 100 ms at a time |

Keep a **limit per output** in the host's config: the highest rate the DAC takes, the highest volume. The host refuses above it, whatever
the player asks. If you have two outputs, keep a separate volume for each, so that a headphone level never reaches the speakers.

Do not open any of these ports to the internet. ZeeFlow and the track's address have no password, and the token of the
control API travels unencrypted.

## Check that it works

1. **Speed.** The DSP must run several times faster than real time ([how to measure](sizing.md#measure-your-own-machine)).
2. **Underruns.** Play an album and use the machine as you normally do. The counters on host and target must stay at zero.
3. **Bits.** With DSP off and volume 0 dB, what arrives equals the file
   ([test](../docs/concepts/clocks-and-buffers.md#the-bits-are-the-same-either-way)).
4. **Restart.** Stop the host program during play. It must come back by itself, stopped and silent, not at full volume.

## What goes wrong

| Seen | Usual cause |
| --- | --- |
| Gaps every few seconds | the DSP is slower than real time: shorter filter, lower rate, or a [bigger machine](sizing.md) |
| Rare gaps, when something else runs | other programs on the same cores: [clean VM](clean-vm.md), [isolation](../docs/kernel/isolation-and-interrupts.md) |
| Gap at the start of each track | the next track is not loaded ahead, or the stream restarts although the rate stays the same |
| Long wait before the first sound | the host waits for the complete file, or designs its filter at the first play: start after 3 s, keep filters ready |
| The program is killed at a long hi-res track | not enough RAM for two decoded tracks: [memory](sizing.md#memory) |

## Ask your LLM

- "Read host/README.md and host/sizing.md. My hardware is (list), my DAC takes up to (rate). Which kind of host fits, and why?"
- "Read host/README.md and protocol/zeeflow-v1.md. Write a host in (language) with the threads and buffers described here, no DSP
  yet: it fetches a FLAC by address, decodes it into RAM and answers a ZeeFlow target. Add counters for underruns."
