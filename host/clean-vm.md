# A clean host in a virtual machine

A virtual machine (VM) is a computer made of software, running on a physical one. If you own a server that is always on, a small VM needs no new box and no disk, and has two files to update. What it cannot decide itself: the physical machine decides when the VM may run. So most of
this page is about the **physical** side.

You need this care when the target's buffer is small or the server is busy. With 0.3 s of buffer or a full [preload](../docs/concepts/ram-preload.md), an ordinary
VM with 4 processors already plays; do steps 1 and 2 and stop when the underrun counters stay at zero.

Words: a **vCPU** is a virtual processor, in Linux an ordinary thread of the program QEMU. **Pinning** ties a thread to chosen physical processors.
**virtio** devices are made for VMs and need no imitation of real hardware.

## What matters, in order

A thread in the VM had to wake every 244 to 266 µs, on an i9-12900K server busy with other VMs. Four runs of 30 s per row, measured by us:

| Setup | Woke a full period late | Worst |
| --- | ---: | ---: |
| VM free to run on all processors | 1.0 % | 7.3 ms |
| each vCPU pinned to its own processor, others may use it too | 2.1 % | 4.0 ms |
| pinned, and the sender's vCPU with real-time priority on the physical machine | **0.001 %** | **0.58 ms** |
| the same, plus isolation words *inside* the VM | 0.01 % | 3.3 ms |

1. **Pinning alone doubled the late wake-ups**, from 1.0 to 2.1 %. A pinned vCPU waits for its processor while others stand idle. Pin only together with priority, or with
   processors that nobody else may use.
2. **Isolation inside the VM did not lower them** (0.01 against 0.001 %). `isolcpus` and `nohz_full` belong on the physical machine.
3. **DSP threads gained from pinning**: the slowest free one did half the work of a pinned one.
4. We have no valid comparison of a real-time kernel in the VM against a normal one. Use what your system ships.

**What a neighbour VM does to yours:** it takes your processor for some milliseconds (4 to 7 ms at worst in the table above), shares a core's two hardware
threads, empties the shared cache, and fills the network card. Against the first: steps 3 and 4. Against the rest: whole cores, and margin.

## Which virtualiser

| System | Start from two files | Pin vCPUs | Real-time priority | Remarks |
| --- | --- | --- | --- | --- |
| **Proxmox** | yes, `args` | yes, with a hook script | same script | what we use; the steps below are written for it |
| **libvirt / plain QEMU** | yes | yes, built in | yes, built in | no script needed |
| **unRAID** | in the XML view (it uses libvirt) | in the web page | in the XML view | all three can be set |
| **TrueNAS** | no: disk image | *CPU Set* and *Pin vcpus* | no setting | with a buffer of 0.3 s or more |
| **VMware ESXi** | no: disk image | *Latency Sensitivity: High* gives each vCPU its own core | part of the same setting | one setting for both |
| **Hyper-V** | no: disk image | on Windows Server only, with CPU groups | no | with a buffer of 0.3 s or more |
| **VirtualBox** | no: disk image | no setting | no | for trying things out |

## 1. The system to put in it

Two files, a kernel and an initramfs: from [vm-image/](vm-image/README.md), which is our own host (own kernel, no shell, you compile it), or from
[ram-image.md](ram-image.md), the easier one to begin with. Or any small Linux on a virtual disk, such as Debian or Alpine without a
desktop: that works too, and the rest of this page applies unchanged.

## 2. Create the VM

### Proxmox VE

`Status: built and measured by us` (Proxmox VE 9.2, with our own two files; the general script that prints the commands is tested with a fake `qm` only). Names, numbers and
addresses are examples.

Write the VM down once, in a copy of [`vm.conf`](vm-image/vm/vm.conf). [`proxmox.py`](vm-image/vm/proxmox.py) checks it (no processor used twice, nothing beside the sender) and prints
the commands, the hook of step 4 included; you read them and run them on the server. Step by step: [vm-image](vm-image/README.md#give-it-to-the-vm). The core of what it prints:

```sh
qm create 150 --name zeeflow-host --ostype l26 --cpu host --sockets 1 --cores 4 --numa 0 --affinity 20-23 \
   --memory 4096 --balloon 0 --allow-ksm 0 --cpuunits 10000 --net0 virtio=02:5A:46:00:00:50,bridge=vmbr0 \
   --serial0 socket --vga none --tablet 0 --onboot 1 --hookscript local:snippets/zeeflow-host-150-pin.sh \
   --args "-kernel /var/lib/zeeflow/r1/bzImage -initrd /var/lib/zeeflow/r1/initramfs.cpio.zst -append 'console=ttynull quiet loglevel=0 panic=-1 zf.ip=192.168.1.50/24 zf.gw=192.168.1.1'"
```

With the files of `ram-image/` instead: `vmlinuz` and `initramfs.cpio.gz` in `args`, and no `console=ttynull`.

| Setting | Why |
| --- | --- |
| `args … -kernel` | QEMU loads the files itself: no disk, no boot menu. Only root may set it |
| `cpu host` | gives the DSP AVX2. The VM can then not move to a different processor type, which it should not anyway |
| `balloon 0`, `allow-ksm 0` | nobody takes memory back or merges it with other VMs' memory behind your back |
| `ostype l26` | "modern Linux": leaves out the slow HPET timer |
| `vga none`, `tablet 0`, no disk, no sound, no USB | each imitated device costs the physical machine work |
| `cpuunits 10000` | a 100 times larger share when processors are contested (default 100) |
| no Proxmox firewall on `net0` | it puts another bridge in the way. Then protect the ports elsewhere |

Options: [qm.conf](https://pve.proxmox.com/pve-docs/qm.conf.5.html).

### libvirt and unRAID

`Status: written from documentation, not yet tried` (the file passes libvirt 12's own schema check).

[`libvirt.xml`](vm-image/vm/libvirt.xml): copy it, change the processor numbers (step 3), the bridge and the address, then `virsh define my-vm.xml && virsh start zeeflow-host`.
Pinning and priority of steps 3 and 4 are in the file, except keeping others away. libvirt describes the same recipe for real-time guests
[here](https://libvirt.org/kbase/kvm-realtime.html).

To try it without root or libvirt: [`ram-image/run-qemu.sh`](ram-image/run-qemu.sh).

### Systems that need a disk image

`Status: the image booted in QEMU from a VMDK disk with a VMware network card; not yet tried on the systems below.`

```sh
cd host/ram-image
./build.sh x86_64 production
./stick.sh out/x86_64-production stick r1 "quiet panic=-1 zf.ip=192.168.1.50/24 zf.gw=192.168.1.1"
./disk.sh stick disk.img
qemu-img convert -O vmdk disk.img host.vmdk       # VMware.  VirtualBox: -O vdi.  Hyper-V: -O vhdx.  TrueNAS: import disk.img as it is
```

The disk is read once at start and never again. Use UEFI firmware and switch **Secure Boot off**. As a CD image, and which drivers Hyper-V needs:
[ram-image.md](ram-image.md#pack-it-as-a-disk-or-cd-image).

- **VMware ESXi**: network card *VMXNET3*. Set *Latency Sensitivity* to *High*; it requires all CPU and memory of the VM to be reserved, and then gives
  each vCPU a core of its own ([Broadcom](https://knowledge.broadcom.com/external/article/339990/setting-latency-sensitivity-to-high-on-a.html)).
- **Hyper-V**: generation 2, fixed memory (no *Dynamic Memory*), an external switch. On Windows Server, *CPU groups* tie VMs to processors, only through
  a [separate tool](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/manage/manage-hyper-v-cpugroups). On Windows 10 and 11
  Windows itself schedules the VM, and reserves and weights
  [do not apply](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/manage/manage-hyper-v-scheduler-types).
- **VirtualBox**: `VBoxManage modifyvm <name> --firmware=efi --nic1=bridged --bridge-adapter1=<card> --nic-type1=virtio --paravirt-provider=kvm`
  ([manual](https://docs.oracle.com/en/virtualization/virtualbox/7.2/user/vboxmanage.html)).
- **TrueNAS**: *CPU Mode: Host Passthrough*, *CPU Set* `4-7`, *Pin vcpus* on, network adapter *VirtIO*, no display
  ([fields](https://www.truenas.com/docs/scale/26/virtualmachines/virtualmachinesscreens/)).

## 3. Choose the processors

```sh
lscpu -e=CPU,CORE,MAXMHZ,CACHE     # on the physical machine
```

Lines with the same CORE are two **hardware threads** of one core. They share its arithmetic units. So give the VM **whole cores**: either one thread per core
with the other left empty, or both to the same VM.

Newer Intel chips mix fast **P-cores** and small **E-cores** (lower MAXMHZ, no second thread, four of them share one L2 cache). The VM sees them all as equal,
so an unpinned DSP thread may land on a slow one at any moment. Never mix them in one VM.

| Layout for 4 vCPUs | Cost to the server | Our experience |
| --- | --- | --- |
| 4 P-cores, one thread each used | 8 threads | what we ran first; for heavy DSP |
| one group of 4 E-cores | 4 threads | what we run now. 96 to 768 kHz with long filters used 7 % per DSP thread. One 2-minute play checked: no underrun, no preemption. Its lateness is not measured |
| 2 cores | 2 to 4 threads | fine for bit-perfect or short filters |

Leave core 0 to the server. Measure one core of each kind with [`bench.c`](sizing.md#measure-your-own-machine).

## 4. Keep the others away, and give priority

`Status: built and measured by us` on Proxmox. Example: the VM gets processors 20 to 23, everything else 0 to 19.

1. **Every other VM**: `qm set <id> --affinity 0-19`. It counts from that VM's next start. Do **not** move a running VM with `taskset`, above all one with
   a passed-through card: one of ours crashed minutes after that. We could not prove the cause and did not try again.
2. **The server's own programs**: `systemctl set-property system.slice AllowedCPUs=0-19`, the same for `user.slice` and `init.scope`.
3. **Interrupts, timer tick, kernel work**: the boot words `isolcpus=managed_irq,20-23 nohz_full=20-23 rcu_nocbs=20-23` and the interrupt mask,
   explained in [isolation and interrupts](../docs/kernel/isolation-and-interrupts.md).
4. **Your VM**: pin each vCPU and give the sender's one real-time priority. Proxmox's `affinity` only confines the VM as a whole. [`pin-vm.sh`](pin-vm.sh)
   does the rest (this generic version: pinning tried by us on QEMU, priority part taken from our own script). `proxmox.py` sets it up as below; by hand:

```sh
mkdir -p /var/lib/vz/snippets
cat > /var/lib/vz/snippets/zeeflow-pin.sh <<'EOF'
#!/bin/sh
[ "$2" = post-start ] || exit 0
exec /usr/local/sbin/pin-vm.sh "$(cat /run/qemu-server/$1.pid)" "20 21 22 23" 20 3
EOF
chmod +x /var/lib/vz/snippets/zeeflow-pin.sh      # and put pin-vm.sh in /usr/local/sbin
pvesm set local --content iso,vztmpl,backup,snippets       # list what your storage already allows, plus snippets
qm set 150 --hookscript local:snippets/zeeflow-pin.sh
```

**Real-time priority can lock up a processor** if the thread never sleeps. Leave `kernel.sched_rt_runtime_us` on the physical machine at its default of 950000,
which keeps 5 % for others (from Linux 6.12 on the kernel [does that in another way](../docs/kernel/realtime.md#two-traps)). The script refuses otherwise. And let the sender *sleep* between requests, never poll.

**Huge pages** (memory in pieces of 2 MB or 1 GB): fewer address lookups for long filters. Proxmox: `--hugepages 2 --keephugepages 1`, with enough pages
reserved at boot. We do not use them: the server already gives most VM memory out in 2 MB pieces by itself, and we saw no difference. Skip it at first.

## 5. A network or USB card of its own

| Pass through | When |
| --- | --- |
| **Network card** | Rarely. virtio costs tens of microseconds per packet, and the target's buffer is thousands of times larger |
| **USB controller** | Only if the VM is also the [target](../docs/setups/all-in-one.md) and the DAC hangs on the server. Pass the whole controller, not one USB device: then the guest's own driver keeps time |

It needs VT-d or AMD-Vi (IOMMU) in the BIOS, and the card must sit in an IOMMU group of its own. Proxmox: `qm set 150 --hostpci0 0000:03:00.0`. All memory of such a VM
is locked, and it can no longer move to another server.

## 6. Check

| Check | Where | Pass |
| --- | --- | --- |
| `cat /sys/devices/system/clocksource/clocksource0/current_clocksource` | in the VM | `kvm-clock` or `tsc`. With `hpet` each clock reading took 4 to 6 µs in place of 0.02 |
| `grep ^cpu /proc/stat`, 8th number (*steal*) before and after a play | in the VM | hardly grows: nobody took the processor away |
| `pin-vm.sh`'s table, or `taskset -pc <thread>` | physical | one processor per vCPU |
| `ls /sys/class/block` | in the VM | empty: no disk |
| `top` with nothing playing | physical | near 0 % |
| underrun counters on host and target, over an album, while a neighbour VM works hard | both | zero |

## 7. Update and way back

Put the new pair into a **new** directory (`r2`), check its SHA256SUMS, change the paths in `args` (with `vm.conf`: [one line](vm-image/README.md#update-and-the-way-back)), then `qm stop 150 && qm start 150`. A restart from *inside* the VM is not enough:
QEMU keeps the files it read when it started. The way back is the old directory name. `qm shutdown` has no effect on a system without a power-button program;
`qm stop` is safe, since nothing is ever written.

## What goes wrong

| Seen | Cause |
| --- | --- |
| VM restarts every few seconds | our example image has no valid address or finds no network card; boot the debug variant and read `qm terminal 150` |
| Gaps when a backup or another VM starts | processors still shared: step 4 |
| DSP slower than on the bare machine | processor type is not `host`, so no AVX2; or E-cores |
| Hook script fails | the VM has another number of vCPUs than the list |

## Ask your LLM

- "Read host/clean-vm.md, host/pin-vm.sh and host/vm-image/vm/vm.conf. This is my server's `lscpu -e` and `qm list` (paste). Which processors should the host VM get, and
  what must change for the other VMs? Write my vm.conf, the commands for the other VMs, and the commands to undo them."
- "Read host/clean-vm.md. I use (unRAID/ESXi/Hyper-V). List the exact clicks or commands for my version, and mark what you are not sure of."
