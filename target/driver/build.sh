#!/bin/bash
# SPDX-License-Identifier: MIT
# Builds zfrelease.ko, and the test player trplay, against a kernel tree you give it.
#   build.sh --kernel DIR [--backend usb|i2s] [--arch arm64] [--cross PREFIX] [--out DIR] [--diag] [--no-trplay]
# --kernel   the build tree of the exact kernel the target runs, already built (it holds .config, Module.symvers and
#            include/config/kernel.release). A tree from another build gives a module the target refuses.
# --backend  usb (default) or i2s (Pi 4 and CM4 only)
# --arch     the kernel's name of the target's architecture (default arm64)
# --cross    the compiler's prefix (default aarch64-linux-gnu- when this machine is not arm64, else none). Use the compiler that built
#            the kernel, or one of the same major version.
# --out      where zfrelease.ko and trplay go (default ./out, which git ignores)
# --diag     the diagnosis build (USB): DESIGN.md
# JOBS (environment): parallel jobs, default 2. The sources are built in a scratch copy; nothing is loaded.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
die() { echo "build.sh: $*" >&2; exit 1; }
usage() { sed -n '3,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; }
kernel="" backend=usb arch=arm64 cross="" cross_set=0 out=$here/out diag=0 trplay=1
while [ $# -gt 0 ]; do
    case $1 in
        --kernel | --backend | --arch | --cross | --out)
            [ $# -ge 2 ] || die "$1 needs a value"
            case $1 in
                --kernel) kernel=$2 ;; --backend) backend=$2 ;; --arch) arch=$2 ;;
                --cross) cross=$2; cross_set=1 ;; --out) out=$2 ;;
            esac
            shift 2 ;;
        --diag) diag=1; shift ;;
        --no-trplay) trplay=0; shift ;;
        -h | --help) usage; exit 0 ;;
        *) usage >&2; exit 2 ;;
    esac
done
[ -n "$kernel" ] || { usage >&2; exit 2; }
kernel=$(cd "$kernel" && pwd) || die "no such kernel tree"
case $backend in usb) be="" ;; i2s) be=i2s ;; *) die "--backend is usb or i2s" ;; esac
if [ "$cross_set" = 0 ] && [ "$arch" = arm64 ] && [ "$(uname -m)" != aarch64 ]; then cross=aarch64-linux-gnu-; fi
for f in Makefile .config Module.symvers include/config/kernel.release; do
    [ -f "$kernel/$f" ] || die "$kernel has no $f: it is not the tree of a finished kernel build"
done
command -v "${cross}gcc" > /dev/null || die "no compiler ${cross}gcc (--cross)"
rel=$(cat "$kernel/include/config/kernel.release")

w=$(mktemp -d "${TMPDIR:-/tmp}/zfrelease-build.XXXXXX")
trap 'rm -rf "$w"' EXIT
mkdir "$w/src"
cp "$here"/Kbuild "$here"/*.c "$here"/*.h "$w/src/"
cp -r "$here/include" "$w/src/"
ZFRELEASE_BACKEND=$be DIAG=$diag make -C "$kernel" M="$w/src" ARCH="$arch" CROSS_COMPILE="$cross" -j"${JOBS:-2}" modules
ko=$w/src/zfrelease.ko
[ -f "$ko" ] || die "no zfrelease.ko was built"

# what was built: for this kernel, with this back-end, and (I2S) with no interrupt, ALSA, GPIO or watchdog call imported. The strings
# are read whole before they are searched: `strings | grep -q` under pipefail fails when grep stops first.
str=$(strings "$ko")
grep -q "^vermagic=$rel " <<< "$str" || die "the module does not name the kernel $rel"
if [ "$be" = i2s ]; then
    grep -qx 'backend=i2s' <<< "$str" || die "the module is not the I2S back-end"
    und=$("${cross}nm" -u "$ko" | awk '{print $NF}')
    if bad=$(grep -E '(^|_)(request_[a-z_]*irq|snd_|gpio|watchdog)' <<< "$und"); then die "the I2S module imports $(tr '\n' ' ' <<< "$bad")"; fi
else
    ! grep -q '^backend=' <<< "$str" || die "the USB module names another back-end"
fi
mkdir -p "$out"
cp "$ko" "$out/zfrelease.ko"
echo "build.sh: $out/zfrelease.ko ($backend) for $rel"
if [ "$trplay" = 1 ]; then
    "${cross}gcc" -std=c11 -O2 -Wall -Wextra -Werror -static -I "$here/include" -o "$out/trplay" "$here/tools/trplay.c" -lm ||
        die "trplay was not built: the compiler needs a static C library for the target (Debian: libc6-dev-arm64-cross), or use --no-trplay"
    echo "build.sh: $out/trplay (static)"
fi
