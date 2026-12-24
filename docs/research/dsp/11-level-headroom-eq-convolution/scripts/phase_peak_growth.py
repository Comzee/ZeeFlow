#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How much a change of PHASE (magnitude kept, or gain-compensated EQ) raises the true peak of real masters.
Input: the scan TSV (paths stay out of the output). Takes every k-th 44.1k/16 track (deterministic), its loudest 12 s
(100 ms fades), and compares the ideal true peak (8x periodic interpolation) of that excerpt with the peak after:
  A  minimum-phase low-pass, 20.0 -> 22.05 kHz Kaiser 180 dB (the magnitude kept)
  B  minimum-phase low-pass, 21.017 -> 22.05 kHz, Kaiser beta 28
  C  half-way ("intermediate") phase of B: half the minimum-phase excess phase
  D  Linkwitz-Riley 4th-order crossover sum at 80 Hz (all-pass: bass management)
  E  first-order high-pass at 5 Hz (AC coupling or a DC blocker)
  F  headphone-like EQ, minimum phase: +6 dB low shelf 105 Hz (Q 0.7), -4 dB bell 3 kHz Q 2; growth over the ideal peak
     and margin left under the bound "ideal peak + max|H|"
  G  the same EQ magnitude in linear phase
Linear phase low-pass is A's control. Usage: phase_peak_growth.py <scan.tsv> [n_tracks=100] [budget_s=420]"""
import sys, subprocess, time
import numpy as np
from scipy import signal

FS, L, SEC = 44100, 8, 12
N = 1 << 20  # periodic block: 23.8 s, holds the 12 s excerpt plus long zero guards
f = np.fft.rfftfreq(N, 1 / FS)


def db(v):
    return 20 * np.log10(v)


def kaiser_fir(fp, fs_, beta, D):
    M = int(np.ceil(D * FS * L / (fs_ - fp))) | 1
    n = np.arange(M) - (M - 1) / 2
    h = np.sinc((fp + fs_) / (FS * L) * n) * np.kaiser(M, beta)
    return h / h.sum()


def zero_and_min(h):
    """Zero-phase magnitude and minimum-phase response of a FIR designed at 8x, on the bins 0..FS/2 of the N grid."""
    nf = 1 << 21
    H = np.abs(np.fft.fft(h, nf))
    c = np.fft.ifft(np.log(np.maximum(H, 1e-12))).real
    w = np.zeros(nf); w[0] = 1; w[1:nf // 2] = 2; w[nf // 2] = 1
    Hm = np.fft.fft(c * w)  # log-magnitude + j phase
    g = np.fft.rfftfreq(nf, 1 / (FS * L)); k = len(g)
    ph = np.interp(f, g, Hm.imag[:k]); mg = np.interp(f, g, H[:k])
    return mg, ph


def biq(b, a):
    s = 2j * np.pi * f
    return np.polyval(b, s) / np.polyval(a, s)


def shelf_lo(f0, Q, g):
    A = 10 ** (g / 40); w = 2 * np.pi * f0
    return biq([A, A * np.sqrt(A) / Q * w, A * A * w * w], [A, np.sqrt(A) / Q * w, w * w])


def bell(f0, Q, g):
    A = 10 ** (g / 40); w = 2 * np.pi * f0
    return biq([1, w * A / Q, w * w], [1, w / (A * Q), w * w])


def peak8(X):
    Y = np.zeros(N * L // 2 + 1, dtype=complex); Y[: len(X)] = X; Y[len(X) - 1] *= 0.5
    return float(np.max(np.abs(np.fft.irfft(Y, N * L)))) * L


def excerpt(path):
    p = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-map", "0:a:0", "-t", "900", "-f", "s16le", "-"],
                       stdout=subprocess.PIPE)
    x = np.frombuffer(p.stdout, dtype="<i2").reshape(-1, 2)
    n = SEC * FS
    if len(x) < n:
        return None
    e = np.add.reduceat((x.astype(np.float32) ** 2).sum(axis=1), np.arange(0, len(x) - len(x) % FS, FS))
    s = np.convolve(e, np.ones(SEC), "valid") if len(e) >= SEC else np.zeros(1)
    i = int(np.argmax(s)) * FS
    y = x[i:i + n].T.astype(np.float64) / 32768
    k = FS // 10  # 100 ms raised-cosine fades, so that the cut itself makes no low-frequency transient
    w = 0.5 - 0.5 * np.cos(np.pi * (np.arange(k) + 0.5) / k)
    y[:, :k] *= w; y[:, -k:] *= w[::-1]
    return y


if __name__ == "__main__":
    rows = []
    with open(sys.argv[1]) as fh:
        next(fh)
        for l in fh:
            v = l.rstrip("\n").split("\t")
            if v[1] == "44100" and v[2] == "16" and v[3] == "2" and v[10] not in ("nan", "skip") and float(v[4]) < 900:
                rows.append((v[0], float(v[10])))
    rows.sort()
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 100
    budget = float(sys.argv[3]) if len(sys.argv) > 3 else 420
    rows = rows[:: max(1, len(rows) // n)]
    mA, pA = zero_and_min(kaiser_fir(20000., 22050., 0.1102 * 171.3, 172.05 / 14.36))
    mB, pB = zero_and_min(kaiser_fir(21017., 22050., 28.0, 17.87))
    s = 2j * np.pi * f; w = 2 * np.pi * 80; q = np.sqrt(2)
    lr = ((w * w) ** 2 + s ** 4) / (s * s + q * w * s + w * w) ** 2
    hp = np.where(f > 0, s / (s + 2 * np.pi * 5), 0)
    eq = shelf_lo(105., 0.7, 6.0) * bell(3000., 2.0, -4.0)
    gmax = float(np.max(np.abs(eq[f < 20000])))
    H = {"control: linear low-pass A": mA + 0j, "A min phase 20.0-22.05k": mA * np.exp(1j * pA),
         "B min phase 21.0-22.05k": mB * np.exp(1j * pB), "C half min phase of B": mB * np.exp(0.5j * pB),
         "D LR4 80 Hz sum (all-pass)": lr, "E 1st-order high-pass 5 Hz": hp, "F EQ, minimum phase": eq,
         "G EQ, linear phase": np.abs(eq) + 0j}
    t0 = time.time(); out = {k: [] for k in H}; ref = []; cl = []
    for path, _ in rows:
        if time.time() - t0 > budget:
            break
        x = excerpt(path)
        if x is None or np.max(np.abs(x)) < 0.25:
            continue
        r = 0.0; m = dict.fromkeys(H, 0.0)
        for c in range(2):
            z = np.zeros(N); z[N // 4: N // 4 + x.shape[1]] = x[c]
            X = np.fft.rfft(z); r = max(r, peak8(X))
            for k, h in H.items():
                m[k] = max(m[k], peak8(X * h))
        ref.append(db(r)); cl.append(db(r / np.sqrt(np.mean(x ** 2))))
        for k in H:
            out[k].append(db(m[k]) - db(r))
    ref = np.array(ref); cl = np.array(cl)
    print(f"{len(ref)} tracks, loudest {SEC} s each; ideal TP of the excerpts: median {np.median(ref):+.2f}, max {ref.max():+.2f} "
          f"dBFS; excerpt crest (TP/RMS) median {np.median(cl):.1f} dB")
    print(f"EQ F/G: max gain {db(gmax):+.2f} dB")
    lo = cl <= np.percentile(cl, 33); hi = cl >= np.percentile(cl, 67)
    print("peak after the stage minus ideal peak before it, dB (loud = lowest third of crest, dynamic = highest third)")
    for k, v in out.items():
        v = np.array(v); p = lambda t: np.percentile(v, t)
        print(f"  {k:28s} median {np.median(v):+.2f}  p10 {p(10):+.2f}  p90 {p(90):+.2f}  p99 {p(99):+.2f}  max {v.max():+.2f}  "
              f"min {v.min():+.2f} | loud median {np.median(v[lo]):+.2f}, dynamic median {np.median(v[hi]):+.2f}")
    e = np.array(out["F EQ, minimum phase"]); g = np.array(out["G EQ, linear phase"])
    print(f"  EQ peaks above 'ideal peak + max|H|': minimum phase {100*np.mean(e > db(gmax)):.0f} % of tracks "
          f"(worst {e.max()-db(gmax):+.2f} dB), linear phase {100*np.mean(g > db(gmax)):.0f} % (worst {g.max()-db(gmax):+.2f} dB)")
    for name in ("A", "B"):
        k = "A min phase 20.0-22.05k" if name == "A" else "B min phase 21.0-22.05k"
        print(f"  {name}: guard set from the IDEAL peak; tracks still over, by margin: " + ", ".join(
            f"{mar} dB {100*np.mean(np.array(out[k]) > mar):.0f} %" for mar in (0.1, 1, 2, 3, 4)))
