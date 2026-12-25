# SPDX-License-Identifier: MIT
"""Six more stand-ins, nastier than music.py: each is hard for a limiter for a reason of its own. Ten seconds, stereo, 44.1 kHz, full scale.

They differ from recordings: no room, no real voices or lips, and every note is a formula. The clipping is real: it is done as a master does it.
"""
import numpy as np
from scipy.signal import butter, lfilter, sosfilt
from music import FS, master, track, upsample

T = 10
def band(x, lo, hi, order=2):
    return sosfilt(butter(order, [lo, hi], "band", fs=FS, output="sos"), x)

def saw(f, t, n=None, tilt=1.0, phase=0.0):
    """Band-limited; `f` in Hz, a number or a curve."""
    ph = 2*np.pi*np.cumsum(np.broadcast_to(f, t.shape))/FS + phase
    n = n or int(19000/np.max(f))
    return sum(np.sin(h*ph)/h**tilt for h in range(1, n+1))

def bass_drop(seed=11):
    """Two seconds of build-up, then a sub-bass that slides down under hats, all clipped by 4 dB."""
    rng = np.random.default_rng(seed); t = np.arange(T*FS)/FS; x = np.zeros((2, len(t)))
    drop = t % 5 > 2
    f = 38+60*np.exp(-np.maximum(0, t % 5-2)*3)
    sub = np.tanh(3*np.sin(2*np.pi*np.cumsum(f)/FS))*drop
    build = band(rng.normal(size=(2, len(t))), 500, 9000)*((t % 5)/2)**2*(~drop)
    hats = band(rng.normal(size=(2, len(t))), 7000, 18000)*np.exp(-(t % 0.125)/0.02)*drop
    lead = saw(220*2**(np.floor(t*4) % 5/12), t, 40, 1.0)*drop*np.exp(-(t % 0.25)/0.15)
    x = 0.9*sub+0.5*build+0.9*hats+0.12*np.vstack([lead, np.roll(lead, 300)])
    return master(x, 4, 4)

def applause(seed=12):
    """Two thousand claps a second, each a burst of a few milliseconds, clipped by 2 dB."""
    rng = np.random.default_rng(seed); n = T*FS; x = np.zeros((2, n)); m = int(.012*FS); e = np.exp(-np.arange(m)/FS/.0018)
    for _ in range(2000*T):
        i = rng.integers(0, n-m); f = rng.uniform(900, 3500); a = rng.lognormal(0, .8); p = rng.uniform(-1, 1)
        c = a*e*(np.sin(2*np.pi*f*np.arange(m)/FS+rng.uniform(0, 6))+.8*rng.normal(size=m))
        x[0, i:i+m] += (1-p)*c; x[1, i:i+m] += (1+p)*c
    return master(x, 9, 2)

def voice(seed=13):
    """One close voice over silence: pulses through formants, with esses, much space between words, limited by 4 and clipped by 2 dB."""
    rng = np.random.default_rng(seed); t = np.arange(T*FS)/FS; out = np.zeros(len(t)); at = 0.3
    while at < T-1:
        d = rng.uniform(.18, .5); i = int(at*FS); m = int(d*FS); u = np.arange(m)/FS; env = np.sin(np.pi*u/d)**.5
        if rng.random() < .3:
            s = band(rng.normal(size=m), 5000, 12000)*.7
        else:
            f0 = rng.uniform(95, 140)*(1+.1*np.sin(2*np.pi*u/d)); s = saw(f0, u, 120, .6)
            s = sum(g*band(s, f/1.12, f*1.12, 1) for f, g in zip((rng.uniform(300, 800), rng.uniform(900, 2200), 2700, 3600), (1, .8, .5, .4)))
        out[i:i+m] += env*s/np.sqrt(np.mean(s*s)); at += d+(rng.uniform(.4, 1.2) if rng.random() < .3 else .03)
    return master(np.vstack([out, out]), 4, 2)

def square_synth(seed=14):
    """Three detuned square waves and a square bass, clipped by 6 dB, then a codec's low-pass at 16 kHz whose decoder cuts what
    passes full scale (by up to 2 dB): long flat tops with ripples on them."""
    rng = np.random.default_rng(seed); t = np.arange(T*FS)/FS; x = np.zeros((2, len(t)))
    step = np.floor(t*4).astype(int); notes = rng.choice([0, 3, 5, 7, 10, 12], 40)[step]
    for k, det in enumerate((-.004, 0, .005)):
        for ch in range(2):
            ph = np.cumsum(220*2**(notes/12)*(1+det*(1-2*ch)))/FS+rng.random(); x[ch] += np.sign(np.sin(2*np.pi*ph))
    x += 1.5*np.sign(np.sin(2*np.pi*np.cumsum(55*2**(np.floor(t) % 4*3/12))/FS))
    return np.clip(master(x, 2, 6, 16000)*10**(2/20), -1, 1)

def quiet_then_wall(seed=15):
    """Five seconds of a plucked melody at -30 dB, then everything at once, clipped by 3 dB."""
    loud = master(track(seed, 132, 5, pad=1.0, bass=.9, hats=.9, drums=1.2), 7, 3)
    soft = track(seed+100, 80, 5, drums=0, hats=0, pad=.1, pluck=1.0)
    return np.hstack([soft/np.abs(soft).max()*10**(-30/20), loud])

def brass(seed=16):
    """A section of six with bright, asymmetrical tones and hard attacks, limited by 7 and clipped by 2 dB."""
    rng = np.random.default_rng(seed); n = T*FS; x = np.zeros((2, n)); at = 0.0
    chords = [(0, 4, 7, 12, 16, 19), (5, 9, 12, 17, 21, 24), (7, 11, 14, 19, 23, 26), (0, 7, 12, 16, 19, 24)]
    k = 0
    while at < T-.2:
        d = rng.choice([.2, .4, .8]); i = int(at*FS); m = min(int(d*.92*FS), n-i); u = np.arange(m)/FS
        env = np.minimum(1, u/.025)*np.minimum(1, (m/FS-u)/.03)
        for note in chords[k % 4]:
            f = 146.8*2**(note/12)*(1+rng.normal()*.002)*(1+.004*np.sin(2*np.pi*5.5*u+rng.uniform(0, 6))); p = rng.uniform(-.7, .7)
            s = saw(f, u, int(16000/f.max()), .7+.5*(1-env.mean()), rng.normal()*.1)*env
            x[0, i:i+m] += (1-p)*s; x[1, i:i+m] += (1+p)*s
        at += d; k += d > .3
    return master(x, 7, 2)

def tracks():
    yield "bass drops", bass_drop()
    yield "applause", applause()
    yield "one voice over silence", voice()
    yield "square synths, clipped, codec", square_synth()
    yield "quiet, then a wall", quiet_then_wall()
    yield "brass", brass()

if __name__ == "__main__":
    for name, x in tracks():
        y = upsample(x, 16); over = np.abs(y) > 1
        print(f"{name:32s} true peak {20*np.log10(np.abs(y).max()):+5.2f} dBFS   level {10*np.log10(np.mean(x**2)*2):6.1f} dB   samples over at 705.6k {100*over.mean():.4f} %", flush=True)
