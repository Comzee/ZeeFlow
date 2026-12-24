# SPDX-License-Identifier: MIT
"""Two research-front ideas, computed on frequency grids (zero-phase responses unless stated):
1. Per-recording 'deconvolution' of the ADC's transition: system = ADC x R, with R = Nyquist sinc, R = apodizer T,
   or R = T / ADC (regularised) so that the system becomes T exactly; ring extents and noise gain.
2. Phase-linearising a minimum-phase ADC: group delay of a min-phase 44.1k decimator, and the system pre/post ring
   when the reconstruction applies the conjugate phase.
Run: python3 research_front.py   (writes research_front.out)
"""
import numpy as np

FS = 705600.0
NF = 1 << 20
f = np.fft.rfftfreq(NF, 1 / FS)
L = []
P = L.append


def ramp(f0, f1, kind="rc"):
    x = np.clip((f - f0) / (f1 - f0), 0, 1)
    if kind == "lin":
        return 1 - x
    return 0.5 * (1 + np.cos(np.pi * x))


def with_floor(H, A):
    return np.maximum(H, 10 ** (-A / 20)) * (f < 22050 + 0.0) + 10 ** (-A / 20) * (f >= 22050)


def impulse(H, phase=None):
    Hc = H.astype(complex) if phase is None else H * np.exp(1j * phase)
    h = np.fft.irfft(Hc, NF)
    return np.fft.fftshift(h) if phase is None else h


def extents(h, peak_idx=None):
    a = np.abs(h)
    p = int(np.argmax(a)) if peak_idx is None else peak_idx
    out = {}
    for th in (60, 100):
        lim = a[p] * 10 ** (-th / 20)
        idx = np.nonzero(a > lim)[0]
        out[th] = ((p - idx.min()) / FS * 1e3, (idx.max() - p) / FS * 1e3)
    return out


def fmt(e):
    return "  ".join(f"-{k} dB: pre {v[0]:6.2f} ms post {v[1]:6.2f} ms" for k, v in e.items())


def main():
    P("# research_front.py output (computed here)")
    P("\n## 1. Replacing the recording's transition: system = ADC x R")
    adcs = {
        "sharp ADC 21.5-22.05k linear ramp, 100 dB": ramp(21500, 22050, "lin") * (f < 22050),
        "half-band ADC 20.0-24.1k raised cosine (alias band 22.05-24.1k ignored)": ramp(20000, 24100),
        "Audition-like 21.8-22.05k raised cosine": ramp(21800, 22050),
    }
    T = ramp(19500, 22050)  # target apodizer: raised cosine 19.5-22.05k
    for nm, A in adcs.items():
        A = np.maximum(A, 1e-5) * (f < 30000) + 1e-5 * (f >= 30000)
        P(f"  recording made by: {nm}")
        sysA = A * (f < 22050)
        P(f"    R = Nyquist brickwall          system ring {fmt(extents(impulse(sysA)))}")
        P(f"    R = apodizer T (19.5-22.05k)   system ring {fmt(extents(impulse(A * T)))}")
        for reg_db in (40, 80):
            eps = 10 ** (-reg_db / 20)
            R = T * A / (A ** 2 + eps ** 2)
            S = A * R
            band = (f > 19500) & (f < 22050)
            gain = 20 * np.log10(np.max(R[band]) + 1e-30)
            P(f"    R = T/ADC, regularised {reg_db} dB  system ring {fmt(extents(impulse(S)))}  max boost {gain:5.1f} dB")
        P(f"    target T alone                 ring {fmt(extents(impulse(T)))}")
    P("  mismatch: recording by the sharp ADC 21.5-22.05k; R = T / (ADC model with its edges shifted), regularised 60 dB")
    Atrue = np.maximum(ramp(21500, 22050, "lin") * (f < 22050), 1e-5)
    for sh in (-100, -20, 20, 100):
        Am = np.maximum(ramp(21500 + sh, 22050 + sh, "lin") * (f < 22050 + sh), 1e-5)
        eps = 1e-3
        R = T * Am / (Am ** 2 + eps ** 2)
        S = Atrue * R
        dev = 20 * np.log10(np.max(np.abs(S - T)[f < 22050]) + 1e-30)
        P(f"    model shifted {sh:+5d} Hz: system ring {fmt(extents(impulse(S)))}  max |S-T| {dev:6.1f} dB")

    P("\n## 2. A minimum-phase ADC and its linearisation")
    A = np.maximum(ramp(20000, 24100), 1e-5)  # half-band-type decimator magnitude
    # minimum phase by the cepstrum on the full grid
    logA = np.log(np.concatenate([A, A[-2:0:-1]]))
    c = np.fft.ifft(logA).real
    n = c.size
    w = np.zeros(n)
    w[0] = 1
    w[1:n // 2] = 2
    w[n // 2] = 1
    phi = np.imag(np.fft.fft(c * w))[: f.size]
    gd = -np.gradient(np.unwrap(phi), 2 * np.pi * f)
    for fq in (100, 1000, 10000, 15000, 19000, 20000):
        k = np.argmin(np.abs(f - fq))
        P(f"  min-phase half-band ADC: group delay at {fq/1e3:5.1f} kHz {gd[k]*1e6:8.1f} us (excess over 100 Hz {(gd[k]-gd[np.argmin(np.abs(f-100))])*1e6:7.1f} us)")
    hmin = impulse(A, phi)
    P(f"  recording of a click through it, Nyquist reconstruction:  {fmt(extents(hmin))}")
    hlin = impulse(A)
    P(f"  after phase-linearising reconstruction (conjugate phase): {fmt(extents(hlin))}")
    P("  (linearising restores the symmetric ring: the pre-ring is the price of an exact in-band phase)")
    P("\n## 3. Later stages of a multistage upsampler (to 705.6k or DSD): their rings, linear phase, Kaiser 150 dB, pass to 20 kHz")
    from scipy.signal import kaiserord, firwin
    for fin in (44100, 88200, 176400, 352800, 705600, 1411200):
        fout = 2 * fin
        fp, fst = 20000.0, fin - 20000.0
        if fin == 44100:
            fp, fst = 20000.0, 22050.0
        N, beta = kaiserord(150, (fst - fp) / (fout / 2))
        N |= 1
        h = firwin(N, (fp + fst) / 2, window=("kaiser", beta), fs=fout)
        a = np.abs(h)
        p = int(np.argmax(a))
        idx = np.nonzero(a > a[p] * 1e-5)[0]
        P(f"  x2 stage {fin/1e3:7.1f}k -> {fout/1e3:7.1f}k: transition {fp/1e3:.1f}-{fst/1e3:.1f} kHz, {N:5d} taps, "
          f"ring above -100 dB {(p-idx.min())/fout*1e6:9.1f} us each side, delay {(N-1)/2/fout*1e6:8.1f} us")
    P("  (DSD64-1024 modulators are fed from the last PCM stage; their signal transfer is flat in band, so the audio-band")
    P("   time response is set by the first stage alone; topic 07 for the modulator)")
    out = "\n".join(L)
    print(out)
    open(__file__.replace(".py", ".out"), "w").write(out + "\n")


if __name__ == "__main__":
    main()
