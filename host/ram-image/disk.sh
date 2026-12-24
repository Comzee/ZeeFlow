#!/bin/sh
# SPDX-License-Identifier: MIT
# Turn a stick directory made by stick.sh into one file: a disk image, or a CD image if the name ends in .iso. UEFI only.
# Usage: ./disk.sh <stick directory> <disk.img | host.iso>      No root: it only writes the file.
# Needs: mtools; sfdisk (util-linux) for a disk image, xorriso for an .iso
# Convert a disk image for a hypervisor:  qemu-img convert -O vmdk|vhdx|vdi disk.img host.vmdk
set -eu
[ $# -eq 2 ] || { sed -n '2,5p' "$0"; exit 2; }
[ -d "$1/EFI" ] || { echo "$1 is not a stick directory" >&2; exit 2; }
case $2 in /dev/*) echo "write to a file, then copy the file to the device yourself" >&2; exit 2 ;; esac
kb=$(du -sk "$1" | cut -f1)
rm -f "$2"
case $2 in
*.iso)      # the CD holds one FAT image with everything in it; the firmware starts from that
    tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT INT TERM
    mb=$((kb / 1024 + 4))
    [ $mb -lt 32 ] || { echo "more than one or two releases do not fit in a CD start image (32 MB): use a disk image" >&2; exit 1; }
    truncate -s "${mb}M" "$tmp/efi.img"
    mformat -i "$tmp/efi.img" -T $((mb * 2048)) -v ZEEFLOW ::
    mcopy -i "$tmp/efi.img" -s "$1"/* ::
    xorriso -as mkisofs -quiet -V ZEEFLOW -o "$2" -e efi.img -no-emul-boot "$tmp"
    ;;
*)
    mb=$((kb / 1024 + 64)); [ $mb -ge 100 ] || mb=100
    truncate -s "${mb}M" "$2"
    printf 'label: gpt\nstart=2048, type=U\n' | sfdisk -q "$2"        # one EFI system partition, 1 MiB in
    mformat -i "$2@@1M" -T $(((mb - 2) * 2048)) -F -v ZEEFLOW ::
    mcopy -i "$2@@1M" -s "$1"/* ::
    ;;
esac
echo "$2: $mb MB"
