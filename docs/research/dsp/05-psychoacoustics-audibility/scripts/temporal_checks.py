# SPDX-License-Identifier: MIT
"""Temporal-resolution claims against what a sampled, band-limited channel can carry (computed here).

1. Click pair vs single click (Leshowitz 1971 style, equal energy): how big is the difference *below 20 kHz*?
   If the audible-band spectra differ, a 44.1 kHz channel carries the difference even though it cannot show two
   separate clicks.
2. Inter-channel delay resolution at 44.1 kHz / 16 bit: delay band-limited noise by a fraction of a microsecond,
   requantise both channels with TPDF dither, and estimate the delay back by cross-spectrum phase slope.
3. Kunchur 2008: first-order RC low-pass, tau = 4.7 us, on a 7 kHz square wave: level and phase change of the
   7, 21, 35 kHz harmonics, and what a 44.1 kHz or 96 kHz channel does to the same stimulus.
Run: python3 temporal_checks.py
"""
import numpy as np

rng = np.random.default_rng(1)


def part1():
    print("1a. click pair (two clicks dt apart, each amplitude 1/2) vs single click (amplitude 1): same low-frequency level")
    f = np.array([1e3, 4e3, 8e3, 12e3, 16e3, 18e3, 20e3])
    for dt in (5e-6, 10e-6, 20e-6, 50e-6):
        # |H_pair(f)| = |1 + e^{-j2pi f dt}|/2 = |cos(pi f dt)|; single click |H| = 1
        diff = 20 * np.log10(np.abs(np.cos(np.pi * f * dt)))
        print(f"  dt={dt*1e6:5.1f} us: pair minus single, dB at " +
              ", ".join(f"{int(x/1e3)}k:{d:+.2f}" for x, d in zip(f, diff)))
    print("1b. with equal total energy instead (each click 1/sqrt2) the pair is +3.01 dB louder at low frequencies:"
          " a plain level cue")
    print("  (all of these differences lie below 20 kHz and are representable at 44.1 kHz; the pair's first spectral"
          " null is at 1/(2 dt), 100 kHz for dt = 5 us)")


def frac_delay(x, d_samples):
    n = len(x)
    X = np.fft.rfft(x)
    k = np.arange(len(X))
    return np.fft.irfft(X * np.exp(-2j * np.pi * k * d_samples / n), n)


def part2():
    print("2. inter-channel delay estimation at 44.1 kHz, 16-bit TPDF, band-limited noise 100 Hz-16 kHz, 1 s")
    fs = 44100
    n = fs
    w = rng.standard_normal(n)
    W = np.fft.rfft(w)
    fr = np.fft.rfftfreq(n, 1 / fs)
    W[(fr < 100) | (fr > 16000)] = 0
    x = np.fft.irfft(W, n)
    x *= 0.25 / np.std(x)  # -12 dBFS rms
    q = 1 / 32768
    for true_us in (10.0, 1.0, 0.1):
        d = true_us * 1e-6 * fs
        y = frac_delay(x, d)
        xq = np.round((x + (rng.random(n) - rng.random(n)) * q) / q) * q
        yq = np.round((y + (rng.random(n) - rng.random(n)) * q) / q) * q
        X = np.fft.rfft(xq); Y = np.fft.rfft(yq)
        band = (fr > 200) & (fr < 15000)
        ph = np.unwrap(np.angle(Y[band] * np.conj(X[band])))
        wts = np.abs(X[band]) ** 2
        slope = np.sum(wts * fr[band] * ph) / np.sum(wts * fr[band] ** 2)  # least squares through origin
        est_us = -slope / (2 * np.pi) * 1e6
        print(f"  true delay {true_us:6.2f} us -> estimated {est_us:10.6f} us (error {abs(est_us-true_us)*1e6:9.3f} ps)")
    print("  1/fs = 22.68 us; the channel carries sub-microsecond inter-channel delays; resolution is set by SNR and bandwidth")


def part3():
    print("3. Kunchur 2008 stimulus: 7 kHz square wave, first-order RC low-pass")
    for tau in (4.7e-6, 10e-6):
        for n_h in (1, 3, 5):
            f = 7e3 * n_h
            h = 1 / (1 + 2j * np.pi * f * tau)
            print(f"  tau={tau*1e6:4.1f} us, harmonic {n_h} ({f/1e3:4.0f} kHz): {20*np.log10(abs(h)):+.3f} dB, "
                  f"phase {np.degrees(np.angle(h)):+6.2f} deg, group delay {tau/(1+(2*np.pi*f*tau)**2)*1e6:.2f} us")
    # square wave harmonic amplitudes 1/n; level of 3rd re fundamental
    print(f"  square wave: 3rd harmonic {20*np.log10(1/3):+.2f} dB re fundamental, 5th {20*np.log10(1/5):+.2f} dB")
    print("  in a 44.1 kHz channel with a 20 kHz passband the 21 kHz harmonic is removed (or attenuated in the"
          " 20-22.05 kHz transition), and the 35 kHz harmonic always; at 96 kHz both 21 and 35 kHz pass.")


if __name__ == "__main__":
    part1(); print(); part2(); print(); part3()
