# SPDX-License-Identifier: MIT
"""Ways to make a correction from the measured places: the careful person, and what was tried against them."""
import numpy as np
from scipy.optimize import least_squares
from rooms import F
from judge import B3, B24, FINE, THIRDS, db, free

s_ = 1j*np.maximum(F, 1e-3)
def peak(f, q, g, x=None):
    """The `peak` band of a tone setup (analog curve). x: imaginary frequencies, default the grid."""
    s = (s_ if x is None else x)/f; a = 10**(g/40)
    return (s*s+s*a/q+1)/(s*s+s/(a*q)+1)
def chain(bands, x=None):
    out = np.ones(len(s_ if x is None else x), complex)
    for b in bands: out = out*peak(*b, x)
    return out
def minimum_phase(curve_db):
    """The minimum-phase filter with this level on F (level held flat above)."""
    n = 2*len(F); half = np.concatenate([curve_db, [curve_db[-1]]])*np.log(10)/20
    c = np.fft.irfft(half, n); c[1:n//2] *= 2; c[n//2+1:] = 0
    return np.exp(np.fft.rfft(c))[:len(F)]

def roll_off(sc):
    """Where the loudspeakers end: a second or fourth-order high-pass fitted to the mean of all curves. The same for every method."""
    P = db(np.mean(np.abs(sc["H"])**2, (0, 1))@B24.T); x = FINE
    def curve(p): return -10*np.log10(1+(np.exp(p[0])/x)**(2*p[1]))+p[2]
    best = min((least_squares(lambda p, n=n: np.append(np.clip(curve([p[0], n, p[1]])-P, -8, 20)*np.where(x < 100, 1, .5), 0.3*(p[0]-np.log(35))), [np.log(f0), np.median(P)], loss="soft_l1") for n in (2, 4) for f0 in (22, 35, 50)), key=lambda r: r.cost)
    return best
def target_curve(sc, how="true"):
    """The wanted power curve. `true`: the loudspeaker's own, as a data sheet or a near-field measurement tells it."""
    return np.abs(sc["sp"])**2

def tied_level(H, T):
    """The level just above the bass, which stays as it is."""
    mid = (F > 300) & (F < 480); return db(np.mean(np.abs(H[:, mid])**2))-db(np.mean(T[mid]))

def person(sc, most=6, stop=300, boost=0.0, lower=0.0, everywhere=True, tied=False):
    """docs/correction/room.md, steps 4 and 5, by somebody careful: power average, target through the middle, a joint least-squares
    fit of up to six cuts, those under 2 dB and those that not all places show taken out."""
    T = target_curve(sc); out = []; bands_ = []
    x = 1j*FINE; use = FINE < stop
    for H in sc["H"]:
        each = db(np.abs(H)**2@B24.T)-db(B24@T); avg = db(np.mean(np.abs(H)**2, 0)@B24.T)-db(B24@T)
        level = (tied_level(H, T) if tied else np.mean(avg[use]))-lower; e = free(avg-level, -db(B24@T)); found = []
        for _ in range(most):
            now = e+20*np.log10(abs(chain(found, x))); i = int(np.argmax(np.where(use, now, -99)))
            if now[i] < 2: break
            start = np.array(found+[(FINE[i], 5.0, -now[i])]); lo = np.tile([np.log(20), np.log(.7), -20], (len(start), 1)); hi = np.tile([np.log(stop), np.log(20), boost], (len(start), 1))
            p0 = np.column_stack([np.log(start[:, 0]), np.log(start[:, 1]), start[:, 2]])
            cost = lambda p: np.where(use, np.maximum(e+20*np.log10(abs(chain([(np.exp(a), np.exp(b), g) for a, b, g in p.reshape(-1, 3)], x))), -3), 0)
            r = least_squares(cost, np.clip(p0, lo+1e-6, hi-1e-6).ravel(), bounds=(lo.ravel(), hi.ravel()), max_nfev=40)
            found = [(np.exp(a), np.exp(b), g) for a, b, g in r.x.reshape(-1, 3)]
        keep = [b for b in found if b[2] < -2 and (not everywhere or np.min(np.interp(b[0], FINE, np.zeros(len(FINE))) + np.array([np.interp(b[0], FINE, k) for k in each])-level) > 0)]
        out.append(chain(keep)); bands_.append(keep)
    return np.array(out), bands_

def curve(sc, width=1/6, up=0.0, down=20.0, stop=300, source="H", mean="db", tied=False):
    """No bands at all: minus the mean over the places, smoothed, limited, as one minimum-phase filter."""
    T = target_curve(sc); out = []
    for H in sc[source]:
        w = 2.0**(np.arange(-30, 31)/96); y = np.zeros(len(F)); g = np.maximum(F, 15.0)
        P = np.abs(H)**2/np.maximum(T, 1e-4)
        c = np.cumsum(np.concatenate([np.zeros((len(P), 1)), P], 1), 1)
        i0 = np.searchsorted(F, g*2**(-width/2)); i1 = np.maximum(np.searchsorted(F, g*2**(width/2)), i0+1)
        S = db((c[:, np.minimum(i1, len(F))]-c[:, i0])/(np.minimum(i1, len(F))-i0))
        m = S.mean(0) if mean == "db" else db(np.mean(10**(S/10), 0))
        use = (F > 20) & (F < stop); level = tied_level(H, T) if tied else np.mean(np.interp(FINE, F, m))
        fade = np.clip(np.log2(stop*1.12/g)/np.log2(1.25), 0, 1)
        out.append(minimum_phase(np.clip(-free(m-level, -db(np.maximum(T, 1e-4))), -down, np.where(T > .5, up, 0))*fade))
    return np.array(out)
