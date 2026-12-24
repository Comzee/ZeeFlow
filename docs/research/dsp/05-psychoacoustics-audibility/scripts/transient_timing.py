# SPDX-License-Identifier: MIT
"""Does a shorter interpolation filter move transients in time? (computed here)

Claim tested (Watts, 2026 interview, 00:27:59-00:28:16): with low-tap-count filters transients will be "a little bit too
early, a little bit too late" and "modulate backwards and forwards"; more taps reduce this.

Theory (one line). For ANY linear time-invariant interpolation kernel h, the output below the source Nyquist is
H(f) X(f): the sample grid enters only through the images above 22.05 kHz. So below 20 kHz every transient is shaped and
delayed identically wherever it falls between samples: nothing can "modulate". Only image energy depends on position.

Why the first version could not fail: symmetric clicks, placed exactly on the output grid, with symmetric filters.
Here: 200 ASYMMETRIC transients (0.05 ms attack, 0.4 ms decay, broadband), each at a random REAL position, defined by a
closed-form spectrum, so the exact band-limited waveform is known. Each is sampled at 44.1 kHz, interpolated 8x, and
its delay against the exact waveform is estimated from the cross-spectrum phase (energy-weighted least squares).
Filters: LONG 32,767-tap and SHORT 601-tap Kaiser sincs, a poor 97-tap one, linear interpolation, zero-order hold, and
the minimum-phase version of SHORT. Reported: mean and standard deviation over transients (the "modulation"), in band
and full band, with the residual after removing nothing but the filter's bulk delay.
Run: python3 transient_timing.py
"""
import numpy as np

FI, L = 44100, 8
FS = FI * L
N = 1 << 15                    # samples at 44.1k per record (periodic); output record N*L
rng = np.random.default_rng(11)


def ksinc(n, fc, beta):
    k = np.arange(n) - (n - 1) / 2
    h = np.sinc(2 * fc / FS * k) * np.kaiser(n, beta)
    return h * L / h.sum()


def minphase(h, nf=1 << 19):
    a = np.log(np.maximum(np.abs(np.fft.fft(h, nf)), 1e-9))
    c = np.fft.ifft(a).real
    c[1:nf // 2] *= 2; c[nf // 2 + 1:] = 0
    return np.fft.ifft(np.exp(np.fft.fft(c))).real[:len(h)]


FO = np.fft.rfftfreq(N * L, 1 / FS)


def spectrum(t0):
    """attack/decay transient x(t) = (e^{-t/0.4ms} - e^{-t/0.05ms}) u(t), band-limited by a mastering filter flat to 20 kHz
    and zero from 21.9 kHz, delayed by t0 seconds (any real number)"""
    s = 2j * np.pi * FO
    X = 1 / (s + 1 / 0.4e-3) - 1 / (s + 1 / 0.05e-3)
    m = np.where(FO <= 20000, 1.0, np.where(FO < 21900, 0.5 * (1 + np.cos(np.pi * (FO - 20000) / 1900)), 0.0))
    return X * m * np.exp(-s * t0)


def main():
    filt = {}
    h = ksinc(32767, 21025, 14); filt["LONG 32,767 taps"] = (h, 16383)
    h = ksinc(601, 22050, 9); filt["SHORT 601 taps"] = (h, 300)
    filt["  minimum phase of SHORT"] = (minphase(h), 0)
    h = ksinc(97, 20000, 5); filt["POOR 97 taps"] = (h, 48)
    filt["linear interpolation"] = (np.bartlett(2 * L + 1), L)
    filt["zero-order hold"] = (np.ones(L), 0)
    pos = N / 2 / FI + rng.uniform(-50, 50, 200) / FI
    band = (FO > 100) & (FO <= 20000)
    print("delay of each transient against the exact waveform, ps, bulk delay removed (200 random real positions)")
    print(f"{'filter':26s} {'in band mean':>13s} {'in band sd':>11s} {'max dev':>9s} | {'full band: peak time sd':>24s} {'max dev':>9s} |"
          f" {'residual <20k':>13s}")
    for name, (h, d) in filt.items():
        Hf = np.fft.rfft(h, N * L) / L * np.exp(2j * np.pi * FO * d / FS)
        din, dpk, res = [], [], []
        for t0 in pos:
            X = spectrum(t0)
            truth = np.fft.irfft(X, N * L)
            x = truth[::L]                                   # the 44.1k file (exact: X is zero from 21.9 kHz)
            u = np.zeros(N * L); u[::L] = x
            Y = np.fft.rfft(u) * L * Hf
            C = Y[band] * np.conj(X[band]); w = np.abs(X[band]) ** 2; f = FO[band]
            din.append(-np.sum(w * f * np.angle(C)) / np.sum(w * f * f) / (2 * np.pi))
            res.append(10 * np.log10(np.sum(np.abs(Y[band] - X[band]) ** 2) / np.sum(w)))
            pk = []
            for S in (Y, X):                                 # peak of the full-band waveform, interpolated 16x locally
                y = np.fft.irfft(S, N * L); k = int(np.argmax(y))
                tt = (k + np.linspace(-1, 1, 33)) / FS
                sel = np.abs(S) > 1e-9 * np.abs(S).max()
                v = np.array([np.sum((S[sel] * np.exp(2j * np.pi * FO[sel] * q)).real) for q in tt])
                j = int(np.clip(np.argmax(v), 1, 31))
                pk.append(tt[j] + 0.5 * (v[j - 1] - v[j + 1]) / (v[j - 1] - 2 * v[j] + v[j + 1]) * (tt[1] - tt[0]))
            dpk.append(pk[0] - pk[1])
        a = np.array(din) * 1e12; b = np.array(dpk) * 1e12
        print(f"{name:26s} {a.mean():13.3f} {a.std():11.2e} {np.abs(a - a.mean()).max():9.1e} | {b.std():24.1f} "
              f"{np.abs(b - b.mean()).max():9.1f} | {np.mean(res):10.1f} dB", flush=True)
    print("reference: best interaural time threshold of trained listeners 6.9 us = 6.9e6 ps (Thavam and Dietz 2019)")


if __name__ == "__main__":
    main()
