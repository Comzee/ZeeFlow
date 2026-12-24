#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Build the SD card of a UPnP renderer on a PC, without root:
#   build.sh --base SLOT.vfat (--authorized-keys FILE | --no-password) [--userland DIR] [--version V] [--out DIR] [--work DIR] [--jobs N]
#
#   --base             the live image (BOARD-VERSION.slot.vfat) that ../image/build.sh made for your board with --receiver and --module.
#                      Taken from it byte for byte: firmware, kernel, device tree, config.txt, cmdline.txt, and in its RAM system /init,
#                      busybox, the output module and the tools its start list names. Not taken: the receiver, the slots, its SSH keys
#   --authorized-keys  the public key (.pub) that may log in as root over SSH; no password works then
#   --no-password      root logs in with NO password until `zf-upnp passwd` sets one: only for a home network you trust
#   --userland         a tree userland/build.sh --out made earlier; without it the programs are built now (Docker)
#   --out              default ./out;  --work  default ${TMPDIR:-/var/tmp}/zeeflow-upnp/work (emptied at the start)
#
# Writes to OUT: pi-upnp-V.card.img (flash this) and .gz, pi-upnp-V.manifest (every file of the RAM system), LIBS-, BUILDINFO-, SHA256SUMS-.
# The card is one FAT32 partition the board boots directly. The base holds your board's private SSH key: it is unpacked in the work
# directory only, deleted at the end, and the last step refuses a finished card that carries it.
#
# Needs: docker, dosfstools, mtools, zstd, cpio, python3, curl (Debian and Ubuntu names).
set -euo pipefail
umask 022
export LC_ALL=C TZ=UTC MTOOLS_SKIP_CHECK=1 SOURCE_DATE_EPOCH=1767225600   # one fixed time on every file: the same inputs, the same image
HERE=$(cd "$(dirname "$0")" && pwd -P)
IMAGE=$HERE/../image
die() { printf 'build.sh: %s\n' "$*" >&2; exit 1; }
log() { printf 'build.sh: %s\n' "$*"; }
usage() { sed -n '3,21p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
sha() { sha256sum < "$1" | cut -d' ' -f1; }
# shellcheck source=/dev/null
. "$HERE/inputs.lock"

NAME=pi-upnp BASE="" USERLAND="" KEYS="" NOPASS=0 VERSION=$(date +%Y%m%d.%H%M) OUT=$PWD/out WORK=${TMPDIR:-/var/tmp}/zeeflow-upnp/work JOBS=2
while [ $# -gt 0 ]; do
    case $1 in
        --base) BASE=$(realpath -- "${2:?}"); shift 2 ;;
        --authorized-keys) KEYS=$(realpath -- "${2:?}"); shift 2 ;;
        --no-password) NOPASS=1; shift ;;
        --userland) USERLAND=$(realpath -- "${2:?}"); shift 2 ;;
        --version) VERSION=${2:?}; shift 2 ;;
        --out) OUT=$(realpath -m -- "${2:?}"); shift 2 ;;
        --work) WORK=$(realpath -m -- "${2:?}"); shift 2 ;;
        --jobs) JOBS=${2:?}; shift 2 ;;
        *) usage ;;
    esac
done
[ -n "$BASE" ] || usage
[ $((NOPASS + $([ -n "$KEYS" ] && echo 1 || echo 0))) = 1 ] || die "give --authorized-keys FILE or --no-password, one of them"
case $VERSION in *[!0-9A-Za-z.+~-]* | "") die "--version '$VERSION' is not a version" ;; esac
[ -f "$BASE" ] || die "no base image $BASE"
if [ -n "$KEYS" ]; then
    ! grep -q 'PRIVATE KEY' "$KEYS" || die "$KEYS is a PRIVATE key; give the .pub file"
    grep -qE '^(ssh-|ecdsa-|sk-)' "$KEYS" || die "$KEYS holds no public key"
fi
for t in mkfs.vfat mcopy zstd cpio python3 gzip; do command -v "$t" > /dev/null || die "missing tool: $t"; done
PY=(python3 -I)

rm -rf "$WORK"
mkdir -p "$WORK/out" "$WORK/base/fat" "$WORK/base/root"
STG=$WORK/out        # the outputs are made here and reach --out only after the finished card passed its check
B=$WORK/base
trap 'rm -rf "$B"' EXIT

# ---- 1. the base ---------------------------------------------------------------------------------------------------------------
log "unpacking the base ($(basename "$BASE"))"
mcopy -i "$BASE" -s -p '::*' "$B/fat/"
[ -f "$B/fat/initramfs.zst" ] && [ -f "$B/fat/target.txt" ] || die "$BASE is not a live image of ../image/build.sh"
[ -f "$B/fat/start4.elf" ] || die "this image is for boards with a CM4 or Pi 4 (no start4.elf in the base)"
# cpio cannot make the two device files without root and says so with its exit status: the files wanted are checked below instead
(cd "$B/root" && zstd -dcq "$B/fat/initramfs.zst" | cpio -idm --quiet --no-absolute-filenames 2> /dev/null) || true
CONF=$B/root/etc/target/image.conf
get() { sed -n "s/^$1=//p" "$CONF"; }
[ "$(get role)" = live ] || die "the base is not a live image"
KERNEL_RELEASE=$(get kernel)
# the start list's own preparations: everything before the receiver but its network script and its slots
grep '^::sysinit:' "$B/root/etc/inittab" | grep -v -e ':/etc/rcS$' -e ':/usr/bin/zf-slot ' > "$WORK/sysinit"
grep -q "^::sysinit:/usr/bin/zfrelease-load .* refill_cpu=1\b" "$WORK/sysinit" || die "the base does not load the output module with refill_cpu=1 (build it with --module)"
BASE_ROOT=(init bin/busybox "usr/lib/modules/$KERNEL_RELEASE/zfrelease.ko")
while read -r p; do BASE_ROOT+=("${p#/}"); done < <(sed 's/^::sysinit://; s/ .*//' "$WORK/sysinit" | grep '^/usr/bin/' | sort -u)
for f in "${BASE_ROOT[@]}"; do [ -f "$B/root/$f" ] && [ ! -L "$B/root/$f" ] || die "the base's RAM system has no file $f"; done

# ---- 2. the userland: MPD with the zfrelease output, upmpdcli, dropbear, the SNTP client, their libraries ------------------------
if [ -z "$USERLAND" ]; then
    log "building the programs (docker, log $WORK/docker-build.log)"
    USERLAND=$WORK/userland
    "$HERE/userland/build.sh" --jobs "$JOBS" --out "$USERLAND" > "$WORK/docker-build.log" 2>&1 || { tail -n 30 "$WORK/docker-build.log" >&2; die "the userland build failed"; }
fi
for f in usr/bin/mpd usr/bin/upmpdcli usr/bin/zf-sntp usr/bin/dropbearkey usr/sbin/dropbear usr/share/upmpdcli/description.xml \
    etc/ssl/certs/ca-certificates.crt usr/lib/aarch64-linux-gnu/ld-linux-aarch64.so.1 usr/lib/aarch64-linux-gnu/libc.so.6 LIBS.txt; do
    [ -f "$USERLAND/$f" ] || die "the userland $USERLAND has no $f"
done

# ---- 3. the root -------------------------------------------------------------------------------------------------------------
log "staging the root (kernel $KERNEL_RELEASE)"
R=$WORK/root
mkdir -p "$R"
cp -a "$USERLAND/." "$R/"
rm -f "$R/LIBS.txt" "$R/DOCKER_ID"
mkdir -p "$R"/{proc,sys,dev,run,tmp,boot,root,bin,sbin,etc/target,etc/dropbear,var/lib/mpd,usr/bin,usr/sbin} "$R/usr/lib/modules/$KERNEL_RELEASE"
for f in "${BASE_ROOT[@]}"; do install -m 755 "$B/root/$f" "$R/$f"; done
chmod 644 "$R/usr/lib/modules/$KERNEL_RELEASE/zfrelease.ko"
cp -a "$HERE/rootfs/." "$R/"
sed -i -e "/^@BASE_SYSINIT@$/{r $WORK/sysinit" -e 'd}' "$R/etc/inittab"
! grep -q '@' "$R/etc/inittab" || die "a placeholder is left in the inittab"
ln -s busybox "$R/bin/sh"
ln -s /run/resolv.conf "$R/etc/resolv.conf"
printf '%s=%s\n' name "$NAME" version "$VERSION" role upnp board "$(get board)" kernel "$KERNEL_RELEASE" hostname zf-upnp usb_id "$(get usb_id)" > "$R/etc/target/image.conf"
find "$R/etc" -type d -exec chmod 755 {} +
find "$R/etc" -type f -exec chmod 644 {} +
chmod 755 "$R/etc/upnp/rcS" "$R/etc/upnp/udhcpc.script" "$R/usr/bin/zf-upnp" "$R/usr/bin/zf-upnp-run"
chmod 600 "$R/etc/shadow"
chmod 700 "$R/root"
if [ -n "$KEYS" ]; then
    mkdir -m 700 "$R/root/.ssh"
    grep -vE '^(#|$)' "$KEYS" > "$R/root/.ssh/authorized_keys"
    chmod 600 "$R/root/.ssh/authorized_keys"
    sed -i 's/^root::/root:*:/' "$R/etc/shadow"
fi
"${PY[@]}" "$IMAGE/tools/mkcpio.py" "$R" "$WORK/initramfs.cpio" "$STG/$NAME-$VERSION.manifest" --node /dev/console 600 5 1 --node /dev/null 666 1 3

# ---- 4. the boot partition and the card ------------------------------------------------------------------------------------------
bf=$WORK/boot
mkdir -p "$bf"
cp "$B/fat/"* "$bf/"
rm "$bf/target.txt"
zstd -q -f -19 -T1 "$WORK/initramfs.cpio" -o "$bf/initramfs.zst"
# the mark of this image's own card: rcS keeps its state (the host key, a password) only on a partition that has it, and writes to no other card
printf 'The ZeeFlow UPnP renderer image %s. The directory zf-upnp on this partition holds what is kept across a boot.\n' "$VERSION" > "$bf/zf-upnp.txt"
log "making the card (one FAT32 partition, $CARD_PART_MIB MiB at sector $CARD_PART_START)"
find "$bf" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +
FAT=$WORK/boot.vfat
id=$(printf '%s' "$NAME$VERSION" | sha256sum)
mkfs.vfat -C -F 32 -s 1 -S 512 -n ZFUPNP -i "${id:0:8}" "$FAT" $((CARD_PART_MIB * 1024)) > /dev/null
mcopy -i "$FAT" -s -p -m "$bf"/* ::
CARD=$STG/$NAME-$VERSION.card.img
"${PY[@]}" "$HERE/mkcard.py" make "$FAT" "$CARD" "$CARD_PART_START" "${id:8:8}"

# ---- 5. the finished card, read back -----------------------------------------------------------------------------------------
log "checking the finished card"
secrets=("$B/root/etc/dropbear/dropbear_ed25519_host_key")
[ -n "$KEYS" ] || secrets+=("$B/root/root/.ssh/authorized_keys")
"${PY[@]}" "$HERE/mkcard.py" check "$CARD" "$CARD_PART_START" "$CARD_PART_MIB" "$B/fat" "$WORK/sysinit" "$([ -n "$KEYS" ] && echo keys || echo no-password)" "${secrets[@]}" ||
    die "the finished card fails its check (nothing is written to $OUT)"
gzip -9 -n -c "$CARD" > "$CARD.gz"
cp "$USERLAND/LIBS.txt" "$STG/LIBS-$NAME-$VERSION.txt"
{
    echo "name $NAME version $VERSION board $(get board) kernel $KERNEL_RELEASE"
    echo "base $(sha "$BASE") $(basename "$BASE")"
    for f in "${BASE_ROOT[@]}"; do echo "from the base $(sha "$R/$f") $f"; done
    echo "userland $(cat "$USERLAND/DOCKER_ID" 2> /dev/null || echo "$USERLAND")"
    for l in "${UPSTREAM_TARBALLS[@]}"; do echo "upstream $l"; done
    echo "mpd $(sha "$R/usr/bin/mpd") upmpdcli $(sha "$R/usr/bin/upmpdcli")"
    echo "cmdline $(cat "$bf/cmdline.txt")"
} > "$STG/BUILDINFO-$NAME-$VERSION.txt"
(cd "$STG" && sha256sum -- * > "$WORK/sums" && mv "$WORK/sums" "SHA256SUMS-$NAME-$VERSION")
mkdir -p "$OUT"
cp -f "$STG"/* "$OUT/"
log "done: $OUT/$NAME-$VERSION.card.img ($(stat -c %s "$CARD") bytes)"
