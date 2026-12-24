# SPDX-License-Identifier: MIT
"""Joins without clicks: the silence byte, fades, why two one-bit streams cannot be joined just anywhere, how the switch finds
its instant, and what was tried and dropped. A few minutes. Needs numpy, scipy and the example that records:

cargo build --release -p dsp-dsd-to-dsd --example joins && JOINS=<target>/release/examples/joins python3 joins.py

How the finished joins measure: the same example without arguments."""
import os, subprocess
from concurrent.futures import ThreadPoolExecutor
import numpy as np
from scipy import signal

DSD64 = 2_822_400
db = lambda x: 20 * np.log10(np.maximum(np.abs(x), 1e-20))
sine = lambda rate, hz, level, seconds: level * np.sin(2 * np.pi * hz * np.arange(int(seconds * rate) // 8 * 8) / rate)
bits = lambda packed: np.unpackbits(packed) * 2.0 - 1

def record(x, seed):
    """`x`, in which 1 is a stream of ones, as packed bits made by five-single."""
    run = subprocess.run([os.environ["JOINS"], "record", str(DSD64), "five-single", str(seed)], input=(2 * x).tobytes(), capture_output=True, check=True)
    return np.frombuffer(run.stdout, "u1")

pool = ThreadPoolExecutor(2)
ear = signal.firwin(1501, 24e3, window=("kaiser", 11), fs=DSD64)  # a listener: flat to 18 kHz, -100 dB from 30 kHz
heard = lambda x: np.max(np.abs(signal.oaconvolve(x, ear)))

print("1. SILENCE BYTES: moments of the eight samples about the middle of the byte, and the loudest trace in the audio band when")
print("   the pattern starts or stops at a byte edge, dB of full scale, DSD64")
t = np.arange(8) - 3.5
trace = lambda byte: db(heard(np.tile(bits(np.array([byte], "u1")), 600)))
for byte in (0x69, 0x96, 0x55, 0x33, 0x0F, 0x5A, 0x65):
    b = bits(np.array([byte], "u1"))
    print(f"   {byte:02X} {byte:08b}  sum {b.sum():4.0f}  first {b @ t:5.0f}  second {b @ t**2:5.0f}  | {trace(byte):7.1f} dB")
balanced = [k for k in range(256) if bin(k).count("1") == 4]
vanishing = [k for k in balanced if abs(bits(np.array([k], "u1")) @ t) + abs(bits(np.array([k], "u1")) @ t**2) < 1e-9]
print(f"   of the {len(balanced)} balanced bytes only {' and '.join(f'{k:02X}' for k in vanishing)} have no first and second moment; the quietest five: "
    + ", ".join(f"{k:02X} {v:.1f}" for v, k in sorted((trace(k), k) for k in balanced)[:5]))

print("\n2. FADES: loudest trace above 2 and above 10 kHz of a fade of full-scale DC, dB, by length in ms")
def ramp(kind, ms):
    n = int(ms * 1e-3 * DSD64); u = np.clip((np.arange(n + 60000) - 30000) / n, 0, 1); return u if kind == "straight" else u * u * (3 - 2 * u)
for top in (2e3, 10e3):
    high = -signal.firwin(20001, top, window=("kaiser", 9), fs=DSD64); high[10000] += 1
    for kind in ("straight", "smoothstep"):
        print(f"   above {top/1e3:2.0f} kHz {kind:10s} " + "  ".join(f"{ms:2d} ms {db(np.max(np.abs(signal.oaconvolve(ramp(kind, ms), high, 'valid')))):7.1f}" for ms in (1, 2, 5, 10, 20)))
print("   the bump that shifts the mean by one sample's area, highest point: " + "  ".join(f"{ms} ms {db(2 / (ms * 1e-3 * DSD64)):.1f} dB" for ms in (2, 5, 10, 20)))

print("\n3. THE EVEN NUMBERS: level of the difference between two streams of one signal, cut off at every single sample. Four damped")
print("   resonators as in the crate. One stream was shifted beforehand by the given area. Share of instants below each level, DSD64")
NODES, WEIGHTS = np.polynomial.legendre.leggauss(4); NODES = (NODES + 1) / 2; WEIGHTS = WEIGHTS / 2
def cut_level(difference, forget=2e3):
    power = sum(w * np.abs(signal.lfilter([1], [1, -np.exp((-2 * np.pi * forget + 2j * np.pi * 2e4 * x) / DSD64)], difference.astype(complex)))**2 for x, w in zip(NODES, WEIGHTS))
    return 10 * np.log10(power * (4e4 / DSD64)**2 + 1e-30)
bump_n = int(0.01 * DSD64)
def difference(level, area, seed, seconds):
    x = sine(DSD64, 997, level, seconds); y = x.copy(); y[:bump_n] += area / bump_n * (1 - np.cos(2 * np.pi * (np.arange(bump_n) + .5) / bump_n))
    a, b = record(x, seed), record(y, seed + 500)
    return bits(b) - bits(a)
for level in (0.0, 0.45):
    for area in (0.0, 0.25, 0.5, 1.0):
        d = difference(level, area, 3, 0.2); total = np.cumsum(d); tail = slice(bump_n, None); w = np.hanning(len(total[tail])); mean = w @ total[tail] / w.sum(); L = cut_level(d)[tail]
        print(f"   music at {level:4.2f}, shifted by {area:4.2f}: mean of the running sum {mean:7.4f} (always even: {bool(np.all(total % 2 == 0))})  lowest {L.min():7.1f} dB  "
            + "  ".join(f"<{q}: {100 * np.mean(L < q):7.3f} %" for q in (-40, -60, -70, -80, -90, -100)))
print("   The second running sum has steps of two as well. Shifted by exactly 2, mean of the first sum exact: how far the mean of the second is")
print("   from an even number (0 to 1), and the lowest level found in the 10 ms after the shift, for 12 pairs of streams, music at 0.45:")
found = []
for seed in range(12):
    d = difference(0.45, 2.0, 40 + seed, 0.03); part = slice(bump_n, 2 * bump_n); second = np.cumsum(np.cumsum(d) - 2.0)[part]; w = np.hanning(bump_n); m = w @ second / w.sum()
    found.append((abs(m - 2 * round(m / 2)), cut_level(d)[part].min()))
print("   " + "  ".join(f"{m:.2f}: {l:.0f}" for m, l in sorted(found)))
print("   Prediction for the distance 1: a slope in frequency, so " + f"{db(2 * np.pi * 2e4 / DSD64 * np.sqrt(WEIGHTS @ NODES**2) * 4e4 / DSD64):.1f} dB")

print("\n4. LETTING THE SECOND SUM DRIFT: the shift is made larger by 2 / (rate x time), so that the second sum moves one step in that time.")
print("   30 pairs of streams, 8 searches each, limit rising from -100 dB by 30 dB in 30 ms. Limit at which the instant came, dB, and time, ms")
def searches(level, drift, ms, seed):
    d = difference(level, 2.0 + (2 / (DSD64 * drift * 1e-3) if drift else 0), seed, 0.15); L = cut_level(d); limit = -100 + 30 * np.arange(int(0.12 * DSD64)) / (ms * 1e-3 * DSD64); out = []
    for s in np.linspace(1.01 * bump_n, len(L) - len(limit), 8).astype(int):
        k = np.argmax(L[s:s + len(limit)] < limit); out.append((limit[k], k / DSD64 * 1e3))
    return out
def table(level, drift, ms):
    r = np.array(sum(pool.map(lambda s: searches(level, drift, ms, s), range(100, 130)), [])); g = np.sort(r[:, 0])
    return f"median {g[len(g)//2]:6.1f}, worst {g[-1]:6.1f} dB, mean {r[:,1].mean():5.1f}, longest {r[:,1].max():5.1f} ms"
for drift in (0, 30, 10, 5, 2, 1, 0.5): print(f"   one step in {drift or 'infinite':>8} ms: " + " | ".join(f"music at {level:4.2f}: {table(level, drift, 30)}" for level in (0.0, 0.45)))
print("   with one step in 2 ms, other slopes of the limit:")
for ms in (1, 10, 100): print(f"   30 dB in {ms:4d} ms:          " + " | ".join(f"music at {level:4.2f}: {table(level, 2, ms)}" for level in (0.0, 0.45)))
print("   the price of the drift: the first sum stays off the even number by " + ", ".join(f"{2 / (DSD64 * t * 1e-3):.1e} for {t} ms = {db(2 / (DSD64 * t * 1e-3) * 4e4 / DSD64):.0f} dB" for t in (0.5, 1, 2, 5)))

print("\n5. HOW FAST THE RESONATORS SHOULD FORGET: at 60 instants found below -90 dB, the real trace to 20 kHz against the level they gave")
listener = signal.firwin(3001, 23e3, window=("kaiser", 11), fs=DSD64)
d = np.concatenate([difference(level, 2.0 + 2 / (DSD64 * 2e-3), s, 0.05)[bump_n:] for level in (0.0, 0.45) for s in (7,)]); half = len(d) // 2
for forget in (300, 1000, 2000, 5000, 15000):
    gap = []
    for part in (d[:half], d[half:]):
        L = cut_level(part, forget); good = np.flatnonzero(L < -90); good = good[(good > 12000) & (good < len(L) - 4000)]
        for at in good[np.linspace(0, len(good) - 1, 30).astype(int)]:
            cut = part[at - 12000:at + 1]; real = np.max(np.abs(signal.oaconvolve(cut, listener)[10500:])); gap.append(db(real))
    print(f"   {forget:6d} Hz: real trace median {np.median(gap):7.1f}, worst {max(gap):7.1f} dB")

print("\n6. TRIED AND DROPPED: fading the bits themselves through one error-feedback loop, so that no decoding would be needed")
def loop(order, corner, forget):
    """Second-order sections of a noise transfer function with zeros at DC that forgets by `forget` Hz."""
    z, p, _ = signal.butter(order, corner / (DSD64 / 2), "high", output="zpk"); return signal.zpk2sos(np.full(order, np.exp(-2 * np.pi * forget / DSD64)), p, 1)
def run(x, sos):
    """Plain Python on purpose: one sample at a time."""
    state = [[0.0, 0.0] for _ in sos]; coefficients = [tuple(map(float, s[[1, 2, 4, 5]])) for s in sos]; out = []; resets = 0
    for v in x.tolist():
        v += sum(s[0] for s in state)
        if abs(v) > 3: resets += 1; state = [[0.0, 0.0] for _ in sos]; v = 0.0
        y = 1.0 if v >= 0 else -1.0; e = y - v; out.append(y)
        for s, (b1, b2, a1, a2) in zip(state, coefficients):
            f = e + s[0]; s[0] = b1 * e - a1 * f + s[1]; s[1] = b2 * e - a2 * f; e = f
    return np.array(out), resets
n = int(0.009 * DSD64) // 8 * 8; fade = int(0.005 * DSD64); u = np.clip((np.arange(n) - 5000) / fade, 0, 1); g = u * u * (3 - 2 * u); pattern = np.tile(bits(np.array([0x69], "u1")), n // 8)
def splice(order, corner, forget, level, seed):
    source = bits(record(sine(DSD64, 997 + 31 * seed, level, 0.01), seed))[:n]; x = pattern + (source - pattern) * g
    y, resets = run(x, loop(order, corner, forget)); same = y == source; exact = bool(np.all(same[-1000:]))
    return db(heard(y - x)), exact, resets
print("   loop that forgets: order, corner, forgetting | worst trace over 4 fades with music at 0.5, and with an idle source | ends bit for bit on the source")
for o, c, f in ((2, 60e3, 10e3), (2, 100e3, 10e3), (3, 60e3, 10e3), (3, 100e3, 20e3), (4, 60e3, 20e3)):
    m, i = ([splice(o, c, f, level, s) for s in range(1, 5)] for level in (0.5, 0.0))
    print(f"   {o}, {c/1e3:.0f} kHz, {f/1e3:.0f} kHz | {max(q[0] for q in m):6.1f} dB, {max(q[0] for q in i):6.1f} dB | {sum(q[1] for q in m)} of 4, {sum(q[1] for q in i)} of 4 | resets {sum(q[2] for q in m + i)}")
print("   loop that does not forget, fed with the raw bits of a DSD64 source playing at 0.45 (0.03 s): overload resets by gain")
source = bits(record(sine(DSD64, 997, 0.45, 0.03), 5))
for o, c in ((4, 100e3), (5, 100e3)):
    print(f"   order {o}, {c/1e3:.0f} kHz: " + "  ".join(f"gain {a}: {run(source * a, loop(o, c, 0))[1]}" for a in (0.1, 0.25, 0.5, 0.75, 0.9, 0.98)))
