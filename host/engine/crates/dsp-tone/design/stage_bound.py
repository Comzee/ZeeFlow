# SPDX-License-Identifier: MIT
"""The best any filter can do, frequency by frequency: the whole complex plane is searched for H, so there is no better point.
It leaves out that a filter must be causal and smooth, so it is a bound, not a design. Under a minute."""
import numpy as np, functools
from stage_model import *
f = np.geomspace(60, 16000, 120); w = weight(f); I, T, E = target(f); J = jnd_itd(f)
def plane(re, im):
    H = (re+1j*im); near, far = abs(1+H)/2, abs(1-H)/2
    return H, 20*np.log10(np.maximum(near, 1e-9)/np.maximum(far, 1e-9)), np.angle((1-H)/(1+H+1e-12)), 20*np.log10(near+far), 10*np.log10(near**2+far**2)
def cost(P, i, m, limit, wt, wc):
    H, ild, ph, t1, t2 = P; i = np.asarray(i)
    e = ((ild-I[i][:, None])/JND_ILD)**2; t = (np.angle(np.exp(1j*(ph+(2*np.pi*f[i]*T[i])[:, None])))/(2*np.pi*f[i]*J[i])[:, None])**2; c = ((t1-m[0])**2+(t2-m[1])**2)/2
    return np.where(t1 > limit+1e-9, np.inf, e+wt*t+wc*c), e, t, np.broadcast_to(c, e.shape)
g = np.linspace(-2.5, 2.5, 101); X, Y = np.meshgrid(g, g); COARSE = plane(X.ravel()[None], Y.ravel()[None])
@functools.lru_cache(1)
def FIXED(limit, wt): return cost(COARSE, np.arange(len(f)), (0, 0), limit, wt, 0.0)[0].astype(np.float32)
d = np.linspace(-.05, .05, 17); DX, DY = np.meshgrid(d, d)
def solve(limit, wt=1.0, wc=1.0):
    """The mean side level is not a fault of tone. It follows from the choice, so both are found in turns, from nine starts."""
    best = None; every = np.arange(len(f))
    for m in [(a, b) for a in (0., 1., 2.) for b in (-2.5, -1., 0.5)]:
        for _ in range(12):
            k = np.argmin(FIXED(limit, wt)+wc*((COARSE[3]-m[0])**2+(COARSE[4]-m[1])**2)/2, 1); H = COARSE[0][0, k]
            P = plane(H.real[:, None]+DX.ravel(), H.imag[:, None]+DY.ravel()); s, e, t, c = cost(P, every, m, limit, wt, wc)
            k = np.argmin(s, 1)[:, None]; take = lambda x: np.take_along_axis(x, k, 1)[:, 0]
            new = (np.sum(w*take(P[3])), np.sum(w*take(P[4]))); tot = np.sum(w*take(s))
            if abs(new[0]-m[0])+abs(new[1]-m[1]) < 1e-3: break
            m = new
        if best is None or tot < best[0]: best = (tot, *m, take(P[0]), np.array([np.sum(w*take(x)) for x in (e, t, c)]))
    return best
if __name__ == "__main__":
    print("limit on reach, dB | J | rms error in JND: level diff, time diff, side tone | side level (pressure, power)")
    for limit in (0.5, 1, 1.5, 2, 3, 12):
        J_, m1, m2, H_, p = solve(limit); print(f"{limit:5.1f} {J_:7.2f}   {np.sqrt(p[0]):5.2f} {np.sqrt(p[1]):5.2f} {np.sqrt(p[2]):5.2f}    {m1:+.1f} {m2:+.1f}")
        if limit in (2, 12):
            for i in range(0, len(f), 9): print(f"      {f[i]:7.0f} Hz  H {H_[i].real:+.2f}{H_[i].imag:+.2f}j  ild {cues(H_[i:i+1], f[i:i+1])[0][0]:5.2f} ({I[i]:.2f})  itd {-cues(H_[i:i+1], f[i:i+1])[1][0]/2/np.pi/f[i]*1e6:5.0f} ({T[i]*1e6:.0f})")
    for name, (n, x) in {"present, known kind": bauer(f), "present, middle kept": kept(f)}.items():
        r = x/n; e = terms((1-r)/(1+r), f); t = [20*np.log10(abs(n)+abs(x)), 10*np.log10(abs(n)**2+abs(x)**2)]
        c = np.sqrt(sum(np.sum(w*(u-np.sum(w*u))**2) for u in t)/2)
        print(f"{name}: rms JND level {np.sqrt(np.sum(w*e[0])):.2f} time {np.sqrt(np.sum(w*e[1])):.2f} side tone {c:.2f}; J {np.sum(w*(e[0]+e[1]))+c*c:.2f}; middle {20*np.log10(abs(n+x)).min():.2f} to {20*np.log10(abs(n+x)).max():.2f} dB")
