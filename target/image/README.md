# target/image: the RAM image of a Raspberry Pi target

`Status: built by us, not measured. The images it is made from play on our CM4 and CM3+ boards. This version is tested here in simulation and has not yet
started a real board.`

`build.sh` turns a [kernel](../kernel/README.md), the [receiver](../receiver/README.md) and the [output module](../driver/README.md) into one file for the SD card
or eMMC. At power-on the Pi loads a kernel and a small file system into RAM, and the card is not used again. New versions go in over the network, and one
that fails is left behind by itself. What is inside and why: [the guide page](../raspberry-pi-ram-image.md).

| Path | What |
| --- | --- |
| `boards/<name>/` | one folder per board: `board.conf`, `config.txt`, `config-live.txt` (added for the live image only) |
| `settings.example` | your part: host name, address, keys |
| `rootfs/`, `init/init.c` | the scripts of the RAM system, and the first program it starts |
| `rootfs/usr/bin/zf-slot`, `zf-update` | updating: the board's half and your PC's half |
| `layout.conf` | the card's partitions, in one place |
| `src/` | small tools: two network card settings; reboot into a partition |
| `inputs.lock` | what is downloaded (Pi firmware, busybox, dropbear and its libraries), each with address and sha256 |

## Build

On an x86-64 PC with Debian or Ubuntu. For a CM4 with a USB DAC:

```sh
sudo apt install gcc-aarch64-linux-gnu binutils dosfstools mtools zstd python3 curl dpkg openssh-client
cp settings.example ~/target.settings          # then edit it
K=/var/tmp/zeeflow-pi-kernel/out/cm4-nohz-dev  # from target/kernel
./build.sh --settings ~/target.settings --kernel $K --receiver /tmp/rx/native/zeeflow-receiver --module /tmp/ko/zfrelease.ko
```

The receiver and the module come from the same checkout of this repo, always both together: a receiver refuses a module with another interface.

```sh
CXX=aarch64-linux-gnu-g++ ../receiver/build.sh --static --out /tmp/rx     # needs g++-aarch64-linux-gnu; gives /tmp/rx/native/zeeflow-receiver
../kernel/modbuild.sh cm4-nohz-dev ../driver /tmp/ko                      # gives /tmp/ko/zfrelease.ko; for I2S add ZFRELEASE_BACKEND=i2s
```

The result, in `out/`:

- `<board>-<version>.card.img`: the whole card, for the first time;
- `<board>-<version>.slot.vfat`: the live image alone, for an update.

**Both hold the board's private SSH key. Never publish them.**

A new board? Build first with only `--settings` and `--kernel`. That gives a card with the rescue system: network and SSH, no audio. Go on when it answers.

## Write the card, once

Find the card's name with `lsblk` before and after you plug it in, and **check it twice: this erases it.**

```sh
sudo dd if=out/cm4-holo-red-....card.img of=/dev/sdX bs=4M conv=fsync status=progress
```

Put it in, amplifier off, power on. After about half a minute: `./zf-update --settings ~/target.settings status`. With a fixed address or DHCP the board is at
`TARGET` of your settings; on trouble, a serial cable on pins 8 and 10 shows every message of a `dev` kernel.

## Update

```sh
./zf-update --settings ~/target.settings push out/<new>.slot.vfat              # write, try, check, keep
./zf-update --settings ~/target.settings push --no-commit out/<new>.slot.vfat  # stop before "keep": you have 5 minutes to listen
./zf-update --settings ~/target.settings commit out/<new>.slot.vfat            # keep it
./zf-update --settings ~/target.settings select 2 out/<old>.slot.vfat          # back to the last one, without writing
./zf-update --settings ~/target.settings rescue                                # the rescue system, once
```

```
partition 1   autoboot.txt + rescue system     written with the card, never by an update
partition 2   slot A, one live image           an update writes the slot that is neither running nor committed
partition 3   slot B, one live image
```

`autoboot.txt` names the **committed** slot; every normal start takes it. A new image is started once, by an argument to the reboot that the chip forgets. If it does
not answer, crashes, or is not committed in 300 s, the next start is the committed one again.

| Power goes | Then |
| --- | --- |
| while a slot is written | the committed slot starts; nothing points to the half-written one |
| during a trial | the committed slot starts |
| while `autoboot.txt` changes | the old or the new slot starts, or the rescue system: push again from there |

If a *committed* image stops working later, there is no automatic way out: put the card in a PC and change `boot_partition` in `autoboot.txt` to 1 or the other slot.

**The rules in the code, and why.** Keep them if you change it:

- Never write the running slot, the committed one, or partition 1: there is always something that starts.
- Read a slot back from the card, past the cache, and compare its sha256 before anything points to it.
- Restart nothing while music plays.
- Nothing writes the bootloader or its settings; `zf-update` refuses an image that carries such a file. A mistake there cannot be mended from the card.
- No watchdog. A timer in hardware can restart a board in the middle of a track. A hang costs one power cycle.
- SSH takes your key only, and both ends know each other's key. There are no passwords.

## Another board

Copy the folder nearest to yours, give it a name, set `BOARD` to it.

| Folder | Hardware | Output |
| --- | --- | --- |
| `cm4-holo-red` | Compute Module 4 on a carrier (Holo Audio Red) | USB DAC on the CM4's own port |
| `cm4-upstars-c19` | Compute Module 4 on a carrier (UpStars Audio C19) | I2S, the Pi makes the clock |
| `cm3-allo-usbridge` | Compute Module 3 or 3+ on a carrier (Allo USBridge) | USB DAC; the network is on USB too |

What to look at, in this order: `KERNEL` and `DTB` (which kernel, which device tree), `FIRMWARE` (Pi 4 family: `start4.elf fixup4.dat`; Pi 3 family: `start.elf fixup.dat`,
and `bootcode.bin` on partition 1), `config.txt` (LEDs, `otg_mode=1` for a CM4's USB), `OUTPUT`, then `TRY`.

`TRY` is how the firmware starts a partition once. `tryboot` worked on our CM4 boards. Our CM3+ ignored it, and `partition` worked there. Test it with the first
`push`: if the board comes back on the old image each time, use the other word and write the card again. A Pi 5 has not been tried.

## Test

```sh
test/test_nic.sh                 # the two network card tools against a model, seconds
test/test_update.sh              # zf-slot and zf-update against a simulated board: hangs, power cuts, refusals; 1 to 2 minutes
test/qemu.sh --settings FILE --kernel DIR --receiver FILE     # the real image on a simulated Pi, through a whole update; 5 to 15 minutes
```

Last run of this copy: `test_nic: 23 passed, 0 failed`, `test_update: 73 passed, 0 failed`, `qemu cm4-holo-red: 28 passed, 0 failed`,
`qemu cm3-allo-usbridge: 28 passed, 0 failed`. The kernels in it were our earlier builds from the same configuration. Two builds of one image were identical.

Not covered by any of them: the Raspberry Pi firmware, a real network card, a DAC. So the first start and the first `push` on your board are the real test.

## Left out

Our own boards add a rescue stage that every start passes through, a counter of failed starts, and a conversion of old cards without taking them out. They grew
with the history of those boards. This is the smallest form that keeps the promise above.

## Licence

MIT. An image also holds other people's programs: Linux and busybox (GPL-2.0), dropbear (MIT), glibc and GMP (LGPL), and Raspberry Pi's firmware, which may be passed
on with its `LICENCE.broadcom` and only for use on a Raspberry Pi. If you give an image away, offer the sources, and make it without your keys.

## Ask your LLM

> Read `target/image/README.md`, `boards/cm4-holo-red/` and `build.sh`. My board is a [Pi 4 Model B] with a [USB DAC]; here are `lsusb -t` and `/proc/interrupts` from its stock
> system. Make a board folder for it, say for every line whether you know it or assume it, and build the rescue-only card first.

> Read `rootfs/usr/bin/zf-slot` and `test/test_update.sh`. I want [a counter that starts the rescue system after three failed starts]. Add the test first, show that it fails,
> then change the script. Do not weaken any rule of the README.
