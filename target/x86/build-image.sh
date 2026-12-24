#!/bin/sh
# SPDX-License-Identifier: MIT
# Build a RAM-only x86 target: a Debian kernel plus one small initramfs. No root needed.
#   ./build-image.sh ROOT OUT
# ROOT: a directory with an unpacked Debian linux-image package
#       (apt-get download linux-image-6.12.117+deb13-amd64 && dpkg-deb -x linux-image-*.deb ROOT)
# OUT:  gets vmlinuz and target.cpio.zst
# Needs on the build machine: busybox-static, alsa-utils, util-linux, kmod, cpio, zstd, xz-utils
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$1" && pwd); mkdir -p "$2"; out=$(cd "$2" && pwd)
mods=$root/usr/lib/modules; [ -d "$mods" ] || mods=$root/lib/modules
base=${mods%/lib/modules}; ver=$(ls "$mods")
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin" "$work/proc" "$work/sys" "$work/dev" "$work/modules" "$work/usr/share"

# 1. Programs: busybox, aplay, chrt and taskset, with the libraries they need.
cp "$(command -v busybox)" "$work/bin/busybox"
for a in sh mount mkdir insmod sleep ls grep head ip udhcpc cat echo awk nc stat rm ifconfig; do
    busybox --list | grep -qx "$a" || { echo "this busybox has no $a" >&2; exit 1; }
    ln -s busybox "$work/bin/$a"
done
for p in aplay chrt taskset; do
    cp "$(command -v $p)" "$work/bin/$p"
    ldd "$work/bin/$p" | grep -o '/[^ ]*' | while read -r lib; do
        mkdir -p "$work$(dirname "$lib")"; cp -L "$lib" "$work$lib"
    done
done
cp -r /usr/share/alsa "$work/usr/share/alsa"
cp "$here/init" "$work/init"; cp "$here/take-and-play" "$work/bin/take-and-play"
cat > "$work/bin/dhcp-script" <<'D'
#!/bin/sh
[ "$1" = bound ] && ifconfig "$interface" "$ip" netmask "$subnet"
exit 0
D
chmod 755 "$work/init" "$work/bin/take-and-play" "$work/bin/dhcp-script"

# 2. Kernel modules, in load order: USB, USB audio, the common wired network cards.
depmod -b "$base" "$ver"
for m in xhci_pci ehci_pci snd_usb_audio igc e1000e r8169 igb ${EXTRA_MODULES:-}; do
    modprobe -d "$base" -S "$ver" --show-depends "$m" | awk '$1=="insmod"{print $2}'
done | awk '!seen[$0]++' | while read -r f; do
    n=$(basename "${f%.xz}")
    case $f in *.xz) xz -dc "$f" > "$work/modules/$n";; *) cp "$f" "$work/modules/$n";; esac
    echo "/modules/$n" >> "$work/modules.list"
done

# 3. Pack.
(cd "$work" && find . | sort | cpio -o -H newc -R 0:0 --quiet) | zstd -19 -q -f -o "$out/target.cpio.zst"
cp "$root"/boot/vmlinuz-* "$out/vmlinuz"
ls -l "$out"
