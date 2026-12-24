# SPDX-License-Identifier: MIT
"""Apodizing in practice: a 44.1k 'recording' of a click made by three ADC decimation filters, reconstructed to
705.6k by a menu of reconstruction filters modelled on published corner numbers, and the system's pre-/post-response.
Also the 96k case (taper from 20 to 40 kHz).
Run: python3 apodizing_examples.py    (writes apodizing_examples.out)
All filters are models (Kaiser designs to the published band edges), not the vendors' coefficients.
"""
import numpy as np
from scipy.signal import firwin, kaiserord, freqz

FS = 705600.0


def kaiser_lp(fs, fp, fst, A, N=None):
    n, beta = kaiserord(A, (fst - fp) / (fs / 2))
    n = (N or n) | 1
    return firwin(n, (fp + fst) / 2, window=("kaiser", beta), fs=fs)


def minphase_cep(h, nfft):
    H = np.abs(np.fft.fft(h, nfft))
    c = np.fft.ifft(np.log(np.maximum(H, 1e-16))).real
    u = np.zeros(nfft); u[0] = 1; u[1:nfft // 2] = 2; u[nfft // 2] = 1
    return np.fft.ifft(np.exp(np.fft.fft(c * u))).real[: h.size]


def gains(h, fs, fr):
    w, H = freqz(h, worN=np.array(fr, float), fs=fs)
    H0 = np.abs(np.sum(h))
    return 20 * np.log10(np.abs(H) / H0 + 1e-300)


def conv(a, b):
    n = 1 << int(np.ceil(np.log2(a.size + b.size)))
    return np.fft.irfft(np.fft.rfft(a, n) * np.fft.rfft(b, n), n)[: a.size + b.size - 1]


def stats(y, fs, lobe_s=1 / 44100):
    pk = int(np.argmax(np.abs(y)))
    a = np.abs(y) / np.abs(y[pk])
    e = y ** 2
    lobe = int(lobe_s * fs)
    pre_e = 10 * np.log10(e[: max(pk - lobe, 1)].sum() / e.sum() + 1e-300)
    post_e = 10 * np.log10(e[pk + lobe:].sum() / e.sum() + 1e-300)
    ext = {}
    for th in (-60, -80, -100):
        idx = np.nonzero(a[:pk] > 10 ** (th / 20))[0]
        ext[("pre", th)] = (pk - idx.min()) / fs * 1e3 if idx.size else 0.0
        idx = np.nonzero(a[pk:] > 10 ** (th / 20))[0]
        ext[("post", th)] = idx.max() / fs * 1e3 if idx.size else 0.0
    return pre_e, post_e, ext


def recording(hadc):
    """samples at 44.1k of a click through the ADC filter (sampled on the grid), zero-stuffed back to 705.6k"""
    c = hadc.size // 2
    x = np.zeros(hadc.size)
    x[c % 16::16] = hadc[c % 16::16] * 16
    return x


def main():
    L = []
    P = L.append
    P("# apodizing_examples.py output (computed here; all filters are models to published band edges)")
    adcs = {
        "ADC-hb (chip half-band 20-24.1k, 100 dB)": kaiser_lp(FS, 20000, 24100, 100),
        "ADC-sharp (20-22.05k, 120 dB)": kaiser_lp(FS, 20000, 22050, 120),
        "ADC-narrow (21.5-22.05k, 120 dB, Audition-like)": kaiser_lp(FS, 21500, 22050, 120),
    }
    rec = {}
    lin_apod = kaiser_lp(FS, 20000, 22050, 120)
    rec["R1 non-apodizing half-band 20-24.1k (chip 'sharp')"] = kaiser_lp(FS, 20000, 24100, 100)
    rec["R2 Nyquist-centred narrow 21.8-22.3k (sinc-Ll-like, shortened)"] = kaiser_lp(FS, 21800, 22300, 120)
    rec["R3 linear apodizer 20.0-22.05k (null at fs/2)"] = lin_apod
    rec["R4 linear apodizer 18.4-22.05k (WM8741 R4 edges)"] = kaiser_lp(FS, 18400, 22050, 110)
    rec["R5 minimum-phase apodizer 20.0-22.05k (Meridian-like)"] = minphase_cep(lin_apod, 1 << 20)
    rec["R6 linear slow 15.7-28.2k, 82 dB (ESS lin slow edges)"] = kaiser_lp(FS, 15750, 28180, 82)
    rec["R7 minimum-phase slow 16.0-28.0k (Ayre Listen-like)"] = minphase_cep(kaiser_lp(FS, 16000, 28000, 90), 1 << 18)
    rec["R8 sinc-Mx-like narrow at 21.025k (20.9-21.15k, 150 dB)"] = kaiser_lp(FS, 20900, 21150, 150)

    P("\n## Reconstruction filters alone: gain (dB) at 10k, 18k, 20k, 21k, 22.05k, and the image of 19.1k at 25k")
    for nm, h in rec.items():
        g = gains(h, FS, [10000, 18000, 20000, 21000, 22050, 25000])
        P(f"  {nm:62s} " + " ".join(f"{x:8.2f}" for x in g) + f"   ({h.size} taps)")

    for an, hadc in adcs.items():
        x = recording(hadc)
        P(f"\n## Recording made by {an}")
        P("   reconstruction                                                 pre-E   post-E | pre >-60/-80/-100 dB (ms) | post >-60/-80/-100 dB (ms)")
        for nm, h in rec.items():
            y = conv(x, h)
            pre_e, post_e, ext = stats(y, FS)
            P(f"   {nm:62s} {pre_e:6.1f} {post_e:6.1f} | {ext[('pre',-60)]:6.2f} {ext[('pre',-80)]:6.2f} {ext[('pre',-100)]:6.2f} | "
              f"{ext[('post',-60)]:6.2f} {ext[('post',-80)]:6.2f} {ext[('post',-100)]:6.2f}")

    P("\n## 96k source: ADC sharp 40-48k (120 dB); reconstruction Nyquist-type 44-52k vs Craven-style taper 20-40k (lin and min)")
    x96 = None
    hadc = kaiser_lp(FS, 40000, 48000, 120)
    c = hadc.size // 2
    x = np.zeros(hadc.size); x[c % 8::8] = hadc[c % 8::8] * 8
    taper = kaiser_lp(FS, 20000, 40000, 120)
    for nm, h in [("Nyquist-type 44-52k", kaiser_lp(FS, 44000, 52000, 120)),
                  ("taper 20-40k linear", taper), ("taper 20-40k minimum phase", minphase_cep(taper, 1 << 18))]:
        y = conv(x, h)
        pre_e, post_e, ext = stats(y, FS, lobe_s=1 / 96000)
        g = gains(h, FS, [10000, 20000, 30000, 40000, 48000])
        P(f"   {nm:30s} gain 10/20/30/40/48k: " + " ".join(f"{v:7.2f}" for v in g) +
          f" | pre-E {pre_e:6.1f} post-E {post_e:6.1f} | pre >-60/-100 {ext[('pre',-60)]:.3f}/{ext[('pre',-100)]:.3f} ms | post >-60/-100 {ext[('post',-60)]:.3f}/{ext[('post',-100)]:.3f} ms")
    out = "\n".join(L)
    print(out)
    open(__file__.replace(".py", ".out"), "w").write(out + "\n")


if __name__ == "__main__":
    main()
