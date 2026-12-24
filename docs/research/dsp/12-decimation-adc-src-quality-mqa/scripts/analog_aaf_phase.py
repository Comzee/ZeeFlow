#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""1980s-style analog anti-alias filters before a 44.1 kHz SAR converter: phase distortion and its correction.

Models (assumptions, stated; the real Sony/Murata/Apogee filter designs were not found in public sources):
  E9  9th-order elliptic, 0.1 dB ripple to 20.0 kHz, 80 dB stopband          (typical "brickwall" of the era)
  E11 11th-order elliptic, 0.05 dB ripple to 20.5 kHz, 90 dB stopband
  C7  7th-order Chebyshev I, 0.1 dB ripple to 20.0 kHz                       (cheaper design)
  B9  9th-order Butterworth, -3 dB at 21 kHz                                  (gentler, more phase-linear)
For each: magnitude at 1/10/16/18/19/20 kHz, alias rejection at 24.1 kHz (folds to 20 kHz) and at 26 kHz,
group delay at 1 kHz and its excess at 10/15/18/19/20 kHz (us), step overshoot.

Then the correction an upsampler could apply: a linear-phase-target FIR at 44.1 kHz whose phase is the negative
of the analog filter's excess phase over 0-f_c (an all-pass-like equaliser), designed by frequency sampling with a
Kaiser window, N taps. Reported: residual group-delay error over 0-19 kHz and 0-20 kHz, and the residual when the
filter model is wrong (designed for E9 at 20.0 kHz, applied to E9 at 20.4 kHz or to C7), which says how well the
edge must be known. Computed here. Run: python3 analog_aaf_phase.py
"""
import numpy as np
from scipy import signal

FS = 44100.0


def analog(kind, edge):
    w = 2 * np.pi * edge
    if kind == "E9":
        return signal.ellip(9, 0.1, 80, w, analog=True, output="ba")
    if kind == "E11":
        return signal.ellip(11, 0.05, 90, w, analog=True, output="ba")
    if kind == "C7":
        return signal.cheby1(7, 0.1, w, analog=True, output="ba")
    if kind == "B9":
        return signal.butter(9, w, analog=True, output="ba")
    raise ValueError(kind)


def resp(ba, f):
    _, H = signal.freqs(*ba, worN=2 * np.pi * np.asarray(f))
    return H


def gdelay(ba, f):
    f = np.asarray(f, float)
    df = 1.0
    ph1 = np.unwrap(np.angle(resp(ba, np.concatenate([f - df, f + df]))))
    n = len(f)
    # numerically: -dphi/dw
    p_lo = np.unwrap(np.angle(resp(ba, f - df)))
    p_hi = np.unwrap(np.angle(resp(ba, f + df)))
    d = p_hi - p_lo
    d = (d + np.pi) % (2 * np.pi) - np.pi
    return -d / (2 * np.pi * 2 * df)


def step_overshoot(ba):
    t = np.linspace(0, 2e-3, 20001)
    _, y = signal.step(ba, T=t)
    return (np.max(y) - y[-1]) / y[-1] * 100


def correction_fir(ba, ntaps, fband=20000.0):
    """FIR at FS with |H|=1 and phase = -(excess phase of the analog filter) for f < fband, linear phase target."""
    nfft = 1 << 16
    f = np.arange(nfft // 2 + 1) * FS / nfft
    H = resp(ba, np.maximum(f, 1e-3))
    ph = np.unwrap(np.angle(H))
    # remove the linear part (fit over 0-2 kHz, i.e. the LF group delay) so we correct only the excess
    sel = f < 2000
    slope = np.polyfit(f[sel], ph[sel], 1)[0]
    excess = ph - slope * f
    G = np.exp(-1j * excess)
    # taper the correction to unity-phase above fband (no correction where the filter has removed the signal)
    taper = np.clip((21500 - f) / (21500 - fband), 0, 1) if fband < 21500 else np.ones_like(f)
    G = np.exp(-1j * excess * taper)
    g = np.fft.irfft(G, nfft)
    g = np.roll(g, ntaps // 2)[:ntaps] * np.kaiser(ntaps, 10)
    return g


def residual(ba_true, g, fmax):
    f = np.linspace(100, fmax, 400)
    _, Gc = signal.freqz(g, worN=f, fs=FS)
    tot = resp(ba_true, f) * Gc
    ph = np.unwrap(np.angle(tot))
    gd = -np.gradient(ph, 2 * np.pi * f)
    return (gd.max() - gd.min()) * 1e6, np.max(np.abs(20 * np.log10(np.abs(Gc))))


def main():
    models = [("E9", 20000), ("E11", 20500), ("C7", 20000), ("B9", 21000)]
    fl = [1000, 10000, 16000, 18000, 19000, 20000]
    print("Analog anti-alias models at 44.1 kHz (assumed designs)")
    for k, e in models:
        ba = analog(k, e)
        m = 20 * np.log10(np.abs(resp(ba, fl)))
        a = 20 * np.log10(np.abs(resp(ba, [24100, 26000, 30000])))
        gd = gdelay(ba, [1000, 10000, 15000, 18000, 19000, 20000]) * 1e6
        print(f"{k}@{e/1000:.1f}k: mag 1/10/16/18/19/20k = {' '.join(f'{x:6.2f}' for x in m)} dB; "
              f"alias rej 24.1/26/30k = {' '.join(f'{x:6.1f}' for x in a)} dB")
        print(f"      group delay 1k = {gd[0]:6.1f} us; excess at 10/15/18/19/20k = "
              f"{' '.join(f'{x-gd[0]:7.1f}' for x in gd[1:])} us; step overshoot {step_overshoot(ba):.1f} %")
    print("\nPhase correction FIR at 44.1 kHz (linear-phase target), residual group-delay spread (us) "
          "and max |gain| deviation of the FIR (dB, should be ~0)")
    ba9 = analog("E9", 20000)
    for nt in (63, 255, 1023, 4095):
        g = correction_fir(ba9, nt)
        r19, gm = residual(ba9, g, 19000)
        r20, _ = residual(ba9, g, 19900)
        print(f"  E9@20.0k corrected with N={nt:5d}: GD spread 0.1-19k = {r19:8.2f} us, 0.1-19.9k = {r20:8.2f} us, FIR |gain| dev {gm:.3f} dB")
    print("  (uncorrected E9@20.0k GD spread 0.1-19k / 0.1-19.9k: "
          f"{residual(ba9, np.array([1.0]), 19000)[0]:.1f} / {residual(ba9, np.array([1.0]), 19900)[0]:.1f} us)")
    print("\nModel mismatch (FIR designed for E9@20.0k, N=1023):")
    g = correction_fir(ba9, 1023)
    for k, e in [("E9", 19600), ("E9", 20400), ("E9", 21000), ("C7", 20000), ("E11", 20500), ("B9", 21000)]:
        bt = analog(k, e)
        r19, _ = residual(bt, g, 19000)
        u19, _ = residual(bt, np.array([1.0]), 19000)
        print(f"  true {k}@{e/1000:.1f}k: GD spread 0.1-19k uncorrected {u19:8.1f} us -> corrected {r19:8.1f} us")


if __name__ == "__main__":
    main()
