# SPDX-License-Identifier: MIT
"""The limiter above hearing against the older ones, a hard clip and a tanh, on twelve synthetic masters.

usage: overs_study.py [part=0..3] [seed=0] [rate=352800] [boost=0] [forms=a,b..] [name ..]
  part    three tracks each, about a minute; no part and no names: all, about five minutes
  seed    0 is the material the limiter was tuned on; any other number makes other music by the same recipes
  boost   a bass shelf of so many dB (120 Hz) ahead of the limiter
Extra settings with a = and a : in them (look=20, most=-26 ..) go to the program `overs`.

Columns, 20 Hz to 20 kHz, error = output - gain * input, the gain one number per frame and channel (so a mere change of level is no error):
  NMR     error against the masking model of dsp-level's limiter_study.py, frames of 46 ms, 99th percentile of frames, dB. Below 0: not heard
  fixed   the same model without that script's wall at 20 Hz, which rings where loud bass changes its level and reads that as distortion
  strict  a second, stricter model: frames of 12 ms, which see what comes before a loud moment; tones mask by 14.5 dB + 1 a Bark less,
          steeper slopes, and the threshold of hearing in quiet, with a full-scale sine at 100 dB SPL
  plain   no model: error against the music in the same octave and frame of 46 ms, the worst octave, 99th percentile of frames, dB
  loss    mean gain, dB;  ride  standard deviation of the frame gains, dB;  image  largest difference of the two channels' gains, dB
  >20k    all that is above 20 kHz, dB against a full-scale sine, mean over the track
  peak    the largest sample
Last lines: on how many tracks ours is no worse than an older one in distortion, loss and ride at once, by NMR and by `fixed`. Errors below -100 dB
count as none.
"""
import os, sys
import numpy as np
import program, music, nasty, limiter_study as S
from music import track, master
FS = 44100

SIX = [
    ("pop, limited 6 dB",      lambda s: master(track(1+s, 118), 6)),
    ("dance, clipped 3 dB",    lambda s: master(track(2+s, 126, hats=.7, drums=1.2), 8, 3)),
    ("rock, clipped 1 dB",     lambda s: master(track(3+s, 140, pad=.9, bass=.8), 5, 1)),
    ("electronica, codec",     lambda s: master(track(4+s, 128, pluck=.9, hats=.8), 9, 2, 16000)),
    ("acoustic, just limited", lambda s: master(track(5+s, 90, drums=0.35, pad=.3, pluck=1.0, hats=.15), 2)),
    ("hardly touched",         lambda s: master(track(6+s, 72, drums=0.8, pad=.4, pluck=.6, hats=.3), 0.5)),
]
NASTY = [("bass drops", nasty.bass_drop, 11), ("applause", nasty.applause, 12), ("one voice over silence", nasty.voice, 13),
         ("square synths, clipped", nasty.square_synth, 14), ("quiet, then a wall", nasty.quiet_then_wall, 15), ("brass", nasty.brass, 16)]
TRACKS = SIX + [(n, lambda s, f=f, own=own: f(own+s)) for n, f, own in NASTY]

def material(shift):
    """Made once, then read from a file."""
    path = os.path.join(S.TMP, f"twelve-{shift}.npz")
    if not os.path.exists(path):
        t = [(n, f(1000*shift)) for n, f in TRACKS]
        np.savez(path+f".{os.getpid()}.npz", x=np.array([x for _, x in t])); os.replace(path+f".{os.getpid()}.npz", path)
    return list(zip([n for n, _ in TRACKS], np.load(path)["x"]))

def shelf(x, db, hz=120):
    f = np.fft.rfftfreq(x.shape[1], 1/FS); a = 10**(db/20)
    return np.fft.irfft(np.fft.rfft(x)*(1+(a-1)/(1+(f/hz)**4)**.5), x.shape[1])

old = lambda *cfg: lambda y, rate: program.run(S.EXE, y, rate, *cfg)[0]
FORMS = {
    "clip":     lambda y, rate: np.clip(y, -1, 1),
    "tanh":     lambda y, rate: S.soft(y),
    "patient":  old(),
    "steady":   old("steady"),
    "keep":     old("keep"),
    "quick":    old("quick"),
    "crest":    old("crest"),
    "ultrasonic": None,
}

# The second model: its own frames, bands, slopes and offsets, and the threshold in quiet.
M = 512; WIN = np.hanning(M); FM = np.fft.rfftfreq(M, 1/FS); ZM = S.bark(FM)
BM = np.array([(ZM >= z) & (ZM < z+1) for z in range(25)], float); BM = BM[BM.sum(1) > 0]; CM = BM @ ZM/BM.sum(1)
DM = CM[:, None]-CM[None, :]; SM = 10**(-np.where(DM > 0, 15*DM, -30*DM)/10)*10**(-(14.5+CM)/10)[None, :]
# SOURCE: public | threshold in quiet: E. Terhardt, "Calculating virtual pitch", Hearing Research 1, 1979
khz = np.maximum(FM, 30)/1000; QUIET = 3.64*khz**-.8-6.5*np.exp(-.6*(khz-3.3)**2)+1e-3*khz**4
FULL = np.sum(WIN)**2/4                                                          # power of a full-scale sine's bin
QB = np.array([np.min(QUIET[b > 0]) for b in BM])
def strict(x, y):
    top = []
    for c in range(len(x)):
        fx, fy = (np.lib.stride_tricks.sliding_window_view(v, M)[::M//2] for v in (x[c], y[c]))
        g = np.sum(fx*fy, 1)/(np.sum(fx*fx, 1)+1e-20)
        power = lambda s: np.abs(np.fft.rfft(s*WIN))**2 @ BM.T/(FULL*1.5)*1e10     # so that a full-scale sine reads 100 dB
        top.append(np.max(10*np.log10(power(fy-g[:, None]*fx)/(power(g[:, None]*fx) @ SM.T+10**(QB/10))+1e-12), 1))
    return np.percentile(np.concatenate(top), 99)

OCT = np.array([(S.fb >= lo) & (S.fb < 2*lo) for lo in 40*2.0**np.arange(9)], float)
def plain(x, y):
    fx, fy = S.frames(x), S.frames(y); g = np.sum(fx*fy, 2)/(np.sum(fx*fx, 2)+1e-20)
    power = lambda s: np.abs(np.fft.rfft(s*S.W))**2 @ OCT.T
    r = 10*np.log10(power(fy-g[..., None]*fx)/(power(fx)+1e-9*S.N)+1e-15)
    return np.percentile(np.max(r, 2), 99)

def above(y, rate):
    P = np.sum(np.abs(np.fft.rfft(y))**2, 0); f = np.fft.rfftfreq(y.shape[1], 1/rate)
    return 10*np.log10(4*np.sum(P[f > 20500])/y.shape[1]**2/len(y)+1e-20)

def soft_down(y):
    """To 44.1 kHz with soft edges from 19 to 21 kHz and no edge at the bottom. The brick wall at 20 Hz in limiter_study.down rings for a second where loud
    bass changes its level; over a quiet passage that reads as an error of up to 12 dB above masking which is not there."""
    n = y.shape[1]//S.UP; Y = np.fft.rfft(y)[:, :n//2+1]/S.UP; f = np.fft.rfftfreq(n, 1/FS)
    return np.fft.irfft(Y*np.cos(np.pi/2*np.clip((f-19000)/2000, 0, 1))**2, n)

def row(ref, y, z, rate):
    m = S.measure(ref, S.down(z)); ref, out = soft_down(y), soft_down(z)
    return m[2], S.measure(ref, out)[2], strict(ref, out), plain(ref, out), m[4], m[5], m[6], above(z, rate), np.abs(z).max()

HEAD = f"{'':14s}{'NMR':>8s}{'fixed':>8s}{'strict':>8s}{'plain':>8s}{'loss':>7s}{'ride':>6s}{'image':>7s}{'>20k':>7s}  peak"
def show(name, r): return f"{name:14s}{r[0]:8.1f}{r[1]:8.1f}{r[2]:8.1f}{r[3]:8.1f}{r[4]:7.2f}{r[5]:6.2f}{r[6]:7.2f}{r[7]:7.1f}  {r[8]:.9f}"

if __name__ == "__main__":
    given = dict(a.split("=", 1) for a in sys.argv[1:] if "=" in a); names = [a for a in sys.argv[1:] if "=" not in a]
    take = lambda key, other: type(other)(given.pop(key, other))
    part, seed, rate, boost, forms = take("part", -1), take("seed", 0), take("rate", 352800), take("boost", 0.0), take("forms", "clip,patient,steady,keep,ultrasonic")
    S.UP = rate//FS; assert rate == S.UP*FS, "a multiple of 44100"
    tracks = [t for i, t in enumerate(material(seed)) if (part < 0 or i//3 == part) and (not names or any(n in t[0] for n in names))]
    better = {}
    for name, x in tracks:
        if boost: x = shelf(x, boost)
        y = music.upsample(x, S.UP); ref = S.down(y); rows = {}
        print(f"\n{name}: true peak {20*np.log10(np.abs(y).max()):+.2f} dBFS at {rate} Hz, seed {seed}\n{HEAD}")
        for form in forms.split(","):
            if form == "ultrasonic": z, said = program.overs(y, rate, *(f"{k}={v}" for k, v in given.items()))
            else: z, said = FORMS[form](y, rate), ""
            rows[form] = row(ref, y, z, rate); print(show(form, rows[form]), "", said, flush=True)
        b = rows.get("ultrasonic")
        for old in {"patient", "steady", "keep"} & rows.keys() if b else ():
            a = rows[old]
            for by, name in enumerate(("NMR", "fixed")):
                better[name, old] = better.get((name, old), 0)+(b[by] <= max(a[by], -100) and b[4] >= a[4]-1e-4 and b[5] <= a[5]+1e-4)
    for name in ("NMR", "fixed") if better else ():
        print(f"\nultrasonic no worse in {name}, loss and ride at once: "+", ".join(f"than {k} {better[name, k]}" for k in ("patient", "steady", "keep") if (name, k) in better)+f" of {len(tracks)} tracks")
