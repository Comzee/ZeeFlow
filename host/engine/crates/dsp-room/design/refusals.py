# SPDX-License-Identifier: MIT
"""When should the tool do nothing? Cases with nothing to mend and cases with something, and what the tool says to them.
Usage: refusals.py PROGRAM CASE SEED...   Cases: strangers (every place from another room), good (loudspeakers in the open with
0.7 dB of ripple), twice (a room that is already corrected), images (trials.py)."""
import sys; import numpy as np
from rooms import F, cached
from judge import judge
from trials import case
from try_tool import tool, said
def scene(name, seed, program):
    sc = dict(cached(seed))
    if name == "strangers":
        others = [cached(1+(seed+i) % 24) for i in range(6)]; level = lambda H: np.sqrt(np.mean(abs(H[:, 1200:1900])**2))
        sc["H"] = np.stack([o["H"][:, i]/level(o["H"][:, i]) for i, o in enumerate(others)], 1); sc["U"] = sc["U"]/level(sc["U"][:, 0])
    if name == "good":
        rng = np.random.default_rng(seed); ripple = lambda n: 10**(.7*np.array([[np.interp(F, np.linspace(0, 500, 60), rng.normal(size=60)) for _ in range(n)] for _ in (0, 1)])/20)
        sc["H"], sc["U"] = sc["sp"]*ripple(6), sc["sp"]*ripple(40)
    if name == "twice":
        G, _ = tool(program, sc, f"low={sc['f0']:.1f}"); sc["H"], sc["U"] = sc["H"]*G[:, None], sc["U"]*G[:, None]
    if name == "images": sc, _ = case("images", "-", seed)
    return sc
if __name__ == "__main__":
    program, name = sys.argv[1:3]
    for seed in map(int, sys.argv[3:]):
        sc = scene(name, seed, program); G, report = tool(program, sc, f"low={sc['f0']:.1f}"); one = np.ones((2, len(F)))
        a, b = judge(sc, one, decay=False)[0], judge(sc, G, decay=False)[0]
        print("%-10s %3d %-8s left out %d, largest gain %.1f, most taken %.1f dB; unseen places, before > after:" % (name, seed, "REFUSED" if "RESULT: nothing" in report else "done", report.count("LEFT OUT"), b["gain"], -20*np.log10(np.min(abs(G)))), *("%s %.2f > %.2f" % (k, a[k], b[k]) for k in ("d3", "d3 worst", "d3 both", "ring")), sep="  ", flush=True)
