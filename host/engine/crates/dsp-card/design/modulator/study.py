# SPDX-License-Identifier: MIT
"""In-band noise of a 1-bit modulator cut in time and run in parallel on a card, against the unbroken loop.
   python3 study.py > study.out      one line per case; the program is built from bridges.cu into a temporary folder"""
import json, os, subprocess, sys, tempfile
import numpy as np
from scipy import optimize, signal
HERE = os.path.dirname(os.path.abspath(__file__)); WORK = tempfile.TemporaryDirectory(); TMP = WORK.name
FS64 = 2822400; N = 1 << 22
largest = {5: [0] * 5, 7: [0] * 7}                      # states seen in the unbroken loop, over all runs

def build(order):
    out = f"{TMP}/bridges{order}"
    subprocess.run([os.environ.get("CUDA_PATH", "/usr/local/cuda") + "/bin/nvcc", "-O3", "-std=c++17", "-gencode", "arch=compute_75,code=sm_75", f"-DORDER={order}", f"{HERE}/bridges.cu", "-o", out], check=True, stderr=subprocess.DEVNULL)
    return out

def loop(order, hinf=1.5):
    """Feedback weights c_i of an integrator chain whose NTF is a Butterworth highpass with gain hinf at fs/2.
    SOURCE: common | (z-1)^m + sum c_i (z-1)^(m-i) = denominator"""
    def den(w): return signal.butter(order, w, "high")[1]
    gain = lambda w: 2 ** order / abs(np.polyval(den(w), -1))
    d = den(optimize.brentq(lambda w: gain(w) - hinf, 1e-3, 0.6))
    shifted = np.zeros(order + 1)                      # d as a polynomial in w = z - 1
    for i, a in enumerate(d): shifted += a * np.concatenate([np.zeros(i), np.atleast_1d(np.poly(-np.ones(order - i)))])
    return shifted[1:]

def signals(fs, n):
    t = np.arange(n) / fs; rng = np.random.default_rng(1)
    pink = np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) * np.r_[0, 1 / np.sqrt(np.arange(1, n // 2 + 1))] * (np.fft.rfftfreq(n, 1 / fs) < 20000), n)
    return {"1 kHz, -12 dB": 0.25 * np.sin(2 * np.pi * 1000 * t), "silence": np.zeros(n), "DC 0.1": np.full(n, 0.1),
            "1 kHz, -60 dB": 0.001 * np.sin(2 * np.pi * 1000 * t), "19 + 20 kHz": 0.15 * (np.sin(2 * np.pi * 19000 * t) + np.sin(2 * np.pi * 20000 * t)),
            "pink noise": 0.35 * pink / abs(pink).max()}

def in_band(bits, u, fs):
    """Noise of y - u from 20 Hz to 20 kHz, dB re a full-scale sine; and how far its highest line stands above the mean."""
    y = np.unpackbits(np.fromfile(bits, dtype="<u4").byteswap().view(np.uint8)).astype(np.float64) * 2 - 1
    w = np.sin(np.pi * (np.arange(len(u)) + 0.5) / len(u)) ** 6       # smooth to zero: the noise up at MHz must not leak down to audio
    p = np.abs(np.fft.rfft((y - u) * w)) ** 2 / (len(u) * np.sum(w ** 2)) * 2
    f = np.fft.rfftfreq(len(u), 1 / fs)
    p = p[(f >= 20) & (f <= 20000)]
    return 10 * np.log10(np.sum(p) / 0.5), 10 * np.log10(p.max() / p.mean())

def run(order, osr, name, u, segment, warm, overlap, lanes, mode=0):
    fs = FS64 * osr // 64; c = loop(order); q = np.round(u * 2 ** 34).astype(np.int64); q.tofile(f"{TMP}/u")
    band = 2 * np.pi * 20000 / fs
    weight = [band ** (2 * i) / (2 * i + 1) for i in range(order)]       # mean of w^(2i) over the band
    r = json.loads(subprocess.run([PROGRAM[order], f"{TMP}/u", f"{TMP}/a", f"{TMP}/b", str(len(u)), str(segment), str(warm), str(overlap), str(lanes), str(mode), *map(repr, map(float, c)), *map(repr, map(float, weight))], check=True, stdout=subprocess.PIPE, text=True).stdout)
    largest[order] = [max(v) for v in zip(largest[order], r["largest_states"])]
    (a, a_line), (b, b_line) = in_band(f"{TMP}/a", q / 2 ** 34, fs), in_band(f"{TMP}/b", q / 2 ** 34, fs)
    print(f"order {order} DSD{osr} {name:14} segment {segment:6} overlap {overlap:5} lanes {lanes:4} {'zero start' if mode else 'bridges'}: unbroken {a:7.1f} dB, cut {b:7.1f} dB, highest line {a_line:.0f} / {b_line:.0f} dB over the mean | joins {r['joins']}, same state {r['exact']}, none found {r['missing']} | "
          f"processor {r['serial_ns']:.1f} ns, card {r['card_ns']:.2f} ns/sample (input {r['input_ms']:.1f}, trunks {r['trunks_ms']:.1f}, bridges {r['bridges_ms']:.1f}, splice {r['splice_ms']:.1f} ms){' LOOP UNSTABLE' if r['wild'] else ''}", flush=True)
    return a, b, r

if __name__ == "__main__":
    PROGRAM = {o: build(o) for o in (5, 7)}
    s = signals(4 * FS64, N); tone = s["1 kHz, -12 dB"]
    print("weights c, order 7:", loop(7)); print("weights c, order 5:", loop(5))
    print("\n1. How many bridges (4096 samples long)?")
    run(7, 256, "1 kHz, -12 dB", tone, 32768, 4096, 4096, 256, mode=1)
    for lanes in (1, 32, 256, 1024): run(7, 256, "1 kHz, -12 dB", tone, 32768, 4096, 4096, lanes)
    print("\n2. Other signals")
    for name in list(s)[1:]: run(7, 256, name, s[name], 32768, 4096, 4096, 256)
    run(5, 256, "1 kHz, -12 dB", tone, 32768, 4096, 4096, 256)
    print("\n3. Shorter and longer segments")
    for segment, overlap in ((16384, 4096), (65536, 4096), (65536, 16384)): run(7, 256, "1 kHz, -12 dB", tone, segment, 4096, overlap, 256)
    print("\n4. Other rates (always 0.37 s of music)")
    for osr in (64, 128, 1024):
        n = N * osr // 256; run(7, osr, "1 kHz, -12 dB", signals(FS64 * osr // 64, n)["1 kHz, -12 dB"], 32768, 4096, 4096, 256)
    print("\nlargest states seen:", largest)
