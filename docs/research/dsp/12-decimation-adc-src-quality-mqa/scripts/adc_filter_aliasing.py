#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""ADC decimation filters at 44.1 kHz: how much 22-26 kHz content aliases into 18-22 kHz.

Models the final decimation stage of real ADC chips from their datasheet corner frequencies
(passband edge, stopband edge, stopband attenuation) with equiripple (Remez) designs at 2x the
output rate, then reports, for an output rate of 44.1 kHz:
  - passband gain at 18, 19, 20, 21, 21.5, 22 kHz
  - alias attenuation: a tone at f_in = fs - f_out lands at f_out with gain |H(f_in)|
  - the half-band identity H(f) + H(fs - f) = 1 for the symmetric designs
  - the alias-to-signal ratio in the 19-22.05 kHz band for a model music spectrum whose level
    falls by `slope` dB/octave above 4 kHz (a crude cymbal/air model; stated, not measured)
It also models a classic first stage: a 5th-order CIC decimating 64x -> 8x and reports its
droop and the attenuation of the bands that fold onto 0-20 kHz.

Computed here; datasheet numbers in the dict below are cited in the deep doc.
Run: python3 adc_filter_aliasing.py
"""
import numpy as np
from scipy import signal

FS = 44100.0

# name: (passband edge/fs, stopband edge/fs, stopband atten dB, note)
CHIPS = {
    "halfband 0.4535/0.5465 (AK5394A/AK5397 sharp, PCM4222 classic)": (0.4535, 0.5465, 100),
    "Cirrus CS5361/CS5381/CS5368 single-speed 0.47/0.58": (0.47, 0.58, 95),
    "AKM AK5578/AK5558 sharp 0.458/0.581": (22.0 / 48, 27.9 / 48, 85),
    "AKM AK5578 slow roll-off 0.26/0.76": (12.5 / 48, 36.5 / 48, 85),
    "TI PCM4222 low group delay 0.4167/0.5833": (0.4167, 0.5833, 90),
    "TI PCM1865 0.454/0.583": (0.454, 0.583, 90),
    "Crystal CS5397 non-aliasing 0.3958/0.4979": (0.3958, 0.4979, 117),
    "ESS ES9822PRO linear apodizing (-3dB 0.44, -108 at 0.50)": (0.42, 0.50, 108),
    "ESS ES9822PRO linear fast (-3dB 0.49, -115 at 0.54)": (0.46, 0.54, 115),
}


def design(pb, sb, att_db, osr=2):
    """Equiripple lowpass at osr*fs (the input rate of the last 2x stage). Returns taps."""
    # weight so that stopband ripple meets att_db with ~0.005 dB passband ripple
    ds = 10 ** (-att_db / 20)
    # A symmetric spec (pb + sb = 1) is a half-band filter: equal ripples (dp = ds) make the
    # Remez design a true half-band (every other tap zero, H(f) + H(fs - f) = 1 in amplitude).
    # The chips with 0.4535/0.5465 specify +-0.0001-0.00015 dB ripple and 100 dB, i.e. dp ~ ds.
    dp = ds if abs(pb + sb - 1) < 1e-9 else 10 ** (0.005 / 20) - 1
    n = 31
    while True:
        try:
            h = signal.remez(n, [0, pb / osr, sb / osr, 0.5], [1, 0], weight=[1 / dp, 1 / ds], fs=1.0, maxiter=200)
        except Exception:
            n += 2
            continue
        w, H = signal.freqz(h, worN=1 << 16, fs=1.0)
        stop = np.abs(H[w >= sb / osr]).max()
        pas = np.abs(np.abs(H[w <= pb / osr]) - 1).max()
        if stop <= ds * 1.05 and pas <= dp * 1.5:
            return h
        n += 2
        if n > 2001:
            return h


def gain_db(h, f_hz, fs_in):
    w, H = signal.freqz(h, worN=[f_hz], fs=fs_in)
    return 20 * np.log10(np.abs(H[0]) + 1e-300)


def music_level_db(f, slope=12.0):
    """Model spectrum level (dB rel. 1 kHz) falling `slope` dB/oct above 4 kHz. Assumption."""
    return np.where(f < 4000, 0.0, -slope * np.log2(np.maximum(f, 1) / 4000))


def main():
    fs_in = 2 * FS
    print(f"Output rate {FS:.0f} Hz; last stage modelled at {fs_in:.0f} Hz\n")
    hdr = "f_out kHz:   " + "  ".join(f"{x:>6}" for x in ["18", "19", "20", "21", "21.5", "22.0"])
    fouts = np.array([18000, 19000, 20000, 21000, 21500, 22000.0])
    for name, (pb, sb, att) in CHIPS.items():
        h = design(pb, sb, att)
        g = [gain_db(h, f, fs_in) for f in fouts]
        a = [gain_db(h, FS - f, fs_in) for f in fouts]
        print(f"== {name}: {len(h)} taps at 2fs")
        print(hdr)
        print("passband dB  " + "  ".join(f"{x:6.2f}" for x in g))
        print("alias dB     " + "  ".join(f"{x:6.1f}" for x in a))
        # half-band identity check (amplitude, linear phase)
        hb = [10 ** (gx / 20) + 10 ** (ax / 20) for gx, ax in zip(g, a)]
        print("|H(f)|+|H(fs-f)| " + " ".join(f"{x:5.3f}" for x in hb))
        gnyq = gain_db(h, FS / 2, fs_in)
        f6 = np.linspace(0.40 * FS, 0.62 * FS, 4401)
        g6 = np.array([gain_db(h, x, fs_in) for x in f6])
        i6 = np.argmin(np.abs(g6 + 6.02))
        zeros = int(np.sum(np.abs(h[1::2]) < 1e-12)) if len(h) % 4 == 3 else -1
        print(f"gain at fs/2 = {gnyq:.2f} dB; -6 dB point = {f6[i6]/FS:.4f} fs = {f6[i6]/1000:.2f} kHz")
        # alias-to-signal ratio for the model spectrum in 19-22.05 kHz, two slopes
        f = np.linspace(19000, 22049, 400)
        for slope in (6.0, 12.0, 24.0):
            sig = 10 ** (music_level_db(f, slope) / 10) * 10 ** (np.array([gain_db(h, x, fs_in) for x in f]) / 10)
            ali = 10 ** (music_level_db(FS - f, slope) / 10) * 10 ** (np.array([gain_db(h, FS - x, fs_in) for x in f]) / 10)
            print(f"  model spectrum {slope:4.0f} dB/oct above 4k: alias/signal in 19-22.05k = "
                  f"{10*np.log10(ali.sum()/sig.sum()):6.1f} dB; in 21-22.05k = "
                  f"{10*np.log10(ali[f>=21000].sum()/sig[f>=21000].sum()):6.1f} dB")
        print()

    # CIC first stage: 64fs -> 8fs (R=8), order 5, M=1
    print("== CIC sinc^5, decimate 8, from 64fs to 8fs (fs = 44.1k)")
    R, N = 8, 5
    fmod = 64 * FS
    def cic(f):
        x = np.pi * f / fmod
        return np.abs(np.sin(R * x) / (R * np.sin(x))) ** N if f > 0 else 1.0
    for f in (20000, 22050):
        print(f"  droop at {f/1000:.2f} kHz: {20*np.log10(cic(f)):.4f} dB")
    for k in range(1, 4):
        fb = k * 8 * FS
        worst = max(cic(fb - 20000), cic(fb + 20000))
        print(f"  band folding onto 0-20k around {fb/1e3:.1f} kHz: attenuation >= {-20*np.log10(worst):.1f} dB")


if __name__ == "__main__":
    main()
