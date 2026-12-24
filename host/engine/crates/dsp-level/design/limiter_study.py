# SPDX-License-Identifier: MIT
"""The known ways to keep hot music under full scale, on the same six synthetic masters at 352.8 kHz.

usage: limiter_study.py [part]     part 0, 1 or 2 runs two of the tracks, 3 the first three with the right side 3 dB softer; no part runs all.
The look-ahead forms are the crate itself (its program `level`), so this measures the shipping code.

Columns, 20 Hz-20 kHz, error = output - gain * input:
  err     gain = one number for the track 
  fast    gain = one number per 46 ms frame, which leaves what is not a mere change of level: distortion
  NMR     loudest `fast` error against the music's masking in the same frame and auditory band, 99th percentile of frames
  heard   share of frames with NMR above 0 dB
  loss    mean gain;  ride  standard deviation of the frame gains;  image  largest L/R gain difference
  lean    share of frames in which the two gains differ by more than 1 dB
"""
import os, subprocess, sys, tempfile
import numpy as np
import music
from level_program import EXE
UP, FS = 8, 44100
TMP = os.path.join(tempfile.gettempdir(), "limiter_study"); os.makedirs(TMP, exist_ok=True)

def material():
    path = os.path.join(TMP, "tracks.npz")
    if not os.path.exists(path):
        t = list(music.tracks())
        np.savez(path, names=[n for n, _ in t], x=np.array([x for _, x in t]))
    z = np.load(path); return list(zip(z["names"], z["x"]))

def limiter(y, *cfg):
    a, b = os.path.join(TMP, f"in{os.getpid()}"), os.path.join(TMP, f"out{os.getpid()}")
    y.T.astype("<f8").tofile(a)
    msg = subprocess.run([EXE, "limit", a, b, str(FS*UP), "2", *cfg], capture_output=True, text=True, check=True).stdout
    return np.fromfile(b, "<f8").reshape(-1, 2).T, msg

def one(y, *cfg):
    out = [limiter(np.vstack([c, c]), *cfg) for c in y]
    return np.vstack([o[0][0] for o in out]), out[0][1]

def soft(y, t=10**(-1/20)):
    a = np.abs(y); return np.where(a > t, np.sign(y)*(t+(1-t)*np.tanh((a-t)/(1-t))), y)

L = lambda look, h0, h1: lambda y: limiter(y, f"look={look}", f"hold={h0}:{h1}")
FORMS = {
    "hard clip":                          lambda y: (np.clip(y, -1, 1), ""),
    "soft clip, tanh from -1 dB":         lambda y: (soft(y), ""),
    "look-ahead 1.5 ms, no hold":         L(1.5, 0.1, 0.1),
    "look-ahead 5 ms, no hold":           L(5, 0.1, 0.1),
    "look-ahead 5, hold+release 50 ms":   L(5, 50, 50),
    "look-ahead 5, hold+release 200 ms":  L(5, 200, 200),
    "look-ahead 5, hold+release 1 s":     L(5, 1000, 1000),
    "look-ahead 5, hold+release 5 s":     L(5, 5000, 5000),
    "look-ahead 1.5, patient 50 ms-5 s":  L(1.5, 50, 5000),
    "look-ahead 5, patient 50 ms-5 s":    L(5, 50, 5000),
    "look-ahead 15, patient 50 ms-5 s":   L(15, 50, 5000),
    "look-ahead 5, patient, unlinked":    lambda y: one(y),
    "quick (knee.rs, 40 ms)":             lambda y: limiter(y, "quick"),
    "steady (knee.rs, 4.1 s)":            lambda y: limiter(y, "steady"),
    "simple (dsp-basic, 1.5 ms)":         lambda y: limiter(y, "simple"),
}

def down(y):
    n = y.shape[1]//UP; Y = np.fft.rfft(y)[:, :n//2+1]/UP; f = np.fft.rfftfreq(n, 1/FS)
    return np.fft.irfft(Y*((f > 20) & (f < 20000)), n)

N = 2048; W = np.hanning(N)
bark = lambda f: 13*np.arctan(.00076*f)+3.5*np.arctan((f/7500)**2)
fb = np.fft.rfftfreq(N, 1/FS); BAND = np.clip((bark(fb)*2).astype(int), 0, 47)
B = np.array([(BAND == i) for i in range(48)], float)
ctr = (np.arange(48)+.5)/2
# A common textbook model: masking falls 27 dB per Bark downwards and 12 upwards, and starts 14.5 dB under the masker.
d = ctr[:, None]-ctr[None, :]; SPREAD = 10**((-14.5-np.where(d > 0, 12*d, -27*d))/10)

def frames(x): return np.lib.stride_tricks.sliding_window_view(x, N, axis=1)[:, ::N//2]
def measure(x, y):
    g = np.sum(x*y)/np.sum(x*x); db = lambda a, b: 10*np.log10(np.sum(a*a)/np.sum(b*b)+1e-30)
    fx, fy = frames(x), frames(y)
    gf = np.sum(fx*fy, 2)/(np.sum(fx*fx, 2)+1e-20)
    e = fy-gf[..., None]*fx
    band = lambda s: (np.abs(np.fft.rfft(s*W))**2) @ B.T
    quiet = 1e-9*N
    nmr = 10*np.log10(np.max(band(e)/(band(gf[..., None]*fx) @ SPREAD.T+quiet), 2)+1e-12)
    G = 20*np.log10(gf)
    return db(y-g*x, g*x), 10*np.log10(np.mean(e*e)/np.mean(fx*fx)+1e-30), np.percentile(nmr, 99), 100*np.mean(nmr > 0), G.mean(), G.std(), np.max(np.abs(G[0]-G[1])), 100*np.mean(np.abs(G[0]-G[1]) > 1)

if __name__ == "__main__":
    tracks = material()
    tracks += [(f"{n}, right side 3 dB softer", x*np.array([[1], [.7]])) for n, x in tracks[:3]]
    if len(sys.argv) > 1: p = int(sys.argv[1]); tracks = tracks[6:] if p == 3 else tracks[2*p:2*p+2]
    for name, x in tracks:
        y = music.upsample(x, UP); ref = down(y)
        print(f"\n{name}: true peak {20*np.log10(np.abs(y).max()):+.2f} dBFS")
        print(f"{'':36s}{'err':>8s}{'fast':>8s}{'NMR':>7s}{'heard%':>8s}{'loss':>7s}{'ride':>7s}{'image':>7s}{'lean%':>7s}  peak")
        for form, f in FORMS.items():
            z, msg = f(y)
            m = measure(ref, down(z))
            print(f"{form:36s}{m[0]:8.1f}{m[1]:8.1f}{m[2]:7.1f}{m[3]:8.1f}{m[4]:7.2f}{m[5]:7.2f}{m[6]:7.2f}{m[7]:7.1f}  {np.abs(z).max():.12f}  {msg.split(',')[0]}")
        sys.stdout.flush()
