# Real-time Linux for audio

## PREEMPT_RT in mainline

**Established**

- **Merge.** Linus Torvalds merged the switch that makes PREEMPT_RT selectable for Linux 6.12. It was the last step
  of about 20 years of work. Sebastian Andrzej Siewior's series said: "With the printk bits merged, PREEMPT_RT could
  be enabled on X86, ARM64 and Risc-V" [F-lwn-989212]. Kernelnewbies lists "Allow to enable PREEMPT_RT" as the
  featured 6.12 change and calls the printk rewrite "the final step" [F-kn612]. On v7.4-rc5, `ARCH_SUPPORTS_RT` is
  selected by x86, arm64, riscv, loongarch and arm (32-bit), but not by powerpc or s390. Checked by searching
  each `arch/*/Kconfig` [F-src-kconfig-arch]. So both kinds of machine are covered: an x86-64 host or guest and the
  arm64 CM4 receiver. The CM3+ also qualifies when it runs a 64-bit kernel, and 32-bit arm has now been added too.
- **Kconfig.** `config PREEMPT_RT` is "Fully Preemptible Kernel (Real-Time)" and `depends on EXPERT &&
  ARCH_SUPPORTS_RT && !COMPILE_TEST`, `select PREEMPTION` [F-kconfig-preempt]. In current trees PREEMPT_RT sits
  outside the preemption-model `choice`, which now offers only `PREEMPT` (full) and `PREEMPT_LAZY` on x86:
  `PREEMPT_NONE` depends on `ARCH_NO_PREEMPT`, and `PREEMPT_VOLUNTARY` on `!ARCH_HAS_PREEMPT_LAZY`
  [F-kconfig-preempt]. A minimal guest config therefore needs `CONFIG_EXPERT=y` and `CONFIG_PREEMPT_RT=y`.
- **What changes under RT** (Siewior's kernel documentation [F-kdoc-rt-theory], [F-kdoc-rt-differences]):
  - *Sleeping spinlocks.* `spinlock_t` and `rwlock_t` become rtmutex-based. They do not disable preemption, and they
    support priority inheritance. A contended acquire disables migration, donates priority to the owner and sleeps.
    `raw_spinlock_t` keeps the old semantics; it is used for the scheduler, timer and IRQ cores.
  - *Forced threaded interrupts.* Every IRQ handler runs in a kernel thread at "SCHED_FIFO ... priority of 50
    (MAX_RT_PRIO / 2)". The exceptions are handlers that are `IRQF_NO_THREAD` or `IRQF_PERCPU`, or `IRQF_ONESHOT`
    primary handlers. Softirqs raised by a threaded handler run in that same thread, preemptibly.
  - *hrtimers.* These are reversed: on RT they expire in softirq context (the `ktimers` thread, "lowest real-time
    priority") unless they are marked `HRTIMER_MODE_HARD`. Sleepers with an RT policy get HARD timers "so that
    real-time tasks are woken up as soon as possible" [F-kdoc-rt-differences]. This is what makes
    `clock_nanosleep` pacing of an RT thread precise on RT.
  - *irq_work* runs in a per-CPU thread except `IRQ_WORK_HARD_IRQ`. *RCU callbacks* run in process context, because
    `rcutree.use_softirq=0` "is enforced in kernels configured with PREEMPT_RT" [F-kdoc-rt-differences].
  - *printk.* The legacy console path printed from whatever context called printk, with interrupts off. It was the
    final blocker. The 6.12 rework added "nbcon" consoles with "dedicated printing threads per nbcon console"
    [F-kn612]. On the *engine* this means that a console printing to a slow device must not share an RT core with
    the engine.
- **Default RT config hazards.** The kernel's RT configuration guide [F-kdoc-rt-kconfig] lists them, each with its
  severity:
  - `CONFIG_PREEMPT_RT` (**fatal** if it is missing).
  - Performance cpufreq governor and fixed frequency (high).
  - `CONFIG_EFI_DISABLE_RUNTIME` (medium; RT enables it by default).
  - `CONFIG_LOCKUP_DETECTOR` off (high: "kernel timer callbacks that execute every few seconds, in hard-IRQ context,
    even on real-time kernels").
  - `CONFIG_IRQSOFF_TRACER` and `CONFIG_PREEMPT_TRACER` off (high).
  - `CONFIG_PROVE_LOCKING` off (high).
  - `CONFIG_DRM` off where possible (iGPU shares LLC and memory bandwidth).
  - C-states capped at C1 (`processor.max_cstate=1`), not by disabling CPU_IDLE.
  - `NO_HZ_FULL` only for "computation-intensive workloads ... extended userspace execution". For periodic loops
    such as "control loops executing every 100 µs", the guide says to "avoid NO_HZ modes".
- **Hardware effects** [F-kdoc-rt-hardware]:
  - Shared LLC and memory bandwidth. Intel CAT through resctrl is the mitigation.
  - PCIe ASPM delays.
  - SMIs and firmware: memory scrubbing, EFI runtime calls; detect them with `hwlat_detector`.
  - Under KVM: "each guest CPU is represented as a thread on the host"; a vCPU at RT priority can starve per-CPU
    kthreads; `idle=poll` in the guest makes the vCPU spin; emulated or virtio devices need host-side work; PCI
    passthrough or SR-IOV avoids it.

**Numbers to use**

| Item | Value | Source |
|---|---|---|
| Mainline release with RT selectable | 6.12 (merged 2024-09-20, released 2024-11) | [F-lwn-989212], [F-kn612] |
| Threaded IRQ default policy | SCHED_FIFO 50 | [F-kdoc-rt-theory] |
| ktimers / irq_work threads | lowest RT priority (FIFO 1) | [F-kdoc-rt-differences] |
| Arches with ARCH_SUPPORTS_RT in v7.4-rc5 | x86, arm64, riscv, loongarch, arm | [F-src-kconfig-arch] |

**Open questions**

- Does the CM4/CM3+ Yocto BSP kernel carry vendor drivers that request non-threaded IRQs or take long `raw_spinlock`
  sections (VC4/V3D, the USB controller)? Run timerlat on the receiver while the USB audio stream and the network are
  both under load.
- Is the serial console on the engine guest an nbcon console in the kernel version used? Check `/proc/consoles` flags.
  Otherwise use no console at all after boot.

**What it means for a build**

- Use a mainline kernel of at least 6.12 for both the engine guest and the receiver. No out-of-tree RT patch is
  needed. Pin a specific LTS so latency results stay comparable.
- Guest config: `EXPERT`, `PREEMPT_RT`, `EFI_DISABLE_RUNTIME` (moot in a VM without EFI vars), no lockup detector,
  no IRQSOFF or PREEMPT tracers in the production image, `CPU_FREQ` irrelevant in a guest. Keep `TRACING` on but
  idle, so that rtla/timerlat can be run on the production image.
- Pace packets with `clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME)` from a SCHED_FIFO thread. On RT that thread's
  sleep timer is a HARD hrtimer.

## Scheduling policies: SCHED_FIFO, SCHED_RR, SCHED_DEADLINE, and RT throttling

**Established**

- **SCHED_FIFO and SCHED_RR.** Static priorities run from 1 to 99. A runnable higher-priority task preempts at once.
  FIFO runs until it blocks or yields. RR adds a time quantum per priority level, read with
  `sched_rr_get_interval(2)` [F-man-sched7]. `SCHED_RESET_ON_FORK` keeps children from inheriting the RT policy
  [F-man-sched7].
- **SCHED_DEADLINE** is EDF plus a Constant Bandwidth Server, with three parameters (runtime, deadline, period). The
  constraint is `sched_runtime <= sched_deadline <= sched_period`. All values must be at least 1024 ns and below
  2^63. Admission control returns `EBUSY` [F-man-sched7]. Bandwidth isolation comes from throttling a task that
  overruns its runtime [F-kdoc-sched-deadline]. Limits:
  - A DL task "cannot have a cpu affinity mask smaller than the root domain"; to pin one you must create an exclusive
    cpuset or partition [F-kdoc-sched-deadline].
  - Admission is global: `Σ runtime_i/period_i <= M · (sched_rt_runtime_us / sched_rt_period_us)` per root domain of
    M CPUs [F-kdoc-sched-deadline].
- **RT throttling changed in 6.12.** Before 6.12, `sched_rt_runtime_us`/`sched_rt_period_us` (defaults 950000 and
  1000000) throttled all RT tasks to 95 % of each second [F-kdoc-sched-rt-group]. Commit 5f6bd380c7bd, "sched/rt:
  Remove default bandwidth control", says: "Now that fair_server exists, we no longer need RT bandwidth control
  unless RT_GROUP_SCHED. Enable fair_server with parameters equivalent to RT throttling" [F-commit-5f6bd380].
  Kernelnewbies lists the SCHED_DEADLINE server infrastructure as a featured 6.12 change [F-kn612]. In the current
  source, each CPU gets a deadline server for CFS with `runtime = 50 ms` and `period = 1000 ms`, set as
  `dl_server = 1` and `dl_defer = 1` (`sched_init_dl_servers` in kernel/sched/deadline.c [F-src-deadline]). The
  deferred server arms itself only when fair tasks are runnable and starved. It is tuned per CPU under
  `/sys/kernel/debug/sched/fair_server/cpuN/{runtime,period}`. Writing a runtime of 0 logs "Fair server disabled on
  CPU N, system may malfunction due to starvation" [F-src-debug]. The sysctl now "only serves for admission control
  of deadline tasks" without `RT_GROUP_SCHED`, and the doc requires runtime/period > 0.05 "to preserve bandwidth for
  fair dl_server" [F-kdoc-sched-rt-group].

**Formulas**

```
CBS/EDF admission (per root domain, M CPUs):   Σ_i (C_i / T_i) <= M * (rt_runtime / rt_period)
Fair server reservation per CPU (default):     U_fair = 50 ms / 1000 ms = 0.05
Worst-case RT preemption by fair server:       <= 50 ms per 1 s window, only if a SCHED_OTHER task is runnable
                                               on that CPU and has been starved (dl_defer)
```

**Numbers to use**

| Knob | Default | Note |
|---|---|---|
| sched_rt_period_us / sched_rt_runtime_us | 1 000 000 / 950 000 | since 6.12 only DL admission (no RT_GROUP_SCHED) [F-kdoc-sched-rt-group] |
| fair_server runtime / period | 50 ms / 1000 ms per CPU, deferred | [F-src-deadline] |
| SCHED_DEADLINE parameter floor | 1024 ns | [F-man-sched7] |
| Threaded IRQ priority | FIFO 50 | [F-kdoc-rt-theory] |
| timerlat measurement threads | FIFO 95 | [F-kdoc-timerlat] |

**Open questions**

- Is the tuned `realtime` profile's `kernel.sched_rt_runtime_us = -1` [F-tuned-realtime] still meaningful on
  ≥ 6.12? Inference: no. It now relaxes DL admission only and does not touch the fair server. Measure on the target
  kernel: read `/sys/kernel/debug/sched/fair_server/cpu*/runtime` after applying the profile.

**What it means for a build**

- Use SCHED_FIFO for the engine's hard thread (the packet pacer and sender) and a lower FIFO priority for the DSP
  worker(s). Pick priorities above the threaded-IRQ default of 50 only for the pacer, and only when no IRQ thread
  that the pacer depends on (the NIC's) sits on the same CPU. Otherwise raise that IRQ thread above the pacer
  instead.
- SCHED_DEADLINE suits the DSP worker (e.g. runtime 2 ms, period 5.8 ms per 4096-frame block at 705.6k). However,
  pinning it requires an exclusive cpuset partition, and it adds a failure mode (throttling on overrun). Inference:
  start with FIFO on isolated vCPUs and keep DEADLINE as an experiment.
- On ≥ 6.12, a 100 % busy RT thread on an isolated CPU is no longer throttled when nothing else wants that CPU.
  If any SCHED_OTHER kthread is left runnable there, however, the fair server will preempt the RT thread for up to
  50 ms once a second. Isolation (next section) must leave no fair task there. Do not disable the fair server unless a
  trace shows it firing; it is the only anti-lockup protection left.

## CPU isolation: isolcpus, nohz_full, rcu_nocbs, irqaffinity, cpusets, housekeeping

**Established**

- **The kernel's own model** [F-kdoc-cpu-isolation]:
  - *Housekeeping CPUs* absorb unbound work: unbound workqueues, kthreads and timers.
  - *Bound work* must be offloaded (RCU nocb), shut down (lockup watchdog, unreliable clocksources) or replaced (the
    nohz_full tick, which leaves "a residual 1Hz scheduler tick ... offloaded to housekeeping CPUs").
  - There must be at least one housekeeping CPU.
  - The recommended runtime interface for domain isolation is cgroup v2 cpuset *isolated partitions*;
    `isolcpus=domain` is the "less flexible alternative" and "irreversible".
- **`isolcpus=` flags**, as documented [F-kdoc-kparams] and as parsed in kernel/sched/isolation.c [F-src-isolation]:
  - `domain` (the default) removes the CPUs from scheduler load balancing.
  - `nohz` equals `nohz_full`.
  - `managed_irq` steers *managed* interrupts away. This is "best effort and only effective if the automatically
    assigned interrupt mask of a device queue contains isolated and housekeeping CPUs".
  - In the source the housekeeping types are DOMAIN, MANAGED_IRQ and KERNEL_NOISE. `HK_TYPE_KTHREAD` is now "an alias
    of HK_TYPE_DOMAIN", and TICK, TIMER, RCU, MISC and WQ are aliases of KERNEL_NOISE [F-src-isolation].
  - **There is no `kthread_cpus=` parameter in v7.4-rc5.** It does not appear in kernel-parameters.txt or in
    isolation.c. Kthread affinity follows the domain housekeeping mask (inference from the alias).
- **`nohz_full=`** stops the tick when one task runs, forces the boot CPU out of the set and implies `rcu_nocbs` on
  those CPUs [F-kdoc-kparams]. Its constraints [F-kdoc-cpu-isolation]:
  - One task per CPU.
  - No kernel calls.
  - No POSIX CPU timers.
  - A reliable clocksource.
  - Kernel entry and exit become more expensive.
- **`rcu_nocbs=`** offloads callbacks to `rcuo*` kthreads. `rcu_nocb_poll` makes those kthreads poll, so the
  offloaded CPU never has to wake them [F-kdoc-kparams].
- **`irqaffinity=`** sets the default IRQ affinity. `/proc/irq/*/smp_affinity` sets it per IRQ, but managed IRQs
  ignore `/proc/irq` [F-kdoc-kparams], [F-kdoc-cpu-isolation].
- **The global unbound workqueue mask** `/sys/devices/virtual/workqueue/cpumask` must be set by hand after boot,
  unless `domain` isolation is used [F-kdoc-kparams].
- **The kernel's full-isolation example** (one isolated CPU of 8): `nohz_full=7 irqaffinity=0-6
  isolcpus=managed_irq,7 nosmt`, plus a cgroup v2 partition: `echo 7 > cpuset.cpus; echo isolated >
  cpuset.cpus.partition` [F-kdoc-cpu-isolation].
- **cgroup v2 partition semantics** [F-kdoc-cgroup-v2]:
  - `root` is a partition root.
  - `isolated` is a partition root *without load balancing*.
  - CPUs come from `cpuset.cpus.exclusive`.
  - The root-only file `cpuset.cpus.isolated` lists all isolated CPUs, both partition-isolated and boot-isolated.
  - Since 6.12, boot-time isolated CPUs are accounted in cpusets [F-kn612].
- **Checklist from the kernel doc** [F-kdoc-cpu-isolation]: mlock, avoid SMT, careful cpufreq, limit C-states
  (`processor.max_cstate`, `intel_idle.max_cstate`), check for SMIs. To verify, trace `sched_switch` and
  `irq_vectors` on the isolated CPU while a busy loop runs; a clean result shows only the switch-in and perhaps one
  reschedule IPI over 10 s.
- **What the tuned realtime profiles do** [F-tuned-realtime], [F-tuned-rvh], [F-tuned-netlat]:
  - **realtime:**
    - Command line: `isolcpus=managed_irq,domain,<cores>`, `intel_pstate=disable`, `nosoftlockup`.
    - Workqueue cpumasks set to the housekeeping mask.
    - irqbalance `banned_cpus` set to the isolated cores.
  - **realtime-virtual-host / -guest:** they add `nohz=on nohz_full=<cores> rcu_nocbs=<cores>
    irqaffinity=<housekeeping>`.
  - **network-latency** (inherited):
    - Command line: `skew_tick=1 tsc=reliable rcupdate.rcu_normal_after_boot=1 rcutree.nohz_full_patience_delay=1000`.
    - Sysctls: `kernel.nmi_watchdog=0`, `kernel.timer_migration=0`, `vm.stat_interval=10`,
      `kernel.numa_balancing=0`.
    - THP set to `never`.
  - **latency-performance** (inherited): the `performance` governor and `force_latency=cstate.id_no_zero:1|3`.
- **Example RHEL host command line** [F-rhel10-verify]: `default_hugepages=1G skew_tick=1 isolcpus=... intel_pstate=disable
  nosoftlockup tsc=nowatchdog nohz=on nohz_full=... rcu_nocbs=...`.

**Numbers to use**

| Source of noise on an isolated CPU | Handling |
|---|---|
| Periodic tick | nohz_full (single task); residual 1 Hz offloaded to housekeeping [F-kdoc-cpu-isolation] |
| RCU callbacks | rcu_nocbs (+ rcu_nocb_poll) [F-kdoc-kparams] |
| Unbound workqueues | domain isolation or /sys/devices/virtual/workqueue/cpumask [F-kdoc-kparams] |
| Device IRQs | irqaffinity=, /proc/irq/N/smp_affinity; managed: isolcpus=managed_irq [F-kdoc-kparams] |
| Lockup watchdog | nosoftlockup / nowatchdog / nmi_watchdog=0 [F-kdoc-kparams], [F-tuned-netlat] |
| vmstat | vm.stat_interval=10 [F-tuned-netlat] |
| Package thermal / HFI interrupts (Intel hybrid) | not steerable: "all CPUs in the package receive a package-level thermal interrupt when there is an HFI update" [F-src-intel-hfi] |

**Open questions**

- How often do HFI updates arrive on the i9-12900K under constant load? The kernel doc says "On some models,
  capabilities are set at boot time and never change. On others, capabilities may change every tens of
  milliseconds" [F-kdoc-hfi]. Watch the `TRM` (thermal event) line of `/proc/interrupts` on the host's isolated
  cores. If it climbs, build the host kernel without `CONFIG_INTEL_HFI_THERMAL` (a host kernel change on Proxmox; see
  [KVM tuning](kvm-tuning.md)).

**What it means for a build**

- **Guest (engine VM):**
  - vCPU0 does housekeeping. vCPUs 1..n are isolated with `isolcpus=managed_irq,domain,1-n nohz_full=1-n
    rcu_nocbs=1-n rcu_nocb_poll irqaffinity=0`, plus `nosoftlockup nowatchdog tsc=reliable skew_tick=1`.
  - After boot, set the workqueue cpumask to vCPU0.
  - Inference: since the guest has no block devices and no managed IRQs of note in a RAM-only boot, the virtio-net
    or passthrough NIC IRQ is the one IRQ to place deliberately (see [KVM tuning](kvm-tuning.md#posted-interrupts-and-the-network-path)).
- Use nohz_full only on vCPUs that run exactly one busy thread (the DSP worker). The pacer sleeps and wakes every
  frame; per the RT config guide it may do better *with* the tick. Measure both ways with timerlat on that vCPU.
- **Host:** the same flags on the physical cores that carry the RT vCPUs (see [KVM tuning](kvm-tuning.md) for core choice).

## IRQ affinity and irqbalance

**Established**

- Per-IRQ affinity is set with `/proc/irq/N/smp_affinity` (or `smp_affinity_list`) [F-kdoc-irq-affinity]. The
  default mask comes from `irqaffinity=` [F-kdoc-kparams]. The kernel cannot move managed IRQs through `/proc`
  [F-kdoc-kparams].
- Red Hat's RT virtualization guide requires irqbalance to be stopped and disabled on host and guest: "If irqbalance
  is enabled, its handling of Interrupt requests (IRQs) might conflict with TuneD" [F-rhel10-host], [F-rhel10-guest].
  The tuned realtime profile instead writes `banned_cpus=${isolated_cores}` into irqbalance's configuration
  [F-tuned-realtime].
- Under PREEMPT_RT each IRQ has a thread `irq/N-name`. Its CPU affinity follows the IRQ's affinity, and its priority
  can be changed with `chrt` (default FIFO 50) [F-kdoc-rt-theory].

**What it means for a build**

- In the guest, do not install irqbalance. Pin the NIC's IRQ(s) explicitly. Then choose one of two options:
  (a) keep NIC RX and TX completion on the housekeeping vCPU0; the pacer then hands frames to the NIC through a
  lockless ring, and feedback packets are read there;
  (b) put the NIC queue IRQ on the pacer's vCPU and give `irq/N-...` a priority just above the pacer.
  Inference: option (a) keeps the pacer's CPU free of device interrupts. Option (b) cuts one cross-CPU hop from the
  feedback loop. Measure both.

## Measuring: cyclictest, rtla timerlat, osnoise, hwlatdetect, oslat

**Established**

- **cyclictest loop.** `next = now + interval; loop { clock_nanosleep(next); now = clock_gettime; lat = now - next;
  next += interval }`. In Rowand's walk-through, options change the result a lot: going from `nanosleep` to `-n`
  (clock_nanosleep) took the max from 472 µs to 68 µs on the example board. He also warns: "Be somewhat skeptical of
  maximum latencies due to the short test duration" [F-rowand2013].
- **OSADL QA farm standard.** The typical command is `cyclictest -l100000000 -m -Sp99 -i200 -h400 -q` [F-rowand2013]:
  100 M loops at 200 µs, which is 5.56 h (computed here). The farm runs the main 5 h 33 min measurement twice a day:
  about 2 h near idle, then a defined load of "about 1 Mbit/s network load, 1 MByte/s I/O and filesystem load and
  1 MByte/s memory allocation load", about 30–50 % system load. Further runs add GPU and UnixBench CPU load
  [F-osadl-plots].
- **Red Hat RT-KVM acceptance.**
  - hwlatdetect for ≥ 1 h with threshold 1 µs; the expected max is 0 µs [F-rhel10-host].
  - cyclictest on the isolated cores for 12 h while the housekeeping cores compile a kernel at
    `-j 2×housekeeping`: `cyclictest -m -q -p95 --policy=fifo -D 12h -h60 -t N -a <isolated> --mainaffinity
    <housekeeping> -i 200`. "The optimal value of Max Latencies ... is under 40 microsecond (μs)" on "a modern
    high-end" x86-64.
  - `oslat --cpu-list <isolated> --rtprio 1 -D 12h -w memmove -m 4K` with a maximum "under 20 μs" [F-rhel10-verify].
  - The guest runs the same test as the host [F-rhel10-guest].
- **timerlat** (kernel tracer, rtla front end) [F-kdoc-timerlat], [F-kdoc-rtla-timerlat]:
  - It runs a per-CPU periodic timer that wakes a FIFO:95 thread.
  - It reports *two* latencies per activation: IRQ context and thread context. IRQ-context delay points at
    hardware, SMI/NMI or IRQ-off sections; thread-context delay points at scheduling and blocking.
  - `rtla timerlat top -a <us>` stops at a threshold and prints an auto-analysis with the blocking stack.
  - `--dma-latency 0` mimics cyclictest's `/dev/cpu_dma_latency` setting.
  - `-u` (the default) measures user-space threads, including the kernel→user return.
  - `--deepest-idle-state` limits C-states only on the measured CPUs.
  - The doc's 24-CPU example shows thread max about 20–41 µs with a 40 µs auto-stop.
- **osnoise** [F-kdoc-osnoise] runs hwlat-style loops with IRQs enabled. It attributes every interruption to NMI,
  IRQ, softirq, thread or hardware ("hardware noise counter increases" when no OS source is seen), and reports
  per-period noise and the percentage of CPU available. It is the right tool for the DSP worker's CPU, which spins
  rather than sleeps.
- **Published reference points:**

| Setup | Result | Source |
|---|---|---|
| Bare-metal RT host goal (RHEL, modern x86) | cyclictest max < 40 µs over 12 h under housekeeping load; oslat max < 20 µs | [F-rhel10-verify] |
| RT guest, Ivy Bridge 2.4 GHz (2016) | min 5, avg 6, max 14 µs (cyclictest in guest) | [F-vanriel2016] |
| RT host + RT guest, 2009, Core2 | host max 70 µs; best guest max 437 µs (15 min) | [F-kiszka2009] |
| OSADL 2023, i7 6-core, RT host, isolated cores 3–5 pinned FIFO 1 | host 26 µs; guest 606 µs and 448 µs in two runs | [F-altenberg2023] |
| OSADL 2023, same, `blocksys` disabling preemption+IRQs on *housekeeping* cores | guest max ≈ 3.8–4.1 ms | [F-altenberg2023] |
| Intel ECI (Xeon, 24 h, stressor VM on other isolated cores) | guest max 290 µs; "Values less than 300us are good, and values less than 100us are great for virtualized environments", bare metal "< 50us" | [F-intel-eci-rt-vms] |

**Formulas**

```
cyclictest run length   = loops × interval        (100e6 × 200 µs = 5.56 h;  86.4e6 × 1 ms = 24 h)  [computed here]
timer latency           = t_wakeup_observed − t_expiry_programmed   (timerlat: IRQ part + thread part)
osnoise availability    = 1 − Σ noise / runtime per period
```

**Open questions**

- A pass/fail number. Inference: the sender's worst-case wake-up latency plus network jitter must be below the
  receiver's buffer headroom. With 128-frame packets at 768 kHz (166.7 µs, computed here), a 300 µs guest spike
  costs two packets of headroom.

**What it means for a build**

- Acceptance gate for the engine VM: run `rtla timerlat top -u -a <T> -c <rt vCPUs> --dma-latency 0` and
  `rtla osnoise top -c <dsp vCPUs>` inside the guest, while the host's housekeeping cores carry the worst load we
  expect (backups, other VMs, compiles). Do it twice per acceptance: once ≥ 5.56 h (OSADL length) and once 12 h
  (Red Hat length). Also run `hwlatdetect --threshold=1 --duration=60m`
  on the bare host first.
- Record IRQ-context and thread-context maxima separately. An IRQ-context spike in the guest that the host's own
  timerlat does not show is a virtualization path (VM exit or host work on behalf of the vCPU).

## Memory locking and page-fault avoidance

**Established**

- `mlockall(MCL_CURRENT|MCL_FUTURE)` locks present and future mappings. `MCL_ONFAULT` (since 4.4) changes this to
  "lock pages when they are faulted in": present pages are locked, but non-present pages are *not* populated. Any
  mmap/sbrk/stack growth beyond `RLIMIT_MEMLOCK` then fails, and stack growth gets SIGSEGV [F-man-mlock].
- **Bootlin's RT recipe** [F-bootlin-rt]:
  - Pre-fault every thread's stack: touch an 8 MiB local buffer in a sub-function, once per thread.
  - Call `mallopt(M_TRIM_THRESHOLD, -1)` to stop the heap from shrinking, and `mallopt(M_MMAP_MAX, 0)` because
    "Once freed, mmapd pages won't be reused".
  - Allocate a huge buffer, touch it and free it, so the brk heap is pre-faulted. Pre-fault each arena in
    multi-threaded programs (`M_ARENA_MAX`).
  - "Beware of fork".
  - "musl doesn't implement mallopt and may use mmap".
  - Trace faults with `trace-cmd record -e page_fault*`.
- **glibc defaults** [F-man-mallopt]:
  - `M_MMAP_THRESHOLD` starts at 128 KiB and is *dynamic*: it rises to the size of a freed block, up to
    `4*1024*1024*sizeof(long)` (32 MiB on 64-bit). Setting `M_TRIM_THRESHOLD`, `M_TOP_PAD`, `M_MMAP_THRESHOLD` or
    `M_MMAP_MAX` disables the dynamic adjustment.
  - `M_MMAP_MAX` defaults to 65536; 0 disables mmap for large allocations.
  - `M_TRIM_THRESHOLD` defaults to 128 KiB; -1 disables trimming.
  - The environment equivalents are `MALLOC_MMAP_MAX_` and `MALLOC_TRIM_THRESHOLD_`.
- **On PREEMPT_RT** `vm.compact_unevictable_allowed` defaults to 0, so compaction does not migrate mlocked pages
  ("in order to avoid a page fault, due to compaction, which would block the task") [F-kdoc-sysctl-vm].

**Formulas**

```
Pages to pre-fault  = ceil(bytes / page_size)
Minor-fault cost at load ≈ N_pages × (fault entry + zeroing of one page)   (zeroing dominates for 2 MiB/1 GiB pages)
```

**What it means for a build**

- Engine start-up order:
  1. `mallopt(M_MMAP_MAX,0)` and `mallopt(M_TRIM_THRESHOLD,-1)` (or explicit huge-page mappings, next section).
  2. `mlockall(MCL_CURRENT|MCL_FUTURE)`, without `MCL_ONFAULT` for the RT process.
  3. Create every thread with an explicit small stack size, then pre-touch it.
  4. Pre-allocate and touch all DSP buffers (filters, FFT work areas, the output ring) *before* the threads take RT
     priority.
- `MCL_ONFAULT` belongs only to helper processes with large sparse mappings.
- Load the track into memory on the housekeeping vCPU, with `MAP_POPULATE` or explicit touching, before the track
  becomes playable. The RT threads must never take a first-touch fault.
- Inference: in a RAM-only guest without swap, no page can be swapped out, but first-touch faults, THP collapse by
  khugepaged and compaction can still stall an RT thread. mlock plus pre-faulting remains necessary.
- If the engine links against musl (a Yocto option), `mallopt` is absent. Use its own arena: a single up-front
  `mmap(MAP_POPULATE|MAP_LOCKED)` region with a bump or pool allocator.

## Huge pages and THP for large in-RAM tracks

**Established**

- **hugetlbfs** pages are reserved at boot with `hugepagesz=<size> hugepages=<n>` (per size, also per NUMA node),
  with `default_hugepagesz=`. Boot reservation is "the most reliable method ... as memory has not yet become
  fragmented" [F-kdoc-hugetlb].
- **THP modes** are `always`/`madvise`/`never`, per size since mTHP (`hugepages-<size>kB/enabled`), and `defrag`
  modes run from `always` to `never`. `MADV_COLLAPSE` collapses synchronously regardless of the `enabled` mode.
  khugepaged runs in the background (`scan_sleep_millisecs`, `pages_to_scan`) [F-kdoc-thp].
- THP's rationale: one fault per 2 MiB (512× fewer kernel entries), and faster and fewer TLB misses, "especially
  with virtualization using nested pagetables". The full benefit needs huge pages in *both* host and guest
  [F-kdoc-thp].
- **Nested paging** makes a TLB miss a two-dimensional walk of up to 24 memory references with 4-level guest and
  host tables [F-bhargava2008].
- **Golden Cove TLB** (the i9-12900K P-core): the optimization manual states only the deltas from Ice Lake, among
  them "Number of entries for 4K pages in the load DTLB increased from 64 to 96" [F-intel-optref]. The Ice Lake
  client table gives:
  - L1 load DTLB: 64 entries for 4K, 32 for 2M/4M, 8 for 1G.
  - STLB: 2048 entries shared across sizes; 2M pages may use 1024 of them and 1G pages the other 1024
    [F-intel-optref].
  - Inference: Golden Cove = that table with the 96-entry 4K L1.
- Red Hat RT-KVM uses 1 GiB host huge pages (`default_hugepagesz=1G`), `<memoryBacking><hugepages/><locked/>`, and
  huge pages in the guest too [F-rhel10-host], [F-rhel10-guest]. The tuned network-latency profile sets
  `transparent_hugepages=never` [F-tuned-netlat]. The realtime-virtual-host script sets `kvm.nx_huge_pages=0`
  [F-tuned-rvh].

**Numbers to use** (computed here)

| Track (10 min, stereo) | Bytes | 4 KiB pages | 2 MiB pages | 1 GiB pages | 4K PTE memory |
|---|---|---|---|---|---|
| 768 kHz, 32-bit | 3 686 400 000 B = 3.43 GiB | 900 000 | 1 758 | 4 | 6.9 MiB |
| 705.6 kHz, 32-bit | 3 386 880 000 B = 3.15 GiB | 826 875 | 1 615 | 4 | 6.3 MiB |
| 768 kHz, 64-bit double | 7 372 800 000 B = 6.87 GiB | 1 800 000 | 3 516 | 7 | 13.7 MiB |
| 44.1 kHz source decoded to 32-bit | 211 680 000 B = 202 MiB | 51 680 | 101 | 1 | 0.4 MiB |
| 192 kHz source decoded to 32-bit | 921 600 000 B = 879 MiB | 225 000 | 440 | 1 | 1.7 MiB |

Playback consumes a 768k/32-bit/stereo stream at 6.144 MB/s, so one 4 KiB page lasts 667 µs and a 2 MiB page
341 ms (computed here).

| TLB level (Golden Cove, inferred) | Reach |
|---|---|
| L1 DTLB 4 KiB (96) | 384 KiB |
| L1 DTLB 2 MiB (32) | 64 MiB |
| L1 DTLB 1 GiB (8) | 8 GiB |
| STLB 4 KiB (2048) | 8 MiB |
| STLB 2 MiB (1024) | 2 GiB |

Two-dimensional walk worst case with 4-level guest and host tables: (4+1)(4+1)−1 = 24 references; with 5-level:
35 (computed here, formula from [F-bhargava2008]).

**Open questions**

- How large is the DSP working set, and how is it accessed? It is the filter coefficient tables, the FFT
  scratch and the history buffers. Inference: the *sequential* track read is TLB-cheap even with 4 KiB pages (one
  walk per 667 µs of output), while the filter and FFT working set (MBs, re-read every block) is where 2 MiB pages
  pay. Measure `dTLB-load-misses` with perf on bare metal; the vPMU is off in the guest ([KVM tuning](kvm-tuning.md)).

**What it means for a build**

- **Host:** back the engine VM with 1 GiB hugetlbfs pages reserved at boot (`hugepagesz=1G hugepages=<n>` on the
  Proxmox command line; VM option `hugepages: 1024`, plus `keephugepages: 1` so a VM restart does not have to find
  fresh 1 GiB pages) [F-pve-qemuserver].
- **Guest:**
  - Reserve 2 MiB, or 1 GiB with the `pdpe1gb` CPU flag, hugetlbfs pages at boot for the track buffers and the DSP
    working set.
  - Map them with `mmap(MAP_HUGETLB|MAP_HUGE_2MB|MAP_POPULATE)` and lock them.
  - Set THP to `never` (or `madvise` with `defrag=never`) and pin khugepaged to vCPU0, or disable it, so no
    background collapse runs on an RT vCPU.
- **Guest RAM budget** must cover the initramfs, two full tracks at the target rate (current + next, 2 × 3.43 GiB
  at 768k/32-bit; double the amount if the engine keeps doubles), the DSP state and the kernel. Inference: give the
  VM 10–16 GiB.

## RAM-only initramfs boot of a minimal kernel

**Established**

- rootfs is "a special instance of ramfs (or tmpfs, if that's enabled)". With `CONFIG_TMPFS` it is tmpfs by default.
  `CONFIG_INITRAMFS_SOURCE` builds the cpio archive into the kernel image. The kernel unpacks it and runs `/init`
  (`rdinit=` overrides it), and initramfs "is not expected to return to the kernel" [F-kdoc-initramfs].
- An external archive passed by the boot loader can supplement the built-in one [F-kdoc-initramfs].

**What it means for a build**

- One kernel image with a built-in initramfs, using `/init` as the engine supervisor or a minimal init. There is no
  root device, no switch_root and no block driver, so the guest has no virtio-blk managed IRQs and no I/O thread.
- Keep the archive small. Inference: the compressed archive and the unpacked tmpfs copy coexist until the archive
  is freed after unpacking, so peak boot RAM is roughly twice the archive's uncompressed size.
- Without a block device, logs leave over the network or a virtio-serial port served by the host's housekeeping
  cores. Never use a printk console on an RT vCPU.
