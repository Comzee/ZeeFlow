# SPDX-License-Identifier: MIT
"""How near one measurement can bring anybody at all, how much the assumed sizes matter, and what a limit on the boost costs. Under a minute."""
import numpy as np
from headphone_study import *
from headphone_fit import weights
if __name__ == "__main__":
    rng = np.random.default_rng(77); n = 1500; C = np.eye(len(F))-W[None]                              # the level does not count
    H = np.array([headphone(rng) for _ in range(n)])@C.T; E = np.array([ear(rng) for _ in range(n)])@C.T; S = np.array([seating(rng) for _ in range(n)])@C.T; L = np.array([ear(rng)+seating(rng) for _ in range(n)])@C.T
    cov = lambda A: np.cov(A.T); floor = np.sum(W*L.var(0)); h, e, s = cov(H), cov(E), cov(S); eye = .2**2*np.eye(len(F))
    for r, m in ((1, 1), (1, 3), (3, 3), (10, 10)):
        A = h+e/r+s/m+eye; G = h@np.linalg.pinv(A, rcond=1e-9); left = np.sum(W*np.diag(h-G@h)); K, B = weights(m, r); G2 = K@np.linalg.inv(B)
        P, Q = C@(np.eye(len(F))-G2), C@G2; ours_ = np.sum(W*np.diag(P@h@P.T+Q@(e/r+s/m+eye)@Q.T))
        print(f"{r} rigs, {m} measurements: best linear estimate {np.sqrt(floor+left):.3f} dB rms at other ears (excess over their own spread {np.sqrt(left):.2f}); this one {np.sqrt(floor+ours_):.3f} ({np.sqrt(ours_):.2f})")
    print(f"their own spread, which nobody can take away without measuring them: {np.sqrt(floor):.3f}; no correction {np.sqrt(floor+np.sum(W*np.diag(h))):.3f}")
    rng = np.random.default_rng(5); T = []
    for _ in range(120): x, rig = headphone(rng), ear(rng); T.append((x, x+rig+seating(rng)+.2*rng.normal(size=len(F)), np.array([ear(rng)+seating(rng) for _ in range(12)])))
    def table(name, f): v = np.array([(lambda c: judge(x+p+c, c))(f(m)) for x, m, p in T]); print(f"{name:52s} rms {np.sqrt((v[:, 0]**2).mean()):.3f}  highest peak {v[:, 5].mean():.2f}  score {v[:, 6].mean():.1f}  level lost {v[:, 7].mean():.2f} dB")
    for b in (12, 6, 5, 4, 3, 2, 1): table(f"new, boost at most {b} dB", lambda m: ours(m, boost=b))
    table("present `correct`, 3 dB at most", lambda m: np.minimum(present(m), 3)); 
    for k in ((2, 1, 1), (.5, 1, 1), (1, 2, 1), (1, .5, 1), (1, 1, 2), (1, 1, .5)): table(f"assumed variation x{k[0]} model, x{k[1]} ears, x{k[2]} seating", lambda m: ours(m, k))
