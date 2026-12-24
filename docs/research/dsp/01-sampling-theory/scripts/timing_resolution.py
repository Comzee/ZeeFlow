#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Timing resolution of a band-limited sampled signal (computed here, topic 01).

1. Cramer-Rao bound (CRB) for estimating a time shift tau of a known band-limited
   waveform s(t - tau) from N samples in white Gaussian noise of variance sigma^2:
       var(tau_hat) >= sigma^2 / sum_n s'(nT - tau)^2
   (standard deterministic-signal CRB; the Fisher information is sum (ds/dtau)^2 / sigma^2).
2. Monte Carlo: 16-bit quantisation with TPDF dither (total error variance q^2/4),
   delay estimated by Gauss-Newton on the exact band-limited model; the measured
   standard deviation is compared with the CRB.
3. The 'one LSB' heuristic: the smallest shift that moves the steepest sample by q.
Run: python3 timing_resolution.py
"""
import numpy as np

rng = np.random.default_rng(1)
fs = 44100.0
T = 1.0 / fs


def bl_pulse(t, fc=20000.0, width=0.5e-3):
    """Band-limited click: sinc lowpass at fc times a broad Gaussian (keeps it
    essentially band-limited to fc + a few hundred Hz). Returns s(t), s'(t)."""
    g = np.exp(-0.5 * (t / width) ** 2)
    dg = -t / width ** 2 * g
    x = 2 * fc * t
    sn = np.sinc(x)
    # d/dt sinc(2 fc t) = 2fc * (cos(pi x) - sinc(x)) / x  (x != 0)
    with np.errstate(divide="ignore", invalid="ignore"):
        dsn = np.where(np.abs(x) < 1e-12, 0.0, 2 * fc * (np.cos(np.pi * x) - sn) / x)
    return sn * g, dsn * g + sn * dg


def crb_tau(sprime, sigma):
    return sigma / np.sqrt(np.sum(sprime ** 2))


def report_crb():
    print("== CRB on time-shift estimation, fs = 44.1 kHz ==")
    n = np.arange(-2000, 2001)
    t = n * T
    for bits in (16, 24):
        q = 2.0 / 2 ** bits            # full scale +-1
        sigma = np.sqrt(q * q / 4)     # TPDF dither + rounding: q^2/6 + q^2/12
        for name, amp, f in (("sine 1 kHz, 0 dBFS, 10 ms", 1.0, 1000.0),
                             ("sine 10 kHz, -20 dBFS, 10 ms", 0.1, 10000.0),
                             ("sine 1 kHz, -60 dBFS, 10 ms", 1e-3, 1000.0)):
            tt = np.arange(int(0.01 * fs)) * T
            sp = amp * 2 * np.pi * f * np.cos(2 * np.pi * f * tt + 0.3)
            print(f"  {bits}-bit, {name}: CRB std = {crb_tau(sp, sigma)*1e12:10.2f} ps")
        for amp_db in (0, -20, -40):
            amp = 10 ** (amp_db / 20)
            _, sp = bl_pulse(t)
            print(f"  {bits}-bit, 20 kHz band-limited click peak {amp_db:4d} dBFS: "
                  f"CRB std = {crb_tau(amp*sp, sigma)*1e12:10.2f} ps")


def monte_carlo(bits=16, amp=0.1, trials=400):
    """Shift a band-limited click by a random sub-sample delay, quantise with TPDF
    dither, estimate the delay by Gauss-Newton on the known model."""
    q = 2.0 / 2 ** bits
    n = np.arange(-300, 301)
    errs = []
    for _ in range(trials):
        tau = rng.uniform(-0.5, 0.5) * T
        s, _ = bl_pulse(n * T - tau)
        x = amp * s
        d = (rng.uniform(-0.5, 0.5, n.size) + rng.uniform(-0.5, 0.5, n.size)) * q
        xq = np.round((x + d) / q) * q
        est = 0.0
        for _ in range(8):
            m, mp = bl_pulse(n * T - est)
            r = xq - amp * m
            J = -amp * mp            # d model / d tau
            est += np.dot(J, r) / np.dot(J, J)
        errs.append(est - tau)
    errs = np.array(errs)
    _, sp = bl_pulse(n * T)
    crb = crb_tau(amp * sp, np.sqrt(q * q / 4))
    return errs.std(), crb


if __name__ == "__main__":
    report_crb()
    print("\n== Monte Carlo (Gauss-Newton delay estimate, TPDF-dithered) ==")
    for bits, amp in ((16, 0.1), (16, 0.01), (24, 0.01)):
        sd, crb = monte_carlo(bits, amp)
        print(f"  {bits}-bit click peak {20*np.log10(amp):.0f} dBFS: measured std "
              f"{sd*1e12:9.2f} ps, CRB {crb*1e12:9.2f} ps, ratio {sd/crb:.3f}")
    print("\n== 'one LSB' heuristic: q / (2 pi f A) ==")
    for bits in (16, 24):
        q = 2.0 / 2 ** bits
        for f in (1000.0, 10000.0, 20000.0):
            print(f"  {bits}-bit full-scale sine {f/1e3:4.0f} kHz: {q/(2*np.pi*f)*1e12:12.3f} ps")
    print(f"\n  sample period at 44.1 kHz = {T*1e6:.3f} us (the fallacious 'resolution')")
