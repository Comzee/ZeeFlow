# The VM's kernel

`Status: built and measured by us` (Linux 6.18.66 with `PREEMPT_RT`, 3.2 MB, 0.14 to 0.3 s from its start to the first program).
Two differences to the kernel we ran: its name in `uname`, and IPv6, IP multicast and raw packets, which ours still had. This exact set
makes 3.0 MB; built from this folder, `production` and `debug` passed every check below in QEMU. It has not played music yet.

A kernel for one job: a KVM guest without a disk that runs one program from RAM. Everything is built in; there are no modules, no
disk, sound, USB or graphics drivers, no IPv6, no EFI. It is built **up** from nothing (`make allnoconfig`), so an option is on only because a
line in [`fragments/`](fragments/) asks for it, and each line has its reason above it.

## Build

```sh
sudo apt install build-essential flex bison bc libelf-dev xz-utils curl gnupg        # Debian, Ubuntu
./build.sh                  # production and debug, in /var/tmp/zeeflow-vm/kernel/out. No root. A few minutes each
sudo apt install qemu-system-x86 busybox-static zstd cpio file                       # for the check
./check.sh                  # boots them in QEMU and looks from inside
```

`build.sh` downloads 206 MB once, from kernel.org, github.com and ftp.gnu.org, and checks each file against [`kernel.version`](kernel.version), the kernel also against
its developer's signature ([`keys/`](keys/)). Compiler and compressors are pinned too, so the same input gives the same bytes on any PC; `./build.sh --repro`
builds twice and compares.

| Variant | What | For |
| --- | --- | --- |
| `production` | real-time, silent: it cannot print a message | daily use |
| `debug` | the same with messages on the serial port, tracing tools, symbols | finding out why it does not start |
| `nort`, `nomit` | production without `PREEMPT_RT`; without the processor's security mitigations | measuring what those two cost |

## Newer version, other options

**Move to the newest longterm release first**: the pinned one is what we ran, not the safest today. Change version, sha256 and date in
`kernel.version` (its header says where to read them), then build and check.

To change an option, edit a fragment. `genconfig.sh` stops when an option does not exist, is set twice, or did not arrive in the result because
something it depends on is missing. A silent loss is the usual trap of kernel configs. `./check.sh --config` runs only that, for all four variants and with planted
mistakes, in about a minute.

| Fragment | Holds |
| --- | --- |
| `10-base` | 64-bit, up to 16 CPUs, ACPI; the system calls that `allnoconfig` removes and every program needs |
| `20-kvm-guest` | the cheap clock (kvm-clock), stolen time, short polling before a halt |
| `30-virtio`, `40-net` | network card, console and random numbers from the VM; IPv4 and TCP |
| `50-timing` | full preemption, exact timers, 1000 Hz |
| `60-boot` | initramfs with zstd only; one serial port |
| `70-hardening`, `opt-mitigations` | what `allnoconfig` would leave out of the usual protection |
| `opt-preempt-rt` | real-time |
| `variant-*` | silent, or talkative |

## Boot words

| Word | Why |
| --- | --- |
| `console=ttynull quiet loglevel=0` | production: the console leads nowhere |
| `console=ttyS0,115200` | debug: messages and shell on the serial port |
| `panic=-1` | restart at once after a panic |
| `zf.ip=192.168.1.50/24 zf.gw=192.168.1.1` | read by our init, not by the kernel. Also `zf.if=eth0`, `zf.hostname=name` |

**Not used: `isolcpus=`, `nohz_full=`, `rcu_nocbs=` inside the VM.** The kernel can do it and `check.sh` proves it, but a thread that sleeps and wakes was
[later with them than without](../../clean-vm.md#what-matters-in-order). They belong on the physical machine.

To measure with: `idle=poll` (never halts: best wake-up, each virtual CPU then keeps a physical one fully busy), `cpuidle_haltpoll.force=1` (the middle way),
`clocksource=hpet` (to see how bad it is), `hugepages=<n>`.

## What an initramfs for it must know

- Compressed with **zstd**; no other method is in the kernel.
- `/init` must mount `/dev` itself (`devtmpfs`).
- On production, what a program writes to the console is gone. On both, the network card is `eth0`.
- BIOS start (SeaBIOS), not UEFI. Machine type i440fx or q35.
- No power button: stop the VM hard. Nothing is ever written, so nothing is lost.

## Checks

`check.sh` boots each built variant and asks about 30 things from inside: clock, network both ways, real-time thread, isolation words, no disk, no
modules, open processor vulnerabilities, and for production **zero bytes on the serial port**. `--selftest` plants mistakes and requires that the checks notice.

Run by us for this repo: `--config` (four configs complete); `build.sh` and then `check.sh` for `production` and `debug`: all checks passed; 10 of the 11 planted
mistakes of `--selftest`, all caught. Not run: the `nort` and `nomit` builds, and the last planted mistake, which builds a kernel.

## Ask your LLM

- "Read host/vm-image/kernel/README.md and kernel.version. Find the newest 6.18 longterm release and its sha256 on kernel.org, change the pin, build production and
  debug, and run check.sh. Show me the last line of each."
- "Read host/vm-image/kernel/fragments. My VM also needs (a virtio disk / IPv6 / more than 16 CPUs). Add a fragment for it with the reason above each line, and make
  `check.sh --config` pass."
