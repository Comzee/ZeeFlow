# The target: the small computer beside the DAC

```
PLAYER -> HOST -> TARGET -> DAC
```

A target receives finished audio, keeps a stretch of it in memory, and hands it to the DAC on time. It does no upsampling, no
library, no web page. Because it is the last computer before the DAC, it is the one this guide strips down furthest: at the end, a Linux kernel and a handful of programs that run from RAM.

You need a separate target when your host is large, noisy, far from the DAC or busy with other things. If host and DAC already sit
together, one box can do both: [host and target in one box](../docs/setups/host-target-one-box.md).

## The five parts

| Part | What it does | What to look for |
| --- | --- | --- |
| **Network** | receives audio, in short bursts or all at once before playback | wired Ethernet; few interrupts while music plays |
| **Receiver** | the one program that speaks the protocol and fills the buffer | it *pulls*: it asks when it has room, so it can never be flooded |
| **Ring** | a block of RAM holding the next stretch of audio, reused in a circle | 0.3 s or more, so that a late packet is never heard |
| **Output driver** | moves samples from the ring to the USB or I2S hardware | how often it has to wake the processor |
| **DAC interface** | USB, I2S or S/PDIF | who owns the clock (below) |

**Who owns the clock** decides what the target can influence:

- **USB (asynchronous)**: the DAC's own oscillator sets the pace and tells the target how much to send. The target's timing only has to keep the DAC's buffer from running empty.
- **I2S with the Pi as clock master**: the Pi makes the clock. Its quality is the Pi's, unless something after it reclocks.
- **I2S with the DAC board as master**, or a reclocker: as with USB, the clock that counts is outside the Pi.

More on this: [clocks and buffers](../docs/concepts/clocks-and-buffers.md).

## Choose

| Question | Choose | When | Page |
| --- | --- | --- | --- |
| **Which computer?** | Raspberry Pi 4, CM4, 5 or CM5 | you have no board yet: low price, separate Ethernet and USB hardware; 226 interrupts a second on our CM4 | [raspberry-pi.md](raspberry-pi.md) |
| | Raspberry Pi 3 or CM3 | you already own one. It played up to 192 kHz without an underrun in our measurements, with 17,000 to 18,000 interrupts a second | [raspberry-pi.md](raspberry-pi.md) |
| | x86 mini PC | host and target in one box, several network ports, or you have one spare | [x86.md](x86.md) |
| | another ARM board | you know that a current kernel supports it | [other-boards.md](other-boards.md) |
| **Which output?** | USB | any modern USB DAC; every rate to 768 kHz; no overlay or wiring | [usb-output.md](usb-output.md) |
| | I2S | a DAC board on the Pi's header, or a DAC with an I2S-over-HDMI input | [i2s-output.md](i2s-output.md) |
| | S/PDIF | an older DAC. Usually an I2S board or USB converter makes it; plan for 192 kHz at most | [i2s-output.md](i2s-output.md) |
| **Which driver?** | ALSA, Linux's standard sound system | start here; works with every player | [usb-output.md](usb-output.md) |
| | timed release, our own kernel module | you want the fewest wake-ups and will build a kernel module for your DAC | [timed-release.md](timed-release.md) |
| **How does music arrive?** | UPnP or MPD | you want ready-made software and phone apps tonight | [as-target.md](../protocol/upnp/as-target.md) |
| | ZeeFlow | a host does the DSP and streams the result | [our receiver](receiver/README.md), [protocol](../protocol/README.md) |
| | preloaded | the whole processed track is copied to RAM first, then played with the network silent | [ram-preload.md](../docs/concepts/ram-preload.md) |

**The trade-off behind the last row.** While a preloaded track plays, the target needs nothing from anyone. The host may be a busy
Windows PC, and the protocol no longer matters. The price is memory (about 370 MB a minute at 768 kHz, 32-bit stereo) and a wait
before the first note. With streaming the start is quick and the memory small, but host and network must deliver to the end.

## Three grades

Build them in this order. Each is a complete, usable target; stop where you are content.

| | Grade 1: ordinary | Grade 2: tuned | Grade 3: clean RAM image |
| --- | --- | --- | --- |
| **What it is** | Raspberry Pi OS Lite, ALSA, a ready-made player | the same, with radios and spare services off, interrupts sorted, a read-only card | your own kernel and one small RAM system; nothing else exists |
| **Running programs** | dozens | fewer | about four |
| **Output** | ALSA | ALSA | ALSA or timed release |
| **Card while playing** | mounted, may be written | read-only | not mounted at all |
| **Updating** | `apt` | `apt`, after switching read-only off | a new image over the network, tried once before it is kept |
| **Skill** | copy and paste | copy and paste, some reading | kernel building, with an LLM's help |
| **Status** | written from documentation, not yet tried | written from documentation, not yet tried (it uses values we measured in grade 3) | built and measured by us on CM4 and CM3+ boards |

Grades 1 and 2 are in [raspberry-pi.md](raspberry-pi.md), grade 3 in [raspberry-pi-ram-image.md](raspberry-pi-ram-image.md).

## What we measured on grade 3

Two processor cores in use: core 0 does everything, core 1 only refills the output. Real music from a host over ZeeFlow, windows of
about 50 seconds, no underrun in any row.

| Hardware | Output | Rate | Interrupts/s, whole board | Interrupts/s, audio core | Latest refill |
| --- | --- | --- | --- | --- | --- |
| Holo Audio Red (Pi CM4) | USB, timed release | 705.6 kHz | 226 | 47 | 13 µs |
| UpStars Audio C19 (Pi CM4) | I2S, timed release | 352.8 kHz | 163 | 29 | 9 µs |
| UpStars Audio C19 (Pi CM4) | I2S, timed release | 768 kHz | 198 | 28 | 12 µs |
| Allo USBridge (Pi CM3+) | USB, timed release | 44.1 kHz | 17,385 | 49 | 23 µs |
| Allo USBridge (Pi CM3+) | USB, timed release | 192 kHz | 18,428 | 47 | 25 µs |

"Latest refill" is how late the timer that tops up the output ever ran. It has 100 ms or more in hand; 25 µs is a four-thousandth of that.

**What this shows.** It shows that the target wakes rarely and never runs dry. With an asynchronous USB DAC the samples are identical
and the DAC's own clock times them; what fewer wake-ups can change is the electrical noise that reaches the DAC over cable and ground. How much of it arrives at the analogue output is not measured yet. See [what matters](../docs/concepts/what-matters.md).

## Before the first sound

1. Turn the amplifier off, or unplug the headphones. A new output can play full-scale noise.
2. Play a quiet file (-60 dBFS) and check that the DAC shows the right rate.
3. Only then connect the amplifier, with its volume at minimum.

A bit-perfect target has no volume control: a track at full level leaves at full level. Decide now where volume is set, in the
host's DSP, the DAC or the amplifier.

## Ask your LLM

> Read `target/README.md` and `target/raspberry-pi.md`. I have a [board] and a [DAC, connection]. Tell me which grade and which output
> to start with and why, then walk me through it one command at a time, checking each result before the next.

> Read `target/README.md` and `target/receiver/README.md`. Build the ZeeFlow receiver on my target, find the name of my DAC and the
> formats it takes, and start it with `--alsa hw:CARD=...`. First test it with a -60 dBFS tone, then show me its counters.
