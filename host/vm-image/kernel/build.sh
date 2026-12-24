#!/bin/bash
# SPDX-License-Identifier: MIT
# Build the VM's kernel, reproducibly, without root.
#   build.sh [production|debug|nort|nomit]...    (default: production debug; "all" is all four)
#   build.sh --repro [variant|all]               build the variant twice more and compare with nothing shared
#   build.sh --verify-only                       fetch and check the pinned inputs, build nothing
# Output:
#   $WORK/out/bzImage, .config, BUILDINFO   production
#   $WORK/out/debug/…                       debug
#   $WORK/out/nort/…, $WORK/out/nomit/…     to measure with: no PREEMPT_RT; CPU mitigations compiled out
# WORK is /var/tmp/zeeflow-vm/kernel, or $ZF_KERNEL_WORK. JOBS: compiles at once (default: every CPU).
#
# What goes into the image is pinned by sha256 in kernel.version: the kernel source (also
# signature-checked), the compiler and binutils (kernel.org's crosstool), zstd and gzip (their
# release sources, built here). Each build unpacks the checked archives into a new directory and
# compiles into a new object directory; nothing is reused from an earlier run.
# From your system: a C compiler for the kernel's build-time helpers (kconfig, objtool, …) and
# for zstd and gzip, and make, flex, bison, bc, libelf-dev, xz, gpg/gpgv, curl. BUILDINFO records them.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "${ZF_KERNEL_VERSION_FILE:-$here/kernel.version}"
WORK=${ZF_KERNEL_WORK:-/var/tmp/zeeflow-vm/kernel}
JOBS=${JOBS:-$(nproc)}
tarball=$WORK/dl/linux-$KERNEL_VERSION.tar.xz
tc_tar=$WORK/dl/$TOOLCHAIN_FILE
zstd_tar=$WORK/dl/$ZSTD_FILE
gzip_tar=$WORK/dl/$GZIP_FILE

for t in cc make flex bison bc xz gpgv gpg curl sha256sum tar; do
    command -v $t >/dev/null || { echo "build: missing tool: $t" >&2; exit 2; }
done

fetch() {  # <url> <file> <sha256>: download once, check the pinned sha256 every time
    [ -f "$2" ] || { curl -fsSL -o "$2.part" "$1" && mv "$2.part" "$2"; }
    echo "$3  $2" | sha256sum -c --quiet - || { echo "build: sha256 mismatch: $2 is not the pinned $3" >&2; exit 1; }
}

fetch_and_verify() {
    mkdir -p "$WORK/dl"
    fetch "$KERNEL_URL/linux-$KERNEL_VERSION.tar.xz" "$tarball" "$KERNEL_SHA256"
    fetch "$TOOLCHAIN_URL/$TOOLCHAIN_FILE" "$tc_tar" "$TOOLCHAIN_SHA256"
    fetch "$ZSTD_URL/$ZSTD_FILE" "$zstd_tar" "$ZSTD_SHA256"
    fetch "$GZIP_URL/$GZIP_FILE" "$gzip_tar" "$GZIP_SHA256"
    [ -f "${tarball%.xz}.sign" ] || curl -fsS -o "${tarball%.xz}.sign" "$KERNEL_URL/linux-$KERNEL_VERSION.tar.sign"
    # The kernel's release signature, made over the uncompressed tar, by the pinned key only.
    local gh; gh=$(mktemp -d "$WORK/gnupg.XXXXXX"); chmod 700 "$gh"
    trap 'rm -rf "$gh"' RETURN
    gpg --homedir "$gh" --batch --no-autostart --dearmor < "$here/keys/gregkh.asc" > "$gh/k.gpg"
    local have
    have=$(gpg --homedir "$gh" --batch --no-autostart --show-keys --with-colons "$here/keys/gregkh.asc" 2>/dev/null | awk -F: '$1=="fpr"{print $10; exit}')
    [ "$have" = "$KERNEL_SIGNER_FPR" ] || { echo "build: keys/gregkh.asc is not the pinned key" >&2; exit 1; }
    xz -dc "$tarball" | gpgv --homedir "$gh" --keyring "$gh/k.gpg" --status-fd 3 "${tarball%.xz}.sign" - 3>"$gh/status" 2>/dev/null \
        || { echo "build: signature check FAILED for linux-$KERNEL_VERSION.tar" >&2; exit 1; }
    grep -q "^\[GNUPG:\] VALIDSIG $KERNEL_SIGNER_FPR " "$gh/status" \
        || { echo "build: signature is not by $KERNEL_SIGNER_FPR" >&2; exit 1; }
    echo "build: inputs ok: linux-$KERNEL_VERSION (sha256, signature $KERNEL_SIGNER_FPR), $TOOLCHAIN_FILE (sha256), $ZSTD_FILE (sha256), $GZIP_FILE (sha256)"
}

# The toolchain, unpacked and built anew into <dir>; sets CROSS, ZSTD_BIN, GZIP_BIN and
# NOTOOL (a stand-in that fails, for every compressor the build must not use).
toolchain() {  # <dir>
    local d=$1
    rm -rf "$d"; mkdir -p "$d"
    tar -C "$d" -xf "$tc_tar"
    tar -C "$d" -xf "$zstd_tar"
    make -s -C "$d/zstd-$ZSTD_VERSION/programs" -j"$JOBS" zstd-release >/dev/null 2>&1 \
        || { echo "build: zstd $ZSTD_VERSION did not build" >&2; exit 1; }
    tar -C "$d" -xf "$gzip_tar"
    (cd "$d/gzip-$GZIP_VERSION" && ./configure --quiet >/dev/null 2>&1 && make -s -j"$JOBS" >/dev/null 2>&1) \
        || { echo "build: gzip $GZIP_VERSION did not build" >&2; exit 1; }
    GZIP_BIN=$d/gzip-$GZIP_VERSION/gzip
    [ "$("$GZIP_BIN" --version | head -1)" = "gzip $GZIP_VERSION" ] || { echo "build: gzip is not the pinned $GZIP_VERSION" >&2; exit 1; }
    NOTOOL=$d/not-pinned
    printf '#!/bin/sh\necho "build: a compressor that is not pinned was called: $0 $*" >&2\nexit 1\n' > "$NOTOOL"; chmod +x "$NOTOOL"
    CROSS=$d/$TOOLCHAIN_PREFIX
    ZSTD_BIN=$d/zstd-$ZSTD_VERSION/programs/zstd
    local g z
    g=$("${CROSS}gcc" -dumpfullversion); z=$("$ZSTD_BIN" --version | sed -n -E 's/.* v([0-9.]+),.*/\1/p')
    [ "$g" = "$TOOLCHAIN_GCC_VERSION" ] || { echo "build: toolchain gcc is $g, pinned $TOOLCHAIN_GCC_VERSION" >&2; exit 1; }
    [ "$z" = "$ZSTD_VERSION" ] || { echo "build: zstd is '$z', pinned $ZSTD_VERSION" >&2; exit 1; }
}

# The same inputs give the same bzImage: fixed time, user and host, no git suffix.
export KBUILD_BUILD_TIMESTAMP="$KERNEL_BUILD_DATE" KBUILD_BUILD_USER=zeeflow KBUILD_BUILD_HOST=vm-image
export KBUILD_BUILD_VERSION=1 LC_ALL=C TZ=UTC
unset LOCALVERSION CROSS_COMPILE CC LD ARCH

build_variant() {  # <variant> <work dir, made new> <out dir>
    local variant=$1 bdir=$2 odir=$3 CROSS ZSTD_BIN GZIP_BIN NOTOOL
    rm -rf "$bdir"; mkdir -p "$bdir/src" "$bdir/obj"
    toolchain "$bdir/toolchain"
    tar -C "$bdir/src" -xf "$tarball"
    local src=$bdir/src/linux-$KERNEL_VERSION
    # Every compressor the kernel's Makefile knows is named here: the two pinned ones by
    # absolute path, the rest as the failing stand-in, so none is ever taken from PATH.
    local margs=(CROSS_COMPILE="$CROSS" ZSTD="$ZSTD_BIN" KGZIP="$GZIP_BIN"
                 KBZIP2="$NOTOOL" KLZOP="$NOTOOL" LZMA="$NOTOOL" LZ4="$NOTOOL" XZ="$NOTOOL")
    "$here/genconfig.sh" "$variant" "$src" "$bdir/obj" "${margs[@]}"
    make -s -C "$src" O="$bdir/obj" ARCH=x86_64 "${margs[@]}" -j"$JOBS" bzImage
    grep -q "^CONFIG_CC_VERSION_TEXT=\"x86_64-linux-gcc (GCC) $TOOLCHAIN_GCC_VERSION\"" "$bdir/obj/.config" \
        || { echo "build: the kernel was not configured with the pinned compiler" >&2; exit 1; }
    rm -rf "$odir.new"; mkdir -p "$odir.new"
    cp "$bdir/obj/arch/x86/boot/bzImage" "$odir.new/bzImage"
    cp "$bdir/obj/.config" "$odir.new/.config"
    {
        echo "variant=$variant"
        echo "kernel=$KERNEL_VERSION"
        echo "source_sha256=$KERNEL_SHA256"
        echo "release=$(make -s -C "$src" O="$bdir/obj" ARCH=x86_64 "${margs[@]}" kernelrelease)"
        echo "bzImage_bytes=$(stat -c %s "$odir.new/bzImage")"
        echo "bzImage_sha256=$(sha256sum "$odir.new/bzImage" | cut -d' ' -f1)"
        echo "config_sha256=$(sha256sum "$odir.new/.config" | cut -d' ' -f1)"
        echo "vmlinux_text_data_bss=$("${CROSS}size" "$bdir/obj/vmlinux" | awk 'NR==2{print $1"+"$2"+"$3}')"
        echo "toolchain_sha256=$TOOLCHAIN_SHA256"
        echo "cc=$("${CROSS}gcc" --version | head -1)"
        echo "ld=$("${CROSS}ld" --version | head -1)"
        echo "zstd_source_sha256=$ZSTD_SHA256"
        echo "zstd=$("$ZSTD_BIN" --version)"
        echo "gzip_source_sha256=$GZIP_SHA256"
        echo "gzip=$("$GZIP_BIN" --version | head -1)"
        echo "build_date=$KERNEL_BUILD_DATE"
        echo "host_cc=$(cc --version | head -1)   (build-time helpers and zstd only)"
        echo "host_make=$(make --version | head -1)"
    } > "$odir.new/BUILDINFO"
    # Keep the variant's own files; out/ also holds the other variants' directories.
    mkdir -p "$odir"
    mv "$odir.new/bzImage" "$odir.new/.config" "$odir.new/BUILDINFO" "$odir/"; rmdir "$odir.new"
    rm -rf "$bdir"
    echo "build: $variant -> $odir/bzImage ($(stat -c %s "$odir/bzImage") bytes, sha256 $(sha256sum "$odir/bzImage" | cut -c1-16)…)"
}

outdir() { case $1 in production) echo "$WORK/out";; debug|nort|nomit) echo "$WORK/out/$1";; *) echo "build: unknown variant '$1'" >&2; exit 2;; esac; }

[ $# -gt 0 ] || set -- production debug
mode=$1
case $mode in --*) ;; *) for v in "$@"; do [ "$v" = all ] || outdir "$v" >/dev/null; done ;; esac
fetch_and_verify
case $mode in
--verify-only) ;;
[!-]*)
    [ "$mode" != all ] || set -- production debug nort nomit
    for v in "$@"; do build_variant "$v" "$WORK/build/$v" "$(outdir "$v")"; done ;;
--one)  # <variant> <out dir>: one build into a directory of the caller's (check.sh --selftest)
    outdir "${2:?variant}" >/dev/null
    build_variant "$2" "$WORK/build/one-$2" "${3:?out dir}" ;;
--repro)
    vs=${2:-production}; [ "$vs" != all ] || vs="production debug nort nomit"
    for v in $vs; do
        outdir "$v" >/dev/null
        for n in a b; do build_variant "$v" "$WORK/build/repro-$n" "$WORK/repro-$n" >/dev/null; done
        a=$(sha256sum "$WORK/repro-a/bzImage" | cut -d' ' -f1); b=$(sha256sum "$WORK/repro-b/bzImage" | cut -d' ' -f1)
        r=$(sha256sum "$(outdir "$v")/bzImage" 2>/dev/null | cut -d' ' -f1)
        if [ "$a" != "$b" ]; then echo "build: NOT reproducible ($v): $a vs $b" >&2; exit 1; fi
        echo "build: reproducible ($v): two builds, each from freshly unpacked source and toolchain, bzImage sha256 $a$([ "$r" = "$a" ] && echo ", equal to $(outdir "$v")/bzImage" || echo "; $(outdir "$v")/bzImage is ${r:-missing}")"
        [ "$r" = "$a" ] || exit 1
    done ;;
*) echo "usage: build.sh [all | production|debug|nort|nomit ...] | --repro [variant] | --verify-only" >&2; exit 2 ;;
esac
