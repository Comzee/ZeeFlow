# zfrelease: the timed-release output driver

`Status: built and measured by us: USB on a Pi CM4 (xHCI) and a CM3+ (dwc_otg), I2S on a CM4, Linux 6.12`

A Linux kernel module that takes the DAC over from ALSA and wakes the processor about ten times a second instead of hundreds or thousands of times.
What that changes, with the figures, is on the guide page [timed release](../timed-release.md). Read it first: you may not need this.

The code here was renamed for this repo. Compiled against the same kernel tree, its machine code differs from that of the module we measured in one
constant only: the number that marks the control page (`ZFRELEASE_MAGIC`). The renamed module itself has not been loaded on a board yet.

**Two back-ends, one interface.** A program feeds either through `/dev/zfrelease`:

| Back-end | For | Runs on |
| --- | --- | --- |
| `usb` | a USB Audio Class 2 DAC with feedback, 44.1 to 768 kHz | tried on the Pi 4's xHCI and the Pi 3's dwc_otg |
| `i2s` | a DAC board on the pin header, the Pi makes the clock | Pi 4 and CM4 only (BCM2711), with a kernel built for it |

## Read before you load it

- **Amplifier off** for every first test. The module has no volume control: what goes in comes out at full level.
- A mistake in a kernel module can hang the board. Test on a system you can recover, not on your only card.
- Load it while nothing plays.

## Your DAC (USB)

The module binds only the DACs in its list. Yours goes in at two places in `zfrelease_drv.c`: a line in `zfr_dacs[]` and one in `zfr_ids[]`, with the two
numbers `lsusb` shows. Check with `lsusb -v -d <vendor>:<product>` that it has all of this:

- `480M` in `lsusb -t`; the control interface is number 0, with one clock source; the streaming interface is number 1;
- an alternate setting with 2 channels, `bSubslotSize 4`, `bBitResolution` 24 or 32;
- in that setting a data endpoint OUT with `bInterval 1`, and a feedback endpoint IN with a packet of 4 bytes.

Without one of these it is refused, or must not be added: use [ALSA](../usb-output.md) then. If the DAC stops below 768 kHz, also shorten `zfr_rates[]`,
since the module offers that list without asking the DAC.

## Build

You need the **build tree of the exact kernel** the target runs (6.12; other versions not tried), and its compiler:

```sh
./build.sh --kernel ~/linux                                  # USB, for an arm64 target
./build.sh --kernel ~/linux --backend i2s                    # I2S
./build.sh --kernel ~/linux --cross aarch64-linux-gnu- --out /tmp/out
```

Result: `out/zfrelease.ko` and `out/trplay`, a small test player. How to get a kernel tree: [`target/kernel`](../kernel/). `CONFIG_MODULES`,
`CONFIG_HIGH_RES_TIMERS` and, for USB, `CONFIG_SND_USB_AUDIO` must be on.

## Test without a board

```sh
test/test.sh --no-plants     # under a minute: needs gcc
JOBS=4 test/test.sh          # several minutes: also plants 229 mistakes, JOBS at a time (default 2); each must be caught (needs python3)
```

This runs the logic, not the kernel part: every packet size, the ring and its end, late programs, late refills, stops, both DACs' real descriptors, all ten
rates, against a simulated DAC and a simulated DMA. Last run of this copy: 42,549 checks, 0 failures, 229 of 229 mistakes caught.

## Load and try

```sh
insmod zfrelease.ko refill_cpu=1          # the DAC leaves ALSA's list, /dev/zfrelease appears
dmesg | grep zfrelease                    # what it bound, or why not
./trplay --rate 48000 --secs 60           # silence; exit code 0 = no underrun, no error
./trplay --rate 48000 --tone-dbfs -60     # a quiet 1 kHz tone; it refuses anything louder
./trplay --rate 48000 --check-contract    # the start and stop rules
cat /sys/class/misc/zfrelease/counters
rmmod zfrelease                           # ALSA has the DAC again
```

`/dev/zfrelease` belongs to root (mode 0600). For I2S, `config.txt` needs `dtparam=i2s=on` and no overlay for the sound board.

## Settings

Given at load, readable in `/sys/module/zfrelease/parameters/`. The defaults are what we use.

| Parameter | Default | Back-end | Means |
| --- | --- | --- | --- |
| `refill_cpu` | 1 | both | the core that does the refill, and nothing else: see [isolation](../../docs/kernel/isolation-and-interrupts.md) |
| `period_us` | 100000 | both | time between refills |
| `ring_kb` | 4096 | both | the buffer |
| `phase_pct` | 50 | both | when in a period the first refill runs |
| `urb_packets`, `nurbs`, `min_urbs` | 800, 3, 2 | USB | transfer length, transfers queued, fewest queued before silence is sent |
| `fb_packets`, `fb_urbs`, `fb_peek` | 100, 3, 1 | USB | the feedback |
| `take` | 1 | USB | take the DAC from `snd-usb-audio` at load |
| `nper`, `min_ahead_us` | 3, 150000 | I2S | periods written ahead, and the least before silence is written |
| `max_rate`, `max_err_ppb` | 768000, 5000 | I2S | which rates are offered |
| `exact_clock` | 0 | I2S | [the exact bit clock](DESIGN.md#the-exact-bit-clock) |
| `idle_clocks` | 0 | I2S | [keep the clocks running between tracks](DESIGN.md#the-clocks-between-streams) |
| `dma_chan`, `clk_test_steps` | -1, 0 | I2S | the DMA channel (-1: chosen); a deliberate clock error, for a test only |

If you change `period_us` for USB, change `urb_packets` with it: a transfer is one period (8 packets a millisecond).

## How it fits

The [receiver](../receiver/) and [MPD's output](../upnp-image/) write into it. They compile against [`include/zfrelease.h`](include/zfrelease.h) and follow
[CONTRACT.md](CONTRACT.md). [DESIGN.md](DESIGN.md) explains the inside. The [image](../image/) loads it at start.

## Licence

The module: GPL-2.0-only ([COPYING](COPYING)), as the kernel requires. The header carries the kernel's user-space exception, so a program under another
licence may include it. `trplay`, `build.sh` and `test/test.sh`: MIT. Register names and some register
sequences follow the Linux drivers `bcm2835-i2s`, `bcm2835-dma`, `clk-bcm2835` and `dwc_otg` (GPL-2.0). If you give away an image with the module, offer the source too.

## Ask your LLM

> Read `target/driver/README.md` and `zfrelease_drv.c` around `zfr_dacs[]`. Here are `lsusb -t` and `lsusb -v` for my DAC. Check every rule under "Your DAC", one by
> one, with the line of the descriptor that proves it. If all hold, add my DAC and shorten the rate list if needed. If one fails, stop and tell me.

> Read `target/driver/CONTRACT.md` and `tools/trplay.c`. Write an output for [my player] that feeds `/dev/zfrelease`. Follow the start, pacing and stop rules exactly,
> run on core 0, never read the ring back. First write a fake device for tests, as `target/receiver/tests/zfrelease_model.cpp` does.
