#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Orfanidis' prescribed-Nyquist-gain peaking EQ (JAES 1997; equations as restated in Vicanek 2016 eqs. 13-16) against
the analogue prototype, on the cases of eq_design_checks.py part A. Two readings of the bandwidth: GB = sqrt(G), the
midpoint-dB gain, bandwidth w0/Q (the RBJ convention). G1 is the analogue bell's gain at fs/2.
Self-checks: gain at DC = 1, at w0 = G, at Nyquist = G1. Usage: python3 orfanidis_eq_check.py"""
import contextlib, io, os, sys
import numpy as np
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    from eq_design_checks import H_digital, db, F, analog_peak, rbj_peak, vicanek_peak


def orfanidis(f0, fs, Q, gdb):
    G = 10 ** (gdb / 20); G0 = 1.0; GB = np.sqrt(G); w0 = 2 * np.pi * f0 / fs; dw = w0 / Q
    G1 = abs(analog_peak(fs / 2, f0, Q, gdb))
    if dw >= np.pi:
        return None, G1
    O = np.tan(w0 / 2)
    dO = (1 + np.sqrt((GB**2 - G0**2) / (GB**2 - G1**2)) * np.sqrt((G**2 - G1**2) / (G**2 - G0**2)) * O * O) * np.tan(dw / 2) \
        if GB > G1 else np.nan
    W2 = np.sqrt((G**2 - G1**2) / (G**2 - G0**2)) * O * O
    C = dO**2 * abs(GB**2 - G1**2) - 2 * W2 * (abs(GB**2 - G0 * G1) - np.sqrt((GB**2 - G0**2) * abs(GB**2 - G1**2)))
    D = 2 * W2 * (abs(G**2 - G0 * G1) - np.sqrt((G**2 - G0**2) * (G**2 - G1**2)))
    A = np.sqrt((C + D) / (G**2 - GB**2)); B = np.sqrt((G**2 * C + GB**2 * D) / (G**2 - GB**2))
    n = 1 + W2 + A
    return (np.array([G1 + G0 * W2 + B, -2 * (G1 - G0 * W2), G1 + G0 * W2 - B]) / n,
            np.array([1, -2 * (1 - W2) / n, (1 + W2 - A) / n])), G1


for Q in (0.7, 2.0):
    for f0 in (1000, 5000, 10000, 15000):
        r, G1 = orfanidis(f0, 44100.0, Q, 6.0); Ha = db(analog_peak(F, f0, Q, 6.0)); s = f"f0={f0:5d} Q={Q}: G1 {db(G1):+.2f} dB; "
        if r is None or not np.all(np.isfinite(r[0])):
            s += "Orfanidis@44.1k: no design (bandwidth edge at or past Nyquist, G1 >= GB)"
        else:
            b, a = r; g = [db(H_digital(b, a, np.array([x]), 44100.0))[0] for x in (0.0, f0, 22050.0)]
            e = db(H_digital(b, a, F, 44100.0)) - Ha
            s += f"Orfanidis@44.1k max {np.max(np.abs(e)):.3f} (20k {e[-1]:+.3f}); gains DC/f0/Nyq {g[0]:+.3f}/{g[1]:+.3f}/{g[2]:+.3f}"
        for nm, fn in (("RBJ", rbj_peak), ("Vicanek", vicanek_peak)):
            b, a = fn(f0, 44100.0, Q, 6.0); e = db(H_digital(b, a, F, 44100.0)) - Ha; s += f"; {nm} max {np.max(np.abs(e)):.3f}"
        print(s, flush=True)
