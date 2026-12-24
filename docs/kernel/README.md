# The kernel and audio

The kernel is the part of the operating system that decides which program runs on which processor core, and when. It also
answers the hardware: every time the network card, the USB controller or a timer wants attention, it interrupts whatever
was running. For audio only two things about it matter:

1. **Is the next block of samples ready in time, every time?** If not, you hear a gap (an *underrun*).
2. **How much else happens in the machine while music plays?** Each interrupt and each switch between programs is a short
   burst of electrical activity beside the DAC. It can be counted, and it can be reduced. The mechanism: an even load draws an even current, and disturbs the ground that DAC and clock share less. How much of it reaches the analogue output is not measured yet. It takes boot words, not new hardware, and less competing work also leaves fewer causes for a late block.

A different kernel does not change a single sample. If your chain already plays without underruns, a new kernel works on
the second point.

## The short answer

| Your box | Use | Build your own? |
| --- | --- | --- |
| **Everyday PC** that also plays music, or a player | The distribution's kernel as it is. If you use small buffers (live monitoring, virtual instruments): Ubuntu's `lowlatency-kernel` package, or `preempt=full` on the boot line | No |
| **Host** (does the DSP, sends to a target) | The distribution's kernel, plus boot words that keep two or three cores for the audio program. In a virtual machine: pin the virtual CPUs and give the output one real-time priority **on the physical host**; late wake-ups fell from 2.1 % to 0.001 % (below) | Only for a minimal RAM-only image |
| **Target** (beside the DAC) with a large buffer | Raspberry Pi OS's kernel, two cores, one of them kept for the output | If you want the fewest programs and interrupts: yes, one evening |
| **Target** with small buffers (a few ms) | The ready-made real-time kernel | No |
| **Host and target in one box** | Treat it as a target: isolate the output core, keep the DSP on others | Optional |

The order we recommend: **first the design** (large buffer, few wake-ups), **then where interrupts land**, **then the number of
cores**, and **only then the kernel type**. For the first we have figures (below); the rest is the order in which the
settings are easy to make and to check.

## What the choices are

| Kernel type | What it does | For audio, choose it when | Page |
| --- | --- | --- | --- |
| **Stock** | Distributions already build in most of what is needed: high-resolution timers, tickless idle, core isolation | Always the starting point | this one |
| **Low-latency** (`PREEMPT`, "full preemption") | A waking audio thread may interrupt the kernel's own work almost anywhere | Buffers from about 3 to 20 ms on a busy PC. It is Raspberry Pi OS's default already | [realtime.md](realtime.md) |
| **Real-time** (`PREEMPT_RT`) | Nearly everything in the kernel can be interrupted; interrupt handlers become ordinary threads with a priority | Buffers under about 3 ms, or a program that paces packets by the clock on a loaded machine | [realtime.md](realtime.md) |
| **Tickless** (`NO_HZ_FULL` with `nohz_full=`) | The regular timer interrupt stops on a core that runs exactly one program | A core that computes without a pause (a DSP worker). Not a core that sleeps and wakes | [tickless.md](tickless.md) |

"Real-time" does not mean fast. It means the *worst* delay is bounded. Average speed is the same or slightly lower.

## Which combination for which job

| Job | Preemption | Tick | Isolation | Priority of the audio thread |
| --- | --- | --- | --- | --- |
| Library, web UI, everyday desktop | stock | stock | none | whatever the audio server asks for |
| Studio work, small buffers | `preempt=full` or real-time | stock | none | `SCHED_FIFO` through the `audio`/`pipewire` group |
| Host, bare metal | stock or full | `nohz_full` on the DSP cores only | DSP and output cores isolated | output `SCHED_FIFO`, DSP pinned |
| Host, in a VM | full or real-time in the guest | stock in the guest | **on the physical host**, none in the guest | output `SCHED_FIFO` in the guest **and** its virtual CPU's thread on the physical host |
| Target, 100 ms or more of buffer | full | tickless idle | one core for the output alone | kernel module or pinned thread |
| Target, a few ms of buffer | real-time | stock | one core for the output | `SCHED_FIFO` above the USB interrupt's thread |

## What we chose, and why

- **Our target** (Raspberry Pi Compute Module 4, also a CM3+): a kernel built from Raspberry Pi's 6.12 source with only what
  the board needs, full preemption, 1000 Hz, tickless code compiled in **but `nohz_full` not used** ([why](tickless.md#figures)), two of four cores never
  started, every device interrupt on core 0, the output alone on core 1. Real-time was built too, and **never compared on
  the music path**: with 200 ms queued at the output there was no late block to cure.
- **Our host** (a VM on an Intel desktop processor): a 3 MB kernel without modules or disk support, `PREEMPT_RT`, **no**
  isolation inside the guest, virtual CPUs pinned one to one, real-time priority for the output's one on the physical host.

## What it did, in figures

**The target: the length of a transfer.** On a Compute Module 4 with a USB output at 705.6 kHz, our own test driver was run with nothing
changed but the length of one USB transfer. With 1 ms, the length the standard sound driver uses, the USB controller interrupted
**1,005** times a second; with 100 ms (*timed release*) **20** times. It is a test of the length, played with digital silence, not a measurement of the standard driver itself. Conditions and all rows:
[timed release](../../target/timed-release.md#measured).

With real music over the network, on the same kind of board:

| Design | Kernel and cores | Interrupts/s, whole board | Switches/s |
| --- | --- | ---: | ---: |
| [ZeeFlow](../../protocol/README.md) with timed release, 705.6 kHz, 54 s of one play | own production kernel, 2 cores | **226** | **136** |

We have no figures that compare kernels, numbers of cores or tickless settings on a target.

**The host in a VM.** A plain timer test, without network or music: one thread wakes about every 250 µs and copies a little memory, while
the other three virtual CPUs compute. The physical host was busy with other work (i9-12900K, four 30 s runs per row):

| Setup | Woke a full period late | Worst |
| --- | ---: | ---: |
| virtual CPUs free to move | 1.0 % of wake-ups | 7.3 ms |
| virtual CPUs pinned, nothing else | 2.1 % | 4.0 ms |
| pinned, and the output's virtual CPU at `SCHED_FIFO` 1 on the physical host | **0.001 %** | **0.58 ms** |
| the same plus `isolcpus`/`nohz_full`/`rcu_nocbs` **in the guest** | 0.01 % (two of these four runs met a busier host) | 3.3 ms |

## No change measured, or no valid comparison

- **`kernel.timer_migration=0`** on the target: no change (47.4 interrupts a second on the audio core with and without).
- **Real-time against full preemption**: we have no valid comparison. In the timer test in the VM, 14 against 127 late wake-ups in eight runs
  each, but the second set ran while the machine was twice as busy.

And one thing no kernel choice can fix: the USB controller of a Raspberry Pi 3 or CM3+ needs 17,000 to 18,000 interrupts a
second by its design, whatever the software does. For fewer, choose a Pi 4 or newer, or I2S.

## The pages

| Page | Read it to |
| --- | --- |
| [verify.md](verify.md) | Count what your machine does **now**. Start here; it needs no new kernel and no root |
| [isolation-and-interrupts.md](isolation-and-interrupts.md) | Keep cores for audio with boot words, on any kernel. Little work, and easy to check |
| [tickless.md](tickless.md) | Understand and tune the timer tick |
| [realtime.md](realtime.md) | Preemption, priorities, when real-time helps |
| [build-x86.md](build-x86.md), [build-arm.md](build-arm.md) | Build your own kernel, with a safe way back |
| [`fragments/`](fragments/) | Ready option files for those builds; [`noise.sh`](noise.sh) the counting script |

Windows and macOS schedule audio in other ways: [host/windows.md](../../host/windows.md),
[host/macos.md](../../host/macos.md). Which boxes need to be clean at all: [what matters](../concepts/what-matters.md).

## Ask your LLM

- "Read docs/kernel/README.md and docs/kernel/verify.md. Here is the output of noise.sh on my machine while music plays:
  (paste). Which source is the largest, and what is the first thing to change?"
- "My box is a (model) doing (host/target/both), buffer (ms). Pick a row from the combination table in
  docs/kernel/README.md, explain why, and list only the boot words I need."
