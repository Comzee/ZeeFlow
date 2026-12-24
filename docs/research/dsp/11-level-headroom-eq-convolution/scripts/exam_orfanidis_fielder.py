#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Checks made when the primary texts of Orfanidis (AES preprint 4361, 1996) and Fielder (JAES 51(1/2), 2003) arrived.
1. Orfanidis' own peq.m (his appendix B, transcribed) against orfanidis_eq_check.py, and with the bandwidth level he offers when
   the Nyquist gain is high, GB = sqrt(G*G1), with the analogue bell's width at that level.
2. The plain RBJ bell and high shelf at 705.6k against the analogue prototype: error at 20 kHz and worst over 20 Hz-20 kHz.
3. Fielder eq. 15: residual of an exact cancellation after a path change x: 20 log10(2 |sin(pi f x / c)|).
Usage: exam_orfanidis_fielder.py"""
import contextlib, io, os, sys
import numpy as np
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    from eq_design_checks import H_digital, db, F, analog_peak, rbj_peak
    from orfanidis_eq_check import orfanidis


def peq(G0, G, GB, w0, Dw):
    pi = np.pi; F_ = abs(G**2 - GB**2); G00 = abs(G**2 - G0**2); F00 = abs(GB**2 - G0**2)
    num = G0**2 * (w0**2 - pi**2)**2 + G**2 * F00 * pi**2 * Dw**2 / F_
    den = (w0**2 - pi**2)**2 + F00 * pi**2 * Dw**2 / F_
    G1 = np.sqrt(num / den)
    G01 = abs(G**2 - G0 * G1); G11 = abs(G**2 - G1**2); F01 = abs(GB**2 - G0 * G1); F11 = abs(GB**2 - G1**2)
    W2 = np.sqrt(G11 / G00) * np.tan(w0 / 2)**2; DW = (1 + np.sqrt(F00 / F11) * W2) * np.tan(Dw / 2)
    C = F11 * DW**2 - 2 * W2 * (F01 - np.sqrt(F00 * F11)); D = 2 * W2 * (G01 - np.sqrt(G00 * G11))
    A = np.sqrt((C + D) / F_); B = np.sqrt((G**2 * C + GB**2 * D) / F_); n = 1 + W2 + A
    return np.array([G1 + G0 * W2 + B, -2 * (G1 - G0 * W2), G1 - B + G0 * W2]) / n, np.array([1, -2 * (1 - W2) / n, (1 + W2 - A) / n]), G1


def width_at(GB, f0, Q, G, fs):  # analogue bandwidth (rad/sample) at level GB: |H|^2 = GB^2, from his eq. 5 with A = w0/(sqrt(G) Q)
    w0 = 2 * np.pi * f0 / fs
    return w0 / (np.sqrt(G) * Q) * np.sqrt((G**2 - GB**2) / (GB**2 - 1))


def err(b, a, Ha, fs):
    e = db(H_digital(b, a, F, fs)) - Ha; return np.max(np.abs(e)), e[-1]


def shelf_a(f, f0, S, g):
    A = 10**(g / 40); s = 1j * f / f0; r = np.sqrt(A) * np.sqrt((A + 1 / A) * (1 / S - 1) + 2)
    return A * (A * s * s + r * s + 1) / (s * s + r * s + A)


def shelf_d(f0, fs, S, g):
    A = 10**(g / 40); w = 2 * np.pi * f0 / fs; c = np.cos(w); t = 2 * np.sqrt(A) * np.sin(w) / 2 * np.sqrt((A + 1 / A) * (1 / S - 1) + 2)
    b = np.array([A * ((A + 1) + (A - 1) * c + t), -2 * A * ((A - 1) + (A + 1) * c), A * ((A + 1) + (A - 1) * c - t)])
    a = np.array([(A + 1) - (A - 1) * c + t, 2 * ((A - 1) - (A + 1) * c), (A + 1) - (A - 1) * c - t]); return b / a[0], a / a[0]


if __name__ == "__main__":
    fs = 44100.0; G = 10**(6 / 20)
    print("1. +6 dB bells at 44.1k, max error over 20 Hz-20 kHz (error at 20 kHz), dB")
    for Q in (0.7, 2.0):
        for f0 in (1000, 5000, 10000, 15000):
            Ha = db(analog_peak(F, f0, Q, 6.0)); w0 = 2 * np.pi * f0 / fs; G1 = abs(analog_peak(fs / 2, f0, Q, 6.0)); s = f"  f0={f0:5d} Q={Q}: "
            if np.sqrt(G) > G1:
                b, a, g1 = peq(1, G, np.sqrt(G), w0, w0 / Q); r = orfanidis(f0, fs, Q, 6.0)[0]
                s += "GB=sqrt(G) %.3f (%+.3f), same coefficients as our script to %.0e; " % (*err(b, a, Ha, fs), np.max(np.abs(np.r_[b - r[0], a - r[1]])))
            else: s += "GB=sqrt(G) violates G1 < GB (his eq. 37); "
            GB = np.sqrt(G * G1); b, a, g1 = peq(1, G, GB, w0, width_at(GB, f0, Q, G, fs))
            s += "GB=sqrt(G*G1) %.3f (%+.3f), G1 %.4f = analogue %.4f, poles |z| %.3f" % (*err(b, a, Ha, fs), g1, G1, np.max(np.abs(np.roots(a)))); print(s)
    print("2. plain RBJ designs at 705.6k against the analogue prototype: error at 20 kHz, max over 20 Hz-20 kHz, dB")
    fs = 705600.0
    for g in (6.0, 12.0):
        for Q in (0.5, 0.7, 2.0):
            print(f"  bell {g:+.0f} dB Q {Q}: " + "; ".join("%gk %+.4f, %.4f" % (f0 / 1000, *err(*rbj_peak(f0, fs, Q, g), db(analog_peak(F, f0, Q, g)), fs)[::-1]) for f0 in (1000, 5000, 10000, 15000, 20000)))
        print(f"  high shelf {g:+.0f} dB S 1: " + "; ".join("%gk %+.4f, %.4f" % (f0 / 1000, *err(*shelf_d(f0, fs, 1.0, g), db(shelf_a(F, f0, 1.0, g)), fs)[::-1]) for f0 in (3000, 8000, 12000)))
    print("3. Fielder eq. 15, dB (c = 343 m/s)")
    fr = (50, 100, 200, 300, 500, 1000, 2000)
    print("  x cm    " + "".join(f"{f:>8d}" for f in fr) + "   -20 dB up to, -10 dB up to (Hz)")
    for x in (1.3, 5, 10, 26, 50):
        r = [20 * np.log10(2 * abs(np.sin(np.pi * f * x / 100 / 343))) if f * x / 100 / 343 < 1 / 6 else np.nan for f in fr]
        lim = [343 / (x / 100) / np.pi * np.arcsin(10**(d / 20) / 2) for d in (-20, -10)]
        print(f"  {x:5.1f}   " + "".join("   (>=0)" if np.isnan(v) else f"{v:8.1f}" for v in r) + f"   {lim[0]:.0f}, {lim[1]:.0f}")
    print("  Q of a notch with group delay 6.2 s at 3.53 kHz (T = Q/(pi f)):", round(6.2 * np.pi * 3530))
