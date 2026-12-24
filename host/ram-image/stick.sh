#!/bin/sh
# SPDX-License-Identifier: MIT
# Lay out the files of a UEFI boot stick for a PC, or for a virtual machine that starts from a disk (x86 and ARM). It writes to a directory, never to a device.
# Usage: ./stick.sh <image directory from build.sh> <stick directory> <release name> "<kernel command line>"
# Run it again with another release name for an update: the new release becomes the default, the old one stays in the menu.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
[ $# -eq 4 ] || { sed -n '2,5p' "$0"; exit 2; }
img=$1; stick=$2; rel=$3; cmdline=$4
dl=${DL:-$here/dl}
case $rel in ''|*[!a-z0-9.-]*) echo "release name: lower-case letters, digits, dot, minus" >&2; exit 2 ;; esac
[ ! -e "$stick/zeeflow/$rel" ] || { echo "release $rel is already there; use a new name" >&2; exit 1; }
(cd "$img" && sha256sum -c SHA256SUMS >/dev/null)
arch=$(cat "$img/arch")
case $arch in x86_64) efi=x64; boot=BOOTX64.EFI ;; aarch64) efi=aa64; boot=BOOTAA64.EFI ;; *) echo "unknown architecture: $arch" >&2; exit 2 ;; esac

line=$(grep -E " $arch +systemd-boot-[0-9]" "$here/inputs.lock")
pkg=$dl/$arch/$(echo "$line" | awk '{print $3}')
mkdir -p "$dl/$arch"
[ -f "$pkg" ] || curl -fsS -o "$pkg" "${REPO:-https://dl-cdn.alpinelinux.org/alpine/v3.25/main}/$arch/$(basename "$pkg")"
echo "$(echo "$line" | awk '{print $1}')  $pkg" | sha256sum -c - >/dev/null

mkdir -p "$stick/EFI/BOOT" "$stick/loader/entries" "$stick/zeeflow/$rel"
tar -xzOf "$pkg" "usr/lib/systemd/boot/efi/systemd-boot$efi.efi" 2>/dev/null > "$stick/EFI/BOOT/$boot"
cp "$img/vmlinuz" "$img/initramfs.cpio.gz" "$stick/zeeflow/$rel/"
(cd "$img" && sha256sum vmlinuz initramfs.cpio.gz) > "$stick/zeeflow/$rel/SHA256SUMS"
(cd "$stick/zeeflow/$rel" && sha256sum -c SHA256SUMS >/dev/null)
cat > "$stick/loader/entries/$rel.conf" <<EOF
title   ZeeFlow host $rel
linux   /zeeflow/$rel/vmlinuz
initrd  /zeeflow/$rel/initramfs.cpio.gz
options $cmdline
EOF
# Written last: until here the stick still starts the old release.
printf 'default %s.conf\ntimeout 3\neditor no\n' "$rel" > "$stick/loader/loader.conf.new"
mv "$stick/loader/loader.conf.new" "$stick/loader/loader.conf"
echo "default release: $rel; on the stick: $(ls "$stick/zeeflow" | tr '\n' ' ')"
