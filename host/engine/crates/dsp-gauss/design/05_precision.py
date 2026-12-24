# SPDX-License-Identifier: MIT
"""Study 5. The Rust designs against 40-digit arithmetic (mpmath).

The whole conversion (exact magnitude, logarithm, cepstrum, phase, inverse transform) is done again here with 40 digits.
Then the finished 64-bit taps are put through a long-double transform and compared with the formula for the magnitude.
Run: python3 -I 05_precision.py [quick]   (needs the program below)
"""
import os, subprocess, sys, tempfile
import numpy as np, mpmath as mp
mp.mp.dps = 40
BELL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../target/release/examples/bell")   # cargo build --release -p dsp-gauss --example bell
def taps(name, fs, fo):
    with tempfile.TemporaryDirectory() as d:
        s = subprocess.run([BELL, "taps", name, str(fs), str(fo), d + "/t"], capture_output=True, text=True, check=True).stdout.split()
        return np.fromfile(d + "/t"), int(s[2]), float(s[8])
def fft(a, sign):                            # radix 2 on object arrays
    n = len(a)
    if n == 1: return a
    e, o = fft(a[::2], sign), fft(a[1::2], sign)
    o = o * W[sign][:: len(W[sign]) * 2 // n][: n // 2]
    return np.concatenate([e + o, e - o])
W = {}
st = mp.mpf(256 - 2 / 2) / (2 * mp.mpf("7.843")); width = 1 / (mp.pi * st); cut = mp.mpf(27) / 32; F = mp.mpf("5e-17")   # family.rs at 2 taps per sample, and phase.rs
Phi = lambda z: mp.erfc(z / mp.sqrt(2)) / 2
E = lambda x: Phi((x - cut) / width) - Phi((x + cut) / width)
def exact(q, span, over=4, build=1024, density=2):
    m = span * over
    for s in (1, -1): W[s] = np.array([mp.expjpi(s * mp.mpf(2 * k) / m) for k in range(m // 2)], dtype=object)
    mag = [E(mp.mpf(2 * k) / span) for k in range(m // 2 + 1)]
    lg = np.array([mp.log(mag[min(k, m - k)] + F) for k in range(m)], dtype=object)
    c = np.array([mp.re(v) / m for v in fft(lg, 1)], dtype=object)
    c[1:m // 2] *= 2; c[m // 2 + 1:] = mp.mpf(0)
    delay = sum(n * c[n] for n in range(m // 2 + 1))
    delay = mp.nint(delay * 2**20) / 2**20   # as in phase.rs
    P = fft(c, -1); K = span // build; n = build * density
    S = [mag[k * K] * mp.expj(q * (mp.im(P[k * K]) + 2 * mp.pi * k * K / m * delay)) for k in range(build * 56 // 100)]
    tab = [mp.cospi(mp.mpf(2 * i) / n) for i in range(n)]
    re, im = [mp.re(s) for s in S], [mp.im(s) for s in S]
    def at(i):                               # h at time i / density samples
        return (re[0] + 2 * mp.fsum(re[k] * tab[k * i % n] - im[k] * tab[(k * i - n // 4) % n] for k in range(1, len(S)))) / n
    return at
db = lambda x: float(20 * mp.log10(abs(x) + mp.mpf(10) ** -60))
exacts = {}
for name, q in (("bell-gentle-minimum", mp.mpf(1)), ("bell-gentle-blend", mp.mpf(1) / 4)):
    h, up, centre = taps(name, 44100, 88200)
    at = exact(q, 4096)
    idx = range(0, len(h), 3 if "quick" not in sys.argv else 40)
    err = max(abs(mp.mpf(float(h[i])) - 2 * at(i - int(centre))) for i in idx)
    print(f"{name}: {len(h)} taps; largest difference from the 40-digit taps {db(err):.1f} dB re full scale")
    out = [max(db(at(i0 + j)) for j in range(6)) for i0 in (-int(centre) - 6, len(h) - int(centre))]
    print(f"   just outside the kept part: before {out[0]:.1f} dB, after {out[1]:.1f} dB")
    if q == 1:
        far = exact(q, 8192)
        print(f"   twice the cepstrum's length changes the exact taps by {db(max(abs(far(i) - at(i)) for i in range(-20, 200, 7))):.1f} dB")
    if q == 1: print(f"   loudest value more than 7.5 samples before low frequencies arrive, that is before the filter begins: {max(db(at(i)) for i in range(-120, -15)) - max(db(at(i)) for i in range(-10, 10)):.1f} dB re the peak")

print("\nMagnitude of the finished taps, 44.1 -> 705.6 kHz, long-double transform, against the formula")
L = np.longdouble
from scipy.special import ndtr
def response(h, x, up):                      # x in source Nyquists
    n = np.arange(len(h)).astype(L); return np.array([abs(np.sum(h * np.cos(np.arccos(L(-1)) * n * v / up)) - 1j * np.sum(h * np.sin(np.arccos(L(-1)) * n * v / up))) for v in x]) / up
GENTLE = (256 - 2 / 16) / (2 * 7.843), 27 / 32
for name, sig, c in (("bell-long", (512 - 2 / 16) / (2 * 8.0154), .930272), ("bell-clean", (160 - 2 / 16) / (2 * 6.3873), .88), ("bell-gentle-linear", *GENTLE), ("bell-gentle-blend", *GENTLE), ("bell-gentle-minimum", *GENTLE)):
    h, up, _ = taps(name, 44100, 705600); w = 1 / (np.pi * sig)
    x = np.concatenate([np.linspace(0, c + 9 * w, 150), np.linspace(1.05, 16, 60)]).astype(L)
    H = response(h.astype(L), x, up); T = ndtr((c - x.astype(float)) / w); p = x < c - 7 * w
    print(f"{name:20} pass band within {float(np.abs(20*np.log10(H[p])).max()):.1e} dB of flat; largest error anywhere {float(20*np.log10(np.abs(H-T).max())):.1f} dB; stop band {float(20*np.log10(H[x>1.04].max())):.1f} dB")
