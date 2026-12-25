# SPDX-License-Identifier: MIT
"""Search for the few reflections of the room: at a fixed effect, the least change of tone at each ear, at both together, for the middle and the side.
    python3 room_design.py [seed=1] [k=4] [goal=2.0] [tries=220]
Random patterns, then small changes to the best. Trust it when seeds end alike. About a minute."""
import sys, numpy as np
from room_study import *
ONE = np.ones(len(f), complex); D = damp(); Z = lambda t: z(t)
STAGE = (stage(ONE, ONE), PLAIN)
def ears(t, g):
    E = D*sum(a*Z(s) for a, s in zip(g, t)); (ml, mr), (a, b) = STAGE; return (ml+E*mr, mr-E*ml), (a+E*b, b-E*a)
def judge(t, g, goal):
    """Scales the pattern to the wanted effect; the effect grows with the level nearly in proportion, so two steps do."""
    g = np.array(g, float); g *= .3/np.sqrt(np.sum(g*g))
    for _ in range(2): g *= goal/max(apart(*ears(t, g)[0]), 1e-3)
    m, s = ears(t, g); flat = lambda v: v-v.mean(); both = lambda x, y: 10*np.log10(ROEX@(abs(x)**2+abs(y)**2)/2)
    e = [flat(band(m[0])), flat(band(m[1])), flat(both(*m)), flat(both(*s)-both(*PLAIN)), flat(band(s[0])-band(PLAIN[0]))]
    return max(np.abs(x).max() for x in e)+np.sqrt(np.mean([np.mean(x*x) for x in e]))+.5*np.sqrt(np.sum(g*g)), g, [np.abs(x).max() for x in e]
if __name__ == "__main__":
    o = dict(a.split("=") for a in sys.argv[1:]); rng = np.random.default_rng(int(o.get("seed", 1))); k, goal, tries = int(o.get("k", 4)), float(o.get("goal", 2)), int(o.get("tries", 220)); best = (1e9,)
    for i in range(tries):
        if i < tries*.5: t, s = sparse(rng, k, .004, .021)
        else:
            t = best[1]*np.exp(rng.normal(size=k)*(.05*.97**(i-tries*.5)+.002)); s = best[2]*np.exp(rng.normal(size=k)*.12)
            if t.min() < .0035 or t.max() > .023: continue
        c, g, e = judge(t, s, goal)
        if c < best[0]: best = (c, t, g, e)
    c, t, g, e = best
    print(f"seed {o.get('seed', 1)}, {k} reflections, {goal} dB apart: score {c:.3f}; all together {10*np.log10(np.sum(g*g)):.1f} dB; largest change of tone, dB: middle, left ear {e[0]:.2f}, right ear {e[1]:.2f}, both {e[2]:.2f}; left sound, both ears {e[3]:.2f}, near ear {e[4]:.2f}")
    print("   ms", [round(1e3*float(x), 3) for x in t], " gain", [round(float(x), 4) for x in g])
