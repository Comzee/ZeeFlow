#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# test.sh: builds libzfsender.a (build.sh) and checks it:
#   - tests/sender_test.cpp: the sender to a scripted receiver on 127.0.0.1;
#   - the archive exports exactly the header's functions, and no exported name speaks of a volume;
#   - the archive is bit-identical when built from another path, and holds no path of the checkout;
#   - tests/interop.sh: the sender and the C++ receiver against the Python reference, sample for sample (needs python3 and libasound's headers).
# No root, no network beyond the loopback, no sound device. ZF_SENDER_OUT: the build directory (default: build/ here). JOBS: compiles at once.
# The recording fake has its tests in host/engine/crates/sender.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
die() { echo "test.sh: $*" >&2; exit 1; }
export CXX=${CXX:-g++}
out=${ZF_SENDER_OUT:-$here/build}
"$here/build.sh" --out "$out"
lib=$out/libzfsender.a
t=$(mktemp -d "${TMPDIR:-/var/tmp}/sender-test.XXXXXX")
trap 'rm -rf "$t"' EXIT

"$CXX" -std=c++20 -O2 -pthread -Wall -Wextra -Werror -I"$here/include" -I"$here/src" "$here/tests/sender_test.cpp" "$lib" -o "$t/sender_test"
timeout 120 "$t/sender_test" 2>"$t/err" | tee "$t/log" || { cat "$t/err" >&2; die "sender_test failed"; }
grep -Eq '^sender_test: [1-9][0-9]* checks, 0 failed$' "$t/log" || { cat "$t/err" >&2; die "sender_test did not report a clean, non-empty count"; }

want=$(grep -oE '\bzf_[a-z_]+\(' "$here/include/zf_sender.h" | tr -d '(' | grep -v '_t$' | sort -u)
[ "$(wc -l <<<"$want")" = 12 ] || die "read $(wc -l <<<"$want") functions from the header, not 12"
have=$(nm -g --defined-only "$lib" 2>/dev/null | awk '$2 ~ /^[TDBR]$/ {print $3}' | grep -E '^zf_' | sort -u)
[ "$want" = "$have" ] || { diff <(echo "$want") <(echo "$have") >&2 || true; die "the archive's functions differ from the header's"; }
if nm -g --defined-only -C "$lib" 2>/dev/null | awk '$2 ~ /^[TDBRW]$/' | grep -iE 'volume|gain|attenuat|[^a-z]level'; then die "an exported name speaks of a volume"; fi
echo "the archive exports the header's 12 functions and no volume name"

mkdir -p "$t/copy/host/sender"
cp -r "$here/build.sh" "$here/include" "$here/src" "$t/copy/host/sender/"
"$t/copy/host/sender/build.sh" >/dev/null
cmp "$lib" "$t/copy/host/sender/build/libzfsender.a" || die "the archive differs between two checkout paths"
if grep -a -q -F "$root" "$lib"; then die "the archive holds the checkout's path"; fi
echo "the archive is identical from two paths"

ZF_SENDER_OUT=$out "$here/tests/interop.sh"
echo "SENDER PASS"
