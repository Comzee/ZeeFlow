# SPDX-License-Identifier: MIT
"""From one or more measurements to the correction that is best for ears and seatings not measured.

A measurement = the headphone (wanted) + the rig's own ear + this seating + noise. All but the first are not the listener's to correct.
Taken as random curves with known size and width, the best estimate of the first is linear (Wiener 1949; the same as kriging):
    wanted = K (K + E/r + S/n + noise)^-1 (measurement - target)
K, E, S: how the model, the ear and the seating vary, in dB, and over how many octaves; r rigs, n measurements. One answer, no search, no limits by hand:
where the measurement is trustworthy it is followed, and where it is mostly somebody's ear only the broad part is kept, and less than in full.
"""
import numpy as np
from ears import F
X = np.log2(F)
at = lambda pts, v: np.interp(X, np.log2(pts), v)
def kernel(sd, w, x=X, y=None, sy=None): y = x if y is None else y; sy = sd if sy is None else sy; return np.outer(sd, sy)*np.exp(-.5*((x[:, None]-y[None])/w)**2)
# SOURCE: own | sizes in dB and widths in octaves, rounded from the ranges in the research page; sensitivity in headphone_study.py
MODEL = [(at([20, 100, 400, 20000], [6., 5., 3., 3.]), .5), (at([20, 100, 300, 7000, 20000], [.6, 1., 2., 2., 1.]), .15)]
EAR = [(at([20, 1000, 4000, 6500, 9000, 20000], [.1, .4, 1.6, 3., 4., 4.]), .12), (at([20, 1000, 3000, 6000, 20000], [.1, .3, 1., 1.5, 1.5]), .4)]
SEAT = [(at([20, 80, 300, 1000, 20000], [2., 1.8, .5, .1, .1]), .8), (at([20, 2000, 6000, 9000, 20000], [.1, .3, 1., 1.8, 2.]), .1)]
total = lambda parts, k=1.: sum(kernel(k*sd, w) for sd, w in parts)
def weights(n=1, rigs=1, k=(1, 1, 1)):
    K = total(MODEL, k[0]); N = total(EAR, k[1])/rigs+total(SEAT, k[2])/n+.2**2*np.eye(len(X)); level = 30.**2*np.ones((len(X), len(X)))   # the level of a measurement says nothing
    return K, K+N+level
def estimate(measured, rigs=1, k=(1, 1, 1)):
    m = np.atleast_2d(measured); K, A = weights(len(m), rigs, k); return K@np.linalg.solve(A, m.mean(0))
