# SPDX-License-Identifier: MIT
"""Is the correction nearer to the target for other ears and other seatings? Eight ways, the same 30 invented headphones, 40 listeners each.
    python3 headphone_study.py [seed=1] [models=30] [ears=1] [leak=1] [spread=1]     under a minute; the last three make the population unlike the one assumed"""
import sys, numpy as np
from scipy.optimize import least_squares
from ears import *
from headphone_fit import estimate, X
from stage_model import erb
W = np.gradient(F)/erb(F)*((F > 50) & (F < 16000)); W /= W.sum()
MID = np.abs(X-np.log2(1000)) <= .5
def gauss(m, w):
    """Local straight line under a Gaussian of w octaves full width, w may change with frequency: what correction.rs does."""
    out = np.empty(len(m)); w = np.broadcast_to(w, m.shape)/2.3548
    for i in range(len(m)): d = X-X[i]; k = np.exp(-.5*(d/w[i])**2); A = np.stack([np.ones_like(d), d]); c = np.linalg.solve((A*k)@A.T, (A*k)@m); out[i] = c[0]
    return out
def present(m): d = gauss(m, 1/12); return np.clip(-(d-d[MID].mean()), -12, 6)
def slope_limited(c, per_octave=18.):
    s = per_octave/24; a = c.copy(); b = c.copy()
    for i in range(1, len(c)): a[i] = min(a[i], a[i-1]+s)
    for i in range(len(c)-2, -1, -1): b[i] = min(b[i], b[i+1]+s)
    return np.minimum(a, b)
def section(kind, f0, g, q):
    s = 1j*F/f0; a = 10**(g/40); r = np.sqrt(a)/q
    h = (s*s+s*a/q+1)/(s*s+s/(a*q)+1) if kind == "PK" else a*(s*s+r*s+a)/(a*s*s+r*s+1) if kind == "LS" else a*(a*s*s+r*s+1)/(s*s+r*s+a); return 20*np.log10(abs(h))
def parametric(m, peaks=8):
    """After AutoEq's method as read in the research page, section 5: 1/12 octave, 2 octaves above 6 to 8 kHz, rises of 18 dB an octave at most, +6 dB at
    most, then two shelves and eight peaks by least squares, Q 0.18 to 6, centres to 10 kHz. Own code."""
    wide = np.exp(np.interp(X, np.log2([6000, 8000]), np.log([1/12, 2]))); d = gauss(m, wide); c = np.minimum(slope_limited(-(d-d[MID].mean())), 6)
    x, lo, hi = [0., 0.], [-20, -20], [20, 20]; rest = c.copy(); use = F <= 10000
    for _ in range(peaks): i = np.argmax(abs(gauss(rest, .3))*use); x += [X[i], np.log(1.4), rest[i]]; rest = rest-section("PK", F[i], rest[i], 1.4); lo += [np.log2(20), np.log(.18), -20]; hi += [np.log2(10000), np.log(6), 20]
    curve = lambda x: section("LS", 105, x[0], .7)+section("HS", 10000, x[1], .7)+sum(section("PK", 2**a, g, np.exp(q)) for a, q, g in np.reshape(x[2:], (-1, 3)))
    err = lambda x: np.concatenate([(curve(x)-c)[use], [(curve(x)-c)[~use].mean()*3]]); x = np.clip(x, np.array(lo)+1e-6, np.array(hi)-1e-6)
    return curve(least_squares(err, x, bounds=(lo, hi), max_nfev=40).x)
def ours(m, k=(1, 1, 1), boost=4.): c = -estimate(m, k=k); return cap(c, boost)
def cap(c, boost):
    for _ in range(20): c = np.minimum(c-np.sum(W*c), boost)                # a cut-off boost is made up for by the level, not by the shape
    return c
WAYS = {"nothing": lambda m, h: 0*h, "present `correct`": lambda m, h: present(m[0]), "present, smooth=1/3": lambda m, h: np.clip(-(gauss(m[0], 1/3)-gauss(m[0], 1/3)[MID].mean()), -12, 6),
        "parametric, 10 filters": lambda m, h: parametric(m[0]), "new, one measurement": lambda m, h: ours(m[0]), "present, mean of 3": lambda m, h: present(m[:3].mean(0)), "parametric, mean of 3": lambda m, h: parametric(m[:3].mean(0)),
        "new, three seatings": lambda m, h: ours(m[:3]), "the headphone known exactly": lambda m, h: cap(-h, 6.)}
def judge(e, c):
    e = e-np.sum(W*e, -1)[..., None]; zone = lambda a, b: np.sqrt(np.mean(np.sum(W*((F >= a) & (F < b))*e*e, -1)/np.sum(W*((F >= a) & (F < b)))))
    u = (F >= 50) & (F <= 10000); sd = e[..., u].std(-1); slope = np.array([np.polyfit(np.log(F[u]), y, 1)[0] for y in e[..., u].reshape(-1, u.sum())])
    return [np.sqrt(np.mean(np.sum(W*e*e, -1))), zone(50, 200), zone(200, 2000), zone(2000, 6000), zone(6000, 16000), np.mean(np.max(e[..., (F > 200) & (F < 12000)], -1)), 114.49-12.62*sd.mean()-15.52*abs(slope).mean(), max(0, (c-np.sum(W*c)).max())]
if __name__ == "__main__":
    o = dict(a.split("=") for a in sys.argv[1:]); rng = np.random.default_rng(int(o.get("seed", 1))); size, leak, spread = (float(o.get(k, 1)) for k in ("ears", "leak", "spread")); out = {k: [] for k in WAYS}
    for _ in range(int(o.get("models", 30))):
        h, rig = headphone(rng, spread), ear(rng, size); m = np.array([h+rig+seating(rng, leak)+.2*rng.normal(size=len(F))+rng.normal(0, 5) for _ in range(3)])
        people = np.array([ear(rng, size)+seating(rng, leak) for _ in range(40)])
        for k, way in WAYS.items(): c = way(m, h); out[k].append(judge(h+people+c, c))
    print(f"{'rms dB off the target, other ears and seatings':32s}    all  50-200  -2k    -6k   -16k  highest peak  score  level lost, dB")
    for k, v in out.items(): v = np.array(v); a = np.sqrt((v[:, :5]**2).mean(0)); b = v[:, 5:].mean(0); print(f"{k:44s}", *(f"{x:6.2f}" for x in a), f"   {b[0]:6.2f}      {b[1]:5.1f}   {b[2]:5.2f}")
    new = np.array(out["new, one measurement"])[:, 0]
    for k in ("nothing", "present `correct`", "present, smooth=1/3", "parametric, 10 filters"):
        d = new-np.array(out[k])[:, 0]; print(f"new against {k:26s} {d.mean():+.3f} dB rms, standard error {d.std(ddof=1)/np.sqrt(len(d)):.3f}; nearer for {np.mean(d < 0)*100:.0f} % of the headphones")
