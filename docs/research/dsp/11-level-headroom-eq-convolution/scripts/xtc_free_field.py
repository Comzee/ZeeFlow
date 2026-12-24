#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Crosstalk cancellation between two loudspeakers in Choueiri's free-field model (two point sources, two ears, no head).
A  the perfect filter's gain and conditioning. B  the loss against speaker span. C  regularised: separation bought per dB of gain.
D  head moved sideways, forwards or turned. E  RACE: separation, colour, headroom, delay steps at 44.1k and 705.6k. Usage: python3 xtc_free_field.py"""
import numpy as np
cs = 340.3; dB = lambda x: 20 * np.log10(np.maximum(np.abs(x), 1e-12))
EAR = 0.15; L = 1.6; F = np.geomspace(100, 20000, 6000)


def C(span, f, dx=0.0, dz=0.0, yaw=0.0):
    """2x2 plant per frequency, rows = ears (L,R), columns = speakers; normalised to the centred direct path."""
    th = np.radians(span / 2); S = np.array([[-L * np.sin(th), L * np.cos(th)], [L * np.sin(th), L * np.cos(th)]]); y = np.radians(yaw)
    E = np.array([[dx - EAR / 2 * np.cos(y), dz - EAR / 2 * np.sin(y)], [dx + EAR / 2 * np.cos(y), dz + EAR / 2 * np.sin(y)]])
    r = np.linalg.norm(E[:, None] - S[None], axis=2); r0 = np.linalg.norm(np.array([-EAR / 2, 0]) - S[0]); return (r0 / r) * np.exp(-2j * np.pi * f[:, None, None] * (r - r0) / cs)


def filt(P, beta=0.0):
    H = np.conj(np.swapaxes(P, 1, 2)); return np.linalg.solve(H @ P + beta * np.eye(2), H)


def sep(R): return dB(R[:, 0, 0]) - dB(R[:, 1, 0])


print("A. published case g = 0.985, tau_c = 68 us")
g, tc = 0.985, 68e-6; f = np.linspace(1, 22000, 200001); e = g * np.exp(-2j * np.pi * f * tc); P = np.stack([np.stack([1 + 0 * e, e], -1), np.stack([e, 1 + 0 * e], -1)], -2)
s = np.linalg.svd(P, compute_uv=False); H = filt(P)
print(f"  peak gain {dB(1/s[:,1].min()):.1f} dB (1/(1-g) = {dB(1/(1-g)):.1f}); one-sided image at one speaker {dB(H[:,0,0]).max():.1f} dB; condition number {(s[:,0]/s[:,1]).max():.1f}; peaks at n/(2 tau) = 0, {1/(2*tc):.0f}, {1/tc:.0f} Hz; lowest gain {dB(1/s[:,1]).min():.1f} dB")

print("\nB. perfect filter, 100 Hz-20 kHz, against span (ears 15 cm, distance 1.6 m, no head): largest gain, and first frequency above 1 kHz where it peaks")
for sp in (10, 20, 30, 60, 90, 180):
    P = C(sp, F); s = np.linalg.svd(P, compute_uv=False); G = dB(1 / s[:, 1]); th = np.radians(sp / 2); d = abs(np.linalg.norm([EAR/2 - L*np.sin(th), L*np.cos(th)]) - np.linalg.norm([EAR/2 + L*np.sin(th), L*np.cos(th)])) / cs
    ok = F[(G <= 7)]; print(f"  span {sp:3d}: path difference {d*1e6:5.0f} us, gain at 100 Hz {G[0]:5.1f} dB, at 1 kHz {np.interp(1000,F,G):5.1f}, largest {G.max():5.1f}; trouble at {1/(2*d):6.0f} Hz; gain under 7 dB from {ok.min():5.0f} Hz to {F[(F>ok.min())&(G>7)].min() if ((F>ok.min())&(G>7)).any() else 20000:6.0f} Hz")

print("\nC. constant regularisation, span 20: bound on gain, and separation left at the ears (dB)")
P = C(20, F)
for beta in (0, 1e-4, 1e-3, 5e-3, 2e-2, 5e-2):
    H = filt(P, beta); x = sep(P @ H); s = np.linalg.svd(H, compute_uv=False)[:, 0]
    print(f"  beta {beta:7.4f}: gain max {dB(s).max():5.1f}; separation at 100/250/500/1k/3k/8k: " + " ".join(f"{min(np.interp(q,F,x),99):5.1f}" for q in (100, 250, 500, 1000, 3000, 8000)))

print("\nD. filter made for the centre (span given, regularised 0.005), head moved: median separation 300 Hz-1 kHz / 1-3 kHz / 3-8 kHz, dB; 'none' is no filter")
bands = [(300, 1000), (1000, 3000), (3000, 8000)]; med = lambda x: " / ".join(f"{np.median(x[(F>=a)&(F<b)]):5.1f}" for a, b in bands)
for sp in (20, 60):
    H = filt(C(sp, F), 0.005); print(f"  span {sp}: none {med(sep(C(sp, F)))}")
    for lab, kw in (("centred", {}), ("1 cm sideways", dict(dx=.01)), ("2 cm sideways", dict(dx=.02)), ("5 cm sideways", dict(dx=.05)), ("10 cm sideways", dict(dx=.10)), ("5 cm forward", dict(dz=.05)), ("yaw 10 deg", dict(yaw=10))):
        R = C(sp, F, **kw) @ H; print(f"    {lab:15s} {med(np.minimum(dB(R[:,0,0])-dB(R[:,1,0]), dB(R[:,1,1])-dB(R[:,0,1])))}")

print("\nE. RACE: yL = xL - a z^-d yR and the mirror image (full band)")
for att in (2.0, 2.5, 3.0):
    a = 10 ** (-att / 20); print(f"  attenuation {att} dB: worst-case peak growth 1/(1-a) = {dB(1/(1-a)):.1f} dB, response from {dB(1/(1+a)):+.1f} (centre, in phase) ; repeats to -60 dB: {60/att:.0f}")
sp = 20; P = C(sp, F); th = np.radians(sp / 2); d = (np.linalg.norm([EAR/2 + L*np.sin(th), L*np.cos(th)]) - np.linalg.norm([EAR/2 - L*np.sin(th), L*np.cos(th)])) / cs; gl = abs(P[0, 1, 0] / P[0, 0, 0])
print(f"  span 20: true path difference {d*1e6:.1f} us, level {dB(gl):.2f} dB. Separation, median 300-1k / 1-3k / 3-5 kHz:")
for lab, dl, a in (("exact delay, exact level", d, gl), ("exact delay, -2.5 dB", d, 10 ** (-2.5 / 20)), ("44.1k whole samples, exact level", round(d * 44100) / 44100, gl), ("705.6k whole samples, exact level", round(d * 705600) / 705600, gl), ("half a 44.1k step off (worst)", d + .5 / 44100, gl), ("half a 705.6k step off (worst)", d + .5 / 705600, gl)):
    q = a * np.exp(-2j * np.pi * F * dl); D = 1 / (1 - q * q); H = np.stack([np.stack([D, -q * D], -1), np.stack([-q * D, D], -1)], -2); x = sep(P @ H)
    print(f"    {lab:34s} " + " / ".join(f"{min(np.median(x[(F>=u)&(F<v)]),99):5.1f}" for u, v in ((300, 1000), (1000, 3000), (3000, 5000))))
