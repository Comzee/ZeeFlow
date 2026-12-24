# Prove it: count what the machine does while music plays

**What it is.** Every kernel setting in this chapter has a number that shows whether it worked. This page collects the
measurements, from "no root, two minutes" to "find the exact driver that was late".

**When you want it.** Before you change anything, and after each single change. A setting whose number does not move goes out again.

**What these numbers are not.** They show what the computer does, not what the DAC puts out, and not what you hear. For the DAC's output see
[measure.md](../measure.md).

## Which tool answers what

| Question | Tool | Root | Needs |
| --- | --- | --- | --- |
| Does the sound have gaps? | underrun counters | no | nothing |
| Who interrupts which core, how often? | [`noise.sh`](noise.sh) | no | nothing |
| Is another program on the audio core? | `ps`, `noise.sh` | no | nothing |
| Does the tick stop? | `noise.sh`, then `tick_stop` ([tickless.md](tickless.md#check-it)) | second part | nothing |
| How late does a thread wake at worst? | `cyclictest` ([realtime.md](realtime.md#measure-cyclictest)) | yes | `rt-tests` |
| **Why** was it late? | `rtla timerlat` | yes | kernel with `TIMERLAT_TRACER` |
| How much time is stolen from a computing core? | `rtla osnoise` | yes | kernel with `OSNOISE_TRACER` |
| What happened on this core, line by line? | ftrace, `perf sched` | yes | `FTRACE`, `perf` |

`Status`: underruns and `noise.sh`: `built and measured by us`. `cyclictest`, `rtla`, ftrace and `perf`: `written from documentation, not yet tried`.

## 1. Underruns first

An underrun is a gap in the music; an interrupt changes no sample. So count these first. With the standard Linux sound driver:

```sh
grep . /proc/asound/card*/pcm*p/sub*/status      # state: RUNNING; "delay" is what is still queued, in samples
```

Your player or receiver should count underruns itself and print them; `aplay` prints `underrun!!!`. The ZeeFlow target reports its counter to the host:
[protocol](../../protocol/README.md). Play for as long as you listen, not for ten seconds.

## 2. Interrupts and task switches per core

```sh
taskset -c 0 ./noise.sh -t 30        # while music plays, from the housekeeping core
```

The script reads files under `/proc` twice and prints the difference per second. It needs a shell and `awk`, so it also runs on a tiny target with busybox. The
upper part of what a target of ours printed (shortened):

```
isolated             1
per second                              CPU0      CPU1
  arch_timer (11)                       72.3      44.7
  eth0 (18)                             83.5       0.0
  xhci-hcd:usb1 (19)                    20.0       0.0
  IPI1 Function call interrupts          0.1       2.8
INTERRUPTS                             178.8      47.5

whole machine: 226.3 interrupts/s, 135.7 context switches/s
```

How to read it:

| Row | Is | If it is large on the audio core |
| --- | --- | --- |
| `arch_timer`, `LOC` | timers and the tick | about 250 or 1000: a program runs there all the time, with the tick on. [tickless.md](tickless.md) |
| `eth0`, `enp…` | network packets | move it, collect packets: [isolation](isolation-and-interrupts.md) |
| `xhci-hcd`, `dwc_otg` | USB, so the DAC | move it if the output does not need it there |
| `IPI`, `RES`, `CAL`, `TLB` | another core asked for something, mostly "wake this thread" | fewer, larger blocks |
| `nvme…q3` | disk queue | no program on that core may use that disk |
| `TASKS SWITCHED IN` | how often a program got the core (missing if the kernel lacks `SCHEDSTATS`) | somebody else runs there |
| `softirq NET_RX`, `SCHED`, `RCU` | work after an interrupt. Not added to the total | RCU: `rcu_nocbs` |

`whole machine … context switches` counts the change to "idle" too, so it is larger than the sum of the row above.

**Compare fairly:** same track, same rate, 30 seconds or more, nothing else changed, and do it three times. Also once with the music stopped: what remains is not the audio's. Stop your `ssh` typing, web pages that refresh
and monitoring while it counts: they are in the figures.

## 3. Who else is on the core

```sh
ps -eLo psr,cls,rtprio,pid,comm | awk '$1 == 1'        # threads that last ran on core 1
grep ctxt /proc/<pid>/task/*/status                    # per thread of your program
```

`cls` is `FF` for `SCHED_FIFO`, `RR`, or `TS` for ordinary. In the second, `nonvoluntary_ctxt_switches` that grow mean that something pushed your thread off the core. On an isolated core with a real-time thread it should stand still.

Older guides point to `/proc/sched_debug`. It has moved to `/sys/kernel/debug/sched/debug` (root), and shows every core's queue.

## Find the cause of a late wake-up

`rtla` (package `rtla` or `linux-tools-common`) uses tracers built into the kernel. It works on Ubuntu's kernels and Raspberry Pi OS's real-time kernel; check with
`sudo cat /sys/kernel/tracing/available_tracers`.

```sh
sudo rtla timerlat top -c 3 -d 10m -a 200      # core 3; stop at the first delay above 200 µs and explain it
```

It shows two delays for each core: until the timer's **interrupt** ran, and until the **thread** ran.

| You see | The cause is | Look at |
| --- | --- | --- |
| Interrupt already late | interrupts were switched off, or the core slept deeply, or the firmware took it | C-states, drivers; `sudo hwlatdetect --duration=60` for firmware |
| Interrupt on time, thread late | something ran in between: another interrupt, a softirq, a higher priority | the names in the report it prints when it stops |
| Both fine, music still has gaps | not the scheduler | the program itself, the network, USB |

For a core that computes without pause, the question is not "how late" but "how much was taken":

```sh
sudo rtla osnoise top -c 2 -d 1m
```

It keeps the core busy and lists what took time from it: hardware, NMI, interrupts, softirqs, threads. **Do not run it on the core that is playing**: it occupies it.

## Line by line: ftrace

When you want to see each event on core 1 for five seconds, as root:

```sh
cd /sys/kernel/tracing
old=$(cat tracing_cpumask)                              # to put it back at the end
echo 2 > tracing_cpumask                                # a bit mask in hex: core 1 = 2, core 3 = 8
echo 1 > events/sched/sched_switch/enable
echo 1 > events/irq/irq_handler_entry/enable
echo 1 > events/timer/hrtimer_expire_entry/enable       # names the function behind each timer
echo > trace; echo 1 > tracing_on; sleep 5; echo 0 > tracing_on
cat per_cpu/cpu1/trace > /tmp/core1.txt
echo 0 > events/enable; echo "$old" > tracing_cpumask; echo 1 > tracing_on
```

Each line has a time, the program and the event. `perf` gives the same as a table:

```sh
sudo perf stat -a -C 1 -e context-switches,cpu-migrations sleep 10
sudo perf sched record -C 1 sleep 10 && sudo perf sched latency
```

Tracing costs time itself. Use it to find a cause, not to publish a figure.

## A test of ten minutes

1. `cat /proc/cmdline`, `/sys/devices/system/cpu/isolated`: the words arrived.
2. Music off: `noise.sh -t 30`. Note both totals.
3. Music on, highest rate you use: the same, three times.
4. Load the machine as it would be on a bad day (a file copy, a web page), music on: underruns still 0?
5. Change **one** thing. Repeat 2 to 4. Write both down next to the kernel version and the boot line.

## What goes wrong

- **All zeros for the DAC's USB row.** Music is stopped, or the row has another name: `noise.sh -m 0` shows every source.
- **The numbers differ by a third from run to run.** Something else runs. Stop services, or measure longer.
- **`Permission denied` or `Unable to change scheduling policy`.** `cyclictest`, `rtla`, `perf` and tracing need root.
- **A perfect `cyclictest`, gaps anyway.** It kept the processor awake while it ran: use `--default-system`. Or the gap is in the network or the program.
- **Inside a virtual machine the core is at zero, and still late.** The guest cannot see that the physical host took the core away. Look at the steal time (the eighth number of each `cpu` line in `/proc/stat`), and
  measure on the physical host.

Source: [timerlat](https://docs.kernel.org/trace/timerlat-tracer.html), [osnoise](https://docs.kernel.org/trace/osnoise-tracer.html), [rtla](https://docs.kernel.org/tools/rtla/index.html), [scheduler statistics](https://docs.kernel.org/scheduler/sched-stats.html).

## Ask your LLM

- "Read docs/kernel/verify.md. Here are three runs of noise.sh with music and one without: (paste). Subtract the idle machine, name the three largest sources on the audio core, and say which page covers each."
- "Here is the report of rtla timerlat after it stopped: (paste). Was the interrupt late or the thread, and what held it up?"
- "Write a script that runs the ten-minute test in docs/kernel/verify.md on my target over ssh and appends the result to a table."
