# SPDX-License-Identifier: MIT
"""The tool and the careful person when things are not as they should be. What is judged is always the true room at unseen places.
Usage: trials.py PROGRAM CASE KIND SEED...   Cases: right, warm (4 degrees more since the measurement), exchanged (the third place),
stranger (the third place is from another room), rumble (20 dB more noise), cuts (boost=0), more (boost=6), far (unseen places twice
as far out as asked), images (a room of a million mirror sources instead of modes)."""
import sys, time; import numpy as np
from rooms import F, cached, speaker
from judge import judge, table, KEYS
from methods import person
from try_tool import tool

def other_speed(H, sp, by):
    """The same room with sound `by` times as fast: every frequency of the room moves, the loudspeaker stays. The loudspeaker is
    taken out only as a ratio of two near frequencies: without it a closed room has a pole at 0 Hz, and the division fails."""
    n = 2*len(F); h = np.fft.irfft(np.concatenate([H, np.zeros(H.shape[:-1]+(1,))], -1), n); t = np.arange(n)/(n*(F[1]-F[0])); x = np.maximum(F, 5.0)/by
    return (h@np.exp(-2j*np.pi*np.outer(t, F/by)))*np.clip(np.abs(sp/np.maximum(np.interp(x, F, np.abs(sp)), 1e-9)), 0, 2)
def mirrors(size, refl, src, p, seconds=1.1, fine=16000):
    """Spectrum on F of all mirror sources up to `seconds` (some 3 million), put between the samples of a fine clock."""
    R = seconds*343.0; near = []
    for a in range(3):
        m = np.arange(-int(R/(2*size[a]))-1, int(R/(2*size[a]))+2)
        near.append([np.concatenate(v) for v in zip(*[((1-2*q)*src[a]+2*m*size[a]-p[a], refl[a, 0]**abs(m-q)*refl[a, 1]**abs(m)) for q in (0, 1)])])
    (x, gx), (y, gy), (z, gz) = near; d2 = x[:, None]**2+y[None]**2; g = gx[:, None]*gy[None]; ok = d2 < R*R; d2, g = d2[ok], g[ok]; n = 4*fine; h = np.zeros(n+2)
    for zz, gg in zip(z, gz):
        d = np.sqrt(d2+zz*zz); k = d < R; t = d[k]/343.0*fine; a = g[k]*gg/np.maximum(d[k], .05); i = t.astype(int); h += np.bincount(i, a*(1-t+i), n+2)+np.bincount(i+1, a*(t-i), n+2)
    return np.fft.rfft(h[:n])[:len(F)]
def mirror_room(seed):
    """Another way to make a room, with none of the assumptions of modes: walls that swallow 12 to 35 %, each another share."""
    rng = np.random.default_rng(seed); size = np.array([rng.uniform(3.2, 5), rng.uniform(4, 7), rng.uniform(2.35, 2.8)])
    refl = np.sqrt(1-rng.uniform(.12, .35, (3, 2))); mid = size[0]/2+rng.uniform(-.2, .2); base = rng.uniform(1.8, 2.3); y = rng.uniform(.4, .9)
    src = [np.array([mid-base/2, y, .9]), np.array([mid+base/2, y, .9])]; seat = np.array([mid, y+base*rng.uniform(.9, 1.3), 1.1])
    places = seat+np.array([[0, 0, 0], [-.25, 0, 0], [.25, 0, 0], [0, -.25, 0], [0, .25, 0], [0, 0, .15]]); unseen = seat+rng.uniform(-1, 1, (24, 3))*np.array([.3, .3, .15])
    f0 = rng.uniform(30, 50); sp = speaker(F, "closed", f0, .7)
    X = np.array([[mirrors(size, refl, s, p) for p in np.vstack([places, unseen])] for s in src])
    X = X*sp; X[..., 0] = 0; H = X[:, :6]; H = H+3e-3*np.sqrt(np.mean(abs(H)**2))*(rng.normal(size=H.shape)+1j*rng.normal(size=H.shape))
    return dict(H=H, U=X[:, 6:], sp=sp, f0=f0, kind="closed")
def case(name, kind, seed):
    if name == "images": return mirror_room(seed), []
    sc = dict(cached(seed, kind)); H = sc["H"] = sc["H"].copy(); more = []
    if name == "warm": sc["U"] = other_speed(sc["U"], sc["sp"], np.sqrt(297/293))
    if name == "exchanged": H[:, 2] = H[::-1, 2]
    if name == "stranger": o = cached(seed+1, kind); H[:, 2] = o["H"][:, 2]*np.sqrt(np.mean(abs(H[:, :, 1200:1900])**2)/np.mean(abs(o["H"][:, :, 1200:1900])**2))
    if name == "rumble":
        rng = np.random.default_rng(seed); a = np.sqrt(np.mean(abs(H[:, :, 300:500])**2))*10**(-32/20)*(100/np.maximum(F, 10)); H += a*(rng.normal(size=H.shape)+1j*rng.normal(size=H.shape))/np.sqrt(2)
    if name == "cuts": more = ["boost=0"]
    if name == "more": more = ["boost=6"]
    if name == "far":
        rng = np.random.default_rng(seed+500); sc["U"] = np.array([sc["room"].response(F, s, sc["seat"]+rng.uniform(-1, 1, (40, 3))*np.array([.6, .6, .3])) for s in sc["src"]])*sc["sp"]
    return sc, more
if __name__ == "__main__":
    program, name, kind = sys.argv[1:4]; rows = {}; shown = [k for k in KEYS if k not in ("own both", "peak both", "ring both worst", "L-R")]; left_out = 0; none = 0
    for seed in map(int, sys.argv[4:]):
        sc, more = case(name, kind, seed); r, w = judge(sc, np.ones((2, len(F)))); G, report = tool(program, sc, f"low={sc['f0']:.1f}", *more); left_out += report.count("LEFT OUT"); none += "RESULT: nothing" in report
        for k, v in (("nothing", r), ("person", judge(sc, person(sc)[0], worst=w)[0]), ("tool", judge(sc, G, worst=w)[0])): rows.setdefault(k, []).append(v)
    print("CASE %s, %s, %d rooms; the tool left out %d places and refused %d rooms; better than the person:" % (name, kind, len(rows["tool"]), left_out, none), {k: int(sum(b[k] < a[k] for a, b in zip(rows["person"], rows["tool"]))) for k in ("d3", "d3 worst", "d3 both", "ring")})
    table({k: {q: np.mean([r[q] for r in v]) for q in v[0]} for k, v in rows.items()}, shown)
