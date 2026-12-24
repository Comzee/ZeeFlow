# Tuning a virtual machine for real-time audio

## vCPU pinning on a hybrid i9-12900K-class host

**Established**

- **i9-12900K** [F-intel-ark]:
  - 16 cores: 8 Performance-cores (with HT) and 8 Efficient-cores, 24 threads.
  - P-core base/max turbo 3.2/5.1 GHz; E-core base/max 2.4/3.9 GHz; Turbo Boost Max 3.0 5.2 GHz.
  - 30 MB Intel Smart Cache; "Intel® Thread Director: Yes".
- **Thread Director / HFI in Linux.** The kernel's HFI driver reads per-CPU performance and efficiency capabilities
  (0–255) and *relays* updates to user space through thermal netlink, throttled to once per jiffy. Updates arrive as
  package thermal interrupts [F-kdoc-hfi]. The driver notes: "On most systems, all CPUs in the package receive a
  package-level thermal interrupt when there is an HFI update" [F-src-intel-hfi]. In v7.4-rc5 neither the HFI driver
  nor `init/Kconfig` contains Thread Director classes (no `IPC_CLASSES`). Inference: mainline does not use ITD
  per-task classification for scheduling.
- **KVM on hybrid hosts.** "Hybrid PMUs don't play nice with virtualization ... Disable vPMU support for hybrid
  PMUs" (`enable_pmu = false` when `X86_FEATURE_HYBRID_CPU`) [F-src-kvm-pmu]. Guests on the test machine have no perf
  counters.
- **Red Hat pinning rules** [F-rhel10-verify], [F-rhel10-guest], [F-rhel10-host]:
  - One exclusive, isolated host core per RT vCPU.
  - Siblings of a physical core get the same role (RT or housekeeping), and both go to the same VM.
  - Keep core 0 for housekeeping: "Core 0 must always be set as a housekeeping core".
  - Pin the emulator threads to housekeeping (`<emulatorpin>`).
  - vCPUs and the emulator run at FIFO 1.
- **Intel ECI pinning** [F-intel-eci-rt-vms]: vCPU0 (guest housekeeping) at FIFO 1, the RT vCPUs at FIFO 10, the
  emulator on 4 separate CPUs, `host-passthrough` with `migratable='off'` and `tsc-deadline` required, locked memory,
  `nosharepages`, `pmu off`, no balloon, optional CAT.
- **SMT:** "Avoid SMT to prevent your hardware thread from being 'preempted' by another one" [F-kdoc-cpu-isolation].
  Red Hat's tested hosts run with SMT disabled or with siblings of the same role [F-rhel10-guest], [F-vanriel2016].

**Numbers to use**

| Resource | i9-12900K | Note |
|---|---|---|
| P-cores / threads | 8 / 16 | the cores for RT vCPUs (inference) |
| E-cores / threads | 8 / 8 | housekeeping, other VMs, QEMU emulator/IO threads (inference) |
| L2 total | 14 MB | [F-intel-ark] snippet; per-core split not confirmed here |
| L3 | 30 MB shared | [F-intel-ark] |
| vPMU in guests | off on hybrid | [F-src-kvm-pmu] |

**Open questions**

- How does Linux number the test machine's logical CPUs? Inference to verify: on Alder Lake-S, CPUs 0–15 are usually the
  P-core threads, with sibling pairs (0,1)…(14,15), and 16–23 are the E-cores. Check with `lscpu -e` and
  `/sys/devices/system/cpu/cpu*/topology/core_cpus_list` before writing any affinity [F-kdoc-abi-cpu].
- Which two P-cores are the Turbo Boost Max 3.0 "favored" cores? Inference: with turbo disabled or the frequency
  fixed for determinism ([real-time Linux](realtime-linux.md#preempt_rt-in-mainline), [F-kdoc-rt-kconfig]), it does not matter. Keep it in mind if turbo stays on.
- Does the 12900K support L2 or L3 CAT? Intel ECI says to check the RDT processor list [F-intel-eci-rt-vms]. Look
  for `cat_l3`/`cat_l2` in `/proc/cpuinfo`.

**What it means for a build** (inference, to be checked against the real topology)

- Housekeeping: P-core 0 (CPUs 0,1) and all E-cores (16–23) for the hypervisor, the other VMs and every QEMU non-vCPU
  thread of the engine VM.
- RT vCPUs: one per P-core, on the first thread of P-cores 2–5 (CPUs 4, 6, 8, 10). The siblings (5, 7, 9, 11) stay
  isolated and idle, or HT is switched off with `nosmt`. P-cores 6–7 stay in reserve or go to another isolated
  workload.
- Never put an engine vCPU on an E-core. The guest sees one CPU model and would treat a 3.9 GHz Gracemont core as
  equal to a 5.1 GHz Golden Cove core. Inference: the run-time per block would then depend on placement and break
  the DSP budget.
- Give the engine VM 4 vCPUs: vCPU0 for guest housekeeping (NIC IRQ, loader, logging), vCPU1 for the pacer/sender,
  vCPUs 2–3 for DSP workers. On the host, run the vCPUs at FIFO 1–10 as in RH/ECI. Host ksoftirqd, ktimers and rcuc
  get FIFO 2–4 as in tuned's realtime-virtual-host groups [F-tuned-rvh], so that host kernel work the vCPU waits for
  is not starved. Kiszka's livelock example shows why: the hrtimer thread must outrank QEMU [F-kiszka2009].

## Halt polling, guest haltpoll, idle=poll

**Established**

- **Host halt polling.** After a guest HLT, KVM polls for a wake-up source before scheduling out. This is per-vCPU
  adaptive and starts at `halt_poll_ns_grow_start`=10000 ns. Defaults: grow ×2, shrink ÷2, `halt_poll_ns` =
  `KVM_HALT_POLL_NS_DEFAULT`, which is 200000 ns on x86. The gain is "a trip through the scheduler, normally on the
  order of a few micro-seconds". `KVM_CAP_HALT_POLL` overrides it per VM [F-kdoc-halt-polling],
  [F-src-kvm-host-h].
- **Guest haltpoll.** The `cpuidle-haltpoll` driver with the haltpoll governor polls *inside* the guest:
  `guest_halt_poll_ns` 200000, grow 2, shrink 2, grow_start 50000, allow_shrink Y. It avoids the VM exit, and the
  POLL flag lets remote vCPUs skip the wake-up IPI [F-kdoc-guest-haltpoll]. It loads only when the host sets
  `KVM_HINTS_REALTIME` (or with `force=1`), and not when `idle=` is given [F-src-cpuidle-haltpoll]. When enabled it
  writes `MSR_KVM_POLL_CONTROL`=0, which turns off host-side polling for that vCPU [F-src-guest-kvm],
  [F-kdoc-kvm-msr].
- **`idle=poll` in the guest.** The vCPU never halts and spins "until an event arrives" [F-kdoc-rt-hardware]. Van Riel
  lists it as the way to keep a high-priority vCPU on its CPU, at the cost of 100 % host CPU [F-vanriel2016].

**Formulas**

```
Wake-up latency (idle vCPU) ≈ { idle=poll:           ~interrupt delivery only (no VM entry/exit)
                               { guest haltpoll hit:  poll exit (no VM exit)
                               { host halt poll hit:  VM exit + poll + VM entry
                               { miss:                VM exit + schedule out + wakeup + schedule in + VM entry
```

**What it means for a build**

- RT vCPUs: use `idle=poll` in the guest, *or* `kvm-hint-dedicated` plus `cpuidle-haltpoll` with
  `guest_halt_poll_ns` raised above the pacer's period (e.g. 400 µs for 166.7 µs frames) and `allow_shrink=N`.
  Inference: since each RT vCPU owns an isolated physical core anyway, `idle=poll` is the simplest deterministic
  choice. Its only costs are power and heat, and it slows a sibling hyperthread if one shares the core.
- The housekeeping vCPU0 can use the default haltpoll.

## kvm-hint-dedicated, kvm_pv_unhalt, steal time

**Established**

- `KVM_HINTS_REALTIME` (CPUID 0x40000001 EDX bit 0): "vCPUs are never preempted for an unlimited time allowing
  optimizations" [F-kdoc-kvm-cpuid]. QEMU names it `kvm-hint-dedicated` [F-qemu-cpu]. With the hint, a Linux guest:
  - disables PV spinlocks ("PV spinlocks disabled with KVM_HINTS_REALTIME hints") and uses native qspinlock;
  - disables PV TLB flush and PV sched-yield;
  - loads `cpuidle-haltpoll` [F-src-guest-kvm], [F-src-cpuidle-haltpoll].
- `KVM_FEATURE_PV_UNHALT` is the PV spinlock wake-up (bit 7). Proxmox adds `+kvm_pv_unhalt` and `+kvm_pv_eoi` to
  every x86 KVM guest by default [F-kdoc-kvm-cpuid], [F-pve-cpuconfig]. With the realtime hint, the guest ignores
  PV spinlocks anyway [F-src-guest-kvm].
- **Steal time.** `MSR_KVM_STEAL_TIME` is a per-vCPU structure (`steal`, `preempted`) that the host fills in
  [F-kdoc-kvm-msr]. Inference: with a dedicated isolated pCPU, guest `/proc/stat` steal should stay at 0 on RT
  vCPUs. Any increase is a direct measure of host preemption and is a cheap always-on health check.

**What it means for a build**

- Expose `kvm-hint-dedicated=on` to the engine VM. Monitor per-vCPU steal from the guest (vCPU0 logs it once per
  track) as a regression signal.

## Host isolation, emulator and I/O thread placement, Proxmox `affinity`

**Established**

- Proxmox's `affinity` option: "the physical CPU cores that are used to run the VM's vCPUs. Peripheral VM processes,
  such as those for I/O, are not affected" [F-pve-qm]. In qemu-server it is implemented by launching QEMU as
  `/usr/bin/taskset --cpu-list --all-tasks <affinity> kvm ...` [F-pve-qemuserver]. Inference from the code: all
  threads QEMU creates (vCPUs, main loop, iothreads, worker pools) inherit one *shared* mask. Proxmox has no
  per-vCPU 1:1 pinning, no emulator pinning and no vCPU RT priority. The doc's "peripheral processes" are separate
  processes (e.g. swtpm), not QEMU's own threads.
- QEMU exposes each vCPU's host thread id via QMP `query-cpus-fast` (`thread-id`) and iothreads via
  `query-iothreads` [F-qemu-qapi-machine]. Proxmox runs a VM `hookscript` at `pre-start` and `post-start`
  [F-pve-qemuserver].
- In the OSADL KVM test, the host ran `isolcpus=3,4,5 rcu_nocbs=3,4,5 nohz_full=3,4,5 irqaffinity=0,1,2` and
  `vcpusched fifo 1`. With preemption and IRQs blocked on the *housekeeping* cores, the guest on the isolated cores
  still saw about 4 ms latencies [F-altenberg2023]. Inference: guest timer and IPI paths, or QEMU threads, still
  depended on the housekeeping CPUs in that setup. Host housekeeping must itself be kept responsive (an RT host
  kernel, no long IRQ-off sections).
- The tuned realtime-virtual-host script sets the kvm module options `kvmclock_periodic_sync=0`, `nx_huge_pages=0`
  and (Intel) `ple_gap=0` [F-tuned-rvh].
  - Van Riel explains the first: "Applying host ntp adjustments into guest causes latency" [F-vanriel2016].
  - `ple_gap=0` disables pause-loop exiting, which only helps overcommitted vCPUs.
  - `nx_huge_pages` is the iTLB-multihit workaround: "auto: Deploy workaround based on the presence of
    X86_BUG_ITLB_MULTIHIT" [F-kdoc-kparams].
- Red Hat's RT host also needs a real-time host kernel (`kernel-rt`), the `realtime-virtual-host` profile and a
  low-latency BIOS (C-states and C1E off) [F-rhel10-host].
- Intel ECI's BIOS list for Core parts [F-intel-eci-rt-vms]:
  - Hyper-Threading, SpeedStep, Turbo and C-states off.
  - Lowest GT frequency, RC6 off.
  - SA GV fixed high.
  - PCIe and DMI ASPM off.
  - USB Periodic SMI off.
  - VT-x and VT-d on when virtualizing.

**Open questions**

- Does Proxmox's kernel provide `CONFIG_NO_HZ_FULL`, `CONFIG_RCU_NOCB_CPU` and a usable `isolcpus`? Is a PREEMPT_RT
  Proxmox host kernel available or supportable? Not verified. Check `/boot/config-$(uname -r)` on the host. All the
  published RT-KVM numbers above used an RT host kernel.
- Is `itlb_multihit` "Not affected" on this CPU (`/sys/devices/system/cpu/vulnerabilities/itlb_multihit`)? If so,
  `nx_huge_pages=auto` already leaves the workaround off.

**What it means for a build**

- Do **not** rely on `affinity:` alone for the engine VM. Use a Proxmox `hookscript` (post-start) that does the
  following:
  1. Queries QMP `query-cpus-fast`.
  2. Runs `taskset -p -c <pcpu>` on each vCPU thread (1:1) and `chrt -f -p <prio>` on it.
  3. Moves all other QEMU threads (main loop, iothreads, workers, `vhost-*`) to the E-core housekeeping set.
  `affinity:` can still hold the whole process to the union mask at launch.
- Host command line, with the P-core thread numbers to be verified: `isolcpus=managed_irq,domain,4-15
  nohz_full=4-15 rcu_nocbs=4-15 rcu_nocb_poll irqaffinity=0-3,16-23 skew_tick=1 tsc=reliable nosoftlockup
  nowatchdog intel_idle.max_cstate=1 processor.max_cstate=1 hugepagesz=1G hugepages=<n>`. Use either `nosmt` or
  idle siblings. Add the kvm module options `kvmclock_periodic_sync=0 ple_gap=0`.
- Set the BIOS per the ECI list. Keep VT-d on, which posted interrupts need.

## CPU model, invariant TSC and the migration restriction

**Established**

- QEMU marks `invtsc` (CPUID 0x80000007 EDX bit 8) as an *unmigratable* flag. If invtsc is exposed and no explicit
  `tsc-frequency` is set, QEMU registers a migration blocker: "State blocked by non-migratable CPU device (invtsc
  flag)" [F-qemu-cpu], [F-qemu-kvm].
- In the guest, if `CONSTANT_TSC` and `NONSTOP_TSC` are present and the TSC is not marked unstable, kvm-clock's
  rating drops to 299: "Invariant TSC exposed by host means kvmclock is not necessary: can use TSC as clocksource"
  [F-src-kvmclock].
- Red Hat requires the `tsc-deadline` feature for RT guests (`<cpu mode='host-model'>` with
  `<feature policy='require' name='tsc-deadline'/>`) [F-rhel10-guest]. ECI uses `host-passthrough`, `migratable='off'`
  [F-intel-eci-rt-vms]. Proxmox's documentation says to use type `host` "if you don't care about live migration"
  [F-pve-qm].
- Proxmox per-VM CPU flags are limited to a short list (`nested-virt`, `md-clear`, `pcid`, `spec-ctrl`, `ssbd`,
  `ibpb`, `virt-ssbd`, `amd-ssbd`, `amd-no-ssb`, `pdpe1gb`, `hv-tlbflush`, `hv-evmcs`, `aes`) [F-pve-cpuflags].
  Custom models in `/etc/pve/virtual-guest/cpu-models.conf` accept arbitrary flags [F-pve-cpu-models],
  [F-pve-cpuconfig]. `reported-model` may name any model in Proxmox's list, which includes `host`
  [F-pve-cpuconfig].

**What it means for a build**

- Define a custom model, e.g. `cpu-model: rt-engine` with `reported-model host`, `flags
  +invtsc;+kvm-hint-dedicated;+pdpe1gb`, `phys-bits host`. Set the VM to `cpu: custom-rt-engine`. Verify the final
  QEMU line with `qm showcmd <vmid>`.
- A VM set up this way cannot live-migrate, so disable automatic migration for it.
- In the guest, check `clocksource=tsc` in `/sys/devices/system/clocksource/clocksource0/current_clocksource` and
  add `tsc=reliable` so no watchdog runs. The pacer can then read the TSC directly (vDSO `clock_gettime`) without a
  kvm-clock indirection.

## Posted interrupts and the network path

**Established**

- VT-d interrupt posting: "if the target virtual processor is running on any logical processor, hardware can
  directly deliver external interrupts to the virtual processor without any VMM intervention". Interrupts for a
  preempted vCPU are accumulated. For a halted vCPU, or an interrupt "qualified as requiring real-time processing",
  hardware transfers control to the VMM [F-vtd-spec]. KVM on Intel has the module options `enable_apicv`,
  `enable_ipiv` and `enable_device_posted_irqs` [F-src-vmx].
- The RT hardware doc: emulated or virtio devices "require a counterpart on the host"; passthrough or SR-IOV avoids
  it [F-kdoc-rt-hardware]. Van Riel: emulation "can take hundreds of microseconds" [F-vanriel2016].

**Open questions**

- Do the host's VT-d unit and the NIC we would pass through support posted interrupts? Check `dmesg` for "Posted
  Interrupt" and the `cap` bits under `/sys/class/iommu/dmar*/intel-iommu/`. Is `enable_ipiv` available on Alder
  Lake? Read `/sys/module/kvm_intel/parameters/enable_ipiv`.

**What it means for a build**

- Best path: pass a dedicated NIC port, or an SR-IOV VF, to the engine VM with VFIO. Its MSI-X goes by posted
  interrupt straight to the chosen vCPU. The IPv6 link-local L2 traffic then never touches host networking.
- Fallback: virtio-net with vhost. Its worker runs on host housekeeping (E-cores). Every TX kick is a VM exit and
  every RX interrupt depends on that host thread, which is the dependency OSADL's blocksys test exposed
  [F-altenberg2023].

## Published RT-guest latency, and what to expect

**Established** (see the table of published figures in [real-time Linux](realtime-linux.md#measuring-cyclictest-rtla-timerlat-osnoise-hwlatdetect-oslat))

The measurements of real-time guests span two orders of magnitude, depending on configuration and on how long the
test ran and under what load:

- 14 µs maximum (Red Hat, RHEL 7, 2016) [F-vanriel2016].
- Under 300 µs, called "good", and under 100 µs, called "great", for virtualized environments (Intel ECI, 24 h,
  stressor VM running) [F-intel-eci-rt-vms].
- 448–606 µs (OSADL 2023, 6-core i7) [F-altenberg2023].
- The bare-metal targets are about 40 µs for cyclictest and 20 µs for oslat on a modern x86 host (Red Hat)
  [F-rhel10-verify].

The common factor in the good results is "system partitioning ... Overcommit is not an option" [F-vanriel2016].

**What it means for a build**

- Inference: plan the receiver's buffer and the feedback loop for a sender worst case of about 500 µs, and treat
  anything above 1 ms in acceptance as a bug to trace (timerlat auto-analysis). Aim for under 50 µs measured in the
  guest, which the Red Hat 2016 result shows is reachable with full partitioning.
