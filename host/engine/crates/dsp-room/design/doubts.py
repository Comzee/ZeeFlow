# SPDX-License-Identifier: MIT
"""When is a measurement wrong? The two figures that `measure.rs` decides by, for right places and for spoiled ones: left and right
exchanged, a place from another room, one two metres away in level (12 dB), a loud rumble. Limits are read off this table.
Usage: doubts.py [places, 6]"""
import sys; import numpy as np; from rooms import *; from judge import bands, db
B = bands(31.5*2.0**(np.arange(11)/3), 1/3)
def levels(X): return db(np.abs(X)**2@B.T)
def figures(L):
    """L [speaker, place, band]: distance of each place from the median of the others, straight and with the sides exchanged."""
    n = L.shape[1]; d, x = [], []
    for p in range(n):
        o = np.median(np.delete(L, p, 1), 1); d.append(np.sqrt(np.mean((L[:, p]-o)**2))); x.append(np.sqrt(np.mean((L[::-1, p]-o)**2)))
    return np.array(d), np.array(x)
def verdict(L):
    d, x = figures(L); p = int(np.argmax(d)); u = np.median(d)
    # Of three places the odd one drags the others' distances with it: there it is compared with how far those two lie apart.
    if len(d) == 3: a, b = np.delete(L, p, 1).transpose(1, 0, 2); u = np.sqrt(np.mean((a-b)**2))
    if d[p] > 3.5 and x[p] < .6*d[p] and (len(d) > 3 or d[p] > 2*u): return p, "exchanged"
    if d[p] > max(2.5*u, 7): return p, "other"
    return None, ""
rng = np.random.default_rng(3); good = dict(places=0, blamed=0); PLACES = int(sys.argv[1]) if len(sys.argv) > 1 else 6; found = {k: [0, 0, []] for k in ("exchanged", "another room", "12 dB louder", "rumble +15 dB")}
scenes = [cached(s) for s in range(1, 25)]+[cached(s, "l") for s in range(201, 205)]; usual = []
for i, sc in enumerate(scenes):
    L = levels(sc["H"][:, :PLACES]); n = L.shape[1]; d, _ = figures(L); usual += list(d); good["places"] += n; good["blamed"] += verdict(L)[0] is not None
    apart = np.sqrt(np.mean((np.median(L[0], 0)-np.median(L[1], 0))**2))
    for p in range(n):
        for kind in found:
            M = L.copy()
            if kind == "exchanged": M[:, p] = L[::-1, p]
            elif kind == "another room": M[:, p] = levels(scenes[(i+5) % len(scenes)]["H"][:, p])
            elif kind == "12 dB louder": M[:, p] += 12
            else: M[:, p] = db(10**(L[:, p]/10)+10**((L.mean()+15+8*np.linspace(.5, -.5, 11)+rng.normal(0, 2, (2, 11)))/10))
            q, why = verdict(M); found[kind][0] += 1; found[kind][1] += q == p; found[kind][2] += [] if q == p else [apart if kind == "exchanged" else 0]
print("right places: distance from the others median %.1f, 99 %% %.1f, largest %.1f dB; rooms in which a right place was blamed: %d of %d" % (np.median(usual), np.quantile(usual, .99), max(usual), good["blamed"], len(scenes)))
for k, (n, hit, miss) in found.items(): print("%-14s found %d of %d" % (k, hit, n)+("; where missed, left and right differ by %.1f dB in the median" % np.median(miss) if k == "exchanged" and miss else ""))
