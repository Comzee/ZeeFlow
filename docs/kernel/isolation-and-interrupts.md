# Keeping cores for audio, and moving interrupts away

**What it is.** A processor has several cores. *Isolation* means that one or more of them do audio and nothing else, while a
*housekeeping* core does everything the system needs: interrupts, network, logging, kernel chores. Any stock kernel can do
most of it with boot words.

**When you want it.** On a target always: it costs nothing there. On a host when you see late wake-ups or other work on
the audio cores. On an everyday PC no: you would take cores from everything else.

**What it gives.** Fewer interrupts and no other programs on the audio core, both countable with [`noise.sh`](noise.sh). It does not
change samples.

## Which tool removes what

| Disturbance on the audio core | Tool | Notes |
| --- | --- | --- |
| Other programs | `isolcpus=domain,<cores>`, or a cpuset partition | after that only threads pinned there run there |
| Device interrupts | `irqaffinity=<housekeeping>` at boot, `/proc/irq/N/smp_affinity_list` later | the audio device's own interrupt too, usually |
| Interrupts of multi-queue disks and network cards ("managed") | `isolcpus=managed_irq,<cores>` | cannot be moved by hand; best effort |
| Kernel clean-up work (RCU) | `rcu_nocbs=<cores>` | needs `CONFIG_RCU_NOCB_CPU`; Raspberry Pi OS lacks it |
| The timer tick | `nohz_full=<cores>` | only for cores that compute without pause: [tickless.md](tickless.md) |
| Kernel work items not tied to a core | `isolcpus=domain`, or the mask in `/sys/devices/virtual/workqueue/cpumask` | |
| Changing clock speed | governor `performance` | |
| Slow waking from deep sleep | limit C-states | PCs mostly |
| The other half of a hyperthreaded core | `nosmt`, or leave the sibling idle | |
| Whole cores you do not need | `maxcpus=N` | |

**`isolcpus` or cpusets?** Up to 6.18 the kernel's documentation marked `isolcpus` "deprecated - use cpusets instead"; the current text
calls it the less flexible way and recommends cpuset partitions. It works, and for a box with one job
it is the simplest: fixed at boot, active before the first program. Use cpusets when you want to change it without a reboot.
`isolcpus=managed_irq` has no cpuset counterpart. Three rules for both:

- The scheduler no longer spreads threads over isolated cores. **Two threads you send to `2-3` may both sit on 2.** Pin each thread to one core.
- Core 0 always stays housekeeping. The kernel does not let the boot core be isolated.
- Always leave at least one housekeeping core, and give it enough to breathe: the network of a target runs there.

## Example 1: a two-core target

Raspberry Pi 4 or Compute Module 4. Core 0: interrupts, network, the receiver program. Core 1: only the thread that refills the output.
Cores 2 and 3 are never started.

`Status: built and measured by us` (with our own kernel, [build-arm.md](build-arm.md), and the output module of [timed release](../../target/timed-release.md)).

**1. Boot words**, added to the one line of `/boot/firmware/cmdline.txt`:

```
maxcpus=2 irqaffinity=0 isolcpus=domain,1 rcu_nocbs=1
```

On Raspberry Pi OS's own kernel leave out `rcu_nocbs=1`: it is not built in. We leave out `nohz_full=1`; [why](tickless.md#figures).

**2. The interrupts of network and USB on core 0.** `irqaffinity=0` does it for drivers that start after boot; make sure of the two that matter:

```sh
#!/bin/sh
# put every interrupt whose name contains eth0 or xhci on core 0 (run as root, after the network is up)
awk '/eth0|xhci/ { sub(":", "", $1); print $1 }' /proc/interrupts |
while read -r irq; do echo 0 > "/proc/irq/$irq/smp_affinity_list"; done
```

**3. Fewer network interrupts.** By default the Pi 4's network chip interrupts once per packet. Let it collect:

```sh
sudo ethtool -C eth0 adaptive-rx off rx-usecs 3000 rx-frames 128
ethtool -c eth0          # reads back 3006: the chip counts in steps of 8.192 µs
```

It now interrupts after 3 ms or 128 packets, whichever comes first. That is harmless when a buffer of 100 ms or more follows and wrong for a protocol
that times packets. (We set the same values with a tiny program of our own; the `ethtool` line is from its manual and the driver's source.)

**4. Programs.** The receiver on core 0, the output on core 1:

```sh
taskset -c 0 /usr/local/bin/receiver &
sudo taskset -c 1 chrt -f 50 /usr/local/bin/output     # not needed with a kernel module that pins itself
```

**5. A steady clock.** `cpufreq.default_governor=performance` on the boot line. Compute Module 3+ and 4 describe no deep sleep states to
the kernel, so there are none to limit.

What it came to, 705.6 kHz to USB, as `noise.sh` shows it (two small rows left out):

```
per second                              CPU0      CPU1
  arch_timer (11)                       72.3      44.7
  eth0 (18)                             83.5       0.0
  xhci-hcd:usb1 (19)                    20.0       0.0
  IPI1 Function call interrupts          0.1       2.8
INTERRUPTS                             178.8      47.5
```

About 5,100 network frames a second arrive at 768 kHz, and with these settings the network chip interrupted 84 times a second for them. We have no figure with other settings
to put beside it. No underrun in any of these plays.

**Other boards:**

| Board | Difference |
| --- | --- |
| Raspberry Pi 5 | another network chip: `rx-usecs` up to 204, no `rx-frames` (read from its driver, not tried) |
| Raspberry Pi 3, CM3+ | network and USB interrupts hop to the next core after **every** interrupt, and no boot word or `/proc` file stops it in the stock kernel. We patched the interrupt driver to stay on the `irqaffinity` cores. Without a patch: accept that a share of them lands on the audio core |
| USB network adapters | usually no packet collecting |

## Example 2: a four-core host, bare metal

Core 0: interrupts, network, everything else. Core 1: loading and decoding. Core 2: DSP. Core 3: the output thread that sends to the target.

`Status: written from documentation, not yet tried` on bare metal. The same split of cores, pinned by the program itself, is what our host runs in a virtual machine.

**1. Boot words** in `/etc/default/grub`, then `sudo update-grub`:

```
GRUB_CMDLINE_LINUX_DEFAULT="quiet irqaffinity=0-1 isolcpus=managed_irq,domain,2-3 rcu_nocbs=2-3 nohz_full=2 cpufreq.default_governor=performance"
```

`nohz_full` only for core 2, which computes for long stretches. Core 3 sleeps and wakes.

**2. Interrupt balancing off**, or it moves them back: `sudo systemctl disable --now irqbalance` (if installed; or name the isolated cores in its setting
`IRQBALANCE_BANNED_CPULIST`).

**3. Pin the threads.** The audio program can do it itself, one thread per core (`pthread_setaffinity_np`): only it knows which thread is which. From outside: `CPUAffinity=` in its service file for
the whole program, or `taskset -cp 3 <thread id>` for one.

**4. Without a reboot: a cpuset partition instead of `isolcpus=domain`.** With systemd and cgroup v2, `/etc/systemd/system/audio.slice`:

```ini
[Slice]
AllowedCPUs=2-3
```

and in the audio service:

```ini
[Service]
Slice=audio.slice
ExecStartPre=+/bin/sh -c 'echo isolated > /sys/fs/cgroup/audio.slice/cpuset.cpus.partition'
```

Then `cat /sys/fs/cgroup/audio.slice/cpuset.cpus.partition` must say `isolated`. If it says `isolated invalid`, the reason follows in brackets.

## Example 3: a host in a virtual machine

Isolate on the **physical** host, not in the guest. Ours sets four cores aside for one VM with four virtual CPUs:

```
isolcpus=managed_irq,20-23 nohz_full=20-23 rcu_nocbs=20-23
```

plus: virtual CPU *n* pinned to its own core, all other VMs and the physical host's own services limited to the other cores (`AllowedCPUs=` on `system.slice`, `user.slice` and
`init.scope`), interrupts there too, and real-time priority for the virtual CPU of the output thread. During a play the four cores were 0.4, 7, 7 and 0.7 % busy, and other tasks ran on
them for 0.7 ms in a minute. `Status: built and measured by us` (one two-minute play with no underrun; its packet timing is not measured). Step by step: [host/clean-vm.md](../../host/clean-vm.md).

## The other knobs

**Threaded interrupts.** `threadirqs` makes interrupt handlers threads with priority 50 on any kernel; a real-time kernel does it always. You can then rank them
against your audio thread ([realtime.md](realtime.md#priorities)). It adds task switches. On a target with a quiet audio core there is no need.

**Clock governor.** `performance` holds the highest speed. A *fixed* lower speed (`powersave`) is as steady and cooler, if the box is fast enough. What disturbs is change
(`ondemand`, `schedutil`), because every change is a short stall. Now: `echo performance | sudo tee /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor`.

**C-states** (PC). An idle core sleeps deeper the longer it is idle, and needs up to some hundred microseconds to wake. `processor.max_cstate=1 intel_idle.max_cstate=1`
keeps it shallow, for more power and heat all day. A program can ask for the same only while it plays: open `/dev/cpu_dma_latency`, write a 32-bit `0`, keep it open. Skip this with buffers of 20 ms or more.

**Cores off.** `maxcpus=2` starts two. It is only the starting state: `echo 1 > /sys/devices/system/cpu/cpu2/online` still brings one up later. Fewer cores mean fewer ticks and fewer
interrupts between cores. We have no figure of our own for the difference.

## Check it

```sh
cat /proc/cmdline                                  # are the words there
cat /sys/devices/system/cpu/{online,isolated,nohz_full}
taskset -c 0 ./noise.sh -t 30                      # while music plays
ps -eLo psr,cls,rtprio,pid,comm | awk '$1 == 1'    # every thread that last ran on core 1
```

On the isolated core you will always see a few kernel threads named after it (`ksoftirqd/1`, `migration/1`, `cpuhp/1`). They belong to the core and sleep.

## What goes wrong

- **A misspelled boot word is ignored without an error.** Trust `/sys/devices/system/cpu/isolated`, not the line you typed.
- **The audio program is slower than before.** It inherited an isolated core for all its threads. Pin them one by one.
- **Interrupts still arrive on the audio core.** Look at `effective_affinity_list` in `/proc/irq/N/`. Managed ones follow their queue: have no program on the audio core use that disk.
- **Function-call interrupts remain.** Another core wakes your thread. Fewer, larger blocks are the only cure.
- **The machine crawls.** You isolated too much. Start it once with the words removed (in GRUB press `e`).

Source: [CPU isolation](https://docs.kernel.org/admin-guide/cpu-isolation.html), [boot parameters](https://docs.kernel.org/admin-guide/kernel-parameters.html),
[managed interrupts](https://docs.kernel.org/core-api/irq/managed_irq.html), [cpusets](https://docs.kernel.org/admin-guide/cgroup-v2.html).

## Ask your LLM

- "Read docs/kernel/isolation-and-interrupts.md. My machine: (paste `lscpu -e` and /proc/interrupts). Write the boot line and the interrupt script for a target/host, and say what each word does."
- "Here is noise.sh before and after: (paste both). What is left on core 1, and is it worth removing?"
