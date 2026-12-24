#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Binary-weighted (R-2R) ladder DAC models: static bit-weight mismatch (INL/DNL) and dynamic bit-skew glitch.
Offset-binary vs sign-magnitude; flat TPDF vs noise-shaped input; effect of update rate.
All results are model predictions ("computed here"), not measurements of any product.
Model: output = sum_k b_k * 2^k * (1 + e_k), e_k ~ N(0, sigma_w) independent (bit-weight relative error).
Glitch: each bit k switches late by tau_k ~ N(0, sigma_tau) (fixed skew); a change of bit k adds an impulse of
area (b_k[n]-b_k[n-1]) * 2^k * tau_k (in LSB*s).  In-band (20 Hz-20 kHz) results relative to a full-scale sine."""
import numpy as np, sys
rng = np.random.default_rng(7)
NB = 24
FS_CODE = 2**(NB-1) - 1
B = 20000.0

def tpdf(n):
    return rng.random(n) - rng.random(n)

def band_power(x, fs, lo=20.0, hi=B):
    w = np.blackman(len(x))
    X = np.fft.rfft((x - x.mean())*w)
    P = np.abs(X)**2 / np.sum(w**2) * 2 / len(x)
    f = np.fft.rfftfreq(len(x), 1/fs)
    return P, f

def thdn_inband(y, ref, fs, f0):
    """in-band power of (y - best linear fit of ref) relative to full-scale-sine power, dB"""
    g = np.dot(y, ref)/np.dot(ref, ref)
    e = y - g*ref
    P, f = band_power(e, fs)
    m = (f > 20) & (f < B)
    p = P[m].sum()
    return 10*np.log10(p / (0.5*FS_CODE**2))

def make_codes(fs, f0, amp_db, n, noise="tpdf", shaped_dbfs=None):
    t = np.arange(n)/fs
    s = 10**(amp_db/20)*FS_CODE*np.sin(2*np.pi*f0*t)
    x = s.copy()
    if shaped_dbfs is not None:
        # ultrasonic shaped-noise component 200-350 kHz at the given rms (dBFS re full-scale sine)
        w = rng.standard_normal(n)
        W = np.fft.rfft(w); f = np.fft.rfftfreq(n, 1/fs)
        W[(f < 200e3) | (f > 350e3)] = 0
        u = np.fft.irfft(W, n)
        u *= 10**(shaped_dbfs/20)*FS_CODE/np.sqrt(2)/np.std(u)
        x = x + u
    c = np.round(x + tpdf(n)).astype(np.int64)
    c = np.clip(c, -FS_CODE-1, FS_CODE)
    return c, s

def offset_binary_bits(c):
    u = (c + 2**(NB-1)).astype(np.int64)
    return np.stack([(u >> k) & 1 for k in range(NB)], axis=0)

def dac_offset_binary(c, e):
    b = offset_binary_bits(c)
    w = (2.0**np.arange(NB))*(1+e)
    return (w[:, None]*b).sum(0) - 2**(NB-1), b, w

def dac_sign_magnitude(c, ep, en):
    mag = np.abs(c); pos = c >= 0
    bm = np.stack([(mag >> k) & 1 for k in range(NB-1)], axis=0)
    wp = (2.0**np.arange(NB-1))*(1+ep); wn = (2.0**np.arange(NB-1))*(1+en)
    y = np.where(pos, (wp[:, None]*bm).sum(0), -(wn[:, None]*bm).sum(0))
    # bits of the two ladders as switched (the idle ladder holds zero)
    bp = bm*pos; bn = bm*(~pos)
    return y, np.concatenate([bp, bn]), np.concatenate([wp, wn])

def glitch_seq(bits, weights, tau, fs):
    db = np.diff(bits, axis=1, prepend=bits[:, :1]).astype(float)
    area = (db*(weights*tau)[:, None]).sum(0)     # LSB*s
    return area*fs                                 # as sample amplitude (area / T)

n = 1 << 18
f0 = 997.0
print("A. Static mismatch, 24-bit ladder, 997 Hz tone at 705.6k with TPDF: in-band THD+N re full scale (dB)")
print("   sigma_w   trim   OB -1dBFS  OB -20dBFS  OB -60dBFS   SM -1dBFS  SM -20dBFS  SM -60dBFS")
fs = 705600
for sigma in (1e-4, 3e-5, 1e-5, 1e-6):
    for trim in (0, 8):
        e = rng.normal(0, sigma, NB); ep = rng.normal(0, sigma, NB-1); en = rng.normal(0, sigma, NB-1)
        if trim:  # top 'trim' bits laser-trimmed to 0.05 ppm
            e[-trim:] = rng.normal(0, 5e-8, trim); ep[-trim:] = rng.normal(0, 5e-8, trim); en[-trim:] = rng.normal(0, 5e-8, trim)
        row = []
        for amp in (-1, -20, -60):
            c, s = make_codes(fs, f0, amp, n)
            yo, _, _ = dac_offset_binary(c, e); row.append(thdn_inband(yo, s, fs, f0))
        for amp in (-1, -20, -60):
            c, s = make_codes(fs, f0, amp, n)
            ys, _, _ = dac_sign_magnitude(c, ep, en); row.append(thdn_inband(ys, s, fs, f0))
        print(f"   {sigma:7.0e}   {trim:4d}   " + "  ".join(f"{v:10.1f}" for v in row))
c, s = make_codes(fs, f0, -1, n)
print(f"   ideal ladder reference (24-bit TPDF only): {thdn_inband(c.astype(float), s, fs, f0):.1f} dB")

print("\nB. Static mismatch + ultrasonic shaped noise: in-band THD+N (dB re FS), 997 Hz at -20 dBFS, 705.6k, offset binary")
print("   sigma_w   flat TPDF   +noise -90dBFS  +noise -75dBFS  +noise -60dBFS (a stress case)")
for sigma in (1e-4, 1e-5, 1e-6):
    e = rng.normal(0, sigma, NB)
    row = []
    for sh in (None, -90, -75, -60):
        c, s = make_codes(fs, f0, -20, n, shaped_dbfs=sh)
        yo, _, _ = dac_offset_binary(c, e)
        # remove the ideal ultrasonic component before measuring: subtract the ideal codes' out-of-band part
        row.append(thdn_inband(yo - (c - np.round(s)), s, fs, f0) if False else thdn_inband(yo, s, fs, f0))
    print(f"   {sigma:7.0e}   " + "  ".join(f"{v:13.1f}" for v in row))

print("\nC. Dynamic bit-skew glitch, ideal static weights: in-band error re FS (dB), 997 Hz, sigma_tau per bit")
print("   (offset binary unless noted; NOS 44.1k = undithered-like 16-bit content at 44.1k with TPDF at 24-bit)")
for sig_tau in (10e-12, 100e-12, 1e-9):
    tau = rng.normal(0, sig_tau, NB); taus = rng.normal(0, sig_tau, 2*(NB-1))
    out = []
    for fs_, amp, sh, label in ((44100, -1, None, "44.1k -1dB"), (705600, -1, None, "705.6k -1dB"), (705600, -60, None, "705.6k -60dB"),
                                (705600, -60, -60, "705.6k -60dB+LNS"), (1536000, -1, None, "1536k -1dB")):
        nn = n if fs_ > 100000 else 1 << 16
        c, s = make_codes(fs_, f0, amp, nn, shaped_dbfs=sh)
        _, bits, w = dac_offset_binary(c, np.zeros(NB))
        g = glitch_seq(bits, w, tau, fs_)
        P, f = band_power(g, fs_)
        m = (f > 20) & (f < B)
        out.append((label, 10*np.log10(P[m].sum()/(0.5*FS_CODE**2))))
        if label in ("705.6k -1dB", "705.6k -60dB", "705.6k -60dB+LNS"):
            ys, bits2, w2 = dac_sign_magnitude(c, np.zeros(NB-1), np.zeros(NB-1))
            g2 = glitch_seq(bits2, w2, taus, fs_)
            P2, f2 = band_power(g2, fs_)
            out.append(("  SM " + label, 10*np.log10(P2[(f2 > 20) & (f2 < B)].sum()/(0.5*FS_CODE**2))))
    print(f"   sigma_tau={sig_tau*1e12:6.0f} ps: " + "; ".join(f"{l} {v:6.1f}" for l, v in out))
print("   glitch area scale: an MSB of a 2 V-peak ladder (1 V weight) skewed 100 ps = 0.1 nV*s")
