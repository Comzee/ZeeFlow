# Hosts on ARM

ARM processors are in phones, Raspberry Pis, Apple's Macs and some large servers. As a host an ARM board is small and needs little power. By the estimates below it carries short filters, room correction and bit-perfect play. For very long filters measure first, and for heavy DSD choose a PC.

`Status: written from documentation, not yet tried.` Our own boards are targets, not hosts. The RAM image below was booted by us in an emulator. Every "expected" is an estimate.

## What they can carry

| Machine | Cores that count | Expected, stereo |
| --- | --- | --- |
| Raspberry Pi 3, CM3+, Zero 2 | 4 × A53, slow memory | bit-perfect, light DSP. Its memory is slow; as a [target](../target/raspberry-pi.md) it computes nothing |
| Raspberry Pi 4, CM4 | 4 × A72 at 1.5 to 1.8 GHz | short filters to 705.6/768k, noise shaping |
| **Raspberry Pi 5, CM5** | 4 × A76 at 2.4 GHz | the same with much room; a million taps by FFT probably; plain DSD128, perhaps DSD256 with one core per channel |
| **RK3588 boards** (Rock 5, Orange Pi 5, …) | 4 × A76 at up to 2.4 GHz **and** 4 slow A55 | as Pi 5. Use only the A76 cores for DSP |
| **Ampere Altra** servers | 32 to 128 × Neoverse N1, a relative of the A76 | long filters easily. A single DSD modulator is no faster than on one core of about 3 GHz: many cores do not help there |
| **Apple silicon Mac** | few very fast cores | nearly everything, natively: [macos.md](macos.md). In a Linux VM: below |

Where the estimates come from: an A76 core has two vector units of 128 bits, so at most four 64-bit multiply-adds per clock: 9.6 billion per second at 2.4 GHz. Short filters
need 0.04 to 0.2 billion per channel ([sizing](sizing.md#work-per-second)). Long filters are limited by memory instead. One published run of the STREAM test on a Pi 5 shows
[7 to 8 GB/s](https://openbenchmarking.org/result/2404260-NE-2312204WL79&grw&export=html&sro&rro), about a third of what one core got on our desktop machine.

**Do not decide from this table. Measure:**

```sh
sudo apt install gcc
cc -O3 -mcpu=native -o bench bench.c -lm       # host/bench.c
taskset -c 3 ./bench                           # RK3588: first find the big cores, see below
```

## 64-bit numbers on ARM

- Use a **64-bit system** (`uname -m` says `aarch64`). The vector unit, called NEON or ASIMD, handles 64-bit floating point only there. On 32-bit ARM it does not, and it also rounds
  tiny numbers to zero.
- NEON holds two 64-bit numbers where a PC's AVX2 holds four. Per clock an A76 does half the work of a desktop core, and its clock is half as fast.
- **Do not "solve" that by going to 32-bit floats** for long filters: their FFT error is near −136 dB. For short filters with 24-bit output 32 bits can do, if you add dither at the end.
- Results can differ in the last bits between ARM and x86: compilers join multiply and add on ARM by default (`-ffp-contract=off` prevents it). That is a difference of rounding size, but it breaks a test that compares files bit for bit.
- FFT libraries with 64-bit NEON: [FFTW](https://www.fftw.org) (GPL licence; mind that if you publish your program). On a Mac: Apple's vDSP.

## Heat

A noise shaper needs one core at a high clock, for as long as the music plays. Small boards slow down when hot. All Raspberry Pis begin at 80 °C and slow down further at 85 °C;
a bare Pi 5 under full load gets there within minutes
([Raspberry Pi's measurements](https://www.raspberrypi.com/news/heating-and-cooling-raspberry-pi-5/)).

```sh
watch -n 2 'vcgencmd measure_temp; vcgencmd measure_clock arm; vcgencmd get_throttled'      # Raspberry Pi
watch -n 2 'cat /sys/class/thermal/thermal_zone*/temp'                                     # other boards, in 1/1000 °C
```

`throttled=0x0` is what you want to see after half an hour. Use a heat sink or a metal case. A fan is fine if the board is not in the listening room. The official power supply matters:
too little voltage also slows the board.

## Memory pages of 16 KB

A **page** is the piece in which memory is handed out: 4 KB on PCs. The Raspberry Pi 5's own kernel uses **16 KB**, for speed
([documentation](https://www.raspberrypi.com/documentation/computers/config_txt.html#kernel)). Macs use 16 KB too, some ARM servers 64 KB.

- Check with `getconf PAGESIZE`.
- Never write 4096 into a program; ask with `sysconf(_SC_PAGESIZE)`. Typical failures: `mmap` returns "invalid argument", or a ready-made program refuses to start.
- To test whether that is the cause, put `kernel=kernel8.img` into the Pi 5's `config.txt`: that is the 4 KB kernel. If the program then runs, rebuild it properly.
- Larger pages help long filters a little. Huge pages have other sizes on such a kernel, 2 MB and 32 MB
  ([table](https://docs.kernel.org/arch/arm64/hugetlbpage.html)).

## Raspberry Pi 5 as a host

1. Raspberry Pi OS Lite, 64 bit, wired network, cooling.
2. Install your program with the service file from [bare-metal.md](bare-metal.md#a-minimal-debian); it is the same Debian underneath.
3. Four cores: core 0 for the system, 1 and 2 for the two channels, 3 for the sender. Boot words go into the one line of `/boot/firmware/cmdline.txt`:
   [isolation](../docs/kernel/isolation-and-interrupts.md).
4. Play, watch heat and underruns.

If this Pi also drives the DAC, it is [host and target in one box](../docs/setups/host-target-one-box.md). Then do only light DSP on it, or compute the whole track first
([preload](../docs/concepts/ram-preload.md)).

## RK3588 boards

Two kinds of cores. A DSP thread on a small one is several times slower. Find the big ones and pin to them:

```sh
lscpu -e=CPU,MAXMHZ,MODELNAME        # the higher MAXMHZ are the A76, usually 4-7
taskset -c 4-7 ./your-host
```

Look at the software first: many boards come with the maker's old kernel. Prefer a system with a current mainline kernel, such as [Armbian](https://www.armbian.com) or Debian, and
check that *your* board is listed as supported. Overview of what mainline can do:
[Collabora](https://collabora.com/news-and-blog/news-and-events/rockchip-rk3588-upstream-support-progress-future-plans.html).

## Ampere and other ARM servers

Treat them as in [clean-vm.md](clean-vm.md) or [bare-metal.md](bare-metal.md); KVM, pinning and direct kernel boot work alike. Differences: no hyperthreads, so each CPU is a whole core; the
clock source is `arch_sys_counter`; the serial console is `ttyAMA0`; the processor type `host` works only with KVM.

## A Linux VM on an Apple Silicon Mac

Possible. macOS decides on which cores the VM runs, and we found no way to pin it; a native program avoids that layer ([macos.md](macos.md)). A VM serves for building and trying the Linux host.

- [UTM](https://mac.getutm.app) with an ARM Linux (not an x86 one: that would be emulated and slow).
- [vfkit](https://github.com/crc-org/vfkit/blob/main/doc/usage.md) starts from a kernel and an initramfs directly. The kernel must be **uncompressed**:
  [our build makes one](ram-image.md#linux-guests-on-apple-silicon). Its network is NAT: the VM can reach the target, but only the Mac itself can reach the VM.
- Use a target with a large buffer, and keep the Mac awake while it plays: `caffeinate -i`.

## The RAM image on ARM

```sh
cd host/ram-image
./build.sh aarch64 debug
./run-qemu.sh aarch64 debug      # on a PC it is emulated: slow, but it shows that it boots
```

This runs in ARM virtual machines under QEMU. A Raspberry Pi needs its own kernel and start files: use the recipe for the
[target](../target/raspberry-pi-ram-image.md) and put a host program in. `stick.sh` serves ARM machines that start by UEFI, which a Pi does not.

## What goes wrong

| Seen | Cause |
| --- | --- |
| Speed fine at first, half after ten minutes | heat |
| Speed changes from run to run on an RK3588 | the thread moves between big and small cores: pin it |
| `Exec format error` | program built for x86, or for 32 bit |
| Program from the internet crashes at the start on a Pi 5 | 16 KB pages |
| Far slower than the table | 32-bit system, or compiled without `-O3` |

## Ask your LLM

- "Read host/arm.md and host/sizing.md. Here is the output of bench.c on my board (paste) and its temperature after 30 minutes. Which filters and rates can it carry in stereo with a margin of two?"
- "Read host/arm.md. Check my code for assumptions that fail on ARM: page size 4096, x86 vector instructions, bit-exact comparisons with x86 output."
