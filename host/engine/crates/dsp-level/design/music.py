# SPDX-License-Identifier: MIT
"""Stand-in music: the limiter studies use synthetic tracks that anyone can make again, mastered hot.

Six ten-second stereo tracks at 44.1 kHz, each normalised to 0 dBFS sample peak, with overs between the samples of
about +0.3 to +4 dB, the range found in real tracks
(docs/research/dsp/11-level-headroom-eq-convolution/intersample-peaks-measured.md, section 2). Same output on every run.
"""
import numpy as np
from scipy.signal import lfilter, butter, sosfilt
from scipy.ndimage import minimum_filter1d, uniform_filter1d
FS = 44100

def tone_stack(f, n, tilt, rng, detune=0.003):
    t = np.arange(n)/FS
    out = np.zeros((2, n))
    for ch in range(2):
        for d in (-detune, detune*(1+ch)):
            for h in range(1, int(min(60, 19000/f))+1):
                out[ch] += np.sin(2*np.pi*f*h*(1+d)*t+rng.uniform(0, 6.28))/h**tilt
    return out/8

def track(seed, bpm, seconds=10, drums=1.0, bass=0.6, pad=0.5, pluck=0.5, hats=0.4):
    rng = np.random.default_rng(seed)
    n = int(seconds*FS); mix = np.zeros((2, n+FS)); beat = 60/bpm
    roots = [55*2**(k/12) for k in rng.choice([0, 3, 5, 7, 8, 10], 4)]
    bar = 4*beat
    for b in range(int(seconds/bar)+1):
        i = int(b*bar*FS); m = min(int(bar*FS), n-i)
        if m <= 0: break
        r = roots[b % 4]; env = np.minimum(1, np.minimum(np.arange(m), np.arange(m)[::-1])/800)
        for k in (4, 4*2**(3/12), 4*2**(7/12)): mix[:, i:i+m] += pad*0.35*env*tone_stack(r*k, m, 1.3, rng)
        mix[:, i:i+m] += bass*env*tone_stack(r, m, 1.8, rng, 0)[:1]*1.6
    def hit(at, sig, g, pan=0.0):
        i = int(at*FS)
        if i < n: mix[0, i:i+len(sig)] += g*(1-pan)*sig[:n+FS-i]; mix[1, i:i+len(sig)] += g*(1+pan)*sig[:n+FS-i]
    t = np.arange(int(0.4*FS))/FS
    kick = np.sin(2*np.pi*(45*t+75*0.03*(1-np.exp(-t/0.03))))*np.exp(-t/0.12)
    for b in range(int(seconds/beat)):
        if drums: hit(b*beat, kick, drums*rng.uniform(.85, 1))
        if drums and b % 2: hit(b*beat, (rng.normal(size=len(t))*0.35*np.exp(-t/0.06)+0.5*np.sin(2*np.pi*185*t)*np.exp(-t/0.05)), 0.9*drums*rng.uniform(.8, 1))
        for q in range(4):
            if hats: hit((b+q/4)*beat, sosfilt(butter(4, 6000, 'high', fs=FS, output='sos'), rng.normal(size=4000))*np.exp(-np.arange(4000)/FS/0.02), hats*rng.uniform(.2, .6), 0.3)
            if pluck and rng.random() < 0.6:
                f = roots[int(b/4) % 4]*rng.choice([8, 8*2**(3/12), 8*2**(7/12), 16]); m = int(0.35*FS)
                hit((b+q/4)*beat, tone_stack(f, m, 1.0, rng)[0]*np.exp(-np.arange(m)/FS/0.1), pluck, rng.uniform(-.5, .5))
    return mix[:, :n]

def master(x, push_db, clip_db=0.0, lowpass=None):
    """What a loud master goes through: limiter at the source rate, then a clip, then perhaps a codec's low-pass."""
    x = x/np.max(np.abs(x))*10**(push_db/20)
    need = np.minimum(1, 1/np.maximum(np.max(np.abs(x), 0), 1e-9))
    g = uniform_filter1d(minimum_filter1d(need, 67), 45)
    x = np.clip(x*g*10**(clip_db/20), -1, 1)
    if lowpass:
        X = np.fft.rfft(x); f = np.fft.rfftfreq(x.shape[1], 1/FS); X *= f < lowpass; x = np.fft.irfft(X, x.shape[1])
    return x/np.max(np.abs(x))

def tracks():
    yield "pop, limited 6 dB",          master(track(1, 118), 6)
    yield "dance, clipped 3 dB",        master(track(2, 126, hats=.7, drums=1.2), 8, 3)
    yield "rock, clipped 1 dB",         master(track(3, 140, pad=.9, bass=.8), 5, 1)
    yield "electronica, codec",         master(track(4, 128, pluck=.9, hats=.8), 9, 2, 16000)
    yield "acoustic, just limited",     master(track(5, 90, drums=0.35, pad=.3, pluck=1.0, hats=.15), 2)
    yield "hardly touched",             master(track(6, 72, drums=0.8, pad=.4, pluck=.6, hats=.3), 0.5)

def upsample(x, up):
    n = x.shape[1]; X = np.fft.rfft(x); Y = np.zeros((2, n*up//2+1), complex); Y[:, :X.shape[1]] = X*up; Y[:, n//2] /= 2
    return np.fft.irfft(Y, n*up)

if __name__ == "__main__":
    for name, x in tracks():
        y = upsample(x, 16); rms = 10*np.log10(np.mean(x**2)*2)
        over = np.abs(y) > 1
        print(f"{name:26s} true peak {20*np.log10(np.max(np.abs(y))):+5.2f} dBFS   level {rms:6.1f} dB re FS sine   samples over at 705.6k {100*over.mean():.4f} %")
