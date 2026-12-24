# SPDX-License-Identifier: MIT
"""Candidate C3: a right-sized filter (topic 02, computed here).  Kaiser beta 28, passband to 21,017 Hz (the 260-dB
passband edge of a million-tap filter cut at 21,025 Hz), stopband from 22,050 Hz, at 705.6k: length from the law, then verified on a 2^22 grid;
pre-ringing extent; and a 20.0/21.032 kHz variant.  Usage: python3 rightsize.py"""
import numpy as np

FS = 705600.0
for fp, fsb in ((21017.0, 22050.0), (20000.0, 21032.0), (20000.0, 22050.0)):
    D = 17.87
    N = int(np.ceil(D * FS / (fsb - fp))) | 1
    n = np.arange(N) - (N - 1) / 2
    fc = (fp + fsb) / 2
    h = np.sinc(2 * fc / FS * n) * np.kaiser(N, 28.0)
    h /= h.sum()
    NF = 1 << 22
    H = np.abs(np.fft.rfft(h, NF))
    f = np.arange(len(H)) * FS / NF
    pe = np.max(np.abs(H[f <= fp] - 1))
    se = np.max(H[f >= fsb])
    a = np.abs(h[: (N - 1) // 2]) / np.abs(h[(N - 1) // 2])
    rows = []
    for t in (-60, -100, -144, -200):
        idx = np.nonzero(a > 10 ** (t / 20))[0]
        rows.append(((N - 1) // 2 - idx[0]) / FS * 1e3 if len(idx) else 0)
    print(f"pass {fp:.0f} stop {fsb:.0f}: N={N} ({N/16:.0f}/phase), passband err {pe:.2e} ({20*np.log10(pe):.1f} dB),"
          f" stopband max {20*np.log10(se):.1f} dB, half-length {(N-1)/2/FS*1e3:.2f} ms; pre-ringing ms at"
          f" -60/-100/-144/-200 dB: " + " ".join(f"{r:.2f}" for r in rows))
