# SPDX-License-Identifier: MIT
"""Does the window alone set the ripple-echo level, or the length too? (computed here)
Windowed sincs at 352.8k (8 samples per zero crossing), -6 dB at 22.05 kHz, same window at growing length; echo by echo_levels.py's
zero-leakage probe (17 kHz edge).  The half-length k_end is chosen so that the sinc is at a crest (k_end = 4 mod 8) or at a zero
(k_end = 0 mod 8) on the last tap, because that phase changes the result.  The Chebyshev window is computed in long double as well as by scipy.
Run: python3 echo_length.py
"""
import numpy as np
import scipy.fft as sf
from scipy.signal.windows import chebwin
import echo_levels as e

FS = 352800.0
CREST = (300, 604, 1204, 2404, 4804, 9604, 16380)
ZERO = (304, 600, 1200, 2400, 4800, 9600, 16384)
FIRST = (300, 600, 1200, 2400, 4800, 9600, 16383)          # the lengths of the first version of this script: mixed phases


def cheb_ld(n, at):
    """Dolph-Chebyshev, odd n, in 80-bit arithmetic: W(k) = T_{n-1}(x0 cos(pi k/n)), inverse DFT"""
    L = np.longdouble; o = L(n - 1)
    x = np.cosh(np.arccosh(L(10) ** (L(at) / 20)) / o) * np.cos(L(np.pi) * np.arange(n) / n + L(1.2246467991473532e-16) * np.arange(n) / n)
    p = np.where(np.abs(x) <= 1, np.cos(o * np.arccos(np.clip(x, -1, 1))), np.cosh(o * np.arccosh(np.maximum(np.abs(x), 1))))
    w = sf.fft(p).real; m = (n + 1) // 2
    w = np.concatenate([w[m - 1:0:-1], w[:m]]); return w / w.max()


def main():
    rows = []
    def P(s): rows.append(s); print(s, flush=True)
    P("# echo_length.py output (computed here): largest echo, dB re the probe's peak; numeric floor about -300 dB")
    W = (("Kaiser b=9", lambda n: np.kaiser(n, 9.0)), ("Kaiser b=14", lambda n: np.kaiser(n, 14.0)), ("Lanczos", lambda n: np.sinc(np.linspace(-1, 1, n + 2)[1:-1])),
         ("Hann", lambda n: np.hanning(n + 2)[1:-1]), ("Chebyshev 120, scipy", lambda n: chebwin(n, 120)), ("Chebyshev 120, 80-bit", lambda n: cheb_ld(n, 120).astype(float)))
    for tag, ks in (("sinc at a CREST on the last tap", CREST), ("sinc at a ZERO on the last tap", ZERO), ("first version's lengths (crest, zero x5, 0.38 of crest)", FIRST)):
        P(f"\n## {tag}"); P(f"{'taps':24s}" + "".join(f"{2*k+1:>9d}" for k in ks))
        for nm, w in W:
            P(f"{nm:24s}" + "".join(f"{e.echoes(np.sinc(np.arange(-k, k + 1) / 8.0) * w(2 * k + 1), FS, 1, 14000, 17000, 1 << 20)[1][1][0]:9.1f}" for k in ks))
    P("\n## Chebyshev 120 dB: last tap and its neighbour re the centre; largest difference scipy - 80-bit")
    for k in (300, 2400, 9600, 16383):
        n = 2 * k + 1; a = chebwin(n, 120); b = cheb_ld(n, 120)
        P(f"  {n:6d} taps: scipy {a[0]:.3e} / {a[1]:.3e}; 80-bit {float(b[0]):.3e} / {float(b[1]):.3e}; max difference {float(np.abs(a - b).max()):.1e}")
    open(__file__.replace(".py", ".out"), "w").write("\n".join(rows) + "\n")


if __name__ == "__main__":
    main()
