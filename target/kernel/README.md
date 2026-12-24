# target/kernel: small kernels for a Raspberry Pi target

`Status: built and measured by us: Linux 6.12.119 on two CM4 boards and a CM3+. This copy has a new name in "uname -r"; its configurations are
line for line those we measured, but it has not been compiled again.`

A kernel with what one board needs and nothing else: 8 to 9 MB, no Wi-Fi, no graphics, no disk systems but the card's FAT, sound built in. It is made
from nothing (`allnoconfig`) plus a few short lists of options, the *fragments*, each option with its reason. It is for the
[RAM image](../image/README.md); it cannot start Raspberry Pi OS, which lives on `ext4`.

| File | What |
| --- | --- |
| `build.sh` | downloads, checks, configures, compiles |
| `kernel.version` | the exact source and compiler, by address and sha256 |
| `fragments/` | the options: `10` to `50` for everybody, `board-*` one per board, `opt-*` and `variant-*` the choices below |
| `genconfig.sh`, `policy.txt` | fragments to a full `.config`; fails if an option is unknown, was dropped, or breaks a rule of `policy.txt` |
| `patches/cm3/` | two changes to the source, for the Pi 3 family only |
| `modbuild.sh` | builds a module for one of these kernels |
| `test/check.sh` | the checks that need no compile |

## Build

On an x86-64 PC with Debian or Ubuntu; 3 GB of disk per build, 280 MB of downloads:

```sh
sudo apt install bc bison flex make gcc libc6-dev libssl-dev patch curl xz-utils git
./build.sh cm4-nohz-dev                      # JOBS=4 limits the compilers
```

The result is in `/var/tmp/zeeflow-pi-kernel/out/cm4-nohz-dev/`. Another place: `PI_KERNEL_WORK=...`. Then the output module, with the same compiler:

```sh
./modbuild.sh cm4-nohz-dev ../driver /tmp/ko                          # a USB DAC
./modbuild.sh cm4-nohz-dev ../driver /tmp/ko ZFRELEASE_BACKEND=i2s    # I2S
```

A module fits only the kernel it was built for. After every new kernel, build it again.

## Which one

The name is `<board>-<kind>-<prod|dev>`; `./build.sh --list` shows all twelve.

| Word | Means |
| --- | --- |
| `cm4` | Compute Module 4 and Pi 4 (a Pi 4 Model B's USB ports need three more options: next section) |
| `cm3` | Compute Module 3 and 3+ with an AX88179 USB network chip |
| `std` | the usual full preemption, the tick stops when a core is idle |
| `rt` | the real-time kernel (`PREEMPT_RT`) |
| `nohz` | as `std`, and able to stop the tick on a busy core too, and to move clean-up work (`rcu_nocbs`) off a core. **What we use** |
| `dev` | kernel messages and a serial console: for a new board, and for the rescue system |
| `prod` | no serial console, nothing printed: for listening, once `dev` works |

`nohz` only makes `nohz_full` *possible*. Our boot words use `rcu_nocbs=1` and leave `nohz_full` out: [tickless](../../docs/kernel/tickless.md).

## Another board

1. Copy `fragments/board-cm4.cfg` (Pi 4 and later) or `board-cm3.cfg` (Pi 3 and its relatives) to `board-<name>.cfg`. The name is at once a variant.
2. Change its `# DTBS:` line to your board's device tree; the names are in the kernel source under `arch/arm64/boot/dts/broadcom/`.
3. Change the drivers: network, USB, card. On the stock system, `lsmod`, `lsusb -t` and `dmesg` say which are in use.

| Board | Change |
| --- | --- |
| Pi 4 Model B | `PCI`, `PCIE_BRCMSTB`, `USB_XHCI_PCI`: its USB ports hang on a PCIe chip. Delete `forbid CONFIG_PCI` from `policy.txt` |
| Pi 3 Model B, 3B+ | the network chip: `USB_NET_SMSC95XX`, `USB_LAN78XX`; copy `patches/cm3` to `patches/<name>` |
| Pi 5, CM5 | much more: another chip (BCM2712) with USB and network behind PCIe (RP1). Not tried by us |

4. Run `test/check.sh`. It tells an option that does not exist, or that another option switched off.
5. Build the `dev` variant, and start it in QEMU before the card: [`../image/test/qemu.sh`](../image/README.md#test) shows how.

## The two patches

Both are for the USB controller of the Pi 3 family and apply to every `cm3` variant. Each file says at its top what is wrong and why the change helps.

- `0001` keeps the USB interrupt on the cores that `irqaffinity=` names. The stock driver hands it to the next core after every interrupt.
- `0002` closes a gap in the driver's fast interrupt, in which an audio packet could be sent too late in its 125 µs slot.

## Settings with a reason you should know

- `BCM2835_WDT=y` stays, though nothing here uses a watchdog: the same driver performs the reboot and tells the firmware which partition comes next.
- `MODVERSIONS=y`: the kernel refuses a module of another build instead of crashing on it.
- The workarounds for faults of the ARM cores are named one by one, because `allnoconfig` switches them all off.

## Test

```sh
test/check.sh                            # no compile, about 2 minutes; downloads the source and the compiler once
test/check.sh --build cm4-nohz-dev       # also: a finished build is complete and takes a module
./build.sh --repro cm4-nohz-dev          # builds twice: both must be identical
```

Last run of this copy: `check: 22 passed, 0 failed`. `--build` and `--repro` have not been run on it. `modbuild.sh` has: it built both forms of `zfrelease.ko`
against our own earlier builds of these kernels.

## Security

This is a kernel for a home network behind a router. Move to a newer 6.12 now and then: `kernel.version` says how, in four lines.

## Licence

The scripts and fragments are MIT. The patches are GPL-2.0-only, like the kernel. If you give a kernel away, offer its source with it.

## Ask your LLM

> Read `target/kernel/README.md`, `fragments/board-cm4.cfg` and `test/check.sh`. My board is a [Pi 4 Model B]. Here are its `lsmod`, `lsusb -t` and `dmesg`. Write
> `board-pi4b.cfg` with a reason beside every option you add, run `test/check.sh`, and explain each line it prints.

> Read `target/kernel/kernel.version` and the patches. I want the newest 6.12 of Raspberry Pi's branch. Change the pins, run `test/check.sh`, and if a patch no longer
> fits, show me what changed in the source around it before you touch the patch.
