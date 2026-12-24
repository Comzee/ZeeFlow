# SPDX-License-Identifier: MIT
"""The running Rust code against a second, direct calculation in higher precision, written from the description only.

1. Volume: the ramp against 40-digit arithmetic.
2. Limiter: every formula of the module's description done the slow way in 80-bit arithmetic.
3. How much of the limiter's 1/44100 s steps is left in the output at 705.6 kHz.
4. The published limiter test (sautium.net/hqplayer/atlas/method) replayed.
"""
import os, subprocess, tempfile
import numpy as np
from mpmath import mp, mpf
from level_program import EXE
mp.dps = 40
D = tempfile.mkdtemp(); A, B = f"{D}/a", f"{D}/b"
def level(cmd, x, *args):
    np.asarray(x, "<f8").tofile(A); subprocess.run([EXE, cmd, A, B, *map(str, args)], check=True, capture_output=True)
    return np.fromfile(B, "<f8")

# 1 ---------------------------------------------------------------------------------------------------------------
def smooth9(x): return x**5*(126-420*x+540*x**2-315*x**3+70*x**4)
for rate in (44100, 705600):
    n = rate//10; g = level("volume", np.ones(2*n), rate, 1, -3, -20, 0.05)
    g0, g1 = mpf(10)**(mpf(-3)/20), mpf(10)**(mpf(-20)/20); start = n//2; err = mpf(0)
    for i in list(range(0, 2*n, max(1, n//700))):
        x = min(mpf(1), max(mpf(0), mpf(i-start+1)/n)); err = max(err, abs(mpf(float(g[i]))-(g0+(g1-g0)*smooth9(x))))
    print(f"volume, {rate} Hz: largest error of the gain {mp.nstr(err, 3)} ({mp.nstr(20*mp.log10(err), 4)} dB re full scale)")

# 2 ---------------------------------------------------------------------------------------------------------------
L = np.longdouble
def slow_limiter(x, rate, C=1.0, T=1.0, look=5.0, hold=(50.0, 5000.0), grace=0.0):
    step = 2**int(np.log2(rate//44100)); fs = rate/step; n = int(np.ceil(look*1e-3*fs))
    x = np.concatenate([x, np.zeros(-len(x) % step + (n+3)*step)]).astype(L); K = len(x)//step
    peak = np.abs(x).reshape(K, step).max(1); over = np.where(peak > T, 20*np.log10(np.maximum(peak, L(1e-300))/T), L(0))
    lo, hi = (h*1e-3*fs for h in hold); take = 1-np.exp(-L(1)/(grace*1e-3*fs)) if grace else L(1); margin = 20*np.log10(L(C)/L(T))
    down = np.zeros(K, L); now = L(0); busy = L(0); wait = L(0); patience = L(1)
    for k in range(K):
        held = over[max(0, k-n-2):k+1].max()
        busy = min(max(busy+(L(1) if now > 0 or held > 0 else -L("0.1")), L(0)), hi)
        if held > 0 and held >= now-L("0.1"): patience = wait = L(min(max(busy, lo), hi))
        if held > now: now += (held-now)*take
        elif wait > 0: wait -= 1
        else: now = max((now+L("0.05"))*np.exp(-1/patience)-L("0.05"), held, L(0))
        now = max(now, held-margin); down[k] = now
    u = (np.arange(n, dtype=L)+L("0.5"))/n; w = (u*(1-u))**2; w /= w.sum()
    pad = np.concatenate([np.zeros(n-1, L), down]); smooth = np.array([np.sum(w*pad[k:k+n]) for k in range(K)])
    c = np.concatenate([np.ones(3, L), 10**(-smooth/20)])              # c[k+3] belongs to step k
    y = np.zeros(len(x), L); t = np.arange(step, dtype=L)/step
    for m in range(K-n-2):                                             # points of steps m+n-1 .. m+n+2
        a, b, d, e = c[m+n-1+3:m+n+3+3]
        y[m*step:(m+1)*step] = x[m*step:(m+1)*step]*((1-t)**3*a+(3*t**3-6*t**2+4)*b+(-3*t**3+3*t**2+3*t+1)*d+t**3*e)/6
    return y
rng = np.random.default_rng(1)
for rate, opts, name in ((44100, {}, "pcm"), (705600, {}, "pcm"), (176400, dict(C=20/14, grace=20.0), "peaks")):
    N = rate//2 if rate < 700000 else rate//4; t = np.arange(N)/rate
    x = (0.9+0.7*np.sin(2*np.pi*9*t))*np.sin(2*np.pi*440*t)+0.2*rng.normal(size=N)
    y = level("limit", x, rate, 1, name); z = slow_limiter(x, rate, **opts)[:N]
    print(f"limiter, {rate} Hz, {name}: input peak {np.abs(x).max():.2f}, largest difference {float(np.abs(y-z).max()):.2e}, unclamped peak of the direct sum {float(np.abs(z).max()):.15f}")

# 3 ---------------------------------------------------------------------------------------------------------------
rate = 705600; N = rate; t = np.arange(N)/rate; x = np.sin(2*np.pi*997*t)*(0.99+0.42*np.exp(-((t-0.5)/0.02)**2))
y = level("limit", x, rate, 1); X = np.abs(np.fft.rfft((y-x)*np.hanning(N)))/(N/4); f = np.arange(len(X))*rate/N
band = lambda a, b: 20*np.log10(X[(f >= a) & (f < b)].max()+1e-30)
print("a smooth 3 dB swell in a 997 Hz tone, strongest part of the change, dBFS:")
for a, b in ((900, 1100), (2000, 3000), (10000, 20000), (20000, 40000), (42000, 46200), (86000, 90500), (100000, 350000)): print(f"  {a:6d} to {b:6d} Hz  {band(a, b):7.1f}")

# 4 ---------------------------------------------------------------------------------------------------------------
db = lambda v: 20*np.log10(v)
pair = np.sin(2*np.pi*19000*t)+np.sin(2*np.pi*20000*t); pair /= np.abs(pair).max()
print("two tones, 19 and 20 kHz, peak 0.00 dBFS: output identical to input:", np.array_equal(level("limit", pair, rate, 1), pair))
tone = np.sqrt(2)*np.sin(2*np.pi*(np.arange(rate) % 64)/64+np.pi/4)
x = np.concatenate([tone, np.zeros(4*rate), [0.5], np.zeros(rate//10)]); y = level("limit", x, rate, 1); s = slice(rate//2, rate)
print(f"tone at 11025 Hz, peak +3.01 dBFS, 1 s: limiter {db(np.abs(y[s]).max()/np.abs(x[s]).max()):+.4f} dB, output peak {db(np.abs(y).max()):+.4f} dBFS (published: -3.01 dB, 0.00 dBFS)")
print(f"one sample at -6.02 dBFS, 4 s later: limiter {db(y[5*rate]/0.5):+.4f} dB (published: -3.01 dB)")
