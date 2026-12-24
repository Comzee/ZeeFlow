# Low-latency and real-time kernels

**What it is.** *Preemption* means taking the processor core away from whatever runs, because something more urgent is ready.
The kernel types differ in how often that is possible. A *real-time* kernel makes nearly all of the kernel interruptible and
gives you priorities that are kept, so the longest wait has a bound.

**When you want it.** When your buffer is short compared with the longest delay your machine can produce. When it is long,
you do not need it.

## Do you need it? Compare two numbers

1. **The time in your buffer.** Samples waiting, divided by the sample rate:

   | Buffer | At | Time |
   | ---: | ---: | ---: |
   | 64 samples | 48 kHz | 1.3 ms |
   | 1,024 | 192 kHz | 5.3 ms |
   | 1,920 | 768 kHz | 2.5 ms |
   | 7,680 | 768 kHz | 10 ms |
   | 153,600 | 768 kHz | 200 ms |

2. **The longest delay before your audio thread runs.** Measure it (below). It depends on hardware, drivers and load far more
   than on the brand of kernel.

| Buffer | Kernel (rules of thumb, not limits) | Why |
| --- | --- | --- |
| under about 3 ms | real-time, `SCHED_FIFO`, an isolated core | one long section in a driver is enough for a gap |
| 3 to 20 ms | full preemption, `SCHED_FIFO` | the usual studio case |
| 20 ms or more | stock, `SCHED_FIFO` for the output thread | only a badly starved thread is late |
| 100 ms or more, or [the whole track in RAM](../concepts/ram-preload.md) | stock | nothing left to win in timing |

**When real-time only adds work.** It turns interrupt handlers and spinning locks into threads and sleeping locks. That
means *more* switches between tasks, and slightly less throughput. With [timed release](../../target/timed-release.md) the
kernel wakes ten times a second and the USB controller does the exact timing in hardware from memory: a wake-up 20 µs late
against 200 ms of queue changes nothing that leaves the box. We built real-time kernels for our targets and ship the
standard ones; we never measured the two against each other on the music path, so we claim no difference in either direction.

## The models

| Option | Name | A waking real-time thread gets the core | Boot word (needs `CONFIG_PREEMPT_DYNAMIC=y`) |
| --- | --- | --- | --- |
| `PREEMPT_NONE` | server | when the kernel finishes its current job | `preempt=none` |
| `PREEMPT_VOLUNTARY` | desktop (older) | at marked points in kernel code | `preempt=voluntary` |
| `PREEMPT_LAZY` | since 6.13 | at once, like full. Only *ordinary* tasks are given until the next tick to finish | `preempt=lazy` |
| `PREEMPT` | full, "low-latency" | almost anywhere, except inside locks and interrupt handlers | `preempt=full` |
| `PREEMPT_RT` | real-time | almost anywhere, also inside most locks and handlers | none: it is another kernel |

- `PREEMPT_RT` is **in the normal kernel since 6.12**, for x86-64, arm64 and RISC-V (later others). No patch is needed; the option appears
  once `CONFIG_EXPERT=y` is set. It sits on top of a model: full or lazy.
- On processors that have the lazy model, current kernels no longer offer "none" and "voluntary" when you build.
- See what runs: `uname -v` shows `PREEMPT_RT`, `PREEMPT_DYNAMIC` or `PREEMPT`.

## Get one without building

| System | Low-latency | Real-time |
| --- | --- | --- |
| Ubuntu 26.04 | `sudo apt install lowlatency-kernel`: adds `preempt=full rcu_nocbs=all` to the boot line, same kernel | `sudo apt install ubuntu-realtime` (no subscription since 26.04; before that, Ubuntu Pro). Raspberry Pi: `linux-raspi-realtime`, **never** the generic one |
| Debian 13 | add `preempt=full` | `sudo apt install linux-image-rt-amd64` (arm64: `linux-image-rt-arm64`) |
| Raspberry Pi OS (trixie) | already full preemption | `sudo apt install linux-image-rpi-v8-rt`, then [select it](build-arm.md#use-the-ready-real-time-kernel) |

`Status: written from documentation, not yet tried` (package names and contents read from the archives in December 2026).

A boot word goes into `GRUB_CMDLINE_LINUX_DEFAULT` in `/etc/default/grub`, then `sudo update-grub` and reboot; on a Raspberry Pi
into the single line of `/boot/firmware/cmdline.txt`.

## Priorities

The kernel type is half of it. Without a real-time **policy** your audio thread is an ordinary program on any kernel.

| Policy | Rule | Use |
| --- | --- | --- |
| `SCHED_OTHER` | everybody gets a fair share | everything that is not audio |
| `SCHED_FIFO`, priority 1 to 99 | runs until it sleeps or something higher wakes | the output thread; DSP threads below it |
| `SCHED_RR` | the same, but equals take turns | what rtkit hands out |
| `SCHED_DEADLINE` | "give me 2 ms in every 5 ms"; the kernel admits it only if it fits | tempting for DSP blocks, but it cannot be pinned to a core without its own cpuset, and it is paused when it overruns. We have not used it |

A ladder to start from:

| Priority | Who |
| ---: | --- |
| 50 | interrupt threads (the default on a real-time kernel and with `threadirqs`) |
| 60 to 70 | the output thread, **if** it does not wait for an interrupt on the same core |
| 40 | DSP workers that must keep up |
| 1 | the kernel's timer thread on real-time kernels |
| none | control, web, logging |

If the output waits for the network or USB interrupt, that interrupt's thread must rank **above** it:
`ps -eLo pid,cls,rtprio,psr,comm | grep irq/` shows them, `sudo chrt -f -p 75 <pid>` raises one. Do not use 99: kernel threads that keep the
machine alive live there.

**Give your service the right.** As a systemd service:

```ini
[Service]
ExecStart=/usr/local/bin/audio-sender
CPUSchedulingPolicy=fifo
CPUSchedulingPriority=60
CPUAffinity=3
LimitMEMLOCK=infinity
LimitRTPRIO=95
```

That raises every thread of the program. To raise only the one that has a deadline, if you write the program yourself: leave out the two `CPUScheduling` lines and let the program raise only its output
thread (`pthread_setschedparam`), which `LimitRTPRIO` permits. Also call `mlockall(MCL_CURRENT | MCL_FUTURE)`: a page fetched from disk at the wrong moment is
a longer delay than any kernel model causes.

`Status: written from documentation, not yet tried` as a systemd unit; our programs set the same policy, core and memory lock themselves.

**On a desktop** there are two ways, and audio servers try both:

- **Limits**: `/etc/security/limits.d/audio.conf` with `@audio - rtprio 95` and `@audio - memlock unlimited`, then join the group and log in again. `ulimit -r` shows the result.
  PipeWire's own file uses a group named `pipewire`.
- **rtkit**, a small service that grants real-time priority to programs that ask, with a cap on how long they may hog a core. Fine
  for a desktop. Its authors advise limits instead for servers and embedded boxes.

## Two traps

**Priority inversion.** The output thread (60) waits for a lock held by a logging thread (0), which cannot run because a DSP thread (40) keeps the
core busy. The highest now waits for the middle one. Cures: do not share locks with slow threads (a ring buffer without locks is the usual
way), or use locks that lend priority: `PTHREAD_PRIO_INHERIT`. Inside a real-time kernel most locks do this by themselves.

**Real-time throttling.** A real-time thread in an endless loop would freeze its core. Before 6.12 the kernel stopped all real-time
threads for 50 ms of every second in which they had used 950 ms. Since 6.12 a "fair server" gives ordinary tasks 50 ms a second, and only if some are
waiting on that core. So:

- An audio thread that *sleeps* between blocks never meets either rule.
- A thread that *polls* in a loop must be alone on its core: nothing waiting, nothing stolen.
- Advice to set `kernel.sched_rt_runtime_us=-1` is from before 6.12. On newer kernels that setting governs only `SCHED_DEADLINE` admission
  (unless the kernel has `CONFIG_RT_GROUP_SCHED`).

**In a virtual machine** a priority inside the guest means nothing to the physical host. There the guest's virtual CPU is one more ordinary thread. Raise that
thread too: it took our late wake-ups from 2.1 % to 0.001 % ([figures](README.md#what-it-did-in-figures), [how](../../host/clean-vm.md)).

## Measure: cyclictest

`cyclictest` (package `rt-tests`) sleeps until an exact time, looks at the clock when it wakes and notes the difference. Run it as root on
the audio core, **with the machine under its normal load, music playing**:

```sh
sudo cyclictest -m -p 80 -t 1 -a 3 -i 1000 -D 10m -h 400 -q --default-system
```

| Part | Meaning |
| --- | --- |
| `-p 80` | `SCHED_FIFO` priority 80: the priority of the thread you are asking about |
| `-t 1 -a 3` | one thread, on core 3 |
| `-i 1000 -D 10m` | every 1,000 µs, for ten minutes |
| `-h 400 -q` | a table of how often each delay from 0 to 400 µs occurred, printed at the end |
| `--default-system` | leave power saving as it is. **Without it cyclictest switches deep sleep states off while it runs**, and shows a better machine than your music gets |

`Status: written from documentation, not yet tried`. For our own figures we used a small timer test of ours.

How to read it:

- **Only `Max` counts.** `Avg` tells you nothing about gaps. One late wake-up in a million is one click.
- **Compare it with your buffer**, not with other people's results. 300 µs uses up nearly all of 64 samples at 192 kHz (333 µs) and is invisible with 100 ms.
- **`Max` grows with time.** Test labs run hours under load. Ten minutes without a late wake-up cover only those ten minutes.
- For scale: Red Hat asks for [under 40 µs over 12 hours](https://docs.redhat.com/documentation/red_hat_enterprise_linux_for_real_time/10/deploy-verify_stress_test_host) on a tuned, modern x86 machine with a real-time kernel; Intel calls
  [under 300 µs good and under 100 µs great](https://eci.intel.com/docs/3.3/development/tutorials/enable-rt-vms.html) inside a virtual machine.

If `Max` is high, `rtla timerlat` names the cause: [verify.md](verify.md#find-the-cause-of-a-late-wake-up).

## What goes wrong

- **Real-time installed, still gaps.** The thread is not `SCHED_FIFO` (`ps -eLo cls,rtprio,comm`), or the delay is not the kernel's: USB hubs, power saving, firmware.
- **A long delay that no priority cures.** Some kernel code runs with interrupts off. On a CM3+ playing 192 kHz we lost 5 and 10 USB packets in two plays because the
  memory allocator returned pages in long batches, 110 to 124 µs with interrupts off. The cure was one setting,
  `vm.percpu_pagelist_high_fraction=1000`: no loss in the four measured plays after it. We did not try whether real-time would have cured it too.
- **A driver is missing after the switch.** Modules from outside the kernel must be rebuilt for the real-time kernel, and some refuse it.
- **Huge pages are gone.** *Transparent* huge pages do not exist on a real-time kernel; reserve explicit ones (`hugepages=`) if your DSP wants them.

Source: [theory](https://docs.kernel.org/core-api/real-time/theory.html), [differences](https://docs.kernel.org/core-api/real-time/differences.html), [`sched(7)`](https://man7.org/linux/man-pages/man7/sched.7.html).

## Ask your LLM

- "Read docs/kernel/realtime.md. My program is (path). List its threads, say which one must never be late, and show the smallest change that gives only that thread `SCHED_FIFO` and locks its memory."
- "Here is my cyclictest histogram and my buffer size: (paste). Is this machine good enough, and by what margin?"
