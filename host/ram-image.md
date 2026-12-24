# A system that is two files and lives in RAM

At power-on the machine loads a kernel and one compressed archive into RAM and runs from there. No disk, no package manager, no log files, nothing
that wears out or can be left half written. To update it, replace two files; to go back, use the old two.

**You want it when** the host has one job and you like to know every program that runs. **You do not want it** as your first host: get the music playing
on a normal small Linux, then move over. It makes the system small and repeatable, and nothing runs that you did not put in.

| Way | Effort | You get | Updates |
| --- | --- | --- | --- |
| **Alpine Linux, diskless mode** | an hour | a real distribution in RAM, with packages and SSH | `apk upgrade`, `lbu commit` |
| **The small recipe below** | an afternoon | a kernel, one program with a shell in it, your program | two files |
| **Our way** | some weeks | your own kernel and start program, no shell at all | two files |

**Which folder?** [`ram-image/`](ram-image/), the small recipe, to begin with, or for a real PC or ARM: ready-made kernel, a shell script as init, no compiler.
[`vm-image/`](vm-image/README.md), our way, for a permanent host in a VM: own real-time kernel, no shell; you compile everything.

Words: the **initramfs** is the archive with the first file system; here it is also the only one. **`/init`** is the first program the kernel starts. If
it ends, the machine stops. A **static** program carries its own libraries and needs no other file.

## The small recipe

`Status: built by us, not measured. Booted in QEMU only: x86 (BIOS, UEFI from stick, disk and CD, network start) and ARM (emulated). Not yet on a real PC. Our
host program has started in it (x86, debug) and answered its control port; it has not played from there.`

Everything is in [`ram-image/`](ram-image/). It needs a Linux PC with `curl`, `cpio`, `gzip`; no root and no compiler. Kernel and tools come ready-made from
Alpine Linux 3.25.

```sh
cd host/ram-image
./build.sh x86_64 debug            # or: aarch64; production
./run-qemu.sh x86_64 debug         # boots it; needs qemu-system-x86
nc 127.0.0.1 18080                 # in a second terminal
```

The stand-in program answers with facts about the running system (here a production image; a debug one says `debug` and `writable`):

```
image       9e5900b63d17f14b production
kernel      7.3.11-0-virt x86_64
uptime      2.20 s
cpus        2
clock       kvm-clock
memory      466 MB, 425 MB free
disks       0
processes   3, this answer included (kernel threads not counted)
root        read-only
```

The kernel is 13.5 MB, the archive 1 MB. The start program was done 0.6 s after the kernel started.

| File | What it does |
| --- | --- |
| [`build.sh`](ram-image/build.sh) | downloads, checks, assembles, packs |
| [`inputs.lock`](ram-image/inputs.lock) | names and checksums of everything downloaded |
| [`init`](ram-image/init) | the first program, about 80 lines of shell |
| [`app/`](ram-image/app/) | **your part**: `start` is run and kept running. Now a stand-in |
| [`run-qemu.sh`](ram-image/run-qemu.sh) | tries an image in a VM without root |
| [`stick.sh`](ram-image/stick.sh), [`disk.sh`](ram-image/disk.sh) | files for a UEFI stick; a disk or CD image |

**Put your host program in**: make a directory with your static program, its config and an executable `start`:

```sh
#!/bin/busybox sh
exec /app/engine --config /app/engine.toml
```

then `APP=/path/to/dir ./build.sh x86_64 production`. The program must pin its own threads and set its own priorities
([how](../docs/kernel/realtime.md)). Making it static: Go with `CGO_ENABLED=0`; Rust with the target `x86_64-unknown-linux-musl`; C and C++ with `-static`.
Our `zeeflow-host` refuses musl: [build it static with glibc](engine/crates/zeeflow-host/README.md#build-and-run). With
the **musl** library `sched_setscheduler()` always fails: use `pthread_setschedparam()`, or your real-time thread silently is none.

A Python or Node program does not fit this recipe. Use Alpine diskless for it.

## What the start program must do

Ours and the example do the same, in this order. Each step may fail, and a failure must be **visible from outside**.

1. Mount `/proc`, `/sys` (read-only) and `/dev`.
2. In production: send all output to nowhere. In a debug image: to the console.
3. Read the address from the kernel command line.
4. Load the network driver, wait for the card, set address and route. No DHCP: a host with a fixed address has one thing less that can fail.
5. Allow a real-time thread to run without the usual 5 % pause (`sched_rt_runtime_us` = -1). Only right if that thread sleeps between its jobs.
6. Make the root file system read-only.
7. Start the program. If it ends, start it again at once. After five ends within a minute, restart the machine.

If step 3 or 4 fails, the machine waits a few seconds and restarts. So a wrong address shows as "restarts all the time, never answers", never as "looks fine, but
silent". The debug image says why on its console.

What ours does beyond the example: it is a single static program instead of a shell script, and it runs the host program as an **ordinary user** with only two rights,
real-time priority and large network buffers. Add that before you let anything else on your network talk to it.

## Configuration without a disk

| What | Where | Change it by |
| --- | --- | --- |
| This machine's identity: address, gateway | kernel command line, `zf.ip=192.168.1.50/24 zf.gw=192.168.1.1` | editing the VM's definition or the stick's menu entry |
| Everything else: targets, filters, limits, start volume | a config file **inside** the archive, kept in git | a new image |
| Queue, position, playlists | the player, never the host | |

So one image fits every machine, and each image says completely what it does. After a restart the host is stopped, at its start volume. That is on purpose.

## Pack it as a disk or CD image

`Status: built by us; x86 and ARM images booted in QEMU with UEFI. Not yet tried in Hyper-V, VMware, VirtualBox or UTM.`

Proxmox, libvirt and QEMU start the two files directly. Hyper-V, VMware, VirtualBox and TrueNAS need something that UEFI can start: a disk or CD with a small **boot loader**, here
systemd-boot, which reads both files into RAM.

```sh
./stick.sh out/x86_64-production stick r1 "quiet panic=-1 zf.ip=192.168.1.50/24 zf.gw=192.168.1.1"
./disk.sh stick host.iso                              # a CD: simplest, read-only.  Needs mtools and xorriso
./disk.sh stick disk.img                              # or a disk with room for several releases.  Needs mtools
qemu-img convert -O vhdx disk.img host.vhdx           # Hyper-V.  VMware: vmdk.  VirtualBox: vdi
```

For ARM use `out/aarch64-production`; the scripts then take the ARM loader. Switch **Secure Boot off**: nothing here is signed. The command line now sits in the image, in
`loader/entries/r1.conf`.

The other way is a **unified kernel image**: kernel, archive and command line in one `.efi` file, stored as `EFI/BOOT/BOOTX64.EFI`. One file to update and to sign, but no menu for
the way back. Not tried by us: `ukify build --linux=vmlinuz --initrd=initramfs.cpio.gz --cmdline="…" --output=BOOTX64.EFI`
([manual](https://www.freedesktop.org/software/systemd/man/latest/ukify.html)).

## Drivers for Hyper-V

`Status: written from documentation and the kernel's option list, not yet tried in Hyper-V.`

| Part | Kernel option | Alpine `virt`, x86 | Needed |
| --- | --- | --- | --- |
| VMBus, the channel to Windows that all others use | `CONFIG_HYPERV` | built in | yes |
| Network, `hv_netvsc` | `CONFIG_HYPERV_NET` | built in | yes |
| Clock and timer | `CONFIG_HYPERV_TIMER` | built in | yes |
| Disk, `hv_storvsc` | `CONFIG_HYPERV_STORAGE` | module, **not in our image** | no: the firmware reads the disk, Linux never does |
| Shutdown and time messages, `hv_utils` | `CONFIG_HYPERV_UTILS` | module, not in our image | no. Without it "Shut down" in Hyper-V does nothing: use "Turn off", nothing is lost |
| Memory balloon | `CONFIG_HYPERV_BALLOON` | module, not in our image | no: give the VM fixed memory |

So the example needs nothing extra. In a kernel of your own switch on the first three. In the VM the clock must read `tsc` or `hyperv_clocksource_tsc_page`; both are fast
([kernel documentation](https://docs.kernel.org/virt/hyperv/clocks.html)). Hyper-V has no HPET. Use a generation 2 VM.

## Linux guests on Apple silicon

`Status: the uncompressed kernel, its console and the ARM disk image booted in an emulated ARM machine (QEMU). Not yet tried on a Mac.`

Apple's Virtualization framework, and UTM and vfkit when they use it, want an **uncompressed** ARM kernel. Alpine's is packed. `./build.sh aarch64 production` therefore writes one more
file, `Image`, the same kernel unpacked (38 MB).

| Field in UTM or vfkit | Value |
| --- | --- |
| Kernel | `out/aarch64-production/Image` |
| RAM disk | `out/aarch64-production/initramfs.cpio.gz` |
| Boot arguments | `quiet panic=-1 zf.ip=…/24 zf.gw=…`; with the debug image also `console=hvc0` |

The address must fit the network the Mac gives the VM. Drivers: virtio over PCI and the console `hvc0` are built into this kernel; `virtio_net` is in the archive. For your own
kernel: `CONFIG_VIRTIO_PCI`, `CONFIG_VIRTIO_NET`, `CONFIG_VIRTIO_CONSOLE`. The clock is `arch_sys_counter`. If you start by UEFI instead, use the disk image from above and the packed kernel.

To unpack another distribution's kernel: `file vmlinuz` tells the kind. For plain gzip, `gzip -dc vmlinuz > Image`. For one that begins with `MZ` and `zimg`, see the last step of
[`build.sh`](ram-image/build.sh).

## Repeatable builds

You want to know, a year later, exactly what runs.

- **Pin the inputs.** `inputs.lock` holds a sha256 for each download; the build stops if one differs. Alpine deletes old package versions from its servers, so
  **keep the `dl/` directory**. To move to newer versions: change names and checksums, build, test.
- **Same inputs, same bytes.** Files are sorted, owned by root, with a fixed date. Two builds of the example gave identical archives.
- **Manifest and image id.** `manifest.txt` lists each file with its checksum. The id is made from that list and stored in the image. Let your program report it,
  then the running machine tells you which image it is.
- **Check the kernel's origin too.** The checksum proves that you got the same file as last time, not that the first one was genuine. For a kernel you build
  yourself, check the [signature](https://www.kernel.org/signature.html).

## Updates and the way back

1. Build. Keep the directory of the old release.
2. Copy both files to a **new** directory on the server, stick or web server. Check `SHA256SUMS` *there*.
3. Point the start entry at the new directory. Kernel and archive always change together.
4. Stop the music, restart, ask for the image id.
5. Not good? Point back to the old directory.

Never overwrite the running pair. How to point: [VM](clean-vm.md#7-update-and-way-back), [stick or network](bare-metal.md#updates-and-the-way-back).

## Logs and login: development only

| | Debug image | Production image |
| --- | --- | --- |
| Kernel and program messages | on the console | none |
| Shell | on the console, without a password | not started. The example still contains busybox, ours has none |
| File system | writable, `/tmp` | read-only |

Build both from the same sources and test with the debug one. If you want to look into a running production machine, let the program itself answer a
status request with its counters; it costs nothing while nobody asks. If you need a login over the network, put `dropbear` (a small SSH server) in the *debug* image,
with your public key and no passwords.

We ship production silent mainly to have fewer moving parts. Whether logging changes anything at the DAC's output is not measured.

## Alpine diskless

`Status: written from documentation, not yet tried.` Alpine normally runs from RAM already: boot its ISO (`virt` for a VM, `standard` for a PC), run `setup-alpine`,
answer `none` for the disk, and give a USB stick or small partition for the configuration. After every change:

```sh
lbu commit          # saves /etc and the package list to the stick
```

Without that, the change is gone at the next start. Files outside `/etc` need `lbu include <path>`. Kernel updates: `update-kernel /media/<stick>/boot/`.
Details: [Alpine wiki](https://wiki.alpinelinux.org/wiki/Diskless_Mode). Your own program goes into `/etc/local.d/` or gets an OpenRC service.

## The full version, as we built it

`Status: built and measured by us`, as a VM and, in a variant with a target's programs, on Raspberry Pi modules. The VM's code is in [`vm-image/`](vm-image/README.md).

- **Kernel** built up from *nothing*: `make allnoconfig` plus short lists of options, each with its reason. No modules, no disk support, no sound, no USB. 3.2 MB.
  How: [vm-image/kernel](vm-image/kernel/README.md).
- **Archive** of twelve entries: start program, host program, two config files, a release file, empty directories.
- **Checks in the build**: the host program must really be static; no unlisted file may be in the archive; two builds must be equal.
- **Checks after the build**: boot under QEMU, talk to it from outside, kill the program and see it return, start it with a wrong address, count the bytes on the console (zero).
- Under Proxmox it answers about 4 s after the start command.

For a board beside the DAC see the [target's RAM image](../target/raspberry-pi-ram-image.md).

## What goes wrong

| Seen | Cause |
| --- | --- |
| `Kernel panic - not syncing: No working init found` | `/init` not executable, not static, or its first line names a missing program |
| Restarts every few seconds | no valid `zf.ip=`, or no driver for the network card: `NICS="name" ./build.sh …`; boot the debug image |
| Realtek network card not found, although `r8169` is loaded | the `realtek` module must be loaded before it; the `lts` image does that |
| `checksum mismatch` | another version or a damaged download: delete the file in `dl/`, look at `inputs.lock` |
| Out of memory at the start | archive and unpacked files exist side by side for a moment: allow twice the unpacked size |
| Files gone after a restart | as designed |

## Ask your LLM

- "Read host/ram-image.md and everything in host/ram-image/. Package my program (path, language) as `app/`, build the debug image and test it in QEMU: the address,
  the port, and that it comes back after a kill."
- "Read host/ram-image/init and host/vm-image/init/src/main.rs, which does the same steps in Rust and runs the program as an ordinary user. Bring that part, the user and
  its two rights, into my ram-image. Keep the failure behaviour."
