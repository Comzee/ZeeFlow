#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Dynamic EQ: what moving a band's gain does. Double precision throughout.
A  a 100 Hz bell (Q 1) ramped 0 -> +6 dB in 20 ms on a 100 Hz tone, coefficients updated every N samples; energy above 1 kHz.
B  a steady 50 Hz tone in its own dynamic bell, one-pole detector on |x| or x^2: the 150 Hz product against the time constant.
C  a 13 kHz tone in a dynamic high shelf with fast detectors, at 44.1k and 705.6k: in-band products that are not the tone.
D  time-constant conventions, and the stall of a 32-bit one-pole at 705.6k.
Usage: python3 dyn_eq_modulation.py"""
import math
import numpy as np


def rbj_bell(f0, fs, Q, gdb):
    A = 10 ** (gdb / 40); w = 2 * math.pi * f0 / fs; al = math.sin(w) / (2 * Q); c = math.cos(w); a0 = 1 + al / A
    return (1 + al * A) / a0, -2 * c / a0, (1 - al * A) / a0, -2 * c / a0, (1 - al / A) / a0


def svf_coef(kind, f0, fs, Q, gdb):
    A = 10 ** (gdb / 40); g = math.tan(math.pi * f0 / fs)
    if kind == "bell":
        k = 1 / (Q * A); m = (1.0, k * (A * A - 1), 0.0)
    else:  # high shelf
        g *= math.sqrt(A); k = 1 / Q; m = (A * A, k * (1 - A) * A, 1 - A * A)
    a1 = 1 / (1 + g * (g + k)); return a1, g * a1, g * g * a1, m


def run(struct, kind, x, fs, f0, Q, gains, every):
    """gains: dB per sample (list) or a callable detector(x[n]) -> dB. Coefficients refreshed every `every` samples."""
    y = np.empty(len(x)); s1 = s2 = x1 = x2 = y1 = y2 = 0.0; live = callable(gains)
    for n, v in enumerate(x.tolist()):
        gd = gains(v) if live else gains[n]
        if n % every == 0:
            if struct == "svf": a1, a2, a3, m = svf_coef(kind, f0, fs, Q, gd)
            else: b0, b1, b2, c1, c2 = rbj_bell(f0, fs, Q, gd)
        if struct == "svf":
            v3 = v - s2; v1 = a1 * s1 + a2 * v3; v2 = s2 + a2 * s1 + a3 * v3
            s1 = 2 * v1 - s1; s2 = 2 * v2 - s2; o = m[0] * v + m[1] * v1 + m[2] * v2
        elif struct == "tdf2":
            o = b0 * v + s1; s1 = b1 * v - c1 * o + s2; s2 = b2 * v - c2 * o
        else:  # df1
            o = b0 * v + b1 * x1 + b2 * x2 - c1 * y1 - c2 * y2; x2 = x1; x1 = v; y2 = y1; y1 = o
        y[n] = o
    return y


def spec(y):
    w = np.kaiser(len(y), 20); return np.abs(np.fft.rfft(y * w)) ** 2


def level(P, fs, n, lo, hi):
    f = np.arange(len(P)) * fs / n; return P[(f >= lo) & (f < hi)].sum()


print("A. energy 1-20 kHz relative to the 100 Hz tone, dB (ramp 0 to +6 dB in 20 ms, starting at a crest or at a zero of the tone)")
for fs, ph in ((44100, 0), (705600, 0), (44100, 1)):
    n = int(0.4 * fs); t = np.arange(n) / fs; x = np.cos(2 * np.pi * 100 * (t - 0.2) - ph * np.pi / 2); r = np.clip((t - 0.2) / 0.02, 0, 1)
    ramp = (6 * r).tolist(); smooth = (6 * (0.5 - 0.5 * np.cos(np.pi * r))).tolist(); jump = (6.0 * (t >= 0.2)).tolist()
    for lab, g in (("linear ramp", ramp), ("raised-cosine ramp", smooth), ("one jump", jump)):
        for every in ((1, 32, 512) if fs == 44100 else (1, 16, 512)) if lab != "one jump" else (1,):
            s = f"  fs {fs:6d} {lab:18s} update every {every:3d} ({every/fs*1e3:6.3f} ms):"
            for st in ("svf", "tdf2", "df1"):
                P = spec(run(st, "bell", x, fs, 100, 1.0, g, every)); s += f"  {st} {10*np.log10(level(P, fs, n, 1000, 20000)/level(P, fs, n, 0, 300)):7.1f}"
            print(s + (" (from a zero)" if ph else ""))


def detector(fs, tau, square, slope, thr, tau_rel=None):
    a = 1 - math.exp(-1 / (fs * tau)); b = 1 - math.exp(-1 / (fs * (tau_rel or tau))); st = [10 ** (thr / 20) if not square else 10 ** (thr / 10)]
    def f(v):
        e = v * v if square else abs(v); st[0] += (a if e > st[0] else b) * (e - st[0])
        L = (10 if square else 20) * math.log10(st[0] + 1e-30); return max(-12.0, min(0.0, -slope * (L - thr)))
    return f


print("\nB. steady 50 Hz tone, dynamic bell at 50 Hz Q 1, cut of 0.5 dB per dB over threshold, tone 8 dB over: 150 Hz product, dB re the tone")
fs = 44100
for tau in (0.002, 0.01, 0.05, 0.1, 0.3):
    s = f"  tau {tau*1e3:5.0f} ms:"
    for sq in (False, True):
        n = int((1.0 + 6 * tau) * fs); t = np.arange(n) / fs; x = 0.5 * np.sin(2 * np.pi * 50 * t); thr = 20 * math.log10(0.5) - 8 - (3 if sq else 3.9)
        y = run("svf", "bell", x, fs, 50, 1.0, detector(fs, tau, sq, 0.5, thr), 1)[-fs // 1:]
        P = spec(y); s += f"  {'x^2' if sq else '|x|'} {10*np.log10(level(P, fs, len(y), 140, 160)/level(P, fs, len(y), 40, 60)):6.1f}"
    m = 0.5 * (2 / 3) / math.hypot(1, 2 * 2 * math.pi * 50 * tau) / 2; print(s + f"   first-order estimate for |x|: {20*math.log10(m):6.1f}")

print("\nC. steady 13 kHz tone, dynamic high shelf at 6 kHz, same law: everything 20 Hz-20 kHz except 12.8-13.2 kHz, dB re the tone")
for tau in (0.00005, 0.0002, 0.001, 0.01):
    s = f"  tau {tau*1e3:6.2f} ms:"
    for fs in (44100, 176400, 705600):
        n = int(0.15 * fs); t = np.arange(n) / fs; x = 0.5 * np.sin(2 * np.pi * 13000 * t)
        y = run("svf", "shelf", x, fs, 6000, 0.7071, detector(fs, tau, False, 0.5, 20 * math.log10(0.5) - 12), 1)[n // 3:]
        P = spec(y); T = level(P, fs, len(y), 12800, 13200); s += f"  {fs/1000:5.1f}k {10*np.log10((level(P, fs, len(y), 20, 12800)+level(P, fs, len(y), 13200, 20000))/T):7.1f}"
    print(s)

print("\nD. 'attack 10 ms' read four ways: time constant, and time to settle within 10 % of a step")
for nm, k in (("tau = t", 1.0), ("10-90 % in t (tau = t/2.2)", 1 / 2.197), ("tau = t/(2 pi)", 1 / (2 * math.pi)), ("within 1 % in t (tau = t/4.6)", 1 / 4.605)):
    print(f"  {nm:32s} tau {10*k:5.2f} ms, 90 % reached after {10*k*2.303:5.2f} ms")
for fs in (44100, 705600):
    for tau in (0.1, 1.0):
        a = np.float32(1 - math.exp(-1 / (fs * tau))); y = np.float32(0); one = np.float32(1)
        for _ in range(int(min(14 * tau, 6) * fs)):
            ny = np.float32(y + np.float32(a * np.float32(one - y)))
            if ny == y: break
            y = ny
        print(f"  32-bit one-pole, fs {fs}, tau {tau} s: rises to {float(y):.6f} of a unit step ({20*math.log10(float(y)):+.4f} dB)")
