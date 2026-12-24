# SPDX-License-Identifier: MIT
"""Finds the zeros and poles of a loop: the least noise power gain that stays under a mask of noise levels.
Usage: fit_shape.py <name in CHOSEN>, or the words of a job (see `job`). Prints zeros (kHz), pole bends (kHz:angle) and the levels reached; src/lib.rs holds the rounded result."""
import sys
import numpy as np
from scipy.optimize import minimize
# SOURCE: own | the choice of masks and limits: docs/dsp/dsd-words-notes.md "The wide shapes"
# SOURCE: common | sequential quadratic programming (scipy, SLSQP); bilinear transform

def ntf(x, order, fw, f):
    """|NTF| at f. x: logs of the zero frequencies, then (log bend, angle) per pole pair, then the log bend of the real pole."""
    m = order//2; z = np.exp(2j*np.pi*f/fw); n = z-1
    for q in np.exp(x[:m]): n = n*(z*z-2*np.cos(2*np.pi*q/fw)*z+1)
    for k in range(m+1):
        w = np.tan(np.pi*np.minimum(np.exp(x[m+2*k]), .45*fw)/fw)
        for s in ((1,) if k == m else (np.exp(1j*x[m+1+2*k]), np.exp(-1j*x[m+1+2*k]))): n = n/(z-(1-w*s)/(1+w*s))
    return abs(n)

def solve(order, bits, rate, mask, inband, steepest, dither, seeds=6):
    """mask: (Hz, dB per Hz) points; inband: noise from 0.2 to 20 kHz, dB; steepest: largest pole angle, rad."""
    m = order//2; fw = rate/bits; f = np.r_[np.geomspace(2e3, .02*fw, 700), np.linspace(.02*fw, fw/2, 700)[1:]]
    fm, lim = np.array(mask).T; fi = np.linspace(200, 20e3, 60)
    # Noise of the quantiser and its dither, dB re 0 dBFS per Hz.
    white = 10*np.log10((2/bits)**2/12*(1+dither**2)*2/fw/.125)
    power = lambda x: np.trapezoid(ntf(x, order, fw, f)**2, f)*2/fw
    level = lambda x, g: white+20*np.log10(ntf(x, order, fw, g)+1e-30)
    con = [dict(type="ineq", fun=lambda x: lim-level(x, fm)),
           dict(type="ineq", fun=lambda x: inband-white-10*np.log10(np.trapezoid(ntf(x, order, fw, fi)**2, fi)))]
    rng = np.random.default_rng(1); best = None; top = fm[-1]
    edge = max(a for a, b in mask if b < -150)
    for _ in range(seeds):
        x0 = np.r_[np.log(np.linspace(.45, .95, m)*edge)+rng.normal(0, .15, m), np.ravel([[np.log(c)+rng.normal(0, .3), t] for c, t in zip(np.geomspace(3*edge, 1.2e6, m), np.linspace(1.1, .5, m))]), np.log(3*edge)]
        r = minimize(lambda x: np.log(power(x)), x0, constraints=con, bounds=[(8, 15)]*m+[(10, 17), (.05, steepest)]*m+[(10, 17)], method="SLSQP", options=dict(maxiter=400))
        if min(np.min(c["fun"](r.x)) for c in con) > -.05 and (best is None or r.fun < best.fun): best = r
    return best, level

def text(x, order):
    m = order//2
    return (",".join(f"{v/1e3:.1f}" for v in np.sort(np.exp(x[:m]))),
            ",".join([f"{np.exp(x[m+2*k])/1e3:.1f}:{x[m+1+2*k]:.3f}" for k in range(m)]+[f"{np.exp(x[-1])/1e3:.1f}:0"]))

# Noise density in dB re 0 dBFS per Hz at these frequencies, read off two published curves at DSD512.
# SOURCE: public | Sautium, "HQPlayer SDM Modulator Atlas", 2026, https://sautium.net/hqplayer/atlas/, CC BY 4.0, curves amsdm7-512fs and amsdm7ec-512fs
AT = [30e3, 50e3, 70e3, 80e3, 100e3, 150e3, 200e3, 300e3, 500e3, 1e6, 2e6]
PUBLISHED = {"double": [-212.0, -206.6, -186.2, -184.0, -157.9, -121.1, -104.3, -81.0, -79.7, -70.4, -62.7],
             "steady": [-210.3, -201.8, -186.0, -181.6, -154.4, -118.6, -102.4, -79.3, -79.4, -70.4, -62.7]}

def published(name, margin):
    """The curve, lowered by `margin`, as a mask."""
    return [(f, v-margin) for f, v in zip(AT, PUBLISHED[name])]

def flat(edge, level, far):
    return [(f, level) for f in np.linspace(.08, 1, 12)*edge]+far

def job(kind, *a):
    """double|steady margin in-band steepest: least gain under the published curve lowered by `margin` dB.
    order bits edge level steepest: flat at `level` dB per Hz up to `edge` kHz, at 44.1 kHz x 1024."""
    a = [float(v) for v in a]
    if kind == "double": return 7, 2, 512*44100, published(kind, a[0]), a[1], a[2], .5
    if kind == "steady": return 7, 2, 512*44100, published(kind, a[0]), a[1], a[2], .3
    return int(kind), int(a[0]), 1024*44100, flat(a[1]*1e3, a[2], [(500e3, -75.), (1e6, -67.)]), a[2]+40, a[3], 1.

# What src/lib.rs holds. The limits were found by trying: see the notes.
CHOSEN = {"DOUBLE_7": "double 1.5 -174 1.3", "STEADY_7": "steady 1.5 -172 1.4",
          "SWING_5": "5 4 50 -190 1.2", "SWING_7": "7 4 80 -190 1.2",
          "PULSE_5": "5 8 50 -185 1.2", "PULSE_7": "7 8 70 -192 1.2"}

if __name__ == "__main__":
    name = sys.argv[1] if len(sys.argv) == 2 else ""
    a = CHOSEN[name].split() if name else sys.argv[1:]
    j = job(*a); best, level = solve(*j)
    print(name, " ".join(a), end=" ")
    if best is None: sys.exit("no solution")
    print(f"noise power gain {np.exp(best.fun):.2f}")
    print(*text(best.x, j[0]))
    print("  levels", [(int(f/1e3), round(float(level(best.x, np.array([f]))[0]), 1)) for f in (30e3, 50e3, 80e3, 100e3, 150e3, 200e3, 300e3, 500e3, 1e6, 2e6)])
