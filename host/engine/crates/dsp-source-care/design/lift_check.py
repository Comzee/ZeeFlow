# SPDX-License-Identifier: MIT
"""The peak lift as built (scan finds ceiling and mean excess, the Rust process applies them).

usage: lift_check.py KIND[,KIND..]     error to the true signal over the whole track, dB re the signal, before -> after
"""
import sys
import numpy as np
import corpus as c
import run

if __name__ == "__main__":
    for kind in sys.argv[1].split(","):
        for seed in (0, 2):       # delimit_study.py used seed 1
            x = c.cached_44k1(kind, seed, "sharp_full_src")
            x = x / np.max(np.abs(x)) * 0.97
            line = f"{kind + str(seed):12s}"
            for name in ("untouched", "soft6", "lim1.5ms+3", "lim1.5ms+6", "lim6ms+6", "lim1.5ms+9"):
                if name == "untouched":
                    t, y = x, x
                elif name == "soft6":
                    t, y = x * 10 ** 0.3, c.softclip(x, 6)
                else:
                    d = float(name.split("+")[1])
                    y = c.limiter(x, d, look=64 if "1.5" in name else 256)[0]
                    t = x * 10 ** (d / 20)
                r = run.scan({"a": y}, 44100)["a"]
                if r["limiter_ceiling"] is None:
                    line += f"  {name}: no mark"
                    continue
                z = run.through(["lift"], y, 44100, (20 * np.log10(r["limiter_ceiling"]), r["limiter_excess_db"]))
                e = lambda q: 10 * np.log10(np.sum((q - t) ** 2) / np.sum(t ** 2))
                line += f"  {name}: {e(y):.1f} -> {e(z):.1f} (lift {r['limiter_excess_db']:.1f})"
            print(line, flush=True)
