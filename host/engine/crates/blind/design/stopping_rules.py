# SPDX-License-Identifier: MIT
"""Which rule may end a listening test early?   python3 stopping_rules.py [table]      (about 40 s; `table` writes ../src/limits/tables.rs)

Exact, by dynamic programming over (rounds n, lead d = right - wrong); nothing here is simulated. Every rule keeps the chance that a pure
guesser is told "heard" at 5 % or less, whatever happens.

The best rule there can be is a linear program: unknown are the numbers of answer sequences that reach (n, d) and go on, stop with "heard",
or stop with "not heard". Error rates and mean length are linear in them, so its optimum is THE optimum. It is a pair of limits, but for one
or two places where it tosses a coin. Rounded to the safe side there, it is the rule in the program: `tables.rs`.
SOURCE: common | Neyman-Pearson; Wald 1945; optimal stopping of a finite tree as a linear program
SOURCE: public | the averaged ratio: docs/research/dsp/14-measurement-and-experiments/listening-statistics.md section 3, after Ramdas et al. 2023
"""
import os
import sys
import numpy as np
from scipy.optimize import linprog
from scipy.sparse import csr_matrix
from scipy.special import betainc, betaln
from scipy.stats import binom

ALPHA = 0.05
AIM = {16: .85, 25: .75, 40: .70, 60: .66}        # the listener each length is for
KEEP = .95                                                  # of the power a fixed test of the same length has for this listener
LEAST = 6                                                   # no "heard" from fewer rounds
PATIENCE = {16: 8, 25: 10, 40: 12, 60: 15}                  # and no "not heard": two wrong answers in a row would rule out next to nothing
NEVER = 10 ** 6


def walk(p, top, low, two=False):
    """A test with these limits on d: (heard, heard the other way round, mean rounds). `two`: it stops at -top too, and gives up for |d| <= low."""
    cap = len(top) - 1
    d = np.arange(-cap - 1, cap + 2)
    q, hit, other, mean = (d == 0) * 1.0, 0.0, 0.0, 0.0
    for n in range(1, cap + 1):
        new = np.zeros_like(q)
        new[1:] += p * q[:-1]
        new[:-1] += (1 - p) * q[1:]
        up, down = d >= top[n], (d <= -top[n]) & two
        end = up | down | ((abs(d) if two else d) <= low[n]) | (n == cap)
        hit, other, mean = hit + new[up].sum(), other + new[down].sum(), mean + n * new[end].sum()
        q = np.where(end, 0, new)
    return hit, other, mean


def program(cap, aim, power, alpha, two=False, least=1, patience=1, weigh=((.5, .5), (.8, .5))):
    """The optimum: (mean rounds over `weigh`, top, low). `two`: for a preference, which may go either way."""
    states = [(n, d) for n in range(cap + 1) for d in (range(n % 2, n + 1, 2) if two else range(-n, n + 1, 2))]
    at = {s: i for i, s in enumerate(states)}
    m = len(states)
    n, d = np.array(states).T
    k = (n + d) // 2
    chance = lambda p, k: (2 * p) ** k * (2 * (1 - p)) ** (n - k)          # everything is counted times 2^-n
    both = lambda p: (chance(p, k) + chance(p, n - k)) / 2 if two else chance(p, k)
    row, col, val = [], [], []
    for (a, b), i in at.items():
        for j, share in (((a - 1, b - 1), 1.0 if two and b == 1 else .5), ((a - 1, b + 1), .5)):
            if j in at:
                row.append(i), col.append(at[j]), val.append(-share)
    own = np.arange(m)
    eq = csr_matrix((np.r_[np.ones(3 * m), val], (np.r_[own, own, own, row], np.r_[own, own + m, own + 2 * m, col])), shape=(m, 3 * m))
    cost, limit = np.zeros(3 * m), np.zeros((2, 3 * m))
    cost[:m] = sum(w * both(p) for p, w in weigh)
    limit[0, m:2 * m] = 1
    limit[1, m:2 * m] = -chance(aim, k) / (2 if two else 1)
    ceiling = np.full(3 * m, np.inf)
    ceiling[:m][n == cap] = 0
    ceiling[m:2 * m][(n < least) | (d <= 0)] = 0
    ceiling[2 * m:][n < patience] = 0
    r = linprog(cost, A_ub=limit, b_ub=[alpha, -power], A_eq=eq, b_eq=(n == 0) * 1.0, bounds=np.c_[np.zeros(3 * m), ceiling], method='highs')
    if r.status:
        return np.nan, None, None
    go, yes, no = r.x.reshape(3, m)
    top, low = np.full(cap + 1, NEVER), np.full(cap + 1, -1 if two else -NEVER)
    for a in range(1, cap + 1):
        here = (n == a) & (go + yes + no > 1e-9)
        sure = here & (yes > 1e-9) & (go + no < 1e-9)       # where it tosses a coin: not heard, or go on
        quit = here & (no > 1e-9) & (go < 1e-9)
        top[a] = d[sure].min() if sure.any() else (d[here].max() + 2 if here.any() else NEVER)
        low[a] = d[quit].max() if quit.any() else low[a]
    return r.fun, top, low


def fixed(cap, two=False):
    need = int(binom.ppf(1 - ALPHA / (1 + two), cap, .5)) + 1
    return need, binom.sf(need - 1, cap, AIM[cap])


def limits(cap, two):
    """The optimum with its coins taken away. Should that bring a guesser over 5 %, the optimum of a slightly stricter program."""
    for alpha in np.arange(ALPHA, .04, -.0002):
        fun, top, low = program(cap, AIM[cap], KEEP * fixed(cap, two)[1], alpha, two, LEAST, PATIENCE[cap])
        # What is left of the 5 % goes into the last round: more is heard, and no test gets longer.
        top[cap] = min(top[cap], cap)
        while top[cap] > max(3, low[cap - 1] + 1) and sum(walk(.5, np.r_[top[:cap], top[cap] - 2], low, two)[:2]) <= ALPHA:
            top[cap] -= 2
        low[cap] = top[cap] - 2
        if sum(walk(.5, top, low, two)[:2]) <= ALPHA:
            return fun, top, low
    raise SystemExit('no limits for %d rounds' % cap)


# ---- the rules others use ----

def ratio(n, d):
    """log of the likelihood ratio against guessing, averaged over all p from 1/2 to 1"""
    k = (n + d) // 2
    return np.log(2 * np.maximum(1 - betainc(k + 1, n - k + 1, .5), 1e-300)) + betaln(k + 1, n - k + 1) + n * np.log(2)


def table(cap, heard):
    return np.array([NEVER] + [next((d for d in range(n % 2, n + 1, 2) if d > 0 and heard(n, d)), NEVER) for n in range(1, cap + 1)])


def others(cap):
    none = np.full(cap + 1, -NEVER)
    need = fixed(cap)[0]
    yield 'fixed number of rounds', table(cap, lambda n, d: n == cap and (n + d) // 2 >= need), none
    for p1 in (.70, .75):
        a, b, u, v = np.log(.8 / ALPHA), np.log(.2 / (1 - ALPHA)), np.log(2 * p1), np.log(2 * (1 - p1))
        score = lambda n, d: (n + d) // 2 * u + (n - d) // 2 * v
        yield 'Wald, aimed at %.2f' % p1, table(cap, lambda n, d: score(n, d) >= a), np.array([-NEVER] + [max([d for d in range(-n, n + 1, 2) if score(n, d) <= b], default=-NEVER) for n in range(1, cap + 1)])
    yield 'averaged ratio over 20 (Ville)', table(cap, lambda n, d: ratio(n, d) >= np.log(20)), none


if __name__ == '__main__':
    ps = (.6, .7, .75, .8, .9)
    print('%-34s %7s | "heard" at p =  %s | mean rounds at 0.5   0.7   0.8   0.9 | mean of 0.5 and 0.8, and the least possible with the same errors (no patience asked)' % ('rule', 'guesser', '  '.join('%4.2f' % p for p in ps)))
    text = []
    for cap in AIM:
        rows = list(others(cap)) if cap in (25, 40, 60) else []
        for two in (False, True):
            _, top, low = limits(cap, two)
            rows.append(('%d rounds, %s' % (cap, 'preference' if two else 'this program'), top, low))
            show = lambda t: ', '.join(str(int(x)) if abs(x) < NEVER else ('NEVER' if x > 0 else '-NEVER') for x in t[1:])
            text.append((cap, two, show(top), show(low)))
        for name, top, low in rows:
            two = 'preference' in name
            r = {p: walk(p, top, low, two) for p in (.5, *ps)}
            guess = r[.5][0] + r[.5][1]
            mine = (r[.5][2] + r[.8][2]) / 2
            bound = program(cap, AIM[cap], r[AIM[cap]][0] - 1e-9, guess + 1e-12, two)[0] if AIM[cap] in r and cap <= 40 else np.nan
            print('%-34s %5.2f %% |                 %s |              %5.1f %5.1f %5.1f %5.1f | %5.2f %5.2f' % (
                name, 100 * guess, '  '.join('%4.2f' % r[p][0] for p in ps), r[.5][2], r[.7][2], r[.8][2], r[.9][2], mine, bound), flush=True)
    if 'table' in sys.argv:
        out = ['// SPDX-License-Identifier: MIT', '//! Made by design/stopping_rules.py: do not edit. For each round, from the first: the lead (right minus wrong) from which it is "heard",', '//! and the one down to which the test gives up. What they do is computed again in tests/rates.rs.', '', 'use super::{Limits, NEVER};', '',
               '// SOURCE: own | the optimum of a linear program, design/stopping_rules.py', '#[rustfmt::skip]', 'pub(super) const TABLES: &[Limits] = &[']
        for cap, two, top, low in text:
            out.append('    Limits { rounds: %d, preference: %s,\n        heard: &[%s],\n        nothing: &[%s] },' % (cap, str(two).lower(), top, low))
        open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../src/limits/tables.rs'), 'w').write('\n'.join(out + ['];', '']))
