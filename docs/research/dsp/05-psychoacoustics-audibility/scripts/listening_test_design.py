# SPDX-License-Identifier: MIT
"""Listening-test design numbers (computed here).

1. Paradigm efficiency: the same listener sensitivity d' (signal detection theory, Gaussian equal-variance internal
   noise) gives different proportions correct in 2AFC, ABX, same-different (AX) and triangle tasks. Monte Carlo for
   four ABX listeners (what they know decides the cost) checked against the closed forms.
2. Trials needed per listener for 80 % power (one-sided alpha 0.05, exact binomial) at each paradigm's Pc.
3. Panel designs when only a fraction of listeners can hear the difference: power of (a) the pooled group test and
   (b) 'at least one listener significant after Bonferroni', for N listeners x n trials.
Run: python3 listening_test_design.py   (about 1 minute)
"""
import numpy as np
from scipy import stats

rng = np.random.default_rng(7)
M = 400_000  # Monte Carlo trials per point


def pc_2afc(d):
    a = rng.standard_normal(M); b = rng.standard_normal(M) + d
    return np.mean(b > a)  # pick the interval with the larger observation


def pc_abx(d, rule):
    """ABX. The result depends on what the listener knows and how it is used:
    'diff'   X is matched to the nearer of the two observed references. ("Compare X with the midpoint of A and B" is
             the same rule written differently: (b-a)(x-(a+b)/2) > 0 is |x-b| < |x-a|. The first version of this
             script printed the two as separate columns.)
    'io'     the order of A and B is unknown but the sizes are known (Macmillan and Creelman's independent-observation
             listener): decide which of A, B is the larger, classify X at d/2, combine.
    'known'  a trained listener who knows what the processed sound is like: A and B add nothing, X is classified alone.
    'xy'     software that also offers Y (the other one), with the direction known: X against Y is a 2AFC trial."""
    a = rng.standard_normal(M); b = rng.standard_normal(M) + d
    xb = rng.random(M) < 0.5
    x = rng.standard_normal(M) + np.where(xb, d, 0.0)
    if rule == "diff":
        say_b = np.abs(x - b) < np.abs(x - a)
    elif rule == "io":
        say_b = (x > d / 2) == (b > a)
    elif rule == "known":
        say_b = x > d / 2
    else:
        y = rng.standard_normal(M) + np.where(xb, 0.0, d)
        say_b = x > y
    return np.mean(say_b == xb)


def closed_forms(d):
    F = stats.norm.cdf; r2, r6 = np.sqrt(2), np.sqrt(6)
    return (F(d / r2), F(d / r2) * F(d / r6) + F(-d / r2) * F(-d / r6), F(d / r2) * F(d / 2) + F(-d / r2) * F(-d / 2), F(d / 2))


def pc_same_diff(d, rule):
    diff = rng.random(M) < 0.5
    s1 = rng.standard_normal(M) + np.where(diff & (rng.random(M) < 0.5), d, 0.0)
    # build pairs: 'same' = (0,0) or (d,d); 'different' = (0,d) or (d,0)
    first_hi = rng.random(M) < 0.5
    mu1 = np.where(first_hi, d, 0.0)
    mu2 = np.where(diff, d - mu1, mu1)
    o1 = rng.standard_normal(M) + mu1; o2 = rng.standard_normal(M) + mu2
    if rule == "diff":  # differencing with the best criterion k
        dd = np.abs(o1 - o2)
        best = 0
        for k in np.linspace(0, 4, 81):
            best = max(best, np.mean((dd > k) == diff))
        return best
    # independent observation: classify each observation as low/high at d/2, say 'different' if classes differ
    return np.mean(((o1 > d / 2) != (o2 > d / 2)) == diff)


def pc_triangle(d):
    odd_hi = rng.random(M) < 0.5
    base = np.where(odd_hi, 0.0, d); odd = np.where(odd_hi, d, 0.0)
    o = np.stack([rng.standard_normal(M) + base, rng.standard_normal(M) + base, rng.standard_normal(M) + odd])
    # differencing rule: the odd one is the observation farthest from the other two's mean
    s = [np.abs(o[i] - (o.sum(0) - o[i]) / 2) for i in range(3)]
    return np.mean(np.argmax(np.stack(s), 0) == 2)


def n_for_power(p1, alpha=0.05, power=0.8, nmax=5000):
    for n in range(5, nmax):
        k = stats.binom.ppf(1 - alpha, n, 0.5) + 1
        while stats.binom.sf(k - 1, n, 0.5) > alpha:
            k += 1
        if stats.binom.sf(k - 1, n, p1) >= power:
            return n
    return None


if __name__ == "__main__":
    print("1-2. proportion correct for a listener of sensitivity d', and trials for 80% power (alpha 0.05 one-sided)")
    print("  d'   2AFC       ABX(xy)    ABX(known) ABX(io)    ABX(diff)  AX(io)     AX(diff)   triangle")
    for d in (0.5, 1.0, 1.5, 2.0):
        row = [pc_2afc(d), pc_abx(d, "xy"), pc_abx(d, "known"), pc_abx(d, "io"), pc_abx(d, "diff"), pc_same_diff(d, "io"), pc_same_diff(d, "diff")]
        tri = pc_triangle(d)
        cells = [f"{p:.3f}/{n_for_power(p) or '>5000'}" for p in row]
        # triangle chance is 1/3: power vs 1/3
        n_tri = None
        for n in range(5, 5000):
            k = stats.binom.ppf(0.95, n, 1 / 3) + 1
            while stats.binom.sf(k - 1, n, 1 / 3) > 0.05:
                k += 1
            if stats.binom.sf(k - 1, n, tri) >= 0.8:
                n_tri = n; break
        print(f"  {d:3.1f}  " + "  ".join(cells) + f"  {tri:.3f}/{n_tri}")
        print("       closed forms: 2AFC %.4f, ABX diff %.4f, ABX io %.4f, ABX known %.4f" % closed_forms(d))
    print()
    print("3. panel of N listeners x n trials, fraction f of listeners able (true p = 0.75), the rest guess (0.5)")
    sims = 4000
    for N, n, f in ((10, 20, 0.1), (20, 20, 0.1), (40, 16, 0.1), (20, 40, 0.1), (20, 40, 0.2), (40, 40, 0.05)):
        able = rng.random((sims, N)) < f
        p = np.where(able, 0.75, 0.5)
        k = rng.binomial(n, p)
        pooled_p = stats.binom.sf(k.sum(1) - 1, N * n, 0.5)
        per_p = stats.binom.sf(k - 1, n, 0.5)
        pow_pooled = np.mean(pooled_p < 0.05)
        pow_any = np.mean((per_p < 0.05 / N).any(1))
        print(f"  N={N:3d} n={n:3d} f={f:.2f}: power pooled test {pow_pooled:.2f}; power 'any listener, Bonferroni' {pow_any:.2f}")
