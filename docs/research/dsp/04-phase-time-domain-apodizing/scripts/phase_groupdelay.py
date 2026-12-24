# SPDX-License-Identifier: MIT
"""Group delay and phase distortion of minimum-, intermediate- and linear-phase reconstruction filters at audio
frequencies, plus analogue references.
Run: python3 phase_groupdelay.py   (writes phase_groupdelay.out)
"""
import numpy as np
from scipy.signal import firwin, kaiserord, freqz, group_delay, butter, bessel, freqs, sosfreqz

FREQS = [100, 1000, 5000, 10000, 15000, 18000, 19000, 20000, 21000]


def kaiser_lp(fs, fp, fst, A):
    N, beta = kaiserord(A, (fst - fp) / (fs / 2))
    N |= 1
    return firwin(N, (fp + fst) / 2, window=("kaiser", beta), fs=fs)


def minphase_cep(h, nfft):
    H = np.abs(np.fft.fft(h, nfft))
    c = np.fft.ifft(np.log(np.maximum(H, 1e-16))).real
    u = np.zeros(nfft); u[0] = 1; u[1:nfft // 2] = 2; u[nfft // 2] = 1
    return np.fft.ifft(np.exp(np.fft.fft(c * u))).real[: h.size]


def intermediate(h, p, nfft):
    """SoX-style intermediate phase: H_p = A(w) exp(j[p(-w tau) + (1-p)(phi_min - pi [A<0])]), A the signed
    zero-phase amplitude of the linear-phase design, tau its delay.  p=1 gives h, p=0 the minimum phase.
    Returned circularly shifted so that index nfft//2 is time zero."""
    tau = (h.size - 1) / 2
    k = np.arange(nfft // 2 + 1)
    w = 2 * np.pi * k / nfft
    H = np.fft.rfft(h, nfft)
    A = np.real(H * np.exp(1j * w * tau))
    hm = minphase_cep(h, nfft)
    phm = np.unwrap(np.angle(np.fft.rfft(hm, nfft)))
    ph = p * (-w * tau) + (1 - p) * (phm - np.pi * (A < 0))
    hi = np.fft.irfft(A * np.exp(1j * ph), nfft)
    return np.roll(hi, nfft // 2)


def ir_stats(x, fs):
    pk = int(np.argmax(np.abs(x)))
    a = np.abs(x) / np.abs(x[pk])
    e = x ** 2
    pre_e = 10 * np.log10(e[:pk].sum() / e.sum() + 1e-300)
    out = []
    for th in (-40, -60, -100):
        idx = np.nonzero(a[:pk] > 10 ** (th / 20))[0]
        out.append((pk - idx.min()) / fs * 1e6 if idx.size else 0.0)
        idx2 = np.nonzero(a[pk:] > 10 ** (th / 20))[0]
        out.append(idx2.max() / fs * 1e6 if idx2.size else 0.0)
    return pk, pre_e, out


def gd_at(b, a, fs, freqs_hz):
    w, gd = group_delay((b, a), w=np.array(freqs_hz, float), fs=fs)
    return gd / fs * 1e6  # microseconds


def phase_dev_deg(b, fs, freqs_hz, ref_hz=100.0):
    """phase deviation from a pure delay equal to the group delay at ref_hz (dense grid, then sampled)"""
    grid = np.arange(0.0, max(freqs_hz) + 1.0, 5.0)
    w, H = freqz(b, 1, worN=grid, fs=fs)
    ph = np.unwrap(np.angle(H))
    _, gd = group_delay((b, 1), w=np.array([ref_hz]), fs=fs)
    tau = gd[0] / fs
    dev = ph + 2 * np.pi * grid * tau
    return np.degrees(np.interp(freqs_hz, grid, dev))


def table(label, b, a, fs, P):
    gd = gd_at(b, a, fs, FREQS)
    P(f"  {label}: " + "; ".join(f"{f/1e3:g}k {g:.1f}" for f, g in zip(FREQS, gd)) + "  (us)")
    return gd


def main():
    L = []
    P = L.append
    P("# phase_groupdelay.py output (computed here). Group delay in microseconds at 100 Hz ... 21 kHz.")
    fs = 88200.0  # the 2x stage of a 44.1k upsampler; the phase at audio frequencies is set here
    P("\n## 44.1k source, designs at the 2x rate 88.2k (Kaiser, 120 dB)")
    designs = {
        "sharp 20.0-22.05k": kaiser_lp(fs, 20000, 22050, 120),
        "sharp 21.0-22.05k": kaiser_lp(fs, 21000, 22050, 120),
        "half-band 20.0-24.1k (chip 'sharp')": kaiser_lp(fs, 20000, 24100, 120),
        "apodizing 18.5-22.05k": kaiser_lp(fs, 18500, 22050, 120),
        "slow 15.7-28.2k (ESS-like 0.357-0.639 fs)": kaiser_lp(fs, 15750, 28180, 90),
    }
    for nm, h in designs.items():
        P(f"\n{nm}: N = {h.size} taps at 88.2k, linear-phase delay {(h.size-1)/2/fs*1e6:.0f} us")
        hm = minphase_cep(h, 1 << 20)
        gm = table("min phase   ", hm, 1, fs, P)
        P(f"     excess delay 20k vs 100 Hz: {gm[7]-gm[0]:.0f} us; 15k vs 100 Hz: {gm[4]-gm[0]:.0f} us")
        pdv = phase_dev_deg(hm, fs, [5000, 10000, 15000, 19000, 20000])
        P("     phase deviation from a pure delay (deg): " + ", ".join(f"{f/1e3:g}k {d:.0f}" for f, d in zip([5000, 10000, 15000, 19000, 20000], pdv)))
        P("     group delay of intermediate phase p (SoX -p 50p): GD_p(f) = p*tau_lin + (1-p)*GD_min(f) (identity)")
        for p in (0.0, 0.25, 0.5, 1.0):
            hi = intermediate(h, p, 1 << 16)
            pk, pre_e, ext = ir_stats(hi, fs)
            P(f"     p={p}: energy before peak {pre_e:.1f} dB; pre/post extent above -40 dB {ext[0]:.0f}/{ext[1]:.0f} us, "
              f"-60 dB {ext[2]:.0f}/{ext[3]:.0f} us, -100 dB {ext[4]:.0f}/{ext[5]:.0f} us")
        pk = int(np.argmax(np.abs(hm)))
        P(f"     min-phase peak at sample {pk} ({pk/fs*1e6:.0f} us); energy before peak {10*np.log10(np.sum(hm[:pk]**2)/np.sum(hm**2)+1e-300):.1f} dB")
    P("\n## 96k source, 2x stage at 192k: sharp 40-48k, 120 dB")
    fs2 = 192000.0
    h = kaiser_lp(fs2, 40000, 48000, 120)
    hm = minphase_cep(h, 1 << 20)
    table("min phase", hm, 1, fs2, P)

    P("\n## Analogue references (group delay in us)")
    fr2 = [100, 1000, 10000, 20000]
    sos = butter(2, 2 * np.pi * 30000, analog=True, output="ba")
    w, h = freqs(sos[0], sos[1], worN=2 * np.pi * np.array(fr2, float))
    ph = np.unwrap(np.angle(h))
    # numerical group delay
    def agd(b, a, f):
        d = 1.0
        w1 = 2 * np.pi * (np.array(f) - d); w2 = 2 * np.pi * (np.array(f) + d)
        _, h1 = freqs(b, a, worN=w1); _, h2 = freqs(b, a, worN=w2)
        return -(np.unwrap(np.angle(h2)) - np.unwrap(np.angle(h1))) / (w2 - w1) * 1e6
    g = agd(sos[0], sos[1], fr2)
    P("  2nd-order Butterworth 30 kHz: " + "; ".join(f"{f/1e3:g}k {x:.2f}" for f, x in zip(fr2, g)))
    P("  eight of them in cascade (Stuart-Craven Fig. 3): " + "; ".join(f"{f/1e3:g}k {8*x:.1f}" for f, x in zip(fr2, g)))
    P(f"    -> excess delay 20k vs 100 Hz for the cascade: {8*(g[3]-g[0]):.1f} us; magnitude at 20k: {8*20*np.log10(abs(freqs(sos[0], sos[1], worN=[2*np.pi*20000])[1][0])):.2f} dB")
    for n in (2, 4):
        bb, aa = bessel(n, 2 * np.pi * 30000, analog=True, norm="mag")
        g = agd(bb, aa, fr2)
        P(f"  Bessel order {n} (-3 dB 30 kHz): " + "; ".join(f"{f/1e3:g}k {x:.2f}" for f, x in zip(fr2, g)))
    out = "\n".join(L)
    print(out)
    open(__file__.replace(".py", ".out"), "w").write(out + "\n")


if __name__ == "__main__":
    main()
