# SPDX-License-Identifier: MIT
"""Study 9. The small constants of the adaptive filter's listener (src/follow.rs), one by one.

A copy of the listener in Python, first checked against the real program, then run with other constants on recordings
made as in study 6. Run: python3 -I 09_listener.py   (under a minute)
"""
import os, subprocess, tempfile
import numpy as np
from scipy.signal import firwin, kaiserord, remez, fftconvolve
BELL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../target/release/examples/bell")   # cargo build --release -p dsp-gauss --example bell
LEAK = [-3.8, -6.3, -9.8, -14.4, -20.3, -27.9, -38.0, -52.2, -79.4]
dB = lambda p: 10 * np.log10(np.maximum(p, 1e-300))
def frames(x, size=16384):
    a = 2 * np.pi * np.arange(size) / size; w = .35875 - .48829 * np.cos(a) + .14128 * np.cos(2 * a) - .01168 * np.cos(3 * a)
    x = np.clip(x, -2, 2); return np.array([np.abs(np.fft.rfft(w * x[i:i + size]))**2 for i in range(0, len(x) - size + 1, size // 2)])
def averages(F, fs, memory=10.):             # the running spectrum after each frame
    slow = (F.shape[1] - 1) / (memory * fs); P = np.zeros(F.shape[1]); out = []
    for k, f in enumerate(F): P = P + max(slow, 1 / (k + 1)) * (f - P); out.append(P)
    return out
def mean(P, a, b): n = len(P) - 1; return P[int(a * n):min(int(b * n), n + 1)].mean()
def notch(P, median=True):                   # the level before the notch: median of the lines, or their mean
    x = (np.arange(12) - 5.5) * .025; s = min(0, (x * [dB(mean(P, .55 + .025 * i, .575 + .025 * i)) for i in range(12)]).sum() / (x * x).sum())
    n = len(P) - 1; band = P[int(.952 * n):int(.989 * n)]
    return s, dB(np.sort(band)[len(band) // 2] if median else band.mean()) + s * (1 - .9705) - dB(P[-3:].sum() / 3)
def fold(P, median=True):
    if climb(P, start=.75)[0] > 4: return .88
    s, depth = notch(P, median)
    if depth > 30: return .93
    g = np.arange(0, .159, .001); ok = np.interp(g, np.arange(9) * .02, LEAK) + 2 * g * s <= -40
    return 1 - (g[ok.argmax()] if ok.any() else .159)
def middle(P, a, b): n = len(P) - 1; return np.median(P[int(a * n):int(b * n)])
def climb(P, start, width=.025, level=middle):   # the largest rise above the lowest level so far, as a power ratio, and the cut
    low, place, worst, at = np.inf, .725, 0, start; cut = None
    while at + width <= 1:
        v = level(P, at, at + width)
        if v < low: low, place = v, at + width / 2
        else:
            worst = max(worst, v / low)
            if v > 4 * low and cut is None: cut = place
        at += width
    return worst, cut or .725
def shaped(rng, n, rate, level):
    X = np.fft.rfft(rng.standard_normal(n)); return np.fft.irfft(X * 10 ** (level(np.fft.rfftfreq(n, 1 / rate)) / 20), n)
def notes(rng, n, rate, slope, top):
    y = np.zeros(n); t = np.arange(int(.35 * rate)) / rate; soft = np.minimum(1, np.minimum(t, t[-1] - t) / .01); soft = np.sin(np.pi / 2 * soft)**4   # no click at either end
    for at in np.arange(0, n / rate - .4, .2):
        f0 = 220 * 2 ** (rng.integers(0, 36) / 12); i = int(at * rate)
        for f in f0 * np.arange(1, int(top / f0) + 1): y[i:i + len(t)] += 10 ** (slope(f) / 20) * np.sin(2 * np.pi * f * t + rng.uniform(0, 6.3)) * np.exp(-t * (4 + f / 3000)) * soft
    return y + shaped(rng, n, rate, lambda f: slope(f) - 30)
fs, SEC = 44100, 12; n = 2 * fs * SEC
ADC = {"leaky": remez(65, [0, .46, .5813, 1], [1, 0], weight=[1, 60], fs=2), "half-band": remez(95, [0, .4535, .5465, 1], [1, 0], fs=2),
       "folds nothing": remez(401, [0, .484, .4995, 1], [1, 0], weight=[1, 5], fs=2)}
taps, beta = kaiserord(80, .0012); ADC["folds nothing, notch 9 Hz"] = firwin(taps | 1, .4992, window=("kaiser", beta), fs=2)   # empty from 0.4998 fs
files = {k: [] for k in ADC}
for seed in range(10):
    slope = [0, -40, -77][seed % 3]; rng = np.random.default_rng(seed); lev = lambda f: slope * f / 22050
    x = notes(rng, n, 2 * fs, lev, 40000) if seed in (4, 5, 6, 7, 8) else shaped(rng, n, 2 * fs, lev)
    for k, h in ADC.items(): y = fftconvolve(x, h, "same")[::2]; files[k].append(y / np.abs(y).max() * .9)
def program(x, rate):
    with tempfile.TemporaryDirectory() as d:
        x.tofile(d + "/i"); o = subprocess.run([BELL, "run", "bell-clean-follow", str(rate), str(rate), "1", d + "/i", "/dev/null"], capture_output=True, text=True, check=True).stdout
    return float([l for l in o.splitlines() if " s  cut" in l][-1].split()[3])
print("(a) this copy against the program: cut wanted at the end of 12 s, and the program's cut, which moves in steps of .01")
for k in files:
    print(f"  {k:26}", *(f"{fold(averages(frames(x), fs)[-1]):.3f}/{program(x, fs):.2f}" for x in files[k]))
print("\n(b) SIZE and NOTCH: how far the last 3 lines before Nyquist lie below the trend, dB: least and most over 10 recordings,")
print("    at any time after 8 spectra. The level before Nyquist is the lines' median (as built) or their mean")
sets = {size: {k: [averages(frames(x, size), fs)[7:] for x in v] for k, v in files.items()} for size in (4096, 16384, 32768)}
for median in (True, False):
    for size, spectra in sets.items():
        r = {k: [notch(P, median)[1] for x in v for P in x[::4]] for k, v in spectra.items()}
        print(f"  {'median' if median else 'mean':6} {size:6} samples", *(f"  {k}: {min(v):5.1f} .. {max(v):5.1f}" for k, v in r.items()))
F = [frames(x) for k in ("leaky", "half-band") for x in files[k]]
print("\n(c) FIRST: wanted cut after so many spectra, against the one after 12 s. Largest difference in 20 recordings, in steps of .01")
for median in (True, False):
    runs = [[fold(P, median) for P in averages(f, fs)] for f in F]
    print("  median" if median else "  mean  ", *(f"{m}: {max(abs(r[m - 1] - r[-1]) for r in runs) / .01:.2f}  " for m in (1, 2, 4, 8, 16, 32)))
print("\n(d) MEMORY and the reluctance of 3/4 step: how much the wanted cut still wanders in the second half, in steps, largest of 20")
for mem in (1, 3, 10, 30): print(f"  {mem:3} s: {max(np.ptp([fold(P) for P in averages(f, fs, mem)][32:]) for f in F) / .01:.2f}", end="")
print("\n\n(e) CEILING: a broken sample every second, cut wanted in 10 leaky recordings: without, with samples of 2 (the ceiling), with 1e6 unlimited")
def broken(x, v): y = x.copy(); y[::fs] = v; return y
def loose(x): a = 2 * np.pi * np.arange(16384) / 16384; w = .35875 - .48829 * np.cos(a) + .14128 * np.cos(2 * a) - .01168 * np.cos(3 * a); return np.array([np.abs(np.fft.rfft(w * x[i:i + 16384]))**2 for i in range(0, len(x) - 16383, 8192)])
for lab, f in (("none", lambda x: frames(x)), ("2", lambda x: frames(broken(x, 2))), ("1e6", lambda x: loose(broken(x, 1e6)))):
    print(f"  {lab:5}", *(f"{fold(averages(f(x), fs)[-1]):.3f}" for x in files["leaky"]))
print("\n(f) RISE: largest rise of the spectrum above 20 kHz, in dB (the limit is 6), and the cut. Level of a band: the lines' median (as built) | their mean")
for rate in (96000, 192000):
    m = rate * SEC; music = lambda f: np.maximum(-3.5e-3 * f, -140)
    rows = {"falling noise": [shaped(np.random.default_rng(s), m, rate, music) for s in range(4)],
            "notes to 30 kHz": [notes(np.random.default_rng(s), m, rate, music, 30000) for s in range(2)]}
    z = lambda start: lambda f: np.where(f < start, -200, np.minimum(-3.5e-3 * start + (f - start) * .004, -60))
    rows["with a hump from 30 kHz"] = [x + shaped(np.random.default_rng(9), m, rate, z(30000)) for x in rows["falling noise"][:2] + rows["notes to 30 kHz"][:1]]
    t = np.arange(m) / rate; x = rows["falling noise"][0]
    rows["steady tone, 27 kHz, -60 dB"] = [x + np.abs(x).max() * 1e-3 * np.sin(2 * np.pi * 27000 * t)]
    for lab, xs in rows.items():
        S = [averages(frames(x / np.abs(x).max()), rate)[-1] for x in xs]
        r = [[climb(P, 4e4 / rate, level=l) for P in S] for l in (middle, mean)]
        print(f"  {rate/1e3:5.0f}k {lab:28}", " | ".join(" ".join(f"{max(0, dB(a)):5.1f} dB, {c:.3f} " for a, c in row) for row in r))
print("\n(g) CDs: largest rise above a starting frequency (in Nyquists), dB, over the recordings; above 6 the filter rests at 0.88")
quiet = [x for k in files for x in files[k]]
hump = [x + shaped(np.random.default_rng(7), len(x), fs, lambda f, k=k: 20 * np.log10(np.std(x)) + k - ((f - 15500) / 1000)**2) for x in files["half-band"] for k in (-30, -10)]
hiss = [x + shaped(np.random.default_rng(8), len(x), fs, lambda f, k=k: np.where(f < .875 * fs / 2, -400, 20 * np.log10(np.std(x)) + k)) for x in files["folds nothing"] for k in (-40, -20)]
for lab, xs in (("music, 40 recordings", quiet), ("with a hump at 15.5 kHz", hump), ("noise in the last eighth", hiss)):
    S = [averages(frames(x), fs)[-1] for x in xs]
    print(f"  {lab:26}", "  ".join(f"from {s}: {min(r):5.1f} .. {max(r):5.1f}" for s in (.55, .65, .75, .85) for r in [[max(0, dB(climb(P, s)[0])) for P in S]]))
