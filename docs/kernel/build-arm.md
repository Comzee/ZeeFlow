# Build your own kernel: Raspberry Pi and other ARM boards

**What it is.** The same as on a PC ([build-x86.md](build-x86.md) explains the words), with two differences: you compile on a PC *for* the board
(*cross-compiling*), and the board's firmware, not GRUB, picks the kernel file from the SD card.

**When you want it.** For a target that shall be a kernel and a handful of programs, or for an option Raspberry Pi OS leaves out: full tickless and RCU offloading
(`NO_HZ_FULL`, `RCU_NOCB_CPU`), 1000 Hz. For less than that, take a ready kernel:

| You want | Take |
| --- | --- |
| A target without building anything | the stock kernel (it has full preemption) with [two-core boot words](isolation-and-interrupts.md#example-1-a-two-core-target) |
| Real-time | the ready package, next section |
| `rcu_nocbs`, `nohz_full`, 1000 Hz | Raspberry Pi's source and config plus [`audio.config`](fragments/audio.config) |
| The least there can be | [`target/kernel`](../../target/kernel/README.md): one script, for the CM4, Pi 4 and CM3 families. Or by hand from [`pi4-small.config`](fragments/pi4-small.config) |

## Use the ready real-time kernel

Raspberry Pi OS (trixie, 64-bit) carries one for the Pi 3, 4 and the matching Compute Modules; it also starts a Pi 5.

`Status: written from documentation, not yet tried` (package contents and install script read by us).

```sh
sudo apt install linux-image-rpi-v8-rt
ls /boot/firmware/kernel8_rt.img /boot/firmware/initramfs8_rt     # the install puts them there
```

Then start it **once** to try it, with the section "Start it, with a way back": the line is `kernel=kernel8_rt.img`. `uname -v` must show `PREEMPT_RT`.

On Ubuntu for Raspberry Pi the package is `linux-raspi-realtime`; never install the generic real-time kernel there.

## 1. Tools and source

On a PC or VM with Ubuntu or Debian; about 5 GB of disk:

```sh
sudo apt install git bc bison flex libssl-dev make libc6-dev libncurses-dev crossbuild-essential-arm64
git clone --depth=1 https://github.com/raspberrypi/linux && cd linux        # the branch Raspberry Pi OS is built from
export ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu-                          # for every make below, in this terminal
```

Use Raspberry Pi's source, not kernel.org's: it holds the board's drivers and device trees that are not yet, or differently, in the common kernel. For other boards the
maker's or the common source applies: [target/other-boards.md](../../target/other-boards.md).

## 2. The options

| Board | Start | Kernel file |
| --- | --- | --- |
| Pi 3, 4, Zero 2 W, CM3, CM3+, CM4 (and 5) | `make bcm2711_defconfig` | `kernel8.img` |
| Pi 5, CM5, optimised | `make bcm2712_defconfig` | `kernel_2712.img` |
| Pi 3 and 4, real-time | `make bcm2711_rt_defconfig` | `kernel8_rt.img` |

```sh
F=~/ZeeFlow/docs/kernel/fragments
make bcm2711_defconfig
scripts/kconfig/merge_config.sh -m .config $F/audio.config
make olddefconfig
grep -vE '^$|^#( |$)' $F/audio.config | while read -r l; do grep -qxF "$l" .config || echo "MISSING $l"; done
```

`Status: written from documentation, not yet tried` as a whole. The merge we did run, on Raspberry Pi's 6.12 source: no line is lost, and it moves the board from 250 to 1000 Hz, from tickless
idle to full tickless, and from the `ondemand` to the `performance` governor.

## 3. Compile and copy

```sh
make -j$(nproc) Image modules dtbs
```

With the SD card's two partitions mounted at `mnt/boot` and `mnt/root` on the PC (`lsblk` shows them; **check the names twice**):

```sh
sudo env PATH="$PATH" make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- INSTALL_MOD_PATH=$PWD/mnt/root modules_install
sudo mkdir -p mnt/boot/audio/overlays
sudo cp arch/arm64/boot/Image mnt/boot/audio/kernel8.img
sudo cp arch/arm64/boot/dts/broadcom/*.dtb mnt/boot/audio/
sudo cp arch/arm64/boot/dts/overlays/*.dtb* arch/arm64/boot/dts/overlays/README mnt/boot/audio/overlays/
sudo cp mnt/boot/cmdline.txt mnt/boot/audio/cmdline.txt        # add your boot words to this copy
```

Everything of the new kernel sits in its own folder `audio/`; nothing old is overwritten. The kernel runs without Raspberry Pi OS's initramfs, because the SD card and `ext4` drivers are built in.

## 4. Start it, with a way back

The firmware has a **one-time start**: if asked, it reads `tryboot.txt` instead of `config.txt`, once. A crash or a power cycle returns to the old kernel by itself.

```sh
cd /boot/firmware
sudo cp config.txt tryboot.txt
sudo nano tryboot.txt        # remove or comment out auto_initramfs=1, and add at the end:  [all]
                             #                                                              os_prefix=audio/
                             #                                                              kernel=kernel8.img
sudo reboot '0 tryboot'
```

`os_prefix=audio/` makes the firmware take kernel, device tree, overlays and `cmdline.txt` from that folder. If it finds no kernel or device tree there, it ignores the prefix and starts the old files, so check after the
start: `uname -r` ends in `-audio`, and `cat /proc/cmdline` shows your words. For the ready real-time kernel, keep `auto_initramfs=1` and add only `[all]` and `kernel=kernel8_rt.img`.

If it plays: `sudo cp tryboot.txt config.txt`. If the board hangs: pull the plug, it comes back as before. **Test this once with a good kernel before you rely on it:**
on our CM3+ the firmware ignored the one-time flag ([what worked there](../../target/raspberry-pi-ram-image.md)). Add `panic=10` to the new `cmdline.txt`, so that a panic restarts by itself.

`Status: written from documentation, not yet tried` in this form. Our targets use the same firmware feature with a whole partition per system
([target/raspberry-pi-ram-image.md](../../target/raspberry-pi-ram-image.md)).

## A small kernel for one board

[`target/kernel`](../../target/kernel/README.md) does this with one command, for two board families, with pinned inputs and checks; its fragments say why each option is there. The same by hand:

Begin with nothing (`allnoconfig`) and name what the board needs. [`pi4-small.config`](fragments/pi4-small.config) does it for a Pi 4 or CM4: Ethernet, USB audio, SD card, serial console. The kernel is 9 MB
uncompressed against 27 MB for the distribution's, sound is built in, and nothing has to be loaded.

`Status: built and measured by us` (Linux 6.12.119 from Raspberry Pi's source, on a CM4; with ZeeFlow at 705.6 kHz it took 233 interrupts a second; its silent twin, 226: [figures](README.md#what-it-did-in-figures)).

```sh
make mrproper
KCONFIG_ALLCONFIG=$F/pi4-small.config KCONFIG_WARN_UNKNOWN_SYMBOLS=1 KCONFIG_WERROR=1 make allnoconfig
make -j$(nproc) Image dtbs
```

It is for a system that runs from RAM ([target/raspberry-pi-ram-image.md](../../target/raspberry-pi-ram-image.md)). It has **no** `ext4`, so it cannot start Raspberry Pi OS from the card.

What we learned making it:

| Trap | What to know |
| --- | --- |
| Processor bugs | `allnoconfig` turns off the workarounds for known faults of the ARM cores. Name them: `ARM64_ERRATUM_1319367` for the Pi 4; 826319, 827319, 824069, 819472, 843419 for the Pi 3 family |
| "IO charset ascii not found" when mounting the card | `CONFIG_NLS_ASCII=y` is needed for FAT |
| No USB on a CM4 | its own controller needs `otg_mode=1` in `config.txt`. A Pi 4 Model B's USB ports hang on a PCIe chip instead: add `PCI`, `PCIE_BRCMSTB`, `USB_XHCI_PCI` |
| Pi 3, CM3+ | other drivers: `USB_DWCOTG`, `MMC_BCM2835` with `DMA_BCM2835`, network behind USB (`USB_NET_SMSC95XX`, or `USB_LAN78XX` on a 3B+) |
| `gpu_mem=16` | with this in `config.txt` our CM4 did not start at all; the firmware wants other files then. Leave it out |
| Interrupts on a Pi 3 | they hop between cores; the stock kernel cannot hold them on one ([details](isolation-and-interrupts.md#example-1-a-two-core-target)). [A patch](../../target/kernel/patches/cm3/) can |
| Silent version | last of all: drop the serial console, set `CONFIG_CONSOLE_LOGLEVEL_DEFAULT=1`, `CONFIG_NULL_TTY=y`, boot with `console=ttynull quiet`. We keep `PRINTK` built in (0.4 MB), so `dmesg` still tells what a driver reported |

Before it goes on the card you can start the kernel in an emulator: `qemu-system-aarch64 -M raspi4b` with the `bcm2711-rpi-4-b.dtb` of the same build. It has no network and no USB audio, but shows
whether the kernel starts, finds an SD card and runs your first program. [`target/image/test/qemu.sh`](../../target/image/test/qemu.sh) is a worked example.

## Modules, and the same result twice

As on a PC ([build-x86.md](build-x86.md#modules-from-outside-the-kernel)), with the board's settings:

```sh
make -C ~/linux M=$PWD ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- modules
modinfo yourmodule.ko | grep vermagic      # must equal `uname -r` on the board, "-rt" or not included
```

`Status: built and measured by us` for our output module. With `CONFIG_MODVERSIONS=y` the board refuses a module made for another build, instead of crashing on it.

For byte-identical builds we fix the source commit, the compiler (kernel.org's cross compiler, by sha256), the time, user and host names, and compare two builds. GitHub's archives of a commit are not guaranteed to stay
byte-identical, so keep your own copy. [`target/kernel`](../../target/kernel/README.md) does all of this: `build.sh --repro`, and `modbuild.sh` for modules.

## Check it worked

```sh
uname -rv; cat /proc/cmdline
zcat /proc/config.gz | grep -E 'PREEMPT|NO_HZ|HZ='        # only if built with IKCONFIG_PROC
aplay -l                                                  # the DAC is there
taskset -c 0 ./noise.sh -t 30                             # while music plays
```

## What goes wrong

- **Rainbow screen or nothing:** the firmware found no usable kernel. File name, 64-bit `Image`, on a Pi 5 `kernel=kernel8.img` when you built that one.
- **Starts, then waits for the root disk:** you removed `ext4` or the card's driver, or `root=` in the new `cmdline.txt` is wrong.
- **Runs, but no network, no DAC:** the modules were not installed, or belong to another `uname -r`.
- **An update overwrote it:** updates replace `kernel8.img` in the main folder only. Your folder stays, and so does its age: rebuild for security fixes.

Source: [Raspberry Pi: the Linux kernel](https://www.raspberrypi.com/documentation/computers/linux_kernel.html), [`config.txt`](https://www.raspberrypi.com/documentation/computers/config_txt.html),
[one-time start](https://www.raspberrypi.com/documentation/computers/raspberry-pi.html).

## Ask your LLM

- "Read docs/kernel/build-arm.md. My board is a (model) with (OS). I want (goal). Which row of the first table fits? If I must build, write one script for steps 1 to 3 and list what I do by hand on the card."
- "Read fragments/pi4-small.config. Make the same for a (board): list the drivers its device tree uses, and for each the option that builds it."
