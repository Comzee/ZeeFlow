#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""ZOH (NOS) droop, image levels, image power, RTZ, discrete holds, analog filters, inverse-sinc.
Computed here for docs/research/dsp/08-dac-architecture (zoh-nos-mathematics.md)."""
import numpy as np
from scipy import signal

def sinc(x):
    return np.sinc(x)  # sin(pi x)/(pi x)

def db(x):
    return 20*np.log10(np.abs(x))

rates = [44100, 48000, 88200, 176400, 352800, 705600, 768000, 1411200, 1536000]
print("T1: ZOH droop (dB) at 1/10/20 kHz and first-image gain of 20 kHz and 1 kHz, by DAC update rate")
print("rate_Hz  d1k     d10k     d20k     img20k_f   img20k_dB  img1k_dB  period_ns")
for fs in rates:
    print(f"{fs:8d} {db(sinc(1e3/fs)):8.5f} {db(sinc(1e4/fs)):8.4f} {db(sinc(2e4/fs)):8.4f} {fs-2e4:10.0f} {db(sinc((fs-2e4)/fs)):9.2f} {db(sinc((fs-1e3)/fs)):9.2f} {1e9/fs:9.1f}")

# Image power: band-limited white signal 0..B at full power 1, ZOH at fs.  Fraction of output power
# above B (all images), with and without analog filters, relative to in-band power after droop.
print("\nT2: total image power / in-band power for a flat 0-20 kHz signal (dB), ZOH at fs, plus analog LPF")
B = 20000.0
filters = [("none", None), ("BW2@100k", ("butter", 2, 100e3)), ("BW3@60k", ("butter", 3, 60e3)), ("Bessel3@100k", ("bessel", 3, 100e3)), ("BW3@30k", ("butter", 3, 30e3))]
def analog_mag(spec, f):
    if spec is None:
        return np.ones_like(f)
    kind, n, fc = spec
    if kind == "butter":
        b, a = signal.butter(n, 2*np.pi*fc, analog=True)
    else:
        b, a = signal.bessel(n, 2*np.pi*fc, analog=True, norm="mag")
    w, h = signal.freqs(b, a, worN=2*np.pi*f)
    return np.abs(h)
fbase = np.linspace(1, B, 4000)
hdr = "rate_Hz " + " ".join(f"{n:>13s}" for n, _ in filters)
print(hdr)
for fs in rates:
    row = []
    for name, spec in filters:
        inband = np.mean((sinc(fbase/fs)*analog_mag(spec, fbase))**2)
        img = 0.0
        for k in range(1, 400):
            for s in (-1, 1):
                f = k*fs + s*fbase
                if np.all(f > 0):
                    img += np.mean((sinc(f/fs)*analog_mag(spec, f))**2)
        row.append(10*np.log10(img/inband))
    print(f"{fs:8d} " + " ".join(f"{v:13.1f}" for v in row))

print("\nT3: return-to-zero (pulse width d*T): gain at DC, droop at 20 kHz, first image of 20 kHz, at 705.6k and 44.1k")
for fs in (44100, 705600):
    for d in (1.0, 0.75, 0.5, 0.25):
        g0 = d
        dr = db(sinc(d*2e4/fs))
        im = db(sinc(d*(fs-2e4)/fs)) - 0  # relative to own DC gain
        print(f"fs={fs:7d} d={d:4.2f}  DC gain {db(g0):6.2f} dB  droop20k {dr:8.4f} dB  image(fs-20k) rel {im:7.2f} dB")

print("\nT4: discrete hold by repetition (sample-repeat L times to rate L*fin, then ZOH at L*fin) = ZOH at fin seen at L*fin")
print("    (|H| = |sin(pi f L/fo)/(L sin(pi f/fo))| * |sinc(f/fo)|, fo = L*fin).  This is what an 8x 'NOS' upstream of a 64x modulator does.")
for fin, L in ((44100, 8), (705600, 8), (705600, 4), (44100, 64)):
    fo = L*fin
    def H(f):
        num = np.sin(np.pi*f*L/fo); den = L*np.sin(np.pi*f/fo)
        return np.abs(num/den)*np.abs(sinc(f/fo))
    print(f"fin={fin:7d} L={L:3d} fo={fo:9d}: droop20k {db(H(2e4)):8.4f} dB; image at fin-20k {db(H(fin-2e4)):7.2f} dB; total ZOH-at-fin equivalent {db(sinc(2e4/fin)):8.4f} dB")

print("\nT5: inverse-sinc pre-emphasis needed (dB) and the peak boost it implies at the top of the passband")
for fs in rates:
    for fp in (20000, 0.4535*44100):
        print(f"fs={fs:8d} f={fp:8.0f}: +{-db(sinc(fp/fs)):8.4f} dB", end="; ")
    print(f"at fs/2 (if content reached it): +{-db(sinc(0.5)):.3f} dB")

print("\nT6: analog post-filter passband loss and group-delay deviation 0-20 kHz (us), for pre-compensation")
for name, spec in filters[1:]:
    kind, n, fc = spec
    if kind == "butter":
        b, a = signal.butter(n, 2*np.pi*fc, analog=True)
    else:
        b, a = signal.bessel(n, 2*np.pi*fc, analog=True, norm="mag")
    f = np.linspace(10, 20000, 2000)
    w, h = signal.freqs(b, a, worN=2*np.pi*f)
    ph = np.unwrap(np.angle(h)); gd = -np.gradient(ph, w)
    print(f"{name:13s} loss@20k {db(h[-1]):8.4f} dB  GD@0 {gd[0]*1e6:7.3f} us  GD dev 0-20k {(gd.max()-gd.min())*1e9:8.2f} ns  phase dev from linear @20k {np.degrees(ph[-1]+w[-1]*gd[0]):7.3f} deg")
