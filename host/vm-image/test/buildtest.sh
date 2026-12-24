#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# buildtest.sh: checks of the build itself, and the unit tests; prints PASS/FAIL lines, exit 1 on a FAIL.
# Run by run-tests.sh after the first build (it reuses that build's downloads and its stand-in).
set -uo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
base=${ZF_IMAGE_BASE:-/var/tmp/zeeflow-vm/image}
t=$base/test/buildtest
standin=$base/build/target/x86_64-unknown-linux-musl/release/zeeflow-vm-standin
busybox=$base/build/busybox/usr/bin/busybox
conf=$here/test/standin.toml
rm -rf "$t" && mkdir -p "$t"
rc=0
pass() { echo "PASS  $1${2:+  [$2]}"; }
fail() { echo "FAIL  $1${2:+  [$2]}"; rc=1; }
expect() { # expect <0|1 wanted exit> <name> <command...>
    local want=$1 name=$2 out got; shift 2
    out=$("$@" 2>&1); got=$?
    [ "$got" -ne 0 ] && got=1
    if [ "$got" = "$want" ]; then pass "$name" "$(printf '%s' "$out" | tail -1 | cut -c1-150)"; else fail "$name" "exit $got: $(printf '%s' "$out" | tail -1 | cut -c1-150)"; fi
}

for p in zeeflow-vm-init zeeflow-vm-standin; do
    if out=$(cd "$here" && CARGO_TARGET_DIR="$base/build/target-test" cargo test --quiet --locked -j "${JOBS:-$(nproc)}" -p $p 2>&1); then
        pass "$p unit tests" "$(printf '%s' "$out" | grep 'test result' | cut -c1-80)"
    else
        fail "$p unit tests" "$(printf '%s' "$out" | tail -3 | tr '\n' ' ' | cut -c1-200)"
    fi
done

# The debug image's shell tools: every applet link, first to last of the list.
m=$base/out-standin/initramfs-debug.manifest
if [ "$(grep -c '^slink' "$m")" -ge 40 ] && grep -q '/bin/sh	busybox$' "$m" && grep -q '/bin/poweroff	busybox$' "$m"; then
    pass "the debug image holds its busybox links" "$(grep -c '^slink' "$m") links"
else
    fail "the debug image holds its busybox links" "$(grep -c '^slink' "$m") links"
fi

# Payload check: the whole ELF, not its first bytes.
elf() { python3 -I "$here/elfcheck.py" "$@"; }
lib=$(ldd /bin/true | sed -n 's/.*=> \(\/[^ ]*libc\.so[^ ]*\).*/\1/p')
printf 'not a program\n' > "$t/text"
head -c 100 "$standin" > "$t/truncated"
expect 1 "payload check refuses a shared library (libc.so)" elf "$lib"
expect 1 "payload check refuses a dynamically linked program (/bin/true)" elf /bin/true
expect 1 "payload check refuses a file that is not ELF" elf "$t/text"
expect 1 "payload check refuses a truncated ELF" elf "$t/truncated"
# A debug-symbol file: the stand-in's headers with its executable segment emptied on disk (as objcopy --only-keep-debug leaves
# it). The entry point is inside the segment in memory and nowhere in the file.
python3 -I - "$standin" "$t/symbols-only" <<'PY'
import struct, sys
data = bytearray(open(sys.argv[1], "rb").read())
phoff, = struct.unpack_from("<Q", data, 32)
phnum, = struct.unpack_from("<H", data, 56)
for i in range(phnum):
    off = phoff + i * 56
    p_type, p_flags = struct.unpack_from("<II", data, off)
    if p_type == 1 and p_flags & 1:
        struct.pack_into("<Q", data, off + 32, 0)  # p_filesz
open(sys.argv[2], "wb").write(data)
PY
expect 1 "payload check refuses a program whose code is not in the file" elf "$t/symbols-only"
expect 0 "payload check accepts a static executable with the GNU/Linux OS ABI (busybox)" elf "$busybox"
expect 0 "payload check accepts the static stand-in (OS ABI System V)" elf "$standin"
expect 0 "payload check --libc musl accepts a musl program (the stand-in)" elf --libc musl "$standin"
expect 1 "payload check --libc glibc refuses a musl program (the stand-in)" elf --libc glibc "$standin"
expect 1 "payload check --libc glibc refuses a dynamic glibc program (/bin/true)" elf --libc glibc /bin/true
expect 1 "payload check refuses an unknown --libc" elf --libc bogus "$standin"
# A static-pie glibc program, as zeeflow-host is; then the same with an RPATH / RUNPATH planted in its dynamic section.
printf 'int main(void){return 0;}\n' > "$t/pie.c"
if cc -static-pie -fPIE -o "$t/pie" "$t/pie.c" 2>/dev/null; then
    expect 0 "payload check --libc glibc accepts a static glibc program" elf --libc glibc "$t/pie"
    expect 1 "payload check --libc musl refuses it" elf --libc musl "$t/pie"
    python3 -I - "$t/pie" "$t/runpath" "$t/rpath" <<'PY'
import struct, sys
for out, tag in ((sys.argv[2], 29), (sys.argv[3], 15)):
    data = bytearray(open(sys.argv[1], "rb").read())
    phoff, = struct.unpack_from("<Q", data, 32)
    phnum, = struct.unpack_from("<H", data, 56)
    done = False
    for i in range(phnum):
        off = phoff + i * 56
        p_type, _f, p_offset, _va, _pa, p_filesz = struct.unpack_from("<IIQQQQ", data, off)
        if p_type == 2:  # PT_DYNAMIC
            struct.pack_into("<q", data, p_offset, tag)
            done = True
    if not done:
        sys.exit("the program has no dynamic section to plant in")
    open(out, "wb").write(data)
PY
    expect 1 "payload check refuses a program with a DT_RUNPATH" elf --libc glibc "$t/runpath"
    expect 1 "payload check refuses a program with a DT_RPATH" elf --libc glibc "$t/rpath"
else
    fail "a static glibc program can be linked here (needs the static C library: build-essential)"
fi

# build.sh stops before any output.
refused() { # refused <name> <text of the message> <command...>
    local name=$1 want=$2 out got; shift 2
    out=$("$@" --out "$t/out-refused" --work "$base/build" 2>&1); got=$?
    if [ "$got" != 0 ] && [[ $out == *"$want"* ]] && [ ! -e "$t/out-refused" ]; then pass "$name; no output is left" "$(printf '%s' "$out" | tail -1 | cut -c1-120)"
    else fail "$name" "exit $got: $(printf '%s' "$out" | tail -1 | cut -c1-150)"; rm -rf "$t/out-refused"; fi
}
refused "build.sh refuses a library as the program" "one static" "$here/build.sh" --program "$lib" --config "$conf"
refused "build.sh refuses a program whose code is not in the file" "one static" "$here/build.sh" --program "$t/symbols-only" --config "$conf"
refused "build.sh refuses --program without a config" "needs --config" "$here/build.sh" --program "$standin"
mkdir -p "$t/emptylib"
refused "build.sh refuses a ZF_SENDER_LIB_DIR without the library, also with ZF_SENDER_ALLOW_FAKE=1 (no quiet fall back to the fake)" "has no libzfsender.a" \
    env ZF_SENDER_LIB_DIR="$t/emptylib" ZF_SENDER_ALLOW_FAKE=1 "$here/build.sh" --config "$conf"
# A download that is not the pinned one: the same work directory, with one byte more in the package.
mkdir -p "$t/work-pin/dl" && { cat "$base/build/dl/busybox.deb"; printf 'x'; } > "$t/work-pin/dl/busybox.deb"
pin_out=$("$here/build.sh" --standin --out "$t/out-pin" --work "$t/work-pin" 2>&1); pin_rc=$?
if [ "$pin_rc" != 0 ] && [[ $pin_out == *"sha256 mismatch"* ]] && [ ! -e "$t/out-pin" ]; then pass "build.sh names a download that is not the pinned one and leaves no output"
else fail "build.sh names a download that is not the pinned one" "exit $pin_rc: $(printf '%s' "$pin_out" | tail -1 | cut -c1-150)"; fi

# Relative paths are the caller's: called from another directory with every path relative.
mkdir -p "$t/cwd/payload" && cp "$standin" "$t/cwd/payload/program.bin" && cp -R "$base/build/dl" "$t/cwd/dl"
{ cat "$conf"; echo "# relative-path test"; } > "$t/cwd/payload/c.toml"
mkdir -p "$t/cwd/rel-work" && mv "$t/cwd/dl" "$t/cwd/rel-work/dl"
expect 0 "build.sh with relative --program, --config, --out and --work, called from another directory" \
    sh -c 'cd "$1" && "$2/build.sh" --program payload/program.bin --config payload/c.toml --out rel-out --work rel-work' sh "$t/cwd" "$here"
want=$(sha256sum "$t/cwd/payload/c.toml" | cut -d' ' -f1)
if [ -f "$t/cwd/rel-out/initramfs.cpio.zst" ] && grep -q "$want.*/etc/zeeflow/host.toml" "$t/cwd/rel-out/initramfs.manifest" \
    && [ ! -e "$here/rel-out" ] && [ ! -e "$here/rel-work" ]; then
    pass "the outputs are in the caller's directory and hold the caller's config"
else
    fail "the outputs are in the caller's directory and hold the caller's config"
fi
exit $rc
