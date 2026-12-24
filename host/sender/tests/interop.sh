#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# interop.sh: real streams over 127.0.0.1 between this sender, the C++ receiver (target/receiver) and the Python reference (protocol/reference).
# Noise that uses all 32 bits goes in; what comes out must be the same samples, bit for bit; for DSD (native and DoP) between the DSD silence that a
# sender puts first and last. The C++ receiver plays through its ALSA output into
# ALSA's "file" device: no sound device is opened. Needs python3 and libasound's headers (else this says NOT RUN).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
export CXX=${CXX:-g++} PYTHONDONTWRITEBYTECODE=1
t=$(mktemp -d "${TMPDIR:-/var/tmp}/interop.XXXXXX")
pid=""
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true; rm -rf "$t"' EXIT
die() { echo "interop.sh: $*" >&2; cat "$t"/*.log >&2 2>/dev/null || true; exit 1; }
port=${INTEROP_PORT:-18978}
ref=$root/protocol/reference

out=${ZF_SENDER_OUT:-$t/sender}
[ -f "$out/libzfsender.a" ] || "$here/build.sh" --out "$out"
"${CC:-cc}" -std=c11 -O2 -Wall -Wextra -Werror -I"$here/include" -c "$here/examples/zf-send.c" -o "$t/zf-send.o"
"$CXX" "$t/zf-send.o" "$out/libzfsender.a" -pthread -o "$t/zf-send"
"$root/target/receiver/build.sh" --out "$t/receiver"
rx=$t/receiver/native/zeeflow-receiver
alsa=1
[ "$("$rx" --audible --alsa default 2>&1 | grep -c 'built without ALSA')" = 0 ] || alsa=0

cat > "$t/samples.py" <<'P'
"""make RATE SECONDS RAW WAV: noise as raw S32_LE stereo and as a 32-bit WAV.
dsd KIND RATE RAW DSF WANT: DSD noise as zf-send's input and as a .dsf file, and the frames that must arrive (KIND: dsd or dop, RATE: frames/s). same A B: are the samples of two files (raw or .wav) equal?"""
import random, struct, sys, wave
def samples(path):
    if not path.endswith(".wav"):
        return open(path, "rb").read()
    with wave.open(path) as w:
        assert (w.getnchannels(), w.getsampwidth()) == (2, 4), path
        return w.readframes(w.getnframes())
if sys.argv[1] == "make":
    rate, seconds, raw, wav = int(sys.argv[2]), float(sys.argv[3]), sys.argv[4], sys.argv[5]
    data = random.Random(rate).randbytes((int(rate * seconds) + 77) * 8)   # 77: the last answer is a short one
    open(raw, "wb").write(data)
    with wave.open(wav, "wb") as w:
        w.setnchannels(2); w.setsampwidth(4); w.setframerate(rate); w.writeframes(data)
elif sys.argv[1] == "dsd":
    dop, rate = sys.argv[2] == "dop", int(sys.argv[3])
    size, n = 2 if dop else 4, rate // 2 + 77
    left, right = (random.Random(rate + i).randbytes(n * size) for i in (0, 1))
    def frames(l, r, first, mark=True):
        out = bytearray()
        for i in range(len(l) // size):
            m = (0x05, 0xFA)[(first + i) % 2] if mark else 0
            for c in (l, r):
                b = c[i * size:(i + 1) * size]
                out += bytes([0, b[1], b[0], m]) if dop else b
        return bytes(out)
    open(sys.argv[4], "wb").write(frames(left, right, 0, mark=False))       # without markers: the sender writes them
    turned = bytes(int(f"{b:08b}"[::-1], 2) for b in range(256))
    body = b"".join(c[at:at + 4096].translate(turned).ljust(4096, b"\0") for at in range(0, len(left), 4096) for c in (left, right))
    with open(sys.argv[5], "wb") as f:
        f.write(b"DSD " + struct.pack("<QQQ", 28, 92 + len(body), 0) + b"fmt ")
        f.write(struct.pack("<QIIIIIIQII", 52, 1, 0, 2, 2, rate * size * 8, 1, len(left) * 8, 4096, 0) + b"data" + struct.pack("<Q", 12 + len(body)) + body)
    lead, tail = b"\x69" * (rate // 10 * size), b"\x69" * (rate // 50 * size)
    open(sys.argv[6], "wb").write(frames(lead + left + tail, lead + right + tail, 0))
else:
    a, b = samples(sys.argv[2]), samples(sys.argv[3])
    if a != b or not a:
        sys.exit(f"the samples differ: {len(a) // 8} and {len(b) // 8} frames")
    print(f"{len(a) // 8} frames bit for bit")
P
listening() {   # waits until the receiver started last listens
    for _ in $(seq 100); do ss -Hltn "sport = :$port" 2>/dev/null | grep -q . && return; sleep 0.05; done
    die "the receiver does not listen on $port"
}
same() { local r; r=$(python3 "$t/samples.py" same "${3:-$t/in.raw}" "$2" 2>&1) || die "$1: $r"; echo "$1: $r"; }
finish() { [ "$1" = keep ] && wait "$pid" || { kill "$pid"; wait "$pid" || true; }; pid=""; }
cpp_receiver() { rm -f "$t/got.raw"; "$rx" --audible --alsa "file:'$t/got.raw',raw" --port "$port" > "$t/rx.log" 2>&1 & pid=$!; listening; }

for rate in 44100 192000 768000; do
    python3 "$t/samples.py" make $rate 1.5 "$t/in.raw" "$t/in.wav"

    python3 "$ref/zeeflow_receiver.py" --bind 127.0.0.1 --port "$port" --out "$t/got.wav" --once > "$t/rx.log" 2>&1 & pid=$!
    listening
    "$t/zf-send" "zeeflow:127.0.0.1:$port" $rate "$t/in.raw" > "$t/tx.log" 2>&1 || die "zf-send failed"
    finish keep
    same "$rate: C++ sender -> Python receiver" "$t/got.wav"

    if [ $alsa = 0 ]; then echo "$rate: to the C++ receiver: NOT RUN (built without ALSA)"; continue; fi
    cpp_receiver
    python3 "$ref/zeeflow_sender.py" 127.0.0.1 "$t/in.wav" --port "$port" > "$t/tx.log" 2>&1 || die "the Python sender failed"
    finish kill
    same "$rate: Python sender -> C++ receiver" "$t/got.raw"

    cpp_receiver
    "$t/zf-send" "zeeflow:127.0.0.1:$port" $rate "$t/in.raw" > "$t/tx.log" 2>&1 || die "zf-send failed"
    finish kill
    same "$rate: C++ sender -> C++ receiver" "$t/got.raw"
done
for run in "dsd 88200" "dsd 1411200" "dop 176400" "dop 705600"; do
    read -r kind rate <<<"$run"
    python3 "$t/samples.py" dsd "$kind" "$rate" "$t/in.raw" "$t/in.dsf" "$t/want.raw"
    flag=(); got=$t/got.bin
    if [ "$kind" = dop ]; then flag=(--dop); got=$t/got.wav; fi   # the Python receiver writes DoP as the PCM it is

    python3 "$ref/zeeflow_receiver.py" --bind 127.0.0.1 --port "$port" --out "$got" --once > "$t/rx.log" 2>&1 & pid=$!
    listening
    "$t/zf-send" "zeeflow:127.0.0.1:$port" "$rate" "$t/in.raw" "$kind" > "$t/tx.log" 2>&1 || die "zf-send failed"
    finish keep
    same "$run: C++ sender -> Python receiver" "$got" "$t/want.raw"

    if [ $alsa = 0 ]; then echo "$run: to the C++ receiver: NOT RUN (built without ALSA)"; continue; fi
    cpp_receiver
    python3 "$ref/zeeflow_sender.py" 127.0.0.1 "$t/in.dsf" "${flag[@]}" --port "$port" > "$t/tx.log" 2>&1 || die "the Python sender failed"
    finish kill
    same "$run: Python sender -> C++ receiver" "$t/got.raw" "$t/want.raw"

    cpp_receiver
    "$t/zf-send" "zeeflow:127.0.0.1:$port" "$rate" "$t/in.raw" "$kind" > "$t/tx.log" 2>&1 || die "zf-send failed"
    finish kill
    same "$run: C++ sender -> C++ receiver" "$t/got.raw" "$t/want.raw"
done
[ $alsa = 1 ] && echo "INTEROP PASS" || echo "INTEROP PASS, but only the sender against the Python receiver: build with ALSA for the rest"
