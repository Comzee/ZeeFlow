#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# build.sh [--standin | --program BIN] [--config FILE] [--args "ARGS"] [--out DIR] [--work DIR]
#
# Builds the VM's initramfs, a production and a debug image, without root:
#   <out>/initramfs.cpio.zst         production: init + host program + config, nothing else
#   <out>/initramfs-debug.cpio.zst   debug: the same plus messages on the console and a shell on the serial port
#   <out>/initramfs*.manifest        every entry with its mode, size and sha256
#   <out>/SHA256SUMS, <out>/build-info.txt
# Defaults: out /var/tmp/zeeflow-vm/image/out, work /var/tmp/zeeflow-vm/image/build. The kernel is kernel/build.sh's.
#
# Without --program the host program is ../engine's zeeflow-host, built here as a static glibc program, and its config is
# config/host.toml: copy ../engine/crates/zeeflow-host/vm.example.toml there and edit it. Which sender it links:
#   (nothing set)             ../sender, built here
#   ZF_SENDER_LIB_DIR=<dir>   <dir>/libzfsender.a, a library you built yourself
#   ZF_SENDER_ALLOW_FAKE=1    (and no ZF_SENDER_LIB_DIR) the recording fake, for tests: it connects to nothing. The image says so in
#                             /etc/zeeflow-vm/release (`sender=fake`), and build-info.txt too.
# --standin takes the tests' stand-in (standin/) as the program, with test/standin.toml: to try the image before you have a sender.
# --program BIN puts another program in both images: one static x86-64 file. --config is its one config file (needed then), and
# --args replaces "--config /etc/zeeflow/host.toml" for a program with another command line.
#
# Needs: rustup, a C and C++ compiler with static libraries (Debian, Ubuntu: build-essential), curl, xz, python3.
# JOBS: compiles at once. Paths may be relative to where you call it. Nothing is written to <out> unless every input passed its
# check and both images were built.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
abs() { realpath -m -- "$1"; } # against the caller's directory: called before any cd
out=/var/tmp/zeeflow-vm/image/out
work=/var/tmp/zeeflow-vm/image/build
program="" standin=0 config="" args=""
while [ $# -gt 0 ]; do
    case "$1" in
        --program) program=$(abs "$2"); shift 2 ;;
        --standin) standin=1; shift ;;
        --config) config=$(abs "$2"); shift 2 ;;
        --args) args=$2; shift 2 ;;
        --out) out=$(abs "$2"); shift 2 ;;
        --work) work=$(abs "$2"); shift 2 ;;
        -h | --help) awk 'NR > 2 { if (!/^#/) exit; print }' "$0"; exit 0 ;;
        *) echo "build.sh: unknown argument $1" >&2; exit 2 ;;
    esac
done
[ "$(id -u)" != 0 ] || { echo "build.sh: do not run as root" >&2; exit 2; }

# shellcheck source=inputs.lock
. "$here/inputs.lock"
# shellcheck source=kernel/kernel.version
. "$here/kernel/kernel.version" # ZSTD_*
export SOURCE_DATE_EPOCH LC_ALL=C TZ=UTC
export CARGO_BUILD_JOBS=${JOBS:-$(nproc)}
target=x86_64-unknown-linux-musl
die() { echo "build.sh: $*" >&2; exit 1; }
mkdir -p "$work/dl"

# ---- every pinned input is checked before anything is built ----
cd "$here"
have=$(rustc --version)
[ "$have" = "$RUSTC_VERSION" ] || die "rustc is '$have', inputs.lock pins '$RUSTC_VERSION'"
if [ "$standin" = 1 ]; then
    [ -z "$program" ] || die "--standin and --program are two answers to one question"
    [ -n "$config" ] || config="$here/test/standin.toml"
    program=$work/target/$target/release/zeeflow-vm-standin
fi
[ -z "$program" ] || [ "$standin" = 1 ] || python3 -I "$here/elfcheck.py" "$program" || die "the program must be one static x86-64 Linux executable"
sender=given
if [ -z "$program" ]; then
    [ -n "$config" ] || config="$here/config/host.toml"
    if [ -n "${ZF_SENDER_LIB_DIR:-}" ]; then
        sender=real sender_dir=$(abs "$ZF_SENDER_LIB_DIR")
        [ -f "$sender_dir/libzfsender.a" ] || die "ZF_SENDER_LIB_DIR=$ZF_SENDER_LIB_DIR has no libzfsender.a"
    elif [ "${ZF_SENDER_ALLOW_FAKE:-}" = 1 ]; then
        sender=fake
    else
        sender=real sender_dir=""
    fi
fi
[ -n "$config" ] || die "--program needs --config FILE"
[ -f "$config" ] || die "no config $config$([ "$config" != "$here/config/host.toml" ] || echo ": copy ../engine/crates/zeeflow-host/vm.example.toml there and edit it")"

fetch() { # fetch <url> <file> <sha256>: download once, check the pinned sha256 every time
    [ -f "$2" ] || { curl -fsSL -o "$2.part" "$1" && mv "$2.part" "$2"; } || die "cannot download $1"
    echo "$3  $2" | sha256sum -c --quiet - >/dev/null 2>&1 || die "sha256 mismatch: $2 is not the file inputs.lock pins ($3)"
}
fetch "$BUSYBOX_URL" "$work/dl/busybox.deb" "$BUSYBOX_SHA256"
fetch "$ZSTD_URL/$ZSTD_FILE" "$work/dl/$ZSTD_FILE" "$ZSTD_SHA256"
rm -rf "$work/busybox" && mkdir "$work/busybox"
ar p "$work/dl/busybox.deb" data.tar.xz | tar -C "$work/busybox" -xJf - ./usr/bin/busybox
busybox=$work/busybox/usr/bin/busybox
# The compressor decides the image's bytes, so it is built from its pinned source, once per work directory.
zstd=$work/zstd-$ZSTD_VERSION/programs/zstd
if [ ! -x "$zstd" ]; then
    rm -rf "$work/zstd-$ZSTD_VERSION"
    tar -C "$work" -xf "$work/dl/$ZSTD_FILE"
    make -s -C "$work/zstd-$ZSTD_VERSION/programs" -j"$CARGO_BUILD_JOBS" zstd-release >/dev/null 2>&1 || die "zstd did not build"
fi
"$zstd" --version | grep -q "v$ZSTD_VERSION," || die "$zstd is not version $ZSTD_VERSION"

# ---- the init and the tests' stand-in ----
# Same bytes from any checkout or home directory: no build path reaches the binaries.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
rustup_home=${RUSTUP_HOME:-$HOME/.rustup}
remap="--remap-path-prefix=$repo=/src --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$rustup_home=/rustup"
export RUSTFLAGS="$remap -C target-feature=+crt-static -C relocation-model=static"
export CARGO_TARGET_DIR="$work/target"
cargo build --quiet --locked --release --target "$target" -p zeeflow-vm-init -p zeeflow-vm-standin
cp "$CARGO_TARGET_DIR/$target/release/init" "$work/init-production"
cargo build --quiet --locked --release --target "$target" -p zeeflow-vm-init --features debug
cp "$CARGO_TARGET_DIR/$target/release/init" "$work/init-debug"
for built in "$work/init-production" "$work/init-debug"; do
    python3 -I "$here/elfcheck.py" --libc musl "$built" || die "the init did not build static with musl"
done

# ---- the host program ----
[ "$standin" = 0 ] || python3 -I "$here/elfcheck.py" "$program" || die "the stand-in did not build static"
program_production=$program program_debug=$program
if [ -z "$program" ]; then
    gnu=x86_64-unknown-linux-gnu
    if [ "$sender" = real ] && [ -z "$sender_dir" ]; then
        sender_dir=$work/sender
        JOBS=$CARGO_BUILD_JOBS "$repo/host/sender/build.sh" --out "$sender_dir" >/dev/null || die "the sender did not build"
    fi
    build_program() { # build_program <variant> -> $work/zeeflow-host-<variant>
        local features=""
        [ "$1" != debug ] || features=debug-log
        (
            cd "$repo/host/engine"
            export RUSTFLAGS="$remap --remap-path-prefix=$work=/work -C target-feature=+crt-static" CARGO_TARGET_DIR="$work/target-host-$1"
            unset ZF_SENDER_ALLOW_FAKE ZF_SENDER_LIB_DIR
            if [ "$sender" = real ]; then export ZF_SENDER_LIB_DIR=$sender_dir; else export ZF_SENDER_ALLOW_FAKE=1; fi
            cargo build --quiet --locked --release --target "$gnu" -p zeeflow-host ${features:+--features "$features"}
        ) || die "zeeflow-host ($1) did not build"
        cp "$work/target-host-$1/$gnu/release/zeeflow-host" "$work/zeeflow-host-$1"
        python3 -I "$here/elfcheck.py" --libc glibc "$work/zeeflow-host-$1" || die "zeeflow-host ($1) did not build as one static glibc program"
    }
    build_program production
    build_program debug
    program_production=$work/zeeflow-host-production program_debug=$work/zeeflow-host-debug
fi

cp "$here/config/image.conf" "$work/image.conf"
[ -z "$args" ] || printf '# set by build.sh --args\nprogram_args=%s\n' "$args" >> "$work/image.conf"

# ---- the two archives ----
spec() { # spec <variant>: the list of everything in the image
    local bin=$program_production
    [ "$1" = production ] || bin=$program_debug
    cat <<EOF
dir /dev 0755
dir /proc 0555
dir /sys 0555
dir /etc 0755
dir /etc/zeeflow-vm 0755
dir /etc/zeeflow 0755
dir /host 0755
file /init $work/init-$1 0755
file /host/zeeflow-host $bin 0755
file /etc/zeeflow/host.toml $config 0644
file /etc/zeeflow-vm/image.conf $work/image.conf 0644
EOF
    if [ "$1" = debug ]; then
        echo "dir /tmp 1777"
        echo "dir /bin 0755"
        echo "file /bin/busybox $busybox 0755"
        # The debug shell's tools: links to the applets this busybox has.
        applets=$("$busybox" --list)
        nl=$'\n'
        for a in sh ls cat ip ifconfig route ping nc netstat ps top free dmesg mount umount df du \
            grep sed awk head tail hexdump od vi less uname hostname kill killall taskset nproc \
            sysctl date sleep stat find env id wc sort sha256sum reboot poweroff; do
            # (no pipe into grep -q here: under pipefail its early exit can fail the pipe and drop a link)
            case "$nl$applets$nl" in *"$nl$a$nl"*) echo "slink /bin/$a busybox" ;; esac
        done
    fi
}

sender_note=""
[ "$sender" != fake ] || sender_note="sender=fake"
# Built in a staging directory, moved to <out> only when all of it is there.
stage="$work/stage-out"
rm -rf "$stage" && mkdir -p "$stage"
for variant in production debug; do
    name=initramfs; [ "$variant" = production ] || name=initramfs-debug
    spec "$variant" > "$work/$name.spec"
    python3 -I "$here/mkimage.py" "$work/$name.spec" "$work/$name.cpio" "$stage/$name.manifest" --variant "$variant" \
        ${sender_note:+--release "$sender_note"}
    "$zstd" -q -f "-$ZSTD_LEVEL" -T1 "$work/$name.cpio" -o "$stage/$name.cpio.zst"
    (cd "$stage" && sha256sum "$name.cpio.zst" "$name.manifest") >> "$stage/SHA256SUMS"
done
sum() { sha256sum "$1" | cut -d' ' -f1; }
{
    echo "rustc: $have"
    echo "zstd: $ZSTD_VERSION, level $ZSTD_LEVEL"
    echo "program (production): $(basename "$program_production") sha256 $(sum "$program_production")"
    echo "program (debug): $(basename "$program_debug") sha256 $(sum "$program_debug")"
    case "$sender" in
        real) echo "sender: libzfsender.a sha256 $(sum "$sender_dir/libzfsender.a")" ;;
        fake) echo "sender: the recording fake (ZF_SENDER_ALLOW_FAKE=1): a test build, it cannot play" ;;
        *) echo "sender: none of ours in this program" ;;
    esac
    if [ "$sender" != given ]; then
        # zeeflow-host links these files of the build machine: another version gives another program. Not pinned, but named here,
        # so that two builds that differ can be explained.
        echo "cc: $(cc --version | head -1); c++: $(c++ --version | head -1); ld: $(ld --version | head -1)"
        for f in libc.a libstdc++.a libgcc.a libgcc_eh.a; do echo "linked from this machine: $f sha256 $(sum "$(realpath "$(c++ -print-file-name=$f)")")"; done
    fi
    echo "config: $(basename "$config") sha256 $(sum "$config")"
    echo "program arguments: ${args:---config /etc/zeeflow/host.toml}"
    echo "SOURCE_DATE_EPOCH: $SOURCE_DATE_EPOCH"
    for n in initramfs initramfs-debug; do sed -n '1,2p' "$stage/$n.manifest"; done
} > "$stage/build-info.txt"
mkdir -p "$out"
mv -f "$stage"/* "$out"/
ls -l "$out"/initramfs*.cpio.zst
