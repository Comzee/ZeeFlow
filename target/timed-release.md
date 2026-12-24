# Timed release: an output driver that hardly wakes the processor

`Status: built and measured by us: USB on a Pi CM4 (xHCI) and a CM3+ (dwc_otg), I2S on a CM4, Linux 6.12`

This is the design of our own output stage, a Linux kernel module that takes the DAC over from ALSA. **The code is in
[`target/driver`](driver/README.md)**: the module `zfrelease`, its tests and a small test player. This page says how it works and what it measured, so
that you, or an LLM with you, can judge it and fit it to your DAC. You want it when grade 2 or 3 of a target already plays without a fault
and you want fewer interrupts. You must build it for your exact kernel, and add your DAC to its list.

**What it changes:** fewer interrupts and wake-ups, measured below, with exactly the same samples as ALSA's. The idea behind it: the less the processor
does, and the more evenly, the less it disturbs the supply and ground beside the DAC. That last step is not measured yet at a DAC's output.

## Why ALSA wakes the processor so often

ALSA is general: it must serve a game with 5 ms delay as well as a music player. So it works in small steps.

- **USB:** `snd-usb-audio` cuts the stream into transfers no longer than the DAC's feedback interval, usually 1 ms, and keeps at most 12 of
  them queued. Every finished transfer interrupts the processor, which prepares the next. A bigger ALSA buffer does not change that
  ([details](usb-output.md#set-up-alsa)).
- **The player** wakes once per period to fill the ring.
- **I2S:** one interrupt per period. With long periods that is already little.

A modern USB controller does not need this help. It can be given hundreds of milliseconds of packets at once.

## The idea

```
network -> receiver (core 0) -> ring in RAM -> packets point into the ring -> USB controller -> DAC
                                     ^
                    refill timer on core 1, every 100 ms
```

1. **One large ring** in memory that the controller can read directly. The receiver writes samples there and nobody copies them again.
2. **Long transfers:** 800 packets of 125 µs, so 100 ms each. Three are always queued. The controller interrupts once per *transfer*.
3. **A slow timer on its own core** tops the queue up ten times a second. Nothing else may wake that core.
4. **The feedback is read when needed**, once per refill, instead of a thousand times a second.

### The numbers we use

| Item | Value | Why |
| --- | --- | --- |
| Refill period | 100 ms | the feedback changes so slowly that a reading 300 ms old is still right |
| Data transfer | 800 packets | one period |
| Transfers queued | 3 | 200 to 300 ms ahead after each refill, at least 150 ms before it |
| Feedback transfers | 3 of 100 packets | so the feedback endpoint never goes idle |
| Ring | 4 MB, one piece, allocated at load | 0.7 s at 705.6 kHz, 32-bit stereo |
| First refill | half a period after the start | each refill then finds a transfer that ended 50 ms ago |
| Refill thread | bound to core 1, `SCHED_FIFO` 50, sleeping on an absolute, pinned high-resolution timer | one local wake-up, no signal from another core |

## Measured

Our test driver, digital silence at 705.6 kHz on a CM4, only the transfer length changed. The first row is the length ALSA uses with a
1 ms feedback interval:

| Transfer length | USB interrupts per second | Refill-core timer interrupts per second |
| --- | --- | --- |
| **1 ms**, 16 queued | 1,005 | 249 |
| 10 ms, 3 queued | 110 | 100 |
| **100 ms**, 3 queued (what we use) | **20** | **10 to 12** |
| 200 ms, 3 queued | 11 | 6 |

(20 a second: 10 for data, 10 for feedback.) This is not a measurement of ALSA itself, which adds interrupts for feedback and
the player's wake-ups. We have no ALSA row taken under the same conditions to print beside it.

With real music from the host over the network:

| Board and output | Rate | USB | Whole board | Audio core | Latest refill | Underruns |
| --- | --- | --- | --- | --- | --- | --- |
| CM4, USB | 705.6 kHz | 20/s | 226/s | 47/s | 13 µs | 0 |
| CM4, I2S | 768 kHz | none | 198/s | 28/s | 12 µs | 0 |
| CM3+, USB | 192 kHz | about 18,200/s | 18,428/s | 47/s | 25 µs | 0 |

**The CM3+ row is the lesson:** its USB controller needs the processor for every packet, so long transfers save only a little there. Check
your controller before you build. It must be xHCI. In `/proc/interrupts` it shows as `xhci-hcd`.

## The USB side, step by step

1. **Take the interface over.** The DAC must be known to `snd-usb-audio` first; then the module releases that driver and binds the streaming
   interface. Hold the device lock across these steps, but not while registering the driver. At unload give the DAC back. Never load it
   while something plays.
2. **Read the descriptors**, do not assume: the alternate setting with 2 channels, 32-bit slots and at least 24 valid bits, a packet every
   microframe, and a 4-byte explicit feedback endpoint. Refuse any other DAC with a clear message.
3. **Start:** alternate setting 0; set the rate at the DAC's clock and read it back; then the format's setting. Start the feedback first.
4. **Wait for a first feedback value** before sizing any packet. An error at the start stays in the DAC's buffer for the whole track, since
   its feedback reports its clock, not its fill level.
5. **Size the packets** with a running remainder. The feedback is in frames per microframe, 16 bits before and 16 after the point:
   `acc += feedback; frames = acc >> 16; acc &= 0xffff`. Never reset `acc` within a stream. Ignore values more than 1 % off nominal.
6. **Point each packet into the ring.** For one that runs past the ring's end, copy the ring's beginning into a small guard area behind it.
7. **Submit from a thread**, never from a timer callback: a transfer of 800 packets needs memory.

**xHCI limits.** Every packet leaves an event that waits in the controller's event ring until the interrupt, so data and feedback packets of
one period must fit (ours held 2,048). A packet cannot be scheduled more than 895 ms ahead. One interrupt per transfer needs a
controller that can block events for the packets in between; Linux does that by itself on xHCI 1.0 and later, except on a few PCI chips.

**On the Pi 3's controller** two more rules apply: never cancel a transfer in flight (stop feeding and wait until all have come back), and put the
first packet of a transfer at the very start of its buffer.

## The contract between receiver and module

The receiver is an ordinary program. It opens a device file, maps one control page and the ring, and then needs no system call to deliver
audio. **Every number has exactly one writer**, and all count frames from the start of the stream, in 64 bits, so they never wrap. This is the
outline; the exact rules are in [the contract](driver/CONTRACT.md).

| Field | Written by | Means |
| --- | --- | --- |
| `wr` | receiver | every frame below it is in the ring |
| `queued` | module | frames already handed to the hardware |
| `rd`, `rd_ns` | module | frames played, and when that was last true |
| `state` | module | idle, armed, running, stopping, failed |
| `generation` | module | goes up by one at each start |
| `generation_seen` | receiver | "I am writing for this start" |
| `next_refill_ns`, `feedback` | module | so the receiver can estimate the play position |

- **Order:** always `rd <= queued <= wr <= rd + ring size`. The receiver never writes beyond that; it waits.
- **Publishing:** write the samples, *then* store `wr` with release order. The module reads it with acquire. Otherwise the module may see the
  new number before the new samples.
- **`rd` and `rd_ns` belong together.** Guard them with a sequence counter: odd while being updated; the reader retries.
- **Nobody wakes anybody.** The receiver sleeps by time until there is room. A wake-up sent to core 1 would undo the design.
- **How full:** keep four periods, 400 ms, between `rd` and `wr`.
- **A clean start:** the receiver sets `wr = 0`, then calls START. The module raises `generation`. The receiver copies it to `generation_seen`
  and writes. Until both agree the module reads nothing, so no sample of the last track can slip out.

## Stop, silence, failure

| Case | Rule |
| --- | --- |
| **Start** | send audio only when two periods are in the ring and a feedback value is in |
| **Receiver a little late** | at least two transfers still queued: do nothing, try at the next refill |
| **Underrun** | send what there is, fill up with silence, count it, **keep the stream running**. Never repeat old samples |
| **Stop with drain** (end of a track) | play everything written, then stop. Give it a deadline, so a dead DAC cannot block it for ever |
| **Stop without drain** (user stops, host gone) | drop the queue at once |
| **Receiver crashes** | the device file closes: the same as a stop without drain |
| **DAC unplugged, transfer refused** | *failed*: send nothing more, tell the receiver; the next stop returns to idle |
| **Volume, mute** | the module has none, and sends the DAC no such command |

Count everything and show it in one text file: refills, latest refill, underruns, times the queue was empty, packet errors, lowest and
highest queue. A fault that nobody counts gets blamed on the cable.

## The I2S variant

Same device file, same contract, other hardware. The Pi's I2S port is fed by a **DMA** channel: hardware that copies memory by itself, following
a chain of small instructions, the *control blocks*.

- **A ring of 2,048 slots** of 256 frames. The last slot leads back to the first: the DMA runs for ever and **never interrupts**.
- **Each slot, once played, points itself at silence.** An extra control block does this. If the refill is late, you hear silence, never the old
  audio again.
- **The refill** reads where the DMA is, then writes slots up to 300 ms ahead, never closer than 2 ms. Afterwards it looks again: if the DMA
  reached the first slot just written, the stream counts as failed.
- **No feedback:** the Pi's clock is the clock. Ask the clock driver which rates it can make; offer only those.
- **Between tracks** clocks and DMA can run on with silence, so the DAC keeps its lock ([why](i2s-output.md#clicks-when-the-clock-stops)): load the
  module with `idle_clocks=1`.

More about the inside: [DESIGN.md](driver/DESIGN.md).

## Licence

A Linux module like this must be licensed under the GPL, version 2. The kernel offers the USB functions it needs only to modules that
declare a GPL-compatible licence (`EXPORT_SYMBOL_GPL`, for example `usb_submit_urb` in
[`urb.c`](https://github.com/raspberrypi/linux/blob/rpi-6.18.y/drivers/usb/core/urb.c)). If you give the image to anyone, offer them the source
too. The receiver is a separate program and may have another licence. Rules:
[kernel licensing](https://docs.kernel.org/process/license-rules.html).

## Testing without damage

**A mistake here is loud.** A wrong offset or format plays as full-scale noise, and nothing in the path can turn it down.

1. **Amplifier off or headphones unplugged** for all early tests. Not "low": off.
2. **Logic first, on a PC.** Packet sizing, ring arithmetic and refill decisions are in files without kernel calls (`trcore.c`, `i2score.c`,
   `i2sclk.c`). `driver/test/test.sh` runs them against a simulated DAC: every frame once, in order; late receivers; the ring's end; all rates.
   Run it after every change.
3. **On the board: silence** first, then a 1 kHz tone at -60 dBFS. The test player `trplay` refuses anything louder.
4. **Before every play, read the volume back.** Setting it is not enough: in one of our test runs a restarted player was back at 100 %, and
   three plays went out at full level before we noticed.
5. **Then** load and unload, kill the receiver in the middle of a track, change the rate, unplug the DAC. After each, check the counters.
6. A kernel module can hang the board. Test from the recovery set-up of the [RAM image](raspberry-pi-ram-image.md), never on your only card.

## What goes wrong

| Symptom | Look at |
| --- | --- |
| A click ten times a second | the first packet of each transfer: wrong address, or the guard area not filled |
| Slow drift, a click every few minutes | packets sized from the nominal rate, not from feedback; or `acc` reset at each transfer |
| No `/dev/zfrelease` after boot | the DAC was off or not yet found when the module loaded: wait for it. Or it is not in the module's list: `dmesg` |
| Latest refill in milliseconds | something else runs on core 1: check `isolcpus` and interrupt placement |
| Underruns only at track starts | the receiver starts before two periods are written |

## Ask your LLM

> Read `target/timed-release.md` and `target/usb-output.md`. Here are `lsusb -v` for my DAC, `/proc/interrupts` and `uname -r`. Does the DAC meet
> the descriptor rules, and is the controller xHCI? If not, say so and stop.

> Read `target/driver/README.md` and `target/driver/DESIGN.md`. Add my DAC to the module, build it against my kernel tree at [path], run
> `test/test.sh`, and list what I must test on the board, in order, with the amplifier off.

> My DAC breaks one rule under "Your DAC": [which]. Read `trcore.c` and its tests. What would have to change? Write the test first, then the
> logic, then the kernel part, and plant three mistakes to show that the new test catches them.
