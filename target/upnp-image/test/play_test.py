#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""play_test.py: runs inside the container of play.sh, which says what it is. Exit status 0: every check held."""
import functools
import http.server
import math
import os
import random
import re
import shutil
import struct
import subprocess
import sys
import threading
import time

ROOT, WORK, IP = "/stage/root", "/tmp/play", "192.168.1.50"
CORES = ",".join(str(c) for c in sorted(os.sched_getaffinity(0) - {1}))  # any but core 1, the simulated module's: the output refuses that one
QEMU = ["taskset", "-c", CORES, "qemu-aarch64", "-L", ROOT]
SECONDS = 3
failed = 0


def check(ok, what):
    global failed
    failed += not ok
    print(("ok    " if ok else "FAIL  ") + what, flush=True)


def sh(*a, **k):
    return subprocess.run(a, check=True, **k)


def track(name, rate, bits, seed):
    """Half a second of random samples (every bit used, 30 dB down), then a 1 kHz tone, 6 dB down; as FLAC. The samples as 32-bit integers."""
    rnd, full = random.Random(seed), 1 << (bits - 1)
    x = []
    for i in range(SECONDS * rate):
        for ch in range(2):
            x.append(rnd.randrange(-full // 32, full // 32) if i < rate // 2 else round(full / 2 * math.sin(2 * math.pi * 1000 * i / rate + ch)))
    raw = b"".join(struct.pack("<i", v)[: bits // 8] for v in x)
    sh("flac", "--silent", "-f", "--force-raw-format", "--endian=little", "--sign=signed", "--channels=2", f"--bps={bits}", f"--sample-rate={rate}",
       "-o", f"{WORK}/www/{name}.flac", "-", input=raw)
    return [v << (32 - bits) for v in x]


def ctl(*a, ok=True):
    r = subprocess.run([sys.executable, "-I", "/test/upnpctl.py", "--iface-ip", IP, *a], capture_output=True, text=True)
    if ok and r.returncode:
        print(r.stdout + r.stderr)
    return r


def events():
    return open(f"{WORK}/fake/events.log").read().splitlines() if os.path.exists(f"{WORK}/fake/events.log") else []


def until(what, cond, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if cond():
            return True
        time.sleep(0.2)
    check(False, f"{what} within {seconds} s")
    return False


def play(*names):
    """play_once, again when this PC was too busy to feed the emulated MPD in time: the output then puts silence in, as it should."""
    for _ in range(4):
        low = open(f"{WORK}/log", errors="replace").read().count("the ring ran low")
        streams = play_once(*names)
        if open(f"{WORK}/log", errors="replace").read().count("the ring ran low") == low:
            return streams
        print(f"note  {'+'.join(names)}: this PC was too busy and the sound broke off; played again", flush=True)
    check(False, f"{'+'.join(names)}: the ring ran low four times: a PC too busy or too slow for this test")
    return streams


def play_once(*names):
    """Plays the tracks as one gapless queue to the end. The streams the module saw: [(rate, lead, samples)]."""
    before = len(events())
    url = f"http://{IP}:8000/%s.flac"
    ctl(*DEV, "playwait", url % names[0], "--seconds", "0")
    for n in names[1:]:
        ctl(*DEV, "setnext", url % n)
    until(f"{'+'.join(names)}: the end", lambda: any(ln.startswith("stop") and "drained" in ln for ln in events()[before:]), 20 + 4 * SECONDS * len(names))
    out = []
    for ln in events()[before:]:
        m = re.match(r"start generation (\d+) rate (\d+) lead (\d+)", ln)
        if m:
            raw = open(f"{WORK}/fake/stream-{m[1]}.s32", "rb").read()
            out.append((int(m[2]), int(m[3]), struct.unpack(f"<{len(raw) // 4}i", raw)))
        if "VIOLATION" in ln or re.search(r"underruns [1-9]", ln):
            check(False, ln)
    return out


def untouched(names, tracks, rate):
    s = play(*names)
    want = [v for t in tracks for v in t]
    got = s[0][2][2 * s[0][1]:] if s else ()
    check(len(s) == 1 and s[0][0] == rate and list(got) == want,
          f"{'+'.join(names)}: one stream at {rate} Hz, every sample as in the file ({len(got) // 2} of {len(want) // 2} frames)")


def filters():
    """decimator/coeffs.h: {input rate: (M, centre, side taps)}"""
    if not os.path.exists("/src/plugin/coeffs.h"):
        return {}
    s = open("/src/plugin/coeffs.h").read()
    taps = {m[1]: [int(v) for v in m[2].replace("\n", " ").split(",") if v.strip()] for m in re.finditer(r"(taps_\d+)\[\d+\] = \{([^}]*)\}", s)}
    return {int(m[1]): (int(m[3]), int(m[5]), taps[m[6]]) for m in re.finditer(r"\{\s*(\d+), (\d+), (\d+), (\d+), (-?\d+), (taps_\d+)\s*\}", s)}


def decimated(name, x, rate, out_rate):
    M, centre, taps = FILTERS[rate]
    s = play(name)
    if len(s) != 1 or s[0][0] != out_rate:
        check(False, f"{name}: one stream at {out_rate} Hz ({[t[0] for t in s]})")
        return
    y, step, worst = s[0][2][2 * s[0][1]:], 1 << 14, 0  # 18 bit: a step is 2^14 of the 32-bit sample
    side, n = len(taps), len(x) // 2
    frames = [k for k in range(len(y) // 2) if side <= k * M - side < n - side]
    for k in random.Random(1).sample(frames, 1500):
        c = k * M - side  # output k is the filter centred on this source frame
        for ch in (0, 1):
            exact = (x[2 * c + ch] * centre + sum(t * (x[2 * (c - j) + ch] + x[2 * (c + j) + ch]) for j, t in enumerate(taps, 1))) / 2 ** 31
            worst = max(worst, abs(y[2 * k + ch] - exact) / step)
    check(all(v % step == 0 for v in y) and worst <= 1.5 and abs(len(y) // 2 - (n + side) / M) <= 1,
          f"{name}: {rate} to {out_rate} Hz by the integer filter: 18 bit, at most {worst:.2f} steps from the exact sum (dither and rounding: 1.5)")


def resampled(name, rate, out_rate):
    s = play(name)
    y = s[0][2][2 * s[0][1]:] if s else ()
    mid = y[len(y) // 2: len(y) // 2 + 2 * (out_rate // 10)]
    level = 20 * math.log10(max(math.sqrt(2 * sum(v * v for v in mid) / max(1, len(mid))) / 2 ** 31, 1e-9))
    check(len(s) == 1 and s[0][0] == out_rate and abs(len(y) / 2 / out_rate - SECONDS) < 0.05 and abs(level + 6.02) < 0.05,
          f"{name}: {rate} to {out_rate} Hz by SoX: {len(y) / 2 / out_rate:.2f} s, the tone at {level:.2f} dB (-6.02)")


shutil.rmtree(WORK, ignore_errors=True)
for d in ("www", "fake", "upmpdcli"):
    os.makedirs(f"{WORK}/{d}")
sh("ip", "link", "set", "lo", "up")
sh("ip", "link", "add", "eth0", "type", "dummy")
sh("ip", "addr", "add", f"{IP}/24", "dev", "eth0")
sh("ip", "link", "set", "eth0", "up", "multicast", "on")
sh("ip", "route", "add", "default", "dev", "eth0")
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=f"{WORK}/www")
handler.func.log_message = lambda *a: None
threading.Thread(target=http.server.ThreadingHTTPServer((IP, 8000), handler).serve_forever, daemon=True).start()

# the image's own files; upmpdcli becomes the user upmpdcli, whose directory is /run/upmpdcli
with open("/etc/passwd", "a") as f:
    f.write("upmpdcli:x:100:100::/run/upmpdcli:/bin/false\n")
with open("/etc/group", "a") as f:
    f.write("upmpdcli:x:100:\n")
os.makedirs("/run/upmpdcli", exist_ok=True)
os.chown("/run/upmpdcli", 100, 100)
shutil.copytree(f"{ROOT}/usr/share/upmpdcli", "/usr/share/upmpdcli", dirs_exist_ok=True)
NAME = re.search(r"^friendlyname = (.*)$", open("/test/upmpdcli.conf").read(), re.M)[1]
FILTERS = filters()  # empty: built without the decimator, and MPD's resampler does these rates
print("making the tracks", flush=True)
a44, b44 = track("a44", 44100, 16, 1), track("b44", 44100, 16, 2)
a48, a88, a96 = track("a48", 48000, 24, 3), track("a88", 88200, 24, 4), track("a96", 96000, 24, 5)
a176, a192 = track("a176", 176400, 24, 6), track("a192", 192000, 24, 7)
track("a352", 352800, 24, 8)

log = open(f"{WORK}/log", "wb")
env = dict(os.environ, ZF_FAKE_DIR=f"{WORK}/fake")


def start_mpd():
    return subprocess.Popen(QEMU + ["-E", "LD_PRELOAD=/test/fake_zfrelease.so", f"{ROOT}/usr/bin/mpd", "--no-daemon", "--stderr", "/test/mpd.conf"],
                            env=env, stdout=log, stderr=log)


procs = [start_mpd()]
time.sleep(3)
procs.append(subprocess.Popen(QEMU + [f"{ROOT}/usr/bin/upmpdcli", "-c", "/test/upmpdcli.conf"], stdout=log, stderr=log))
try:
    found = {}
    until("the renderer is found", lambda: found.update(out=ctl("--timeout", "2", "discover", ok=False).stdout) or NAME in found["out"], 40)
    DEV = ["--location", re.search(re.escape(NAME) + r"\n.*\n  LOCATION (\S+)", found["out"])[1]]  # by its address: a search takes seconds
    v = ctl(*DEV, "getvol").stdout.strip()
    check(v == "volume: 100", f"the volume after a start is full level ({v})")
    untouched(["a44", "b44"], [a44, b44], 44100)
    untouched(["a48"], [a48], 48000)
    untouched(["a192"], [a192], 192000)
    resampled("a352", 352800, 176400)
    # the ceiling at 48 kHz, set the way `zf-upnp maxrate 48000` does it: a new line in mpd.conf and MPD started again
    s = open("/test/mpd.conf").read()
    open("/test/mpd.conf", "w").write(re.sub(r"^( *max_rate) .*", r'\1 "48000"', s, flags=re.M))
    procs[0].terminate()
    procs[0].wait()
    os.rename(f"{WORK}/fake/events.log", f"{WORK}/fake/events-1.log")
    check(open(f"{WORK}/fake/events-1.log").read().count("open") == 1, "the device was opened once and kept open")
    procs[0] = start_mpd()
    time.sleep(3)
    for name, x, rate, out in (("a88", a88, 88200, 44100), ("a96", a96, 96000, 48000), ("a176", a176, 176400, 44100), ("a192", a192, 192000, 48000)):
        decimated(name, x, rate, out) if FILTERS else resampled(name, rate, out)
    resampled("a352", 352800, 44100)
    ctl(*DEV, "playwait", f"http://{IP}:8000/a48.flac", "--seconds", "0")
    ctl(*DEV, "stop")
    until("a stop cuts the stream", lambda: "cut" in events()[-1], 5)
    check(all(p.poll() is None for p in procs), "MPD and upmpdcli still run")
finally:
    for p in procs:
        p.terminate()
    if failed:
        print(open(f"{WORK}/log", errors="replace").read()[-6000:])
        print("\n".join(events()))
print("PLAY " + ("FAIL" if failed else "PASS"))
sys.exit(1 if failed else 0)
