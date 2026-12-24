# SPDX-License-Identifier: MIT
"""Audibility of a flat (TPDF-dithered) quantisation noise floor against the threshold in quiet (computed here).

Model (stated so it can be attacked). An appended part (end of file) applies the same model to noise-shaped 16-bit output.
- Threshold in quiet: ISO 389-7:2005 Table 1, free field, frontal, median of otologically normal 18-25 y (dB SPL).
- A broadband noise is taken as just detectable at frequency f when the noise power inside one auditory filter
  centred at f equals the pure-tone threshold at f (classic critical-band / power-spectrum model; Fletcher 1940,
  Moore). Filter bandwidth: ERB_N = 24.7 (4.37 f/kHz + 1) Hz (Glasberg and Moore 1990). A 1/3-octave variant is
  also printed (Stuart used ~1/3-octave filters above 1 kHz).
- Calibration: a full-scale sine reaches L_fs dB SPL at the listener.
- TPDF-dithered requantisation to N bits: total noise power = q^2/12 + q^2/6 = q^2/4, white from 0 to fs/2.
  Relative to a full-scale sine (power (2^(N-1) q)^2 / 2): 10 log10((q^2/4) / (2^(2N-2) q^2 / 2)) dB.
Outputs: per-frequency margin (noise in band minus threshold) and the highest L_fs at which no band is above threshold.
Run: python3 noise_vs_threshold.py
"""
import math

ISO389_7 = [  # Hz, dB SPL free field
    (20, 78.5), (25, 68.7), (31.5, 59.5), (40, 51.1), (50, 44.0), (63, 37.5), (80, 31.5), (100, 26.5),
    (125, 22.1), (160, 17.9), (200, 14.4), (250, 11.4), (315, 8.6), (400, 6.2), (500, 4.4), (630, 3.0),
    (750, 2.4), (800, 2.2), (1000, 2.4), (1250, 3.5), (1500, 2.4), (1600, 1.7), (2000, -1.3), (2500, -4.2),
    (3000, -5.8), (3150, -6.0), (4000, -5.4), (5000, -1.5), (6000, 4.3), (6300, 6.0), (8000, 12.6),
    (9000, 13.9), (10000, 13.9), (11200, 13.0), (12500, 12.3), (14000, 18.4), (16000, 40.2), (18000, 73.2),
]


def erb(f):
    return 24.7 * (4.37 * f / 1000 + 1)


def third_oct(f):
    return f * (2 ** (1 / 6) - 2 ** (-1 / 6))


def tpdf_noise_re_fs(nbits):
    """dB of total TPDF requantisation noise relative to a full-scale sine."""
    return 10 * math.log10((1 / 4) / (2 ** (2 * nbits - 2) / 2))


def density_re_fs(nbits, fs):
    """noise spectral density in dB re full-scale sine per Hz, flat over 0..fs/2"""
    return tpdf_noise_re_fs(nbits) - 10 * math.log10(fs / 2)


def margins(nbits, fs, lfs, bw=erb, ceiling=None):
    out = []
    d = density_re_fs(nbits, fs)
    for f, t in ISO389_7:
        if f > fs / 2:
            continue
        lvl = lfs + d + 10 * math.log10(bw(f))
        out.append((f, t, lvl, lvl - t))
    return out


def max_safe_level(nbits, fs, bw=erb):
    # L_fs at which the worst band just reaches threshold
    d = density_re_fs(nbits, fs)
    return min(t - d - 10 * math.log10(bw(f)) for f, t in ISO389_7 if f <= fs / 2)


if __name__ == "__main__":
    print("TPDF requantisation noise re full-scale sine (whole band 0..fs/2):")
    for n in (16, 20, 24):
        print(f"  {n} bit: {tpdf_noise_re_fs(n):7.2f} dB")
    print()
    for fs in (44100, 705600):
        for n in (16, 20, 24):
            d = density_re_fs(n, fs)
            print(f"fs={fs} N={n}: density {d:7.2f} dB re FS sine per Hz; "
                  f"max L_fs with no ERB band above threshold = {max_safe_level(n, fs):6.1f} dB SPL; "
                  f"(1/3-octave criterion {max_safe_level(n, fs, third_oct):6.1f})")
    print()
    for lfs in (105, 110, 115, 120):
        rows = margins(16, 44100, lfs)
        above = [(f, round(m, 1)) for f, t, l, m in rows if m > 0]
        print(f"16-bit TPDF at 44.1k, full scale = {lfs} dB SPL, ERB bands above threshold (f, dB over):", above)
    print()
    rows = margins(16, 44100, 120, third_oct)
    above = [f for f, t, l, m in rows if m > 0]
    print("16-bit, L_fs=120, 1/3-octave criterion: audible from", min(above) if above else None,
          "to", max(above) if above else None, "Hz")
    # listener 10 dB more sensitive than the median (Stuart: SD of MAF about 10 dB; some at -20 dB SPL at 4 kHz)
    for n in (16, 20, 24):
        print(f"{n}-bit 44.1k: max L_fs for a listener 15 dB better than ISO median: {max_safe_level(n, 44100) - 15:6.1f} dB SPL")


# ---- Shaped noise at 16 bits / 44.1 kHz (appended): how far does psychoacoustic shaping move the audible level? ----
# Threshold above 18 kHz is not in ISO 389-7; assumed 85 dB SPL at 20 kHz and 100 dB SPL at 22.05 kHz (consistent with
# the >75 dB SPL thresholds above 20 kHz in Ashihara 2006; an assumption, stated).
import numpy as np

EXT = ISO389_7 + [(20000, 85.0), (22050, 100.0)]


def thr(f):
    fx = np.log10([p[0] for p in EXT]); ty = [p[1] for p in EXT]
    return np.interp(np.log10(np.maximum(f, 20)), fx, ty)


F_WEIGHTED = [2.412, -3.370, 3.937, -4.174, 3.353, -2.205, 1.281, -0.569, 0.0847]  # SoX f-weighted


def ntf_db(coefs, f, fs):
    w = 2 * np.pi * f / fs
    h = np.ones_like(w, dtype=complex)
    for j, c in enumerate(coefs):
        h -= c * np.exp(-1j * w * (j + 1))
    return 20 * np.log10(np.abs(h))


def shaped_max_level(nbits, fs, ntf):
    f = np.linspace(20, fs / 2, 20000)
    d = density_re_fs(nbits, fs)
    return float(np.min(thr(f) - d - ntf(f) - 10 * np.log10(erb(f))))


def gerzon_craven_bound(nbits, fs, cap_db=None):
    """Ideal shaper: noise density follows threshold/ERB, mean of ln|NTF|^2 over 0..fs/2 equal to 0
    (Gerzon-Craven theorem for a minimum-phase NTF). Optional cap: |NTF| never above cap_db (practical limit)."""
    f = np.linspace(1, fs / 2, 44100)
    shape = thr(f) - 10 * np.log10(erb(f))  # dB, target density shape up to a constant
    lo, hi = -200.0, 200.0
    for _ in range(200):  # find offset k so that mean(ntf_dB) = 0 with ntf_dB = min(shape + k, cap)
        k = (lo + hi) / 2
        n = shape + k if cap_db is None else np.minimum(shape + k, cap_db)
        if n.mean() > 0:
            hi = k
        else:
            lo = k
    n = shape + k if cap_db is None else np.minimum(shape + k, cap_db)
    d = density_re_fs(nbits, fs)
    sel = f >= 20
    return float(np.min(thr(f[sel]) - d - n[sel] - 10 * np.log10(erb(f[sel])))), float(n.max())


if __name__ == "__main__":
    print()
    print("Shaped 16-bit noise at 44.1k (ERB criterion; threshold extrapolated above 18 kHz):")
    flat = shaped_max_level(16, 44100, lambda f: np.zeros_like(f))
    fw = shaped_max_level(16, 44100, lambda f: ntf_db(F_WEIGHTED, f, 44100))
    print(f"  flat TPDF: max L_fs {flat:6.1f} dB SPL")
    print(f"  SoX f-weighted 9-tap: max L_fs {fw:6.1f} dB SPL (gain {fw - flat:+.1f} dB)")
    for cap in (None, 40, 30, 20):
        b, mx = gerzon_craven_bound(16, 44100, cap)
        print(f"  ideal threshold-following shaper, |NTF| cap {cap} dB: max L_fs {b:6.1f} dB SPL "
              f"(gain {b - flat:+.1f} dB; peak |NTF| {mx:.1f} dB)")
