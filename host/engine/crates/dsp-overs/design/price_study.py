# SPDX-License-Identifier: MIT
"""What the ultrasound costs: how much there is, and what comes after the limiter in a real chain.

usage: price_study.py much        ultrasound of the music, of a hard clip and of ours: the worst 3.5 ms and the mean (1 min)
       price_study.py behind      peaks behind filters like those in and after a DAC (1 min)
       price_study.py between     peaks between the samples at 88.2 to 705.6 kHz: what a DAC that interpolates has to make room for (1 min)
       price_study.py bent        in-band distortion of an amplifier or tweeter that bends its input, with and without our pulses (1 min)
"""
import sys
import numpy as np
import program, music, limiter_study as S, overs_study as O
UP = 8; RATE = 44100*UP; S.UP = UP
HARD = ("dance", "bass", "quiet", "brass", "applause", "square")
def forms(y): return {"clip": np.clip(y, -1, 1), "patient": program.run(S.EXE, y, RATE)[0], "ours": program.overs(y, RATE)[0]}

def much():
    w = int(.0035*RATE); print("dB against a full-scale sine, above 20.5 kHz: worst 3.5 ms / mean")
    def above(v):
        V = np.fft.rfft(v); V[:, np.fft.rfftfreq(v.shape[1], 1/RATE) < 20500] = 0; v = np.fft.irfft(V, v.shape[1])
        s = np.cumsum(v**2, 1); return f"{10*np.log10(2*np.max(s[:, w:]-s[:, :-w])/w+1e-20):6.1f}/{10*np.log10(2*np.mean(v**2)+1e-20):6.1f}"
    for name, x in O.material(0):
        if not name.startswith(HARD): continue
        y = music.upsample(x, UP); print(f"{name:26s} music {above(y)}  "+"  ".join(f"{k} {above(z)}" for k, z in forms(y).items()), flush=True)

def behind():
    f = lambda n: np.fft.rfftfreq(n, 1/RATE)
    ways = {"4x": None, "1 pole 50 kHz": lambda f: 1/(1+1j*f/5e4), "2 poles 100 kHz": lambda f: 1/(1-(f/1e5)**2+1.414j*f/1e5), "wall 50 kHz": lambda f: f < 5e4, "wall 24 kHz": lambda f: f < 24e3}
    print("largest value behind it, dB over full scale")
    for name, x in O.material(0):
        if not name.startswith(HARD): continue
        y = music.upsample(x[:, 44100*4:44100*8], UP); r = []
        for way, h in ways.items():
            peaks = []
            for z in [y, *forms(y).values()]:
                v = music.upsample(z, 4) if h is None else np.fft.irfft(np.fft.rfft(z)*h(f(z.shape[1])), z.shape[1]); m = v.shape[1]//20
                peaks.append(20*np.log10(np.abs(v[:, m:-m]).max()))
            r.append(f"{way}: "+" ".join(f"{p:+.2f}" for p in peaks))
        print(f"{name:24s} (untouched, clip, patient, ours)  "+" | ".join(r), flush=True)

def between():
    print("largest value between the samples (8 times finer), dB over full scale: untouched, clip, patient, ours")
    for name, x in O.material(0):
        if not name.startswith(HARD): continue
        r = []
        for up in (2, 4, 8, 16):
            y = music.upsample(x[:, 44100*4:44100*7], up); rate = 44100*up
            all_ = [y, np.clip(y, -1, 1), program.run(S.EXE, y, rate)[0], program.overs(y, rate)[0]]; m = rate//5
            r.append(f"{rate/1000:.1f} kHz: "+" ".join(f"{20*np.log10(np.abs(music.upsample(z, 8)[:, 8*m:-8*m]).max()):+.2f}" for z in all_))
        print(f"{name:24s} "+" | ".join(r), flush=True)

def bent():
    """Second and third harmonic of a full-scale sine at so many dB; `treble`: the bending grows with frequency, as in amplifiers short of loop gain and in
    domes near their edge: the input is raised by 6 dB an octave from 5 kHz on, bent, and lowered again."""
    f = np.fft.rfftfreq
    def bend(y, db, treble):
        a = 10**(db/20); H = np.sqrt(1+(f(y.shape[1], 1/RATE)/5000)**2) if treble else 1; v = np.fft.irfft(np.fft.rfft(y)*H, y.shape[1])
        p = 2*a*v**2+4*a*v**3; return y+np.fft.irfft(np.fft.rfft(p)/H, y.shape[1])
    print("distortion against masking (NMR and the stricter model, dB) of the bent signal against the straight one of the same form")
    for name, x in O.material(0):
        if not name.startswith(HARD): continue
        y = music.upsample(x[:, 44100*4:44100*8], UP); z = forms(y); r = []
        for what, db, treble in (("-80 dB", -80, False), ("-80 dB, treble", -80, True), ("-50 dB", -50, False)):
            r.append(f"{what}: "+"  ".join(f"{k} {S.measure(S.down(v), S.down(b))[2]:5.1f}/{O.strict(O.soft_down(v), O.soft_down(b)):5.1f}" for k, v in z.items() for b in [bend(v, db, treble)]))
        print(f"{name:24s} "+" | ".join(r), flush=True)

if __name__ == "__main__": {"much": much, "behind": behind, "between": between, "bent": bent}[sys.argv[1]]()
