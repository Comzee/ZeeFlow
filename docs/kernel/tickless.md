# The timer tick, and running without it

**What it is.** The kernel interrupts each busy core at a fixed rate, 250 or 1000 times a second, to keep the time, to count
how long programs have run and to decide whether another one should have a turn. This is the *tick*. A *tickless* kernel
leaves it out where it is not needed.

**When you want to touch it.** You run a core that computes for long stretches (upsampling) and want it left alone, or you
count interrupts on the core that feeds the DAC and the tick is the largest number left. In every other case the default
is right.

## The three modes

| Mode | Kernel option | Boot words | The tick runs |
| --- | --- | --- | --- |
| Periodic | `CONFIG_HZ_PERIODIC=y` (or `nohz=off`) | none | always, on every core |
| Tickless when idle | `CONFIG_NO_HZ_IDLE=y` | none | only on a core that is running something |
| Full tickless | `CONFIG_NO_HZ_FULL=y` | `nohz_full=<cores>` | not on a listed core while it runs exactly **one** task |

The three exclude each other. Without the `nohz_full=` word, a `NO_HZ_FULL` kernel behaves like tickless idle, so you can
build it in and decide at boot.

**You probably have it already.** Read from the distributions' own kernel packages:

| Kernel | Tick rate | Full tickless built in | Preemption |
| --- | ---: | --- | --- |
| Ubuntu 26.04 generic (7.0) | 1000 | yes | lazy; `preempt=` changes it at boot |
| Debian 13 amd64 (6.12) | 250 | yes | voluntary; `preempt=` changes it at boot |
| Raspberry Pi OS (6.18, `rpi-v8` and `rpi-v8-rt`) | 250 | **no**, tickless idle | full, or real-time |

Check yours: `grep -E 'CONFIG_(NO_HZ|HZ)' /boot/config-$(uname -r)`

## Which one

| The core | Use |
| --- | --- |
| Computes without pause for seconds: a DSP worker | full tickless |
| Sleeps, wakes, does a little, sleeps: an output thread, a refill every 100 ms, a packet sender | tickless idle. While it sleeps there is no tick anyway |
| Housekeeping: interrupts, network, everything else | tickless idle, and remember that `nohz_full` anywhere gives **this** core a permanent tick |
| Wakes every 100 µs or faster on a real-time kernel | the kernel's own guide advises [avoiding tickless modes](https://docs.kernel.org/core-api/real-time/kernel-configuration.html) |

## What full tickless costs

- **One core must keep the time.** As soon as any core is listed in `nohz_full=`, one other core ticks without ever stopping,
  even when the whole machine is idle. On a two-core target that is the core with the network and USB interrupts.
- **Every entry into the kernel becomes dearer** (a system call, an interrupt), because the kernel must note each crossing.
  It suits a program that stays in its own code, not one that calls the kernel all the time.
- **It only works for one runnable task per core.** A second one brings the tick back.
- **In a virtual machine** the guest's kernel controls only the guest's tick. The physical host still interrupts the core
  underneath. In our runs adding `isolcpus`, `nohz_full` and `rcu_nocbs` in the guest made a sleeping output thread **late
  more often** (42 against 4 late wake-ups, 73 against 10; the isolated runs partly had the busier host, and we did not
  trace the cause). Do it on the physical host.

## Figures

**On a target we have no figure of our own** that compares `nohz_full` with tickless idle. We ship without it because of what the
[kernel's documentation](https://docs.kernel.org/timers/no_hz.html) says:

- at least one other core must keep its tick for time-keeping, and on a two-core target that is the core beside the audio core, on the same chip;
- every entry into the kernel costs more;
- it helps a core that runs one task without pause. Our output core sleeps between refills, and an idle core has no tick on an
  ordinary kernel either.

What we have counted is the result without it: 45 timer interrupts a second on the audio core and 72 on the other one (Compute Module 4,
[ZeeFlow](../../protocol/README.md), 705.6 kHz, 1000 Hz kernel). The refill needs only 10 of the 45; we have not traced the rest. If you want the audio core quieter still, try `nohz_full=1`, count **both** cores, and keep what you prefer.

**A core that computes without pause** is the case it is made for. In a test VM with one spinning task per core: 1,002 timer interrupts a
second on core 0, **0** on an isolated `nohz_full` core.

## What still interrupts a tickless core

| Source | What it is | What removes it |
| --- | --- | --- |
| **RCU callbacks** | RCU is how the kernel frees memory that others may still be reading: "clean this up once every core has moved on". The clean-up runs on the core that asked for it | `rcu_nocbs=<cores>` moves it to threads named `rcuop/N` and `rcuog/N`. `nohz_full=` includes this for its own cores |
| **Unbound timers** | Timers set by programs or drivers that may fire anywhere | `nohz_full` cores hand them to housekeeping cores (`kernel.timer_migration=1`, the default). A timer that code on the core sets for itself stays |
| **The leftover once-a-second tick** | Load figures still need an update a second for each tickless core. Current kernels run it from a **housekeeping** core as a work item (`sched_tick_remote`) | Nothing to do if work items stay off the audio core: `isolcpus=domain,...` does that, otherwise write the housekeeping mask to `/sys/devices/virtual/workqueue/cpumask` |
| **The clock watchdog** (x86) | Twice a second the kernel checks the processor's clock (TSC) against another, on every core. We measured exactly 2 a second on an isolated core | `tsc=nowatchdog`, only where the clock is known to be good (any recent PC, or a guest using `kvm-clock`) |
| **The lockup detector** | A periodic check that no core hangs | `nowatchdog`, or `CONFIG_LOCKUP_DETECTOR` off |
| **Function-call interrupts** | Another core asks this one to do something: wake a thread, forget a memory mapping | Have nobody wake the audio core. This is program design, not a boot word |

The last row is one that no tick setting changes: if another core wakes the audio thread for every small network packet, the audio
core is interrupted that often, tick or no tick. In our target, where nothing wakes the output from outside, 2.8 a second are left.

## The options and words

To build it (already in [`fragments/audio.config`](fragments/audio.config)):

```
CONFIG_NO_HZ_FULL=y         # selects RCU_NOCB_CPU and CPU_ISOLATION by itself
CONFIG_HIGH_RES_TIMERS=y    # sleeps end on the nanosecond asked for, not on the next tick
CONFIG_HZ_1000=y            # the tick rate where the tick runs
```

`Status: built and measured by us` as a kernel (Linux 6.12 on arm64, 6.18 on x86-64); `nohz_full` itself only in the VM tests on this page.

To use it on a four-core host whose core 2 is a DSP worker, on the boot line:

```
nohz_full=2 rcu_nocbs=2-3 irqaffinity=0-1 isolcpus=managed_irq,domain,2-3
```

`Status: written from documentation, not yet tried` as this exact line; each word is one we have used. What the others do:
[isolation-and-interrupts.md](isolation-and-interrupts.md). A change needs a reboot. Core 0 cannot be in the list: the
kernel takes the boot core out.

**250 or 1000 Hz?** With high-resolution timers a sleeping audio thread wakes on time at either rate. 1000 Hz makes
time-sharing between programs finer and gives a busy core four times the ticks. We run 1000 and have not compared.

## Check it

```sh
cat /sys/devices/system/cpu/nohz_full     # the cores the kernel accepted; no such file = not built in
./noise.sh -t 10                          # the arch_timer or LOC row, per core
```

On a listed core with one spinning program the timer row should be near 0. If it is not, ask the kernel why it kept the
tick, as root:

```sh
cd /sys/kernel/tracing
echo 1 > events/timer/tick_stop/enable; sleep 5; echo 0 > events/timer/tick_stop/enable
grep tick_stop trace | tail             # success=0 and dependency= name the reason
```

## What goes wrong

- **"The total went up."** Expected: the time-keeping core now ticks always.
- **"The tick is still there."** Two tasks on the core, a profiler running, a program using CPU-time timers, or an x86 clock the
  kernel does not trust (`dmesg | grep -i tsc`).
- **"`nohz_full` is empty."** The kernel was not built with it (Raspberry Pi OS), or the list named only core 0.

Source: [NO_HZ](https://docs.kernel.org/timers/no_hz.html), [CPU isolation](https://docs.kernel.org/admin-guide/cpu-isolation.html).

## Ask your LLM

- "Read docs/kernel/tickless.md. My audio thread wakes every (n) ms on core (n). Should I use nohz_full? Here is noise.sh
  with and without it: (paste)."
- "Here is my trace of tick_stop: (paste). Which dependency keeps the tick alive on core 3, and what creates it?"
