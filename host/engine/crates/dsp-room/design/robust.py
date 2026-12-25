# SPDX-License-Identifier: MIT
"""The proposal: bands of an ordinary equaliser for both loudspeakers at once, chosen for places that were not measured."""
import numpy as np
from rooms import F, FS, C
from judge import FINE, THIRDS, db, free
from methods import chain, target_curve
from poles import poles, zoom

GRID = 20*2.0**(np.arange(0, 47)/12)            # 20 to 285 Hz
LN = np.log(10)/40
def matrix(c, w):
    M = ((F >= c[:, None]*2**(-w/2)) & (F < c[:, None]*2**(w/2))).astype(float); return M/np.maximum(M.sum(1, keepdims=True), 1)
MF = matrix(GRID, 1/12)
P3 = (np.abs(np.log2(GRID/THIRDS[:, None])) < 1/6-1e-9)*GRID; P3 = P3/P3.sum(1, keepdims=True)

def virtual(H, told, n=12, box=(0.3, 0.3, 0.15), seed=5, noise=0.03):
    """Places that were not measured, drawn from what the measured ones allow: a sound field without a preferred direction has the
    correlation sin(kr)/(kr) between two places (Cook and others, JASA 27, 1955); given the measured places, what is left is a
    Gaussian with a known mean and spread. Returns [speaker, place, frequency]."""
    rng = np.random.default_rng(seed); q = rng.uniform(-1, 1, (n, 3))*np.array(box)
    d = lambda a, b: np.sqrt(((a[:, None]-b[None])**2).sum(2))
    Dmm, Dqm, Dqq = d(told, told), d(q, told), d(q, q)
    white = (rng.normal(size=(2, n, 24))+1j*rng.normal(size=(2, n, 24)))/np.sqrt(2)
    out = np.zeros((2, n, len(F)), complex)
    for i in np.nonzero((F > 15) & (F < 340))[0]:
        k = 2*np.pi*F[i]/C; K = lambda D: np.sinc(k*D/np.pi)
        W = np.linalg.solve(K(Dmm)+noise*np.eye(len(told)), K(Dqm).T).T
        Lc = np.linalg.cholesky(K(Dqq)-W@K(Dqm).T+1e-6*np.eye(n)+noise*0.1*np.eye(n))
        x = np.log2(F[i]/15)*5; j = int(x); a = x-j           # the random part changes slowly with frequency
        for s in (0, 1):
            y = H[s][:, i]
            out[s, :, i] = W@y+np.sqrt(np.mean(np.abs(y)**2))*(Lc@(np.sqrt(1-a)*white[s][:, j % 24]+np.sqrt(a)*white[s][:, (j+1) % 24]))
    return out

def strengths(H, S):
    """For each pole: its share in the steady sound of a tone at its frequency, rms over the places, for each loudspeaker."""
    out = []; S = np.array(S); X = H.reshape(-1, len(F)); n = H.shape[1]
    for i, s in enumerate(S):
        f0 = s.imag/2/np.pi; near = np.nonzero(np.abs(S.imag/2/np.pi-f0) < 9)[0]
        y = zoom(X, f0, 24.0); t = 0.02+np.arange(y.shape[1])/24.0
        a = np.linalg.lstsq(np.exp(np.outer(t, S[near]-2j*np.pi*f0)), y.T, rcond=None)[0]
        a = np.abs(a[int(np.nonzero(near == i)[0][0])])/abs(s.real)
        out.append((s, np.sqrt(np.mean(a[:n]**2)), np.sqrt(np.mean(a[n:]**2))))
    return out

def log_bands(B, s):
    """Complex logarithm of each band at the complex frequencies s (in units of 1j*Hz), and its derivatives by ln f, ln q, gain."""
    f, q, a = np.exp(B[:, :1]), np.exp(B[:, 1:2]), np.exp(LN*B[:, 2:]); z = s[None]/f
    p, r = z*a/q, z/(a*q); N, D = z*z+p+1+1e-7j, z*z+r+1          # a zero right on a pole is what is wanted, not an error
    return np.log(N/D), np.array([-(2*z*z+p)/N+(2*z*z+r)/D, -p/N+r/D, LN*(p/N+r/D)])

def third(P):
    """Powers [place, grid], each the mean over a third of an octave around it."""
    M = (np.abs(np.log2(GRID[:, None]/GRID)) < 1/6+1e-9)*GRID; return P@(M/M.sum(1, keepdims=True)).T

def goal(f, o):
    """How long a mode may sound (seconds to 30 dB under the wanted level) before it counts: longer in the deep bass, as the ear allows."""
    return np.clip(o["goal"]*(63/np.asarray(f))**0.8, 0.6*o["goal"], 1.8*o["goal"])

DEF = dict(most=6, up=3.0, stop=285.0, ring=0.5, goal=0.25, tail=0.1, worst=0.5, drives=(1, 1, 1.4), fine=0.4, dip=0.8, deep=12.0, gp=0, few=0.03, qmax=16.0, qup=3.0, shared=None, anchor=3.0, image=1.0, modal=6, lack=1.0, over_goal=1.2, floor=0.0, modal_top=150.0, over=1.0, starts=1, fall=30.0, seed=0)
K10 = 4.342944819
class Problem:
    """The target. Everything the level terms need of the filters is their complex logarithm on the grid, for both loudspeakers: so
    the matrix of second derivatives is made once by the 4 x 47 values there, and the bands only project it."""
    def __init__(self, sc, o):
        self.o = o; T = target_curve(sc); H = sc["H"]
        V = np.concatenate([H, virtual(H, sc["told"], o["gp"])], 1) if o["gp"] else H
        Tg = MF@T; self.a, self.b, self.c = (np.abs(V[0])**2@MF.T)/Tg, (np.abs(V[1])**2@MF.T)/Tg, ((V[0]*V[1].conj())@MF.T)/Tg
        self.slack, self.slack3 = -db(Tg), -db(P3@Tg)
        self.x = 1j*GRID; self.use = GRID < o["stop"]; self.n = len(GRID)
        one = np.ones(self.n, complex); lp = 1/(1+1j*GRID/o["shared"]) if o["shared"] else 0*one
        self.A = [(1-lp/2, lp/2), (lp/2, 1-lp/2), (one/2, one/2)]
        mid = (F > 300) & (F < 480); tm = db(np.mean(T[mid])); lev = lambda X: db(np.mean(np.abs(X[:, mid])**2))-tm
        self.level0 = np.mean([lev(H[0]), lev(H[1])]); self.mono = lev((H[0]+H[1])/2)-self.level0
        dr = np.array(o["drives"], float); self.dr = dr/np.sqrt((dr**2).sum())
        self.modes = strengths(H, [m[0] for m in poles(H.reshape(-1, len(F)), 18, 160)]) if o["ring"] else []
        self.sm = np.array([m[0]/2/np.pi for m in self.modes]); self.am = np.array([m[1:] for m in self.modes]).reshape(-1, 2)
        self.tm = 0*self.sm.imag if len(self.modes) else np.zeros(0)
        self.W = np.ones((3, V.shape[1]))/V.shape[1]; self.tied = None
        # A boost only where every place is short of level, and only by what the best supplied of them lacks.
        self.cap = []
        for X in (self.a, self.b):
            e = db(third(X))-self.level0; lack = (GRID > max(1.2*sc["f0"], 40))*np.clip(-np.quantile(e, min(o["lack"], 1), axis=0), 0, o["up"]); self.cap.append(lack if o["lack"] <= 1 else np.full(self.n, float(o["up"])))
        # The same for cuts: nowhere deeper than it takes to bring the loudest place down to the wanted level, and `floor` dB.
        self.floor = []
        for X in (self.a, self.b):
            e = free(db(X)-self.level0, self.slack).max(0); e = np.maximum(e, 0); near = np.maximum(np.maximum(e, np.append(e[1:], 0)), np.append(0, e[:-1])); self.floor.append(-near-(o["floor"] if o["floor"] is not None else 99))
    def level_part(self, GL, GR, level, second=True):
        """Cost, slope and second derivatives by (Re L, Im L, Re R, Im R) on the grid and the level."""
        o, n = self.o, self.n; cost = 0; g = np.zeros(4*n+1); H = np.zeros((4*n+1, 4*n+1)); self.per = []; at = np.arange(n)
        for d in range(3):
            u, v = self.A[d][0]*GL, self.A[d][1]*GR; x = u*np.conj(v)*self.c; ua, vb = np.abs(u)**2*self.a, np.abs(v)**2*self.b
            P = np.maximum(ua+vb+2*x.real, 1e-12); nom = level+(self.mono if d == 2 else 0); Q = P@P3.T; w = np.sqrt(self.W[d])[:, None]*self.dr[d]
            e3 = free(db(Q)-nom, self.slack3); w3 = (e3 != 0)* w*np.where(e3 < -o["deep"], .4, 1)/np.sqrt(e3.shape[1])
            ef = free(db(P)-nom, self.slack); wf = (ef != 0)* w*o["fine"]/np.sqrt(self.use.sum())*np.where(ef > 0, 1, np.where(ef > -o["deep"], o["dip"], 0))*self.use
            r3, rf = e3*w3, ef*wf; cost += (r3**2).sum()+(rf**2).sum(); self.per.append(np.sqrt((r3**2).sum(1)+(rf**2).sum(1))/np.maximum(w[:, 0], 1e-30))   # a drive may have no weight
            if not second: continue
            D = np.array([2*(ua+x.real), -2*x.imag, 2*(vb+x.real), 2*x.imag])                 # dP by the four, [4, place, grid]
            Jf = K10*D/P*wf; gf = np.einsum("kpg,pg->kg", Jf, rf); Hf = np.einsum("kpg,lpg->klg", Jf, Jf)
            J3 = K10*np.einsum("kpg,tg->ptkg", D, P3)/Q[:, :, None, None]*w3[:, :, None, None]; J3 = J3.reshape(-1, 4*n)
            g[:-1] += gf.ravel()+J3.T@r3.ravel(); H[:-1, :-1] += J3.T@J3
            for k in range(4):
                for l in range(4): H[k*n+at, l*n+at] += Hf[k, l]
            c = -(J3.T@w3.ravel()); c += -np.einsum("kpg,pg->kg", Jf, wf).ravel(); H[-1, :-1] += c; H[:-1, -1] += c
            g[-1] -= (r3*w3).sum()+(rf*wf).sum(); H[-1, -1] += (w3**2).sum()+(wf**2).sum()
        # The limit on boosts holds for the whole curve, not for single bands: overlapping ones would add up.
        for k, G, cap, floor in ((0, GL, self.cap[0], self.floor[0]), (2*n, GR, self.cap[1], self.floor[1])):
            y = 20*np.log10(np.abs(G)); e = (np.maximum(y-cap+.1, 0)+np.minimum(y-floor, 0))*o["over"]; on = (e != 0)*2*K10*o["over"]; cost += (e**2).sum()
            g[k:k+n] += e*on; H[k+at, k+at] += on**2
        # From about 150 Hz up the ear takes the direction from what reaches it first, and that is changed by whatever differs between
        # the two filters, level or phase. So they are drawn together there.
        if o["image"]:
            w = o["image"]*2*K10/np.sqrt(self.use.sum())*np.clip(np.log2(GRID/100), 0, 1)
            for k, r in ((0, np.log(np.abs(GL)/np.abs(GR))), (n, np.angle(GL/GR))):
                r = r*w; cost += (r**2).sum(); g[k+at] += r*w; g[2*n+k+at] -= r*w; H[k+at, k+at] += w*w; H[2*n+k+at, 2*n+k+at] += w*w; H[k+at, 2*n+k+at] -= w*w; H[2*n+k+at, k+at] -= w*w
        return cost, g, H
    def eval(self, p, nl, second=True):
        """Cost, slope, second derivatives by the bands and the level. p: bands of the left, of the right, the level."""
        o, n = self.o, self.n; B = p[:-1].reshape(-1, 3).copy(); m = len(B); tied = self.tied
        if tied is not None: k = ~np.isnan(tied); B[k, 1] = tied[k]+LN*B[k, 2]
        left = np.arange(m) < nl; level = p[-1]
        lg, dl = log_bands(B, self.x); GL, GR = np.exp(lg[left].sum(0)), np.exp(lg[~left].sum(0))
        cost, g0, H0 = self.level_part(GL, GR, level, second); np_ = len(p); g = np.zeros(np_); H = np.zeros((np_, np_))
        if second:
            D = np.zeros((4*n+1, np_)); D[-1, -1] = 1
            for i in range(m):
                k = 0 if left[i] else 2*n; D[k:k+n, 3*i:3*i+3] = dl[:, i].real.T; D[k+n:k+2*n, 3*i:3*i+3] = dl[:, i].imag.T
            g += D.T@g0; H += D.T@H0@D
        def add(r, J):
            nonlocal cost; cost += r@r
            if second: g[:] += J.T@r; H[:] += J.T@J
        if len(self.modes):
            lm, dm = log_bands(B, self.sm); de = -2*np.pi*self.sm.real*8.686
            for i, side in enumerate((left, ~left)):
                t = (lm[side].real.sum(0)*8.686+20*np.log10(self.am[:, i])-self.tm-self.level0+o["fall"])/de-goal(self.sm.imag, o)
                on = t > 0; w = o["ring"]*np.sqrt(.5/3)/0.1; J = np.zeros((len(t), np_))
                J[:, :-1].reshape(len(t), m, 3)[:, side] = np.moveaxis(dm[:, side].real, (0, 1, 2), (2, 1, 0))*8.686; add(w*t*on, J*(w*on/de)[:, None])
        f, q, k = np.exp(B[:, 0]), np.exp(B[:, 1]), B[:, 2]; i = np.arange(m)
        t0 = o["fall"]/(8.686*np.pi)*q*np.exp(LN*k)/f; t = t0-goal(f, o); on = t > 0; w = o["tail"]/0.1
        J = np.zeros((m, np_)); J[i, 3*i] = -w*t0*on; J[i, 3*i+1] = w*t0*on; J[i, 3*i+2] = w*t0*on*LN; add(w*t*on, J)
        # A narrow boost rings and belongs to one place: its width is held down as soon as it lifts.
        e = np.maximum(B[:, 1]-np.log(o["qup"]), 0)*np.maximum(k, 0); J = np.zeros((m, np_)); J[i, 3*i+1] = np.maximum(k, 0)*(B[:, 1] > np.log(o["qup"])); J[i, 3*i+2] = np.maximum(B[:, 1]-np.log(o["qup"]), 0)*(k > 0); add(e, J)
        J = np.zeros((m, np_)); J[i, 3*i+2] = o["few"]*.5*k*(k*k+.01)**-.75; add(o["few"]*np.sqrt(np.sqrt(k*k+.01)), J)
        J = np.zeros((1, np_)); J[0, -1] = o["anchor"]; add(np.array([o["anchor"]*(level-self.level0)]), J)
        if tied is not None and second:
            Z = np.eye(np_)
            for i in np.nonzero(~np.isnan(tied))[0]: Z[3*i, 3*i] = 0; Z[3*i+1, 3*i+1] = 0; Z[3*i+1, 3*i+2] = LN
            g = Z.T@g; H = Z.T@H@Z
        return cost, g, H

def solve(pr, p, nl, lb, ub, steps):
    """Levenberg and Marquardt's method inside a box: what stands at a wall and is pushed against it stays there."""
    lam = 1e-2; cost, g, H = pr.eval(p, nl); scale = np.append(np.tile([.05, .3, 1.5], (len(p)-1)//3), 1.0)
    for _ in range(steps):
        gs, Hs = g*scale, H*scale*scale[:, None]; free = ~(((p <= lb) & (gs > 0)) | ((p >= ub) & (gs < 0))); ok = False
        for _ in range(6):
            s = np.zeros(len(p)); A = Hs[np.ix_(free, free)]+1e-9*np.eye(free.sum())
            if not free.any(): break
            s[free] = -np.linalg.solve(A+lam*np.diag(np.diag(A)+1e-6), gs[free]); q = np.clip(p+np.clip(s, -4, 4)*scale, lb, ub); c = pr.eval(q, nl, False)[0]
            if c < cost: ok = True; break
            lam *= 5
        if not ok: break
        done = cost-c < 1e-4*cost; p, lam = q, max(lam/4, 1e-6); cost, g, H = pr.eval(p, nl)
        if done: break
    return p, cost

CAND = np.array([[u, v, 0.0] for u in np.log(GRID[1:]) for v in np.log([.7, 1.4, 3.0, 6.0, 12.0])])
CLOG = log_bands(CAND, 1j*GRID)[1][2]                # d ln G / d gain at 0 dB, [candidate, grid]
def design(sc, **opt):
    o = dict(DEF, **opt); pr = Problem(sc, o); best = None; pr.costs = []; n = pr.n
    lo, hi = np.array([np.log(20), np.log(.5), -18]), np.array([np.log(o["stop"]*.95), np.log(o["qmax"]), o["up"]])
    for start in range(o["starts"]):
        rng = np.random.default_rng(start+o["seed"]); S = [np.zeros((0, 3)), np.zeros((0, 3))]; level = pr.level0; pr.W[:] = 1/pr.W.shape[1]
        T0 = [np.zeros(0), np.zeros(0)]
        if o["modal"] and len(pr.modes):
            de = -2*np.pi*pr.sm.real
            for side in (0, 1):
                t = (20*np.log10(pr.am[:, side])-pr.tm-pr.level0+o["fall"])/(8.686*de); gl = goal(pr.sm.imag, o)
                pick = [i for i in np.argsort(-(t/gl)) if t[i] > o["over_goal"]*gl[i] and pr.sm.imag[i] < o["modal_top"]][:o["modal"]]
                for i in pick:
                    f, qz = abs(pr.sm[i]), abs(pr.sm[i])/(-2*pr.sm[i].real); g = max(20*np.log10(gl[i]/t[i])*1.0, -15)
                    S[side] = np.vstack([S[side], [np.log(f), np.log(qz)+LN*g, g]]); T0[side] = np.append(T0[side], np.log(qz))
        for step in range(o["most"]):
            for side in (0, 1):
                # Where would one more band help most? Slope and bend of the target by its gain, for bands of many frequencies and widths.
                G = [np.exp(log_bands(B, pr.x)[0].sum(0)) if len(B) else np.ones(n, complex) for B in S]
                _, g, H = pr.level_part(G[0], G[1], level); k = 2*n*side; k = slice(k, k+2*n); D = np.concatenate([CLOG.real, CLOG.imag], 1)
                s, h = D@g[k], np.einsum("ci,ij,cj->c", D, H[k, k], D)+1e-9; x = np.clip(-s/h, -10, o["up"]*.7); gain = -(2*x*s+x*x*h)
                if start: gain = gain*rng.uniform(.3, 1, len(gain))
                i = int(np.argmax(gain)); S[side] = np.vstack([S[side], CAND[i]+[0, 0, .8*x[i]]]); T0[side] = np.append(T0[side], np.nan)
            last = step == o["most"]-1; m = len(S[0])+len(S[1]); lb, ub = np.append(np.tile(lo, m), pr.level0-6), np.append(np.tile(hi, m), pr.level0+6)
            pr.tied = np.concatenate(T0); k = 3*np.nonzero(~np.isnan(pr.tied))[0]; p = np.append(np.vstack(S).ravel(), level)
            lb[k] = ub[k] = p[k]; lb[k+1] = -9; ub[k+1] = 9; ub[k+2] = -.5; lb[k+2] = -20; p = np.clip(p, lb, ub); p, cost = solve(pr, p, len(S[0]), lb, ub, 40 if last else 5)
            k = ~np.isnan(pr.tied); q = p[:-1].reshape(-1, 3); q[k, 1] = pr.tied[k]+LN*q[k, 2]
            nl = len(S[0]); S = [p[:-1].reshape(-1, 3)[:nl], p[:-1].reshape(-1, 3)[nl:]]; level = p[-1]
        if o["worst"]:
            for _ in range(3):
                pr.eval(p, nl, False)
                for d in range(3): q = np.exp(o["worst"]*(pr.per[d]-pr.per[d].max())); pr.W[d] = .5*pr.W[d]+.5*q/q.sum()
                p, cost = solve(pr, p, nl, lb, ub, 8)
        k = ~np.isnan(pr.tied); q = p[:-1].reshape(-1, 3); q[k, 1] = pr.tied[k]+LN*q[k, 2]; pr.costs.append(cost)
        if best is None or cost < best[0]: best = (cost, p, nl)
    _, p, nl = best; B = p[:-1].reshape(-1, 3); as_bands = lambda B: [(np.exp(u), np.exp(v), g) for u, v, g in B if abs(g) > .3]
    L, R = as_bands(B[:nl]), as_bands(B[nl:]); GL, GR = chain(L), chain(R)
    if o["shared"]:
        lp = 1/(1+1j*F/o["shared"]); G = np.array([[(1-lp/2)*GL, lp/2*GL], [lp/2*GR, (1-lp/2)*GR]])
    else: G = np.array([GL, GR])
    return G, (L, R, p[-1], pr)

def compare(trial, kind, seeds, bound=True, **more):
    import time; from rooms import cached; from judge import judge, table, KEYS; from methods import person, curve
    ways = {"bound, apart, +3 dB": lambda sc: curve(sc, 1/24, up=3, down=40, source="U", tied=True)} if bound else {}
    ways["person: 6 cuts"] = lambda sc: person(sc)[0]
    ways["person, level of the mids"] = lambda sc: person(sc, tied=True)[0]
    for k, v in trial.items(): ways[k] = (lambda sc, v=v: curve(sc, tied=True, **v)) if k.startswith("curve") else (lambda sc, v=v: design(sc, **v)[0])
    all_, used = {}, {}
    for seed in seeds:
        sc = cached(seed, kind, **more); r, worst = judge(sc, np.ones((2, len(F)))); all_.setdefault("nothing", []).append(r)
        for name, w in ways.items():
            t = time.time(); G = w(sc); used[name] = used.get(name, 0)+time.time()-t
            r, _ = judge(sc, G, worst=worst); all_.setdefault(name, []).append(r)
    table({k: {q: np.mean([r[q] for r in v]) for q in v[0]} for k, v in all_.items()}, KEYS); print({k: round(v/len(seeds), 1) for k, v in used.items()}, "s each")
if __name__ == "__main__":
    import sys
    # The derivatives against small differences, before anything is believed.
    if sys.argv[1] == "derivatives":
        from rooms import cached
        pr = Problem(cached(1), dict(DEF, shared=70.0)); rng = np.random.default_rng(1)
        B = np.column_stack([np.log(rng.uniform(25, 200, 8)), np.log(rng.uniform(1, 10, 8)), rng.uniform(-10, 3, 8)]); p = np.append(B.ravel(), pr.level0)
        g = pr.eval(p, 4)[1]; e = lambda h: pr.eval(p+h, 4, False)[0]
        d = np.array([(e(h)-e(-h))/4e-6 for h in np.eye(len(p))*1e-6])
        print("largest slope %.2f, largest error %.1e" % (np.max(np.abs(g)), np.max(np.abs(g-d)))); sys.exit()
    trial = eval(sys.argv[1]); compare(trial, sys.argv[2], [int(a) for a in sys.argv[3:] if "=" not in a], **{a.split("=")[0]: int(a.split("=")[1]) for a in sys.argv[3:] if "=" in a})
