# SPDX-License-Identifier: MIT
"""How far up does a correction from six places still help at the others? The whole range to 480 Hz is evened out from the measured
places, a third of an octave wide, and the deviation at the unseen ones counted band by band."""
import sys; from rooms import *; from judge import *; from methods import *
c = 1000*2.0**(np.arange(-17, -3)/3); B = bands(c, 1/3); rows = []
for kind, seeds in (("shoebox", range(1, 13)), ("l", range(201, 207))):
    for seed in seeds:
        sc = cached(seed, kind); T = np.abs(sc["sp"])**2; w = 1/6
        for s in (0, 1):
            m = db(np.abs(sc["H"][s])**2@B.T)-db(B@T); u = db(np.abs(sc["U"][s])**2@B.T)-db(B@T); lev = np.mean(m); g = np.clip(lev-m.mean(0), -20, 3)
            rows.append([np.sqrt(np.mean((u-lev)**2, 0)), np.sqrt(np.mean((u-lev+g)**2, 0)), np.std(u, 0)])
r = np.sqrt(np.mean(np.square(rows), 0))
print("Hz           "+"".join("%6.0f" % k for k in c)); [print("%-13s" % n+"".join("%6.1f" % v for v in k)) for n, k in zip(("before", "after", "between places"), r)]
