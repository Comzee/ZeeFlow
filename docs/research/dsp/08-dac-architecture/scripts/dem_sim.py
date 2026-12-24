#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Unit-element DAC behind a multibit delta-sigma modulator: no DEM (thermometer), random scrambling, and
data-weighted averaging (DWA, Baird & Fiez 1995), with (a) static element mismatch and (b) an inter-symbol-interference
(ISI) error: each element's rising and falling edges carry unequal error areas.
Modulator: 3rd-order error-feedback NTF (1-z^-1)^3, M = 16 unit elements (17 levels, codes 0..16), 64 x 44.1 kHz.
Tone 997 Hz at -6 dB re the modulator's full scale. In-band 20 Hz-20 kHz THD+N re full-scale sine, fundamental
removed.  Element mismatch sigma = 0.1 %; ISI: rise area r_i, fall area f_i per element, r-f asymmetry sigma 1e-3 of
an element-period area, plus a common asymmetry of 1e-3.  Computed here; model only."""
import numpy as np
rng = np.random.default_rng(9)
fs = 64*44100.0; n = 1 << 18; f0 = 997.0; M = 16; B = 20000.0
t = np.arange(n)/fs
x = 0.5*(M/2)*np.sin(2*np.pi*f0*t) + M/2      # -6 dB re full scale, centred

def modulate(x):
    a = (-3.0, 3.0, -1.0); e = [0.0, 0.0, 0.0]; y = np.empty(len(x), dtype=np.int64)
    for i in range(len(x)):
        v = x[i] + a[0]*e[0] + a[1]*e[1] + a[2]*e[2]
        q = int(np.clip(np.floor(v + 0.5), 0, M))
        e = [q - v, e[0], e[1]]; y[i] = q
    return y

def select(codes, mode):
    sel = np.zeros((len(codes), M), dtype=np.int8); ptr = 0
    for i, c in enumerate(codes):
        if mode == "thermo":
            sel[i, :c] = 1
        elif mode == "random":
            sel[i, rng.permutation(M)[:c]] = 1
        else:  # DWA: use the next c elements cyclically
            idx = (ptr + np.arange(c)) % M; sel[i, idx] = 1; ptr = (ptr + c) % M
    return sel

def thdn(y):
    M_ = np.stack([np.sin(2*np.pi*f0*t), np.cos(2*np.pi*f0*t), np.ones(n)], 1)
    r = y - M_ @ np.linalg.lstsq(M_, y, rcond=None)[0]
    w = np.blackman(n); X = np.fft.rfft(r*w); P = np.abs(X)**2/np.sum(w**2)*2/n
    f = np.fft.rfftfreq(n, 1/fs)
    return 10*np.log10(P[(f > 20) & (f < B)].sum()/(0.5*(M/2)**2))

codes = modulate(x)
g = 1 + rng.normal(0, 1e-3, M)                 # static element weights
r = 1e-3 + rng.normal(0, 1e-3, M)              # rising-edge error area (element-period units)
fa = rng.normal(0, 1e-3, M)                    # falling-edge error area
print("mode      ideal   static-mismatch   ISI-only   static+ISI   transitions/sample")
for mode in ("thermo", "random", "dwa"):
    s = select(codes, mode).astype(float)
    ideal = s.sum(1)
    stat = s @ g
    d = np.diff(s, axis=0, prepend=s[:1])
    isi = ideal + (np.clip(d, 0, None) @ r) - (np.clip(-d, 0, None) @ fa)
    both = stat + (np.clip(d, 0, None) @ r) - (np.clip(-d, 0, None) @ fa)
    print(f"{mode:7s} {thdn(ideal):8.1f} {thdn(stat):12.1f} {thdn(isi):12.1f} {thdn(both):11.1f}   {np.abs(d).sum()/n:8.2f}")
