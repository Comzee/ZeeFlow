# SPDX-License-Identifier: MIT
"""Digitise the two published M Scaler / WTA figures from GoldenSound's article (2022-03-17):
 (1) Jf5G4vhE7Y-1.png  white-noise spectrum of the M Scaler's 176.4k output, 22.00-22.10 kHz -> wta_transition.csv
 (2) image-39.png      'Soumya' (SBAF)'s reconstructed window -> wta_window.csv
Usage: python3 wta_digitise.py DIR_WITH_PNGS OUTDIR   (computed here)"""
import sys, numpy as np
from PIL import Image
d, o = sys.argv[1:3]
im = np.asarray(Image.open(f"{d}/Jf5G4vhE7Y-1.png").convert("RGB")).astype(int)
H, W, _ = im.shape
# plot frame: the darkest full-length lines
g = im.sum(2)
cols = [x for x in range(W) if (g[60:380, x] < 420).mean() > .9]; rows = [y for y in range(H) if (g[y, 100:500] < 420).mean() > .9]
print("frame cols", cols, "rows", rows)
hl = [y for y in range(rows[0] + 2, rows[-1] - 1) if (np.abs(im[y, 60:540] - 211).max(1) < 14).mean() > .6]
print("horizontal grid rows", hl)
vl = [x for x in range(cols[0] + 2, cols[-1] - 1) if (np.abs(im[25:415, x] - 211).max(1) < 14).mean() > .6]
print("vertical grid cols", vl)
r, gg, b = im[..., 0], im[..., 1], im[..., 2]
red = (r - gg > 50) & (r - b > 40); blue = (b - r > 30) & (b - gg > 10)
x0, x1 = cols[0], cols[-1]
# y calibration from grid: -40 ... -190 every 10 dB
yy = np.array(hl, float); k = np.round((yy - yy[0]) / np.median(np.diff(yy)))
A = np.polyfit(yy, k, 1); print("px per 10 dB", 1 / A[0], "first grid row", yy[0])
FIRST = float(sys.argv[3]) if len(sys.argv) > 3 else -30.
f = lambda x: 22000 + 100 * (x - x0) / (x1 - x0); lev = lambda y: FIRST - 10 * np.polyval(A, y)
out = []
for x in range(x0 + 2, x1 - 1):
    ys = np.nonzero((red | blue)[:, x])[0]; ys = ys[(ys > rows[0] + 1) & (ys < rows[-1] - 1)]
    if len(ys): out.append((f(x), lev(ys.mean()), lev(ys.min()), lev(ys.max())))
np.savetxt(f"{o}/wta_transition.csv", out, fmt="%.3f", delimiter=",", header="Hz,mean dBrA,top,bottom")
for q in out[::12]: print("%9.2f %8.1f" % q[:2])
im = np.asarray(Image.open(f"{d}/image-39.png").convert("RGB")).astype(int)
blue = (im[..., 2] - im[..., 0] > 80)
g = im.sum(2); H, W = g.shape
cols = [x for x in range(W) if (g[60:680, x] < 200).mean() > .9]; rows = [y for y in range(H) if (g[y, 100:900] < 200).mean() > .9]
print("window frame", cols, rows)
# tick labels: 0 at x=109, 150000 at x=890 (tick marks below the axis); amplitude 0 at the bottom axis, 1.0 at y=97.5
ty = rows[-1] + 3; tk = [x for x in range(W) if g[ty, x] < 200]; print("ticks", tk)
w = []
for x in range(cols[0] + 1, cols[-1]):
    ys = np.nonzero(blue[:, x])[0]
    if len(ys): w.append((x, ys.mean(), ys.min(), ys.max()))
w = np.array(w); X = 150000 * (w[:, 0] - 109) / (890 - 109); top = w[:, 1].min(); amp = (rows[0 if len(rows) == 1 else -1] - w[:, 1]) / (rows[-1] - top)
np.savetxt(f"{o}/wta_window.csv", np.c_[X, amp], fmt="%.4f", delimiter=",", header="sample,amplitude")
print("window support %.0f .. %.0f" % (X[0], X[-1]))
for lv in (.02, .1, .25, .5, .75, .9, .98):
    i = np.nonzero(amp > lv)[0]; print("amp>%.2f from %.0f to %.0f" % (lv, X[i[0]], X[i[-1]]))
