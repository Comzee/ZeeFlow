#!/bin/sh
# SPDX-License-Identifier: MIT
# Boot the image in an emulator with a virtual USB DAC, send it 10 s of noise, compare what the DAC got.
#   ./try-in-qemu.sh OUT      (OUT: the directory build-image.sh wrote). Touches no real audio device.
# Needs: qemu-system-x86, ffmpeg, netcat-openbsd, python3
set -eu
out=$(cd "$1" && pwd); t=$(mktemp -d); q=
trap '[ -z "$q" ] || kill "$q" 2>/dev/null || true; rm -rf "$t"' EXIT
kvm=; [ -w /dev/kvm ] && kvm="-enable-kvm -cpu host"
qemu-system-x86_64 $kvm -smp 2 -m 1024 -nodefaults -nographic -no-reboot \
    -kernel "$out/vmlinuz" -initrd "$out/target.cpio.zst" \
    -append "console=ttyS0 panic=-1 target_ip=10.0.2.15/24 target_cpu=1 irqaffinity=0 isolcpus=domain,managed_irq,1" \
    -serial "file:$t/log" -device e1000e,netdev=n \
    -netdev user,id=n,restrict=on,hostfwd=tcp:127.0.0.1:18901-:18901 \
    -audiodev "wav,id=w,path=$t/dac.wav,out.frequency=48000,out.channels=2,out.format=s16" \
    -device qemu-xhci -device usb-audio,audiodev=w &
q=$!
wait_for() { n=0; until grep -q "$1" "$t/log" 2>/dev/null; do
    n=$((n+1)); [ $n -lt 120 ] || { cat "$t/log"; echo "no '$1'" >&2; exit 1; }; sleep 0.5; done; }
wait_for 'target: ready'
ffmpeg -hide_banner -loglevel error -f lavfi -i "anoisesrc=r=48000:d=10:a=0.3:seed=7" -ac 2 -f s16le "$t/track.raw"
{ echo "48000 S16_LE"; cat "$t/track.raw"; } | nc -N 127.0.0.1 18901
wait_for 'target: finished'
kill "$q"; wait "$q" 2>/dev/null || true; q=
grep 'target:' "$t/log"
python3 -I - "$t" <<'P'
import array, sys
d = sys.argv[1]
a = array.array('h', open(d + '/track.raw', 'rb').read())
c = array.array('h', open(d + '/dac.wav', 'rb').read()[44:])
# The virtual DAC has a volume control of its own, at 240/255: every sample must be that, to one step.
ok = len(c) >= len(a) and max(abs(y - x * 240 / 255) for x, y in zip(a, c)) <= 1
print(len(a) // 2, 'frames sent;', 'all arrived, in order' if ok else 'NOT the same')
sys.exit(not ok)
P
