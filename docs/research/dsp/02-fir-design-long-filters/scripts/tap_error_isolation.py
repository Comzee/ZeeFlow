# SPDX-License-Identifier: MIT
"""Where the -265 dB floor of a million-tap double-precision kernel comes from (computed here).
Each error source of a x16 sinc with the HFT248D window (2^20 taps, cutoff 21,500 Hz) is switched on alone against an 80-bit (64-bit mantissa) reference, and the
spectrum of the tap error itself is taken (so nothing is lost to the size of the kernel).
Usage: python3 tap_error_isolation.py"""
import numpy as np
L = np.longdouble
R, N = 16, 1 << 20
HFT = [1, -1.985844164102, 1.791176438506, -1.282075284005, 0.667777530266, -0.240160796576,
       0.056656381764, -0.008134974479, 0.000624544650, -0.000019808998, 0.000000132974]
i = np.arange(N, dtype=float)
k = i - N // 2
C = 21500 / 22050 * np.pi
nz = k != 0
PI2 = 2 * L("3.14159265358979323846264338327950288")


def sinc_from(X, dtype):
    s = np.ones(N, dtype)
    s[nz] = np.sin(X[nz]) / X[nz]
    return s


def win(a, dtype):
    w = np.zeros(N, dtype)
    for j, c in enumerate(HFT):
        w += dtype(c) * np.cos(j * a)
    return w


Xl = k.astype(L) * L(C) / R
Xd = k * C / R
s_ref = sinc_from(Xl, L)
w_ref = win(PI2 * i.astype(L) / N, L)
g = float(np.sum(s_ref * w_ref))
f = np.arange((1 << 20) + 1) * 705600.0 / (1 << 21)


def show(name, e):
    e = np.asarray(e, float)
    E = np.abs(np.fft.rfft(e, 1 << 21)) / g
    j = np.argmax(E)
    top = np.argsort(E)[::-1][:4000]
    lines = []
    for t in top:
        if all(abs(f[t] - q) > 50 for q, _ in lines):
            lines.append((f[t], 20 * np.log10(E[t])))
        if len(lines) == 4:
            break
    print(f"{name:52s} tap rms {np.sqrt(np.mean(e*e)):.2e}  spectrum max {20*np.log10(E[j]):7.1f} dB, median "
          f"{20*np.log10(np.median(E)):7.1f} dB; lines " + ", ".join(f"{a:.0f} Hz {b:.1f}" for a, b in lines), flush=True)


print("# error spectra re passband gain; reference = 80-bit arithmetic, same constants")
wd = win(2 * np.pi * i / N, float)
sd = sinc_from(Xd, float)
show("everything in double (the kernel as built)", sd * wd - s_ref * w_ref)
show("window only in double", s_ref * (wd - w_ref))
show("sinc only in double", (sd - s_ref) * w_ref)
sa = sinc_from(Xd.astype(L), L)
show("  only the argument X = k*C/R rounded", (sa - s_ref) * w_ref)
sl = np.ones(N, L); sl[nz] = np.sin(Xl[nz]).astype(float).astype(L) / Xl[nz]
show("  only sin(X) rounded to double", (sl - s_ref) * w_ref)
r = s_ref * w_ref
show("taps computed in 80 bits, rounded once to double", r.astype(float).astype(L) - r)
half = r.astype(float)
print("# the argument's rounding error itself: X_d - X, units of ulp(X):")
u = ((Xd.astype(L) - Xl) / np.spacing(np.abs(Xd) + 1e-300)).astype(float)
print(f"   rms {np.sqrt(np.mean(u*u)):.3f} ulp (uniform would be 0.289)")
