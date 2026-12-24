#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""kfr_proto.py (computed here): KFR 7's samplerate_converter prototype rebuilt from src/dsp/sample_rate_conversion.cpp
(init by quality) and include/kfr/dsp/sample_rate_conversion.hpp (filter_order, sidelobe_attenuation,
transition_width, window_param), as a x16 interpolator 44.1k -> 705.6k in double. Same yardstick as measure_src.py.
Run: python3 kfr_proto.py
"""
import numpy as np

Q = {"draft": 4, "low": 6, "normal": 8, "high": 10, "perfect": 12}

def beta(att):
    if att > 50: return 0.1102 * (att - 8.7)
    if att >= 21: return 0.5842 * (att - 21) ** 0.4 + 0.07886 * (att - 21)
    return 0.0

def proto(q, L=16, M=1, cutoff=0.5):
    depth = 1 << (q + 1)
    att = (q - 3) * 20.0
    tw = (att - 8) / (depth - 1) / 2.285
    c = (cutoff - tw / (4 * np.pi)) / max(L, M)
    taps = depth * L
    jj = np.arange(taps); half = taps // 2
    x = (jj - half) * c * 2 * np.pi
    s = np.where(x == 0, 1.0, np.sin(x) / np.where(x == 0, 1, x))
    n = jj / (taps - 1)
    w = np.i0(beta(att) * np.sqrt(np.clip(1 - (2 * n - 1) ** 2, 0, None))) / np.i0(beta(att))
    h = s * w
    return h / h.sum() * L, depth, att, tw

def main():
    fs = 705600.0; L = 16
    for name, q in Q.items():
        h, depth, att, tw = proto(q)
        M = 1 << int(np.ceil(np.log2(len(h) * 8)))
        H = np.abs(np.fft.rfft(h, M)) / L; f = np.arange(len(H)) * fs / M
        db = 20 * np.log10(H + 1e-300)
        g = lambda fr: db[int(round(fr / fs * M))]
        f3 = f[np.argmax(db < -3.0103)]
        rip = db[f <= 20000].max() - db[f <= 20000].min()
        worst = lambda lo: db[(f >= lo)].max()
        imgs = np.concatenate([m * 44100 + s * np.arange(0, 20001, 25.0) for m in range(1, 9) for s in (-1, 1)])
        wi = max(g(x) for x in imgs if 0 < x < fs / 2)
        print(f"{name:8s} depth {depth:5d} taps/phase, {len(h):7d} taps, att {att:.0f} dB, transition {tw/(2*np.pi)*44100:7.1f} Hz:"
              f" ripple0-20k {rip:.2e} dB, g20k {g(20000):8.3f}, g21k {g(21000):8.3f}, -3dB {f3:8.0f} Hz,"
              f" g22.05k {g(22050):7.1f}, worst image of 0-20k {wi:7.1f} dB, worst above 22.05k {worst(22100):7.1f}")

if __name__ == "__main__":
    main()
