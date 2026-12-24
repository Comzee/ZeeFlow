# Packet pacing on Linux

## What is established

### What the stream needs (computed here)

The sender emits fixed-size frames at a rate set by the receiver's DAC clock. For 2 channels at 705.6 kHz or
768 kHz, the period between packets is short (table below): 41.7 µs for 32 frames at 768 kHz, 83.3 µs for 64
frames, 166.7 µs for 128 frames. On a 1 Gb/s link a packet occupies the wire for only 1.8 to 12.2 µs, so the
link is idle for 80 to 96 % of every period. The pacing problem is a scheduling problem on the sender, not a
bandwidth problem: wake (or be woken) at a known instant every period, with a tail that the receiver buffer
can absorb.

### hrtimers and `clock_nanosleep(TIMER_ABSTIME)`

- The hrtimer subsystem keeps time in 64-bit nanoseconds (`ktime_t`) and is the mechanism behind
  `clock_nanosleep`, `nanosleep`, POSIX timers and itimers [E2-kdoc-hrtimers]. Once a CPU has switched to
  high-resolution mode, timer events are programmed one-shot on the clock event device rather than rounded to the
  tick [E2-kdoc-highres].
- `clock_nanosleep` with `TIMER_ABSTIME`: "If t is less than or equal to the current value of the clock, then
  clock_nanosleep returns immediately"; the man page recommends absolute sleeps to prevent drift ("Using an
  absolute timer is useful for preventing timer drift") and notes that an absolute sleep can be restarted with
  the same argument after a signal [E2-man-clock-nanosleep]. After expiry "there may still be a delay before the
  CPU becomes free to once again execute the calling thread" [E2-man-clock-nanosleep]: wake-up latency is
  timer-interrupt latency plus scheduling latency.
- **Timer slack.** Each thread has a slack; the timers of `select`, `poll`, `epoll_wait`, `clock_nanosleep`,
  `nanosleep` and `futex` "may be up to the specified number of nanoseconds late (but will never expire
  early)". The default inherited from PID 1 is 50 000 ns. "Timer slack is not applied to threads that are
  scheduled under a real-time scheduling policy" [E2-man-pr-set-timerslack]. In source, `hrtimer_nanosleep`
  arms the sleeper with `hrtimer_set_expires_range_ns(..., current->timer_slack_ns)` [E2-src-hrtimer].
- **PREEMPT_RT detail that matters here.** On PREEMPT_RT, hrtimers not marked for hard-interrupt expiry are
  moved to softirq context. For sleepers there is an explicit rule: "privileged real-time user space applications
  rely on the low latency of hard interrupt wakeups. If the current task is in a real-time scheduling class, mark
  the mode for hard interrupt expiry" (`__hrtimer_setup_sleeper`, `rt_or_dl_task_policy(current)`)
  [E2-src-hrtimer]. So on a PREEMPT_RT kernel a SCHED_OTHER pacing thread's sleep timer expires in the
  timer softirq thread (one more context switch and its priority), while a SCHED_FIFO/SCHED_DEADLINE thread's
  sleep timer is woken from hard-IRQ context. The pacing thread must be RT-class for both reasons (slack and
  hard expiry).
- **Tick, isolation and RCU.** `nohz_full=` stops the tick on listed CPUs "whenever possible" and offloads their
  RCU callbacks; `isolcpus=` (flags `nohz`, `domain`, `managed_irq`) removes CPUs from scheduler load balancing and
  managed-IRQ placement; `rcu_nocbs=`, `irqaffinity=`, `threadirqs` complete the set
  [E2-kdoc-kernel-parameters] [E2-kdoc-no_hz]. A published KVM real-time setup uses exactly
  `isolcpus=3,4,5 rcu_nocbs=3,4,5 nohz_full=3,4,5 irqaffinity=0,1,2` on the host plus vCPU pinning with FIFO
  priority (`<vcpusched scheduler='fifo' priority='1'/>`) [E2-eoss2023-rt-virt].

### Busy-wait / spin on the TSC, and TPAUSE

- The x86 TSC is read by `rdtsc` / `rdtscp`. Linux uses the feature bits `CONSTANT_TSC` ("The TSC rate is
  unchanged with P-states") and `NONSTOP_TSC` ("The TSC does not stop in C-states"), and `TSC_RELIABLE` (sync
  checks skipped) [E2-kdoc-kvm-timekeeping]. Together, constant + nonstop is the "invariant TSC" (CPUID
  80000007H:EDX[8] in Intel's numbering; the SDM itself was not re-read here).
- Kernel options: `tsc=reliable` disables clocksource verification and boot stability checks ("Used to enable
  high-resolution timer mode on older hardware, and in virtualized environment"), `tsc=nowatchdog` disables the
  clocksource watchdog "in situations with strict latency requirements", `tsc=recalibrate` forces recalibration
  against HPET/PM timer when the frequency came from MSR/CPUID 0x15 and warns above 500 ppm difference,
  `tsc_early_khz=` overrides early calibration [E2-kdoc-kernel-parameters].
- A spin loop converts TSC ticks to nanoseconds with the clocksource's `mult/shift` (formula below). A spin on
  `rdtsc` alone has no syscall, no interrupt, and its resolution is one TSC tick (about 0.31 ns at 3.19 GHz).
  Its costs are a full core (or SMT thread) and exposure to preemption: a spin is only as good as the guarantee
  that nothing else runs on that CPU.
- **TPAUSE / UMWAIT** (WAITPKG; present on Alder Lake and exposed to the KVM guest used here, flag `waitpkg`): `tpause`
  waits in C0.1 or C0.2 until a TSC deadline, bounded by `IA32_UMWAIT_CONTROL`'s maximum time, which Linux exposes
  as `/sys/devices/system/cpu/umwait_control/max_time` (100 000 TSC cycles here) and `enable_c02`
  [E2-kdoc-abi-sysfs-cpu]. Measured here (computed here, 20 µs waits, 100 000 samples, loaded guest): spin with
  `pause` was late by p50 15 ns / p99 56 ns; **TPAUSE C0.1 by p50 17 ns / p99 52 ns, the same as a spin**; TPAUSE
  C0.2 by p50 95 ns / p99 2.7 µs. The p99.9 of all three (5.6 to 6.9 µs) and the maxima (27 to 127 µs) are
  preemptions of this non-isolated guest, not properties of the instruction. Inference: TPAUSE C0.1 to a TSC
  deadline gives spin precision while yielding the core's execution resources to its SMT sibling and saving
  power; useful on an isolated P-core.

### Clock reads in a KVM guest: kvm-clock vs TSC vs HPET, and the vDSO

- **x86 vDSO clock modes** in the current kernel are exactly `VDSO_CLOCKMODE_TSC`, `VDSO_CLOCKMODE_PVCLOCK`
  (kvm-clock / Xen) and `VDSO_CLOCKMODE_HVCLOCK` (Hyper-V TSC page)
  (`arch/x86/include/asm/vdso/clocksource.h`) [E2-src-x86-vdso]. HPET and `acpi_pm` have no vDSO mode, so a
  `clock_gettime` with either clocksource is a real system call.
- The pvclock vDSO path reads vCPU 0's `pvclock_vcpu_time_info` under a version seqlock and only works while
  `PVCLOCK_TSC_STABLE_BIT` is set: "We only do pvclock vdso timing at all if PVCLOCK_TSC_STABLE_BIT is set"; if it
  is clear the read returns `U64_MAX` and the vDSO falls back to the syscall [E2-src-x86-vdso]. The structure
  (version, tsc_timestamp, system_time, tsc_to_system_mul, tsc_shift, flags) and the guest's conversion are
  defined in [E2-kdoc-kvm-msr] (formula below). Host and guest each must check `version` is even and unchanged
  across the read [E2-kdoc-kvm-msr].
- **Which clocksource the guest picks.** `kvm-clock` registers with rating 400, but "Invariant TSC exposed by host
  means kvmclock is not necessary: can use TSC as clocksource", so if the guest sees `CONSTANT_TSC` and
  `NONSTOP_TSC` and the TSC is not marked unstable, kvm-clock's rating drops to 299 and the TSC clocksource
  (rating 300 in `arch/x86/kernel/tsc.c`) wins (`arch/x86/kernel/kvmclock.c`) [E2-src-kvmclock]. A general-purpose guest on the same host class shows
  `tsc_known_freq` but neither `constant_tsc` nor `nonstop_tsc`, and runs on `kvm-clock` (observed here), i.e.
  the invariant-TSC CPUID bit is not passed through by default.
- **TSC frequency in a guest.** "KVM guests have to reverse-calculate the TSC frequency from the mul/shift
  information given to them in the KVM clock ... with a corresponding loss of precision"; a 2025 series adopts the
  generic timing leaf CPUID 0x40000010 for KVM as host and guest [E2-lwn1033783]. Whether that series is in a given
  host and guest kernels was not checked (see Open questions).
- **Virtualization caveats** from the KVM timekeeping document: the TSC can be offset per guest; migration to a
  machine with a different TSC rate "may preclude the use of a passthrough TSC"; "Precise timing and delays may
  not be possible in a virtualized system" [E2-kdoc-kvm-timekeeping]. A real-time KVM talk lists "Host
  clocksource change from TSC to !TSC" among latency causes ("Use hardware with stable TSC") and adds two KVM
  knobs for RT: disable periodic kvmclock sync and advance the TSC-deadline timer to compensate for virt
  overhead [E2-vanriel2016-rtkvm].
- **Costs measured here** (computed here, same loaded guest, means over 2 M calls): `clock_gettime(CLOCK_MONOTONIC)`
  through the vDSO with kvm-clock 32.1 ns; the same as a raw syscall 236 ns; `rdtsc` 11.2 ns; `rdtscp` 16.2 ns.
  The syscall figure is the price of any clocksource without a vDSO mode (HPET, acpi_pm). TSC-mode vDSO was not
  measured (switching the clocksource needs root); inference: it is close to `rdtsc` plus a multiply, i.e. below
  the pvclock figure, because pvclock adds a second seqlock and the per-vCPU structure read.

### Kernel-side pacing: `SO_TXTIME`, ETF, taprio, fq

- **`SO_TXTIME`** takes `struct sock_txtime { __kernel_clockid_t clockid; __u32 flags; }` with flags
  `SOF_TXTIME_DEADLINE_MODE` and `SOF_TXTIME_REPORT_ERRORS`; each packet carries its time in an `SCM_TXTIME`
  control message (`include/uapi/linux/net_tstamp.h`) [E2-uapi-net-tstamp] [E2-man-tc-etf].
- **ETF qdisc** (Earliest TxTime First): buffers packets in an rb-tree ordered by txtime and hands each to the
  device `delta` ns before its txtime; "The etf qdisc will drop any packets with a txtime in the past, or if a
  packet expires while waiting for being dequeued"; `deadline_mode` turns txtime into a deadline; `offload`
  enables the NIC's "Launch Time"; ETF "is meant to be installed under another qdisc that maps packet flows to
  traffic classes" such as mqprio [E2-man-tc-etf]. In current source ETF accepts **only** `CLOCK_TAI`
  ("Invalid clockid. CLOCK_TAI must be used") and requires each socket's clockid to match; for offload the
  system clock must be synchronized to the NIC's PHC [E2-src-sch-etf] [E2-tsn-docs-qdiscs].
- **Choosing `delta`.** The TSN documentation project: run cyclictest under the real load for about an hour; the
  maximum latency "is a good aproximation of the minimum value that should be used as ETF delta", e.g. a 94 µs
  maximum leads to delta ≈ 100 µs; the examples use 500 µs [E2-tsn-docs-qdiscs]. A measurement study chose
  200 µs, citing 175 µs found best on a similar system [E2-kempf2025quicpacing].
- **taprio** (802.1Qbv gate schedules): `flags 0x1` is txtime-assist (taprio sets txtimes and uses ETF and
  LaunchTime underneath, for NICs like the i210 without full Qbv offload), `0x2` full offload (clock is then the
  NIC's PHC); `txtime-delay` must exceed ETF's delta [E2-man-tc-taprio] [E2-tsn-docs-qdiscs].
- **NIC LaunchTime support in mainline drivers.** `igb`: "Launchtime offloading is only supported by i210
  controller" and "only supported by queues 0 and 1" (`igb_offload_txtime`); igb's SR-IOV code covers only
  82576 and i350, so the i210 has no VFs [E2-src-igb]. `igc` (i225/i226) computes the descriptor launch time
  relative to the current Qbv cycle (`base_time`, `cycle_time`) from `ktime_get_clocktai` and warns that a
  packet whose txtime falls within 5 µs of the end of a cycle "may not be honoured" [E2-src-igc].
- **fq qdisc**: a per-flow pacer for local traffic, non-work-conserving, honoring `SO_MAX_PACING_RATE` and, since
  Linux 4.20, Earliest Departure Time stamps in `skb->tstamp` [E2-man-tc-fq]. Source shows it accepts monotonic,
  TAI or realtime stamps (converting to monotonic), keeps a `horizon` of 10 s, and arms its watchdog with
  `timer_slack = 10 * NSEC_PER_USEC` ("10 usec of hrtimer slack") by default [E2-src-sch-fq]. So fq pacing
  precision is bounded by 10 µs slack unless that parameter is lowered.
- **Published comparison.** On real hardware with a passive fiber tap (timestamp resolution below 2 ns), the
  standard deviation of (expected − actual) send time was 0.27 ms for ETF with LaunchTime offload and 0.28 ms
  without, 0.12 ms with fq, and 0.94 ms with no qdisc; the authors "do not consider the LaunchTime feature to be
  beneficial for pacing" and cite another group with the same experience [E2-kempf2025quicpacing]. Caveat: that is
  a QUIC stack in user space with its own timers; the metric includes the application's scheduling error, and
  server and sniffer clocks were not synchronized. It does not mean LaunchTime cannot place a packet within
  nanoseconds; it means the end-to-end jitter was dominated by something else.
- **A third way: make the wire the clock.** A 2026 NSDI paper modifies the Raspberry Pi 4 Ethernet driver (GENET,
  BCM2711, the same MAC as the CM4) to keep a continuous line-rate stream of fixed-size filler frames and replace
  fillers with real frames at exact slot positions. It reports **3.7 ns** inter-arrival jitter at the MAC versus
  **480.1 ns** for the stock GENET driver and 7.7 ns for hardware-offloaded (LaunchTime-class) approaches, a median
  driver transmit-path delay of 7 µs versus 11 µs, and that the stock driver sending through a raw socket "requires
  700-byte packets to reach line-rate and exhibits full CPU utilization across all packet sizes"
  [E2-xue2026keepon]. It needs a first-hop switch that drops the fillers and gives up the link to the scheme.

### Receive side: busy polling and interrupt coalescing

- Busy polling: "allows a user process to check for incoming packets before the device interrupt fires",
  trading CPU for latency; enabled per socket with `SO_BUSY_POLL` or globally by `net.core.busy_read` /
  `net.core.busy_poll`; there is an io_uring NAPI busy-poll API and a threaded NAPI busy-poll mode in which a
  kthread polls one NAPI continuously ("this will keep the CPU core busy with 100% usage")
  [E2-kdoc-napi]. `busy_read` is "Approximate time in us to busy loop waiting for packets on the device queue";
  "a value of 50 is recommended" if set globally; default 0 [E2-kdoc-sysctl-net]. `SO_PREFER_BUSY_POLL` with
  `napi_defer_hard_irqs` and `gro_flush_timeout` (or `irq-suspend-timeout`) lets an application keep device IRQs
  masked while it polls [E2-kdoc-napi].
- Interrupt coalescing (`ethtool -C`): NAPI "does not perform any explicit event coalescing by default"; batching
  comes from the device's IRQ coalescing, and `gro_flush_timeout` / `napi_defer_hard_irqs` give software
  coalescing [E2-kdoc-napi]. Adaptive moderation is the kernel's DIM library [E2-kdoc-net-dim]. The receiver's
  GENET driver supports `rx-usecs`, `rx-frames` and adaptive RX (`ETHTOOL_COALESCE_RX_USECS |
  ETHTOOL_COALESCE_MAX_FRAMES | ETHTOOL_COALESCE_USE_ADAPTIVE_RX`), rejects `rx-usecs = 0` together with
  `rx-frames = 0`, and limits `rx-usecs` to the 16-bit DMA timeout field (`DMA_TIMEOUT_MASK * 8 + 1`)
  [E2-src-bcmgenet].
- The receiver's PHY: mainline has IEEE 1588 support for the BCM54210E family (`bcm-phy-ptp.c`), but it
  timestamps **only PTPv2 event messages** (filters `HWTSTAMP_FILTER_PTP_V2_*`; the RX hook parses a PTP header)
  [E2-src-bcm-phy-ptp]. GENET itself only calls `skb_tx_timestamp` (software) [E2-src-bcmgenet]. Audio frames on
  the receiver can therefore get software timestamps only. (That the CM4's PHY is a BCM54210PE is from the
  module's datasheet, not re-read here.)

### virtio-net, vhost-net, vhost-user, macvtap, SR-IOV, passthrough

- **Path.** With vhost-net, a received frame goes host NIC IRQ → host softirq/NAPI → bridge or macvtap → the
  per-device vhost kthread → virtual interrupt into the guest → guest NAPI. "A couple of context switches may take
  place before a packet finally reaches the guest VM"; on PREEMPT_RT IRQ threads run SCHED_FIFO 90 but softirq and
  vhost threads are SCHED_OTHER by default, so the author raised the vhost thread to SCHED_FIFO
  [E2-linaro2023-tsn-vm] (engineering blog of an industry consortium; the measurements are its own).
- **Measured (that blog, ARM board, PREEMPT_RT host and guest, isolated CPU, 1 ms period):** all bridge types
  (tap + bridge, macvtap, XDP bridge, OVS, OVS + AF_XDP via vhost-user) were "just 7-27 microseconds behind VFIO"
  (passthrough) on average without load and 31-52 µs under netperf load; jitter (standard deviation) worsened by
  2-5 µs; most samples under 100 µs but "a not small number of samples exceeds 200 microseconds, even reaching
  nearly 400" [E2-linaro2023-tsn-vm]. No configuration had a clear advantage over the others.
- **Another measurement (LPC 2024 slides):** 99th-percentile UDP round-trip 327 µs with virtio-net versus 236 µs
  with a virtual VF, container in a VM to an external host [E2-lpc2024-netvirt-overhead].
- **Scheduling latency inside RT KVM guests.** Best published case: cyclictest in a tuned RHEL 7 RT guest, min
  5 µs, average 6 µs, **max 14 µs**, with host partitioning (isolcpus, nohz_full, dedicated cores) and guest
  partitioning; the same talk warns that emulation exits "can take hundreds of microseconds"
  [E2-vanriel2016-rtkvm]. An OSADL evaluation (i7, 6 cores, PREEMPT_RT host and guest, 3 isolated and pinned
  cores, FIFO vCPUs): host max 26 µs, **guest max 606 µs and 448 µs** in two runs ("More than 20 times longer than
  host latency"), and about 4 ms in both host and guest while a block-I/O/syscall stressor ran on the host's
  non-isolated cores, attributed to shared hardware resources (caches) [E2-eoss2023-rt-virt]. A 2011 talk covers
  the early RT-KVM setups [E2-kiszka2011-rtkvm].
- **Halt polling** shortens vCPU wake-ups: the host polls before descheduling a halted vCPU (`halt_poll_ns`)
  [E2-kdoc-kvm-halt-polling]; inside the guest, the `cpuidle_haltpoll` driver polls before HLT
  (`guest_halt_poll_ns` default 200 000 ns, grow/shrink factor 2, start 50 000 ns) [E2-kdoc-guest-halt-polling].
  `idle=poll` avoids HLT entirely [E2-kdoc-kernel-parameters]; the RT-KVM talk notes a guest "could be run with
  idle=poll", which makes the vCPU use 100 % of a host CPU [E2-vanriel2016-rtkvm].
- **vhost-user** moves the backend into a user-space poll-mode switch (DPDK/OVS) on host cores; **SR-IOV VF** or
  **PCI passthrough (VFIO)** removes the host from the data path. The i210 has LaunchTime but no SR-IOV; an i210 or
  i225/i226 would have to be passed through whole to give the guest LaunchTime [E2-src-igb] [E2-src-igc].

## Formulas

```
Packet schedule (drift-free, absolute):           t_k = t_0 + k * N / f_s'
  N = frames per packet, f_s' = sender's estimate of the receiver's DAC rate
Rate trim from receiver feedback (ppm error e):   f_s' = f_s * (1 + e * 1e-6)   (change only via t_0 re-anchor
                                                   or a slow slew, never by jumping t_k)
Wake lateness:                                     L = t_wake - t_k >= 0
  SCHED_OTHER:  L <= slack + irq latency + sched latency   (slack default 50 us)
  SCHED_FIFO:   L <= irq latency + sched latency            (slack ignored; hard hrtimer expiry on RT)
Hybrid sleep + spin:  sleep (TIMER_ABSTIME) to t_k - D, then spin/TPAUSE on TSC to t_k
  choose D >= q_99.99(L_sleep); CPU fraction spent spinning ~ (D - E[L_sleep]) / P,  P = N / f_s
TSC -> ns (clocksource):       ns = ((tsc - tsc_0) * mult) >> shift
kvm-clock (guest, per msr.rst):
  d = tsc - tsc_timestamp;  d = (tsc_shift >= 0) ? d << tsc_shift: d >> -tsc_shift
  t = ((d * tsc_to_system_mul) >> 32) + system_time      (retry while version odd or changed)
ETF:  dequeue at txtime - delta; drop if txtime < now at enqueue or if it expires queued
      delta >= max(cyclictest latency under real load) + margin          [TSN docs]
taprio txtime-assist:  txtime-delay > etf delta
Receiver buffer to ride out sender jitter J_pp (peak-to-peak arrival jitter, s):
  B_frames >= f_s * J_pp + N           (inference; plus margin for resend round trips)
Wire time of one frame at R b/s:  T_wire = 8 * (payload + 18 + hdr + 20) / R
  18 = Ethernet header + FCS, 20 = preamble/SFD + IFG, hdr = 0 (raw L2) or 48 (IPv6 + UDP)
```

## Numbers

**Packet timing for 2 channels (computed here, 1 Gb/s, 1500-byte MTU):**

| f_s | bytes/sample | frames/pkt | transport | payload B | pkt/s | period µs | wire µs | Mb/s on wire |
|---|---|---|---|---|---|---|---|---|
| 768 000 | 4 | 32 | IPv6/UDP | 256 | 24 000 | 41.67 | 2.74 | 65.7 |
| 768 000 | 4 | 64 | IPv6/UDP | 512 | 12 000 | 83.33 | 4.78 | 57.4 |
| 768 000 | 4 | 128 | IPv6/UDP | 1024 | 6 000 | 166.67 | 8.88 | 53.3 |
| 768 000 | 4 | 180 | IPv6/UDP | 1440 | 4 266.7 | 234.37 | 12.21 | 52.1 |
| 768 000 | 3 | 128 | raw L2 | 768 | 6 000 | 166.67 | 6.45 | 38.7 |
| 705 600 | 4 | 64 | IPv6/UDP | 512 | 11 025 | 90.70 | 4.78 | 52.7 |
| 705 600 | 4 | 128 | IPv6/UDP | 1024 | 5 512.5 | 181.41 | 8.88 | 49.0 |
| 705 600 | 3 | 240 | IPv6/UDP | 1440 | 2 940 | 340.14 | 12.21 | 35.9 |

Maximum frames per 1500-byte MTU: 4-byte samples 187 (raw L2) / 181 (IPv6+UDP); 3-byte samples 250 / 242.

**Clock-read and wake-up costs:**

| Item | Value | Source |
|---|---|---|
| `clock_gettime` vDSO, kvm-clock, KVM guest on i9-12900K | 32.1 ns/call | computed here |
| `clock_gettime` raw syscall (what HPET/acpi_pm cost) | 236 ns/call | computed here |
| `rdtsc` / `rdtscp` in the same guest | 11.2 / 16.2 ns | computed here |
| TSC frequency seen by the guest | about 3.187 GHz | computed here |
| Default timer slack (SCHED_OTHER) | 50 000 ns | [E2-man-pr-set-timerslack] |
| Abs. sleep 200 µs period, slack 50 µs, SCHED_OTHER, loaded guest: lateness p50 / p99 | 64.3 µs / 2.23 ms | computed here |
| Same, slack 1 ns: p50 / p99 | 11.6 µs / 2.44 ms | computed here |
| Sleep to T−50 µs then spin on `clock_gettime`: p50 / p99 | 13 ns / 1.12 ms | computed here |
| Spin+`pause` / TPAUSE C0.1 / TPAUSE C0.2 to a TSC deadline, p50 / p99 | 15/56, 17/52, 95/2672 ns | computed here |
| cyclictest max, tuned RT KVM guest (Ivy Bridge) | 14 µs (avg 6, min 5) | [E2-vanriel2016-rtkvm] |
| cyclictest max, RT host / RT KVM guest (i7, isolated, pinned) | 26 µs / 448-606 µs | [E2-eoss2023-rt-virt] |
| cyclictest max with host I/O stressor (host and guest) | about 4 ms | [E2-eoss2023-rt-virt] |
| fq default hrtimer slack / horizon | 10 µs / 10 s | [E2-src-sch-fq] |
| ETF delta: TSN docs example / study choice / literature best | 500 / 200 / 175 µs | [E2-tsn-docs-qdiscs] [E2-kempf2025quicpacing] |
| Send-time std. dev.: no qdisc / fq / ETF / ETF+LaunchTime | 0.94 / 0.12 / 0.28 / 0.27 ms | [E2-kempf2025quicpacing] |
| igc: window before Qbv cycle end where launch time may not hold | 5 µs | [E2-src-igc] |
| GENET (BCM2711) inter-arrival jitter at MAC: stock / line-rate filler / HW offload | 480.1 / 3.7 / 7.7 ns | [E2-xue2026keepon] |
| GENET driver TX path median delay: stock / modified | 11 / 7 µs | [E2-xue2026keepon] |
| virtio bridges vs VFIO, added mean latency: idle / under load | 7-27 / 31-52 µs | [E2-linaro2023-tsn-vm] |
| virtio bridges, worst case seen | about 400 µs | [E2-linaro2023-tsn-vm] |
| p99 UDP RTT virtio-net / virtual VF | 327 / 236 µs | [E2-lpc2024-netvirt-overhead] |
| `busy_read` recommended global value | 50 µs | [E2-kdoc-sysctl-net] |
| guest haltpoll default max poll | 200 µs | [E2-kdoc-guest-halt-polling] |
| Raspberry Pi 4B, RT kernel 4.19, cyclictest max under hackbench / best | about 80 µs / 50 µs (avg 8) | [E2-wang2020-pasj-rpi-rt] |
| Raspberry Pi 5, RT vs stock kernel, max under stress | 124 µs vs 36 802 µs (avg 5.91 vs 14.69) | [E2-dewit2024-ospert] |

(The computed-here sleep tails are a loaded, unisolated, SCHED_OTHER guest and say nothing about a tuned real-time
VM except that slack and load dominate; the p50 differences are the useful part.)

## What it means for a build

- Give the engine guest **invariant TSC** (QEMU/Proxmox CPU flag `+invtsc`; such a guest cannot be live-migrated). Then the
  guest selects the TSC clocksource over kvm-clock by rating [E2-src-kvmclock], the vDSO uses the plain TSC mode
  [E2-src-x86-vdso], and a pacing loop can use `rdtsc` directly with the kernel's own mult/shift. Keep
  `tsc=reliable` and `tsc=nowatchdog` in mind for the guest command line, after checking dmesg for TSC warnings.
- The pacing thread is **SCHED_FIFO** (or SCHED_DEADLINE) on an isolated, pinned vCPU that maps 1:1 to an isolated
  host **P-core**: on PREEMPT_RT that alone gives hard-IRQ hrtimer expiry and zero slack [E2-src-hrtimer]
  [E2-man-pr-set-timerslack]. Never leave it SCHED_OTHER (50 µs slack and softirq expiry).
- Pace with an absolute schedule: `clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME)` to t_k − D, then TPAUSE C0.1
  (or spin) on the TSC to t_k, then `sendmsg`. Start with D = 50 µs and set it from the measured tail (Open
  question 1). With 32 to 64 frames per packet the period (42 to 91 µs) is close to D, so the thread is in practice
  a spinner: plan a whole P-core for it.
- Do **not** count on ETF or LaunchTime inside the guest: virtio-net has no launch time, ETF demands CLOCK_TAI and
  a PHC sync for offload [E2-src-sch-etf], and the host path adds tens of µs of mean delay and hundreds of µs of
  outliers [E2-linaro2023-tsn-vm]. Size the receiver buffer for the host path's worst case, not the guest's
  wake-up precision.
- If the host path proves to be the dominant jitter, the ranked options are: vhost thread pinned and SCHED_FIFO;
  macvtap instead of a bridge; then PCI passthrough of a dedicated NIC to the engine VM (removes vhost entirely;
  an i210 or i226 also brings LaunchTime).
- On the receiver, prefer receive-side robustness over send-side perfection: one packet per 42 to 167 µs is easy
  for the CM4; set GENET RX coalescing explicitly (`ethtool -C rx-usecs`, `rx-frames`, adaptive off) so batching
  is a known number, and timestamp arrivals in software to measure jitter.
- Use fq (or nothing) on the engine's egress for other traffic; if fq is used for the audio flow, lower its
  `timer_slack` from 10 µs [E2-src-sch-fq]. Do not use GSO for the audio socket (it batches departures).
