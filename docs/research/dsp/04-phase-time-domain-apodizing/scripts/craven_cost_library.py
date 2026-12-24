# SPDX-License-Identifier: MIT
"""What a 44.1k apodizer takes out of real recordings (local library, read-only, aggregates only).  Random order, 60 s, left channel.
All filters linear phase, zero transitions of 160 dB, so the difference file - filtered file is content, not phase.
  strict   the rule of Craven 2004 Table 2 moved to 44.1k: zero from 20 kHz, the start of the usual converter's transition; here falling from 15 kHz
  strict18 the same, falling from 18 kHz      R4 18.4-22.05 kHz     R3 20-22.05 kHz     cut20 everything above 20 kHz removed by a 100 Hz edge
Run: python3 craven_cost_library.py ROOT N SEED
"""
import os, sys, time
import numpy as np
from library_census import probe as flac, load, FS
from echo_levels import probe
NF = 1 << 22; N = 60 * FS
db = lambda v: 20 * np.log10(np.abs(v) + 1e-30)


def main(root, n, seed):
    out = []
    def P(s): print(s, flush=True); out.append(s)
    f = np.fft.rfftfreq(NF, 1 / FS)
    W = (("strict, 15-20 kHz", probe(f, 15000, 20000)), ("strict18, 18-20 kHz", probe(f, 18000, 20000)), ("R4, 18.4-22.05 kHz", probe(f, 18400, 22050)), ("R3, 20-22.05 kHz", probe(f, 20000, 22050)), ("cut20, above 20 kHz", probe(f, 19950, 20050)))
    files = []
    for d, _, fs in os.walk(root): files += [os.path.join(d, x) for x in fs if x.lower().endswith(".flac")]
    files.sort(); np.random.default_rng(seed).shuffle(files); per = {}; R = []; t0 = time.time()
    for p in files:
        if len(R) >= n or time.time() - t0 > 900: break
        d = os.path.dirname(p)
        if per.get(d, 0) >= 3: continue
        try:
            sr, bits, ch, dur = flac(p)
            if sr != 44100 or dur < 65 or ch not in (1, 2): continue
            x = load(p, dur)[: N, 0]
        except Exception: continue
        if len(x) < N or np.abs(x).max() < 1e-3: continue
        per[d] = per.get(d, 0) + 1; X = np.fft.rfft(x, NF); pk = np.abs(x).max(); rm = np.sqrt(np.mean(x ** 2)); r = []
        for _, G in W:
            y = np.fft.irfft(X * (1 - G), NF)[: N]; r += [db(np.abs(y).max() / pk), db(np.sqrt(np.mean(y ** 2)) / rm)]
        R.append(r)
    R = np.array(R); q = (5, 25, 50, 75, 95, 100)
    P("# craven_cost_library.py output (computed here on a local library; aggregates only)")
    P(f"{len(R)} tracks from {len(per)} folders.  What the filter removes, percentiles 5 / 25 / 50 / 75 / 95 / 100")
    for i, (nm, _) in enumerate(W):
        P(f"  {nm:22s} peak re track peak: " + " ".join(f"{np.percentile(R[:, 2*i], v):6.1f}" for v in q) + "  | rms re track rms: " + " ".join(f"{np.percentile(R[:, 2*i+1], v):6.1f}" for v in q))
    open(__file__.replace(".py", ".out"), "w").write("\n".join(out) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]), int(sys.argv[3]))
