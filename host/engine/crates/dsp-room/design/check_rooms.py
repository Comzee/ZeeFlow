# SPDX-License-Identifier: MIT
"""Is the ruler straight? `images`: the mode sum against mirror sources, the same walls. `grid`: the grid room against the closed form."""
import sys, time
from rooms import *
size, src, places = (4.1, 5.3, 2.5), np.array([1.1, .7, .9]), np.array([[2.2, 3.6, 1.1]])
what = sys.argv[1:] or ["images", "grid"]
t0 = time.time()
if "images" in what:
    # Mirror sources lose the same share at every bounce, whatever the angle. A mode with angles theta to the walls bounces
    # c cos(theta)/L times a second, so that is the damping the mode sum gets here.
    R = 0.90; room = Shoebox(size, [0.0]*6, 0.0, top=1500)
    cos = (room.N/room.size)/np.maximum(np.sqrt(((room.N/room.size)**2).sum(1)), 1e-9)[:, None]
    room.delta = -np.log(R)*C*(cos/room.size).sum(1)
    fs = 1500; ir = images(size, [R]*6, src, places, fs, 0.9)
    f = np.arange(20, 300, .5); t = np.arange(ir.shape[1])/fs
    A = room.response(f, src, places); B = ir@np.exp(-2j*np.pi*np.outer(t, f))
    d = 20*np.log10(np.abs(A)/np.abs(B)); band = lambda X, c: np.mean(abs(X[:, (f > c/1.122) & (f < c*1.122)])**2)
    print("modes against mirror sources, 20-300 Hz: median |dB| %.2f, 90 %% %.2f; third octaves:" % (np.median(abs(d)), np.quantile(abs(d), .9)),
          [round(float(10*np.log10(band(A, c)/band(B, c))), 2) for c in (25, 40, 63, 100, 160, 250)], "%.0f s" % (time.time()-t0))
if "grid" in what:
    # Without the cut the L is a box, and everything about it is known.
    f = np.arange(20, 300, .5); box = Shoebox(size, [.02]*6, 0.0); L = LRoom(size, (0, 0), [.02]*6, 0.0)
    S = np.sort(box.fn)[:60]; G = np.sort(L.fn)[:60]
    d = 20*np.log10(abs(L.response(f, src, places))/abs(box.response(f, src, places)))
    print("grid room against the closed form: level median |dB| %.2f, 90 %% %.2f" % (np.median(abs(d)), np.quantile(abs(d), .9)))
    print("grid modes against the closed form, largest error of the first 60: %.2f %%, %.0f s" % (100*np.max(abs(G[1:]/S[1:]-1)), time.time()-t0))
