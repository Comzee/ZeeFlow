#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What in-band noise suppression costs at each output rate: the Gerzon-Craven bound and finite-order designs.

Part 1 (exact, infinite order). For a monic minimum-phase NTF, (1/pi) int_0^pi ln|NTF|^2 dw = 0. If |NTF| <= G above
the band edge w_B, the in-band mean of ln|NTF|^2 is >= -((pi - w_B)/w_B) ln G^2, and by Jensen the in-band mean POWER
is >= exp(that). Equality: |NTF|^2 = L in band, G^2 out of band (ideal two-level shaper). So in dB:
    S_min(G) = -((pi - w_B)/w_B) * G_dB,         G_min(S) = -S * w_B/(pi - w_B)
Part 2 (finite order N). Monic NTFs from analogue-prototype highpass families in zpk form (scipy butter/cheby2/ellip,
gain set to 1 so that ntf(inf) = 1, i.e. h[0] = 1), swept over corner frequency and stopband depth. For each design:
in-band (0-20 kHz) noise relative to unshaped white error, H_inf, power gain sum h^2, ||h||_1. For a set of in-band
targets, the cheapest design per order (min power gain; also min H_inf, min ||h||_1).
Run: python3 ntf_design_sweep.py
"""
import math
import numpy as np
from scipy import signal

B = 20000.0

def part1():
    print("PART 1: Gerzon-Craven bound, ideal two-level NTF (B = 20 kHz)")
    print("  S_min(G): least possible in-band noise (dB re unshaped) for out-of-band gain G (dB)")
    rates = (44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000)
    Gs = (1, 3, 6, 10, 16, 20, 30)
    print("    fs      (pi-wB)/wB  " + "  ".join(f"G={g:>4}dB" for g in Gs))
    for fs in rates:
        r = (fs / 2 - B) / B
        print(f"    {fs:6d}  {r:9.4f}   " + "  ".join(f"{-r*g:9.1f}" for g in Gs))
    print("  G_min(S): least out-of-band gain (dB) that allows in-band S (dB); and the ideal power gain (dB)")
    Ss = (-10, -20, -48, -80, -120, -200)
    print("    fs      " + "  ".join(f"S={s:>5}: G / pg  " for s in Ss))
    for fs in rates:
        r = (fs / 2 - B) / B
        wb = B / (fs / 2)
        cells = []
        for s in Ss:
            g = -s / r
            pg = wb * 10 ** (s / 10) + (1 - wb) * 10 ** (g / 10)
            cells.append(f"{g:7.2f} / {10*math.log10(pg):6.2f}")
        print(f"    {fs:6d}  " + "  ".join(cells))

def metrics(z, p, fs, nfreq=6000, nimp=1 << 14):
    # frequency response in product form on a grid dense in band
    wb = 2 * np.pi * B / fs
    wi = np.linspace(0, wb, 2000)[1:]
    wo = np.linspace(wb, np.pi, nfreq)
    def mag2(w):
        e = np.exp(1j * w)
        num = np.prod(np.abs(e[:, None] - z[None, :]) ** 2, axis=1) if len(z) else np.ones_like(w)
        den = np.prod(np.abs(e[:, None] - p[None, :]) ** 2, axis=1)
        return num / den
    mi = mag2(wi); mo = mag2(wo)
    inband = np.trapezoid(mi, wi) / wb
    hinf = max(mi.max(), mo.max())
    sos = signal.zpk2sos(z, p, 1.0)
    imp = np.zeros(nimp); imp[0] = 1
    h = signal.sosfilt(sos, imp)
    return 10 * math.log10(max(inband, 1e-300)), 10 * math.log10(hinf), 10 * math.log10(np.sum(h * h)), float(np.sum(np.abs(h))), abs(h[-1])

def part2(fs, orders, targets):
    print(f"\nPART 2: finite-order monic NTFs at fs = {fs} (B = 20 kHz); cheapest design meeting each in-band target")
    rows = []
    for N in orders:
        for fam in ("butter", "cheby2", "ellip"):
            for fc in np.geomspace(B * 1.0, fs * 0.45, 28):
                wn = fc / (fs / 2)
                if wn >= 0.999:
                    continue
                params = [None] if fam == "butter" else ([(None, rs) for rs in (10, 20, 30, 40, 60, 80, 100, 130, 160, 200)] if fam == "cheby2"
                                                        else [(rp, rs) for rp in (0.5, 2, 6) for rs in (20, 40, 60, 80, 100, 130, 160)])
                for pr in params:
                    try:
                        if fam == "butter":
                            z, p, k = signal.butter(N, wn, "highpass", output="zpk")
                        elif fam == "cheby2":
                            z, p, k = signal.cheby2(N, pr[1], wn, "highpass", output="zpk")
                        else:
                            if N < 2:
                                continue
                            z, p, k = signal.ellip(N, pr[0], pr[1], wn, "highpass", output="zpk")
                        if len(z) != len(p) or np.abs(p).max() >= 0.999999:
                            continue
                        ib, hi, pg, l1, tail = metrics(np.asarray(z), np.asarray(p), fs)
                        if tail > 1e-9:
                            continue
                        rows.append((N, fam, fc, pr, ib, hi, pg, l1))
                    except Exception:
                        pass
    rows = np.array(rows, dtype=object)
    print(f"  best in-band noise (dB re unshaped) found per order under an H_inf cap (and that design's power gain dB):")
    caps = (3.0, 6.0, 10.0, 16.0)
    print("    N   " + "   ".join(f"H_inf<={c:5.2f}: in-band / pg" for c in caps))
    for N in orders:
        cells = []
        for c in caps:
            sel = [r for r in rows if r[0] == N and r[5] <= c]
            if not sel:
                cells.append(f"{'-':>27s}")
            else:
                b = min(sel, key=lambda r: r[4])
                cells.append(f"{b[4]:13.1f} / {b[6]:6.2f}      ")
        print(f"   {N:2d}   " + "   ".join(cells))
    for S in targets:
        print(f"  target in-band <= {S} dB re unshaped:")
        print("    N   min power gain dB (family, corner kHz, H_inf, ||h||_1)        min H_inf dB      min ||h||_1")
        for N in orders:
            sel = [r for r in rows if r[0] == N and r[4] <= S]
            if not sel:
                print(f"   {N:2d}   not reached by these families")
                continue
            a = min(sel, key=lambda r: r[6]); b = min(sel, key=lambda r: r[5]); c = min(sel, key=lambda r: r[7])
            print(f"   {N:2d}   {a[6]:6.2f} ({a[1]}, {a[2]/1000:6.1f}k, {a[5]:5.2f}, {a[7]:6.2f})       {b[5]:6.2f}            {c[7]:7.2f}")

if __name__ == "__main__":
    part1()
    part2(705600, range(1, 16), (-20, -48, -80, -120))
    part2(352800, (2, 4, 6, 8, 10, 12, 15), (-20, -48))
    part2(176400, (2, 4, 6, 8, 10, 12, 15), (-10, -20))
