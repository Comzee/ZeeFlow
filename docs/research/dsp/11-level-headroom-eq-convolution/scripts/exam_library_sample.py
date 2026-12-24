#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Re-measure a random sample of the scanned library and compare with the stored scan (aggregates only are printed).
 1. simple random sample of n tracks (seeded; tracks up to 15 min) + the m tracks with the highest stored true peak;
 2. each is scanned again by library_truepeak_scan.py and, independently, by two other programs:
      SoX (own FFT/polyphase resampler, no code shared): gain -12, rate -v -b 99.7 to 16x, largest |sample|;
      ffmpeg's ebur128 filter with peak=true (swresample to 192 kHz: a 4x-class meter, expected to read lower).
 3. the shares over 0 / +1 / +3 dBFS in the random sample are compared with the whole library's, with binomial and with
    album-clustered bootstrap intervals for the whole library.
Usage: exam_library_sample.py <scan.tsv> <v2-full-only.tsv> [n=40] [m=8] [budget_s=1000]"""
import os, re, sys, time, subprocess
import numpy as np
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from library_truepeak_scan import one  # noqa: E402


def rows(p):
    with open(p) as f:
        next(f)
        return [l.rstrip("\n").split("\t") for l in f]


def sox16(path, fs):
    r = subprocess.run(["sox", path, "-n", "gain", "-12", "rate", "-v", "-b", "99.7", str(fs * 16 if fs < 80000 else fs * 8), "stat"],
                       capture_output=True, text=True)
    v = [abs(float(re.search(k + r" amplitude:\s*(\S+)", r.stderr).group(1))) for k in ("Maximum", "Minimum")]
    return 20 * np.log10(max(v)) + 12


def ff(path):
    r = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", path, "-map", "0:a:0", "-af",
                        "ebur128=peak=true:framelog=quiet", "-f", "null", "-"], capture_output=True, text=True)
    return float(re.findall(r"Peak:\s*(\S+) dBFS", r.stderr)[-1])


if __name__ == "__main__":
    R = [r for r in rows(sys.argv[1]) if r[1] != "skip" and r[10] != "nan"]
    full = {r[0] for r in rows(sys.argv[2])}
    n = int(sys.argv[3]) if len(sys.argv) > 3 else 40
    m = int(sys.argv[4]) if len(sys.argv) > 4 else 8
    budget = float(sys.argv[5]) if len(sys.argv) > 5 else 1000
    tp = np.array([float(r[10]) for r in R]); alb = np.array([os.path.dirname(r[0]) for r in R])
    lossy = np.array([r[1] == "48000" and not r[5][:4].isdigit() for r in R])
    print(f"library: {len(R)} tracks with a true peak, {len(set(alb))} folders; rows carried over by the repair: "
          f"{sum(r[0] not in full for r in R)}")
    rng = np.random.default_rng(20261222)
    u, inv = np.unique(alb, return_inverse=True); idx = [np.flatnonzero(inv == i) for i in range(len(u))]
    boot = []
    for _ in range(4000):
        s = np.concatenate([idx[i] for i in rng.integers(0, len(u), len(u))]); t = tp[s]
        boot.append([np.mean(t > 0), np.mean(t > 1), np.mean(t > 3), np.mean(np.maximum(0, t + 0.1)), np.percentile(t, 99)])
    lo, hi = np.percentile(boot, [2.5, 97.5], axis=0)
    val = [np.mean(tp > 0), np.mean(tp > 1), np.mean(tp > 3), np.mean(np.maximum(0, tp + 0.1)), np.percentile(tp, 99)]
    for k, name in enumerate(("over 0 dBFS", "over +1", "over +3", "mean per-track cut, dB", "99th percentile, dB")):
        c = 100 if k < 3 else 1
        print(f"  {name}: {c*val[k]:.2f}  (95 % interval, resampling folders: {c*lo[k]:.2f} to {c*hi[k]:.2f})")
    t = tp[~lossy]
    print(f"  without the lossy-decoded group (n={len(t)}): over 0 {100*np.mean(t>0):.1f} %, over +1 {100*np.mean(t>1):.1f} %, "
          f"over +3 {100*np.mean(t>3):.1f} %, mean cut {np.mean(np.maximum(0,t+0.1)):.2f} dB")
    ok = [i for i in range(len(R)) if float(R[i][4]) <= 900]
    pick = list(rng.choice(ok, n, replace=False))
    top = [i for i in np.argsort(-tp) if i in set(ok) and i not in pick][:m]
    t0 = time.time(); out = []; hrs = 0
    for i in pick + top:
        if time.time() - t0 > budget:
            break
        new = float(one(R[i][0])[10]); s = sox16(R[i][0], int(R[i][1])); f = ff(R[i][0])
        out.append((i, tp[i], new, s, f)); hrs += float(R[i][4]) / 3600
    o = np.array(out); k = min(n, len(o))
    print(f"re-measured {len(o)} tracks ({k} random, {len(o)-k} highest), {hrs:.1f} h of audio, {time.time()-t0:.0f} s; "
          f"{sum(R[int(i)][0] not in full for i in o[:, 0])} of them were carried-over rows")
    for name, d in (("scan again - stored", o[:, 2] - o[:, 1]), ("SoX 16x - stored", o[:, 3] - o[:, 1]),
                    ("ffmpeg ebur128 - stored", o[:, 4] - o[:, 1])):
        print(f"  {name:24s}: median {np.median(d):+.3f}, min {d.min():+.3f}, max {d.max():+.3f} dB; |d| > 0.05 dB on "
              f"{int(np.sum(np.abs(d) > 0.05))} tracks")
    r = o[:k]
    for thr in (0, 1, 3):
        print(f"  random sample, share over +{thr} dBFS: stored {100*np.mean(r[:,1]>thr):.1f} %, SoX {100*np.mean(r[:,3]>thr):.1f} %; "
              f"whole library {100*np.mean(tp>thr):.1f} %")
    print(f"  random sample, mean per-track cut: stored {np.mean(np.maximum(0,r[:,1]+.1)):.2f}, SoX {np.mean(np.maximum(0,r[:,3]+.1)):.2f} dB; library {val[3]:.2f}")
    print(f"  highest track: stored {tp.max():+.2f} ({float(R[int(np.argmax(tp))][4])/60:.0f} min long); re-measured set max: stored "
          f"{o[:,1].max():+.3f}, again {o[:,2].max():+.3f}, SoX {o[:,3].max():+.3f}")
