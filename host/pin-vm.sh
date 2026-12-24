#!/bin/sh
# SPDX-License-Identifier: MIT
# Put every thread of one running QEMU/KVM virtual machine on the physical CPU you choose. Run as root on the physical host.
# Usage: pin-vm.sh <pid of the VM's QEMU process> "<CPU of virtual CPU 0> <CPU of virtual CPU 1> ..." <CPU for all the rest> [<real-time vCPU>]
# Example: pin-vm.sh 4711 "20 21 22 23" 20 3
#   virtual CPUs 0-3 on physical CPUs 20-23; network and emulator threads on 20; virtual CPU 3 gets real-time priority 10.
# As a Proxmox hook script: see clean-vm.md. QEMU must run with "-name <name>,debug-threads=on" (Proxmox and libvirt do that).
set -eu
[ $# -ge 3 ] || { sed -n '2,7p' "$0"; exit 2; }
pid=$1; vcpus=$2; rest=$3; rt=${4:-}
fail() { echo "pin-vm: $*" >&2; exit 1; }
[ -d "/proc/$pid/task" ] || fail "no process $pid"

thread_of() { for t in /proc/"$pid"/task/*; do [ "$(cat "$t/comm" 2>/dev/null)" = "CPU $1/KVM" ] && { echo "${t##*/}"; return; }; done; }

n=0; vtids=" "
for cpu in $vcpus; do
    tid=$(thread_of $n)
    [ -n "$tid" ] || fail "no thread for virtual CPU $n"
    taskset -pc "$cpu" "$tid" >/dev/null || fail "cannot move virtual CPU $n to $cpu"
    vtids="$vtids$tid "; n=$((n + 1))
done
[ -z "$(thread_of $n)" ] || fail "the VM has more virtual CPUs than the list"

for t in /proc/"$pid"/task/*; do                # emulator, network (vhost) and helper threads
    tid=${t##*/}
    case $vtids in *" $tid "*) continue ;; esac
    taskset -pc "$rest" "$tid" >/dev/null 2>&1 || [ ! -d "$t" ] || fail "cannot move thread $tid"
done

if [ -n "$rt" ]; then
    # Priority 10 only while Linux keeps its safety valve: 5 % of each second for ordinary work on that CPU.
    [ "$(cat /proc/sys/kernel/sched_rt_runtime_us)" != -1 ] || fail "sched_rt_runtime_us is -1 on this host: refusing real-time priority"
    tid=$(thread_of "$rt"); [ -n "$tid" ] || fail "no virtual CPU $rt"
    chrt -f -p 10 "$tid" || fail "cannot set real-time priority"
fi

for t in /proc/"$pid"/task/*; do                # show the result as the kernel sees it
    printf '%-16s CPU %-6s %s\n' "$(cat "$t/comm")" "$(awk '/^Cpus_allowed_list/ {print $2}' "$t/status")" \
        "$(chrt -p "${t##*/}" 2>/dev/null | awk -F': ' 'NR==1 {print $2}')"
done
