# SPDX-License-Identifier: MIT
"""Music-like stereo for the headphone studies. Built on dsp-level/design/music.py, which makes hot masters; added here is what matters for
a stage: how the sound lies between the channels. Unlike real music it has no singer, few instruments and exact repeats; its spectrum falls like
music's and its peaks are those of loud masters. Same output on every run."""
import sys, pathlib, tempfile, numpy as np, functools
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2]/"dsp-level/design"))
from music import track, master, FS
from scipy.signal import fftconvolve, butter, sosfilt

VERSION = 1
def speech(seconds, rng, pitch=120):
    """A voice-like sound: pulses through moving resonances, with hiss and pauses."""
    n = int(seconds*FS); t = np.arange(n)/FS; f0 = pitch*(1+.15*np.sin(2*np.pi*.7*t)+.05*np.sin(2*np.pi*3.1*t)); ph = np.cumsum(f0)/FS
    x = np.diff(np.floor(ph), prepend=0)+.004*rng.normal(size=n); out = np.zeros(n); hop = int(.09*FS); win = np.hanning(2*hop)
    for i in range(0, n-2*hop, hop):
        seg = x[i:i+2*hop]*win; S = np.fft.rfft(seg, 4*hop); f = np.fft.rfftfreq(4*hop, 1/FS); H = 0
        if rng.random() < .15: continue
        for lo, hi, bw, g in ((300, 800, 90, 1), (900, 2200, 120, .5), (2400, 3000, 180, .25), (3300, 3900, 250, .12)): c = rng.uniform(lo, hi); H = H+g/(1+1j*(f-c)/bw)
        if rng.random() < .25: H = .15*(f > 4000)
        out[i:i+4*hop] += np.fft.irfft(S*H)[:len(out[i:i+4*hop])]
    return out/np.abs(out).max()
def room(seconds, t60, rng):
    n = int(seconds*FS); return rng.normal(size=(2, n))*10**(-3*np.arange(n)/FS/t60)
def norm(x, db=0.): return x/np.abs(x).max()*10**(db/20)

@functools.lru_cache(None)
def tracks(seconds=5):
    """Kept in the temporary folder between runs: they take half a minute to make."""
    keep = pathlib.Path(tempfile.gettempdir())/f"zeeflow-programme-{VERSION}-{seconds}.npz"
    if keep.exists():
        with np.load(keep) as z: return {k: z[k] for k in z.files}
    T = make(seconds); np.savez(str(keep)+".part.npz", **T); pathlib.Path(str(keep)+".part.npz").replace(keep); return T
def make(seconds):
    rng = np.random.default_rng(3); T = {}
    T["loud pop master"] = master(track(1, 118, seconds), 6)
    T["dance, clipped"] = master(track(2, 126, seconds, hats=.7, drums=1.2), 8, 3)
    v = speech(seconds, rng); T["speech, middle"] = norm(np.stack([v, v]), -3)
    a = track(5, 90, seconds, drums=0, pad=.3, bass=.3, pluck=1., hats=0); mono = a.mean(0); wet = np.stack([fftconvolve(mono, h)[:len(mono)] for h in room(1.5, 1.6, rng)])
    T["acoustic in a hall, quiet"] = norm(a+wet*.9*a.std()/wet.std(), -12)
    left = track(7, 104, seconds, drums=1., bass=.8, pad=0, pluck=0, hats=.4).mean(0); right = track(8, 104, seconds, drums=0, bass=0, pad=.7, pluck=.8, hats=0).mean(0)+.5*norm(speech(seconds, rng, 180))*np.abs(left).max()
    T["1960s, hard left and right"] = norm(np.stack([norm(left), norm(right, -1)]))
    s = np.zeros((2, len(mono)))
    for k in range(4):                                                       # an orchestra before two microphones 60 cm apart
        y = track(20+k, 70+3*k, seconds, drums=0, bass=.5*(k == 3), pad=1., pluck=.4, hats=0).mean(0); d = (k-1.5)/1.5*.6*.7/344*FS; Y = np.fft.rfft(y); w = 2*np.pi*np.arange(len(Y))/len(y)
        s += np.stack([np.fft.irfft(Y*np.exp(-1j*w*(20+d*g)), len(y)) for g in (.5, -.5)])
    T["spaced microphones"] = master(s, 3)
    return T
def through(x, near, far):
    """Runs a stage given as functions of frequency on stereo x; the signal is padded, nothing wraps."""
    n = 2**int(np.ceil(np.log2(x.shape[1]+8192))); X = np.fft.rfft(x, n); f = np.fft.rfftfreq(n, 1/FS); f[0] = 1e-3; a, b = near(f), far(f)
    return np.fft.irfft(np.stack([a*X[0]+b*X[1], a*X[1]+b*X[0]]), n)
def true_peak(x):
    X = np.fft.rfft(x); n = x.shape[1]; return 20*np.log10(np.abs(np.fft.irfft(X*4, 4*n)).max())
