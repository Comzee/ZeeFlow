# SPDX-License-Identifier: MIT
"""Study 6. The adaptive filter on recordings whose errors are known, because the converter is simulated.

"Air" is made at twice (base rates) or once (hi-res) the file's rate. A model converter turns it into a file.
What was folded and what was wanted are kept apart, so each filter can be judged by: how much folded sound it leaves,
and how much music it takes. The cut comes from the real program, run on the finished file.
The column "at rest" is computed from the filter's formula, the others are the program's output.
Run: python3 -I 06_adaptive.py   (half a minute)
"""
import os, subprocess, tempfile
import numpy as np
from scipy.signal import remez, welch, fftconvolve
from scipy.special import ndtr
BELL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../target/release/examples/bell")   # cargo build --release -p dsp-gauss --example bell
rng = np.random.default_rng(1); SEC = 24
def cuts(x, fs, fo, ch=1):
    with tempfile.TemporaryDirectory() as d:
        x.astype(np.float64).tofile(d + "/i")
        o = subprocess.run([BELL, "run", "bell-clean-follow", str(fs), str(fo), str(ch), d + "/i", d + "/o"], capture_output=True, text=True, check=True).stdout
    return [float(l.split()[3]) for l in o.splitlines() if " s  cut" in l]
def shaped(n, rate, level):                  # Gaussian noise with a level in dB over frequency in Hz
    X = np.fft.rfft(rng.standard_normal(n)); f = np.fft.rfftfreq(n, 1 / rate); y = np.fft.irfft(X * 10 ** (level(f) / 20), n); return y
def notes(n, rate, slope):                   # plucked notes with overtones to 40 kHz, and struck noise
    y = np.zeros(n); t = np.arange(int(.8 * rate)) / rate; soft = np.sin(np.pi / 2 * np.minimum(1, np.minimum(t, t[-1] - t) / .01))**4   # no click
    for at in np.arange(0, n / rate - 1, .25):
        f0 = 220 * 2 ** (rng.integers(0, 36) / 12); k = np.arange(1, int(40000 / f0) + 1); i = int(at * rate)
        for f in f0 * k: y[i:i + len(t)] += 10 ** (slope(f) / 20) * np.sin(2 * np.pi * f * t + rng.uniform(0, 6.3)) * np.exp(-t * (4 + f / 3000)) * soft
    return y + shaped(n, rate, lambda f: slope(f) - 30) * (np.sin(2 * np.pi * 2 * np.arange(n) / rate) > .8)
G = lambda x, c, w: ndtr((c - x) / w)
clean = lambda c: (c, (1 - c) / 4.718)
fs = 44100; n = SEC * 2 * fs
ADC = {"leaky chip": remez(65, [0, .46, .5813, 1], [1, 0], weight=[1, 60], fs=2),
       "half-band chip": remez(95, [0, .4535, .5465, 1], [1, 0], fs=2),
       "sharp, folds nothing": remez(401, [0, .484, .4995, 1], [1, 0], weight=[1, 5], fs=2)}
AIR = {"flat": lambda f: 0 * f, "-40 dB per Nyquist": lambda f: -40 * f / 22050, "-77 dB per Nyquist": lambda f: -77 * f / 22050}
def through(name, *ch):                      # the program's real output, 44.1 -> 44.1 kHz, aligned with its input
    x = np.stack(ch, 1); g = np.abs(ch[0]).max() * 2
    with tempfile.TemporaryDirectory() as d:
        (x / g).tofile(d + "/i")
        o = subprocess.run([BELL, "run", name, str(fs), str(fs), str(len(ch)), d + "/i", d + "/o"], capture_output=True, text=True, check=True).stdout.split("\n")
        y = np.fromfile(d + "/o").reshape(-1, len(ch)) * g
    delay = float([l for l in o if l.startswith("delay")][0].split()[1]); assert delay == int(delay)
    cut = [float(l.split()[3]) for l in o if " s  cut" in l]
    return y[int(delay):][:len(x)].T, cut[-1] if cut else None
print(f"44.1 kHz files, {SEC} s, the program's real output over the last 8 s. All levels in dB against the music above 15 kHz.")
print("The recording, its folded part and its wanted part run through one filter as three channels, so all three get the same cut.")
print("folded = folded sound left; lost = difference between the wanted sound before and after.")
print(f"{'air':26}{'converter':22}{'cut':>6} |{'in the file':>12} | {'at rest, .88: folded / lost':>27} | {'adaptive: folded / lost':>25} | {'bell-half: folded / lost':>25}")
for kind in ("noise", "notes"):
    for air, lev in AIR.items():
        if kind == "notes" and air == "flat": continue
        x = shaped(n, 2 * fs, lev) if kind == "noise" else notes(n, 2 * fs, lev)
        X = np.fft.rfft(x); f = np.fft.rfftfreq(n, .5 / fs); X[f <= fs / 2] = 0; hi = np.fft.irfft(X, n)
        for adc, h in ADC.items():
            alias = fftconvolve(hi, h, "same")[::2]; file = fftconvolve(x, h, "same")[::2]; want = file - alias
            end = slice(-9 * fs, -fs)
            def top(v): f1, P = welch(v[end], fs, nperseg=4096); return P[f1 > 15000].sum()
            ref = top(want); d = lambda p: 10 * np.log10(p / ref + 1e-30)
            (_, a1, w1), cut = through("bell-clean-follow", file, alias, want)
            (_, a2, w2), _ = through("bell-half", file, alias, want)
            f1, Pa = welch(alias[end], fs, nperseg=4096); _, Pw = welch(want[end], fs, nperseg=4096); u = f1 / (fs / 2); g = G(u, *clean(.88)); t = f1 > 15000
            print(f"{kind+' '+air:26}{adc:22}{cut:6.3f} |{d(top(alias)):12.1f} | {d((Pa*g**2)[t].sum()):18.1f} / {d((Pw*(1-g)**2)[t].sum()):6.1f} | {d(top(a1)):16.1f} / {d(top(want - w1)):6.1f} | {d(top(a2)):16.1f} / {d(top(want - w2)):6.1f}")
print("\nHi-res files: music falling 3.5 dB per kHz to a floor, plus shaped noise rising from a given frequency")
for fs in (88200, 96000, 192000):
    for start, name in ((None, "no hump"), (25000, "from 25 kHz (64-times DSD origin)"), (45000, "from 45 kHz")):
        if start and start > fs * .49: continue
        n = SEC * fs // 2; m = shaped(n, fs, lambda f: np.maximum(-3.5e-3 * f, -140))
        z = 0 * m if start is None else shaped(n, fs, lambda f: np.where(f < start, -3.5e-3 * start - (start - f) * .002, np.minimum(-3.5e-3 * start + (f - start) * .004, -60)))
        c = cuts((m + z) / np.abs(m).max() / 2, fs, fs * 2)[-1]; w = (1 - .725) / 5.4106
        f1, Pz = welch(z, fs, nperseg=4096); u = f1 / (fs / 2); e = lambda c: 10 * np.log10((Pz * G(u, c, w)**2).sum() / Pz.sum()) if start else 0
        print(f"  {fs/1e3:5.1f}k {name:36} cut {c:.3f} = {c*fs/2e3:5.1f} kHz; noise kept: fixed {e(.725):6.1f} dB, adaptive {e(c):6.1f} dB; at 20 kHz {20*np.log10(G(4e4/fs, c, w)):.3f} dB")
print("\nBetween two filters: halfway from one to the next, against the true Gaussian edge there")
u = np.linspace(0, 1.2, 4801)
for lab, a, b in (("base .88/.89", clean(.88), clean(.89)), ("base .92/.93", clean(.92), clean(.93)), ("hi-res .70/.725", (.70002, .05128), (.72502, .05128))):
    mix = (G(u, *a) + G(u, *b)) / 2; mid = G(u, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
    print(f"  {lab:16} largest difference {np.abs(mix - mid).max():.4f} of full scale; always falling: {bool((np.diff(mix) <= 0).all())}; at Nyquist {20*np.log10(mix[4000]):.1f} dB")
print("\nThe glide: fastest change of gain anywhere, at one step per half second")
for lab, s, w in (("base", .01, .01473), ("hi-res", .025, .05082)): print(f"  {lab:7} {s / .5 / (np.sqrt(2*np.pi) * w):.2f} of full scale per second, at the cut itself")
x = shaped(20 * 44100, 44100, lambda f: -40 * f / 22050); x[8 * 44100:] *= 0
print("\nThen silence: cut each second", cuts(x / np.abs(x).max() / 2, 44100, 88200)[::2])
