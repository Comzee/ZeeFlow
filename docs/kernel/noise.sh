#!/bin/sh
# SPDX-License-Identifier: MIT
# noise.sh: interrupts and task switches per second, for each CPU core.
# Read-only, no root: it reads files under /proc and /sys twice and prints the difference.
# Needs a POSIX shell and awk, so it also runs under busybox on a small target.
#
#   ./noise.sh [-t SECONDS] [-m MINIMUM]
#     -t  seconds between the two reads (default 10)
#     -m  hide sources that stay below this many interrupts a second on every core (default 0.1)
#
# Run it while music plays, from a housekeeping core, so that it does not disturb the audio core:
#   taskset -c 0 ./noise.sh -t 30

secs=10
min=0.1
usage() { echo "usage: $0 [-t SECONDS] [-m MINIMUM]" >&2; exit 2; }
while getopts t:m: opt; do
    case $opt in
        t) secs=$OPTARG ;;
        m) min=$OPTARG ;;
        *) usage ;;
    esac
done
case $secs in ''|*[!0-9]*|0) usage ;; esac
case $min in ''|*[!0-9.]*) usage ;; esac

snap() {
    echo "@uptime"; cat /proc/uptime
    echo "@interrupts"; cat /proc/interrupts
    echo "@softirqs"; cat /proc/softirqs 2>/dev/null
    echo "@stat"; grep '^ctxt' /proc/stat
    echo "@schedstat"; grep '^cpu' /proc/schedstat 2>/dev/null
}
show() { # show LABEL FILE: one line, "-" when the file is missing or empty
    val=$(cat "$2" 2>/dev/null)
    printf '%-20s %s\n' "$1" "${val:--}"
}

show "kernel" /proc/sys/kernel/osrelease
show "cores online" /sys/devices/system/cpu/online
show "isolated" /sys/devices/system/cpu/isolated
show "nohz_full" /sys/devices/system/cpu/nohz_full
show "governor (cpu0)" /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor

{ snap; sleep "$secs"; echo "@second"; snap; } | awk -v min="$min" '
/^@second/ { second = 1; next }
/^@/       { part = substr($1, 2); header = 1; next }

part == "uptime" { up[second + 0] = $1; next }

part == "interrupts" || part == "softirqs" {
    if (header) {                       # the header names the cores that are online
        header = 0
        n = NF
        if (part == "interrupts") { ncpu = n; for (i = 1; i <= n; i++) core[i] = $i }
        else for (i = 1; i <= n; i++) softcore[i] = $i
        next
    }
    if (NF < n + 1 || $(n + 1) !~ /^[0-9]+$/) next     # ERR and MIS have one number, not one per core
    key = $1; sub(/:$/, "", key)
    if (part == "softirqs") {
        for (i = 1; i <= n; i++) soft[second + 0, key, softcore[i]] = $(i + 1)
        if (!(key in softseen)) { softseen[key] = 1; softorder[++nsoft] = key }
        next
    }
    if (key ~ /^[0-9]+$/) name = $NF " (" key ")"
    else { name = key; for (i = n + 2; i <= NF; i++) name = name " " $i }
    for (i = 1; i <= n; i++) irq[second + 0, key, i] = $(i + 1)
    if (!(key in seen)) { seen[key] = 1; order[++nkey] = key; label[key] = name }
    next
}

part == "stat"      { total[second + 0] = $2; next }
part == "schedstat" { sub(/^cpu/, "CPU", $1); slices[second + 0, $1] = $10; havesched = 1; next }

function delta(a, b) { a = b - a; return a < 0 ? a + 4294967296 : a }   # /proc/interrupts wraps at 32 bits
function row(text, values, i) {
    printf "%-34s", substr(text, 1, 34)
    for (i = 1; i <= ncpu; i++) printf "%10.1f", values[i]
    printf "\n"
}
END {
    t = up[1] - up[0]
    if (t <= 0 || !ncpu) { print "noise.sh: could not read /proc" > "/dev/stderr"; exit 1 }
    printf "%-20s %.2f s\n\n%-34s", "window", t, "per second"
    for (i = 1; i <= ncpu; i++) printf "%10s", core[i]
    printf "\n"
    for (k = 1; k <= nkey; k++) {
        show = 0
        for (i = 1; i <= ncpu; i++) {
            v[i] = delta(irq[0, order[k], i], irq[1, order[k], i]) / t
            sum[i] += v[i]
            if (v[i] >= min) show = 1
        }
        if (show) row("  " label[order[k]], v)
    }
    row("INTERRUPTS", sum)
    if (havesched) {
        for (i = 1; i <= ncpu; i++) v[i] = (slices[1, core[i]] - slices[0, core[i]]) / t
        row("TASKS SWITCHED IN", v)
    }
    printf "\n"
    for (k = 1; k <= nsoft; k++) {
        show = 0
        for (i = 1; i <= ncpu; i++) {
            v[i] = delta(soft[0, softorder[k], core[i]], soft[1, softorder[k], core[i]]) / t
            if (v[i] >= min) show = 1
        }
        if (show) row("  softirq " softorder[k], v)
    }
    for (i = 1; i <= ncpu; i++) all += sum[i]
    printf "\nwhole machine: %.1f interrupts/s, %.1f context switches/s\n", all, (total[1] - total[0]) / t
}'
