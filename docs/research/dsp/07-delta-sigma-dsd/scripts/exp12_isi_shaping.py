# SPDX-License-Identifier: MIT
"""exp12_isi_shaping.py - can a 1-bit stream be made immune (in band) to a DAC's rise/fall asymmetry? (computed here)

DAC model (Risbo's ISI model, as in Magrath's thesis App. E and TI patent US 8,144,043): every low-to-high transition
adds an error pulse of area delta (asymmetric rise/fall; the symmetric part is a linear filter and is ignored):
    analog[n] = y[n] + delta * LH[n],  LH[n] = 1 if y[n] = +1 and y[n-1] = -1 else 0.
delta = 1e-3 of a full step unless stated.

Streams compared, all for a 1 kHz sine at A = 0.5 (0 dB SACD):
  (a) a plain 7th-order 1-bit loop (Butterworth poles, corner 200 kHz at DSD256 / 400 kHz at DSD1024,
      Legendre zeros), the baseline of own-modulator-path.md;
  (b) the pseudo-multi-bit stream of exp10 (9-level stage 1 at fs/8, moment-shaped placement q, q2);
  (c) (b) plus transition shaping: each word's L->H count (the boundary with the previous word included) minus a
      constant target is noise-shaped at the word rate by error feedback with NTF (1 - z^-1)^r, as the TI patent's
      ISI loops do per unit element; the candidate cost is |e1| + a*|e3| (+ a small weight on the 2nd moment).
  (d) (c) plus first-moment shaping of the L->H pulses inside each word (their positions about the word centre,
      NTF (1 - z^-1)^r4, weight a4): run with argument "d" (DSD256 only).
Reported: SNR and THD of the ideal stream and of the ISI-corrupted stream (20 Hz - 20 kHz).
"""
import sys
import itertools
import numpy as np
from sdmlib import *

B = 20000.0
K = 8
pats = {k: np.array([[1.0 if i in c else -1.0 for i in range(K)] for c in itertools.combinations(range(K), k)])
        for k in range(K + 1)}
pos = np.arange(K) - (K - 1) / 2.0


def lh_count(P, prev_last):
    """L->H transitions in each candidate word, the boundary with the previous word's last bit included."""
    first = (P[:, 0] > 0) & (prev_last < 0)
    inner = ((P[:, 1:] > 0) & (P[:, :-1] < 0)).sum(1)
    return first + inner


def lh_moment(P, prev_last):
    t = np.zeros_like(P)
    t[:, 0] = (P[:, 0] > 0) & (prev_last < 0)
    t[:, 1:] = (P[:, 1:] > 0) & (P[:, :-1] < 0)
    return t @ pos


def placed(levels, q, q2, r=0, a=0.0, tau=2.0, r4=0, a4=0.0):
    c = -np.poly(np.ones(q))[1:]
    c2 = -np.poly(np.ones(q2))[1:] if q2 else np.zeros(0)
    c3 = -np.poly(np.ones(r))[1:] if r else np.zeros(0)
    k_of = np.rint((levels + 1.0) * K / 2.0).astype(int)
    eps = np.zeros(q); eps2 = np.zeros(max(q2, 1)); eps3 = np.zeros(max(r, 1)); eps4 = np.zeros(max(r4, 1))
    c4 = -np.poly(np.ones(r4))[1:] if r4 else np.zeros(0)
    out = np.empty(len(levels) * K)
    last = -1.0
    for j, (lev, k) in enumerate(zip(levels, k_of)):
        P = pats[k]
        e1 = (P - lev) @ pos + eps @ c
        m2 = (P - lev) @ (pos ** 2 - np.mean(pos ** 2))
        e2 = m2 + (eps2[:q2] @ c2 if q2 else 0.0)
        score = np.abs(e1) + (1e-3 * np.abs(e2) if q2 else 1e-6 * np.abs(m2))
        if r:
            e3 = (lh_count(P, last) - tau) + eps3[:r] @ c3
            score = score + a * np.abs(e3)
        if r4:
            e4 = lh_moment(P, last) + eps4[:r4] @ c4
            score = score + a4 * np.abs(e4)
        b = int(np.argmin(score))
        out[j * K:(j + 1) * K] = P[b]
        last = P[b, -1]
        eps = np.concatenate([[e1[b]], eps[:-1]])
        if q2:
            eps2 = np.concatenate([[e2[b]], eps2[:-1]])
        if r:
            eps3 = np.concatenate([[e3[b]], eps3[:-1]])
        if r4:
            eps4 = np.concatenate([[e4[b]], eps4[:-1]])
        if abs(eps[0]) > 1e3 or (r and abs(eps3[0]) > 1e3):
            return None
    return out


def with_isi(y, delta):
    lh = np.zeros_like(y)
    lh[1:] = ((y[1:] > 0) & (y[:-1] < 0)).astype(float)
    return y + delta * lh


def report(tag, y, fs, f0, delta=1e-3):
    ya = with_isi(y, delta)
    m0 = measure(y, fs, f0); m1 = measure(ya - ya.mean(), fs, f0)   # the constant part (DC) is harmless; the
    # window's main lobe would otherwise spread it over the lowest in-band bins
    print(f"  {tag:44s} ideal SNR {m0['snr']:6.1f} THD {m0['thd_db']:7.1f} | ISI {delta:g}: SNR {m1['snr']:6.1f} "
          f"THD {m1['thd_db']:7.1f} | LH/sample {np.mean((y[1:] > 0) & (y[:-1] < 0)):.3f}", flush=True)


RUNS = (("DSD256", 200e3),) if (len(sys.argv) > 1 and sys.argv[1] == "d") else (("DSD256", 200e3), ("DSD1024", 400e3))
for rate, corner in RUNS:
    fs = DSD[rate]; fw = fs / K
    N = (1 << 20) if rate == "DSD256" else (1 << 22); Nw = N // K
    f0 = round(1000.0 * N / fs) * fs / N
    print(f"== {rate}", flush=True)
    z, p = ntf_butter(7, corner, fs, opt_zero_freqs(7, B))
    u = 0.5 * np.sin(2 * np.pi * f0 * np.arange(N) / fs)
    y, bad, st = run_sdm(to_sos(z, p), u, vlim=1e4)
    if bad < 0:
        report(f"(a) plain 7th order, corner {corner / 1e3:.0f} kHz", y, fs, f0)
    else:
        print("  (a) unstable")
    uw = 0.5 * np.sin(2 * np.pi * f0 * np.arange(Nw) / fw)
    z, p, fc = butter_for_hinf(7, 2.5, fw, opt_zero_freqs(7, B))
    yl, bad, st = run_sdm(to_sos(z, p), uw, nlev=K + 1, vlim=100.0, dith=0.25 * 2.0 / K, tpdf=True)
    q, q2 = (3, 1) if rate == "DSD256" else (3, 2)
    b = placed(yl, q, q2)
    if b is not None:
        report(f"(b) moment shaping q={q} q2={q2}", b, fs, f0)
    if len(sys.argv) > 1 and sys.argv[1] == "d":
        for r4, a4 in ((1, 0.02), (1, 0.1), (1, 0.5), (2, 0.1)):
            b = placed(yl, q, q2, r=1, a=0.05, r4=r4, a4=a4)
            if b is None:
                print(f"  (d) + LH-moment shaping r4={r4} a4={a4}: unstable", flush=True); continue
            report(f"(d) + LH-moment shaping r4={r4} a4={a4}", b, fs, f0)
        continue
    for r, a in ((1, 0.05), (1, 0.2), (2, 0.05), (2, 0.2)):
        b = placed(yl, q, q2, r=r, a=a)
        if b is None:
            print(f"  (c) + transition shaping r={r} a={a}: unstable", flush=True); continue
        report(f"(c) + transition shaping r={r} a={a}", b, fs, f0)
