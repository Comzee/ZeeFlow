# SPDX-License-Identifier: MIT
"""Limiters on five simple signals, 2 s each at 705.6 kHz: error in 20 Hz-20 kHz after the best constant gain, dB. About a minute.

Not "is it audible" but "does the gain stand still": a slow change of level counts in full here. limiter_study.py weighs by masking.
The forms in the crate are run through its program `level`. SOURCE: common | the other forms (clip, tanh, quadratic knee, moving maximum)
"""
import os, subprocess, tempfile
import numpy as np
from scipy.ndimage import maximum_filter1d, uniform_filter1d
from level_program import EXE
FS, N = 705600, 1411200
t = np.arange(N) / FS
rng = np.random.default_rng(1)

def from_cd(x):
    X = np.fft.rfft(x); Y = np.zeros(N // 2 + 1, complex); f = np.arange(len(X)) / 2; Y[:len(X)] = X * 16 * (f < 20000)
    return np.fft.irfft(Y, N)

tone = lambda hz, db: 10 ** (db / 20) * np.sin(2 * np.pi * hz * t + 1)
bump = np.where(abs(t - 1) < 5e-5, 0.5 + 0.5 * np.cos(np.pi * (t - 1) / 5e-5), 0)
noise = rng.normal(size=N // 16)
SIGNALS = {
    "997 Hz, +3.01 dB": tone(997, 3.0103), "7001 Hz, +1.25 dB": tone(7001, 1.25),
    "one over": tone(997, -6) + bump,                                   # 0.1 ms, about +3 dB
    "5 Hz swell": tone(997, 0) * (1 + 0.2 * np.sin(2 * np.pi * 5 * t)),  # up to +1.6 dB
    "clipped noise": from_cd(np.clip(noise / 2.5, -1, 1)),
}

def knee(y, w=1.0):                                                      # quadratic in dB, from -w to +w around full scale
    a = 20 * np.log10(np.maximum(abs(y), 1e-9)); over = np.where(a > w, a, np.where(a > -w, (a + w) ** 2 / (4 * w), 0))
    return y * 10 ** (-over / 20)
def moving(y, ms):
    n = int(ms * FS / 1000); need = maximum_filter1d(np.maximum(abs(y), 1), 2 * n + 1)
    return y * uniform_filter1d(uniform_filter1d(1 / need, n), n)
def crate(y, name):
    with tempfile.TemporaryDirectory() as d:
        y.astype("<f8").tofile(d + "/a"); subprocess.run([EXE, "limit", d + "/a", d + "/b", str(FS), "1", name], check=True, capture_output=True)
        return np.fromfile(d + "/b", "<f8")
def tanh(y, th=10 ** (-1 / 20)):
    a = abs(y); return np.where(a > th, np.sign(y) * (th + (1 - th) * np.tanh((a - th) / (1 - th))), y)
FORMS = {
    "hard clip": lambda y: np.clip(y, -1, 1), "tanh from -1 dB": tanh, "fixed quadratic knee, +-1 dB": knee,
    "moving maximum and two means, 1 ms": lambda y: moving(y, 1), "the same, 5 ms": lambda y: moving(y, 5),
    "limiter-patient": lambda y: crate(y, "pcm"), "limiter-quick": lambda y: crate(y, "quick"), "limiter-steady": lambda y: crate(y, "steady"),
    "limiter (basic parts)": lambda y: crate(y, "simple"), "one gain from a scan": lambda y: y / max(1, abs(y).max()),
}
W = np.hanning(N) ** 2; f = np.fft.rfftfreq(N, 1 / FS); band = (f > 20) & (f < 20000)

if __name__ == "__main__":
    print(f"{'':36}" + "".join(f"{n:>19}" for n in SIGNALS))
    X = {n: np.fft.rfft(x * W)[band] for n, x in SIGNALS.items()}
    for form, run in FORMS.items():
        row = ""
        for n, x in SIGNALS.items():
            Y = np.fft.rfft(run(x) * W)[band]; g = np.vdot(X[n], Y).real / np.vdot(X[n], X[n]).real
            row += f"{20 * np.log10(np.linalg.norm(Y - g * X[n]) / np.linalg.norm(Y) + 1e-20):19.0f}"
        print(f"{form:36}{row}", flush=True)
