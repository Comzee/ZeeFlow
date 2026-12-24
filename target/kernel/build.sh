#!/bin/bash
# SPDX-License-Identifier: MIT
# Build Raspberry Pi kernels for an audio target, on a PC, without root.
#   build.sh VARIANT...             build, for example: build.sh cm4-nohz-dev
#   build.sh --repro VARIANT        build it once more from nothing and compare every file with the first build
#   build.sh --fetch                download and check the inputs only
#   build.sh --list                 the variants
# A variant is <board>-<std|rt|nohz>-<prod|dev>; README.md says what each word means.
#
# Result, in $PI_KERNEL_WORK/out/VARIANT/ (PI_KERNEL_WORK defaults to /var/tmp/zeeflow-pi-kernel):
#   Image, *.dtb                              the kernel and the board's device trees
#   .config, System.map, Module.symvers       what it was made from, its addresses, its symbols
#   devtree.tar                               what modbuild.sh needs to build a module for exactly this kernel
#   BUILDINFO, MANIFEST.sha256                its name and inputs; the sha256 of every file
# Each build unpacks the source into a new directory and removes it at the end (about 3 GB). JOBS limits the parallel compilers.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/lib.sh"

build_variant() {  # VARIANT OUTDIR
    local v=$1 odir=$2 b src obj d dts
    b=$(mktemp -d "$WORK/build.$v.XXXXXX"); BDIR=$b
    toolchain "$WORK/toolchain"
    tar -C "$b" -xzf "$kernel_tar"
    src=$b/linux-$KERNEL_COMMIT obj=$b/obj
    [ "$(make -s -C "$src" kernelversion)" = "$KERNEL_VERSION" ] || die "the source is not Linux $KERNEL_VERSION"
    apply_patches "$v" "$src"
    "$here/genconfig.sh" "$v" "$src" "$obj" "${margs[@]}"
    dts=$(dtbs_of "$v")
    # shellcheck disable=SC2086
    make -s -C "$src" O="$obj" "${margs[@]}" -j"$JOBS" Image $dts modules
    [ -s "$obj/Module.symvers" ] || die "the build made no Module.symvers"
    # the tree a module is built in: the kernel's own script gathers it; packed the same way every time
    (cd "$obj" && srctree=$src SRCARCH=arm64 CC=gcc HOSTCC=gcc MAKE=make sh "$src/scripts/package/install-extmod-build" "$b/devtree" > /dev/null)
    cp "$obj/.config" "$b/devtree/.config"
    find "$b/devtree" -name '*.s' -delete      # they name this build's directory, and nothing reads them
    chmod -R u=rwX,go=rX "$b/devtree"
    mkdir "$b/stage"
    tar --sort=name --mtime="@$(date -u -d "$KERNEL_BUILD_DATE" +%s)" --owner=0 --group=0 --numeric-owner -C "$b" -cf "$b/stage/devtree.tar" devtree
    cp "$obj/arch/arm64/boot/Image" "$obj/.config" "$obj/System.map" "$obj/Module.symvers" "$b/stage/"
    for d in $dts; do cp "$obj/arch/arm64/boot/dts/$d" "$b/stage/"; done
    {
        echo "variant=$v"
        echo "release=$(make -s -C "$src" O="$obj" "${margs[@]}" kernelrelease)"
        echo "source_commit=$KERNEL_COMMIT"
        for d in "$here/patches/${v%%-*}"/*.patch; do [ ! -f "$d" ] || echo "patch=${d##*/} $(sha256sum "$d" | cut -d' ' -f1)"; done
        echo "cc=$("${CROSS}gcc" --version | head -1)"
        echo "host_cc=$(gcc --version | head -1)"
    } > "$b/stage/BUILDINFO"
    (cd "$b/stage" && find . -type f ! -name MANIFEST.sha256 -printf '%P\n' | sort | xargs sha256sum > "$b/m" && mv "$b/m" MANIFEST.sha256)
    check_build "$b/stage" "$v"
    # the old build is replaced only now, by a complete new one
    mkdir -p "$(dirname "$odir")"
    [ ! -e "$odir" ] || { [ -f "$odir/BUILDINFO" ] || die "$odir exists and is not a kernel build"; rm -rf "$odir"; }
    mv "$b/stage" "$odir"
    rm -rf "$b"; BDIR=
    echo "pi-kernel: $v -> $odir ($(sed -n 's/^release=//p' "$odir/BUILDINFO"), Image $(stat -c %s "$odir/Image") bytes)"
}
BDIR=
trap '[ -z "$BDIR" ] || rm -rf -- "$BDIR"' EXIT
trap 'exit 130' INT; trap 'exit 143' TERM

case ${1:-} in
--list) all_variants ;;
--fetch) fetch_kernel; fetch_toolchain; echo "pi-kernel: the inputs are in $DL and match their sha256" ;;
--repro)
    [ $# = 2 ] || die "usage: build.sh --repro VARIANT"
    valid_variant "$2"; check_build "$WORK/out/$2" "$2"; fetch_kernel; fetch_toolchain
    build_variant "$2" "$WORK/repro/$2"
    # BUILDINFO and the manifest that lists it are the same too when the PC's compiler is
    diff -r "$WORK/out/$2" "$WORK/repro/$2" || die "NOT reproducible: the files above differ"
    echo "pi-kernel: reproducible: two builds of $2, every file identical" ;;
'' | -*) sed -n '3,20p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
*)
    for v in "$@"; do valid_variant "$v"; done
    fetch_kernel; fetch_toolchain
    for v in "$@"; do build_variant "$v" "$WORK/out/$v"; done ;;
esac
