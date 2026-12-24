# SPDX-License-Identifier: MIT
"""A model (NOT Chord's unpublished WTA) of 'mostly-sinc' long windows: Tukey windows on a 1,015,808-tap 16FS sinc,
against Kaiser on the same length; transition (-0.1 to -100 dB), stopband, ring extent. Watts states WTA keeps most
coefficients close to sinc with a 12 Hz corner-to--100 dB transition, Kaiser 1M 3 Hz, rectangular ~6 kHz.
Run: python3 wta_like_model.py  (writes wta_like_model.out)
"""
import numpy as np
from scipy.signal.windows import tukey, kaiser

L = 16
FS = 44100.0 * L
N = 1015808 + 1
NF = 1 << 22
OUT = []
P = OUT.append


def analyse(w, fc, label):
    k = np.arange(N) - N // 2
    h = np.sinc(2 * fc / FS * k) * w
    h /= h.sum()
    H = np.abs(np.fft.rfft(h, NF))
    f = np.fft.rfftfreq(NF, 1 / FS)
    d = 20 * np.log10(H / H[0] + 1e-300)
    m = (f > 15000) & (f < 30000)
    fm, dm = f[m], d[m]
    f01 = fm[np.argmax(dm < -0.1)]
    above = np.nonzero(dm > -100)[0]
    f100 = fm[above.max() + 1]
    sb = d[(f > 22050) & (f < 200000)].max()
    a = np.abs(h)
    p = N // 2
    ext = []
    for th in (80, 100, 120):
        idx = np.nonzero(a[:p] > a[p] * 10 ** (-th / 20))[0]
        ext.append((p - idx.min()) / FS * 1e3)
    P(f"  {label:34s} -0.1 dB {f01:9.1f} Hz, -100 dB {f100:9.1f} Hz (transition {f100-f01:7.1f} Hz), "
      f"at 22.05k {d[np.argmin(np.abs(f-22050))]:7.1f} dB, worst >22.05k {sb:7.1f} dB | pre-ring above -80/-100/-120 dB: "
      + " / ".join(f"{e:6.1f}" for e in ext) + " ms")


def main():
    P("# wta_like_model.py output (computed here; a model of 'mostly-sinc' windows, not the WTA itself)")
    P(f"  N = {N} taps at {FS/1e3:.1f} kHz (half-length {N/2/FS*1e3:.0f} ms); FFT {NF}")
    for alpha in (0.05, 0.2, 0.5):
        analyse(tukey(N, alpha), 22030.0, f"Tukey alpha={alpha} (flat {100*(1-alpha):.0f} %)")
    analyse(np.ones(N), 22030.0, "rectangular")
    for beta in (20.0, 40.0):
        analyse(kaiser(N, beta), 22040.0, f"Kaiser beta={beta}")
    print("\n".join(OUT))
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
