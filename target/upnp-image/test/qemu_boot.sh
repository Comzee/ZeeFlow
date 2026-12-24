#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# qemu_boot.sh CARD.img KERNEL_DIR RUN_DIR: boot the finished card's RAM system on QEMU's raspi4b and read what came up.
#
# What it shows: /init reaches ready on this root with the card's own boot words; rcS runs to its end with no card and no network card
# (QEMU's raspi4b shows the kernel neither) and says so in its log, so the start never hangs on either; a host key is made; dropbear
# listens on 22; MPD starts on this root and listens on 127.0.0.1:6600, on core 0 only; upmpdcli waits for an address; an output module
# that does not load leaves the system up; root's login is the one the card was built with.
# What it cannot show (the board does): the firmware's start of the card, the card's mount and the kept host key, DHCP, the clock,
# upmpdcli and discovery, the module and sound. play.sh shows the renderer itself.
# RUN_DIR: a directory for this test alone; it is DELETED first and made anew.
# KERNEL_DIR: the cm4-nohz-dev build of ../../kernel (Image, bcm2711-rpi-4-b.dtb): a prod kernel has no serial console to read.
# Needs qemu-system-arm, mtools, zstd, cpio, python3.
set -euo pipefail
die() { printf 'qemu_boot.sh: %s\n' "$*" >&2; exit 1; }
CARD=${1:?usage: qemu_boot.sh CARD.img KERNEL_DIR RUN_DIR}; KD=${2:?}; RUN=${3:?}
[ -s "$CARD" ] && [ -s "$KD/Image" ] && [ -s "$KD/bcm2711-rpi-4-b.dtb" ] || die "no card, or KERNEL_DIR has no Image and bcm2711-rpi-4-b.dtb"
DEADLINE=${QEMU_DEADLINE:-120}
rm -rf "$RUN"; mkdir -p "$RUN/fat" "$RUN/ov/etc/upnp"
START=$(python3 -I -c 'import struct,sys; print(struct.unpack("<I", open(sys.argv[1],"rb").read(512)[454:458])[0])' "$CARD")
dd if="$CARD" of="$RUN/p1.vfat" bs=512 skip="$START" status=none
MTOOLS_SKIP_CHECK=1 mcopy -i "$RUN/p1.vfat" ::initramfs.zst ::cmdline.txt "$RUN/fat/"
# the overlay: one more inittab line and its script, which writes the report to the console once the services had time to start
zstd -dc "$RUN/fat/initramfs.zst" | python3 -I -c '
import sys
d = sys.stdin.buffer.read(); off = 0
while True:
    f = [int(d[off+6+8*i:off+14+8*i], 16) for i in range(13)]
    name = d[off+110:off+110+f[11]-1].decode(); off = (off+110+f[11]+3) & ~3
    if name == "etc/inittab": sys.stdout.buffer.write(d[off:off+f[6]]); break
    if name == "TRAILER!!!": sys.exit("no etc/inittab")
    off = (off+f[6]+3) & ~3' > "$RUN/ov/etc/inittab"
echo '::once:/etc/upnp/qemu-report' >> "$RUN/ov/etc/inittab"
cat > "$RUN/ov/etc/upnp/qemu-report" << 'EOF'
#!/bin/sh
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
say() { echo "REPORT $*" > /dev/console; }
i=0; while [ $i -lt 45 ] && ! { netstat -ltn 2> /dev/null | grep -q ':6600 ' && netstat -ltn 2> /dev/null | grep -q ':22 '; }; do sleep 1; i=$((i + 1)); done
say "waited $i s"
say "cmdline $(cat /proc/cmdline)"
sed 's/^/REPORT bootlog /' /run/log/boot.log > /dev/console
say "card $(grep -c ' /boot vfat ro' /proc/mounts) hostkey-on-card $(ls /boot/zf-upnp/dropbear_ed25519_host_key 2> /dev/null | wc -l) hostkey-same $(cmp -s /boot/zf-upnp/dropbear_ed25519_host_key /etc/dropbear/dropbear_ed25519_host_key && echo yes || echo no)"
say "lease $(cat /run/dhcp.ip 2> /dev/null) route $(ip route | sed -n 's/^default via \([0-9.]*\).*/\1/p') dns $(sed -n 's/^nameserver //p' /run/resolv.conf | tr '\n' ' ')"
say "listen $(netstat -ltn 2> /dev/null | awk '/LISTEN/ {print $4}' | sort | tr '\n' ' ')"
for p in dropbear mpd upmpdcli; do
    pid=$(pidof $p | awk '{print $NF}')
    say "proc $p pid ${pid:-none} cpus $([ -n "$pid" ] && sed -n 's/^Cpus_allowed_list:[[:space:]]*//p' /proc/$pid/status)"
done
say "shadow $(cut -d: -f1,2 /etc/shadow | tr '\n' ' ')keys $(grep -c . /root/.ssh/authorized_keys 2> /dev/null || echo 0)"
say "module $(cat /run/zfrelease-load.status 2> /dev/null)"
say "name $(sed -n 's/^friendlyname = //p' /run/upmpdcli.conf) hostname $(hostname)"
say "date $(date -u +%Y) sntp $(tail -n 1 /run/log/ntpd.log 2> /dev/null)"
sed 's/^/REPORT mpdlog /' /run/log/mpd.log > /dev/console 2> /dev/null
tail -n 5 /run/log/upmpdcli.log 2> /dev/null | sed 's/^/REPORT upmpdclilog /' > /dev/console
say "end"
EOF
chmod 755 "$RUN/ov/etc/upnp/qemu-report"
(cd "$RUN/ov" && find . | LC_ALL=C sort | cpio -o -H newc --quiet -R 0:0 2> /dev/null | zstd -q) > "$RUN/ov.cpio.zst"
cat "$RUN/fat/initramfs.zst" "$RUN/ov.cpio.zst" > "$RUN/initrd"
# the card's own boot words, with the console QEMU shows in the place of the card's
CMD="console=ttyAMA1,115200 loglevel=4 $(tr ' ' '\n' < "$RUN/fat/cmdline.txt" | grep -v -e '^console=' -e '^quiet$' -e '^loglevel=' -e '^printk\.' | tr '\n' ' ')"
: > "$RUN/console.log"
timeout "$DEADLINE" qemu-system-aarch64 -M raspi4b -kernel "$KD/Image" -dtb "$KD/bcm2711-rpi-4-b.dtb" -initrd "$RUN/initrd" -append "$CMD" \
    -display none -monitor none -serial "file:$RUN/console.log" -no-reboot -nic none > "$RUN/qemu.out" 2>&1 &
q=$!
for _ in $(seq "$DEADLINE"); do grep -q '^REPORT end' "$RUN/console.log" && break; kill -0 $q 2> /dev/null || break; sleep 1; done
kill $q 2> /dev/null || true; wait $q 2> /dev/null || true
grep -a -E '^(REPORT|init: ready)' "$RUN/console.log" | tr -d '\r' > "$RUN/report.txt" || true
fail=0
want() { if grep -a -q -E "$2" "$RUN/report.txt"; then echo "ok    $1"; else echo "FAIL  $1  (no line matching: $2)"; fail=1; fi; }
want "init reached ready" '^init: ready name=pi-upnp'
want "the boot words of the two-core layout" '^REPORT cmdline .*maxcpus=2 irqaffinity=0 rcu_nocbs=1 isolcpus=domain,1'
want "rcS went on without a card and said so" '^REPORT bootlog rcS: no card partition'
want "rcS made a host key" '^REPORT bootlog rcS: a new SSH host key'
want "rcS went on without eth0 and said so" '^REPORT bootlog rcS: no eth0 after'
want "dropbear listens on 22 and MPD on 127.0.0.1:6600" '^REPORT listen .*127\.0\.0\.1:6600 .*:22 |^REPORT listen .*:22 .*127\.0\.0\.1:6600 '
want "dropbear runs" '^REPORT proc dropbear pid [0-9]+'
want "MPD runs on CPU 0" '^REPORT proc mpd pid [0-9]+ cpus 0$'
want "upmpdcli waits for a lease (none here)" '^REPORT proc upmpdcli pid none'
want "a module that does not load leaves the system up" '^REPORT module insmod-failed'
want "root's login: a key only, or no password" '^REPORT shadow root:\*? .*keys [01]$'
want "the renderer's name and the hostname" '^REPORT name ZeeFlow hostname zf-upnp'
want "the report is whole" '^REPORT end'
echo "QEMUBOOT $([ $fail = 0 ] && echo PASS || echo FAIL) ($RUN/report.txt)"
exit $fail
