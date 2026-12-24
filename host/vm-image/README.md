# The host as a VM of two files

`Status: built and measured by us` as our own host, on Proxmox VE 9.2. The code was renamed for this repo; under its new names it has booted
in QEMU, with the stand-in program and with `zeeflow-host`, and not yet on Proxmox.

A virtual machine for one program, `zeeflow-host`: a kernel and an initramfs, no disk, no shell, nothing writable. PID 1 is a small Rust program of our own. The host program runs
as an ordinary user with two rights only: real-time priority and large network buffers.

**Which one to take?** This one for a permanent host in a VM: own kernel, real-time, no shell; you compile everything.
[`ram-image/`](../ram-image.md) to begin with, or for a real PC or ARM: ready-made Alpine kernel, a shell script as init, no compiler needed.

| Path | What |
| --- | --- |
| [`kernel/`](kernel/README.md) | the kernel: options with reasons, build, checks |
| `init/` | PID 1: mounts, network address, starts the program and keeps it running |
| `build.sh`, `inputs.lock` | builds the initramfs, production and debug, from pinned inputs |
| `mkimage.py`, `elfcheck.py` | writes the archive byte for byte the same each time; refuses a program that is not static |
| `config/image.conf` | settings of the init: user id, restart rule |
| `vm/` | the VM's definition: `proxmox.py` with `vm.conf`, and `libvirt.xml` |
| `standin/`, `test/` | a program that plays nothing and reports what it sees; the boot tests |

## Try it (no sender, no DAC, no server)

Needs a Linux PC with `/dev/kvm`, [rustup](https://rustup.rs) and the packages in [kernel/README.md](kernel/README.md#build).

```sh
kernel/build.sh                          # once
./build.sh --standin
W=/var/tmp/zeeflow-vm
qemu-system-x86_64 -enable-kvm -cpu host -smp 4 -m 1G -nodefaults -display none -serial mon:stdio \
  -kernel $W/kernel/out/debug/bzImage -initrd $W/image/out/initramfs-debug.cpio.zst \
  -append 'console=ttyS0,115200 panic=-1 zf.ip=10.0.2.15/24 zf.gw=10.0.2.2' \
  -netdev user,id=n0,restrict=on,hostfwd=tcp:127.0.0.1:18800-10.0.2.15:18800 -device virtio-net-pci,netdev=n0
curl http://127.0.0.1:18800/v1/info      # in a second terminal. Ctrl-A x ends QEMU
```

## Build the real one

```sh
cp ../engine/crates/zeeflow-host/vm.example.toml config/host.toml
openssl rand -hex 16                     # the token: put it in config/host.toml, with your player's and your target's address
./build.sh                               # builds ../sender and ../engine too
cat /var/tmp/zeeflow-vm/image/out/build-info.txt
```

The config is part of the image, its token too, so keep the image to yourself. The VM's address is not in it: that comes from the definition. Nothing in the VM can be written, so filters chosen from the
player last until the next start: put the ones you keep in `config/host.toml`. One image fits every VM, and the **image id** (in `build-info.txt`, and in
the VM as `/etc/zeeflow-vm/release`) says exactly what runs. Another program: `./build.sh --program FILE --config FILE`, one static x86-64 file.

## Give it to the VM

A release is a directory with both files. They belong together and never change afterwards.

```sh
W=/var/tmp/zeeflow-vm; mkdir r1
cp $W/kernel/out/bzImage $W/image/out/initramfs.cpio.zst r1/ && (cd r1 && sha256sum * > SHA256SUMS)
ssh root@192.168.1.5 mkdir -p /var/lib/zeeflow && scp -r r1 root@192.168.1.5:/var/lib/zeeflow/
```

**Proxmox.** Copy [`vm/vm.conf`](vm/vm.conf) and change it; the processors are explained in [clean-vm.md](../clean-vm.md#3-choose-the-processors). Then:

```sh
scp ../pin-vm.sh root@192.168.1.5:/usr/local/sbin/
ssh root@192.168.1.5 pvesm set local --content iso,vztmpl,backup,snippets    # what your storage allows now, plus snippets
vm/proxmox.py create my-vm.conf > create.sh      # prints commands, runs nothing. Read them
ssh root@192.168.1.5 sh < create.sh
ssh root@192.168.1.5 qm start 150
```

**libvirt, unRAID.** [`vm/libvirt.xml`](vm/libvirt.xml), `Status: written from documentation, not yet tried` (it passes libvirt 12's schema).

## Update, and the way back

1. Copy the new pair into a **new** directory, `r2`. Leave `r1` alone.
2. In `my-vm.conf`: `release = /var/lib/zeeflow/r2`. Then `vm/proxmox.py set my-vm.conf > set.sh` and `ssh root@192.168.1.5 sh < set.sh`. It checks the
   checksums on the server first.
3. Stop the music, then `qm stop 150 && qm start 150`. A restart from *inside* the VM starts the old files again: QEMU keeps what it read.
4. Not good? The same with `r1`. Delete old directories by hand, never the one before the present.

libvirt: change the directory in the XML, `virsh define`, `virsh destroy`, `virsh start`.

## What the init does

It mounts `/proc`, `/sys`, `/dev`; reads the address; sets up the card (IPv4, no DHCP); makes everything read-only; starts the program. **Each step must succeed.** If one fails,
the VM waits two seconds and restarts, so a wrong address shows as a VM that keeps restarting, never as one that looks fine and is silent. The debug image says why on
`qm terminal 150`.

If the program ends, it is started again at once. Five ends within a minute restart the VM.

What it expects of a program: one static file; started as `/host/zeeflow-host --config /etc/zeeflow/host.toml` with `ZEEFLOW_VM_VARIANT=production` or `debug`; it pins its own threads and sets
their priorities; it writes no files.

`rt_throttle=off` in `image.conf` removes Linux's safety pause for real-time threads *in the VM*. Right for a sender that sleeps between its jobs. Put it on for a program you do not trust: a real-time
thread that never sleeps then still leaves 5 % to the rest.

## Test

```sh
test/run-tests.sh                 # with the stand-in: builds twice and compares, checks the build, boots the images. About 3 minutes
test/run-tests.sh --host /var/tmp/zeeflow-vm/image/out      # also boots your real image. It reaches no target, so it cannot play
python3 -I vm/test_proxmox.py     # the definition: placement rules, the printed commands with a fake qm
```

Last run, 4 virtual CPUs, on a machine that is itself a VM: 88 of 88 boot checks, `zeeflow-host` included, 25 of 25 build checks, 6 of 6 definition tests. With the stand-in the port
answered 0.55 s after QEMU's start, 0.13 s after the program was killed, 0.31 s after a restart of the VM; its image is 275 kB and boots with 128 MB. Both
kernels were built from [`kernel/`](kernel/README.md).

## What goes wrong

| Seen | Cause |
| --- | --- |
| VM restarts every few seconds | wrong or missing `zf.ip=`, or the program refuses its config: boot the debug pair |
| `no config …/config/host.toml` | make it, see above |
| `rustc is …, inputs.lock pins …` | a compiler set by hand overrides `rust-toolchain.toml`: `unset RUSTUP_TOOLCHAIN` |
| `the program must be one static …` | it needs shared libraries: link it with `-static`, or Rust with `-C target-feature=+crt-static` |
| Hook script fails at the start | `pin-vm.sh` is missing, or the VM has another number of CPUs than the list |

## Ask your LLM

- "Read host/vm-image/README.md, vm/vm.conf and host/clean-vm.md. This is my Proxmox server's `lscpu -e` and `qm list` (paste). Write my-vm.conf, print the commands with proxmox.py, and
  explain each before I run it."
- "Read host/vm-image. Build it with `--standin`, boot it in QEMU and run test/run-tests.sh. Then put my own program (path) in it and make the debug image say why it does not start."
