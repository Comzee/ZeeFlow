#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Headroom an interpolation filter needs: worst case (per-phase L1 norm, input |x| <= 1) and typical (hot-master model
and optional real excerpts), for linear- against minimum-phase versions of the same magnitude.
Filters (16x from 44.1k): the right-sized Kaiser of dsp-02 C1
(pass 21,017 Hz, stop 22,050 Hz, beta 28) and a 20.0 -> 22.05 kHz Kaiser 180 dB, each also made minimum phase by the
cepstral method (FFT 2^22 >= 256 N, dsp-04's rule). Usage: python3 filter_headroom.py [excerpt.f32 ...]
(excerpts: raw float32 mono at 44.1k)."""
import sys, os
import numpy as np
from scipy import signal

R = 16
FS = 44100.0 * R


def pr(*a):
    print(*a, flush=True)


def phase_l1(h):
    """Per-phase gain sums and L1 norms of a 16x interpolator normalised to unity passband gain."""
    h = h / (h.sum() / R)
    N = len(h)
    pad = (-N) % R
    hp = np.concatenate([h, np.zeros(pad)]).reshape(-1, R)  # column p holds taps p, p+R, ...
    return hp.sum(axis=0), np.abs(hp).sum(axis=0)


def kaiser_lp(fp, fsb, beta, D):
    N = int(np.ceil(D * FS / (fsb - fp))) | 1
    n = np.arange(N) - (N - 1) / 2
    fc = (fp + fsb) / 2
    return np.sinc(2 * fc / FS * n) * np.kaiser(N, beta)


def minphase(h, nfft=1 << 22):
    H = np.abs(np.fft.fft(h, nfft))
    c = np.fft.ifft(np.log(np.maximum(H, 1e-300))).real
    w = np.zeros(nfft); w[0] = 1; w[1:nfft // 2] = 2; w[nfft // 2] = 1
    hm = np.fft.ifft(np.exp(np.fft.fft(c * w))).real
    return hm[: len(h)]


def upsample(x, h):
    z = np.zeros(len(x) * R)
    z[::R] = x
    return signal.oaconvolve(z, h / (h.sum() / R))


def db(v):
    return 20 * np.log10(v)


if __name__ == "__main__":
    filt = {}
    pr("== worst case: max over phases of the L1 norm (input |x|<=1); DC gain spread over phases ==")
    for name, fp, fsb, beta, D in (("Kaiser 21017-22050 b28 (dsp-02 C1)", 21017., 22050., 28.0, 17.87),
                                   ("Kaiser 20000-22050 180 dB", 20000., 22050., 0.1102 * (180 - 8.7), (180 - 7.95) / 14.36)):
        h = kaiser_lp(fp, fsb, beta, D)
        hm = minphase(h)
        for tag, hh in (("linear", h), ("minimum", hm)):
            g, l1 = phase_l1(hh)
            pr(f"{name} [{tag}] N={len(hh)}: worst L1 {l1.max():.4f} ({db(l1.max()):+.2f} dB); "
               f"step overshoot {db(np.max(np.cumsum(hh/(hh.sum()))) ):+.3f} dB")
            filt[(name, tag)] = hh
    pr("== hot-master model: 20 kHz band-limited Gaussian noise, RMS before clip, hard clip at 1.0, 10 s ==")
    rng = np.random.default_rng(1)
    bl = signal.firwin(2001, 20000, fs=44100.0, window=("kaiser", 12))
    for rms_db in (-14, -12, -10, -8):
        x = signal.oaconvolve(rng.standard_normal(441000 + 2000), bl, mode="valid")[:441000]
        x *= 10 ** (rms_db / 20) / np.std(x)
        xc = np.clip(x, -1, 1)
        row = [f"RMS {rms_db} dBFS, clipped {np.mean(np.abs(x) > 1)*100:.2f} %:"]
        for key, hh in filt.items():
            if key[0].startswith("Kaiser 21017"):
                y = upsample(xc, hh)
                row.append(f"{key[1]} {db(np.max(np.abs(y))):+.2f} dB")
        y = upsample(x * 10 ** (-0 / 20) / max(1, np.max(np.abs(x))), filt[("Kaiser 21017-22050 b28 (dsp-02 C1)", "linear")])
        row.append(f"| unclipped scaled to 0 dBFS sample peak, linear: {db(np.max(np.abs(y))):+.2f} dB")
        pr(" ".join(row))
    for f in sys.argv[1:]:
        x = np.fromfile(f, dtype=np.float32).astype(np.float64)
        sp = np.max(np.abs(x))
        row = [f"{os.path.basename(f)} (sample peak {db(sp):+.2f}):"]
        Bk, G = 441000, 20000
        for key, hh in filt.items():
            m = 0.0
            for s0 in range(0, len(x), Bk):
                if np.max(np.abs(x[s0:s0 + Bk])) < sp * 10 ** (-1.5 / 20):
                    continue
                a = max(0, s0 - G); b = min(len(x), s0 + Bk + G)
                m = max(m, np.max(np.abs(upsample(x[a:b], hh))))
            row.append(f"{key[0][:12]} {key[1]} {db(m):+.2f}")
        pr(" ".join(row))
