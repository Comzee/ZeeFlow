# Inside zfrelease

What the source does and why, for whoever changes it. The idea and the figures are on the guide page
[timed release](../timed-release.md); the rules towards the feeding program are in [CONTRACT.md](CONTRACT.md).

## The files

| File | What |
| --- | --- |
| `zfrelease_drv.c` | the USB back-end: everything that calls the kernel |
| `trcore.c`, `.h` | its logic without the kernel: packet sizes, ring, refill decision, descriptors. The I2S back-end shares the ring |
| `zfrelease_i2s.c` | the I2S back-end for the Pi 4's BCM2711 |
| `i2score.c`, `.h` | its logic: DMA control blocks, position, refill, clock arithmetic, clocks between streams |
| `i2sclk.c`, `.h` | the exact bit clock |

The three logic files compile in the kernel and on any PC. Only there can they be tested properly, so new decisions belong in them.

## The numbers

USB: 100 ms periods (`period_us`), transfers of 800 packets (`urb_packets`), three queued (`nurbs`), three feedback transfers of 100 packets,
a 4 MB buffer in one piece. 4 MB is the largest a kernel without a contiguous-memory area gives. The last page of the buffer holds the
**guard** (a copy of the ring's beginning, for the packet that runs past the end) and the **silence**. The first refill runs half a period
after the start, so that later ones fall between two completions.

On xHCI every packet leaves an event that waits in the event ring until the transfer ends. At bind the module reads the ring's size and
refuses transfers that do not fit.

## Taking the interface

`snd-usb-audio` claims the DAC first. At load the module releases interface 1 (streaming), then 0 (control), and attaches itself to 1. At unload it
deregisters, then lets `snd-usb-audio` probe interface 0 again.

- Lookup, release, attach and check run under **one** hold of the USB device's lock, as the kernel's `usbfs` does; otherwise an unplug could
  free an interface in between.
- **Never hold that lock across `usb_register()` or `usb_deregister()`.** They take it themselves: the board hangs until its power is cut.
- Do not load while a program plays through ALSA. After a USB reset ALSA has the DAC again: reload the module.

## dwc_otg

The USB controller of the Pi 3 and CM3. Its driver differs from xHCI in ways that matter here:

- **A transfer's first packet is sent from the start of the transfer's buffer**, whatever offset it was given. So each transfer has a small lead
  area below the ring, and its first packet is copied there.
- **Never cancel a transfer.** A cancelled one can leave a hardware channel asleep, or DMA running over freed memory. STOP submits nothing
  more and waits until all have come back, about 300 ms.
- **Unplugged while playing,** the kernel itself cancels. Then the module leaks the buffers on purpose, says so in the log
  (`dwc_leaked_streams`), refuses to unload and binds nothing on this controller until a reboot.
- Every offset is a multiple of 4, else the driver falls back to an interrupt per packet.

## The diagnosis build

`build.sh --diag` adds, for USB: the longest submit call, a log of the last 64 transfers (`xferlog`) and, on dwc_otg, a count of microframes that
passed without a packet (`uf_*`, `sliprec`), read from the controller's registers. The count can be wrong now and then, so nothing acts on it.
The normal build has none of this. Both have `failrec`: the last 32 packets that failed, with status and place.

## The I2S back-end

It drives three things of the BCM2711 itself: the PCM block (I2S), one old-style DMA channel and the PCM clock through the kernel's clock
framework. It needs no ALSA, no DMA engine and no overlay, only `dtparam=i2s=on`. It is made for a kernel
without the drivers `bcm2835-i2s` and `bcm2835-dma`. Where they are present, as in Raspberry Pi OS, they own this hardware and the module should
refuse to load (not tried): build the kernel without both.

- **Format:** the Pi is master, 64 bit clocks a frame, 32-bit words, left first. The register values are those the kernel's driver uses.
- **The ring of slots:** 2,048 slots of 256 frames. Each has three control blocks. **D** reads the data, **Z** the silence that fills a short slot, **X**
  writes the silence's address into D once the slot has played. So a refill that comes too late gives silence, never old audio.
- **A refill** reads where the DMA is, moves `rd`, writes slots up to 300 ms ahead and never closer than 2 ms, then looks again. If the DMA has reached
  the first slot just written, the stream fails (`dma_races`): a half-written block may have been read.
- **`fw_devlink`:** the device tree names the DMA controller as a supplier, and that never gets a driver here. The module marks its node "best effort",
  else the kernel would hold the bind back for ten seconds.
- **Which rates:** the clock framework is asked at load. A rate is offered if its bit clock is within `max_err_ppb` (5 ppm). The refused ones are
  in `rates_refused`, the clock of the others in `rates_clock`. `max_rate=384000` keeps the bit clock inside the 25 MHz of the data sheet
  ([why this matters](../i2s-output.md#rates)).

## The exact bit clock

`exact_clock=1`, off by default. The Pi's divider has 12 fraction bits, so the 44.1 kHz family runs up to 3.13 ppm fast
([table](../i2s-output.md#the-pi-4s-clock-in-numbers)). This makes the average exact against the board's crystal:

- The ideal divider is a fraction of whole numbers, known from the PLL's registers. The module uses the two dividers next to it.
- **The DMA switches between them.** Behind a slot, a fourth block may write the other divider into the clock's register. It costs no interrupt
  and no wake-up, and it lands at an exact frame.
- The refill adds up the error in whole numbers and plans the switches so that it stays within about a twentieth of a frame.
- If the PLL or the divider changes under it, or a plan came too late, steering stops, music goes on, and `steer_lost` says why.

**The cost:** the data sheet says not to write this register while the clock runs. The one board we tried showed no fault.

### The deliberate offset

`clk_test_steps=N` runs the bit clock wrong on purpose, by N fraction steps, 2,000 ppm at most. A positive N is slower. It answers one question:
does a DAC or carrier follow the Pi's clock, or does it reclock with its own? If it reclocks, it must drop or repeat a frame every so often, and you
hear ticks. If the music only gets slightly sharp or flat, it follows, and the exact clock gains nothing. For a test only.

## The clocks between streams

`idle_clocks=1`, off by default: after a STOP the bit clock, word clock and DMA run on with silence, so the DAC keeps its lock. No thread runs and
nothing interrupts.

- **Parking:** every slot is pointed at the silence, then the module waits until the DMA has left the last slot with music. After that
  nothing reads the ring.
- **Joining:** a START at the same rate checks that the DMA still moves and nothing failed, then starts in a slot ahead of it, at an exact frame.
- Another rate, an error or an unload stops the clocks as usual. `last_restart` says why a START could not join.

## What it never does

No ALSA card, no mixer, no volume, no request to the DAC but its clock and its alternate setting, no watchdog. The I2S back-end asks for no
interrupt, and `build.sh` refuses a build that would.
