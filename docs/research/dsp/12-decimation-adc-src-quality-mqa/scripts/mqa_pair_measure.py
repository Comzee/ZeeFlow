#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Measure what an undecoded MQA file is, against its own DXD master (2L label's public test files, Wayback Machine copies).
arguments: folder, track prefix; needs <prefix>_dxd.s32 and <prefix>_mqa.s32, optionally <prefix>_44k16.s32
(2 channels, 32-bit little-endian raw, made with SoX).

Method: an 8:1 decimator is linear and periodically time-varying, so at output frequency f
   Y(f) = H0 X(f) + H1 conj X(fs-f) + H2 X(fs+f) + H3 conj X(2fs-f) + noise,   fs = 44.1 kHz
Matching windowed frames of both files give one equation per frame; H0..H3 are solved per bin by least squares. The
residual is everything not linearly made from the master (dither, buried data). |H1|/|H0| is the alias gain relative
to the wanted gain at the same output frequency: a filter running at the output rate cannot change it.
H0..H3 are the encoder's frequency response over 0-22, 22-44, 44-66 and 66-88 kHz, so a short FIR at 176.4 kHz fitted to
them (weighted by their errors) is an estimate of its impulse response.
Controls: (a) the DXD decimated here by three (1,2,1)/4 steps plus 16-bit TPDF noise, (b) the label's own 44.1k/16 file.
Also: scan of the L xor R bit-streams for the 36-bit MQA sync word 0xbe0498c88. Computed here."""
import sys
import numpy as np

D = sys.argv[1].rstrip("/") + "/"
T = sys.argv[2]
N, R, K = 1024, 8, 4
fs = 44100.0


def raw(name):
    return np.memmap(D + name, dtype="<i4", mode="r").reshape(-1, 2)


X = raw(T + "_dxd.s32")
win = np.hanning(N + 1)[:N] ** 2
winx = np.interp(np.arange(N * R) / R, np.arange(N + 1), np.append(win, 0.0))


def delay(y):
    """lag in DXD samples: y[n] ~ x[8n + d]"""
    n0, L = 400000, 2 ** 17
    x = X[(n0 - 4096) * R:(n0 + L + 4096) * R, 0].astype(np.float64)
    c = np.cumsum(np.insert(x, 0, 0.0))
    b = (c[R:] - c[:-R]) / R                         # 8-point mean, starts at each DXD sample
    ys = y[n0:n0 + L, 0].astype(np.float64)
    ys = np.diff(ys)
    best = None
    for ph in range(R):
        bb = np.diff(b[ph::R])
        n = 2 ** 18
        cc = np.fft.irfft(np.fft.rfft(bb, n) * np.conj(np.fft.rfft(ys, n)), n)[:8192]
        i = int(np.argmax(np.abs(cc)))
        if best is None or abs(cc[i]) > abs(best[0]):
            best = (cc[i], (i - 4096) * R + ph + (R - 1) // 2)
    return best[1]


def accumulate(y, d, step=1):
    H = N // 2
    G = np.zeros((H, K, K), complex)
    P = np.zeros((H, K), complex)
    Yp = np.zeros(H)
    cnt = 0
    b = np.arange(1, H)
    n = min(len(y), len(X) // R)
    starts = np.arange(4096, n - N - 4096, H)[::step]
    for ch in (0, 1):
        for s0 in range(0, len(starts), 64):
            st = starts[s0:s0 + 64]
            fy = np.stack([y[s:s + N, ch] for s in st]) / 2.0 ** 31
            fx = np.stack([X[s * R + d:(s + N) * R + d, ch] for s in st]) / 2.0 ** 31
            FY = np.fft.rfft(fy * win, axis=1)[:, :H] / win.sum()
            FX = np.fft.rfft(fx * winx, axis=1) / winx.sum()
            Q = np.zeros((len(st), H, K), complex)
            Q[:, 1:, 0] = FX[:, b]
            Q[:, 1:, 1] = np.conj(FX[:, N - b])
            Q[:, 1:, 2] = FX[:, N + b]
            Q[:, 1:, 3] = np.conj(FX[:, 2 * N - b])
            G += np.einsum("fbi,fbj->bij", Q.conj(), Q)
            P += np.einsum("fbi,fb->bi", Q.conj(), FY)
            Yp += (np.abs(FY) ** 2).sum(0)
            cnt += len(st)
    h = np.zeros((H, K), complex)
    se = np.zeros((H, K))
    res = np.zeros(H)
    for i in range(1, H):
        Gi = np.linalg.inv(G[i])
        h[i] = Gi @ P[i]
        res[i] = max((Yp[i] - np.real(np.vdot(P[i], h[i]))) / cnt, 1e-30)
        se[i] = np.sqrt(np.real(np.diag(Gi)) * res[i])   # overlapped frames: true error up to ~1.4x larger
    return G, h, se, res, cnt


def analyse(y, name):
    d0 = delay(y)
    f = np.arange(N // 2) * fs / N
    lf = (f > 300) & (f < 8000)
    tries = [(accumulate(y, d0 + e, 8)[3][lf].sum(), d0 + e) for e in range(-4, 5)]
    d = min(tries)[1]                                    # window alignment: least residual in 0.3-8 kHz
    G, h, se, res, cnt = accumulate(y, d)
    ref = np.sqrt(np.mean(np.abs(h[(f > 800) & (f < 3000), 0]) ** 2))
    enbw = (win ** 2).sum() / win.sum() ** 2             # noise power per bin of a unit-variance white noise
    psd = lambda q: 10 * np.log10(q / enbw / (fs / 2) + 1e-30)
    print(f"\n{name}: delay {d} DXD samples, {cnt} frames, gain at 0.8-3 kHz {20*np.log10(ref):+.2f} dB")
    print("  f kHz |  H0 dB | from fs-f: H1/H0 dB (std err) | from fs+f: H2/H0 (err) | from 2fs-f: H3/H0 (err) | "
          "PSD dBFS/Hz: wanted, folded, residual")
    for fk in (1, 3, 5, 7, 9, 10, 12, 14, 15, 16, 17, 18, 19, 20, 20.5, 21, 21.5, 21.9):
        m = np.abs(f - fk * 1e3) <= 130.0
        a0 = np.sqrt(np.mean(np.abs(h[m, 0]) ** 2))
        out = []
        for k in (1, 2, 3):
            w = 1 / se[m, k] ** 2
            r = np.sum(w * h[m, k] / h[m, 0]) / w.sum()
            e = 1 / np.sqrt(w.sum()) / a0
            out.append(f"{20*np.log10(abs(r)+1e-12):7.1f} ({20*np.log10(e+1e-12):6.1f})")
        want = np.mean(np.abs(h[m, 0]) ** 2 * np.real(G[m, 0, 0])) / cnt
        fold = np.mean(np.abs(h[m, 1]) ** 2 * np.real(G[m, 1, 1])) / cnt
        print(f"  {fk:5.1f} | {20*np.log10(a0/ref):6.2f} | {out[0]} | {out[1]} | {out[2]} | "
              f"{psd(want):7.1f} {psd(fold):7.1f} {psd(np.mean(res[m])):7.1f}")
    print(f"  residual, total 40 Hz-22 kHz: {10*np.log10(res[f > 40].sum()/enbw/(N/2)):.1f} dBFS (re 1.0; sine = -3)")
    print("  folded/wanted power by band:", ", ".join(
        f"{a:g}-{b:g}k {10*np.log10(np.sum(np.abs(h[m,1])**2*np.real(G[m,1,1]))/np.sum(np.abs(h[m,0])**2*np.real(G[m,0,0]))):.1f}"
        for a, b in ((8, 14), (14, 18), (18, 20), (20, 22.05)) for m in [(f >= a*1e3) & (f < b*1e3)]))
    # impulse response on the 176.4 kHz grid (its band, 0-88.2 kHz, is what H0..H3 cover): Y(f) coefficient for master frequency u is A(u) = sum a[n] exp(+j w u n)
    F8 = fs * R
    n = np.arange(-32, 33, 2)
    use = np.arange(8, N // 2)
    U = np.concatenate([f[use], fs - f[use], fs + f[use], 2 * fs - f[use]])
    V = np.concatenate([h[use, 0], np.conj(h[use, 1]), h[use, 2], np.conj(h[use, 3])])
    E = np.concatenate([se[use, k] for k in range(4)])
    E = np.maximum(E, 1e-3)
    M = np.exp(2j * np.pi * np.outer(U / F8, n)) / E[:, None]
    MM = np.vstack([M.real, M.imag])
    VV = np.concatenate([(V / E).real, (V / E).imag])
    a = np.linalg.solve(MM.T @ MM + 1e-6 * np.trace(MM.T @ MM) / len(n) * np.eye(len(n)), MM.T @ VV)
    fit = np.exp(2j * np.pi * np.outer(U / F8, n)) @ a
    chi = np.sqrt(np.mean(np.abs((fit - V) / E) ** 2))
    print(f"  fitted impulse response on the 176.4 kHz grid (weight of master sample 8m + {d} + n, band-limited to "
          f"88.2 kHz; n > 0 is later input); misfit {chi:.2f} error bars")
    pk = np.abs(a).max()
    print("   ", " ".join(f"{int(k)}:{v:+.3f}" for k, v in zip(n, a) if abs(v) > 0.01 * pk))
    c = np.cumsum(np.abs(a[::-1])) / np.abs(a).sum()
    print(f"    1-95 % rise of the cumulative |h| (the patent's measure): "
          f"{(np.searchsorted(c, .95) - np.searchsorted(c, .01)) / R:.2f} periods of 44.1 kHz")
    print("    response dB at 0,5,10,15,20,22.05,24.1,26.1,28.1,30.1,34.1,39.1,44.1 kHz:", " ".join(
        f"{20*np.log10(abs(np.exp(2j*np.pi*u*1e3/F8*n) @ a)/ref+1e-9):.1f}"
        for u in (0, 5, 10, 15, 20, 22.05, 24.1, 26.1, 28.1, 30.1, 34.1, 39.1, 44.1)))


def sync(y, bits, name):
    v = (np.asarray(y) >> (32 - bits))
    z = (v[:, 0] ^ v[:, 1])
    W = 0xbe0498c88
    print(f"\nsync scan {name}:", end=" ")
    any_ = False
    for pos in range(bits):
        b = ((z >> pos) & 1).astype(np.int64)
        n = len(b) - 36
        acc = np.zeros(n, np.int64)
        for j in range(36):
            acc = (acc << 1) | b[j:j + n]
        hit = np.flatnonzero(acc == W)
        if len(hit):
            any_ = True
            gaps = np.unique(np.diff(hit), return_counts=True)
            print(f"bit {pos}: {len(hit)} hits, first at sample {hit[0]} ({hit[0]/fs*1000:.1f} ms), spacings "
                  f"{dict(zip(gaps[0][:6].tolist(), gaps[1][:6].tolist()))}", end="; ")
            # plain header fields after the magic, least significant bit first [rullgard-mqa, mqa.rst "datasync"]
            seen = {}
            for h0 in hit:
                p, vals = int(h0) + 36, []
                for w in (1, 1, 5, 5, 5, 2, 2, 4, 4, 4, 7):
                    vals.append(int(sum(int(b[p + j]) << j for j in range(w))))
                    p += w
                k = tuple(vals[2:5] + vals[6:7] + vals[9:10])
                seen[k] = seen.get(k, 0) + 1
            print("\n  (orig_rate code, src_rate code, render_filter, render_bitdepth code, auth_level): count", seen, end=" ")
    print("" if any_ else "no hit")


import os
mqa = raw(T + "_mqa.s32")
cd = raw(T + "_44k16.s32") if os.path.exists(D + T + "_44k16.s32") else None
sync(mqa, 24, "MQA file")
if cd is not None:
    sync(cd, 16, "44.1k/16 file")
    rng = np.random.default_rng(1)
    sim = np.zeros((len(X) // R, 2))
    for ch in (0, 1):
        v = X[:, ch].astype(np.float64)
        for _ in range(3):
            v = (0.5 * v[1:-1] + 0.25 * v[:-2] + 0.25 * v[2:])[::2]
        n = min(len(v), len(sim))
        sim[:n, ch] = v[:n]
    sim += (rng.random(sim.shape) - rng.random(sim.shape)) * 65536.0
    c2 = lambda u, q: np.cos(np.pi * u / q) ** 2
    A = lambda u: c2(u, 88.2) * c2(u, 176.4) * c2(u, 352.8)
    print("\ncontrol (a) expected H1/H0 at 5/10/15/18/20/21 kHz:", " ".join(
        f"{20*np.log10(A(44.1-u)/A(u)):.1f}" for u in (5, 10, 15, 18, 20, 21)))
    analyse(sim, "control (a): three (1,2,1)/4 steps + 16-bit TPDF")
    del sim
    analyse(cd, "control (b): the label's 44.1 kHz / 16-bit file")
analyse(mqa, "undecoded MQA, 44.1 kHz / 24-bit container")
