# Host and target in one box

One clean machine directly at the DAC does the DSP **and** the output. There is no network protocol during playback. Any player may feed it: it
only hands over a file or an address.

```
PLAYER (anything) --> [ HOST: DSP -> memory -> OUTPUT ] --> DAC
```

**Take it when** you have one small, quiet PC (or a Pi 5) that can stand beside the DAC. It is one machine less to build, and nothing depends on a
network while music plays. **Take two boxes when** the computer is loud, hot or heavily loaded (last section).

`Status: written from documentation, not yet tried`, as a whole. We built host and target as two machines. The script below ran on ALSA's
`null` device (a pretend sound card that takes everything); the figures say where they come from.

## Three ways to join the halves

| Way | How | For | Against |
| --- | --- | --- | --- |
| **1. Whole track first** | compute the finished track into RAM, then only play | one script; **no DSP runs during most of the music** | a wait before the first track; volume is fixed per track unless the DAC does it |
| **2. ZeeFlow over loopback** | host and receiver as on two machines, address `127.0.0.1` | nothing new to write; you can move the receiver to its own box later | two programs, some copying; both run during play |
| **3. Shared ring buffer** | one program, two threads, a block of memory between them | least work for the machine, quick start, live volume | you write and test it |

Start with 1. Move to 3 when you want instant start and volume in the DSP.

## Way 1: the whole track first

It suits this box because the DSP takes a small part of the time the music lasts. Measured with ffmpeg's soxr resampler at its highest precision, 44.1 to
705.6 kHz, on **one** core of a virtual machine on an Intel i9-12900K: a 4 minute track took **2.0 s** and 1.35 GB of RAM. Slower processors take longer, and heavy
filters or modulators much longer; time yours. As long as a track is computed faster than it plays, the next one is ready in time.

[`play-whole.sh`](play-whole.sh) does this. It computes the first track, plays it, and computes the second in the first seconds of the first:

```sh
DSP_CPU=1-2 OUT_CPU=3 docs/setups/play-whole.sh hw:CARD=DAC,DEV=0 705600 album/*.flac
```

- Needs `ffmpeg` with soxr (`ffmpeg -buildconf | grep soxr`) and `alsa-utils`. **Volume low the first time.**
- It lowers the level by 3 dB, so that peaks between samples do not clip, resamples, and adds dither for 24 bits. Replace the `-af` line with your own DSP.
- Use 705600 for 44.1/88.2/176.4 kHz sources and 768000 for 48/96/192.
- With `RT="chrt -f 50"` before it, and as root, the output gets real-time priority.
- There is a short pause between tracks, because `aplay` opens the DAC anew. For gapless albums join them first, or keep the device open in a program of your own.
- RAM: two tracks at a time, 339 MB per minute at 705.6k/32. 8 GB is comfortable. [All sizes](../concepts/ram-preload.md).

Any player can start it: over SSH, from a small web service, or from a [UPnP renderer](../../protocol/upnp/as-host-input.md).

## Way 2: ZeeFlow over loopback

Run the [receiver](../../target/receiver/README.md) with its ALSA output, and point the host's sender to `127.0.0.1:18900`. The receiver pulls 100 ms at a time, exactly as over
a network, but no network card is involved. Pin the receiver to the output core and the host to the others.

[CamillaDSP](https://github.com/HEnquist/camilladsp) (free, ready-made; filters, EQ, resampling) is an alternative that already joins both halves. Its part of the configuration:

```yaml
devices:
  samplerate: 705600
  capture_samplerate: 44100
  resampler:
    type: Synchronous
  chunksize: 65536            # about 93 ms per piece at 705.6 kHz
  queuelimit: 4
  capture:  { type: WavFile, filename: "/dev/shm/track.wav" }
  playback: { type: Alsa, channels: 2, device: "hw:CARD=DAC,DEV=0", format: S32_LE }
```

## Way 3: a ring between two threads

| Part | Rule |
| --- | --- |
| Ring | 0.5 to 5 s of finished samples in one block of memory, all pages written once and locked (`mlockall`) before play |
| Positions | one write counter (DSP), one read counter (output), each changed by one side only. Atomic, no lock |
| DSP thread | sleeps until a quarter is free, then fills it. Normal priority: it has time |
| Output thread | real-time priority (`SCHED_FIFO`), own core. Copies a period, writes it, sleeps. Never allocates, logs or waits for the DSP |
| Ring empty | play silence, count it, go on. Never repeat old samples |
| Stop | short fade, then forget the rest |

## Which core does what

| Core | On a 4-core machine | Boot words |
| --- | --- | --- |
| 0 | the system: network, disk, control, all interrupts, USB's too | `irqaffinity=0` |
| 1, 2 | DSP | none needed |
| 3 | output thread or receiver, alone | `isolcpus=domain,managed_irq,3` |

**Why the USB interrupt must not share a core with the DSP:** with ALSA, the driver hands the next samples to the USB controller *in the interrupt* of the last ones, and
keeps only about 12 ms queued there ([USB output](../../target/usb-output.md#set-up-alsa)). The ring helps your thread, not the driver. A DSP core that is busy but interruptible is fine; one where a driver blocks
interrupts for long is not.

**Does the load disturb the output?** Lateness yes, sound only if a buffer runs dry. From our work, on our two-box chain:

- The DSP load: 96 to 768 kHz with a long filter and noise shaping kept two efficiency cores of an i9-12900K about **7 % busy** each.
- In a VM on a heavily loaded server, an output thread that had to wake 4,000 times a second was late in 2.1 % of its wake-ups, by up to 4 ms, when it merely had its own core.
  With real-time priority as well it was late in 0.001 %, by at most 0.6 ms ([the table](../kernel/README.md#what-it-did-in-figures)). So **priority changed more than the core did**, and 100 ms of buffer covers either case.

More: [isolation and interrupts](../kernel/isolation-and-interrupts.md), [real-time](../kernel/realtime.md).

## The electrical side

In one box, the PC that does the DSP is connected to the DAC by a wire that carries ground.

- **What is measured:** busy PCs can add noise and jitter lines to a USB DAC's output, mostly where a ground loop exists, and an isolator can remove them
  ([GoldenSound](https://goldensound.audio/2022/04/14/gustard-x26-pro-measurements-f20-firmware-10mhz-clock/), [Archimago](https://archimago.blogspot.com/2023/02/intona-7055-c-usb-30-superspeed.html)).
- **What is not:** that this happens in your system, or that you would hear it. Without a ground loop, isolation often changes nothing.

| Option | Remarks |
| --- | --- |
| DAC with isolated USB input | nothing to do. Check its manual |
| USB isolator | must do **480 Mbit/s** for more than about 96 kHz. Older ones do 12. Chips for it: [ADuM3165/4165](https://www.analog.com/en/products/adum4165.html), [ISOUSB211](https://www.ti.com/product/ISOUSB211) |
| Optical link: Toslink | isolates fully; 96 to 192 kHz; highest jitter of the usual links |
| USB converter (DDC) with isolation | also gives S/PDIF, AES, I2S. I2S over HDMI is usually **not** isolated |
| Both plugs in one socket strip; laptop on battery as a test | free. If battery operation removes a buzz, you have a ground loop |
| Way 1 above | the DSP rests during most of the track, so its load changes are gone too |

## Examples

**Raspberry Pi 5** (8 or 16 GB). Raspberry Pi OS Lite, prepared as in [the Pi recipe](../../target/raspberry-pi.md). In `/boot/firmware/cmdline.txt` add
`irqaffinity=0 isolcpus=domain,3`. (`nohz_full` does nothing there: the stock kernel is built without it.) Light to medium DSP: try a track with
`time` first ([ARM hosts](../../host/arm.md)).

**Fanless x86** (4 cores, 16 GB). Debian as in [grade 1 and 2 of the x86 target](../../target/x86.md), then way 1. For the fewest running programs, the same in a [RAM image](../../host/ram-image.md).

## Check that it works

1. `cat /proc/asound/DAC/pcm0p/sub0/hw_params` during play: the rate you asked for, `S32_LE`.
2. No `underrun!!!` from `aplay` during an album, also while you copy large files to the box.
3. Way 1: `top` shows no `ffmpeg` after the first seconds of a track.
4. More: [measure](../measure.md).

## What goes wrong

| You see | Likely reason |
| --- | --- |
| `No space left on device` | `/dev/shm` is half of the RAM: `sudo mount -o remount,size=85% /dev/shm` |
| Machine swaps, then clicks | RAM too small for two tracks. `sudo swapoff -a`, lower rate or `S24_3LE` |
| `taskset: failed to set` | the core numbers do not exist here: `nproc` |
| Fine alone, clicks under load | USB interrupt on a DSP core, or no real-time priority |

## When to take two boxes

- The DSP needs a loud or hot machine, or takes most of the time a track lasts.
- The computer that is fast enough is in another room.
- You hear or measure noise from it that an isolator does not remove.
- You want the machine at the DAC as small as possible: [target](../../target/README.md). With [preload](../concepts/ram-preload.md) the host may then be any PC.

## Ask your LLM

- "Read `docs/setups/host-target-one-box.md` and `play-whole.sh`. My DAC is (name), my machine has (cores, RAM). Set it up, then measure how long one track takes to compute."
- "Extend `play-whole.sh` into a small program that keeps the DAC open between tracks of the same rate (gapless), accepts play, stop and next over HTTP, and preloads the next track."
- "Write way 3 in Rust or C: DSP thread, lock-free ring, ALSA output thread, following the rules table. First write a test that plays to ALSA's `null` device and one that checks every sample through a file."
