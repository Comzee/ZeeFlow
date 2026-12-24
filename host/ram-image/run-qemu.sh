#!/bin/sh
# SPDX-License-Identifier: MIT
# Boot an image made by build.sh in QEMU, without root. The guest's port 18080 appears on 127.0.0.1:$PORT.
# Usage: ./run-qemu.sh [x86_64|aarch64] [production|debug]
# Then, in another terminal:  nc 127.0.0.1 18080     Stop with Ctrl-A x.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
arch=${1:-x86_64}
variant=${2:-debug}
img=${OUT:-$here/out/$arch-$variant}
port=${PORT:-18080}
append="quiet panic=-1 zf.ip=10.0.2.15/24 zf.gw=10.0.2.2"
accel=tcg; cpu=max          # another architecture: emulated, slow, good enough to see that it boots
if [ "$(uname -m)" = "$arch" ] && [ -w /dev/kvm ]; then accel=kvm; cpu=host; fi
case $arch in
    x86_64)  machine=q35;  console=ttyS0 ;;
    aarch64) machine=virt; console=ttyAMA0 ;;
esac
[ "$variant" = production ] || append="console=$console $append"
exec "qemu-system-$arch" -M "$machine" -accel "$accel" -cpu "$cpu" -smp 2 -m 512 \
    -nodefaults -display none -serial mon:stdio \
    -kernel "$img/vmlinuz" -initrd "$img/initramfs.cpio.gz" -append "$append" \
    -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:$port-:18080" -device virtio-net-pci,netdev=n0
