# SPDX-License-Identifier: MIT
"""The filter of the side signal: a few recursive sections, fitted in just noticeable differences, from many random starts.
    python3 stage_fit.py [sections=2] [limit=2.0] [starts=24] [envelope=1] [wait=us] [seed=1] [ahead=1]      prints score, poles, and the sections for stage.rs
Trust it when several starts end at the same score. About a minute."""
import sys, numpy as np
from scipy.optimize import least_squares
from stage_model import *
def unpack(p):
    """Per section: log pole frequency, log Q, and the zeros' polynomial b2 s^2 + b1 s + b0 with s in units of the pole frequency."""
    return [(np.exp(a), np.exp(q), b2, b1, b0) for a, q, b2, b1, b0 in np.reshape(p, (-1, 5))]
AHEAD = 1     # how many of the sections hear the side before the middle has waited; they add to the rest
def response(p, f):
    """p[0]: by how many microseconds the middle waits; then the sections that look ahead, then the others, which wait too."""
    out = [np.exp(2j*np.pi*f*p[0]*1e-6), np.ones(len(f), complex)]
    for i, (hz, q, b2, b1, b0) in enumerate(unpack(p[1:])): s = 1j*f/hz; out[i >= AHEAD] = out[i >= AHEAD]*(b2*s*s+b1*s+b0)/(s*s+s/q+1)
    return out[0] + out[1]
G = np.geomspace(50, 17500, 200); W = weight(G); S = np.sqrt(W)
HIGH = np.array([20e3, 25e3, 35e3, 60e3, 120e3, 350e3])               # nothing is gained up there, and the DAC must swallow it
def residual(x, limit, env, f=G, s=S):
    p, m = x[:-2], x[-2:]; H = response(p, f); I, T, E = target(f); ild, ph, tone = cues(H, f)
    t = np.angle(np.exp(1j*(ph+2*np.pi*f*T)))/2/np.pi/f/jnd_itd(f)
    gd = -np.gradient(np.unwrap(ph), 2*np.pi*f); e = np.where(f > 1500, (gd-E)/JND_ENV, 0)*env
    return np.concatenate([s*(ild-I), s*t, s*e, s*(tone[0]-m[0])/2**.5, s*(tone[1]-m[1])/2**.5, 3*np.maximum(tone[0]-limit, 0), 3*np.maximum(abs(response(p, HIGH))-1, 0),
                           .02*np.maximum(np.abs(x[1:-2])-10, 0)])                                       # keeps lost starts from wandering off
def fit(sections, limit, starts, env, wait=None, seed=1):
    rng = np.random.default_rng(seed); found = []
    for _ in range(starts):
        x = [rng.uniform(0, 500) if wait is None else wait]
        for _ in range(sections): x += [np.log(rng.uniform(300, 9000)), rng.uniform(-1.2, .5), rng.uniform(-.6, 1.2), rng.uniform(-.7, 1.2), rng.uniform(-.7, .7)]
        x += [1.0, -1.5]; lo = np.full(len(x), -np.inf); hi = -lo
        lo[0], hi[0] = (0, 1000) if wait is None else (wait-1e-6, wait+1e-6)
        for i in range(sections): lo[5*i+1], hi[5*i+1] = np.log(60), np.log(20000); lo[5*i+2], hi[5*i+2] = np.log(.2), np.log(2.5)
        try: r = least_squares(residual, x, args=(limit, env), bounds=(lo, hi), max_nfev=250, x_scale="jac")
        except ValueError: continue
        found.append((2*r.cost, r.x))
    return sorted(found, key=lambda a: a[0])
def describe(p, f=None):
    f = np.geomspace(47, 16900, 733) if f is None else f; w = weight(f); H = response(p, f); e = terms(H, f)
    return "J %.2f; rms JND: level %.2f time %.2f envelope %.2f tone %.2f; reach %.2f dB" % (sum(np.sum(w*x) for x in (e[0], e[1], e[3])), *(np.sqrt(np.sum(w*x)) for x in e), reach(H))
if __name__ == "__main__":
    o = dict(a.split("=") for a in sys.argv[1:]); AHEAD = int(o.get("ahead", 1)); n, limit, starts, env = int(o.get("sections", 2)), float(o.get("limit", 2)), int(o.get("starts", 24)), float(o.get("envelope", 1))
    wait = float(o["wait"]) if "wait" in o else None
    all_ = fit(n, limit, starts, env, wait, int(o.get("seed", 1))); print("scores:", *(f"{a[0]:.3f}" for a in all_[:12])); p = all_[0][1][:-2]
    print(f"{n} sections, limit {limit}:", describe(p))
    print(f"    the middle waits {p[0]:.2f} us")
    for hz, q, b2, b1, b0 in unpack(p[1:]): print(f"    {hz:.4f} Hz, Q {q:.5f}, zeros {b2:.6f} {b1:.6f} {b0:.6f}")
    print("p =", [round(float(v), 9) for v in p])
    f = np.array([60, 100, 200, 300, 500, 700, 1000, 1500, 2000, 3000, 5000, 8000, 12000, 16000.]); H = response(p, f); ild, ph, tone = cues(H, f); I, T, E = target(f)
    for name, v, d in (("Hz", f, 0), ("|H|", abs(H), 2), ("arg", np.degrees(np.angle(H)), 0), ("ILD", ild, 1), ("want", I, 1), ("ITD", -ph/2/np.pi/f*1e6, 0), ("want", T*1e6, 0), ("tone p", tone[0], 2), ("tone e", tone[1], 2)): print(f"{name:7s}", *(f"{x:7.{d}f}" for x in v))
