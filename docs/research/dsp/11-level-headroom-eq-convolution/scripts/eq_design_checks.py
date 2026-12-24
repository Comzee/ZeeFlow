#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Design accuracy of the "other" filters a player runs, by sample rate:
A. bilinear cramping of RBJ peaking EQ against its analogue prototype, and Vicanek's (2016) matched peaking EQ;
B. CD de-emphasis (50/15 us) by SoX's shelf, plain/prewarped bilinear, matched-z, and an impulse-invariant pole with
   the zero set to match the analogue gain at Nyquist; at 44.1, 48 and 705.6 kHz;
C. SoX's digital RIAA (44.1k) against the analogue 3180/318/75 us curve;
D. bs2b crossfeed (libbs2b init()): its responses at 44.1k, and what happens at 705.6/768k where libbs2b falls back to
   44.1k coefficients (BS2B_MAXSRATE = 384000).
Usage: python3 eq_design_checks.py"""
import numpy as np


def H_digital(b, a, f, fs):
    z = np.exp(-1j * 2 * np.pi * f / fs)
    num = sum(bk * z ** k for k, bk in enumerate(b)); den = sum(ak * z ** k for k, ak in enumerate(a))
    return num / den


def db(x):
    return 20 * np.log10(np.abs(x))


F = np.geomspace(20, 20000, 6000)


def rbj_peak(f0, fs, Q, gdb):
    A = 10 ** (gdb / 40); w = 2 * np.pi * f0 / fs; al = np.sin(w) / (2 * Q); c = np.cos(w)
    b = np.array([1 + al * A, -2 * c, 1 - al * A]); a = np.array([1 + al / A, -2 * c, 1 - al / A])
    return b / a[0], a / a[0]


def analog_peak(f, f0, Q, gdb):
    A = 10 ** (gdb / 40); s = 1j * f / f0
    return (s * s + s * A / Q + 1) / (s * s + s / (A * Q) + 1)


def vicanek_peak(f0, fs, Q, gdb):
    G = 10 ** (gdb / 20); w0 = 2 * np.pi * f0 / fs
    q = 1 / (2 * Q * np.sqrt(G))  # damping of the denominator: s^2 + s w0/(sqrt(G) Q) + w0^2 -> 2 q w0
    if q <= 1:
        a1 = -2 * np.exp(-q * w0) * np.cos(np.sqrt(1 - q * q) * w0)
    else:
        a1 = -2 * np.exp(-q * w0) * np.cosh(np.sqrt(q * q - 1) * w0)
    a2 = np.exp(-2 * q * w0)
    A0 = (1 + a1 + a2) ** 2; A1 = (1 - a1 + a2) ** 2; A2 = -4 * a2
    p1 = np.sin(w0 / 2) ** 2; p0 = 1 - p1; p2 = 4 * p0 * p1
    B0 = A0
    R1 = (A0 * p0 + A1 * p1 + A2 * p2) * G * G
    R2 = (-A0 + A1 + 4 * (p0 - p1) * A2) * G * G
    B2 = (R1 - R2 * p1 - B0) / (4 * p1 * p1)
    B1 = R2 + B0 + 4 * (p1 - p0) * B2
    W = 0.5 * (np.sqrt(B0) + np.sqrt(B1))
    b0 = 0.5 * (W + np.sqrt(W * W + B2))
    b1 = 0.5 * (np.sqrt(B0) - np.sqrt(B1))
    b2 = -B2 / (4 * b0)
    return np.array([b0, b1, b2]), np.array([1, a1, a2])


print("A. Peaking EQ +6 dB: max |error| over 20 Hz-20 kHz (dB) and error at 20 kHz, against the analogue prototype")
for Q in (0.7, 2.0):
    for f0 in (1000, 5000, 10000, 15000):
        row = [f"f0={f0:5d} Q={Q}:"]
        Ha = analog_peak(F, f0, Q, 6.0)
        for fs in (44100.0, 96000.0, 705600.0):
            b, a = rbj_peak(f0, fs, Q, 6.0)
            e = db(H_digital(b, a, F, fs)) - db(Ha)
            row.append(f"RBJ@{fs/1000:g}k max {np.max(np.abs(e)):.3f} (20k {e[-1]:+.3f})")
        b, a = vicanek_peak(f0, 44100.0, Q, 6.0)
        e = db(H_digital(b, a, F, 44100.0)) - db(Ha)
        row.append(f"| Vicanek@44.1k max {np.max(np.abs(e)):.3f} (20k {e[-1]:+.3f})")
        print(" ".join(row), flush=True)

print("\nB. CD de-emphasis 50/15 us (IEC 60908): error against the analogue response, 20 Hz-20 kHz, dB")
t1, t2 = 50e-6, 15e-6
Ha = (1 + 1j * 2 * np.pi * F * t2) / (1 + 1j * 2 * np.pi * F * t1)
print(f"  analogue: {db(Ha[np.argmin(np.abs(F-1000))]):+.3f} dB at 1 kHz, {db(Ha[np.argmin(np.abs(F-10000))]):+.3f} at 10 kHz,"
      f" {db(Ha[-1]):+.3f} at 20 kHz, asymptote {20*np.log10(t2/t1):+.3f}")


def sox_deemph(fs):
    fc, slope, gain = (5283, 0.4845, -9.477) if fs == 44100 else (5356, 0.479, -9.62)
    w0 = 2 * np.pi * fc / fs; A = np.exp(gain / 40 * np.log(10)); c = np.cos(w0)
    al = np.sin(w0) / 2 * np.sqrt((A + 1 / A) * (1 / slope - 1) + 2)
    b = A * np.array([(A + 1) + (A - 1) * c + 2 * np.sqrt(A) * al, -2 * ((A - 1) + (A + 1) * c),
                      (A + 1) + (A - 1) * c - 2 * np.sqrt(A) * al])
    a = np.array([(A + 1) - (A - 1) * c + 2 * np.sqrt(A) * al, 2 * ((A - 1) - (A + 1) * c),
                  (A + 1) - (A - 1) * c - 2 * np.sqrt(A) * al])
    return b / a[0], a / a[0]


def bilinear1(fs, warp_f=None):
    K = 2 * fs if warp_f is None else 2 * np.pi * warp_f / np.tan(np.pi * warp_f / fs)
    # H(s) = (1 + s t2)/(1 + s t1), s = K (1 - z^-1)/(1 + z^-1)
    b = np.array([1 + K * t2, 1 - K * t2]); a = np.array([1 + K * t1, 1 - K * t1])
    return b / a[0], a / a[0]


def matchedz(fs):
    p = np.exp(-1 / (t1 * fs)); q = np.exp(-1 / (t2 * fs))
    g = (1 - p) / (1 - q)
    return np.array([g, -g * q]), np.array([1, -p])


def ii_nyq(fs):
    p = np.exp(-1 / (t1 * fs))
    HN = np.abs((1 + 1j * np.pi * fs * t2) / (1 + 1j * np.pi * fs * t1))
    # g(1-q)/(1-p) = 1 and g(1+q)/(1+p) = HN  ->  (1+q)/(1-q) = HN (1+p)/(1-p)
    r = HN * (1 + p) / (1 - p); q = (r - 1) / (r + 1); g = (1 - p) / (1 - q)
    return np.array([g, -g * q]), np.array([1, -p])


for fs in (44100, 48000, 705600):
    row = [f"  fs={fs/1000:g}k:"]
    designs = [("bilinear", bilinear1(fs)), ("bilinear prewarp 10k", bilinear1(fs, 10000)), ("matched-z", matchedz(fs)),
               ("II pole + Nyquist-matched zero", ii_nyq(fs))]
    if fs in (44100, 48000):
        designs.insert(0, ("SoX shelf", sox_deemph(fs)))
    for name, (b, a) in designs:
        e = db(H_digital(b, a, F, fs)) - db(Ha)
        row.append(f"{name}: max {np.max(np.abs(e)):.3f} (20k {e[-1]:+.3f});")
    print(" ".join(row), flush=True)

print("\nC. SoX RIAA at 44.1k against the analogue RIAA playback curve (3180/318/75 us), both 0 dB at 1 kHz")
z = [-0.2014898, 0.9233820]; p = [0.7083149, 0.9924091]
b = np.poly(z); a = np.poly(p)
Hd = H_digital(b, a, F, 44100.0)
s = 1j * 2 * np.pi * F
Hr = (1 + s * 318e-6) / ((1 + s * 3180e-6) * (1 + s * 75e-6))
i1 = np.argmin(np.abs(F - 1000))
e = (db(Hd) - db(Hd[i1])) - (db(Hr) - db(Hr[i1]))
print(f"  max |error| 20 Hz-20 kHz {np.max(np.abs(e)):.3f} dB; at 20 Hz {e[0]:+.3f}, 10 kHz "
      f"{e[np.argmin(np.abs(F-10000))]:+.3f}, 20 kHz {e[-1]:+.3f}", flush=True)

print("\nD. bs2b (libbs2b init()) cross-feed: direct and cross path responses")


def bs2b(fs, fcut=700, feed=4.5):
    GB_lo = feed * -5.0 / 6.0 - 3.0; GB_hi = feed / 6.0 - 3.0
    G_lo = 10 ** (GB_lo / 20); G_hi = 1.0 - 10 ** (GB_hi / 20)
    Fc_hi = fcut * 2.0 ** ((GB_lo - 20.0 * np.log10(G_hi)) / 12.0)
    x = np.exp(-2 * np.pi * fcut / fs); lo = (np.array([G_lo * (1 - x)]), np.array([1, -x]))
    x = np.exp(-2 * np.pi * Fc_hi / fs); hi = (np.array([1 - G_hi * (1 - x), -x]), np.array([1, -x]))
    gain = 1 / (1 - G_hi + G_lo)
    return lo, hi, gain, Fc_hi


ff = np.array([50, 200, 700, 2000, 5000, 10000, 20000.0])
for name, fcut, feed in (("default 700 Hz/4.5 dB", 700, 4.5), ("Chu Moy 700/6.0", 700, 6.0), ("Meier 650/9.5", 650, 9.5)):
    for fs_design, fs_run in ((44100, 44100), (705600, 705600), (44100, 705600)):
        lo, hi, g, fch = bs2b(fs_design, fcut, feed)
        Hd = g * H_digital(*hi, ff, fs_run); Hc = g * H_digital(*lo, ff, fs_run)
        w = 2 * np.pi * 100 / fs_run
        ph = lambda bb, aa, f: np.angle(H_digital(bb, aa, np.array([f]), fs_run))[0]
        gd = -(ph(*lo, 101.0) - ph(*lo, 99.0)) / (2 * np.pi * 2.0) * 1e6
        gdd = -(ph(*hi, 101.0) - ph(*hi, 99.0)) / (2 * np.pi * 2.0) * 1e6
        tag = f"{name}, coefs for {fs_design/1000:g}k run at {fs_run/1000:g}k"
        print(f"  {tag}: Fc_hi={fch:.0f} Hz; direct dB " + " ".join(f"{v:+.1f}" for v in db(Hd)) +
              "; cross dB " + " ".join(f"{v:+.1f}" for v in db(Hc)) + f"; ITD at 100 Hz {gd-gdd:.0f} us"
              f" (freqs {', '.join(str(int(v)) for v in ff)})", flush=True)
