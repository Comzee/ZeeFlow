#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Safety stages compared: what each policy does to a hot 44.1k source that is upsampled to 705.6k.
Policies: (0) nothing (float pipeline, reference); (1) hard clip at the source rate, then upsample; (2) first-order
antiderivative-antialiased (ADAA) hard clip at the source rate, then upsample; (3) hard clip at 705.6k after the
upsampler; (4) soft clip (tanh knee from -1 dB) at 705.6k; (5) look-ahead limiter at 705.6k (moving minimum of the
needed gain over W samples, two box filters of h samples, W = 2h - 1, matching delay; PAPER Part C 9.7) with
threshold -0.01 dBFS and 1 ms window; (6) fixed -3.5 dB attenuation (Benchmark) then hard clip at 705.6k.
Signals: a 7,350 Hz (fs/6) tone and a 997 Hz tone with true peaks +1.25 / +3 dB over full scale, and the
clipped-noise "hot master" (RMS -10 dBFS before a hard clip at 0 dBFS, 20 kHz band-limited).
Metrics, all in the audio band 20 Hz-20 kHz of the 705.6k output, against the unclipped output scaled by the
least-squares gain (so a pure level change counts as zero error): total error re signal (dB); for tones, the
inharmonic (aliased) part separately; peak of the output (dBFS).
Usage: python3 limiting_clipping.py"""
import numpy as np
from scipy import signal
DUTY = 0.0

FS1, R = 44100.0, 16
FS2 = FS1 * R


def kaiser_up(fp=20000.0, fsb=22050.0, A=180.0):
    D = (A - 7.95) / 14.36
    N = int(np.ceil(D * FS2 / (fsb - fp))) | 1
    n = np.arange(N) - (N - 1) / 2
    h = np.sinc(2 * (fp + fsb) / 2 / FS2 * n) * np.kaiser(N, 0.1102 * (A - 8.7))
    return h / (h.sum() / R)


H = kaiser_up()


def up(x):
    z = np.zeros(len(x) * R); z[::R] = x
    y = signal.oaconvolve(z, H)
    d = (len(H) - 1) // 2
    return y[d:d + len(z)]


def adaa_clip(x):
    F1 = lambda v: np.where(np.abs(v) <= 1, 0.5 * v * v, np.abs(v) - 0.5)
    x1 = np.concatenate([[0.0], x[:-1]])
    d = x - x1
    small = np.abs(d) < 1e-9
    y = np.where(small, np.clip(0.5 * (x + x1), -1, 1), (F1(x) - F1(x1)) / np.where(small, 1, d))
    return y


def soft_clip(x, knee_db=-1.0):
    t = 10 ** (knee_db / 20)
    a = np.abs(x)
    y = np.where(a <= t, a, t + (1 - t) * np.tanh((a - t) / (1 - t)))
    return np.sign(x) * y


def limiter(y, thr_db=-0.01, win_ms=1.0, fs=FS2):
    thr = 10 ** (thr_db / 20)
    h = int(round(win_ms * 1e-3 * fs / 2)); W = 2 * h - 1
    need = np.minimum(1.0, thr / np.maximum(np.abs(y), 1e-30))
    # trailing moving minimum over W via a sliding-window minimum (scipy minimum_filter1d, origin shifted)
    from scipy.ndimage import minimum_filter1d
    m = minimum_filter1d(need, size=W, origin=(W - 1) // 2, mode="nearest")
    box = np.ones(h) / h
    s = np.convolve(np.convolve(m, box)[:len(m)], box)[:len(m)]
    yd = np.concatenate([np.zeros(W - 1), y[:len(y) - (W - 1)]])
    global DUTY
    DUTY = float(np.mean(s < 0.9999))
    return s * yd, W - 1


def inband_err(y, ref, f0=None, delay=0):
    if delay:
        ref = np.concatenate([np.zeros(delay), ref[:len(ref) - delay]])
    sl = slice(20000, len(y) - 20000)
    a, b = y[sl], ref[sl]
    w = np.hanning(len(a))
    Y = np.fft.rfft(a * w); B = np.fft.rfft(b * w)
    f = np.fft.rfftfreq(len(a), 1 / FS2)
    band = (f >= 20) & (f <= 20000)
    g = np.real(np.vdot(B[band], Y[band])) / np.real(np.vdot(B[band], B[band]))
    E = Y - g * B
    tot = 10 * np.log10(np.sum(np.abs(E[band]) ** 2) / np.sum(np.abs(g * B[band]) ** 2))
    inh = None
    if f0 is not None:
        harm = np.zeros_like(band)
        for k in range(1, 40):
            harm |= np.abs(f - k * f0) < 30
        sel = band & ~harm
        inh = 10 * np.log10(max(np.sum(np.abs(E[sel]) ** 2), 1e-300) / np.sum(np.abs(g * B[band]) ** 2))
    return tot, inh, 20 * np.log10(abs(g))


def run(name, x, f0=None):
    ref = up(x)  # float pipeline, no safety stage
    tp = 20 * np.log10(np.max(np.abs(ref[20000:-20000])))
    rows = [f"{name}: true peak of reference {tp:+.2f} dBFS"]
    out = {}
    out["1 clip @44.1k"] = (up(np.clip(x, -1, 1)), 0)
    out["2 ADAA clip @44.1k"] = (up(adaa_clip(x)), 8)  # half-sample delay at 44.1k = 8 output samples
    out["3 clip @705.6k"] = (np.clip(ref, -1, 1), 0)
    out["4 soft clip @705.6k"] = (soft_clip(ref), 0)
    yl, dl = limiter(ref)
    out[f"5 limiter 1 ms (duty {DUTY*100:.2f}%)"] = (yl, dl)
    yl5, dl5 = limiter(ref, win_ms=5.0)
    out[f"5b limiter 5 ms (duty {DUTY*100:.2f}%)"] = (yl5, dl5)
    out["6 -3.5 dB then clip"] = (np.clip(ref * 10 ** (-3.5 / 20), -1, 1), 0)
    for k, (y, dly) in out.items():
        tot, inh, g = inband_err(y, ref, f0, dly)
        tot = max(tot, -400.0)
        pk = 20 * np.log10(np.max(np.abs(y[20000:-20000])))
        s = f"   {k:22s} in-band error {tot:7.1f} dB"
        if inh is not None:
            s += f", inharmonic {inh:7.1f} dB"
        s += f", level {g:+.2f} dB, output peak {pk:+.2f} dBFS"

        rows.append(s)
    print("\n".join(rows), flush=True)


if __name__ == "__main__":
    n = np.arange(int(FS1 * 1.0))
    for f0, over in ((7001.0, 1.25), (7001.0, 3.0), (997.0, 3.0)):
        # tone whose ideal (true) peak is `over` dB above full scale
        x = 10 ** (over / 20) * np.sin(2 * np.pi * f0 / FS1 * n + 0.3)
        run(f"tone {f0:.0f} Hz, true peak +{over} dB", x, f0)
    rng = np.random.default_rng(3)
    bl = signal.firwin(2001, 20000, fs=FS1, window=("kaiser", 12))
    x = signal.oaconvolve(rng.standard_normal(len(n) + 2000), bl, mode="valid")[:len(n)]
    x *= 10 ** (-10 / 20) / np.std(x)
    xm = np.clip(x, -1, 1)  # the "master" already clipped at 0 dBFS sample peak
    run("hot master (noise RMS -10 dBFS, clipped at 0 dBFS)", xm, None)
