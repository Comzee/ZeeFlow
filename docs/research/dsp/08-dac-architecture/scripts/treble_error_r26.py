#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What the treble distortion of the R26 and four other ladders (L7Audiolab, 48k NOS) can and cannot be. Model, class (e).
A. static code-to-level error: how much worse can a 20 kHz tone be than a 1 kHz tone on the same ladder?
B. laws where the error area depends on the size of each step (slew = square law), against the measured sweeps
C. level bookkeeping, the clock error needed, and the step size at 705.6k
D. mid-scale step of the HiFiMan ladders from linearity, and the dynamic range it predicts
E. R-2R ladders from resistors within +-0.05 %: error at full scale and mid-scale step"""
import numpy as np
rng = np.random.default_rng(8)
db = lambda x: 20*np.log10(np.maximum(x, 1e-30))
FS = 48000.0

def folded(err, f, band=20000.0, lo=20.0):
    """err: error over one tone cycle (uniform phase grid). rms of the lines that land in band after sampling at FS."""
    c = np.fft.rfft(err)/len(err)*2
    amp = {}
    for m in range(2, 400):
        a = (m*f) % FS; s = a if a <= FS/2 else FS - a
        if lo < s < band and abs(s - f) > 1: amp.setdefault(round(s, 3), []).append(c[m])
    return np.sqrt(sum(sum(abs(x)**2 for x in v)/2 for v in amp.values()))

print("A. same ladder, 0 dBFS, 48k, random phase: in-band error at 20 kHz minus error at 1 kHz, 400 ladders")
NB = 16
def level(x, w, sm, w2=None):
    if sm:
        m = np.minimum(np.round(np.abs(x)*2**NB).astype(np.int64), 2**NB-1)
        a = sum(((m >> k) & 1)*2.0**k*(1+w[k]) for k in range(NB)); b = sum(((m >> k) & 1)*2.0**k*(1+w2[k]) for k in range(NB))
        return np.where(x >= 0, a, -b)/2**NB
    c = np.clip(np.round((x+1)*2**(NB-1)).astype(np.int64), 0, 2**NB-1)
    return sum(((c >> k) & 1)*2.0**k*(1+w[k]) for k in range(NB))/2**(NB-1) - 1
def inband(f, ph, fn, n=48000):
    t = np.arange(n)/FS; y = fn(np.sin(2*np.pi*f*t+ph))
    P = np.abs(np.fft.rfft(y)/n*2)**2/2; k = int(f)
    P[:20] = 0; P[k] = 0; P[20000:] = 0
    return np.sqrt(P.sum())
for sm in (False, True):
    d = []
    for _ in range(400):
        w, w2 = rng.normal(0, 1e-3, (2, NB)); ph = rng.random(2)*2*np.pi
        fn = lambda x: level(x, w, sm, w2)
        d.append(db(inband(20000, ph[0], fn)) - db(inband(1000, ph[1], fn)))
    print(f"   {'sign-magnitude' if sm else 'offset binary ':14s} median {np.median(d):+.1f} dB, 95 % {np.percentile(d,95):+.1f}, max {max(d):+.1f}")

print("B. THD+N in % against tone frequency; laws set equal to the measurement at 20 kHz, floor added")
F = 20*10**(np.arange(25, 31)/10)
meas = {"R26": [.0053, .0035, .0125, .0070, .09, .181], "EF400": [.0150, .0020, .13, .055, .69, 1.09],
        "Spring 3": [.00036, .00033, .00041, .00040, .00045, .00091]}
floor = {"R26": .0027, "EF400": .0026, "Spring 3": .00028}
ph = 2*np.pi*np.arange(1 << 14)/(1 << 14)
hold = lambda f: np.sinc(f/FS)
def law(p, f):
    d = 2*np.sin(np.pi*f/FS)*np.cos(ph)
    return folded(np.sign(d)*np.abs(d)**p, f)/hold(f)
print("   kHz        " + "".join(f"{f/1e3:9.2f}" for f in F))
print("   step/peak  " + "".join(f"{2*np.sin(np.pi*f/FS):9.2f}" for f in F))
for n, m in meas.items():
    print(f"   {n:10s} " + "".join(f"{x:9.5f}" for x in m))
    if n == "Spring 3": continue
    for p in (2, 3, 6):
        r = np.array([law(p, f) for f in F]); r = r/r[-1]*np.sqrt(m[-1]**2-floor[n]**2)
        print(f"     power {p}  " + "".join(f"{x:9.5f}" for x in np.sqrt(r**2+floor[n]**2)))

print("C.")
L = np.array([-70.5, -75, -58, -86]); s = np.sqrt(np.sum(10**(L/10)))
print(f"   four lines sum {100*s:.3f} % of full scale; tone after the hold {db(hold(20e3)):.2f} dB; so {100*s/hold(20e3):.3f} % of the tone (sweep: 0.181)")
print(f"   periodic clock error for one -58 dB line on 20 kHz: {10**(-58/20)/(np.pi*20e3)*1e9:.0f} ns peak")
a, b = (2*np.sin(np.pi*20e3/x) for x in (48e3, 705.6e3))
print(f"   largest step of a full-scale 20 kHz tone: {a:.2f} of peak at 48k, {b:.3f} at 705.6k ({a/b:.1f}x smaller), = a {np.arcsin(b/2)/np.pi*48:.2f} kHz tone at 48k")
print(f"   lowest harmonic of 20 kHz that folds below 20 kHz at 705.6k: {next(m for m in range(2,99) if min((m*20e3)%705.6e3,705.6e3-(m*20e3)%705.6e3)<20e3)}")

print("D. a step at mid-scale adds a square wave in phase with the tone")
odd = sum(1/n**2 for n in range(3, 20, 2))
for n, lev, rd, seen in (("HM901R", -100, 16.5, "harmonics -90.5 (sum of lines read)"), ("EF400 Ch1", -100, 14.6, "dynamic range 94.4"),
                         ("EF400 Ch2", -100, 13.2, "dynamic range 96.1"), ("R26", -100, .45, "dynamic range 116.1 (noise)")):
    add = 10**(lev/20)*(10**(rd/20)-1)
    print(f"   {n:10s} {rd:+.1f} dB at {lev}: step {add*np.pi/2*1e6:6.2f} ppm of the top bit; its harmonics to 19 kHz {db(add)+10*np.log10(odd):.1f} dBFS; seen: {seen}")

print("E. voltage-mode R-2R, 14 bits, resistor errors uniform within +-tol; full-scale 1 kHz tone, 300 ladders")
def weights(tol, n=14):
    e = lambda: 1 + rng.uniform(-tol, tol)
    r, w = 2*e(), np.zeros(n)
    for k in range(n):
        leg = 2*e(); g = 1/r + 1/leg
        w = w*(1/r)/g; w[k] = (1/leg)/g; r = 1/g + e()
    return w
x = np.sin(ph[::4]); N = 14
def bits(c, w): return sum(((c >> k) & 1)*w[k] for k in range(N))
def resid(y):
    M = np.stack([x, np.ones_like(x)], 1); r = y - M @ np.linalg.lstsq(M, y, rcond=None)[0]
    P = np.abs(np.fft.rfft(r)/len(r)*2)**2/2; return db(np.sqrt(P[2:20].sum())) - db(1/np.sqrt(2))
cu = np.clip(np.round((x+1)*2**(N-1)).astype(int), 0, 2**N-1); cm = np.clip(np.round(np.abs(x)*2**N).astype(int), 0, 2**N-1)
idob = resid(cu/2**(N-1)-1)
for tol in (5e-4, 2.5e-4, 1e-4, 5e-5):
    ob, st, sm = [], [], []
    for _ in range(300):
        w = weights(tol); v = weights(tol)
        ob.append(resid(2*bits(cu, w))); st.append(abs(w[-1]-w[:-1].sum()-w[0])/w[-1]*1e6)
        sm.append(resid(np.where(x >= 0, bits(cm, w), -bits(cm, v))))
    print(f"   within {tol*100:.3f} %: offset binary {np.median(ob):6.1f} dB, mid-scale step {np.median(st):5.0f} ppm (under 1 ppm: {np.mean(np.array(st)<1):.3f});"
          f" sign-magnitude {np.median(sm):6.1f} dB, share at -95 dB or better {np.mean(np.array(sm)<=-95):.2f}")
print(f"   (14-bit quantising alone: {idob:.1f} dB)")
