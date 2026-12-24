# SPDX-License-Identifier: MIT
"""Passband-ripple echoes of windowed-sinc and equiripple filters, without a probe floor (computed here).
The probe is defined in frequency and is EXACTLY zero above its band edge, so a filter's transition and stopband
cannot leak into the residual.  With A = |H| (DC = 1) and D = ln A inside the probe band:
  linear phase   residual = P (A - 1)
  phase blend p  residual = P (A exp(j (1-p) Hilbert{D}) - 1)   (p = 1 linear, 0 minimum; the band-edge dispersion,
                 which is not an echo, is left out because D is set to 0 outside the band)
Echo level = residual envelope / probe peak, outside +-GUARD ms.
Run: python3 echo_levels.py
"""
import numpy as np
from scipy.signal import remez
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)

GUARD = 0.30


def probe(f, flat, edge):
    """1 to `flat`, smooth (Kaiser-Bessel integral, 160 dB) fall to exactly 0 at `edge`"""
    n = 4001
    w = np.kaiser(n, 17.0)
    c = np.concatenate([[0.0], np.cumsum(w)]) / w.sum()
    x = np.clip((f - flat) / (edge - flat), 0, 1)
    return 1.0 - np.interp(x, np.linspace(0, 1, n + 1), c)


def echoes(h, fs, p, flat, edge, nfft):
    H = np.abs(np.fft.rfft(h, nfft)); A = H / H[0]
    f = np.arange(A.size) * fs / nfft
    band = f <= edge
    A = np.where(band, A, 1.0)
    rip = 20 * np.log10(np.abs(A[f <= flat]).max()), 20 * np.log10(np.abs(A[f <= flat]).min())
    if p == 1:
        R = (A - 1.0).astype(complex)
    else:
        D = np.log1p(A - 1.0)
        c = np.fft.irfft(D, nfft)
        c[1:nfft // 2] *= 2; c[nfft // 2 + 1:] = 0
        phi = np.imag(np.fft.rfft(c))
        R = np.expm1(D + 1j * (1 - p) * phi)
    Pf = probe(f, flat, edge)
    pk = Pf.sum() * 2 - Pf[0]
    # analytic signal: one-sided spectrum
    Z = np.zeros(nfft, complex); Z[: f.size] = 2 * Pf * R; Z[0] /= 2
    env = np.abs(np.fft.ifft(Z)) * nfft / pk
    t = np.arange(nfft) / fs * 1e3
    t[nfft // 2:] -= nfft / fs * 1e3
    res = []
    for m in (t < -GUARD, t > GUARD):
        i = np.argmax(np.where(m, env, 0)); res.append((20 * np.log10(env[i] + 1e-300), t[i]))
    return rip, res


def show(name, h, fs, p, nfft=1 << 20):
    s = f"{name:26s}"
    for flat, edge in ((14000, 17000), (18500, 20000)):
        rip, r = echoes(h, fs, p, flat, edge, nfft)
        s += f" | to {edge/1e3:.0f}k: ripple {rip[0]:+.1e}/{rip[1]:+.1e} dB pre {r[0][0]:6.1f} @{r[0][1]:8.2f} post {r[1][0]:6.1f} @{r[1][1]:7.2f} ms"
    P(s)


def main():
    P("# echo_levels.py output (computed here); probe exactly zero above 17 or 20 kHz; numeric floor about -300 dB")
    L, FS = 16, 44100.0
    fs = L * FS
    P("\n## check against closed form: ripple 1 + d cos(2 pi f tau), d = 1e-6, tau = 1 ms: pair at 20log10(d/2) = -126.0 dB, single at -120.0 dB")
    f = np.arange((1 << 19) + 1) * fs / (1 << 20)
    A = 1 + 1e-6 * np.cos(2 * np.pi * f * 1e-3)
    h = np.fft.irfft(A, 1 << 20)
    show("test ripple, linear", h, fs, 1); show("test ripple, minimum", h, fs, 0)
    P("\n## topic 05's two windowed sincs (its script passband_ripple_echoes.py) at 352.8 kHz, and two chip-like equiripple designs")
    k = np.arange(32767) - 16383
    show("LONG Kaiser b=14, 32767", np.sinc(2 * 21025 / 352800 * k) * np.kaiser(32767, 14), 352800.0, 1)
    k = np.arange(601) - 300
    show("SHORT Kaiser b=9, 601", np.sinc(2 * 22050 / 352800 * k) * np.kaiser(601, 9), 352800.0, 1)
    h = remez(225, [0, 20000, 22050, 44100], [1, 0], weight=[1, 1151], fs=88200, maxiter=200)
    show("PM 225, .01 dB/120 dB", h, 88200.0, 1); show("  minimum phase", h, 88200.0, 0)
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
