#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Two glitch models for a 24-bit binary ladder, and how their in-band error depends on update rate and input.
(1) signed skew: bit k switches late by tau_k; area = sum_k (b_k[n]-b_k[n-1]) w_k tau_k = first difference of
    z_n = sum_k b_k[n] w_k tau_k, so in-band error = derivative of in-band z: rate-independent.
(2) unsigned injection: each toggle of bit k injects area q_k regardless of direction (charge injection, supply
    bounce): area = sum_k |b_k[n]-b_k[n-1]| q_k; not a difference, so it is NOT shaped and grows with toggles/s.
Here q_k = w_k * kappa (switches scaled with bit weight) or q_k = Q (equal switches).  dB re full-scale sine, 20 Hz-20 kHz."""
import numpy as np
rng = np.random.default_rng(11)
NB = 24; FS = 2**(NB-1)-1; B = 20000.0

def codes(fs, amp_db, n, shaped=None, f0=997.0):
    t = np.arange(n)/fs
    s = 10**(amp_db/20)*FS*np.sin(2*np.pi*f0*t)
    x = s.copy()
    if shaped is not None:
        W = np.fft.rfft(rng.standard_normal(n)); f = np.fft.rfftfreq(n, 1/fs)
        W[(f < 200e3) | (f > 350e3)] = 0
        u = np.fft.irfft(W, n); u *= 10**(shaped/20)*FS/np.sqrt(2)/np.std(u); x += u
    c = np.round(x + rng.random(n) - rng.random(n)).astype(np.int64)
    return np.clip(c, -FS-1, FS)

def ob_bits(c):
    u = c + 2**(NB-1)
    return np.stack([(u >> k) & 1 for k in range(NB)]).astype(np.int8)

def sm_bits(c):
    m = np.abs(c); p = (c >= 0)
    bm = np.stack([(m >> k) & 1 for k in range(NB-1)]).astype(np.int8)
    return np.concatenate([bm*p, bm*(~p)])

def inband_db(a, fs):
    w = np.blackman(len(a)); X = np.fft.rfft((a-a.mean())*w); P = np.abs(X)**2/np.sum(w**2)*2/len(a)
    f = np.fft.rfftfreq(len(a), 1/fs); return 10*np.log10(P[(f > 20) & (f < B)].sum()/(0.5*FS**2))

def toggles(bits):
    return np.diff(bits, axis=1, prepend=bits[:, :1]).astype(np.float64)

cases = [(44100, -1, None, 1 << 16), (176400, -1, None, 1 << 17), (705600, -1, None, 1 << 18), (1536000, -1, None, 1 << 19),
         (705600, -60, None, 1 << 18), (705600, -60, -60, 1 << 18), (705600, -60, -90, 1 << 18)]
print("case                      toggles/s(OB)  skew100ps(OB)  inj_w(OB)  inj_eq(OB)   toggles/s(SM)  skew(SM)  inj_w(SM)  inj_eq(SM)")
tau = rng.normal(0, 100e-12, NB); tau2 = rng.normal(0, 100e-12, 2*(NB-1))
kappa = 10e-12    # weight-scaled injection: area = w_k * 10 ps per toggle
Q = 2**12*1e-9    # equal injection per switch: 4096 LSB*ns (~0.5 nV*s for a 2 V ladder) per toggle
for fs, amp, sh, n in cases:
    c = codes(fs, amp, n, sh)
    row = []
    for kind in ("OB", "SM"):
        bits = ob_bits(c) if kind == "OB" else sm_bits(c)
        nb = bits.shape[0]
        w = 2.0**(np.arange(nb) % (NB-1 if kind == "SM" else NB))
        d = toggles(bits)
        tps = np.abs(d).sum()/n*fs
        t_ = tau if kind == "OB" else tau2
        skew = (d*(w*t_)[:, None]).sum(0)*fs
        injw = (np.abs(d)*(w*kappa)[:, None]).sum(0)*fs
        injq = (np.abs(d)*Q).sum(0)*fs
        row += [f"{tps:12.3e}", f"{inband_db(skew, fs):9.1f}", f"{inband_db(injw, fs):9.1f}", f"{inband_db(injq, fs):9.1f}"]
    lab = f"{fs/1e3:.1f}k {amp}dB" + (f" +{sh}dB shaped" if sh else "")
    print(f"{lab:26s}" + "   ".join(row))
