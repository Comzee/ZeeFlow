#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Can a harmonic (non-Gaussian) model remove the alias that a half-band ADC folds into 20-22.05 kHz?
Computed here for docs/research/dsp/13-frontier-optimal-reconstruction (model-based-reconstruction.md section 4).

The ADC is modelled exactly for line spectra: a partial at frequency nu with amplitude a appears in the 44.1 kHz file
as a*A(nu) at nu if nu < fs/2, and at fs - nu (phase reversed) if fs/2 < nu < fs (A = the PCM1804-class half-band
decimator: pass 20 kHz, -6 dB at 22.05 kHz, stop 24.1 kHz, zero-phase, earlier stages ideal).  The file therefore
holds, in 20-22.05 kHz, the true partials (drooped by A) and the folded partials of 22.05-24.1 kHz.

Reconstruction target: the acoustic partials below 22.05 kHz at their true amplitude (what an ideal Nyquist
reconstruction of an alias-free ADC would give).  Methods, judged on the 20-22.05 kHz band only:
  pass    : Nyquist filter, file as is
  corr    : pass, divided by A in 20-22.05 kHz (droop corrected; alias amplified too)
  wiener  : the per-bin linear MMSE gain for this signal's own long-term spectrum (oracle)
  model   : estimate f0 per frame from the alias-free partials below 15 kHz, predict the true and folded partial
            frequencies (n*f0 and fs - m*f0), fit their amplitudes by weighted least squares on the 19.5-22.05 kHz band,
            subtract the folded ones, droop-correct the true ones
  oracle  : as model, with the exact instantaneous frequencies known
Cases: steady harmonic tone; vibrato (+-0.5 %, 5.5 Hz); piano-like inharmonicity (B = 1e-4) fitted with the harmonic
model; harmonic tone plus a noise floor whose folded part no line model can touch.

Run: python3 alias_separation.py   (seconds; one channel, 1.5 s)
"""
import numpy as np
from scipy import signal

fs = 44100.0
DUR = 1.5
N = int(DUR * fs)
t = np.arange(N) / fs
rng = np.random.default_rng(1)

# ADC half-band last stage at 88.2 kHz (zero-phase amplitude), as in sd_hinf.py
H_HB = signal.firwin(243, 22050, window=("kaiser", 0.1102 * (115 - 8.7)), fs=2 * fs)


def A(nu):
    nu = np.abs(np.atleast_1d(nu))
    mid = (len(H_HB) - 1) // 2
    n = np.arange(-mid, mid + 1)
    r = np.cos(2 * np.pi * np.outer(nu, n) / (2 * fs)) @ H_HB
    return np.where(nu < fs, r, 0.0)


def partials(f0, B, nmax):
    n = np.arange(1, nmax + 1)
    return n * f0 * np.sqrt(1 + B * n ** 2)


def synth(case):
    """returns file x (44.1k), acoustic target in-band (sum of true partials < fs/2 at full amplitude),
    and list of (inst. freq array, amplitude, phase, is_alias) for the oracle."""
    f0 = 1860.0
    B = 1e-4 if case == "inharmonic" else 0.0
    vib = (1 + 0.005 * np.sin(2 * np.pi * 5.5 * t)) if case == "vibrato" else np.ones(N)
    nmax = 13
    fk = partials(f0, B, nmax)
    amps = 10 ** (-6.0 * np.log2(np.arange(1, nmax + 1)) / 20) * 0.3      # -6 dB/octave, fundamental 0.3 FS
    ph = rng.uniform(0, 2 * np.pi, nmax)
    x = np.zeros(N)
    target = np.zeros(N)
    comps = []
    for k in range(nmax):
        finst = fk[k] * vib
        phase = 2 * np.pi * np.cumsum(finst) / fs + ph[k]
        a_adc = A(fk[k])[0]
        if fk[k] < fs / 2:
            x += amps[k] * a_adc * np.cos(phase)
            target += amps[k] * np.cos(phase)
            comps.append((finst, False))
        elif fk[k] < fs:
            # folded: frequency fs - f, phase reversed
            x += amps[k] * a_adc * np.cos(2 * np.pi * fs * t - phase)
            comps.append((fs - finst, True))
    if case == "plus-noise":
        # a noise floor with -12 dB/oct slope above 10 kHz, folded by the ADC, level about -100 dBFS/Hz at 20 kHz
        # white noise to 40 kHz at 4 fs, about -120 dBFS/Hz; the ADC path: ideal brickwall 4fs->2fs, then the half-band
        # at 2fs and decimation; the target: ideal brickwall at fs/2 and decimation by 4 (alias-free reference)
        W = np.fft.rfft(rng.standard_normal(4 * N))
        fw = np.fft.rfftfreq(4 * N, 1 / (4 * fs))
        W[fw > 40000] = 0
        nz = np.fft.irfft(W, 4 * N) * 4.5e-4
        Z = np.fft.rfft(nz)
        Z2 = Z.copy(); Z2[fw >= fs] = 0
        nz2 = np.fft.irfft(Z2, 4 * N)[::2]                                 # at 2 fs, nothing above fs
        X2 = np.fft.rfft(nz2); f2 = np.fft.rfftfreq(2 * N, 1 / (2 * fs))
        nz1 = np.fft.irfft(X2 * A(f2), 2 * N)[::2]                         # zero-phase half-band, then decimate
        Zt = Z.copy(); Zt[fw >= fs / 2] = 0
        noise_target = np.fft.irfft(Zt, 4 * N)[::4]
        x += nz1
        target += noise_target
    x += (rng.uniform(-0.5, 0.5, N) + rng.uniform(-0.5, 0.5, N)) * 2.0 ** -23    # 24-bit TPDF
    return x, target, comps, f0, fk


def bandpass(x, lo, hi):
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1 / fs)
    X[(f < lo) | (f > hi)] = 0
    return np.fft.irfft(X, len(x))


def band_err_db(y, target):
    e = bandpass(y - target, 20000, 22050)
    s = bandpass(target, 20000, 22050)
    return 10 * np.log10(np.sum(e ** 2) / np.sum(s ** 2)), 10 * np.log10(np.mean(e ** 2) / 0.5)


def droop_correct(x):
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1 / fs)
    g = np.ones_like(f)
    m = (f >= 19000) & (f <= 22050)
    g[m] = 1 / np.maximum(A(f[m]), 1e-3)
    return np.fft.irfft(X * g, len(x))


def wiener_oracle(x, target):
    """per-bin gain from the long-term spectra (oracle): G = <X T*>/<|X|^2> over Welch segments, applied to 19-22.05k"""
    f, Pxt = signal.csd(x, target, fs=fs, nperseg=8192)
    _, Pxx = signal.welch(x, fs=fs, nperseg=8192)
    G = np.real(Pxt) / np.maximum(Pxx, 1e-300)
    Xf = np.fft.rfft(x)
    ff = np.fft.rfftfreq(len(x), 1 / fs)
    g = np.ones_like(ff)
    m = ff >= 19000
    g[m] = np.interp(ff[m], f, G)
    return np.fft.irfft(Xf * g, len(x))


def estimate_f0(frame, win, f0_guess, B=0.0):
    """refine f0 from the alias-free partials 1..7 (< 15 kHz) by maximising the summed spectral peak (zoom search)"""
    best, bestv = f0_guess, -1
    n = np.arange(1, 8)
    tt = np.arange(len(frame)) / fs
    fw = frame * win
    for f0 in np.linspace(f0_guess * 0.99, f0_guess * 1.01, 401):
        v = 0.0
        for fk_ in partials(f0, B, 7):
            v += np.abs(np.sum(fw * np.exp(-2j * np.pi * fk_ * tt)))
        if v > bestv:
            best, bestv = f0, v
    lo = best - 0.02 * f0_guess / 400
    for f0 in np.linspace(best - f0_guess * 0.0005, best + f0_guess * 0.0005, 201):
        v = sum(np.abs(np.sum(fw * np.exp(-2j * np.pi * fk_ * tt))) for fk_ in partials(f0, B, 7))
        if v > bestv:
            best, bestv = f0, v
    return best


def model_separate(x, f0_nom, mode, comps=None, B=0.0, nmax=12, L=4096, hop=1024):
    """frame-wise LS fit of true and folded partials in 19.5-22.05 kHz; subtract folded, droop-correct true.
    mode 'model': harmonic model with f0 estimated per frame; 'oracle': exact instantaneous frequencies."""
    xb = bandpass(x, 19500, 22050)
    out = np.zeros(N)
    wsum = np.zeros(N)
    win = np.hanning(L)
    tt = np.arange(L) / fs
    for s0 in range(0, N - L + 1, hop):
        seg = xb[s0:s0 + L]
        cols, kinds, freqs = [], [], []
        if mode == "oracle":
            for finst, is_alias in comps:
                fr = finst[s0:s0 + L]
                if 19300 < fr.mean() < 22250:
                    ph = 2 * np.pi * np.cumsum(fr) / fs
                    cols += [np.cos(ph), np.sin(ph)]
                    kinds += [is_alias, is_alias]
                    freqs += [fr.mean()] * 2
        else:
            f0 = estimate_f0(x[s0:s0 + L], win, f0_nom, B)
            fk = partials(f0, B, nmax)
            for k, fv in enumerate(fk):
                for fr, is_alias in [(fv, False), (fs - fv, True)]:
                    if 19300 < fr < 22250 and (fv < fs / 2) != is_alias:
                        cols += [np.cos(2 * np.pi * fr * tt), np.sin(2 * np.pi * fr * tt)]
                        kinds += [is_alias, is_alias]
                        freqs += [fr, fr]
        if not cols:
            continue
        Mx = np.array(cols).T
        sw = np.sqrt(win)
        coef, *_ = np.linalg.lstsq(Mx * sw[:, None], seg * sw, rcond=None)
        y = np.zeros(L)
        for j, (cj, al, fr) in enumerate(zip(coef, kinds, freqs)):
            if not al:
                y += cj * Mx[:, j] / max(A(fr)[0], 1e-3)          # droop-corrected true partial
        # residual (what the model did not explain: noise, unmodelled lines) is passed through droop-corrected
        resid = seg - Mx @ coef
        out[s0:s0 + L] += (y + resid) * win
        wsum[s0:s0 + L] += win
    good = wsum > 1e-6
    out[good] /= wsum[good]
    # replace the 19.5-22.05 kHz band of the file by the model output; edges of the record excluded later
    return x - xb + out


def analytic_if(x, fc, bw):
    """instantaneous frequency (Hz) of the component near fc, from an FFT band-pass of width bw and the analytic signal"""
    X = np.fft.fft(x)
    f = np.fft.fftfreq(len(x), 1 / fs)
    H = ((f > fc - bw / 2) & (f < fc + bw / 2)).astype(float)
    z = np.fft.ifft(X * H * 2)
    ph = np.unwrap(np.angle(z))
    inst = np.gradient(ph) * fs / (2 * np.pi)
    k = int(0.004 * fs)                                   # 4 ms smoothing
    return np.convolve(inst, np.ones(k) / k, mode="same"), np.abs(z)


def fit_f0_B(x):
    """global fit of f_n = n f0 sqrt(1 + B n^2) to the spectral peaks of partials 1..9 (alias-free, < 17 kHz)"""
    w = np.hanning(len(x))
    X = np.abs(np.fft.rfft(x * w, 8 * len(x)))
    f = np.fft.rfftfreq(8 * len(x), 1 / fs)
    i1 = np.argmax(X * ((f > 1000) & (f < 3000)))
    f0g = f[i1]
    fn = []
    for n in range(1, 10):
        m = (f > n * f0g * 0.97) & (f < n * f0g * 1.06)
        fn.append(f[np.argmax(X * m)])
    n = np.arange(1, 10)
    # (f_n / n)^2 = f0^2 + f0^2 B n^2: linear in n^2
    c = np.polyfit(n ** 2.0, (np.array(fn) / n) ** 2, 1)
    f0 = np.sqrt(c[1]); B = c[0] / c[1]
    return f0, B


def tracked_separate(x, f0_nom):
    """blind: find the lines in 19.5-22.05 kHz, track each one's instantaneous frequency, call it folded if its
    frequency modulation is anti-correlated with the fundamental's, subtract it frame-wise along its own track"""
    f, P = signal.welch(x, fs=fs, nperseg=8192)
    m = (f > 19500) & (f < 22050)
    pk, _ = signal.find_peaks(10 * np.log10(P[m] + 1e-300), prominence=20)
    lines = f[m][pk]
    ref, _ = analytic_if(x, f0_nom, 300)
    ref = ref - ref.mean()
    out = x.copy()
    verdicts = []
    for fc in lines:
        tr, env = analytic_if(x, fc, 600)
        sl = slice(int(0.2 * fs), N - int(0.2 * fs))
        r = np.corrcoef(tr[sl] - tr[sl].mean(), ref[sl])[0, 1] if np.std(ref[sl]) > 1e-3 else 0.0
        is_alias = r < -0.5
        verdicts.append((round(fc), round(r, 2), "folded" if is_alias else "true"))
        # isolate the line and its band, then either remove it or droop-correct it
        X = np.fft.fft(x)
        ff = np.fft.fftfreq(N, 1 / fs)
        Hm = ((np.abs(ff) > fc - 300) & (np.abs(ff) < fc + 300)).astype(float)
        comp = np.real(np.fft.ifft(X * Hm))
        # LS fit of the line along its tracked phase in 93 ms frames (removes it from the band; leaves noise)
        ph = 2 * np.pi * np.cumsum(tr) / fs
        L, hop = 4096, 1024
        fit = np.zeros(N); wsum = np.zeros(N); win = np.hanning(L)
        for s0 in range(0, N - L + 1, hop):
            Mx = np.stack([np.cos(ph[s0:s0 + L]), np.sin(ph[s0:s0 + L])], 1)
            sw = np.sqrt(win)
            c, *_ = np.linalg.lstsq(Mx * sw[:, None], comp[s0:s0 + L] * sw, rcond=None)
            fit[s0:s0 + L] += (Mx @ c) * win; wsum[s0:s0 + L] += win
        fit[wsum > 1e-6] /= wsum[wsum > 1e-6]
        if is_alias:
            out = out - fit
        else:
            out = out + fit * (1 / max(A(fc)[0], 1e-3) - 1)
    return out, verdicts


def main():
    print("Alias removal in 20-22.05 kHz, half-band ADC, 1.5 s, harmonic tone f0 = 1860 Hz, partials -6 dB/oct.")
    print("Error = output - acoustic target, band-passed to 20-22.05 kHz; 'rel' is re the target's power in that band;")
    print("'abs' is the error power in dBFS.  Frames 4096 samples (93 ms), hop 1024; first and last 0.2 s excluded.\n")
    trim = slice(int(0.2 * fs), N - int(0.2 * fs))
    for case in ["steady", "vibrato", "inharmonic", "plus-noise"]:
        x, target, comps, f0, fk = synth(case)
        inb = [f for f in fk if 20000 <= f < 22050]
        fold = [fs - f for f in fk if 22050 < f < 24100]
        print(f"case {case}: true partials in band {np.round(inb)} Hz; folded partials land at {np.round(fold)} Hz")
        outs = {
            "pass (Nyquist filter)": x,
            "corr (pass / A)": droop_correct(x),
            "wiener (oracle per-bin gain)": wiener_oracle(x, target),
            "model (f0 estimated)": model_separate(x, f0, "model", B=0.0, nmax=13),
            "oracle (exact frequencies)": model_separate(x, f0, "oracle", comps=comps),
        }
        f0f, Bf = fit_f0_B(x)
        outs["model, f0 and B fitted"] = model_separate(x, f0f, "model", B=Bf, nmax=13)
        yt, verdicts = tracked_separate(x, f0)
        outs["tracked, FM-sign (blind)"] = yt
        print(f"   fitted f0 {f0f:.3f} Hz, B {Bf:.2e}; tracked lines (Hz, corr with f0 track, verdict): {verdicts}")
        for name, y in outs.items():
            r, a = band_err_db(y[trim], target[trim])
            print(f"   {name:30s} rel {r:7.1f} dB   abs {a:7.1f} dBFS")
        print()


if __name__ == "__main__":
    main()
