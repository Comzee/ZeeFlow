#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Two questions limiting-and-clipping.md left open or contradicted itself on.
 1. The two-rate limiter: detect on the 705.6k (here 352.8k, x8) output, apply the gain at 44.1k before the upsampler. Is the
    output at or under the threshold? Theory: up(g x) = g_c * up(x) wherever g x stays inside the filter's flat passband (then
    the gain only has to be band-limited); the error is what g's sidebands push across the band edge. Printed: peak over the
    threshold after the second pass of the upsampler, by window length, for a master band-limited to 20 kHz and for one clipped
    at 44.1k (content to 22.05 kHz); and after a second detect-and-correct pass.
 2. Limiter against clip on REAL over masters (the doc had clipped noise only): in-band (20 Hz-20 kHz) error of the exact
    output-rate limiter (1 and 5 ms windows, and 1 ms with a 50 ms release) and of a hard and a soft clip, level-matched, over the
    loudest 10 s of random tracks whose ideal true peak is above 0 dBFS. Aggregates only.
Usage: exam_limiter.py <scan.tsv> <n_tracks>"""
import subprocess, sys
import numpy as np
from scipy import signal
from scipy.ndimage import minimum_filter1d
sys.dont_write_bytecode = True
R, FS = 8, 44100.0
THR = 10 ** (-0.01 / 20)
db = lambda v: 20 * np.log10(np.maximum(v, 1e-300))


def kaiser(fp, fsb, A=150.0):
    n = int(np.ceil((A - 7.95) / 14.36 * FS * R / (fsb - fp))) | 1
    k = np.arange(n) - (n - 1) / 2; h = np.sinc((fp + fsb) / FS / R * k) * np.kaiser(n, 0.1102 * (A - 8.7)); return h / h.sum() * R


H = kaiser(20000., 22050.)


def up(x):
    z = np.zeros(len(x) * R); z[::R] = x
    return signal.oaconvolve(z, H, mode="same")


def gain(y, win_ms, rel_ms=0.0):
    """Exact zero-latency-aligned limiter gain: centred minimum over W, then two boxes of h, W = 2h - 1."""
    h = max(1, int(round(win_ms * 1e-3 * FS * R / 2))); W = 2 * h - 1
    m = minimum_filter1d(np.minimum(1.0, THR / np.maximum(np.abs(y), 1e-30)), W, mode="nearest")
    if rel_ms:  # instant attack, one-pole release in dB-linear gain, before the smoother: only ever lower than m
        a = np.exp(-1 / (rel_ms * 1e-3 * FS * R)); dec = 8; k = len(m) // dec
        mm = m[:k * dec].reshape(k, dec).min(1); s = 1.0; o = np.empty(k); aa = a ** dec
        for i, v in enumerate(mm):
            s = v if v < s else v + (s - v) * aa if v + (s - v) * aa < 1 else v
            o[i] = s
        r = np.repeat(o, dec); r = np.append(r, np.full(len(m) - len(r), r[-1])); m = minimum_filter1d(np.minimum(m, r), 2 * dec + 1)
    c = np.cumsum(np.concatenate([np.full(h, m[0]), m, np.full(h, m[-1])]))
    b = (c[h:] - c[:-h]) / h                      # trailing box; second box makes the pair symmetric over W
    c2 = np.cumsum(np.concatenate([[0.0], b])); s = (c2[h:] - c2[:-h]) / h
    return s[:len(m)] if len(s) >= len(m) else np.pad(s, (0, len(m) - len(s)), mode="edge")


def align(y, win_ms):
    g = gain(y, win_ms); best = None
    for d in range(-3, 4):
        p = np.max(np.abs(y[100:-100] * np.roll(g, d)[100:-100]))
        best = min(best, (p, d)) if best else (p, d)
    return best


def err(y, ref):
    """In-band error after the best constant gain, dB re signal."""
    n = len(y); w = np.hanning(n); Y, B = np.fft.rfft(y * w), np.fft.rfft(ref * w); f = np.fft.rfftfreq(n, 1 / FS / R)
    s = (f >= 20) & (f <= 20000); Y, B = Y[s], B[s]; g = np.vdot(B, Y).real / np.vdot(B, B).real
    return db(np.linalg.norm(Y - g * B) / np.linalg.norm(g * B))


def soft(x, t=10 ** (-1 / 20)):
    a = np.abs(x); return np.sign(x) * np.where(a <= t, a, t + (1 - t) * np.tanh((a - t) / (1 - t)))


if __name__ == "__main__":
    rng = np.random.default_rng(3); n = int(4 * FS)
    bl = signal.firwin(2001, 19500, fs=FS, window=("kaiser", 12))
    x = signal.oaconvolve(rng.standard_normal(n + 2000), bl, mode="valid")[:n]; x *= 10 ** (-10 / 20) / x.std(); hot = np.clip(x, -1, 1)
    hot20 = signal.oaconvolve(hot, signal.firwin(2001, 19000, fs=FS, window=("kaiser", 12)), mode="same")
    print("offset check (0 = the minimum window and the smoother are aligned):", align(up(hot), 1.0)[1])
    print("1. two-rate limiter: peak above the threshold at the output, dB (one-rate limiter first)")
    for name, s in (("clipped at 44.1k, content to 22.05 kHz", hot), ("the same, low-passed to 19-20 kHz", hot20)):
        y = up(s); print(f"  {name}: before {db(np.max(np.abs(y)) / THR):+.2f} dB")
        for w in (0.25, 0.5, 1, 2, 5):
            g = gain(y, w); one = db(np.max(np.abs(g * y)) / THR); s1 = s * g[::R][:len(s)]; y1 = up(s1); two = db(np.max(np.abs(y1)) / THR)
            g2 = gain(y1, w); y2 = up(s1 * g2[::R][:len(s)]); three = db(np.max(np.abs(y2)) / THR)
            print(f"   window {w:>4} ms: one rate {one:+.4f}; two rates {two:+.4f} ({100*np.mean(np.abs(y1)>THR*1.00001):.4f} % of samples); after a second pass {three:+.4f}; "
                  f"in-band error {err(g*y, y):.1f} / {err(y1, y):.1f} dB", flush=True)
    print("2. real masters over 0 dBFS true peak")
    rows = [l.rstrip("\n").split("\t") for l in open(sys.argv[1])][1:]
    rows = [r for r in rows if r[1] == "44100" and r[3] == "2" and r[10] not in ("nan", "skip") and float(r[10]) > 0.1 and float(r[4]) < 900]
    rng = np.random.default_rng(41); rng.shuffle(rows); out = []
    for r in rows[:int(sys.argv[2])]:
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", r[0], "-f", "f32le", "-ac", "2", "-"], capture_output=True).stdout
        a = np.frombuffer(raw, dtype=np.float32).reshape(-1, 2)
        L = int(10 * FS)
        if len(a) < L + 4410:
            continue
        c = np.concatenate([[0.0], np.cumsum((a.astype(float) ** 2).sum(1))]); k = int(np.argmax(c[L::4410] - c[:-L:4410][:len(c[L::4410])])) * 4410
        Y = [up(a[k:k + L, j].astype(float)) for j in (0, 1)]; ev = np.maximum(np.abs(Y[0]), np.abs(Y[1])); tp = db(ev.max())
        if tp < 0.05:
            continue
        ref = np.concatenate(Y); row = [tp, 100 * np.mean(ev > THR)]
        for w, rel in ((1, 0), (5, 0), (1, 50)):
            g = gain(ev, w, rel); assert np.max(g * ev) <= THR * (1 + 1e-9), db(np.max(g * ev) / THR)
            row += [err(np.concatenate([g * Y[0], g * Y[1]]), ref), 100 * np.mean(g < 0.9999)]
        row += [err(np.clip(ref, -THR, THR), ref), err(soft(ref), ref)]; out.append(row)
    o = np.array(out); names = ["excerpt true peak dB", "samples over %", "lim 1 ms err", "duty %", "lim 5 ms err", "duty %", "lim 1 ms + 50 ms release err", "duty %",
                                "hard clip err", "soft clip err"]
    print(f"  {len(o)} excerpts")
    for i, nme in enumerate(names):
        print(f"  {nme:30s} median {np.median(o[:, i]):8.3f}  p10 {np.percentile(o[:, i], 10):8.3f}  p90 {np.percentile(o[:, i], 90):8.3f}  max {o[:, i].max():8.3f}")
    print(f"  hard clip has less in-band error than the 1 ms limiter in {100*np.mean(o[:, 8] < o[:, 2]):.0f} %, than the released one in {100*np.mean(o[:, 8] < o[:, 6]):.0f} % of excerpts")
