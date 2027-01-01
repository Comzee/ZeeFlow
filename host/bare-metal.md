# A small PC as the host

A dedicated x86 PC, somewhere in the house, that does nothing but compute music and send it to the target. You want it if you have no server, or if you want a machine where no other VM can take the processor.

It need not stand near the DAC. Put it where noise and heat do not matter; the network does the rest.

## Choose the hardware

| Your DSP | Take |
| --- | --- |
| Bit-perfect, short filters | any small x86 PC of the last ten years, also used; Intel N100 class |
| 705.6/768k with million-tap filters | N100 class should do (measure!); a desktop or mini PC with 4 cores and AVX2: 3 to 6 % of one modern desktop core in our measurement |
| DSD256 plain | a recent mini PC with fast single cores |
| DSD512 and more, look-ahead modulators | a recent desktop processor, cooled well enough to hold its clock under load |

Numbers behind this: [sizing.md](sizing.md). Memory: 4 to 8 GB. Network: **wired**, 1 Gbit, Intel or Realtek. Disk: any, or none.

**Fanless?** Right for a box in the living room, at 6 to 15 W. A small passive case slows the processor down when it gets hot, so run your DSP for half an hour and
measure *then*. In a cupboard, where a fan is not heard, a slow large one keeps the speed up. Being fanless changes nothing about the samples.

## Choose the system

| Way | Take it when | Status |
| --- | --- | --- |
| **A. Minimal Debian or Ubuntu Server on a disk** | your first host; easy to update and repair | written from documentation, not yet tried |
| **B. RAM image from a USB stick** | the box has one job and you want it to be unbreakable | built by us, not measured; booted in QEMU with UEFI, not on a real PC |
| **C. RAM image over the network (PXE)** | you have a server that is always on, and several boxes | the same; booted in QEMU with BIOS |

## BIOS settings

Names differ by maker. For the reasons behind the general ones see the [target's list](../target/x86.md#bios-settings).

| Setting | Host | Why |
| --- | --- | --- |
| Restore after power loss | on | it comes back by itself |
| Secure Boot | off for B and C | your files are not signed |
| Hyper-Threading | off, if four real cores remain | a neighbour on the same core slows your DSP |
| Turbo | on | the DSP needs speed. Off if the box gets hot or loud and is fast enough without |
| Deep C-states | leave on; try off only if you count late wake-ups | off costs power all day |
| CPU power limit | as delivered, or lower for less heat | measure the speed afterwards |
| Sound, Wi-Fi, Bluetooth, serial port, card reader | off | fewer drivers and interrupts |
| VT-d | off, unless you run VMs | not needed |

## A. Minimal Debian

`Status: written from documentation, not yet tried on bare metal. The split of cores is the one our VM uses.`

1. Install [Debian](https://www.debian.org/distrib/netinst) from the *netinst* image. In the software selection take only *SSH server* and *standard system utilities*, no
   desktop. Give it a fixed address in your router.
2. Remove what would work at odd hours. Do updates by hand, when no music plays:

   ```sh
   sudo systemctl disable --now apt-daily.timer apt-daily-upgrade.timer man-db.timer fstrim.timer
   sudo swapoff -a                                  # and delete the swap line in /etc/fstab
   ```

   Run `sudo fstrim -av` by hand now and then if you have an SSD.
3. Create a user and a service for your host program, `/etc/systemd/system/zeeflow-host.service`:

   ```ini
   [Unit]
   Description=ZeeFlow host
   Wants=network-online.target
   After=network-online.target

   [Service]
   ExecStart=/opt/zeeflow/zeeflow-host --config /etc/zeeflow/host.toml
   User=zeeflow
   Restart=always
   # the right to use real-time priority and to lock memory, and nothing else
   AmbientCapabilities=CAP_SYS_NICE
   CapabilityBoundingSet=CAP_SYS_NICE
   LimitRTPRIO=99
   LimitMEMLOCK=infinity
   NoNewPrivileges=yes
   ProtectSystem=strict
   # the one folder it may write to: /var/lib/zeeflow
   StateDirectory=zeeflow

   [Install]
   WantedBy=multi-user.target
   ```

   For [our host program](engine/crates/zeeflow-host/README.md) put `state_file = "/var/lib/zeeflow/state.json"` under `[host]` in `host.toml`. Beside the config, its
   default place, this service may not write, and a filter chosen in the player would be forgotten at the next start. The second line below allows the
   [2 MiB send buffer](../protocol/zeeflow-v1.md#socket-options-and-pacing) and repairs a [lost last packet](../docs/research/protocols/buffering.md#why-a-repair-takes-about-200-ms-and-what-could-shorten-it)
   after 40 ms, not 200 (Linux has the setting since 6.11).

   ```sh
   sudo useradd --system --no-create-home zeeflow
   printf '%s\n' 'net.core.wmem_max = 2097152' 'net.ipv4.tcp_rto_min_us = 40000' | sudo tee /etc/sysctl.d/90-zeeflow.conf && sudo sysctl --system
   sudo systemctl daemon-reload && sudo systemctl enable --now zeeflow-host
   ```
4. **Play an album or two and use the network as usual.** If the underrun counters stay at zero you are done.
5. If not: give the DSP and the sender cores of their own with boot words. Ready example for four cores:
   [isolation and interrupts](../docs/kernel/isolation-and-interrupts.md#example-2-a-four-core-host-bare-metal). On a PC with P- and E-cores, put DSP and sender on
   P-cores and everything else on E-cores; `lscpu -e` shows which is which.

A real-time kernel is seldom needed with a target that buffers 0.3 s: [when it is](../docs/kernel/realtime.md).

## B. RAM image from a USB stick

The stick holds two or more releases and a small menu. The PC reads one into RAM at start. Then you may pull the stick out.

```sh
cd host/ram-image
FLAVOR=lts OUT=$PWD/out/pc ./build.sh x86_64 production
./stick.sh out/pc stick r1 "quiet panic=-1 zf.ip=192.168.1.50/24 zf.gw=192.168.1.1"
```

`FLAVOR=lts` takes Alpine's kernel for real hardware, with drivers for common Intel, Realtek and Aquantia network cards. For another card: `NICS="module names"`. On a
running Linux, `ls -l /sys/class/net/*/device/driver` shows which one you need. What this image holds and how to put your program in:
[ram-image.md](ram-image.md).

Now copy the *contents* of `stick/` to an empty USB stick with one FAT32 partition, as you would copy photos. That is all UEFI needs. Or make a disk image and write it, which
**erases the stick**:

```sh
./disk.sh stick disk.img                              # needs mtools
lsblk -o NAME,SIZE,MODEL,TRAN                         # find the stick; check twice
sudo dd if=disk.img of=/dev/sdX bs=4M conv=fsync status=progress
```

For the first start on a new PC build the `debug` variant and add `console=tty0` to the command line: then it shows messages and a shell on the screen,
and a USB keyboard works (tried in QEMU). **The debug shell has no password.**

## C. RAM image over the network

The PC has no storage at all. Its firmware asks the network for a start program; [iPXE](https://ipxe.org) then fetches the two files by HTTP.

1. Put the release on any web server in the house: `http://192.168.1.10/zeeflow/r1/`, with `vmlinuz` and `initramfs.cpio.gz`.
2. Beside it, `boot.ipxe`:

   ```
   #!ipxe
   dhcp
   set base http://192.168.1.10/zeeflow/r1
   kernel ${base}/vmlinuz initrd=initramfs.cpio.gz quiet panic=-1 zf.ip=192.168.1.50/24 zf.gw=192.168.1.1
   initrd ${base}/initramfs.cpio.gz
   boot
   ```

   The word `initrd=initramfs.cpio.gz` is needed for UEFI machines.
3. Bring iPXE to the PC. Simplest: an iPXE stick ([download](https://ipxe.org/download)), then type `dhcp` and `chain http://192.168.1.10/boot.ipxe`. Without any stick: let
   your router's DHCP name an iPXE file on a TFTP server ([how](https://ipxe.org/howto/chainloading)).

The host then starts only while that web server runs. And whoever controls your network controls what your host runs, since nothing is signed. The stick has neither dependence.

## Updates and the way back

| Way | Update | Way back |
| --- | --- | --- |
| A | `sudo apt update && sudo apt upgrade`, by hand. Your program: new file beside the old one, then switch a link | the menu offers the previous kernel (*Advanced options*); switch the link back |
| B | `./stick.sh out/pc stick r2 "…"` adds the new release, makes it the default and **keeps the old one**. Copy to the stick, start | hold a key at start, choose `r1` in the menu (it waits 3 s) |
| C | put `r2` beside `r1`, change `set base` in `boot.ipxe` | change it back |

Keep a second stick with a release that works. It costs one USB stick and brings the host back after a bad update or a dead stick.

## Check

| Check | Pass |
| --- | --- |
| `cat /sys/devices/system/clocksource/clocksource0/current_clocksource` | `tsc`. If it says `hpet`, the BIOS or the board has a problem: every reading of the clock is then slow |
| [`bench.c`](sizing.md#measure-your-own-machine), cold and after 30 minutes of load | nearly the same |
| [`noise.sh`](../docs/kernel/noise.sh) during a play | few interrupts on the sender's core |
| Underrun counters after an album | zero on host and target |
| Pull the power plug, plug it in again | it answers the player again within a minute, without your help: stopped, at its start volume |

## What goes wrong

| Seen | Cause |
| --- | --- |
| PC does not start from the stick | Secure Boot is on; or the stick is not FAT32; or `EFI/BOOT/BOOTX64.EFI` lies in a subdirectory |
| Starts, but never answers | network driver missing: try the debug variant. Or a second network port was found first: use the other socket |
| Fine at first, gaps after an hour | heat |
| Gaps at the same time every day | a timer: `systemctl list-timers` |
| `Operation not permitted` for real-time priority | the service lacks `CAP_SYS_NICE` or `LimitRTPRIO` |

## Ask your LLM

- "Read host/bare-metal.md. My PC is (model, processor, network card). Write the exact steps for way A, including the boot words for my cores from this `lscpu -e` output: (paste)."
- "Read host/bare-metal.md and host/ram-image/. Prepare a stick for my PC with network card (name) and address (address). Test the stick in QEMU with UEFI first."
