#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# test.sh: the receiver's checks. No root, no network beyond loopback, no sound device:
#   1. build.sh --tests (and the ARM build, twice, when RECEIVER_AARCH64_TC names the unpacked pinned cross toolchain, else NOT RUN);
#   2. tests/timed_sink_test.cpp: the timed-release output over the model of the module on a virtual clock;
#   3. tests/receiver_test.cpp over loopback TCP: the framing, the pull loop, END, a close without END, BUSY, a silent sender (2 s), refusals,
#      malformed and unasked bytes, the loop into the timed-release output over the model at 44.1k to 768k, and a rate change;
#   4. tests/alsa_sink_test.cpp: the ALSA output on a sound card that exists only in the test, then the real libasound with its "null"
#      device under the reference tests' ReceiverRules (needs python3);
#   5. the program's command line: its refusals and their exit codes.
# host/sender/tests/interop.sh sends real samples through sender and receiver. RECEIVER_OUT: the build directory (default: build/ here).
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=${RECEIVER_OUT:-$here/build}
"$here/build.sh" --out "$out" --tests || { echo "RECEIVER FAILED: build"; exit 1; }
if [ -n "${RECEIVER_AARCH64_TC:-}" ]; then
    "$here/build.sh" --out "$out" --aarch64-tc "$RECEIVER_AARCH64_TC" --twice || { echo "RECEIVER FAILED: ARM build"; exit 1; }
else
    echo "the ARM build: NOT RUN (RECEIVER_AARCH64_TC is not set)"
fi
rx=$out/native/zeeflow-receiver
tmp=$(mktemp -d "${TMPDIR:-/var/tmp}/receiver-test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
fails=0
"$out/native/timed_sink_test" "$tmp" || fails=$((fails + 1))
"$out/native/receiver_test" || fails=$((fails + 1))
cli() {   # cli WANT_RC ARGS...
    local want=$1 rc
    shift
    timeout 5 "$rx" "$@" > /dev/null 2>&1; rc=$?
    if [ "$rc" = "$want" ]; then echo "ok      zeeflow-receiver $*: exit $rc"; else echo "FAIL    zeeflow-receiver $*: exit $rc, not $want"; fails=$((fails + 1)); fi
}
cli 0 --help
cli 3
cli 3 --alsa hw:0
cli 2 --audible --port 0
cli 2 --audible --nonsense
cli 2 --audible --alsa default
cli 1 --audible --cpu 99999
if [ -x "$out/native/alsa_sink_test" ]; then
    "$out/native/alsa_sink_test" || fails=$((fails + 1))
    port=${RECEIVER_TEST_PORT:-18977}
    "$rx" --audible --alsa null --port "$port" 2> "$tmp/rx.log" &
    pid=$!
    for _ in $(seq 50); do grep -q listening "$tmp/rx.log" && break; sleep 0.1; done
    if ZEEFLOW_RECEIVER=127.0.0.1:$port PYTHONDONTWRITEBYTECODE=1 python3 "$root/protocol/reference/test_reference.py" ReceiverRules; then echo "ok      ReceiverRules against --alsa null"
    else echo "FAIL    ReceiverRules against --alsa null"; cat "$tmp/rx.log"; fails=$((fails + 1)); fi
    kill "$pid"; wait "$pid"
else
    echo "the ALSA output: NOT RUN (not built)"
fi
[ $fails = 0 ] || { echo "RECEIVER FAILED: $fails"; exit 1; }
echo "RECEIVER PASS"
