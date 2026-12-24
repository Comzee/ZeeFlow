# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy"]
# ///
# SPDX-License-Identifier: MIT
"""Tries room and headphone correction on one PC, without a DAC, a microphone or any sound.

It invents a room and a headphone, writes the files that Room EQ Wizard and AutoEq would give you for them, plays a sweep
through the real host into the reference receiver, and compares what arrived with what the correction promises.

    uv run docs/correction/trial.py HOST_PROGRAM FOLDER
"""
import argparse, functools, http.server, json, pathlib, struct, subprocess, sys, threading, time, urllib.request, wave
import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
RECEIVER = HERE.parent.parent / "protocol/reference/zeeflow_receiver.py"
RATE, LEVEL_DB = 44_100, -20.0

# The invented rooms: two resonances, one narrow dip (a cancellation), treble that falls. Kind, Hz, dB, Q.
ROOM = {
    "left": [("PK", 43, 9, 5), ("PK", 71, 6, 4), ("PK", 98, -18, 12), ("HS", 6000, -3, 0.7)],
    "right": [("PK", 45, 7, 5), ("PK", 62, 6, 4), ("PK", 120, -15, 12), ("HS", 6000, -3, 0.7)],
}
# What one would let REW make of them: the two peaks, cuts only, the dip left alone.
FILTERS = {
    "left": [("PK", 43.1, -8.7, 4.9), ("PK", 70.8, -5.8, 4.1)],
    "right": [("PK", 45.1, -6.8, 4.9), ("PK", 61.9, -5.8, 4.1)],
}
# An invented headphone file in AutoEq's form: boosts, and a pre-gain that makes up for them.
PREAMP, HEADPHONE = -5.6, [("LS", 105, 5.5, 0.7), ("PK", 200, -2.4, 0.6), ("PK", 3200, 3.1, 2.0), ("PK", 5800, -4.2, 3.0), ("HS", 10000, -2.0, 0.7)]

SETUPS = {
    "none": None,
    "room-filters": 'pipe in0 > eq "left-filters.txt" > out0\npipe in1 > eq "right-filters.txt" > out1\n',
    "room-impulse": 'options expand=yes\npipe in0 > wav "left.wav" > out0\npipe in1 > wav "right.wav" > out1\n',
    "room-measured": 'correct out0 "room-left.txt"  lo=20 hi=300 boost=0\ncorrect out1 "room-right.txt" lo=20 hi=300 boost=0\n',
    "headphone": 'pipe in0 > eq "headphone.txt" > out0\npipe in1 > eq "headphone.txt" > out1\n',
}


def curve_db(bands, hz):
    """The curves of the Audio EQ Cookbook, as analog filters: computed here on its own, not by the host's code."""
    total = np.zeros_like(hz)
    for kind, f0, gain, q in bands:
        s, a = 1j * hz / f0, 10 ** (gain / 40)
        r = np.sqrt(a) / q
        if kind == "PK":
            h = (s * s + s * a / q + 1) / (s * s + s / (a * q) + 1)
        elif kind == "LS":
            h = a * (s * s + r * s + a) / (a * s * s + r * s + 1)
        else:
            h = a * (a * s * s + r * s + 1) / (s * s + r * s + a)
        total += 20 * np.log10(np.abs(h))
    return total


def impulse(bands, rate, n=131_072):
    """What REW's "Export filters impulse response as WAV" holds: the filters' ringing from the first sample on."""
    x = np.zeros(n)
    x[0] = 1.0
    for _, f0, gain, q in bands:
        w, a = 2 * np.pi * f0 / rate, 10 ** (gain / 40)
        al = np.sin(w) / (2 * q)
        b0, b1, b2, a0, a2 = 1 + al * a, -2 * np.cos(w), 1 - al * a, 1 + al / a, 1 - al / a
        y, x1, x2, y1, y2 = np.empty(n), 0.0, 0.0, 0.0, 0.0
        for i, v in enumerate(x.tolist()):
            o = (b0 * v + b1 * x1 + b2 * x2 - b1 * y1 - a2 * y2) / a0
            y[i], x1, x2, y1, y2 = o, v, x1, o, y1
        x = y
    return x


def make(folder):
    hz = np.geomspace(10, 22_000, 1200)
    names = {"PK": "PK", "LS": "LSC", "HS": "HSC"}
    lines = lambda bands: "".join(f"Filter {i}: ON {names[k]} Fc {f:.1f} Hz Gain {g:.1f} dB Q {q:.2f}\n" for i, (k, f, g, q) in enumerate(bands, 1))
    for side in ROOM:
        rows = "".join(f"{f:.3f} {75 + d:.3f}\n" for f, d in zip(hz, curve_db(ROOM[side], hz)))
        (folder / f"room-{side}.txt").write_text("* Freq(Hz) SPL(dB)\n" + rows)
        (folder / f"{side}-filters.txt").write_text("Filter Settings file\nEqualiser: Generic\n" + lines(FILTERS[side]))
        taps = impulse(FILTERS[side], 48_000).astype("<f4").tobytes()
        head = struct.pack("<4sI4s4sIHHIIHH4sI", b"RIFF", 36 + len(taps), b"WAVE", b"fmt ", 16, 3, 1, 48_000, 192_000, 4, 32, b"data", len(taps))
        (folder / f"{side}.wav").write_bytes(head + taps)
    (folder / "headphone.txt").write_text(f"Preamp: {PREAMP} dB\n" + lines(HEADPHONE))
    # A sweep from 5 Hz to the top, one second of silence before and after, faded in and out.
    n, f1, f2 = 20 * RATE, 5.0, 21_900.0
    k = np.log(f2 / f1)
    t = np.arange(n) / n
    x = 10 ** (LEVEL_DB / 20) * np.sin(2 * np.pi * f1 * n / RATE / k * np.expm1(k * t))
    x *= np.clip(np.minimum(t, 1 - t) * n / (0.05 * RATE), 0, 1)
    x = np.concatenate([np.zeros(RATE), x, np.zeros(2 * RATE)])
    words = np.round(np.repeat(x[:, None], 2, axis=1) * 2**23).astype("<i4") << 8
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s32le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-c:a", "flac", "-sample_fmt", "s32", "-bits_per_raw_sample", "24",
                    str(folder / "sweep.flac")], input=words.tobytes(), check=True)
    for name, text in SETUPS.items():
        if text:
            (folder / f"{name}.tone").write_text(text)
    return x


CONFIG = """[control]
listen = ["127.0.0.1:{control}"]
[source]
allow = ["http://127.0.0.1:{files}"]
{tone}
[output.trial]
address = "zeeflow:127.0.0.1:{target}"
max_rate_hz = 768000
bits = 24
filter = "{filter}"
dither = "tpdf"
processes = [{processes}]
volume_start_db = 0
"""


def play(program, folder, name, args):
    """Starts target and host, plays the sweep once, gives back what arrived."""
    control, target, files = args.port, args.port + 1, args.port + 2
    tone = f'[tone]\n{name} = "{name}.tone"\n' if SETUPS[name] else ""
    config = folder / f"{name}.toml"
    config.write_text(CONFIG.format(control=control, files=files, target=target, tone=tone, filter=args.filter, processes=f'"{name}"' if tone else ""))
    wav = folder / f"{name}-received.wav"
    running = [subprocess.Popen([sys.executable, "-B", str(RECEIVER), "--bind", "127.0.0.1", "--port", str(target), "--out", str(wav), "--speed", str(args.speed), "--once"], stdout=subprocess.DEVNULL)]

    def ask(method, path, body=None):
        request = urllib.request.Request(f"http://127.0.0.1:{control}{path}", method=method, data=json.dumps(body).encode() if body else None, headers={"Content-Type": "application/json"})
        for _ in range(100):
            try:
                return json.load(urllib.request.urlopen(request, timeout=10))
            except urllib.error.HTTPError as e:
                sys.exit(f"the host says: {e.read().decode()}")
            except OSError:
                if running[-1].poll() is not None:
                    sys.exit("the host did not start; its message is above")
                time.sleep(0.1)
        sys.exit("the host does not answer")

    try:
        time.sleep(0.5)
        running.append(subprocess.Popen([str(program), "--config", str(config)]))
        session = ask("POST", "/v1/session", {"client_name": "trial"})["session_id"]
        track = {"item_id": "sweep", "url": f"http://127.0.0.1:{files}/sweep.flac", "mime": "audio/flac"}
        ask("PUT", "/v1/queue", {"session_id": session, "command_id": "trial-play-0001", "queue_revision": 0, "items": [track], "start": {"item_id": "sweep", "play": True}})
        running[0].wait(timeout=180)
        status = ask("GET", "/v1/status")
        if status["last_error"]:
            sys.exit(f"the host could not play it: {status['last_error']}")
        if status["underruns"]:
            sys.exit(f"{status['underruns']} gaps: this computer was too slow for --speed {args.speed}")
    finally:
        for p in running:
            p.terminate()
            p.wait()
    with wave.open(str(wav)) as w:
        rate = w.getframerate()
        got = np.frombuffer(w.readframes(w.getnframes()), "<i4").reshape(-1, 2) / 2**31
    wav.unlink()
    return rate, got


def response(x, rate, got):
    """dB from the track to the received file, for 20 Hz to 20 kHz. Both cover the same time, so their bins are the same."""
    n = max(len(x), -(-len(got) * RATE // rate)) + RATE
    n += n % 2
    ratio = rate / RATE
    size = round(n * ratio)
    top = int(20_000 * n / RATE)
    bottom = int(20 * n / RATE)
    source = np.fft.rfft(x, n)[bottom:top]
    hz = np.arange(bottom, top) * RATE / n
    return hz, [20 * np.log10(np.abs(np.fft.rfft(got[:, c], size)[bottom:top] / source) / ratio) for c in (0, 1)]


def main():
    a = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    a.add_argument("program", type=pathlib.Path)
    a.add_argument("folder", type=pathlib.Path)
    a.add_argument("--filter", default="kaiser", help="the host's upsampling filter, or none")
    a.add_argument("--port", type=int, default=29200, help="the first of three free ports")
    a.add_argument("--speed", type=int, default=2, help="how many times faster than music it plays")
    a.add_argument("--only", choices=SETUPS)
    args = a.parse_args()
    args.program = args.program.resolve()
    if not args.program.is_file():
        sys.exit(f"{args.program} is not there: build the host first")
    args.folder.mkdir(parents=True, exist_ok=True)
    x = make(args.folder)
    handler = functools.partial(type("Quiet", (http.server.SimpleHTTPRequestHandler,), {"log_message": lambda *_: None}), directory=str(args.folder))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", args.port + 2), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()

    for name in [args.only] if args.only else SETUPS:
        rate, got = play(args.program, args.folder, name, args)
        hz, sides = response(x, rate, got)
        print(f"\n{name}: received at {rate} Hz, highest sample {20 * np.log10(np.abs(got).max()):.2f} dB (the sweep has {LEVEL_DB:.0f} dB)")
        for side, db in zip(ROOM, sides):
            bass = (hz >= 25) & (hz <= 300)
            level = np.median(db[(hz > 500) & (hz < 2000)])
            if name in ("none", "headphone"):
                want = curve_db(HEADPHONE, hz) + PREAMP if name == "headphone" else 0 * hz
                print(f"  {side:5}: off by {np.abs(db - want).max():.3f} dB at most from what the file asks for, 20 Hz to 20 kHz")
                if name == "headphone":
                    rows = "  ".join(f"{f:g} Hz {np.interp(f, hz, db):+.1f}" for f in (30, 105, 1000, 3200, 5800, 15000))
                    print(f"         {rows}")
                continue
            room = curve_db(ROOM[side], hz)
            after = room + db - level
            if name != "room-measured":
                print(f"  {side:5}: off by {np.abs(db - level - curve_db(FILTERS[side], hz)).max():.3f} dB at most from the filters, 20 Hz to 20 kHz; all of it {level:+.2f} dB")
            print(f"  {side:5}: the room from 25 to 300 Hz, highest {room[bass].max():+.1f} -> {after[bass].max():+.1f} dB, deepest dip {room[bass].min():+.1f} -> {after[bass].min():+.1f} dB")
        np.savetxt(args.folder / f"{name}-curve.csv", np.column_stack([hz, *sides])[::5], fmt="%.3f", delimiter=",", header="Hz,left dB,right dB", comments="")


if __name__ == "__main__":
    main()
