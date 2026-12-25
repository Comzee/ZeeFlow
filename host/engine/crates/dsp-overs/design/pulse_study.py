# SPDX-License-Identifier: MIT
"""Which pulse? What leaks below 20 kHz, what a peak costs, and what each pulse gives on the hardest tracks.

usage: pulse_study.py shape      the pulses by themselves (seconds)
       pulse_study.py music      each on four tracks, 4 s of each, through the crate (2 min; `music 0` and `music 1` do half each)
"""
import sys
import numpy as np
import program, music, limiter_study as S, overs_study as O
UP = 8; RATE = 44100*UP; S.UP = UP
#          rise from, to    fall from, to     half  beta
SHAPES = [(20500, 25000,  80000, 100000, .8, 6), (20000, 24000,  80000, 100000, .8, 6), (20500, 25000,  80000, 100000, .4, 6), (20500, 25000, 80000, 100000, 1.6, 6),
          (22000, 30000,  80000, 100000, .8, 6), (20500, 25000,  40000,  50000, .8, 6), (20500, 25000, 140000, 170000, .8, 6), (20500, 25000, 80000, 100000, .8, 10)]

def pulse(a, b, c, d, half_ms, beta):
    """As in src/pulse.rs: a flat band with cosine edges, under a Kaiser window, 1 in the middle."""
    n = int(half_ms*RATE/1000); t = np.arange(-n, n+1)/RATE
    edge = lambda lo, hi: np.where(np.abs(np.abs(2*(hi-lo)*t)-1) < 1e-9, np.pi/4, np.cos(np.pi*(hi-lo)*t)/(1-(2*(hi-lo)*t)**2+1e-300))*(lo+hi)*np.sinc((lo+hi)*t)
    k = (edge(c, d)-edge(a, b))*np.kaiser(2*n+1, beta); return k/k[n]

if __name__ == "__main__":
    label = lambda s: f"{s[0]/1e3:4.1f}-{s[1]/1e3:4.1f} .. {s[2]/1e3:3.0f}-{s[3]/1e3:3.0f} kHz, {s[4]:.1f} ms, beta {s[5]:2d}"
    if sys.argv[1] == "shape":
        print(f"{'':44s}up to 20 kHz: strongest, all; one peak taken down by 1: energy, us of a full-scale sine")
        for s in SHAPES:
            k = pulse(*s); K = np.abs(np.fft.rfft(k, 1 << 20))**2; f = np.fft.rfftfreq(1 << 20, 1/RATE); low = f <= 20000
            print(f"{label(s):44s}{10*np.log10(K[low].max()/K.max()):8.1f} dB {10*np.log10(K[low].sum()/K.sum()):8.1f} dB {2*np.sum(k*k)/RATE*1e6:17.1f}")
    else:
        for name, x in O.material(0):
            if not name.startswith((("dance", "one"), ("bass", "brass"), ("dance", "one", "bass", "brass"))[int(sys.argv[2]) if len(sys.argv) > 2 else 2]): continue
            y = music.upsample(x[:, 44100*4:44100*8], UP); ref = S.down(y); print(f"\n{name}\n{'':28s}{O.HEAD}")
            for s in SHAPES:
                z, said = program.overs(y, RATE, f"rise={s[0]}:{s[1]}", f"fall={s[2]}:{s[3]}", f"half={s[4]}", f"beta={s[5]}")
                print(f"{label(s):42s}{O.show('', O.row(ref, y, z, RATE))} {said.split(' and ')[1].split(',')[0]}", flush=True)
