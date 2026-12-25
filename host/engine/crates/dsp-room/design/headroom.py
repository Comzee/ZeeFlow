# SPDX-License-Identifier: MIT
"""What the correction asks of the level. No tone goes over full scale (the setup's own trim); music that is made to fit the filter
can, whatever the filter. Here: how far over at the very worst (sum of the absolute impulse response), and with music-like sounds:
bass notes and drum strokes of full level, clipped as loud records are. Usage: headroom.py PROGRAM KIND SEED..."""
import sys; import numpy as np
from rooms import F, cached
from methods import person
from try_tool import tool
FS = 1000; n = 8*FS
def pulse(G): return np.fft.irfft(np.concatenate([G, np.repeat(G[:, -1:], 1, 1)], 1), 2*len(F))      # 4 s at 1 kHz; the filters are 1 above
def music(rng):
    t = np.arange(n)/FS; x = np.zeros(n)
    for at in np.arange(0, 8, .5):
        s = np.maximum(t-at, 0); f = rng.choice([41.2, 49, 55, 61.7, 73.4, 82.4, 98]); on = t >= at
        x += on*(np.exp(-s/.25)*np.sin(2*np.pi*f*s)*1.2+.8*np.exp(-s/.06)*np.sin(2*np.pi*(50*s+3*(1-np.exp(-s/.02)))))
    return np.clip(x*1.5, -1, 1)
if __name__ == "__main__":
    program, kind = sys.argv[1:3]; out = {"person": [], "tool": []}
    for seed in map(int, sys.argv[3:]):
        sc = cached(seed, kind); G, _ = tool(program, sc, f"low={sc['f0']:.1f}"); rng = np.random.default_rng(seed); m = [music(rng) for _ in range(6)]
        for name, g in (("person", person(sc)[0]), ("tool", G)):
            trim = min(0, -20*np.log10(np.max(abs(g)))); h = pulse(g)*10**(trim/20)
            real = max(np.max(abs(np.fft.irfft(np.fft.rfft(x, n+4000)*np.fft.rfft(k, n+4000)))) for x in m for k in h)
            out[name].append((trim, 20*np.log10(np.max(np.sum(abs(h), 1))), 20*np.log10(real)))
    for k, v in out.items(): v = np.array(v); print("%-7s trim %.1f (most %.1f) dB; at the very worst %.1f (most %.1f) dB over full scale; loud bass and drums %.1f (most %.1f) dB" % (k, v[:, 0].mean(), v[:, 0].min(), v[:, 1].mean(), v[:, 1].max(), v[:, 2].mean(), v[:, 2].max()))
