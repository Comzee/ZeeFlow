#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Psychoacoustically weighted shaping at 44.1/48 kHz: the Gerzon-Craven ceiling and the published shapers.

Ceiling (exact, infinite order): minimise the weighted in-band noise int_0^wB W(w) R(w) dw subject to the
Gerzon-Craven constraint (1/pi) int_0^pi ln R = 0 and R <= G^2 above wB. The optimum is R = lambda/W in band, G^2 out of
band, and the weighted-noise gain over unshaped white noise is
     gain = [geomean_band(W) / arithmean_band(W)] * G^(-2 (pi - wB)/wB)
(the first factor is the spectral flatness of the weighting: Gerzon and Craven's result as restated by Stuart/Magrath).
Weightings: ITU-R 468 (the Wikipedia/ITU circuit formula, 2026-06 offline dump), A-weighting (IEC 61672 formula).
Published shapers: the SoX coefficient sets (dither.c), NTF = 1 - sum c_j z^-(j+1) for FIR; Gesemann IIR as coded;
Reported: power gain, H_inf, weighted noise (468 and A) relative to unshaped white noise of the same variance.
Run: python3 weighted_shapers_44k.py
"""
import math
import numpy as np

def w468(f):
    f = np.asarray(f, float)
    h1 = -4.737338981378384e-24 * f**6 + 2.043828333606125e-15 * f**4 - 1.363894795463638e-07 * f**2 + 1
    h2 = 1.306612257412824e-19 * f**5 - 2.118150887518656e-11 * f**3 + 5.559488023498642e-04 * f
    r = 1.246332637532143e-4 * f / np.sqrt(h1**2 + h2**2)
    return (r * 10 ** (18.2 / 20)) ** 2          # power weighting

def wA(f):
    f = np.asarray(f, float)
    ra = 12194**2 * f**4 / ((f**2 + 20.6**2) * np.sqrt((f**2 + 107.7**2) * (f**2 + 737.9**2)) * (f**2 + 12194**2))
    return (ra * 10 ** (2.0 / 20)) ** 2

def wT(f):
    """Inverse of the absolute threshold of hearing, Terhardt's (1979) approximation (as used in MPEG psychoacoustic
    models), threshold capped at 90 dB SPL (the formula's f^4 term reaches 160 dB at 20 kHz, which is not physical)."""
    k = np.maximum(np.asarray(f, float), 20.0) / 1000
    T = 3.64 * k**-0.8 - 6.5 * np.exp(-0.6 * (k - 3.3)**2) + 1e-3 * k**4
    return 10 ** (-np.minimum(T, 90.0) / 10)

SOX = {
    "lipshitz (5)": [2.033, -2.165, 1.959, -1.590, .6149],
    "f-weighted (9)": [2.412, -3.370, 3.937, -4.174, 3.353, -2.205, 1.281, -.569, .0847],
    "modified-e (9)": [1.662, -1.263, .4827, -.2913, .1268, -.1124, .03252, -.01265, -.03524],
    "improved-e (9)": [2.847, -4.685, 6.214, -7.184, 6.639, -5.032, 3.263, -1.632, .4191],
    "shibata44 (20)": [2.6773197650909423828, -4.8308925628662109375, 6.570110321044921875, -7.4572014808654785156,
                       6.7263274192810058594, -4.8481650352478027344, 2.0412089824676513672, 0.7006359100341796875,
                       -2.9537565708160400391, 4.0800385475158691406, -4.1845216751098632812, 3.3311812877655029297,
                       -2.1179926395416259766, 0.879302978515625, -0.031759146600961685181, -0.42382788658142089844,
                       0.47882103919982910156, -0.35490813851356506348, 0.17496839165687561035, -0.060908168554306030273],
    "high-shibata44 (20)": [3.0259189605712890625, -6.0268716812133789062, 9.195003509521484375, -11.824929237365722656,
                            12.767142295837402344, -11.917946815490722656, 9.1739168167114257812, -5.3712320327758789062,
                            1.1393624544143676758, 2.4484779834747314453, -4.9719839096069335938, 6.0392003059387207031,
                            -5.9359521865844726562, 4.903278350830078125, -3.5527443885803222656, 2.1909697055816650391,
                            -1.1672389507293701172, 0.4903914332389831543, -0.16519790887832641602, 0.023217858746647834778],
}
GES44 = ([2.2061, -.4706, -.2534, -.6214], [1.0587, .0676, -.6054, -.2738])

def ntf_fir(c, w):
    z1 = np.exp(-1j * w)
    return 1 - sum(cj * z1 ** (j + 1) for j, cj in enumerate(c))

def ntf_ges(w):
    b, a = GES44
    z1 = np.exp(-1j * w)
    B = sum(bj * z1 ** (j + 1) for j, bj in enumerate(b))
    A = sum(aj * z1 ** (j + 1) for j, aj in enumerate(a))
    return 1 - B / (1 + A)

def main():
    for fs in (44100, 48000):
        B = 20000.0
        w = np.linspace(1e-6, np.pi, 200001)
        f = w / (2 * np.pi) * fs
        band = f <= B
        print(f"\n=== fs = {fs}, band 0-20 kHz")
        for wname, W in (("ITU-R 468", w468), ("A", wA), ("threshold (Terhardt)", wT)):
            Wb = W(f[band])
            gm = math.exp(np.trapezoid(np.log(Wb), f[band]) / B)
            am = np.trapezoid(Wb, f[band]) / B
            r = (fs / 2 - B) / B
            print(f"  ceiling with {wname} weighting: flatness gain {10*math.log10(gm/am):6.1f} dB (G = 0 dB); "
                  + "; ".join(f"G={g} dB: {10*math.log10(gm/am) - r*g:6.1f} dB" for g in (10, 20, 30)))
        print(f"  {'shaper':22s} {'pow gain dB':>11s} {'H_inf dB':>9s} {'f(H_inf) kHz':>12s} {'468-wtd dB':>10s} {'A-wtd dB':>9s} {'thr-wtd dB':>10s} {'unwtd in-band dB':>16s}")
        shapers = [(k, (lambda c: (lambda ww: ntf_fir(c, ww)))(v)) for k, v in SOX.items()]
        shapers += [("gesemann44 (IIR 4)", ntf_ges)]
        for name, fn in shapers:
            H2 = np.abs(fn(w)) ** 2
            pg = np.trapezoid(H2, w) / np.pi
            i = H2.argmax()
            res = []
            for W in (w468, wA, wT):
                Wb = W(f[band])
                res.append(10 * math.log10(np.trapezoid(Wb * H2[band], f[band]) / np.trapezoid(Wb, f[band])))
            ib = 10 * math.log10(np.trapezoid(H2[band], f[band]) / B)
            print(f"  {name:22s} {10*math.log10(pg):11.2f} {10*math.log10(H2[i]):9.2f} {f[i]/1000:12.2f} {res[0]:10.1f} {res[1]:9.1f} {res[2]:10.1f} {ib:16.1f}")

if __name__ == "__main__":
    main()
