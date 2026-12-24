#!/bin/bash
# SPDX-License-Identifier: MIT
# Build the image of one target on a PC, without root:
#   build.sh --settings FILE --kernel DIR [--receiver FILE [--module FILE]] [--rescue-kernel DIR] [--quiet] [--aarch64-tc DIR]
#            [--version V] [--out DIR] [--work DIR]
#
#   --settings       your copy of settings.example
#   --kernel         a build of target/kernel (its out/VARIANT directory)
#   --receiver       zeeflow-receiver for the board: static, 64-bit ARM (target/receiver). Without it you get a card with the rescue system
#                    only: the right first step on a new board
#   --module         zfrelease.ko, built for exactly this kernel (target/driver). Without it no output module is loaded
#   --rescue-kernel  another kernel for the rescue system, for example the dev build beside a prod build for listening
#   --quiet          the live image prints nothing (for a prod kernel, which has no serial console)
#   --aarch64-tc     the unpacked compiler of target/receiver (its toolchain.sh) instead of the PC's aarch64-linux-gnu-gcc
#   --out            default ./out, --work default /var/tmp/zeeflow-pi-image (downloads and temporary files)
# Writes OUT/BOARD-VERSION.card.img, the whole card for the first time, and OUT/BOARD-VERSION.slot.vfat, the live image alone, for zf-update.
# Both hold the board's private SSH key: never publish them.
#
# Needs: gcc-aarch64-linux-gnu, binutils, dosfstools, mtools, zstd, python3, curl, dpkg, openssh-client (Debian and Ubuntu names).
set -euo pipefail
umask 077
export LC_ALL=C TZ=UTC MTOOLS_SKIP_CHECK=1 SOURCE_DATE_EPOCH=1767225600   # one fixed time on every file: the same inputs, the same image
here=$(cd "$(dirname "$0")" && pwd)
die() { echo "build.sh: $*" >&2; exit 1; }
usage() { sed -n '3,/^set -euo/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'; exit 2; }
sha() { sha256sum < "$1" | cut -d' ' -f1; }

settings="" kernel="" receiver="" module="" rescue_kernel="" tc="" quiet=0 version=$(date +%Y%m%d.%H%M) out=$PWD/out work=/var/tmp/zeeflow-pi-image
while [ $# -gt 0 ]; do
    case $1 in
    --quiet) quiet=1; shift; continue ;;
    --settings) settings=${2:?} ;; --kernel) kernel=${2:?} ;; --receiver) receiver=${2:?} ;; --module) module=${2:?} ;;
    --rescue-kernel) rescue_kernel=${2:?} ;; --aarch64-tc) tc=$(realpath "${2:?}") ;; --version) version=${2:?} ;; --out) out=$(realpath -m "${2:?}") ;; --work) work=$(realpath -m "${2:?}") ;;
    *) usage ;;
    esac
    shift 2
done
[ -n "$settings" ] && [ -n "$kernel" ] || usage
[ -z "$module" ] || [ -n "$receiver" ] || die "--module needs --receiver"
rescue_kernel=${rescue_kernel:-$kernel}
cc() { if [ -n "$tc" ]; then LD_LIBRARY_PATH=$tc/usr/lib/x86_64-linux-gnu "$tc/usr/bin/aarch64-linux-gnu-gcc-15" --sysroot="$tc" "$@"; else aarch64-linux-gnu-gcc "$@"; fi; }
for t in "${tc:+$tc/usr/bin/}aarch64-linux-gnu-gcc${tc:+-15}" mkfs.vfat mcopy zstd python3 curl dpkg-deb ssh-keygen readelf; do command -v "$t" > /dev/null || die "missing tool: $t"; done

# ---- settings, board, and what they must not hold -----------------------------------------------------------------------------------
# shellcheck disable=SC1090,SC1091
{ . "$here/layout.conf"; . "$settings"; }
B=$here/boards/$BOARD
[ -f "$B/board.conf" ] || die "no board '$BOARD' (boards: $(ls "$here/boards" | tr '\n' ' '))"
# shellcheck disable=SC1090,SC1091
. "$B/board.conf"
plain() { case $2 in *[!A-Za-z0-9.:/_-]*) die "$1 holds a character it may not: '$2'" ;; esac; }
for v in HOSTNAME ADDRESS GATEWAY USB_ID version; do plain "$v" "${!v}"; done
[ -n "$HOSTNAME" ] && [ -n "$ADDRESS" ] || die "HOSTNAME and ADDRESS must be set"
case $ADDRESS in dhcp | */*) ;; *) die "ADDRESS is dhcp or address/prefix, for example 192.168.1.40/24" ;; esac
case $OUTPUT in usb | i2s) ;; *) die "$BOARD: OUTPUT is usb or i2s" ;; esac
[ -f "$AUTHORIZED_KEYS" ] || die "no public key $AUTHORIZED_KEYS (AUTHORIZED_KEYS): without one nobody could log in"
grep -q 'PRIVATE KEY' "$AUTHORIZED_KEYS" && die "$AUTHORIZED_KEYS is a PRIVATE key; AUTHORIZED_KEYS wants the .pub file"
python3 -I "$here/tools/hostkey.py" "$HOST_KEYS" "$HOSTNAME"

mkdir -p "$work/dl" "$out"
W=$(mktemp -d "$work/build.XXXXXX")
trap 'rm -rf "$W"' EXIT

# ---- downloads -----------------------------------------------------------------------------------------------------------------------
# shellcheck source=inputs.lock
. "$here/inputs.lock"
for p in "${PACKAGES[@]}"; do
    read -r n want url <<< "$p"
    f=$work/dl/$n-${want:0:12}.deb
    if [ ! -f "$f" ]; then
        echo "build.sh: downloading $n"
        for u in "$url" "$SNAPSHOT/${url#*/debian/}"; do
            curl -fsSL --retry 2 -o "$f.part" "$u" && [ "$(sha "$f.part")" = "$want" ] && mv "$f.part" "$f" && break
        done
        [ -f "$f" ] || die "cannot get $n with the sha256 of inputs.lock"
    fi
    [ "$(sha "$f")" = "$want" ] || die "$f is damaged: delete it"
    mkdir -p "$W/x/$n"
    dpkg-deb -x "$f" "$W/x/$n"
done
FW=$W/x/raspi-firmware/usr/lib/raspi-firmware

# ---- the kernels, the receiver, the module ---------------------------------------------------------------------------------------------
release() { sed -n 's/^release=//p' "$1/BUILDINFO"; }
for k in "$kernel" "$rescue_kernel"; do
    [ -f "$k/BUILDINFO" ] && [ -f "$k/$DTB" ] || die "$k is no kernel build for $BOARD (it needs Image, $DTB, BUILDINFO)"
    (cd "$k" && sha256sum -c --quiet MANIFEST.sha256) || die "$k is damaged"
    case $(release "$k") in *-"$KERNEL" | *-"$KERNEL"-*) ;; *) die "$BOARD needs a $KERNEL kernel, not $(release "$k")" ;; esac
done
is_arm64() { [ "$(od -An -tx1 -j18 -N2 "$1" | tr -d ' ')" = b700 ]; }
if [ -n "$receiver" ]; then
    is_arm64 "$receiver" || die "$receiver is not a 64-bit ARM program"
    [ "$(readelf -lW "$receiver" | grep -c INTERP)" = 0 ] || die "$receiver is not static: the image has no libraries for it"
fi
if [ -n "$module" ]; then
    info=$(tr '\0' '\n' < "$module" | grep -a -E '^(vermagic|name|backend)=' || true)
    grep -q "^vermagic=$(release "$kernel") " <<< "$info" || die "$module was built for another kernel: $(grep vermagic <<< "$info" || echo 'no vermagic')"
    grep -qx name=zfrelease <<< "$info" || die "$module is not zfrelease"
    if [ "$OUTPUT" = i2s ]; then grep -qx backend=i2s <<< "$info" || die "$BOARD plays over I2S: build the module with its I2S back-end"
    else ! grep -qx backend=i2s <<< "$info" || die "$BOARD plays over USB, and this module is the I2S one"; fi
fi

# ---- our own small programs ------------------------------------------------------------------------------------------------------------
for c in init/init src/reboot-arg src/nic-coalesce src/nic-txcsum; do
    cc -O2 -Wall -Wextra -Werror -static -s -ffile-prefix-map="$here"=. -Wl,--build-id=none -o "$W/${c##*/}" "$here/$c.c"
done

# ---- one system: its RAM file system and its boot partition ------------------------------------------------------------------------------
system() {  # ROLE KERNEL
    local role=$1 k=$2 R=$W/$1.root D=$W/$1.boot rel lib=usr/lib/aarch64-linux-gnu f p words
    rel=$(release "$k")
    mkdir -p "$R"/{proc,sys,dev,run,tmp,bin,sbin,root/.ssh,var/log,etc/target,etc/dropbear,usr/bin,usr/sbin,$lib} "$D"
    cp -a "$here/rootfs/." "$R/"
    ln -s usr/lib "$R/lib"
    ln -s aarch64-linux-gnu/ld-linux-aarch64.so.1 "$R/usr/lib/ld-linux-aarch64.so.1"
    ln -s /run/resolv.conf "$R/etc/resolv.conf"
    cp "$W/init" "$R/init"
    cp "$W/reboot-arg" "$R/usr/bin/"
    cp "$here/layout.conf" "$R/etc/target/"
    cp "$W/x/busybox-static/usr/bin/busybox" "$R/bin/"; ln -s busybox "$R/bin/sh"
    cp "$W/x/dropbear-bin/usr/sbin/dropbear" "$R/usr/sbin/"
    for f in $LIBC_KEEP; do cp -aL "$W/x/libc6/$lib/$f" "$R/$lib/"; done
    for p in libcrypt1 zlib1g libtomcrypt1 libtommath1 libgmp10; do cp -a "$W/x/$p/$lib/." "$R/$lib/"; done
    grep -v '^#' "$AUTHORIZED_KEYS" | grep . > "$R/root/.ssh/authorized_keys" || die "$AUTHORIZED_KEYS holds no key"
    cp "$HOST_KEYS/dropbear_ed25519_host_key" "$R/etc/dropbear/"
    printf '%s=%s\n' name "$BOARD-$role" version "$version" role "$role" board "$BOARD" kernel "$rel" try "$TRY" hostname "$HOSTNAME" address "$ADDRESS" \
        gateway "$GATEWAY" usb_id "$USB_ID" module "$([ "$role" = live ] && [ -n "$module" ] && echo yes || echo no)" > "$R/etc/target/image.conf"
    # The start list. sysinit lines run one after the other, in this order; the programs of the respawn lines start after all of them.
    {
        echo "::sysinit:/etc/rcS"
        echo "::sysinit:/usr/bin/zf-slot boot"
        if [ "$role" = live ]; then
            [ -z "$IRQ_NAMES" ] || echo "::sysinit:/usr/bin/irq-pin $IRQ_CPU $IRQ_NAMES"
            # the receiver asks for a 2 MiB network buffer; the kernel's limit is about 200 KB
            echo "::sysinit:/bin/busybox sysctl -w net.core.rmem_max=16777216"
            for f in $SYSCTL; do echo "::sysinit:/bin/busybox sysctl -w $f"; done
            if [ -n "$RX_USECS" ]; then cp "$W/nic-coalesce" "$R/usr/bin/"; echo "::sysinit:/usr/bin/nic-coalesce eth0 set $RX_USECS $RX_FRAMES"; fi
            if [ "$TX_CSUM" = off ]; then cp "$W/nic-txcsum" "$R/usr/bin/"; echo "::sysinit:/usr/bin/nic-txcsum eth0 off"; fi
            if [ -n "$module" ]; then
                mkdir -p "$R/usr/lib/modules/$rel"; cp "$module" "$R/usr/lib/modules/$rel/zfrelease.ko"
                echo "::sysinit:/usr/bin/zfrelease-load $OUTPUT /usr/lib/modules/$rel/zfrelease.ko $MODULE_ARGS"
            fi
            cp "$receiver" "$R/usr/bin/zeeflow-receiver"
            echo "::respawn:/bin/busybox taskset -c $RECEIVER_CPU /usr/bin/receiver-respawn $RECEIVER_ARGS"
        fi
        # -s no passwords, -j -k no tunnels, -K 15 a dead connection ends after 45 s, so that a cut update lets go of its lock; -E log to the console
        echo "::respawn:/usr/sbin/dropbear -F$([ "$role$quiet" = live1 ] || echo ' -E') -s -j -k -K 15 -p 22 -r /etc/dropbear/dropbear_ed25519_host_key"
        echo "::shutdown:/bin/sync"
    } > "$R/etc/inittab"
    [ "$role" = live ] || rm "$R/usr/bin/zfrelease-load" "$R/usr/bin/receiver-respawn" "$R/usr/bin/irq-pin"
    find "$R" -type d -exec chmod 755 {} +
    find "$R" -type f -exec chmod u=rwX,go=rX {} +
    chmod 755 "$R/init" "$R"/etc/rcS "$R"/etc/udhcpc.script "$R"/usr/bin/* "$R"/usr/sbin/* "$R"/bin/busybox "$R/$lib"/*.so*
    chmod 700 "$R/root" "$R/root/.ssh" "$R/etc/dropbear"
    chmod 600 "$R/root/.ssh/authorized_keys" "$R/etc/dropbear/dropbear_ed25519_host_key" "$R/etc/shadow"
    python3 -I "$here/tools/mkcpio.py" "$R" "$W/$role.cpio" "$W/$role.files" --node /dev/console 600 5 1 --node /dev/null 666 1 3
    zstd -q -19 -T1 "$W/$role.cpio" -o "$D/initramfs.zst"

    for f in $FIRMWARE LICENCE.broadcom; do cp "$FW/$f" "$D/"; done
    cp "$k/Image" "$D/kernel8.img"
    cp "$k/$DTB" "$D/"
    cp "$B/config.txt" "$D/config.txt"
    words="console=serial0,115200 loglevel=5 panic=10"
    if [ "$role" = live ]; then
        [ ! -f "$B/config-live.txt" ] || cat "$B/config-live.txt" >> "$D/config.txt"
        # nothing on any console, and programs may not write to the kernel's log
        [ $quiet = 0 ] || words="console=ttynull quiet loglevel=0 printk.devkmsg=off panic=10"
        words="$words $CMDLINE_LIVE"
    fi
    echo "$words" > "$D/cmdline.txt"
    # A watchdog can restart a target in the middle of a track, or trap it in a loop of restarts: none is ever switched on.
    ! sed 's/#.*//' "$D/config.txt" "$D/cmdline.txt" | grep -qiE 'watchdog|wdt' || die "config.txt or the boot words name a watchdog"
    # target.txt lists every file: zf-update checks an image by it before it sends one
    {
        cat "$R/etc/target/image.conf"
        (cd "$D" && for f in *; do echo "file=$f $(stat -c %s "$f") $(sha "$f")"; done)
    } > "$W/target.txt"
    mv "$W/target.txt" "$D/"
}

# mkfat FILE MIB SECTORS_PER_CLUSTER LABEL DIR
mkfat() {
    find "$5" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +
    mkfs.vfat -C -F 32 -s "$3" -S 512 -n "$4" -i "$(echo "$BOARD$version$4" | sha256sum | cut -c1-8)" "$1" $(($2 * 1024)) > /dev/null
    mcopy -i "$1" -p -m "$5"/* ::
}

name=$BOARD-$version
echo "build.sh: rescue system"
system rescue "$rescue_kernel"
for f in $P1_FIRMWARE; do cp "$FW/$f" "$W/rescue.boot/"; done
first=1 slot=-
if [ -n "$receiver" ]; then
    echo "build.sh: live image"
    system live "$kernel"
    first=2 slot=$W/$name.slot.vfat
    mkfat "$slot" "$SLOT_MIB" 1 LIVE "$W/live.boot"
fi
# a new card starts slot A, or the rescue system when there is no live image yet
ZF_SIM=$W/rescue.root ZF_LAYOUT=$here/layout.conf sh "$here/rootfs/usr/bin/zf-slot" autoboot "$first" "$first" > "$W/rescue.boot/autoboot.txt"
mkfat "$W/p1.vfat" $((P1_SECTORS / 2048)) 4 RESCUE "$W/rescue.boot"
python3 -I "$here/tools/mkcard.py" "$here/layout.conf" "$W/p1.vfat" "$slot" "$W/$name.card.img"
if [ "$slot" != - ]; then
    "$here/zf-update" --settings "$settings" verify "$slot"
    mv "$slot" "$out/"
fi
mv "$W/$name.card.img" "$out/"
(cd "$out" && sha256sum "$name".* | tee "SHA256SUMS-$name")
echo "build.sh: done: $out/$name.card.img (write it to the card once), then updates with zf-update"
