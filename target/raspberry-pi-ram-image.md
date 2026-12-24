# The clean RAM image (grade 3)

`Status: built and measured by us (Pi CM4 and CM3+ boards, Linux 6.12; not on a Pi 5). The code in this repo is a cleaned copy: tested in simulation, not yet
started on a board.`

**The code:** [`target/kernel`](kernel/README.md) builds the kernel, [`target/image`](image/README.md) the image, the card and the updates. Their READMEs say how to
run them. This page says what is in the image and why, for the case that you change it or build your own.

At power-on the Pi's firmware loads one kernel and one compressed file system into RAM and never touches the card again. There is no
systemd, no package manager, no log on disk. You want this when grade 2 works and you like the idea of a machine whose every
program you can name. It costs a few evenings, and gives the Pi with the fewest programs and interrupts that we have built. The measured results are in
[README.md](README.md#what-we-measured-on-grade-3).

## What is in it

| Program | Job | In our live image |
| --- | --- | --- |
| `/init` | mounts `/proc`, `/sys`, `/dev`, `/run`; runs a start list; restarts what exits | static C, under 400 lines |
| the receiver | network in, ring out | static C++ |
| the output module and its loader | [timed release](timed-release.md). With ALSA: nothing, `snd-usb-audio` is built into the kernel | one `.ko`, one shell script |
| a network-card tool | sets interrupt coalescing once at boot | static C, or `ethtool` |
| `busybox`, `dropbear` | shell and SSH, for updates and checks only | the two exceptions we allow |

*Static* means the program carries its own libraries. The kernel is about 8 MB.

## 1. The kernel

[`target/kernel`](kernel/README.md) does what follows. By hand: [build-arm.md](../docs/kernel/build-arm.md).

- **Built in, no modules:** your Ethernet and USB controllers, `CONFIG_SND_USB_AUDIO=y`, `CONFIG_BLK_DEV_INITRD=y`, `CONFIG_RD_ZSTD=y`. Keep
  `CONFIG_MODULES=y` only if you load an output module.
- **Left out:** Wi-Fi, Bluetooth, graphics, every other sound driver, debugging.
- **Keep `CONFIG_BCM2835_WDT=y`** on Pi 3 and 4. It looks like something to remove, but the same driver performs the *reboot*, and
  passes on the partition number that step 6 needs.
- **Two builds:** a *dev* kernel with messages and serial console for finding faults, and a quiet one for listening.

On a Pi 3 or CM3 the interrupt controller hands the USB interrupt to the next core after every interrupt, and nothing in `/proc/irq`
changes that. [Our patch](kernel/patches/cm3/) to `irq-bcm2836.c` keeps it on the `irqaffinity=` cores.

## 2. The RAM system

[`rootfs/`](image/rootfs/) holds the scripts named below, and `build.sh` adds the programs and packs it. By hand it is a folder and one line:

```sh
cd rootfs                      # init, etc/inittab, usr/bin/..., and empty proc sys dev run tmp
find . | sort | cpio -o -H newc -R 0:0 --quiet | zstd -19 > ../initramfs.zst
```

The start list, in busybox `inittab` form (busybox can itself be `/init`). The order matters:

```
::sysinit:/etc/rcS
::sysinit:/usr/bin/irq-pin 0 eth0 xhci-hcd
::sysinit:/bin/busybox sysctl -w net.core.rmem_max=16777216
::sysinit:/usr/bin/nic-coalesce eth0 set 3000 128
::sysinit:/usr/bin/zfrelease-load usb /usr/lib/modules/.../zfrelease.ko refill_cpu=1
::respawn:/usr/sbin/dropbear -F -s -j -k -K 15 -r /etc/dropbear/dropbear_ed25519_host_key
::respawn:/bin/busybox taskset -c 0 /usr/bin/receiver-respawn ...
```

- `rcS` sets the host name and brings `eth0` up (static address or `udhcpc`).
- `irq-pin` writes `0` into `/proc/irq/N/smp_affinity_list` for every line of `/proc/interrupts` with those names. It runs *after* the
  network is up, because the driver only then asks for its interrupts.
- `rmem_max` allows the receiver its 2 MiB network buffer; the default limit cuts it to about 200 KB.
- `zfrelease-load` waits up to 30 s for the DAC to appear, then loads the module. It **never** stops the boot: with the DAC off, the
  board must still answer SSH.
- A program that exits five times in a minute reboots the board, so that a broken image does not sit there. For the receiver,
  `receiver-respawn` waits 15 s between restarts instead: the board stays up, and you can look at it over SSH.

Only your SSH *public* key goes in; the image needs its own host key. Never publish an image that holds a private host key.

## 3. config.txt

For a CM4 with a USB DAC (each [board folder](image/boards/) has its own):

```ini
arm_64bit=1
kernel=kernel8.img
initramfs initramfs.zst followkernel
disable_splash=1
boot_delay=0
dtparam=audio=off
[cm4]
otg_mode=1
```

- `initramfs` takes no `=` sign. For I2S replace the last two lines by `dtparam=i2s=on`, plus your board's overlay if you use ALSA.
- **Do not add `gpu_mem=16`** unless `start4cd.elf` and `fixup4cd.dat` are on the card too. That setting selects this cut-down firmware;
  without the files our CM4 did not boot, and said nothing.
- A CM4 also needs `start4.elf`, `fixup4.dat` and `bcm2711-rpi-cm4.dtb` beside the kernel; a CM3 `bootcode.bin`, `start.elf`, `fixup.dat`
  and its own `.dtb`. A Pi 5 needs no `start` files. Files: [raspberrypi/firmware](https://github.com/raspberrypi/firmware).

## 4. Boot words and two cores

`cmdline.txt`, one line:

```
console=serial0,115200 loglevel=5 panic=10 maxcpus=2 irqaffinity=0 rcu_nocbs=1 isolcpus=domain,1
```

| Word | Why |
| --- | --- |
| `maxcpus=2` | cores 2 and 3 never start: two cores did the work in all our plays |
| `irqaffinity=0` | all interrupts on core 0 |
| `isolcpus=domain,1` | the scheduler puts nothing on core 1; only a program that asks for it runs there |
| `rcu_nocbs=1` | the kernel's own clean-up work for core 1 runs elsewhere |
| `panic=10` | a crashed kernel restarts after 10 s instead of standing still |

Core 0 then has the network, the USB interrupts and the receiver. Core 1 has the output refill and nothing else. We do **not** use
`nohz_full`: it makes core 0 tick 1,000 times a second to keep time for core 1, and with work every 100 ms it saves little
([tickless.md](../docs/kernel/tickless.md)).

For the quiet build, replace `console=...` and `loglevel=5` with `console=ttynull quiet loglevel=0`.

**Network interrupts.** With `rx-usecs 3000, rx-frames 128` a 100 ms burst costs about 5 receive interrupts on the CM4. The driver's
default is about one per packet: 4,000 to 4,500 a second while a high-rate stream plays.

**CM3 and USB Ethernet.** At 192 kHz our CM3+ lost a USB packet now and then. The cause was core 0 with interrupts switched off for over
100 µs while the kernel gave back memory after each network burst. `sysctl vm.percpu_pagelist_high_fraction=1000` cured it: no loss in
the plays after it.

## 5. The card: two slots and a rescue system

| Partition (all FAT32) | Holds |
| --- | --- |
| 1, 256 MB | `autoboot.txt` and the **rescue** system: network and SSH, no receiver, no module, no sound |
| 2, 512 MB | slot A: a live image |
| 3, 512 MB | slot B: a live image |

The firmware reads `autoboot.txt` on partition 1 ([documentation](https://www.raspberrypi.com/documentation/computers/config_txt.html#autoboot-txt)):

```ini
[all]
tryboot_a_b=1
boot_partition=2
[tryboot]
boot_partition=3
```

Every normal start takes the `[all]` partition. `reboot "0 tryboot"` starts the `[tryboot]` one **once**; the next start, after a power cut too, is `[all]` again.
busybox's `reboot` takes no argument of this kind; [`reboot-arg.c`](image/src/reboot-arg.c) does.

**On our CM3+ the tryboot flag was ignored.** What worked there was the partition number: `reboot 3` boots partition 3 once. Its first partition also needed a
complete `start.elf` system, not just the selector file: the rescue system is that. Try it on your board before you rely on it.

*Safer, slower:* `[all] boot_partition=1`. Every start then passes through the rescue system, which starts the live image itself after some seconds and can stop doing so
when that failed three times. Our CM4 boards run this way. It is not in this repo's code.

## 6. Updating over the network

[`zf-update`](image/zf-update) on your PC sends an image, [`zf-slot`](image/rootfs/usr/bin/zf-slot) on the board writes it; the commands are in the
[README](image/README.md#update). What happens, in this order:

1. **Check** the file on the PC: every part as its list says, for this board.
2. **Write** it to the slot that is neither running nor committed.
3. **Read it back** past the cache and compare the `sha256`. Only a match may start.
4. **Try it once.** A timer in the new system reboots it after 300 s unless it is confirmed.
5. **Check it from outside:** SSH answers, the receiver runs, the output module is loaded.
6. **Commit:** `autoboot.txt` names the new slot (write a new file, sync, rename).

| What fails | What happens by itself |
| --- | --- |
| Power cut while writing | the committed slot starts; write again |
| New image crashes, or has no network | `panic=10` or the 300 s timer reboots it into the committed one |
| New image hangs completely | one power cycle: the committed one again |
| A committed image fails on a later start | nothing: the card goes into a PC, or use the safer form above |
| Rescue itself is damaged | the card is written on a PC. So nothing in the update ever writes the rescue system |

## 7. No watchdog surprises

A *watchdog* is a timer that resets the board unless software keeps feeding it. It can restart a target in the middle of a track, or
trap it in a loop of resets. We use none; a hang costs one power cycle. If you want it so:

- no `dtparam=watchdog` or `kernel_watchdog_timeout` in `config.txt`; `BOOT_WATCHDOG_TIMEOUT` stays 0 in the bootloader's settings;
- `/init` deletes `/dev/watchdog*`, so that no program starts it by accident;
- under systemd (grades 1 and 2) look at `systemctl show -p RuntimeWatchdogUSec`.

## Check that it worked

- `cat /proc/mounts` shows no `mmcblk0`; `ps` shows your few programs and kernel threads (names in brackets).
- `cat /proc/interrupts` twice, 10 s apart: network and USB count on core 0 only. Idle, our CM4 boards take 14 to 19 interrupts a second.
- Pull the power during playback, ten times. It must come back ten times.

## Ask your LLM

> Read `target/raspberry-pi-ram-image.md`, `target/kernel/README.md` and `target/image/README.md`. My board is a [CM4 on ...]. Take me from nothing to the rescue-only
> card, one command at a time. Run `target/image/test/qemu.sh` before anything goes on a card, and tell me what the simulation cannot show.

> Read sections 5 and 6 of the same page and `target/image/rootfs/usr/bin/zf-slot`. I want the "safer, slower" form. List every point where power could fail and what the
> card holds then, add each to `target/image/test/test_update.sh`, and only then write the code.
