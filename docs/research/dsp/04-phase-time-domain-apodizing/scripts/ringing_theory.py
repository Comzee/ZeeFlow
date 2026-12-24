# SPDX-License-Identifier: MIT
"""Ringing theory: envelope laws for transition shapes, Gibbs, step overshoot of real designs (linear, minimum
phase, apodizing, slow, Gaussian), and the two-frequency beat of an equiripple filter's tail.
Run: python3 ringing_theory.py   (writes ringing_theory.out)
"""
import numpy as np
from scipy.special import sici, erf
from scipy.signal import firwin, kaiserord, remez


def minphase_cep(h, nfft):
    H = np.abs(np.fft.fft(h, nfft))
    c = np.fft.ifft(np.log(np.maximum(H, 1e-16))).real
    u = np.zeros(nfft); u[0] = 1; u[1:nfft // 2] = 2; u[nfft // 2] = 1
    return np.fft.ifft(np.exp(np.fft.fft(c * u))).real[: h.size]


def kaiser_lp(fs, fp, fst, A):
    N, beta = kaiserord(A, (fst - fp) / (fs / 2))
    N |= 1
    return firwin(N, (fp + fst) / 2, window=("kaiser", beta), fs=fs)


def step_stats(h, fs):
    s = np.cumsum(h) / np.sum(h)
    over = s.max() - 1.0
    under = -s.min()
    # 10-90 % rise time
    i10 = np.argmax(s >= 0.1); i90 = np.argmax(s >= 0.9)
    # time from first exceeding 0.5 to the overshoot peak
    return over, under, (i90 - i10) / fs


def main():
    L = []
    P = L.append
    P("# ringing_theory.py output (computed here)")
    si_pi = sici(np.pi)[0]
    P(f"\n## Gibbs: overshoot of a truncated Fourier series / ideal low-pass step = Si(pi)/pi - 1/2 = {si_pi/np.pi-0.5:.6f} of the jump")
    P(f"   peak of the step response = {0.5+si_pi/np.pi:.6f} (i.e. {20*np.log10(0.5+si_pi/np.pi):.3f} dB), at t = 1/(2 fc) after the edge")
    P(f"   first undershoot after it = Si(2pi)/pi + 1/2 = {sici(2*np.pi)[0]/np.pi+0.5:.6f}; pre-edge undershoot = {-(sici(np.pi)[0]/np.pi-0.5):.6f}")

    P("\n## Envelope of the ringing for three transition shapes, same 10-90 % transition width (fc = 21025 Hz, W = 2050 Hz)")
    P("h(t) = 2 fc sinc(2 fc t) G(t);  envelope relative to h(0) <= |G(t)| / (2 pi fc t)")
    fc, W = 21025.0, 2050.0
    # widths: linear ramp total width D_lin has 10-90 % width 0.8 D_lin; raised cosine full width D_rc has 10-90 %
    # width D_rc * (1 - 2 asin(0.8)/pi)... compute numerically; Gaussian sigma: 10-90 % = 2*1.28155 sigma
    def rc_1090(D):
        f = np.linspace(-D / 2, D / 2, 200001)
        T = 0.5 * (1 + np.sin(np.pi * f / D))  # rising raised-cosine transition
        return f[np.argmax(T >= 0.9)] - f[np.argmax(T >= 0.1)]
    D_lin = W / 0.8
    D_rc = W / (rc_1090(1.0))
    sig = W / (2 * 1.2815516)
    ts = np.array([0.25, 0.5, 1, 2, 3, 5, 10]) * 1e-3
    G_lin = np.abs(np.sinc(D_lin * ts))
    G_rc = np.abs(np.cos(np.pi * D_rc * ts) / (1 - 4 * D_rc ** 2 * ts ** 2))
    G_g = np.exp(-2 * np.pi ** 2 * sig ** 2 * ts ** 2)
    base = 1 / (2 * np.pi * fc * ts)
    P("t (ms):          " + "  ".join(f"{t*1e3:6g}" for t in ts))
    P("no window (dB):  " + "  ".join(f"{20*np.log10(b):6.1f}" for b in base))
    for nm, G, extra in [("linear ramp", G_lin, f"D={D_lin:.0f} Hz, envelope ~ t^-2 (bounded by 1/(2 pi^2 fc D t^2))"),
                         ("raised cosine", G_rc, f"D={D_rc:.0f} Hz, envelope ~ t^-3"),
                         ("Gaussian (erf)", G_g, f"sigma={sig:.0f} Hz, envelope exp(-2 pi^2 sigma^2 t^2)/t")]:
        # use the bound of the oscillating G for the first two (upper envelope)
        if nm == "linear ramp":
            Gb = np.minimum(1, 1 / (np.pi * D_lin * ts))
        elif nm == "raised cosine":
            Gb = np.minimum(1, 1 / np.abs(1 - 4 * D_rc ** 2 * ts ** 2))
        else:
            Gb = G_g
        P(f"{nm:15s}  " + "  ".join(f"{20*np.log10(max(b*g,1e-300)):6.1f}" for b, g in zip(base, Gb)) + f"   ({extra})")
    P("(the linear and raised-cosine rows are upper envelopes of an oscillating G)")

    P("\n## Two-frequency beat in the tail: linear-ramp transition 21.5-22.05 kHz (Adobe Audition 1.5-like)")
    P("sinc(2 fc t) * sinc(D t) = [cos(2 pi (fc - D/2) t) - cos(2 pi (fc + D/2) t)] / (2 pi^2 fc D t^2): beats between the two band edges")
    fs = 352800.0
    fcb, Db = 21775.0, 550.0
    n = np.arange(-int(0.05 * fs), int(0.05 * fs) + 1)
    tt = n / fs
    h = 2 * fcb / fs * np.sinc(2 * fcb * tt) * np.sinc(Db * tt)  # linear-ramp transition 21.5-22.05k, 100 ms long
    for t0, t1 in [(2.0, 3.5), (20, 30)]:
        seg = h[(tt > -t1 * 1e-3) & (tt < -t0 * 1e-3)]
        S = np.abs(np.fft.rfft(seg * np.hanning(seg.size), 1 << 20))
        f = np.fft.rfftfreq(1 << 20, 1 / fs)
        band = (f > 19000) & (f < 25000)
        fb, Sb = f[band], S[band]
        pk = [i for i in range(1, Sb.size - 1) if Sb[i] > Sb[i - 1] and Sb[i] >= Sb[i + 1]]
        pk = sorted(pk, key=lambda i: -Sb[i])[:2]
        P(f"  linear-ramp transition 21.5-22.05k: two strongest spectral peaks of the pre-tail {t0}-{t1} ms early: {sorted(round(fb[i]) for i in pk)} Hz")
    from scipy.signal import firwin as _fw
    hk = kaiser_lp(fs, 21500, 22050, 120)
    c = hk.size // 2
    seg = hk[c - int(0.0035 * fs): c - int(0.002 * fs)]
    S = np.abs(np.fft.rfft(seg * np.hanning(seg.size), 1 << 20)); f = np.fft.rfftfreq(1 << 20, 1 / fs)
    band = (f > 19000) & (f < 25000)
    P(f"  Kaiser (smooth transition) 21.5-22.05k, same window of its pre-tail: single peak at {f[band][np.argmax(S[band])]:.0f} Hz")

    P("\n## Step response overshoot and 10-90 % rise of real designs (44.1k source, at 705.6k unless noted)")
    fs = 705600.0
    cases = {}
    cases["ideal sinc truncated (rect window), 20k taps"] = (lambda n: np.sinc(2 * 21025 / fs * (np.arange(n) - n // 2)))(20001)
    cases["Kaiser 120 dB 20.0-22.05k"] = kaiser_lp(fs, 20000, 22050, 120)
    cases["Kaiser 120 dB 21.0-22.05k"] = kaiser_lp(fs, 21000, 22050, 120)
    cases["half-band 20.0-24.1k, 100 dB"] = kaiser_lp(fs, 20000, 24100, 100)
    cases["apodizing 18.5-22.05k, 120 dB"] = kaiser_lp(fs, 18500, 22050, 120)
    cases["slow 15.7-28.2k, 90 dB"] = kaiser_lp(fs, 15750, 28180, 90)
    cases["very slow 10-40k, 80 dB"] = kaiser_lp(fs, 10000, 40000, 80)
    for nm in list(cases):
        if nm.startswith("Kaiser 120 dB 20.0") or nm.startswith("apodizing") or nm.startswith("slow") or nm.startswith("half"):
            cases[nm + " [minimum phase]"] = minphase_cep(cases[nm], 1 << 20)
    # Gaussian low-pass with -3 dB at 20 kHz: H = exp(-f^2/(2 s^2)), s = 20000/sqrt(2 ln 10^(3/20)*... )
    s3 = 20000 / np.sqrt(2 * np.log(10 ** (3 / 20)) * 1)  # -3 dB: f^2/(2 s^2) = 0.3454 nepers... see below
    s3 = 20000 / np.sqrt(2 * 3 / 20 * np.log(10))
    t = (np.arange(4001) - 2000) / fs
    g = np.exp(-2 * np.pi ** 2 * s3 ** 2 * t ** 2)
    cases["Gaussian, -3 dB at 20 kHz"] = g
    P(f"  (Gaussian: sigma_f = {s3:.0f} Hz; its gain at 22.05k {-(22050/s3)**2/2*20/np.log(10):.2f} dB, at 24.1k {-(24100/s3)**2/2*20/np.log(10):.2f} dB, -100 dB at {s3*np.sqrt(2*100/20*np.log(10))/1e3:.1f} kHz)")
    for nm, h in cases.items():
        ov, un, rise = step_stats(h, fs)
        P(f"  {nm:48s} overshoot {100*ov:6.2f} %  pre-undershoot {100*un:6.2f} %  rise 10-90 % {rise*1e6:6.1f} us")
    P(f"  (reference: a 1st-order 10-90 % rise is 0.35/f_3dB; for 20 kHz that is {0.35/20000*1e6:.1f} us)")
    out = "\n".join(L)
    print(out)
    open(__file__.replace(".py", ".out"), "w").write(out + "\n")


if __name__ == "__main__":
    main()
