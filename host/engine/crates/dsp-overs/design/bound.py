# SPDX-License-Identifier: MIT
"""How little level can be lost at best, and what the ultrasound buys.

usage: bound.py need       the level that no limiter can keep, if nothing below 20 kHz may change: deepest and mean, against what ours takes (1 min)
       bound.py price      least ultrasound against level lost, on the two hardest tracks (1 min)

The theory. y = g x + c, |y| <= 1, c without anything below W = 20 kHz. Such a c exists exactly if g <x, h> <= sum |h| for every h that has nothing
above W (Hahn-Banach; the two spaces are each other's annihilators). So each h gives a level that is necessary; the least over all h is also enough. For h
that is nowhere negative, sum |h| is its sum, and <x, h> / sum h is a mean of the music. `need` uses the best such h (pulse.rs, `mean`).
"""
import sys
import numpy as np
import program, music, limiter_study as S, overs_study as O
UP = 8; RATE = 44100*UP; S.UP = UP

def mean():
    n = int(3.5/20000*RATE); u = 20000*np.arange(-n, n+1)/RATE; d = 1-4*u*u
    k = np.where(np.abs(d) < 1e-6, np.pi**2/16, (np.cos(np.pi*u)/np.where(np.abs(d) < 1e-6, 1, d))**2)
    return k/k.sum()

def need():
    k = mean()
    print(f"{'':26s}{'peak':>7s} | necessary: deepest, over the track | ours: deepest, over the track   (dB)")
    for name, x in O.material(0):
        y = music.upsample(x, UP); n = 1 << 23; K = np.fft.rfft(np.roll(np.pad(k, (0, n-len(k))), -(len(k)//2)))
        m = np.array([np.fft.irfft(np.fft.rfft(c, n)*K, n)[:y.shape[1]] for c in y]); over = np.maximum(np.abs(m).max(0), 1)
        least = 20*np.log10(over); z, said = program.overs(y, RATE)
        ours = S.measure(S.down(y), S.down(z))[4]; deepest = float(said.split("deepest ")[1].split(" ")[0])
        print(f"{name:26s}{20*np.log10(np.abs(y).max()):7.2f} | {least.max():18.3f} {least.mean():16.5f} | {deepest:13.3f} {-ours:16.3f}", flush=True)

def price():
    for name, x in O.material(0):
        if not name.startswith(("dance", "bass")): continue
        y = music.upsample(x[:, :44100*6], UP); ref = S.down(y); print(f"\n{name}\n{O.HEAD}")
        print(O.show("clip", O.row(ref, y, np.clip(y, -1, 1), RATE)))
        for most in (0, -8, -14, -17, -20, -23, -26, -32):
            z, said = program.overs(y, RATE, f"most={most}", "work=2000"); print(O.show(f"most {most} dB", O.row(ref, y, z, RATE)), "", said.split(",")[1], flush=True)

if __name__ == "__main__": {"need": need, "price": price}[sys.argv[1]]()
