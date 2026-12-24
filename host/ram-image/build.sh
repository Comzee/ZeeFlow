#!/bin/sh
# SPDX-License-Identifier: MIT
# Build a RAM-only Linux system as two files: a kernel and an initramfs. No root, no compiler.
# Usage: ./build.sh [x86_64|aarch64] [production|debug]
# Settings (environment):
#   APP=dir       your program: a directory with an executable "start"; copied to /app (default: ./app)
#   FLAVOR=virt   Alpine kernel: "virt" for a VM, "lts" for a real PC (bigger, has the drivers)
#   NICS="..."    network drivers to include, by module name
#   OUT=dir       output directory (default: ./out/<arch>-<variant>)
#   DL=dir        where downloads are kept (default: ./dl). Keep this directory: Alpine removes old versions.
# Needs: sh, curl, tar, gzip, cpio (GNU), sha256sum.
set -eu
umask 022
export LC_ALL=C

here=$(cd "$(dirname "$0")" && pwd)
arch=${1:-x86_64}
variant=${2:-production}
flavor=${FLAVOR:-virt}
vm_nics="virtio_net e1000e vmxnet3 hv_netvsc"
pc_nics="igb igc realtek r8169 atlantic"        # r8169 finds its card only if "realtek" (the PHY driver) is loaded first
if [ "$flavor" = virt ]; then nics=${NICS:-$vm_nics}; else nics=${NICS:-$vm_nics $pc_nics}; fi
# A debug image for a real PC also takes the drivers of a USB keyboard, for its shell on the screen.
[ "$flavor-$variant" != lts-debug ] || nics="$nics xhci-pci usbhid hid-generic"
app=${APP:-$here/app}
out=${OUT:-$here/out/$arch-$variant}
dl=${DL:-$here/dl}
repo=${REPO:-https://dl-cdn.alpinelinux.org/alpine/v3.25/main}
stamp=1700000000        # one fixed file time, so the same inputs give the same bytes

case $arch in x86_64|aarch64) ;; *) echo "unknown architecture: $arch" >&2; exit 2 ;; esac
case $variant in production|debug) ;; *) echo "unknown variant: $variant" >&2; exit 2 ;; esac
[ -x "$app/start" ] || { echo "no executable $app/start" >&2; exit 2; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM
mkdir -p "$dl/$arch" "$out" "$work/root" "$work/pkg"

# 1. Download the packages named in inputs.lock and check them.
get() {     # get <package prefix>: prints the path of the checked file
    line=$(grep -E "^[0-9a-f]{64} +$arch +$1-[0-9]" "$here/inputs.lock") || { echo "no $1 for $arch in inputs.lock" >&2; return 1; }
    sum=$(echo "$line" | awk '{print $1}')
    file=$(echo "$line" | awk '{print $3}')
    [ -f "$dl/$arch/$file" ] || curl -fsS -o "$dl/$arch/$file" "$repo/$arch/$file" || return 1
    echo "$sum  $dl/$arch/$file" | sha256sum -c - >/dev/null || { echo "checksum mismatch: $file" >&2; return 1; }
    echo "$dl/$arch/$file"
}
kernel_pkg=$(get "linux-$flavor")
busybox_pkg=$(get busybox-static)
tar -xzf "$kernel_pkg" -C "$work/pkg" 2>/dev/null
tar -xzf "$busybox_pkg" -C "$work/pkg" 2>/dev/null

# 2. The file tree of the running system.
root=$work/root
mkdir -p "$root/bin" "$root/etc" "$root/lib/modules" "$root/proc" "$root/sys" "$root/dev"
cp "$work/pkg/bin/busybox.static" "$root/bin/busybox"
cp "$here/init" "$root/init"
cp -R "$app" "$root/app"
echo "$variant" > "$root/etc/variant"
[ "$variant" = production ] || mkdir "$root/tmp"

# 3. The network drivers and what they depend on, in load order.
moddir=$(echo "$work"/pkg/lib/modules/*)
add_module() {      # add_module <path below moddir>, dependencies first
    deps=$(grep "^$1:" "$moddir/modules.dep" | cut -d: -f2-)
    # modules.dep lists the nearest dependency first, so load it backwards
    rev=; for d in $deps; do rev="$d $rev"; done
    for m in $rev "$1"; do
        name=$(basename "$m" .gz)
        [ -f "$root/lib/modules/$name" ] && continue
        gzip -dc "$moddir/$m" > "$root/lib/modules/$name"
        echo "$name" >> "$root/lib/modules/order"
    done
}
: > "$root/lib/modules/order"
for nic in $nics; do
    path=$(cut -d: -f1 "$moddir/modules.dep" | grep "/$nic\.ko\.gz$" || true)
    if [ -n "$path" ]; then add_module "$path"; else echo "note: driver $nic is built in or absent in this kernel"; fi
done

# 4. Manifest: every file with its sha256. Its own sha256 is the image id.
chmod 755 "$root/init" "$root/bin/busybox"
(cd "$root" && find . -type f | sort | xargs sha256sum) > "$out/manifest.txt"
id=$(sha256sum < "$out/manifest.txt" | cut -c1-16)
echo "$id" > "$root/etc/image-id"

# 5. Pack: sorted names, owner root, fixed times.
find "$root" -exec touch -h -d "@$stamp" {} +
(cd "$root" && find . | sort | cpio -o -H newc -R 0:0 --reproducible --quiet) | gzip -9n > "$out/initramfs.cpio.gz"
cp "$work/pkg/boot/vmlinuz-$flavor" "$out/vmlinuz"
echo "$arch" > "$out/arch"
# An ARM kernel comes packed inside a small UEFI program ("zimg"). Unpack it too: some hypervisors want it bare.
rm -f "$out/Image"
if [ "$(dd if="$out/vmlinuz" bs=1 skip=4 count=4 2>/dev/null)" = zimg ]; then
    word() { od -An -tu4 -j "$1" -N 4 "$out/vmlinuz" | tr -d ' '; }      # offset and size of the packed kernel
    tail -c "+$(($(word 8) + 1))" "$out/vmlinuz" | head -c "$(word 12)" | gzip -dc > "$out/Image"
fi
(cd "$out" && sha256sum vmlinuz initramfs.cpio.gz $(ls Image 2>/dev/null) > SHA256SUMS)
echo "image $id ($arch, $variant): $out"
ls -l "$out" | awk 'NR>1 {print $5, $9}'
