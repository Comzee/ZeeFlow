# SPDX-License-Identifier: MIT
"""Where does the loudspeaker end? From the room curves alone: a high-pass of second or fourth order under the mean of all places."""
import sys; import numpy as np; from rooms import *; from judge import db, bands
C6 = 14*2.0**(np.arange(0, 28)/6); B6 = bands(C6, 1/3)
def low_end(H, step=0):
    mid = (F > 300) & (F < 480); lev = db(np.mean(np.abs(H[:, :, mid])**2))
    e = np.mean(db(np.abs(H)**2@B6.T), (0, 1))-lev; use = C6 < 160; best = (1e9,)
    for f0 in 10*2.0**(np.arange(0, 40)/12):
        for n in (2, 4):
            for q in ((.6, .75, .9) if n == 2 else (.707,)):
                x = (f0/C6)**2; m = -db(x*x+1+x*(1/q**2-2)) if n == 2 else -db(1+x**4)
                r = e-m; l = np.clip(np.median(r[use]), -2, 6); r = (r-l)[use]
                # Resonances stand above the curve and hollows below it: both count little once they are large.
                c = np.sum(np.where(np.abs(r) < 4, r*r, 8*np.abs(r)-16))+2*np.log2(f0/35)**2
                if c < best[0]: best = (c, f0, n, q, l)
    return best
if __name__ == "__main__":
    out = []
    for kind, seeds in (("shoebox", range(1, 25)), ("l", range(201, 209))):
        for s in seeds:
            sc = cached(s, kind); _, f0, n, q, l = low_end(sc["H"]); true = np.interp(.5, (np.abs(sc["sp"])**2)[40:600], F[40:600])
            x = (f0/F[40:600])**2; m = 1/(x*x+1+x*(1/q**2-2)) if n == 2 else 1/(1+x**4); got = np.interp(.5, m, F[40:600])
            err = db(m)-db(np.abs(sc["sp"][40:600])**2); k = F[40:600] > true*.7; out.append((true, got, np.sqrt(np.mean(err[k & (F[40:600] < 80)]**2))))
    o = np.array(out); print("-3 dB point true/found:", [f"{a:.0f}/{b:.0f}" for a, b, _ in out]); print("ratio found/true: median %.2f, 10-90 %% %.2f-%.2f; rms error of the curve %.1f dB" % (np.median(o[:, 1]/o[:, 0]), *np.quantile(o[:, 1]/o[:, 0], [.1, .9]), np.mean(o[:, 2])))
