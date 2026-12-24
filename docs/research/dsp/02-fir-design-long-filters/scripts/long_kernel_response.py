# SPDX-License-Identifier: MIT
"""Frequency response of million-tap Kaiser, DPSS and Tukey windowed sincs on a 2^24-point grid (topic 02, computed here).

Usage: python3 long_kernel_response.py <which> [ratio]
  which: kaiser:<beta>:<fc_hz> | dpss:<NW>:<fc_hz> | tukey:<r>:<fc_hz>   (fs_in = 44100, ratio default 16)
"""
import sys
import numpy as np

which = sys.argv[1]
R = int(sys.argv[2]) if len(sys.argv) > 2 else 16
FS_IN = 44100.0
FS = FS_IN * R


def windowed(kind, p, fc, R):
    from scipy.signal import windows as sw
    N = R * 65536 - 17  # 1,048,559 at R = 16, odd (Type I)
    n = np.arange(N) - (N - 1) / 2
    h = np.sinc(2 * fc / FS * n)
    if kind == "kaiser":
        w = np.kaiser(N, p)
    elif kind == "dpss":
        # dpss of a million points is too heavy; use the Kaiser approximation's companion: evaluate DPSS via
        # scipy on a decimated grid and interpolate (the window is smooth), documented as an approximation.
        M = 65535
        wd = sw.dpss(M, p, sym=True)
        wd /= wd.max()
        w = np.interp(np.linspace(0, M - 1, N), np.arange(M), wd)
    elif kind == "tukey":
        w = sw.tukey(N, p)
    h = h * w
    return h, N


kind, p, fc = which.split(":")
h, N = windowed(kind, float(p), float(fc), R)
label = f"{kind} p={p} fc={fc} N={N}"

nz = np.count_nonzero(h)
# normalise to unit passband gain at DC: H(0) = sum(h) / R for an interpolator; here use H(0) = 1
g = np.sum(h)  # numpy pairwise sum
h = h / g
NF = 1 << 24
H = np.abs(np.fft.rfft(h, NF))
del h
f = np.arange(len(H)) * FS / NF
dB = 20 * np.log10(np.maximum(H, 1e-300))
print(f"# {label}: N={N} taps, nonzero {nz}, fs={FS:.0f}, grid {FS/NF:.4f} Hz")


def at(fr):
    j = int(round(fr / FS * NF))
    return dB[j]


for fr in (1000, 10000, 20000, 21000, 21025, 22000, 22050, 22100, 24100, 30000):
    print(f"  |H| at {fr:6d} Hz: {at(fr):10.3f} dB")
# -3/-6 dB points
for lvl in (-0.001, -3, -6, -60, -100):
    j = np.nonzero(dB < lvl)[0][0]
    print(f"  first f with |H| < {lvl} dB: {f[j]:.3f} Hz")
pb = f < 20000
print(f"  passband deviation to 20 kHz: max |H-1| = {np.max(np.abs(H[pb]-1)):.3e}")
for A in (60, 100, 140, 180, 200, 220, 240, 260):
    d = 10 ** (-A / 20)
    bad_p = np.nonzero((np.abs(H - 1) > d) & (f < 23000))[0]
    fp = f[bad_p[0] - 1] if len(bad_p) else np.nan
    bad_s = np.nonzero(H > d)[0]
    fs_ = f[bad_s[-1] + 1] if len(bad_s) and bad_s[-1] + 1 < len(f) else np.nan
    print(f"  A={A:3d} dB: passband edge {fp:10.3f} Hz, stopband edge {fs_:10.3f} Hz, transition {fs_-fp:9.3f} Hz,"
          f" D={(fs_-fp)*N/FS:7.2f}")
for lo in (22050, 24100, 30000, 50000):
    m = f >= lo
    jm = np.argmax(dB[m])
    print(f"  max |H| for f >= {lo}: {dB[m].max():8.2f} dB at {f[m][jm]:.1f} Hz; median {np.median(dB[m]):8.2f} dB")
