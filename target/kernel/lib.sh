# SPDX-License-Identifier: MIT
# shellcheck shell=bash disable=SC2034,SC2154
# Sourced by build.sh, modbuild.sh and test/check.sh ($here is this directory): the pinned inputs, the variants, and what a finished
# build must hold.
. "$here/kernel.version"
die() { echo "pi-kernel: $*" >&2; exit 1; }
for t in make flex bison bc xz curl sha256sum tar git patch gcc realpath mktemp; do command -v "$t" > /dev/null || die "missing tool: $t"; done

WORK=$(realpath -m -- "${PI_KERNEL_WORK:-/var/tmp/zeeflow-pi-kernel}")   # downloads, build trees and results
JOBS=${JOBS:-$(nproc)}
DL=$WORK/dl
kernel_tar=$DL/$KERNEL_FILE
tc_tar=$DL/$TOOLCHAIN_FILE

# Fixed time, user and host, no git suffix: the same inputs give the same image.
export KBUILD_BUILD_TIMESTAMP="$KERNEL_BUILD_DATE" KBUILD_BUILD_USER=zeeflow KBUILD_BUILD_HOST=pi-kernel KBUILD_BUILD_VERSION=1 LC_ALL=C TZ=UTC
unset LOCALVERSION CROSS_COMPILE CC LD ARCH

# fetch FILE SHA256 URL: from PI_KERNEL_MIRROR when it has the file, else the URL; checked every time.
fetch() {
    if [ ! -f "$1" ]; then
        if [ -n "${PI_KERNEL_MIRROR:-}" ] && [ -f "$PI_KERNEL_MIRROR/${1##*/}" ]; then cp "$PI_KERNEL_MIRROR/${1##*/}" "$1.part"
        else echo "pi-kernel: downloading ${1##*/}"; curl -fsSL --retry 3 -o "$1.part" "$3" || die "cannot download $3"; fi
        mv "$1.part" "$1"
    fi
    echo "$2  $1" | sha256sum -c --quiet - || die "sha256 mismatch: $1 is not the pinned file"
}
fetch_toolchain() { mkdir -p "$DL"; fetch "$tc_tar" "$TOOLCHAIN_SHA256" "$TOOLCHAIN_URL"; }
fetch_kernel() {
    local id
    mkdir -p "$DL"
    fetch "$kernel_tar" "$KERNEL_SHA256" "$KERNEL_URL"
    id=$({ gzip -dc "$kernel_tar" 2> /dev/null || true; } | git get-tar-commit-id)   # git stops after the header; gzip then gets SIGPIPE
    [ "$id" = "$KERNEL_COMMIT" ] || die "$KERNEL_FILE is the archive of commit '$id', not $KERNEL_COMMIT"
}

# toolchain DIR: the compiler unpacked there; sets margs, the make arguments of every kernel call. Kconfig is told that Rust, bindgen
# and pahole do not exist, so what this PC has installed cannot change the kernel's configuration.
toolchain() {
    mkdir -p "$1"
    [ -x "$1/${TOOLCHAIN_PREFIX}gcc" ] || tar -C "$1" -xf "$tc_tar"
    CROSS=$1/$TOOLCHAIN_PREFIX
    [ "$("${CROSS}gcc" -dumpfullversion)" = "$TOOLCHAIN_GCC_VERSION" ] || die "the unpacked compiler is not gcc $TOOLCHAIN_GCC_VERSION"
    margs=(ARCH=arm64 CROSS_COMPILE="$CROSS" RUSTC=/nonexistent/rustc BINDGEN=/nonexistent/bindgen PAHOLE=/nonexistent/pahole)
}

# A variant is <board>-<std|rt|nohz>-<prod|dev>. A board is a file fragments/board-<board>.cfg; its line "# DTBS: ..." names the device
# trees built with it. So a new board is one new file.
BOARDS=$(cd "$here/fragments" && ls board-*.cfg | sed 's/^board-//; s/\.cfg$//')
valid_variant() {
    local b
    for b in $BOARDS; do [[ ${1:-} =~ ^$b-(std|rt|nohz)-(prod|dev)$ ]] && return 0; done
    echo "pi-kernel: unknown variant '${1:-}': <$(echo $BOARDS | tr ' ' '|')>-<std|rt|nohz>-<prod|dev>" >&2; exit 2
}
all_variants() { local b k t; for b in $BOARDS; do for k in std rt nohz; do for t in dev prod; do echo "$b-$k-$t"; done; done; done; }
dtbs_of() { sed -n 's/^# DTBS: //p' "$here/fragments/board-${1%%-*}.cfg"; }
release_of() {   # what `uname -r` says on the board
    local r=$KERNEL_VERSION-zeeflow-${1%%-*}
    case $1 in *-rt-*) r+=-rt ;; *-nohz-*) r+=-nohz ;; esac
    case $1 in *-dev) r+=-dev ;; esac
    echo "$r"
}

# apply_patches VARIANT SOURCE: patches/<board>/*.patch in name order. A patch that fits only with an offset or fuzz stops the build:
# it was made for another source and has to be read again.
apply_patches() {
    local p out
    for p in "$here/patches/${1%%-*}"/*.patch; do
        [ -f "$p" ] || continue
        out=$(patch -p1 --forward --batch --fuzz=0 --no-backup-if-mismatch -d "$2" -i "$p" 2>&1) || { printf '%s\n' "$out" >&2; die "${p##*/} does not apply"; }
        ! grep -q '^Hunk ' <<< "$out" || { printf '%s\n' "$out" >&2; die "${p##*/} applies only with an offset: remake it for this source"; }
        echo "pi-kernel: applied ${1%%-*}/${p##*/}"
    done
}

# check_build DIR VARIANT: DIR is a complete, undamaged build of that variant.
check_build() {
    [ -f "$1/BUILDINFO" ] && [ -f "$1/MANIFEST.sha256" ] || die "no build of $2 in $1 (run build.sh $2)"
    grep -qx "release=$(release_of "$2")" "$1/BUILDINFO" || die "$1 is not a build of $2"
    (cd "$1" && sha256sum --strict -c --quiet MANIFEST.sha256) || die "$1 is damaged: a file does not match its MANIFEST.sha256"
}
