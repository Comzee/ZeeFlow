# SPDX-License-Identifier: MIT
"""How a correction is judged, always at places it was not told about.

A correction is a pair of functions or arrays G[speaker, frequency] on the grid `rooms.F`; the shared kind is a matrix
G[speaker, input, frequency]. Drives: the left input alone, the right one alone, the same signal in both (most bass is)."""
import numpy as np
from rooms import F, FS

THIRDS = 1000*2.0**(np.arange(-17, -5)/3)            # 19.7 ... 250 Hz
FINE = 20*2.0**(np.arange(0, 3.9*24)/24)             # to 297 Hz
def bands(c, w):
    """Which bins belong to a band of w octaves; each row sums to 1."""
    M = ((F >= c[:, None]*2**(-w/2)) & (F < c[:, None]*2**(w/2))).astype(float)
    return M/M.sum(1, keepdims=True)
B3, B24 = bands(THIRDS, 1/3), bands(FINE, 1/12)
db = lambda p: 10*np.log10(np.maximum(p, 1e-30))

def drives(H, G):
    """[drive, place, frequency] behind the correction."""
    if G.ndim == 2: G = np.array([[G[0], 0*G[0]], [0*G[0], G[1]]])
    L = G[0, 0]*H[0]+G[1, 0]*H[1]; R = G[0, 1]*H[0]+G[1, 1]*H[1]
    return np.array([L, R, (L+R)/2])

BURST = np.round(20*2.0**(np.arange(0, 3.33*24)/24)*4)/4       # 20 to 200 Hz, on the bins of the grid
def ringing(X, level, own=False):
    """Seconds until a tone that stops has fallen 30 dB below the wanted level, or below where it began (own), [place, BURST]. Exact: the tail of a sine that is
    switched off is the integral of the rest of the impulse response, turned back by the sine."""
    n = 2*(len(F)-1)+2
    h = np.fft.irfft(np.concatenate([X, np.zeros((len(X), 1))], 1), n)[:, :n//2+n//4]
    t = np.arange(h.shape[1])/FS; out = np.zeros((len(X), len(BURST)))
    for i, f in enumerate(BURST):
        r = np.abs(np.cumsum((h*np.exp(-2j*np.pi*f*t))[:, ::-1], 1)[:, ::-1])
        above = r > (r[:, :1] if own else level[i])*10**(-30/20)
        out[:, i] = np.where(above.any(1), above.shape[1]-np.argmax(above[:, ::-1], 1), 0)/FS
    return out

def free(e, slack):
    """Below the loudspeaker's end the room lifts what is left. Anything between the loudspeaker's own curve and the wanted level above
    counts as right there: it is bass for nothing."""
    return np.where(e > 0, np.maximum(e-slack, 0), e)
def judge(sc, G, target=None, worst=None, ring=True, ring_step=4, decay=True):
    """Figures at the unseen places. `target`: wanted power curve on F (default: flat, and free below the loudspeaker's end)."""
    T = np.abs(sc["sp"])**2 if target is None else target
    X = drives(sc["U"], G); P = np.abs(X)**2
    e = db(P@B3.T)-db(B3@T); fine = db(P@B24.T)-db(B24@T)
    s3, s24 = -db(B3@T), -db(B24@T)                   # how far the loudspeaker itself has fallen
    # Two rulers for the level. Own: whatever the volume knob would do. Tied: the bass against the level from 300 to 480 Hz, which no
    # method touches; whoever lowers all the bass to make it even pays here.
    up = s3 < 3; own = np.array([np.mean(e[:2][..., up])]*2+[np.mean(e[2][..., up])])[:, None, None]
    mid = (F > 300) & (F < 480); m = db(np.mean(np.abs(drives(sc["U"], np.ones((2, len(F)))))[:, :, mid]**2, (1, 2)))-db(np.mean(T[mid]))
    off = np.array([np.mean(m[:2])]*2+[m[2]])[:, None, None]
    out = {"shift": np.mean(own-off)}
    d = np.sqrt(np.mean(free(e-own, s3)**2, 2)); out["own d3"], out["own both"] = d[:2].mean(), d[2].mean()
    d = np.sqrt(np.mean(free(e-off, s3)**2, 2))              # [drive, place]
    out["d3"], out["d3 worst"] = d[:2].mean(), d[:2].max(1).mean()
    out["d3 both"], out["d3 both worst"] = d[2].mean(), d[2].max()
    f = free(fine-off, s24)
    out["fine"] = np.sqrt(np.mean(f[:2]**2)); out["fine both"] = np.sqrt(np.mean(f[2]**2))
    out["peak"] = np.mean(np.max(f[:2], 2)); out["peak both"] = np.mean(np.max(f[2], 1))
    if G.ndim == 2:
        # A hole dug by the filter: how far a note lies under the wanted level at the best served place, as far as the filter did it.
        dug = np.minimum(-free(fine-off, s24)[:2].max(1), -db((np.abs(G)**2)@B24.T)); out["hole"] = max(np.max(dug), 0)
    else: out["hole"] = 0
    if ring:
        # Ringing counts against the loudness of the bass as it is after the correction, or a quieter bass would look drier.
        lev = np.sqrt(np.ones(len(BURST))[None]*10**(own[:, :, 0]/10))
        r = np.array([ringing(X[k][::ring_step], lev[k]) for k in range(3)])
        if worst is None:
            worst = []
            for k in range(3):
                # Modes, not their flanks: tops of the curve, a sixth of an octave apart at least.
                m = r[k].mean(0); top = [i for i in range(1, len(m)-1) if m[i] >= m[i-1] and m[i] >= m[i+1]]; w = []
                for i in sorted(top, key=lambda i: -m[i]):
                    if len(w) < 3 and all(abs(i-j) >= 4 for j in w): w.append(i)
                worst.append((w*3)[:3])
        # The longest within a twelfth of an octave on either side: a filter that misses its mode does not get away with it.
        near = lambda k, i: r[k][:, max(0, i-2):i+3].max(1)
        q = np.array([[near(k, i) for i in worst[k]] for k in range(3)])               # [drive, mode, place]
        if decay:
            r = np.array([ringing(X[k][::ring_step], lev[k], True) for k in (0, 1)]); out["T30"] = np.mean([r[k][:, max(0, i-1):i+2].mean(1) for k in (0, 1) for i in worst[k]])
        out["ring"], out["ring worst"] = q[:2].mean(), q[:2].max(2).mean()
        out["ring both"], out["ring both worst"] = q[2].mean(), q[2].max(1).mean()
    # How far a voice in the middle moves: the difference of the two filters from 150 to 300 Hz, level and phase, as decibels.
    if G.ndim == 2:
        k = (F > 150) & (F < 300); out["L-R"] = np.sqrt(np.mean((8.686*np.abs(np.log(G[0, k]/G[1, k])))**2))
    else: out["L-R"] = 0
    out["gain"] = db(np.max(np.abs(G)**2)) if G.ndim == 2 else db(np.max((np.abs(G).sum(1))**2))
    return out, worst

def table(rows, keys):
    print("%-34s" % ""+"".join("%9s" % k.replace(" both", "LR").replace(" worst", "w")[:9] for k in keys))
    for name, r in rows.items(): print("%-34s" % name+"".join("%9.2f" % r[k] for k in keys))
KEYS = ["shift", "own d3", "own both", "d3", "d3 worst", "d3 both", "d3 both worst", "fine", "fine both", "peak", "peak both", "T30", "ring", "ring worst", "ring both", "ring both worst", "gain", "L-R", "hole"]
