# SPDX-License-Identifier: MIT
"""exp8_pseudo_multibit.py - a multi-level modulator at fs/K whose levels are written out as K one-bit samples
(computed here; results and corrections in hqplayer-modulators.md s6 and word-placement.md).

Stage 1: an error-feedback modulator with K+1 levels (counts 0..K of ones) at the word rate fs/K.
Stage 2 (serialisation): each word's count k becomes K one-bit samples by a pattern:
  thermo  - ones first (fixed thermometer)
  centred - ones placed as symmetrically as possible around the word centre
  dwa     - data-weighted-averaging style rotation: ones start where the previous word's ones ended
Measured: in-band (20 Hz-20 kHz) SNR and THD of (a) the multi-level word stream itself (ideal multi-level DAC),
(b) the serialised 1-bit stream at fs, and, for comparison, (c) a direct 1-bit modulator at fs.
Output rate DSD256 / DSD512 / DSD1024; 1 kHz sine at -6 dB re full scale (A = 0.5).
"""
import numpy as np
from sdmlib import *

B = 20000.0


def serialise(levels, K, how):
    k = np.rint((levels + 1.0) * K / 2.0).astype(int)        # number of ones per word, 0..K
    W = len(k)
    out = -np.ones((W, K))
    if how == "thermo":
        idx = np.arange(K)[None, :] < k[:, None]
        out[idx] = 1.0
    elif how == "centred":
        order = np.argsort(np.abs(np.arange(K) - (K - 1) / 2.0), kind="stable")  # centre slots first
        rank = np.empty(K, int); rank[order] = np.arange(K)
        out[rank[None, :] < k[:, None]] = 1.0
    elif how == "dwa":
        start = np.concatenate([[0], np.cumsum(k)[:-1]]) % K
        pos = (np.arange(K)[None, :] - start[:, None]) % K
        out[pos < k[:, None]] = 1.0
    return out.reshape(-1)


def report(name, y, fs, f0):
    m = measure(y, fs, f0)
    print(f"  {name:38s} SNR {m['snr']:6.1f} dB  THD {m['thd_db']:7.1f} dB", flush=True)
    return m


for rate in ("DSD256", "DSD512", "DSD1024"):
    fs = DSD[rate]
    for K in (8, 4):
        fw = fs / K
        print(f"== {rate}, K = {K} (word rate {fw/1e6:.3f} MHz, {K+1} levels)")
        N = 1 << 22                                  # output samples at fs
        Nw = N // K
        f0 = round(1000.0 * N / fs) * fs / N         # coherent for both rates
        n = np.arange(Nw)
        u = 0.5 * np.sin(2 * np.pi * f0 * n / fw)
        for order, H in ((5, 1.5), (5, 2.5), (7, 2.5)):
            z, p, fc = butter_for_hinf(order, H, fw, opt_zero_freqs(order, B))
            sos = to_sos(z, p)
            yl, bad, st = run_sdm(sos, u, nlev=K + 1, vlim=100.0, dith=0.25 * 2.0 / K, tpdf=True)
            if bad >= 0:
                print(f"  stage 1 order {order} H{H}: unstable"); continue
            print(f" stage 1: order {order}, H_inf {H}, corner {fc/1e3:.0f} kHz, TPDF dither +-1 LSB, max|v| {st[0]:.2f}")
            report("multi-level words (ideal multi-bit DAC)", yl, fw, f0)
            for how in ("thermo", "centred", "dwa"):
                report(f"1-bit serialised, {how}", serialise(yl, K, how), fs, f0)
    # reference: direct 1-bit 7th order at fs
    N = 1 << 22
    u, f0 = sine(N, fs, 1000.0, 0.5)
    z, p, fc = butter_for_hinf(7, 1.5, fs, opt_zero_freqs(7, B))
    y, bad, st = run_sdm(to_sos(z, p), u, vlim=100.0)
    print(f"== {rate} reference")
    if bad < 0:
        report("direct 1-bit 7th order H1.5 at fs", y, fs, f0)
    z, p = ntf_butter(7, 400e3, fs, opt_zero_freqs(7, B))
    y, bad, st = run_sdm(to_sos(z, p), u, vlim=100.0)
    if bad < 0:
        report("direct 1-bit 7th order corner 400k", y, fs, f0)
