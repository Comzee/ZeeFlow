# SPDX-License-Identifier: MIT
"""The scanner: its interpolator, its loudness filter at every rate, and its peaks against an ideal interpolation."""
import os, subprocess, tempfile, time
import numpy as np
from scipy.signal import freqz
import limiter_study, music
from level_program import EXE

# the interpolator of src/analysis.rs, same formula
t = 48-np.arange(96)[None, :]-1+np.arange(8)[:, None]/8; w = np.kaiser(1, 1)
h = np.sinc(t)*np.i0(0.1102*71.3*np.sqrt(np.maximum(0, 1-(t/48)**2)))/np.i0(0.1102*71.3); h /= h.sum(1, keepdims=True)
f = np.array([0.1, 0.3, 0.4, 0.4535, 0.46, 0.47, 0.4757, 0.48, 0.49, 0.5])
H = np.array([[np.sum(p*np.exp(2j*np.pi*x*tt)) for x in f] for p, tt in zip(h, t)])
print("interpolator, level by frequency (share of the sample rate), dB: smallest and largest of the 8 phases")
for x, col in zip(f, H.T): print(f"  {x:.4f}  {20*np.log10(np.abs(col)).min():+9.5f} {20*np.log10(np.abs(col)).max():+9.5f}")
print(f"largest possible output for samples of 1: {20*np.log10(np.abs(h).sum(1).max()):+.2f} dB")

def k(fs, f):                                          # Biquad::moved of src/analysis.rs
    r = (48000-fs)/(48000+fs)
    move = lambda c: [c[0]+r*(c[1]+r*c[2]), 2*r*(c[0]+c[2])+(1+r*r)*c[1], c[2]+r*(c[1]+r*c[0])]
    shelf = [1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, 0.73248077421585]
    high = [1, -2, 1], [1, -1.99004745483398, 0.99007225036621]
    return np.prod([freqz(move(b), move(a), f, fs=fs)[1] for b, a in (shelf, high)], axis=0)
f = np.geomspace(20, 20000, 400); db = lambda x: 20*np.log10(np.abs(x))
table = lambda f: db(freqz([1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, 0.73248077421585], f, fs=48000)[1]*freqz([1, -2, 1], [1, -1.99004745483398, 0.99007225036621], f, fs=48000)[1])
pink = lambda r: 10*np.log10(np.mean(10**(r/10)))
print("\nloudness filter against the printed 48 kHz table, 20 Hz to 20 kHz: largest difference; error for pink noise")
for fs in (44100, 48000, 88200, 96000, 192000, 384000, 768000): d = db(k(fs, f)); print(f"  {fs:7d} Hz  {np.abs(d-table(f)).max():.2e} dB   {pink(d)-pink(table(f)):+.4f} dB")

print("\ntrue peak: this scanner against 16 times ideal (FFT) interpolation; and its speed")
p = os.path.join(tempfile.gettempdir(), "scan.f64")
for name, x in limiter_study.material():
    x.T.astype("<f8").tofile(p); start = time.time()
    line = subprocess.run([EXE, "scan", "44100", "2", p], capture_output=True, text=True, check=True).stdout.split(": ", 1)[1].strip(); s = time.time()-start
    print(f"  {name:26s} ideal {20*np.log10(np.abs(music.upsample(x, 16)).max()):+.3f}   {line}   {10/s:.0f} x real time")
