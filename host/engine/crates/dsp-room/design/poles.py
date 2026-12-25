# SPDX-License-Identifier: MIT
"""The resonances of the room from all measurements at once: every place and both loudspeakers share the same poles.

Each piece of the bass is moved to 0 Hz and thinned out; the signals of all places then share one short linear recurrence. Its
subspace comes from the sum of all their correlation matrices, the poles from the shift between two halves of it (ESPRIT:
R. Roy and T. Kailath, IEEE ASSP 37(7), 1989). Common poles for many places: Haneda, Makino, Kaneda, IEEE SAP 2(2), 1994."""
import numpy as np
from rooms import F, FS

def zoom(X, f0, width, start=0.02, seconds=1.0):
    """Impulse responses around f0, complex, sampled at `width` hertz; the edge of the band falls off over a quarter of it."""
    d = np.abs(F-f0); w = np.clip((width/2-d)/(width/4), 0, 1); w = w*w*(3-2*w)
    k = np.nonzero(d <= width/2)[0]; t = start+np.arange(int(seconds*width))/width
    return (X[:, k]*w[k])@np.exp(2j*np.pi*np.outer(F[k]-f0, t))*(F[1]-F[0])

def band_poles(X, f0, width, order=None, seconds=1.0):
    y = zoom(X, f0, width, seconds=seconds); n = y.shape[1]; L = n//2
    y = y/np.sqrt(np.mean(np.abs(y[:, :4])**2, 1, keepdims=True)+1e-30)          # every place counts the same
    R = np.zeros((L, L), complex)
    for s in y:
        Y = np.lib.stride_tricks.sliding_window_view(s, L); R += Y.T@Y.conj()
    lam, U = np.linalg.eigh(R); lam, U = lam[::-1], U[:, ::-1]
    if order is None: order = int(np.sum(lam > max(lam[0]*1e-5, 12*np.median(lam))))
    order = min(max(order, 1), L//2)
    U = U[:, :order]; Phi = np.linalg.lstsq(U[:-1], U[1:], rcond=None)[0]
    z = np.linalg.eigvals(Phi); s = np.log(z)*width+2j*np.pi*f0                    # 1/s
    # How much of each: least squares at every place.
    keep = (s.real < -0.5) & (s.real > -60) & (np.abs(s.imag/2/np.pi-f0) < 0.3*width); 
    V = np.exp(np.outer(np.arange(n)/width, s-2j*np.pi*f0)); a = np.linalg.lstsq(V, y.T, rcond=None)[0]
    return s[keep], np.abs(a[keep])

def poles(H, lo=18.0, hi=160.0, width=24.0):
    """H [any, frequency]. Overlapping pieces; a pole counts from the piece whose middle is nearest."""
    out = []; step = width*.4
    for f0 in np.arange(lo+step/2, hi, step):
        s, a = band_poles(H, f0, width)
        for si, ai in zip(s, a):
            if abs(si.imag/2/np.pi-f0) <= step/2*1.0: out.append((si, ai))
    return out

if __name__ == "__main__":
    import sys; from rooms import cached
    for seed in map(int, sys.argv[2:]):
        sc = cached(seed, sys.argv[1]); room = sc["room"]
        H = sc["H"].reshape(-1, len(F)); found = poles(H)
        true = -room.delta+1j*np.sqrt((2*np.pi*room.fn)**2-room.delta**2)
        amp = np.sqrt(sum(np.mean(np.abs(np.array([room.psi(p) for p in sc["places"]])*room.psi(s)*room.norm)**2, 0) for s in sc["src"]))/room.fn/room.delta
        near = (room.fn > 19) & (room.fn < 160); big = near & (amp > 0.12*np.max(amp[near]))
        got = np.array([s for s, _ in found]); err = []; 
        for s in true[big]: err.append(np.min(np.abs(got-s)) if len(got) else 99)
        err = np.array(err); print(seed, "strong modes %d, found within 1/s: %.0f %%, median error %.2f 1/s; poles given %d" % (big.sum(), 100*np.mean(err < 1), np.median(err), len(got)), "missed:", [(round(float(s.imag/6.283), 1), round(float(-s.real), 1), round(float(e), 1)) for s, e in zip(true[big], err) if e > 1][:8])
