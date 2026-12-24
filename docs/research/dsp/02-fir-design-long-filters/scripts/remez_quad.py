# SPDX-License-Identifier: MIT
"""Driver for remez_quad.c (computed here).  Compiles it to a scratch folder and runs a table.
Usage: python3 remez_quad.py equal|weighted|c1|narrow|halfband|one M fp fs K dens [tapfile]"""
import os, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
scr = os.environ.get("SCRATCH", "/tmp")
exe = os.path.join(scr, "remez_quad")
src = os.path.join(here, "remez_quad.c")
if not os.path.exists(exe) or os.path.getmtime(exe) < os.path.getmtime(src):
    subprocess.run(["gcc", "-O2", "-march=native", "-fopenmp", src, "-o", exe, "-lquadmath", "-lm"], check=True)


def run(M, fp, fs, K=1.0, dens=16, tap=None):
    a = [exe, str(M), repr(fp), repr(fs), repr(K), str(dens)] + ([tap] if tap else [])
    subprocess.run(a)
    sys.stdout.flush()


mode = sys.argv[1]
if mode == "one":
    run(int(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5]), int(sys.argv[6]),
        sys.argv[7] if len(sys.argv) > 7 else None)
elif mode == "equal":
    print("# equal ripple, cutoff fs/4 (first block) and fs/32 (second, the x16 interpolator's place)")
    for M in (200, 400, 800, 1600, 3200):
        N = 2 * M + 1
        for D in ((4, 8, 12, 14, 15, 16, 17, 18, 19) if M <= 800 else (14, 17, 18)):
            run(M, 0.25 - D / N / 2, 0.25 + D / N / 2)
    for M in (800, 1600, 3200):
        N = 2 * M + 1
        for D in (14, 17, 18):
            run(M, 1 / 32 - D / N / 2, 1 / 32 + D / N / 2)
elif mode == "c1":
    print("# the right-sized interpolator's job as true minimax designs: 0-21,017 Hz / 22,050 Hz up, fs = 705,600")
    fp, fst = 21017 / 705600, 22050 / 705600
    for N, K in ((11861, 1.0), (11885, 1.0), (8681, 1e6)):
        run(N // 2, fp, fst, K, 12, os.path.join(scr, f"c1mm_{N}_{K:.0e}.txt"))
elif mode == "narrow":
    print("# very narrow passband: edges at D/2 and 3D/2 bins from 0 Hz, the geometry of Filip's Example 1.4 (D = 13),")
    print("# then cutoffs further from 0 Hz: when is an edge 'isolated'?")
    for M in (400, 800, 1600):
        N = 2 * M + 1
        run(M, 6.5 / N, 19.5 / N)
    N = 1601
    for c in (16, 20, 26, 40, 80):
        run(800, (c - 6.5) / N, (c + 6.5) / N)
elif mode == "halfband":
    print("# Zahradnik-Vlcek-Simak's two examples: N = 159, wp = 0.4502 pi (they get -120.91 dB); N = 207, 0.4752 pi (-81.23 dB)")
    run(79, 0.2251, 0.2749)
    run(103, 0.2376, 0.2624)
elif mode == "weighted":
    print("# relaxed passband: K = delta_p/delta_s, N = 1601, cutoff fs/4")
    for D in (8, 10, 12, 13, 14, 16):
        for K in (1.0, 1e2, 1e4, 1e6, 1e8):
            run(800, 0.25 - D / 1601 / 2, 0.25 + D / 1601 / 2, K)
