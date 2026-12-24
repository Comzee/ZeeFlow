#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Least-squares-optimal FIR noise shapers = linear-prediction error filters of the weighting (exact per order).

Minimising the weighted noise  J = (1/pi) int_0^pi W(w) |NTF(e^jw)|^2 dw  over FIR NTFs with n_0 = 1 is the normal
equations of linear prediction for a process whose PSD is W: R n = J e_0 with R the Toeplitz autocorrelation
r_k = (1/pi) int_0^pi W cos(k w) dw. The solution is minimum phase, and as the order N -> inf, J_N -> exp(mean ln W)
(the Kolmogorov-Szego formula): the same number as the Gerzon-Craven ceiling (weighted_shapers_44k.py). This is the
design principle reported by De Koning and Verhelst (WASPAA 2001, AES 22nd 2002; abstracts read).

(a) 705.6k / 768k: W = 1 in 0-20 kHz, W = delta above (delta trades in-band suppression for total power). For each
    order, the smallest power gain that reaches in-band <= -48 dB (at 705.6k), with H_inf and ||h||_1.
(b) 44.1k: W = inverse hearing threshold (Terhardt, capped 90 dB) in band, delta above 20 kHz; threshold-weighted noise
    against order, to compare with the SoX/Wannamaker/Shibata sets and the -24.8 dB ceiling.
Run: python3 lpc_optimal_shapers.py
"""
import math
import numpy as np
from scipy.linalg import solve_toeplitz

NW = 400001
w = np.linspace(0, np.pi, NW)

def lpc(Wv, N):
    r = np.array([np.trapezoid(Wv * np.cos(k * w), w) / np.pi for k in range(N + 1)])
    a = solve_toeplitz(r[:N], -r[1:N + 1])
    return np.concatenate([[1.0], a])

def resp(n):
    z1 = np.exp(-1j * w)
    H = np.zeros_like(z1)
    for k in range(len(n) - 1, -1, -1):
        H = H * z1 + n[k]
    return np.abs(H) ** 2

def wT(f):
    k = np.maximum(f, 20.0) / 1000
    T = 3.64 * k**-0.8 - 6.5 * np.exp(-0.6 * (k - 3.3)**2) + 1e-3 * k**4
    return 10 ** (-np.minimum(T, 90.0) / 10)

def part_a(fs, target=-48.0):
    f = w / (2 * np.pi) * fs
    band = f <= 20000
    print(f"\n(a) fs = {fs}: LS-optimal FIR NTFs, W = 1 in band, delta above; cheapest reaching in-band <= {target} dB")
    print("    N   delta     in-band dB  power gain dB  H_inf dB  ||h||_1   max|zero|")
    for N in (2, 3, 4, 5, 6, 7, 8, 10, 12, 15):
        best = None
        for delta in np.geomspace(1e-1, 1e-14, 80):
            Wv = np.where(band, 1.0, delta)
            n = lpc(Wv, N)
            H2 = resp(n)
            ib = 10 * math.log10(np.trapezoid(H2[band], f[band]) / 20000)
            pg = 10 * math.log10(np.sum(n**2))
            if ib <= target and (best is None or pg < best[2]):
                best = (delta, ib, pg, 10 * math.log10(H2.max()), np.abs(n).sum(), np.abs(np.roots(n)).max())
        if best is None:
            print(f"   {N:2d}   not reached")
        else:
            print(f"   {N:2d}   {best[0]:8.1e}  {best[1]:9.1f}  {best[2]:12.2f}  {best[3]:8.2f}  {best[4]:7.2f}   {best[5]:.6f}")

def part_b(fs=44100):
    f = w / (2 * np.pi) * fs
    band = f <= 20000
    Wb = wT(f)
    Wv0 = np.where(band, Wb, 0.0)
    ref = np.trapezoid(Wv0[band], f[band])
    print(f"\n(b) fs = {fs}: LS-optimal FIR NTFs for the inverse hearing threshold (Terhardt, capped at 90 dB SPL)")
    print("    out-of-band weight delta (relative to the in-band minimum of W) limits the gain above 20 kHz")
    print("    N   delta_rel   thr-weighted dB  power gain dB  H_inf dB  ||h||_1")
    wmin = Wb[band].min()
    for N in (2, 3, 5, 9, 12, 16, 20, 32):
        for drel in (1e-3, 1e-1, 1.0):
            Wv = np.where(band, Wb, drel * wmin)
            n = lpc(Wv, N)
            H2 = resp(n)
            tw = 10 * math.log10(np.trapezoid(Wb[band] * H2[band], f[band]) / ref)
            print(f"   {N:2d}   {drel:8.0e}   {tw:14.1f}  {10*math.log10(np.sum(n**2)):12.2f}  {10*math.log10(H2.max()):8.2f}  {np.abs(n).sum():7.2f}")

def part_c(fs=705600):
    """Output-filter-aware (Callegari-Bizzarri idea, LS form): minimise the noise power at the DAC's analogue output,
    W = |ZOH|^2 |H_analog|^2, ZOH = sinc(f/fs) (NOS DAC), H_analog a 2nd-order Butterworth low-pass at fc.
    Reported: output noise power (whole band, after ZOH and filter) relative to unshaped TPDF through the same chain,
    its in-band (0-20 kHz) part, H_inf, power gain. Flat for reference."""
    import math as _m
    f = w / (2 * np.pi) * fs
    band = f <= 20000
    for fc in (60e3, 100e3, 200e3):
        ws = np.sinc(f / fs) ** 2
        wa = 1 / (1 + (f / fc) ** 4)
        Wv = ws * wa
        ref = np.trapezoid(Wv, w); refb = np.trapezoid(Wv[band], w[band])
        print(f"\n(c) fs = {fs}, NOS ZOH + 2nd-order Butterworth at {fc/1000:.0f} kHz: noise at the analogue output re unshaped TPDF")
        print("    design              output total dB   output in-band dB   H_inf dB   power gain dB")
        def rep(name, H2):
            print(f"    {name:18s}  {10*_m.log10(np.trapezoid(Wv*H2, w)/ref):14.1f}   {10*_m.log10(np.trapezoid(Wv[band]*H2[band], w[band])/refb):16.1f}   {10*_m.log10(H2.max()):8.2f}   {10*_m.log10(np.trapezoid(H2, w)/np.pi):12.2f}")
        rep("flat TPDF", np.ones_like(w))
        for N in (2, 4, 7, 10, 15):
            n = lpc(Wv, N)
            rep(f"LS-opt FIR N={N}", resp(n))

if __name__ == "__main__":
    part_c()
    part_a(705600)
    part_a(768000)
    part_a(352800)
    part_b()
