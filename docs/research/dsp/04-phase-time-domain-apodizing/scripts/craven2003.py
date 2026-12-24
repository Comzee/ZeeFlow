# SPDX-License-Identifier: MIT
"""Craven's numerically designed filters, rebuilt from the printed coefficients: AES 5822 (2003) Tables 1 and 2 (N1-N5) and JAES 2004 Table 6 B (N6).
Table 6 A of 2004 is N2 and Table 6 C is N5.  Taps are in units of 1e-7 at twice the signal rate; first tap index is -17 (192k) or -21 (96k).
Checked against the figures he prints, then put in the 96k chain of craven2004.py section 5 beside his analytic filters.
Run: python3 craven2003.py
"""
import numpy as np
import craven2004 as C
from craven2004 import f, H, ht, ext, pre, db, kais, CF
OUT = []
def P(s=""):
    print(s, flush=True); OUT.append(s)
T = {
    "N1 192k, 96k edge, free": (384000, [0, 3, -2, -2, 4, -2, -1, 16, -45, -73, 464, 790, -3611, -15092, -11356, 79543, 365492, 909503, 1622558, 2235887, 2426680, 2036709, 1209622, 315116, -291035, -477136, -358853, -153268, -13759, 29163, 19745, 4228, -1176, -536, 288, 156, -46, -24, 13, 1, -2, 3, -1, -2, 2]),
    "N2 192k, 86.4k edge, free": (384000, [0, -5, 2, 5, -4, -1, 10, -33, -29, 298, 411, -2121, -8603, -8168, 36674, 191082, 517932, 1020951, 1597661, 2050867, 2175442, 1877107, 1242062, 501061, -93819, -397112, -420243, -284382, -125593, -23042, 13706, 13064, 4091, -454, -695, -7, 147, 16, -27, 0, 4, -5, 0, 5, -1]),
    "N3 96k, 48k edge, free": (192000, [-10, 3, 10, -7, -9, 11, 4, -14, 4, 13, -17, 9, 0, -106, 419, 859, -5200, -18720, 7769, 210709, 762258, 1681185, 2644819, 3058817, 2471247, 1031423, -484248, -1218927, -909928, -59013, 558985, 555535, 140269, -221837, -273735, -104150, 60171, 100086, 52728, 3008, -12086, -6142, -112, 663, -83, -135, 36, 15, -13, 11, 2, -12, 5, 9, -8, -6, 9, 3, -9, -1, 9, -1, -8, 2, 7, -3, -7]),
    "N4 96k, 43.2k edge, free": (192000, [13, -4, -14, 4, 15, -5, -16, 9, 15, -16, -5, 18, -50, 88, 535, -1096, -7858, -7151, 57702, 296157, 814830, 1596650, 2400200, 2807418, 2462899, 1368118, -18207, -1017986, -1178217, -582902, 228887, 677914, 551914, 86356, -302388, -364845, -158066, 84950, 182992, 123427, 10122, -58758, -60221, -28816, -3050, 4807, 2632, 2, -390, 1, 78, -14, -10, 19, -3, -16, 7, 14, -8, -12, 7, 12, -6, -11, 4, 11, -2]),
    "N5 96k, 43.2k edge, lin.": (192000, [-4, -45, -42, 14, 14, -35, 3, 43, -66, 342, 2178, 3363, -2083, -15499, -21302, 6233, 64781, 89306, -10812, -226204, -339790, -3469, 964651, 2281099, 3228373, 3120811, 1881830, 207103, -910541, -936930, -177820, 550244, 642717, 160326, -354799, -447872, -133865, 217776, 292967, 99710, -121062, -172699, -64620, 58669, 88532, 35358, -23692, -37676, -15551, 7416, 12274, 4978, -1545, -2520, -869, 125, 103, -35, 9, 36, 3, 11, 45, 33, -1, 0, 16]),
    "N6 96k, 2004 Table 6 B": (192000, [13, -12, -14, 12, 14, -14, -14, 19, 9, -24, 6, 14, -61, 187, 464, -2345, -8938, 4182, 112197, 434262, 1051927, 1879757, 2600194, 2780571, 2158445, 898918, -419797, -1149816, -1013926, -289954, 421048, 651756, 373478, -75818, -327084, -263745, -37777, 128771, 137424, 45650, -36574, -53600, -24508, 5771, 14436, 7708, 129, -2061, -1047, -121, -6, -61, -11, 9, -25, -21, 11, 9, -11, 1, 26, 20, -3, -3, 12, 5, -18]),
}


def props(nm, fs, h, sig):
    X = H(np.asarray(h, float), fs); X = X / X[0].real; g = db(X); m = f <= 20000; ny = sig / 2
    ph = np.unwrap(np.angle(X[f <= 30000])); gd = -np.gradient(ph, f[1]) / 2 / np.pi * 1e6; gd = gd[2:]; k = np.searchsorted(f, 20000)
    y = ht(X); e = [ext(y, v) for v in (60, 80, 100)]; q = lambda v: np.interp(v, f, g)
    P(f"  {nm:27s} {len(h):2d} taps, dc gain {db(np.sum(h)*(1e-7 if abs(np.sum(h)) > 100 else 1)):6.3f} dB | 0-20k {g[m].min():7.4f}..{g[m].max():7.4f} dB, at 20k {q(20000):7.4f} | max {g.max():5.2f} dB at {f[g.argmax()]/1e3:4.1f}k | -3 dB {f[np.argmax(g < -3.0103)]/1e3:5.1f}k | "
      f"0.9 Ny {q(.9*ny):6.1f}, worst from Ny {g[(f >= ny) & (f <= fs/2)].max():6.1f} | delay 20k-dc {gd[k-2]-gd[0]:7.3f} us, spread {np.ptp(gd[:k-2]):6.3f} | pre {pre(y):6.1f} dB | "
      "before/after -60, -80, -100: " + "  ".join(f"{a:.0f}/{b:.0f}" for a, b in e) + " us")
    return X


def main():
    P("# craven2003.py output (computed here from the printed coefficients)")
    P("\n## 1. Each filter alone"); R = {}
    for nm, (fs, h) in T.items(): R[nm] = props(nm, fs, h, fs // 2)
    for nm in ("B 96k sym", "D 192k minph", "F 96k minph"): R[nm] = props(nm, CF[nm][0], CF[nm][1], CF[nm][0])
    P("\n## 2. The 96k filters used at 1x (every second tap, both choices)")
    for nm, (fs, h) in T.items():
        if fs == 192000:
            for o in (0, 1): props(f"{nm[:2]} taps {'odd' if o == 0 else 'even'}", 96000, h[o::2], 96000)
    P("\n## 3. The 96k chain of craven2004.py section 5: ring in ms before/after above -60, -80, -100 dB")
    for on, O in (("ADC + DAC half-band 44-52", kais(44000, 52000) ** 2), ("ADC sharp 44-48, DAC h-band", kais(44000, 48000) * kais(44000, 52000))):
        for nm, X in R.items():
            if "192k" in nm: continue
            y = ht(O * X); P(f"  {on:28s} {nm:27s} " + "  ".join(f"{a/1e3:.3f}/{b/1e3:.3f}" for a, b in (ext(y, v) for v in (60, 80, 100))) + f" ms | pre {pre(y):6.1f} dB")
    P("\n## 4. His analytic 192k filter (section 5): cos^10 with edge 86.4k, times 56 - 140c^2 + 120c^4 - 35c^6")
    c = np.where(f < 86400, np.cos(np.pi * f / 172800), 0.0); X = c ** 10 * (56 - 140 * c ** 2 + 120 * c ** 4 - 35 * c ** 6); y = ht(X); i = C.N // 2
    w = lambda lo, hi: db(np.abs(y[i + int(lo * 6.144) + 1:i + int(hi * 6.144)]).max() / y[i])       # between his zero crossings, us
    P(f"  cos^10 alone at 20k {np.interp(20000, f, db(c ** 10)):.2f} dB; corrected {np.interp(20000, f, db(X)):.3f} dB, -3 dB {f[np.argmax(db(X) < -3.0103)]/1e3:.1f}k; lobe 37.94-52.08 us {w(37.94, 52.08):.1f} dB, lobe 52.08-57.87 us {w(52.08, 57.87):.1f} dB")
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
