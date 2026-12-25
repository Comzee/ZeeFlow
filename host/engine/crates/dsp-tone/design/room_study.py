# SPDX-License-Identifier: MIT
"""The least reflections that make the two ears differ, five ways, at the same effect.
For a voice in the middle and for a sound on the left. "Colour" is the change of level in auditory bands (one ERB wide), at the worse ear and
for both ears together; "apart" is how much the level difference between the ears moves from moment to moment (20 ms) in bands from 500 Hz to 4 kHz,
the cue that goes with sound outside the head (Catic and others 2013, 2015, as remembered; no listening here). About a minute."""
import numpy as np, sys
from scipy.signal import butter, sosfilt
from stage_model import erb
from programme import tracks, FS
import head
N = 1 << 15; f = np.fft.rfftfreq(N, 1/FS); f[0] = .5; z = lambda s: np.exp(-2j*np.pi*f*s)
CENTRES = 100*(12000/100)**(np.arange(60)/59)
ROEX = np.array([(lambda p: (1+p)*np.exp(-p))(4*np.abs(f-c)/erb(c)) for c in CENTRES]); ROEX /= ROEX.sum(1)[:, None]     # Patterson, Glasberg and Moore
band = lambda H: 10*np.log10(ROEX@abs(H)**2)
damp = lambda lo=250., hi=7000.: (1j*f/lo/(1+1j*f/lo))**2/(1+1j*f/hi)                     # walls pass the bass, soft things take the treble
BANDS = [butter(2, [c-erb(c)/2, c+erb(c)/2], "band", fs=FS, output="sos") for c in (500, 1000, 2000, 4000)]
VOICE = tracks()["speech, middle"][0][:int(2.5*FS)]
def apart(EL, ER):
    n = 2**17; F = np.fft.rfftfreq(n, 1/FS); X = np.fft.rfft(VOICE, n); hl, hr = (np.fft.irfft(H, N)[:N//2] for H in (EL, ER)); y = [np.fft.irfft(X*np.fft.rfft(h, n)) for h in (hl, hr)]; out = []
    for b in BANDS:
        e = [np.add.reduceat(sosfilt(b, v)**2, np.arange(0, n-882, 882))+1e-12 for v in y]; loud = e[0]+e[1]; use = loud > .001*loud.max(); d = 10*np.log10(e[0]/e[1])[use]; out.append(np.std(d))
    return np.mean(out)
def score(make):
    """make(L, R) gives both ears for inputs of those spectra."""
    one, none = np.ones(len(f), complex), np.zeros(len(f), complex); l, r = make(one, one); a, b = make(one, none)
    both = lambda x, y: 10*np.log10(ROEX@(abs(x)**2+abs(y)**2)/2); flat = lambda v: v-v.mean()
    mid = max(np.abs(flat(band(l))).max(), np.abs(flat(band(r))).max()); rms = np.sqrt((np.mean(flat(band(l))**2)+np.mean(flat(band(r))**2))/2); s0 = both(*PLAIN)
    ic = abs(np.sum((l*np.conj(r))[(f > 300) & (f < 8000)]))/np.sqrt(np.sum(abs(l[(f > 300) & (f < 8000)])**2)*np.sum(abs(r[(f > 300) & (f < 8000)])**2))
    return dict(apart=apart(l, r), ic=ic, mid=mid, rms=rms, mid2=np.abs(flat(both(l, r))).max(), side2=np.abs(flat(both(a, b)-s0)).max())
import stage_fit as sf, stage_design
H = sf.response(np.array(stage_design.CHOSEN), f); stage = lambda L, R: ((L+R)/2+H*(L-R)/2, (L+R)/2-H*(L-R)/2); PLAIN = stage(np.ones(len(f)), np.zeros(len(f)))
def sparse(rng, k, lo=.004, hi=.022): t = np.sort(np.exp(rng.uniform(np.log(lo), np.log(hi), k))); return t, rng.choice([-1, 1], k)*(t/t[0])**-.7
def echo(t, g, level): return level*sum(a*z(s) for a, s in zip(g, t))/np.sqrt(np.sum(np.square(g)))*damp()
def turned(E): return lambda L, R: stage(L+E*R, R-E*L)                          # each side answers the other, once turned round
def turned_after(E): return lambda L, R: (lambda a, b: (a+E*b, b-E*a))(*stage(L, R))
def own(E1, E2): return lambda L, R: (lambda a, b: (a+E1*(L+R)/2, b+E2*(L+R)/2))(*stage(L, R))
def allpass(sets):
    def one(ts, g): return np.prod([(z(t)-g)/(1-g*z(t)) for t in ts], 0)
    return lambda L, R: (lambda a, b: (a*one(sets[0], sets[2]), b*one(sets[1], sets[2])))(*stage(L, R))
def shoebox(level, size=(6., 4.6, 2.6), dist=2.2, wall=.75):
    """First and second reflections of a listening room; each arrives over the sphere from where its mirror image stands."""
    me = np.array([size[0]*.4, size[1]*.48, 1.2]); out = {}
    for side in (1, -1):
        s = me+dist*np.array([np.cos(np.pi/6), side*.5, 0]); ears = [0, 0]
        for nx in (-1, 0, 1):
            for ny in (-1, 0, 1):
                for nz in (-1, 0, 1):
                    k = abs(nx)+abs(ny)+abs(nz)
                    if not 0 < k < 3: continue
                    p = np.array([(2*n*L-c if n > 0 else (-c if n < 0 else c)) for n, L, c in zip((nx, ny, nz), size, s)]); v = p-me; d = np.linalg.norm(v); u = v/d
                    for e, y in enumerate((1, -1)): ears[e] = ears[e]+wall**k*dist/d*z((d-dist)/344)*SPH(np.degrees(np.arccos(np.clip(u[1]*y, -1, 1))))
        out[side] = [level*E*damp(20., 9000.) for E in ears]
    return lambda L, R: (lambda a, b: (a+out[1][0]*L+out[-1][0]*R, b+out[1][1]*L+out[-1][1]*R))(*stage(L, R))
GRID = np.arange(0, 181, 5.); CF = np.geomspace(30, 20000, 200); TABLE = None
def SPH(deg):
    global TABLE
    if TABLE is None: TABLE = np.array([head.sphere(CF, d) for d in GRID])
    i = min(int(deg/5), 35); t = deg/5-i; row = TABLE[i]*(1-t)+TABLE[i+1]*t; return np.interp(f, CF, row.real)+1j*np.interp(f, CF, row.imag)
def at(effect, family, lo=-30., hi=-2.):
    """The level at which `family(level)` gives the wanted effect."""
    for _ in range(7):
        m = (lo+hi)/2; make = family(10**(m/20)); l, r = make(np.ones(len(f), complex), np.ones(len(f), complex)); lo, hi = (m, hi) if apart(l, r) < effect else (lo, m)
    return (lo+hi)/2, family(10**(hi/20))
if __name__ == "__main__":
    rng = np.random.default_rng(int(sys.argv[1]) if len(sys.argv) > 1 else 1); goal = 2.0
    print(f"all set to move the level between the ears by {goal} dB rms (nothing: {apart(*stage(np.ones(len(f), complex), np.ones(len(f), complex))):.2f}); medians of random patterns, best in brackets")
    fam = {}
    for k in (3, 5): fam[f"turned, {k} echoes"] = [(lambda g, p=sparse(rng, k): turned(echo(*p, g))) for _ in range(7)]
    fam["turned behind the stage, 5"] = [(lambda g, p=sparse(rng, 5): turned_after(echo(*p, g))) for _ in range(7)]
    fam["each ear its own, 5"] = [(lambda g, p=sparse(rng, 5), q=sparse(rng, 5): own(echo(*p, g), echo(*q, g))) for _ in range(7)]
    fam["room of 6 x 4.6 m"] = [lambda g: shoebox(g)]
    for name, F in fam.items():
        r = [];
        for x in F: lev, make = at(goal, x); r.append(dict(level=lev, **score(make)))
        c = np.array([[q[k] for k in ("level", "ic", "mid", "rms", "mid2", "side2")] for q in r]); m = np.median(c, 0); b = c[np.argmin(c[:, 2]+c[:, 5])]
        print(f"{name:28s} level {m[0]:6.1f} dB  coherence {m[1]:.2f}  colour, middle: worse ear {m[2]:.2f} ({b[2]:.2f}) rms {m[3]:.2f}, both ears {m[4]:.2f} ({b[4]:.2f}); left: {m[5]:.2f} ({b[5]:.2f})")
