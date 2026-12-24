# SPDX-License-Identifier: MIT
"""Paired echoes from passband ripple (Wheeler 1939; Dunn 1998; Purifi 2026), measured with a band-limited probe.
A 9-tap Dolph-Chebyshev pulse at 44.1k (140 dB down above ~18.6 kHz) cannot excite band-edge ringing; whatever
remains around it after interpolation, apart from the probe itself, is the filter's passband error in time.
Run: python3 paired_echoes.py   (writes paired_echoes.out)
"""
import numpy as np
from scipy.signal import remez, kaiserord, firwin, hilbert
from scipy.signal.windows import chebwin

L_ = []
P = L_.append
FS0 = 44100.0


def minphase(h, nfft):
    H = np.abs(np.fft.fft(h, nfft))
    c = np.fft.ifft(np.log(np.maximum(H, 1e-15))).real
    w = np.zeros(nfft)
    w[0] = 1
    w[1:nfft // 2] = 2
    w[nfft // 2] = 1
    return np.fft.ifft(np.exp(np.fft.fft(c * w))).real[: h.size]


def minphase_spec(Hmag):
    n = Hmag.size
    c = np.fft.ifft(np.log(np.maximum(Hmag, 1e-15))).real
    w = np.zeros(n)
    w[0] = 1
    w[1:n // 2] = 2
    w[n // 2] = 1
    return np.exp(np.fft.fft(c * w))


def probe_test_min(h, L, label, nfft):
    """minimum-phase version of h vs minimum-phase version of the same magnitude with the 0-20k ripple removed"""
    fs = FS0 * L
    p = chebwin(9, at=140)
    p /= p.sum()
    x = np.zeros(9 * L)
    x[::L] = p
    X = np.fft.fft(x, nfft)
    Hm = np.abs(np.fft.fft(h, nfft))
    Hm /= Hm[0]
    ff = np.abs(np.fft.fftfreq(nfft, 1 / fs))
    Hr = np.where(ff < 20000, 1.0, Hm)
    y = np.fft.ifft(X * minphase_spec(Hm) * L).real
    yr = np.fft.ifft(X * minphase_spec(Hr) * L).real
    r = y - yr
    k0 = int(np.argmax(np.abs(y)))
    env = np.abs(hilbert(r))
    t = (np.arange(nfft) - k0) / fs * 1e3
    t = np.where(t > nfft / fs * 1e3 / 2, t - nfft / fs * 1e3, t)
    edB = 20 * np.log10(env / np.abs(y[k0]) + 1e-300)
    out = []
    for side, m in (("pre", t < -0.15), ("post", t > 0.15)):
        i = np.argmax(np.where(m, edB, -999))
        out.append(f"{side} {edB[i]:7.1f} dB at {t[i]:+7.2f} ms")
    P(f"  {label:52s} (min-phase vs ripple-free min-phase) | largest residual: " + "; ".join(out))


def probe_test(h, L, label, nfft):
    fs = FS0 * L
    p = chebwin(9, at=140)
    p /= p.sum()
    x = np.zeros(9 * L)
    x[::L] = p
    X = np.fft.rfft(x, nfft)
    Hh = np.fft.rfft(h, nfft)
    g0 = np.abs(Hh[0]) / L
    Y = X * Hh / (g0 * L) * L
    f = np.fft.rfftfreq(nfft, 1 / fs)
    # reference: the probe through an ideal brickwall at 22.05k, with the filter's own bulk delay removed
    y = np.fft.irfft(Y, nfft)
    k0 = int(np.argmax(np.abs(y)))
    # reference: same phase as the filter, magnitude exactly 1 below 22.05k (isolates the magnitude error)
    Yref = X * L * np.exp(1j * np.angle(Hh)) * (f < FS0 / 2)
    yref = np.fft.irfft(Yref, nfft)
    r = y - yref
    env = np.abs(hilbert(r))
    pk = np.abs(y[k0])
    t = (np.arange(nfft) - k0) / fs * 1e3
    t = np.where(t > nfft / fs * 1e3 / 2, t - nfft / fs * 1e3, t)
    edB = 20 * np.log10(env / pk + 1e-300)
    guard = np.abs(t) > 0.15
    out = []
    for side, m in (("pre", (t < 0) & guard), ("post", (t > 0) & guard)):
        if not m.any():
            continue
        i = np.argmax(np.where(m, edB, -999))
        out.append(f"{side} {edB[i]:7.1f} dB at {t[i]:+7.2f} ms")
    # passband ripple of the filter itself
    Hn = np.abs(Hh) / np.abs(Hh[0])
    pb = f < 20000
    rip = 20 * np.log10(Hn[pb].max()) , 20 * np.log10(Hn[pb].min())
    P(f"  {label:52s} ripple(0-20k) +{rip[0]:.2e}/{rip[1]:.2e} dB | largest residual: " + "; ".join(out))


def main():
    P("# paired_echoes.py output (computed here)")
    P("\n## Rule: ripple delta*cos(2 pi f tau) -> echoes of delta/2 at +-tau (linear phase); one echo of delta (minimum phase)")
    for r in (0.2, 0.035, 0.01, 0.005, 0.002, 0.001, 0.0001, 0.00001, 1.5e-7):
        d = 10 ** (r / 20) - 1
        P(f"  ripple +-{r:g} dB -> delta {d:.3e} -> each echo {20*np.log10(d/2):7.1f} dB (pair), single echo {20*np.log10(d):7.1f} dB")
    P("\n## Probe measurements (9-tap Dolph-Chebyshev 140 dB probe at 44.1k; residual = output - (same phase, unit magnitude to 22.05k); below about -160 dB is the method's floor)")
    nf = 1 << 18
    # 1. Purifi-like Parks-McClellan, 225 taps at 88.2k, +-0.01 dB / 120 dB
    dp = 10 ** (0.01 / 20) - 1
    ds = 10 ** (-120 / 20)
    h1 = remez(225, [0, 20000, 22050, 44100], [1, 0], weight=[1, dp / ds], fs=88200, maxiter=200)
    probe_test(h1 * 2, 2, "Parks-McClellan 225 taps @88.2k, weights for 0.01/120", nf)
    probe_test_min(h1 * 2, 2, "  same, minimum phase", nf)
    h1b = remez(227, [0, 20000, 22050, 44100], [1, 0], weight=[1, 1], fs=88200, maxiter=200)
    probe_test(h1b * 2, 2, "Parks-McClellan 227 taps @88.2k, equal weights", nf)
    # 2. Kaiser windowed sincs (passband ripple ~ stopband ripple)
    for A in (100, 150):
        N, beta = kaiserord(A, 2050 / 44100)
        N |= 1
        h = firwin(N, 21025, window=("kaiser", beta), fs=88200) * 2
        probe_test(h, 2, f"Kaiser windowed sinc {A} dB, {N} taps @88.2k", nf)
        probe_test_min(h, 2, f"  same, minimum phase", nf)
    out = "\n".join(L_)
    print(out)
    open(__file__.replace(".py", ".out"), "w").write(out + "\n")


if __name__ == "__main__":
    main()
