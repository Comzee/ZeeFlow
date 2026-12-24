#!/bin/bash
# SPDX-License-Identifier: MIT
# Boot the built kernels under QEMU/KVM and assert, from inside the guest, what the host
# program needs. No root. Needs /dev/kvm, qemu-system-x86_64, zstd, cpio, a static busybox (your
# system's busybox-static) and cc with a static libc.
#   check.sh             check the kernels under $WORK/out: production, and each of debug, nort, nomit that is built
#   check.sh --build     run build.sh all first
#   check.sh --repro     also: two more production builds, nothing shared, same bytes as $WORK/out
#   check.sh --config    no kernel needed: make the config of all four variants, and require that planted mistakes are caught
#   check.sh --selftest  --config, and one planted failure per check that guards against a false pass
#                        (boots three guests, builds debug once; needs production and debug)
# Results: printed, and kept in $WORK/check/results.txt with the logs of every boot:
#   <run>.log     the test channel (virtio console hvc0), each line with the outer machine's clock
#   <run>.serial  the serial port (ttyS0): empty for a production kernel, or the check fails
# Nothing leaves the QEMU process: the guest's network card is on QEMU's user-mode network with
# restrict=on, and the one forwarded port listens on 127.0.0.1 for the length of a boot.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
WORK=${ZF_KERNEL_WORK:-/var/tmp/zeeflow-vm/kernel}
do_build=0; do_repro=0; do_selftest=0; do_config=0
for a in "$@"; do case $a in --build) do_build=1;; --repro) do_repro=1;; --selftest) do_selftest=1; do_config=1;; --config) do_config=1;;
    *) echo "usage: check.sh [--build] [--repro] | --config | --selftest" >&2; exit 2;; esac; done
C=$WORK/check; [ $do_config = 0 ] || C=$WORK/check-selftest
rm -rf "$C"; mkdir -p "$C"; results=$C/results.txt; : > "$results"; fails=0
say() { echo "$*" | tee -a "$results"; }

# --- the configs, and planted mistakes in them: no kernel is built or booted --------------
caught=0; missed=0
if [ $do_config = 1 ]; then
    . "$here/kernel.version"
    ZF_KERNEL_WORK=$WORK "$here/build.sh" --verify-only
    say "check.sh: configs of Linux $KERNEL_VERSION with gcc $TOOLCHAIN_GCC_VERSION"
    G=$C/genconfig; rm -rf "$G"; mkdir -p "$G/src" "$G/tc"
    tar -C "$G/src" -xf "$WORK/dl/linux-$KERNEL_VERSION.tar.xz"
    tar -C "$G/tc" -xf "$WORK/dl/$TOOLCHAIN_FILE"
    cross=CROSS_COMPILE=$G/tc/$TOOLCHAIN_PREFIX
    for v in production debug nort nomit; do
        if out=$("$here/genconfig.sh" "$v" "$G/src/linux-$KERNEL_VERSION" "$G/obj-$v" "$cross" 2>&1); then say "  ok    ${out##*$'\n'}"
        else say "  FAIL  $out"; missed=$((missed + 1)); fi
    done
    say "== planted: fragment lines genconfig.sh must refuse"
    plant_cfg() {  # <what> <fragment text> <message genconfig must give>
        printf '%s\n' "$2" > "$G/planted.cfg"
        if GENCONFIG_EXTRA=$G/planted.cfg "$here/genconfig.sh" production "$G/src/linux-$KERNEL_VERSION" "$G/obj" "$cross" > "$G/out.txt" 2>&1; then
            say "  MISSED   $1 (genconfig.sh passed)"; missed=$((missed + 1))
        elif grep -q -- "$3" "$G/out.txt"; then say "  caught   $1: $(grep -- "$3" "$G/out.txt" | head -1 | sed "s|$G/||g")"; caught=$((caught + 1))
        else say "  MISSED   $1 (failed, but not with: $3)"; missed=$((missed + 1)); fi
    }
    plant_cfg "a misspelled option, disabled" "# CONFIG_VIRTIO_BALOON is not set" "unknown symbol: VIRTIO_BALOON"
    plant_cfg "a name only Kconfig's test fixtures define, disabled" "# CONFIG_FOO is not set" "unknown symbol: FOO"
    plant_cfg "a misspelled option, enabled" "CONFIG_VIRTIO_NETT=y" "unknown symbol: VIRTIO_NETT"
    plant_cfg "an option with an unmet dependency" "CONFIG_MITIGATION_VMSCAPE=y" "not in .config"
    plant_cfg "a forbidden option" "CONFIG_MODULES=y" "CONFIG_MODULES must be off"
    plant_cfg "an option set twice" "CONFIG_HZ_1000=y" "more than one fragment"
    rm -rf "$G"
    say "== planted: a toolchain archive that is not the pinned one"
    sed 's/^TOOLCHAIN_SHA256=.*/TOOLCHAIN_SHA256=0000000000000000000000000000000000000000000000000000000000000000/' "$here/kernel.version" > "$C/kernel.version.planted"
    if ZF_KERNEL_VERSION_FILE=$C/kernel.version.planted "$here/build.sh" --verify-only > "$C/verify.txt" 2>&1; then
        say "  MISSED   build.sh accepted a toolchain with another sha256"; missed=$((missed + 1))
    else say "  caught   $(grep 'sha256 mismatch' "$C/verify.txt" | head -1 | sed "s|$WORK/||")"; caught=$((caught + 1)); fi
    if [ $do_selftest = 0 ]; then say "== config: $caught planted mistakes caught, $missed failed or missed"; [ $missed = 0 ]; exit; fi
fi

[ $do_build = 0 ] || "$here/build.sh" all
[ -f "$WORK/out/bzImage" ] || { echo "check: missing $WORK/out/bzImage (run build.sh)" >&2; exit 2; }
[ $do_selftest = 0 ] || [ -f "$WORK/out/debug/bzImage" ] || { echo "check: --selftest needs the debug kernel (run build.sh debug)" >&2; exit 2; }
[ -r /dev/kvm ] && [ -w /dev/kvm ] || { echo "check: no access to /dev/kvm" >&2; exit 2; }
bb=$(command -v busybox); file -L "$bb" | grep -q "statically linked" || { echo "check: busybox is not static" >&2; exit 2; }

mkdir -p "$C/root/bin" "$C/root/proc" "$C/root/sys" "$C/root/dev" "$C/root/tmp"
pass() { say "  ok    $*"; }
bad()  { say "  FAIL  $*"; fails=$((fails + 1)); }
info() { say "  info  $*"; }

# --- the stand-in initramfs: busybox, the probe, test/init --------------------------------
cp "$bb" "$C/root/bin/busybox"
for app in $("$bb" --list); do [ "$app" = busybox ] || ln -s busybox "$C/root/bin/$app"; done
cc -O2 -static -Wall -Wextra -o "$C/root/bin/guestcheck" "$here/test/guestcheck.c"
install -m 755 "$here/test/init" "$C/root/init"
(cd "$C/root" && find . -print0 | sort -z | cpio -o -0 -H newc -R 0:0 --quiet | zstd -q -19 > "$C/initramfs.cpio.zst")

# --- one boot ---------------------------------------------------------------------------
# boot <name> <bzImage> <machine> <vcpus> <kernel command line>
# Leaves $C/<name>.log (test channel), .serial, .t0, .tcp and .rc (the exit status of
# `timeout qemu`: 0 only when the guest powered itself off in time).
BOOT_TIMEOUT=${BOOT_TIMEOUT:-300}
boot() {
    local name=$1 kernel=$2 machine=$3 smp=$4 cmdline=$5 port
    port=$(python3 -I -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
    local log=$C/$name.log
    : > "$log"; rm -f "$C/$name.done" "$C/$name.rc" "$C/$name.tcp"
    (   # The host half of the TCP check: answer the guest's listener once it says it is ready.
        for _ in $(seq 3000); do grep -q "TCP-READY" "$log" 2>/dev/null && break; [ -e "$C/$name.done" ] && exit 0; sleep 0.1; done
        for _ in $(seq 50); do
            [ -e "$C/$name.done" ] && break
            if { exec 3<>"/dev/tcp/127.0.0.1/$port"; } 2>/dev/null; then
                echo host-tcp-ok >&3
                IFS= read -r -t 5 line <&3 || true
                echo "${line:-}" > "$C/$name.tcp"
                exec 3>&-
                [ "${line:-}" = guest-tcp-ok ] && break
            fi
            sleep 0.2
        done
    ) &
    local helper=$!
    echo "$EPOCHREALTIME" > "$C/$name.t0"
    set +e
    timeout "$BOOT_TIMEOUT" qemu-system-x86_64 -accel kvm -cpu "${GUEST_CPU:-host}" -machine "$machine" -smp "$smp" -m 1024 \
        -nodefaults -display none -monitor none -no-reboot \
        -serial "file:$C/$name.serial" \
        -kernel "$kernel" -initrd "$C/initramfs.cpio.zst" -append "$cmdline" \
        -netdev "user,id=n0,restrict=on,hostfwd=tcp:127.0.0.1:$port-:4321" -device virtio-net-pci,netdev=n0 \
        -device virtio-rng-pci \
        -device virtio-serial-pci -chardev stdio,id=hv,signal=off -device virtconsole,chardev=hv \
        < /dev/null 2>"$C/$name.qemu-stderr" \
        | while IFS= read -r line; do printf '%s %s\n' "$EPOCHREALTIME" "${line%$'\r'}"; done > "$log"
    local rc=${PIPESTATUS[0]}
    set -e
    echo "$rc" > "$C/$name.rc"; echo "$BOOT_TIMEOUT" > "$C/$name.timeout"
    : > "$C/$name.done"
    wait $helper 2>/dev/null || true
}
val() { sed -n "s/^[0-9.]* CHECK $2=//p" "$C/$1.log" | head -1; }
want() {  # <run> <key> <expected> <what>
    local got; got=$(val "$1" "$2")
    if [ "$got" = "$3" ]; then pass "$4: $2=$got"; else bad "$4: $2='$got', expected '$3'"; fi
}
wantre() {  # <run> <key> <regex> <what>
    local got; got=$(val "$1" "$2")
    if [[ $got =~ $3 ]]; then pass "$4: $2=$got"; else bad "$4: $2='$got', expected to match /$3/"; fi
}
# A probe whose numbers are information but which must have run: the value has to be there
# and must not be a failure report.
ran() {  # <run> <key> <regex of a successful value> <what>
    local got; got=$(val "$1" "$2")
    if [[ $got =~ $3 ]]; then info "$4: $got"; else bad "$4 did not run: $2='$got'"; fi
}
# The guest must finish its checks AND power itself off before the timeout.
finished() {  # <run>
    local rc; rc=$(cat "$C/$1.rc" 2>/dev/null || echo none)
    if [ "$rc" != 0 ]; then
        bad "$1: QEMU ended with status $rc$([ "$rc" = 124 ] && echo " (killed by the $(cat "$C/$1.timeout") s timeout: the guest did not power off)") (see $C/$1.log, $C/$1.qemu-stderr)"
        return 1
    fi
    grep -q "CHECKS-DONE" "$C/$1.log" || { bad "$1: the guest powered off without finishing its checks (see $C/$1.log)"; return 1; }
    pass "$1: the guest finished and powered off (QEMU exit 0)"
}
serial_silent() {  # <run>: not one byte on the serial port, from the kernel or from userspace
    local n; n=$(stat -c %s "$C/$1.serial" 2>/dev/null || echo 0)
    [ "$n" = 0 ] && pass "silent: 0 bytes on the serial port (kernel and userspace)" || bad "silent: $n bytes on the serial port (see $C/$1.serial)"
}
boot_times() {  # <run>: host seconds from QEMU start to init, and the guest's own uptime at init
    local t0 t1 up
    t0=$(cat "$C/$1.t0"); t1=$(sed -n 's/^\([0-9.]*\) INIT-START.*/\1/p' "$C/$1.log" | head -1)
    up=$(sed -n 's/^[0-9.]* INIT-START uptime=//p' "$C/$1.log" | head -1)
    [ -n "$t1" ] || { bad "$1: never reached init"; return; }
    info "boot time: $(echo "$t1 - $t0" | bc -l | xargs printf '%.2f') s from QEMU start to /init's first line (firmware and QEMU included); kernel uptime at /init ${up} s"
}

# The command line for the checks. The first words are those of daily use (README.md); the rest puts
# isolation *inside* the guest to work, so that the kernel's support for it is proven: 4 vCPUs, CPU 0
# for the system, CPUs 1-3 isolated. (README.md says why the VM does not use them.)
ISOLATION="tsc=nowatchdog isolcpus=domain,managed_irq,1-3 nohz_full=1-3 rcu_nocbs=1-3 irqaffinity=0"
NET="ip=10.0.2.15::10.0.2.2:255.255.255.0:zeeflow-host:eth0:off"
BASE="console=ttyS0,115200 clocksource=kvm-clock $ISOLATION $NET hugepages=8"
SHIPPED="console=ttynull quiet clocksource=kvm-clock $ISOLATION $NET hugepages=8"

common_asserts() {  # <run> <uname regex>
    local r=$1
    finished $r || return 1
    wantre $r uname "$2" "kernel"
    want   $r clocksource kvm-clock "clocksource"
    wantre $r clocksource_available "hpet" "HPET selectable (to compare)"
    want   $r clockres 1 "hrtimer resolution, ns"
    want   $r nic_driver virtio_net "NIC driver"
    want   $r nic_operstate up "NIC state"
    want   $r nic_ipv4 10.0.2.15/24 "IPv4 from ip="
    want   $r ipv6 no "no IPv6"
    want   $r tcp_from_host host-tcp-ok "TCP :4321, host to guest"
    [ "$(cat "$C/$r.tcp" 2>/dev/null)" = guest-tcp-ok ] && pass "TCP :4321, guest to host" || bad "TCP :4321, guest to host"
    want   $r cpus_online 0-3 "vCPUs"
    want   $r isolated 1-3 "isolcpus"
    want   $r nohz_full 1-3 "nohz_full"
    want   $r init_cpus_allowed 0 "init kept off the isolated CPUs"
    want   $r irq_default_affinity 1 "irqaffinity (CPU mask)"
    wantre $r rcu_nocb_kthreads "rcuop/1 .*rcuop/2 .*rcuop/3 " "rcu_nocbs callback kthreads for CPUs 1-3"
    # HZ is 1000; CPU 0 counts fewer when the host takes the vCPU away, so the floor is low.
    local t0 t3; t0=$(val $r tick_cpu0); t3=$(val $r tick_cpu3)
    if [[ $t0 =~ ^[0-9]+$ ]] && [[ $t3 =~ ^[0-9]+$ ]] && [ "$t0" -ge 200 ] && [ "$t3" -le 20 ]; then pass "tick: $t0 timer interrupts/s on CPU 0, $t3 on isolated CPU 3 (one spinning task each)"
    else bad "tick: CPU 0 '$t0' (want >= 200), isolated CPU 3 '$t3' (want <= 20)"; fi
    wantre $r kvmfeat "clocksource2 .*steal-time .*pv-eoi .*pv-unhalt " "KVM features offered by the host"
    local st; st=$(val $r steal_ticks)
    if [[ $st =~ ^[0-9]+$ ]] && [ "$st" -gt 0 ]; then pass "steal time is counted: $st ticks in /proc/stat"
    elif [ "$st" = 0 ]; then info "steal time: 0 ticks in /proc/stat (an idle host steals nothing)"
    else bad "steal time: no reading ('$st')"; fi
    wantre $r rng "^virtio_rng" "virtio-rng"
    want   $r hvc0 present "virtio console"
    want   $r hugepagesize_kb 2048 "huge page size"
    want   $r hugepages_total 8 "hugepages= reserved"
    want   $r block_devices 0 "no block devices"
    want   $r modules no "no module support"
    want   $r sound no "no sound"
    ran $r pace "^ok cpu=3 policy=SCHED_FIFO n=4000 " "pacing probe (pinned to isolated CPU 3, SCHED_FIFO, memory locked)"
    ran $r clockcost "^[0-9]+$" "clock_gettime cost, ns"
    ran $r nic_link_wait_ms "^[0-9]+$" "link up after /init, ms"
    info "cpuidle driver: $(val $r cpuidle_driver); memory: MemTotal $(val $r memtotal_kb) kB, MemAvailable $(val $r memavailable_kb) kB of 1024 MiB"
    boot_times $r
}
mitigated() {  # <run>: nothing reported Vulnerable, and the list of what is mitigated
    want $1 vulnerable "" "CPU vulnerabilities left open (sysfs)"
    wantre $1 mitigated "spectre_v1 .*spectre_v2 " "CPU vulnerabilities mitigated (sysfs)"
}
production_asserts() {  # <run>
    # /init wrote a line to its inherited standard output before it switched to the test
    # channel; with the null tty as console that line, like everything else, goes nowhere.
    serial_silent $1
    want $1 kmsg no "no printk"; want $1 kallsyms no "no kallsyms"
    want $1 debugfs no "no debugfs"; want $1 tracefs no "no tracefs"; want $1 config_gz no "no /proc/config.gz"
}

# --- planted failures: each must be caught ------------------------------------------------
if [ $do_selftest = 1 ]; then
    say "check.sh --selftest, $(date -u +%Y-%m-%dT%H:%M:%SZ): every planted failure must make its check fail"
    expect_fail() {  # <what was planted> <text the FAIL line must contain> ; uses and resets $fails
        if [ $fails -gt 0 ] && grep -q -- "FAIL  .*$2" "$results"; then say "  caught   $1"; caught=$((caught + 1))
        else say "  MISSED   $1 (expected a FAIL line with: $2)"; missed=$((missed + 1)); fi
        fails=0
    }
    P=$WORK/out/bzImage
    say "== planted: the pacing probe cannot set itself up (pinned to a CPU that does not exist)"
    boot plant-pace "$P" q35 4 "$SHIPPED zfcheck.plant=pace"
    common_asserts plant-pace "PREEMPT_RT" || true
    expect_fail "pace=FAIL in the guest" "pacing probe .* did not run"
    say "== planted: userspace writes to the serial port of a production kernel"
    boot plant-serial "$P" q35 4 "$SHIPPED zfcheck.plant=serial"
    production_asserts plant-serial
    expect_fail "bytes on the production serial port" "silent: [0-9]* bytes on the serial port"
    say "== planted: the guest finishes its checks and then never powers off"
    BOOT_TIMEOUT=40 boot plant-hang "$P" q35 4 "$SHIPPED zfcheck.plant=hang"
    common_asserts plant-hang "PREEMPT_RT" || true
    expect_fail "a guest that hangs at shutdown" "QEMU ended with status 124"
    say "== planted: a host gzip that compresses differently, first on PATH (the debug kernel embeds its config with gzip)"
    # The fake writes other bytes than GNU gzip for the same input. If any build step took
    # gzip from PATH to compress, the debug image would differ from the released one
    # (decompressing an archive and --help/--version probes are passed through).
    mkdir -p "$C/fakebin"
    printf '#!/bin/sh\nfor a in "$@"; do case $a in -d|-dc|-cd|--decompress|--help|--version|-V|-h) exec /usr/bin/gzip "$@";; esac; done\necho "gzip $*" >> "%s/fakebin/used"\nexec /usr/bin/gzip -1 "$@"\n' "$C" > "$C/fakebin/gzip"; chmod +x "$C/fakebin/gzip"
    for t in bzip2 lzop lzma lz4 zstd; do printf '#!/bin/sh\necho "%s $*" >> "%s/fakebin/used"\nexit 1\n' "$t" "$C" > "$C/fakebin/$t"; chmod +x "$C/fakebin/$t"; done
    if PATH="$C/fakebin:$PATH" "$here/build.sh" --one debug "$C/planted-debug" > "$C/planted-build.txt" 2>&1 \
       && [ ! -e "$C/fakebin/used" ] \
       && [ "$(sha256sum "$C/planted-debug/bzImage" | cut -d' ' -f1)" = "$(sha256sum "$WORK/out/debug/bzImage" | cut -d' ' -f1)" ]; then
        say "  caught   no host compressor was called to compress, and the debug image is the released one: $(sha256sum "$C/planted-debug/bzImage" | cut -c1-16)…"; caught=$((caught + 1))
    else say "  MISSED   a host compressor reached the build: $(cat "$C/fakebin/used" 2>/dev/null | head -3; tail -2 "$C/planted-build.txt")"; missed=$((missed + 1)); fi
    say "== selftest: $caught caught, $missed missed"
    [ $missed = 0 ]; exit
fi

say "kernel check, $(date -u +%Y-%m-%dT%H:%M:%SZ), host $(uname -r), $(qemu-system-x86_64 --version | head -1)"
say "host load: $(cut -d' ' -f1-3 /proc/loadavg) on $(nproc) CPUs. The timing lines below are information: a busy machine, or one that is itself a VM, makes them worse."
say "initramfs: stand-in ($(stat -c %s "$C/initramfs.cpio.zst") bytes: busybox-static + test/guestcheck.c + test/init); the guest reports over the virtio console, not the serial port"
buildinfo() { [ ! -f "$1" ] || info "$(grep -E '^(variant|release|bzImage_bytes|bzImage_sha256|cc|zstd)=' "$1" | tr '\n' ' ')"; }

built() {  # <variant>: is that kernel there? A variant that is not built is skipped, and said so
    [ -f "$WORK/out/$1/bzImage" ] && return 0
    say "== $1: not built, skipped"; return 1
}

say "== production, q35, 4 vCPUs"
buildinfo "$WORK/out/BUILDINFO"
boot prod-q35 "$WORK/out/bzImage" q35 4 "$SHIPPED"
if common_asserts prod-q35 "^6\.[0-9]+\.[0-9]+-[a-z]+ .*PREEMPT_RT"; then production_asserts prod-q35; mitigated prod-q35; fi

if built debug; then
say "== debug, q35, 4 vCPUs"
buildinfo "$WORK/out/debug/BUILDINFO"
boot debug-q35 "$WORK/out/debug/bzImage" q35 4 "$BASE"
if common_asserts debug-q35 "^6\.[0-9]+\.[0-9]+-[a-z]+ .*PREEMPT_RT"; then
    mitigated debug-q35
    want debug-q35 console ttyS0 "the console is the serial port"
    want debug-q35 kmsg yes "printk"; want debug-q35 kallsyms yes "kallsyms"
    want debug-q35 debugfs yes "debugfs"; want debug-q35 tracefs yes "tracefs"; want debug-q35 config_gz yes "/proc/config.gz"
    want   debug-q35 dmesg_nohz "NO_HZ: Full dynticks CPUs: 1-3" "nohz_full (dmesg)"
    want   debug-q35 dmesg_rcu_offload "Offload RCU callbacks from CPUs: 1-3" "rcu_nocbs (dmesg)"
    wantre debug-q35 dmesg_kvmclock "^kvm-clock: Using msrs" "kvm-clock MSRs (dmesg)"
    want   debug-q35 dmesg_pv "Booting paravirtualized kernel on KVM" "paravirt (dmesg)"
    want   debug-q35 dmesg_pvspin "PV spinlocks enabled" "PV spinlocks without the dedicated hint (dmesg)"
    want   debug-q35 dmesg_tscwd 0 "no clocksource watchdog messages"
    want   debug-q35 dmesg_warnings 0 "no kernel warnings"
    grep -q "Linux version" "$C/debug-q35.serial" && pass "kernel messages reach the serial console" || bad "no kernel messages on the serial console"
    grep -q "init-stdout-probe" "$C/debug-q35.serial" && pass "init's standard output is the serial console" || bad "init's standard output did not reach the serial console"
fi

fi

say "== production, i440fx (pc), 4 vCPUs"
boot prod-pc "$WORK/out/bzImage" pc 4 "$SHIPPED"
if common_asserts prod-pc "PREEMPT_RT"; then production_asserts prod-pc; fi

if built nort; then
say "== nort (measurement kernel: production without PREEMPT_RT), q35"
buildinfo "$WORK/out/nort/BUILDINFO"
boot nort-q35 "$WORK/out/nort/bzImage" q35 4 "$SHIPPED"
if common_asserts nort-q35 "^6\.[0-9]+\.[0-9]+-[a-z]+ #1 SMP PREEMPT 2"; then production_asserts nort-q35; mitigated nort-q35; fi
fi

if built nomit; then
say "== nomit (measurement kernel: production with the CPU mitigations compiled out), q35"
buildinfo "$WORK/out/nomit/BUILDINFO"
boot nomit-q35 "$WORK/out/nomit/bzImage" q35 4 "$SHIPPED"
if common_asserts nomit-q35 "PREEMPT_RT"; then
    production_asserts nomit-q35
    wantre nomit-q35 vulnerable "spectre_v2" "this variant really has them off (sysfs says Vulnerable)"
fi
fi

say "== production, idle=poll (never halt)"
boot prod-idlepoll "$WORK/out/bzImage" q35 4 "$SHIPPED idle=poll"
if finished prod-idlepoll; then ran prod-idlepoll pace "^ok cpu=3 policy=SCHED_FIFO " "pacing probe with idle=poll"; fi

if [ -f "$WORK/out/debug/bzImage" ]; then
say "== debug, q35, -cpu host,kvm-hint-dedicated=on (the host says: these vCPUs are yours alone)"
GUEST_CPU=host,kvm-hint-dedicated=on boot debug-dedicated "$WORK/out/debug/bzImage" q35 4 "$BASE"
if finished debug-dedicated; then
    wantre debug-dedicated kvmfeat "hint-dedicated=on$" "the hint reaches the guest"
    want   debug-dedicated dmesg_pvspin "PV spinlocks disabled" "PV spinlocks turn themselves off (dmesg)"
    want   debug-dedicated cpuidle_driver haltpoll "cpuidle-haltpoll loads"
    want   debug-dedicated dmesg_warnings 0 "no kernel warnings"
    ran    debug-dedicated pace "^ok cpu=3 policy=SCHED_FIFO " "pacing probe with haltpoll"
fi

say "== debug, clocksource=hpet (to compare)"
boot debug-hpet "$WORK/out/debug/bzImage" q35 4 "${BASE/clocksource=kvm-clock/clocksource=hpet}"
if finished debug-hpet; then
    want debug-hpet clocksource hpet "clocksource=hpet takes"
    ran  debug-hpet clockcost "^[0-9]+$" "clock_gettime cost with hpet, ns (kvm-clock: $(val debug-q35 clockcost))"
    ran  debug-hpet pace "^ok cpu=3 " "pacing probe with hpet"
fi

say "== debug, no clocksource= and no tsc=nowatchdog (what the kernel picks by itself)"
d=${BASE/clocksource=kvm-clock /}; d=${d/tsc=nowatchdog /}
boot debug-default "$WORK/out/debug/bzImage" q35 4 "$d"
if finished debug-default; then
    want debug-default clocksource kvm-clock "default clocksource"
    info "tick without tsc=nowatchdog: $(val debug-default tick_cpu0) on CPU 0, $(val debug-default tick_cpu3) on isolated CPU 3"
fi
fi

if [ $do_repro = 1 ]; then
    say "== reproducibility"
    if out=$("$here/build.sh" --repro production 2>&1 | tail -1); then pass "$out"; else bad "$out"; fi
fi

say "== $([ $fails = 0 ] && echo "ALL CHECKS PASSED" || echo "$fails CHECK(S) FAILED")  (logs: $C)"
[ $fails = 0 ]
