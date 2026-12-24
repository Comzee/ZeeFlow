#!/bin/bash
# SPDX-License-Identifier: MIT
# Build an out-of-tree kernel module for one of the Pi kernels, with the same compiler.
#   modbuild.sh VARIANT MODULE_SOURCE DEST [make arguments for the module, for example ZFRELEASE_BACKEND=i2s]
# MODULE_SOURCE holds a Kbuild or Makefile. It is copied and built in the copy, so old objects lying about cannot end up in DEST. Needs
# the kernel's own build (build.sh VARIANT): a module fits exactly one kernel, and the kernel refuses any other (CONFIG_MODVERSIONS).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/lib.sh"
[ $# -ge 3 ] || die "usage: modbuild.sh VARIANT MODULE_SOURCE DEST [make arguments]"
variant=$1 src=$2 dest=$3; shift 3
valid_variant "$variant"
[ -f "$src/Kbuild" ] || [ -f "$src/Makefile" ] || die "$src has no Kbuild or Makefile"
out=${KERNEL_BUILD:-$WORK/out/$variant}      # KERNEL_BUILD: a build kept somewhere else
[ -n "${KERNEL_BUILD:-}" ] || check_build "$out" "$variant"
rel=$(sed -n 's/^release=//p' "$out/BUILDINFO")
fetch_toolchain; toolchain "$WORK/toolchain"
t=$(mktemp -d "$WORK/modbuild.XXXXXX"); trap 'rm -rf "$t"' EXIT
mkdir "$t/mod"
tar -C "$t" -xf "$out/devtree.tar"
cp -rL "$src/." "$t/mod/"
find "$t/mod" \( -name '*.ko' -o -name '*.o' -o -name '*.mod' -o -name '*.mod.c' -o -name '.*.cmd' -o -name modules.order -o -name Module.symvers \) -exec rm -rf -- {} +
make -s -C "$t/devtree" M="$t/mod" "${margs[@]}" "$@" modules
n=0
while IFS= read -r ko; do
    vm=$("${CROSS}objcopy" -O binary --only-section=.modinfo "$ko" /dev/stdout | tr '\0' '\n' | sed -n 's/^vermagic=//p')
    case $vm in "$rel "*) ;; *) die "${ko##*/} was built for '$vm', not $rel" ;; esac
    mkdir -p "$dest"; cp "$ko" "$dest/"; n=$((n + 1)); echo "pi-kernel: $dest/${ko##*/} for $rel"
done < <(find "$t/mod" -name '*.ko' | sort)
[ $n -ge 1 ] || die "no module was built"
