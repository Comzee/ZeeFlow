#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# toolchain.sh [--fetch] [DIR]: the pinned cross toolchain (toolchain.lock) unpacked into DIR, made afresh (default build/toolchain-aarch64 here, git-ignored).
#
# Each package of DEBS and HOST_LIB_DEBS is looked for in $RECEIVER_DEBS (default ~/.cache/zeeflow/debs) and checked by sha256 before
# anything of it is unpacked (dpkg-deb -x, no root); then the compiler's own GMP, MPFR, MPC and ISL must be the pinned files of the tree and
# cc1 and cc1plus must load them from there (HOST_LIBS), and g++ must print the pinned version line. --fetch first downloads the packages
# $RECEIVER_DEBS lacks (DEB_SOURCES); without it nothing is downloaded. Run the compiler with LD_LIBRARY_PATH=DIR/usr/lib/x86_64-linux-gnu.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
die() { echo "toolchain.sh: $*" >&2; exit 1; }
fetch=0 dir=$here/build/toolchain-aarch64
while [ $# -gt 0 ]; do
    case "$1" in
        --fetch) fetch=1; shift ;;
        -*) die "unknown argument $1 ([--fetch] [DIR])" ;;
        *) dir=$(realpath -m -- "$1"); shift ;;
    esac
done
# shellcheck source=toolchain.lock
. "$here/toolchain.lock"
debs=${RECEIVER_DEBS:-${XDG_CACHE_HOME:-$HOME/.cache}/zeeflow/debs}
export LC_ALL=C
sha() { sha256sum < "$1" | cut -d' ' -f1; }

for e in "${DEBS[@]}" "${HOST_LIB_DEBS[@]}"; do
    read -r pkg ver want file <<< "$e"
    if [ ! -f "$debs/$file" ] && [ "$fetch" = 1 ]; then
        url=""
        for s in "${DEB_SOURCES[@]}"; do [ "${s%% *}" != "$file" ] || url=${s#* }; done
        [ -n "$url" ] || die "toolchain.lock DEB_SOURCES has no URL for $file"
        mkdir -p "$debs"
        curl -fsSL --retry 3 -o "$debs/$file.part" "$url" || die "cannot download $url"
        [ "$(sha "$debs/$file.part")" = "$want" ] || { rm -f "$debs/$file.part"; die "$url has another sha256 than toolchain.lock pins ($want)"; }
        mv "$debs/$file.part" "$debs/$file"
    fi
    [ -f "$debs/$file" ] || die "$file is missing from $debs (toolchain.lock pins $pkg $ver; --fetch downloads it)"
    [ "$(sha "$debs/$file")" = "$want" ] || die "$debs/$file has sha256 $(sha "$debs/$file"), toolchain.lock pins $want"
done
[ ! -e "$dir" ] || [ -x "$dir/usr/bin/aarch64-linux-gnu-g++-15" ] || [ -z "$(ls -A "$dir")" ] || die "$dir holds something else than a toolchain: not replaced"
rm -rf "$dir"
mkdir -p "$dir"
for e in "${DEBS[@]}" "${HOST_LIB_DEBS[@]}"; do dpkg-deb -x "$debs/${e##* }" "$dir"; done

lib=$dir/usr/lib/x86_64-linux-gnu cc=$dir/usr/libexec/gcc-cross/aarch64-linux-gnu/15
loads=$(for p in cc1 cc1plus; do env -i LD_LIBRARY_PATH="$lib" /lib64/ld-linux-x86-64.so.2 --list "$cc/$p"; done)
for e in "${HOST_LIBS[@]}"; do
    read -r soname want pkg ver <<< "$e"
    [ "$(sha "$lib/$soname")" = "$want" ] || die "the compiler's library $lib/$soname is not the file toolchain.lock HOST_LIBS pins ($pkg $ver)"
    [ "$(grep -c -F "$soname => $lib/$soname " <<< "$loads")" = 2 ] || die "cc1 and cc1plus do not both load $soname from $lib"
done
have=$(LD_LIBRARY_PATH=$lib "$dir/usr/bin/aarch64-linux-gnu-g++-15" --version)
[ "${have%%$'\n'*}" = "$GXX_AARCH64_VERSION" ] || die "the unpacked g++ reports '${have%%$'\n'*}', toolchain.lock pins '$GXX_AARCH64_VERSION'"
echo "toolchain.sh: ${#DEBS[@]} cross packages and ${#HOST_LIB_DEBS[@]} compiler libraries unpacked into $dir: $GXX_AARCH64_VERSION"
