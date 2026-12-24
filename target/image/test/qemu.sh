#!/bin/bash
# SPDX-License-Identifier: MIT
# A whole update on a simulated Pi (QEMU): the real kernel, the real image, the real zf-slot, a card in a file. 5 to 15 minutes.
#   test/qemu.sh --settings FILE --kernel DIR --receiver FILE [--aarch64-tc DIR] [--work DIR]
# DIR is a dev build (its serial console is what this test reads). Two images are built, version q1 for the card and q2 for the update; then:
#   slot A starts -> writes q2 into slot B, starts it once -> it is on trial, is committed -> it starts by itself -> the rescue system -> off
# Not covered, because QEMU has none of it: the Raspberry Pi firmware (this script reads autoboot.txt in its place), the network card, a DAC, so
# also no output module and no transfer from the PC (test_update.sh has that half). Needs qemu-system-aarch64, dtc, cpio besides build.sh's tools.
set -euo pipefail
export MTOOLS_SKIP_CHECK=1
here=$(cd "$(dirname "$0")/.." && pwd)
die() { echo "qemu.sh: $*" >&2; exit 1; }
settings="" kernel="" work=/var/tmp/zeeflow-pi-image build=()
while [ $# -gt 1 ]; do
    case $1 in
    --settings) settings=$2 ;; --kernel) kernel=$2 ;; --work) work=$2 ;;
    --receiver | --aarch64-tc) ;;
    *) die "unknown argument $1" ;;
    esac
    [ "$1" = --work ] || build+=("$1" "$2")
    shift 2
done
[ -n "$settings" ] && [ -n "$kernel" ] || { sed -n '4,5p' "$0"; exit 2; }
# shellcheck disable=SC1090,SC1091
{ . "$here/layout.conf"; . "$settings"; . "$here/boards/$BOARD/board.conf"; }
case $KERNEL in
cm4) machine=raspi4b dtb=bcm2711-rpi-4-b.dtb tty=ttyAMA1 ;;     # QEMU has the plain Pi 4 and 3; the kernel build has their device trees for this
cm3) machine=raspi3b dtb=bcm2837-rpi-3-b.dtb tty=ttyAMA0 ;;
*) die "no QEMU machine for a $KERNEL kernel" ;;
esac
for t in qemu-system-aarch64 fdtput cpio; do command -v $t > /dev/null || die "missing tool: $t"; done
mkdir -p "$work"
T=$(mktemp -d "$work/qemu.XXXXXX"); trap 'kill "$(cat "$T/pid" 2> /dev/null)" 2> /dev/null || true; rm -rf "$T"' EXIT
for v in q1 q2; do "$here/build.sh" "${build[@]}" --version $v --out "$T/out" --work "$work" > "$T/build.log" || { cat "$T/build.log"; die "the image did not build"; }; done
card=$T/out/$BOARD-q1.card.img new=$T/out/$BOARD-q2.slot.vfat
truncate -s 2G "$card"
SHA=$(sha256sum < "$new" | cut -d' ' -f1)
pass=0 fail=0
ck() { if grep -aqE -- "$2" "$T/log"; then pass=$((pass + 1)); echo "ok    $1"; else fail=$((fail + 1)); echo "FAIL  $1 (no '$2')"; fi; }
no() { if grep -aqE -- "$2" "$T/log"; then fail=$((fail + 1)); echo "FAIL  $1 ('$2')"; else pass=$((pass + 1)); echo "ok    $1"; fi; }

# start PARTITION TRYBOOT 'COMMANDS': what the firmware does, then the commands inside, once SSH answers. Ends when the board restarts or switches off.
start() {
    local at
    case $1 in 1) at=$P1_START ;; 2) at=$P2_START ;; 3) at=$P3_START ;; *) die "partition '$1'?" ;; esac
    rm -rf "$T/b" "$T/o"; mkdir -p "$T/b" "$T/o/etc" "$T/o/test"
    mcopy -n -i "$card@@$((at * 512))" ::kernel8.img ::initramfs.zst ::cmdline.txt "$T/b"
    cp "$kernel/$dtb" "$T/b/dtb"
    fdtput -p -t i "$T/b/dtb" /chosen/bootloader partition "$1"
    fdtput -p -t i "$T/b/dtb" /chosen/bootloader tryboot "$2"
    # this simulated card controller reads zeros by DMA; without it the driver copies by hand
    [ $machine != raspi3b ] || fdtput -d "$T/b/dtb" /soc/mmc@7e202000 dmas
    # a second archive behind the image's own adds the test to its start list
    zstd -dqc "$T/b/initramfs.zst" | (cd "$T/o" && cpio -id --quiet etc/inittab)
    echo '::once:/bin/sh /test/run' >> "$T/o/etc/inittab"
    [ -z "${4:-}" ] || gzip -1 < "$4" > "$T/o/test/new.gz"
    cat > "$T/o/test/run" <<X
i=0; while ! grep -qi ': [0-9A-F]*:0016 0*:0000 0A' /proc/net/tcp && [ \$i -lt 60 ]; do sleep 1; i=\$((i + 1)); done
sleep 3
echo "TEST ssh \$(echo | nc -w 5 127.0.0.1 22 | head -n 1 | tr -d '\r')"
echo "TEST port18900 \$(grep -ci ': [0-9A-F]*:49D4 0*:0000 0A' /proc/net/tcp)"
echo "TEST cpus \$(cat /sys/devices/system/cpu/online) isolated \$(cat /sys/devices/system/cpu/isolated) watchdogs \$(ls /dev/watchdog* 2> /dev/null | wc -l)"
zf-slot status | sed 's/^/TEST /'
$3
X
    (cd "$T/o" && find . -mindepth 1 | sort | cpio -o -H newc -R 0:0 --quiet | zstd -q -3) > "$T/overlay"
    cat "$T/b/initramfs.zst" "$T/overlay" > "$T/b/initrd"
    : > "$T/log"
    qemu-system-aarch64 -M $machine -kernel "$T/b/kernel8.img" -dtb "$T/b/dtb" -initrd "$T/b/initrd" -append "$(cat "$T/b/cmdline.txt") console=$tty,115200" \
        -drive "file=$card,if=sd,format=raw" -display none -monitor none -serial "file:$T/log" -no-reboot -nic none > "$T/qemu.out" 2>&1 &
    echo $! > "$T/pid"
    local n=0
    while kill -0 "$(cat "$T/pid")" 2> /dev/null; do
        [ $n -lt 600 ] || { kill "$(cat "$T/pid")"; fail=$((fail + 1)); echo "FAIL  no end after 600 s"; break; }
        sleep 1; n=$((n + 1))
    done
    wait 2> /dev/null || true
    grep -v "has been disabled!" "$T/qemu.out" || true
    cp "$T/log" "$work/qemu-$BOARD-$((++round)).log"
    echo "----  partition $1 ran $n s (log: $work/qemu-$BOARD-$round.log)"
}
round=0
# the number that autoboot.txt on the card names in [all] or [tryboot]
names() { mcopy -n -i "$card@@$((P1_START * 512))" ::autoboot.txt - | awk -v s="[$1]" '/^\[/ { on = $0 == s } on && sub(/^boot_partition=/, "")'; }
is() { if [ "$2" = "$3" ]; then pass=$((pass + 1)); echo "ok    $1"; else fail=$((fail + 1)); echo "FAIL  $1: '$2', expected '$3'"; fi; }
alive() { ck "$1: SSH answers" "TEST ssh SSH-2.0-dropbear"; ck "$1: no watchdog device" "watchdogs 0"; no "$1: nothing crashed" "Kernel panic|Oops|init: .*within"; }

is "a new card starts slot A" "$(names all)" 2
start 2 0 "zf-slot write 3 $SHA < /test/new.gz 2>&1; zf-slot select 3 $SHA 2>&1" "$new"
alive "slot A"; ck "slot A: the receiver listens" "TEST port18900 1"; ck "slot A: two cores, core 1 kept free" "TEST cpus 0-1 isolated 1"
ck "slot A: committed" "TEST mode=committed"; ck "the update is written and read back" "written slot=3"; ck "slot B is started once" "starting partition 3 once"
is "power off now would start slot A" "$(names all)" 2; is "the trial is slot B" "$(names tryboot)" 3

start 3 "$([ "$TRY" = tryboot ] && echo 1 || echo 0)" "zf-slot commit 3 $SHA 2>&1; reboot"
alive "slot B"; ck "slot B: the new version" "TEST version=q2"; ck "slot B: on trial" "TEST mode=trial"; ck "slot B: committed after its check" "committed slot=3"
is "every start is slot B from now on" "$(names all)" 3

start "$(names all)" 0 "zf-slot rescue 2>&1"
alive "slot B again"; ck "slot B again: committed" "TEST mode=committed"; ck "the rescue system is started" "starting partition 1 once"

start 1 0 "poweroff"
alive "rescue"; ck "rescue: it knows what it is" "TEST mode=rescue"; ck "rescue: no receiver" "TEST port18900 0"
echo "qemu $BOARD: $pass passed, $fail failed"
[ $fail = 0 ]
