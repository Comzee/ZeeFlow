# SPDX-License-Identifier: MIT
"""Can a datasheet filter be linear phase?  The shortest linear-phase (equiripple) FIR that meets the printed passband,
ripple, stopband and attenuation has a group delay of half its length.  A printed delay clearly below that proves the
filter is NOT linear phase; a printed delay above it proves nothing.  Lengths searched with Remez at 2x (4x where the
stopband starts above 0.8 fs) of the input rate; delay in input samples (1/fs).  The printed delay also contains the
later stages, so the comparison is conservative.
Run: python3 chip_phase_bound.py
"""
import numpy as np
from scipy.signal import remez, freqz
# name, passband/fs, ripple dB (+-), stopband/fs, atten dB, printed GD (1/fs)
R = [("AK4497 sharp", .4535, .005, .5465, 100, 29.2), ("AK4497 short delay sharp", .4535, .005, .5465, 100, 6.0),
     ("AK4497 slow", .1814, .007, .889, 92, 6.5), ("AK4497 short delay slow", .1814, .007, .889, 92, 5.0),
     ("AK4490 slow", .0998, .005, .887, 94, 6.63), ("AK4490 short delay slow", .0998, .005, .887, 94, 5.3),
     ("AK4497 low dispersion", .417, .05, .583, 80, 10.0), ("AK4396 slow (2004)", .1837, .005, .889, 72, 28.0),
     ("CS43198 fast, linear", .4535, .01, .547, 110, 39.5), ("CS43198 fast, minimum", .4535, .01, .547, 110, 6.3),
     ("CS43198 slow, linear", .417, .01, .583, 64, 34.5), ("CS43198 slow, minimum", .417, .01, .583, 64, 5.6),
     ("CS4398 fast", .454, .01, .547, 102, 9.4), ("CS4398 slow", .417, .01, .583, 64, 6.65),
     ("PCM1792A sharp", .454, .00001, .546, 130, 55.0), ("PCM1792A slow", .254, .04, .732, 100, 18.0),
     ("PCM5x42 normal", .45, .01, .55, 60, 20.0), ("PCM5x42 low latency", .45, .001, .55, 52, 3.5),
     ("PCM5x42 asymmetric", .40, .05, .72, 50, 1.2),
     ("ES9038Q2M linear slow", .357, .01, .639, 82, 8.75), ("ES9038Q2M min slow", .363, .015, .634, 97, 3.5),
     ("ES9038Q2M min fast", .453, .005, .547, 100, 5.4), ("ES9038Q2M hybrid", .404, .01, .513, 106, 18.5),
     ("ES9038Q2M brick wall", .435, .015, .50, 100, 35.0),
     ("WM8741 R2 soft-knee min", .408, .01, .522, 111, 8.0), ("WM8741 R5 min apodising", .417, .01, .50, 110, 8.0)]


def ok(N, L, fp, rip, fst, A):
    dp = 10 ** (rip / 20) - 1; ds = 10 ** (-A / 20)
    try:
        h = remez(N, [0, fp / L, fst / L, .5], [1, 0], weight=[1, dp / ds], fs=1.0, maxiter=100, grid_density=24)
    except Exception:
        return False
    w, H = freqz(h, worN=1 << 13, fs=1.0); H = np.abs(H)
    return np.abs(H[w <= fp / L] - 1).max() <= dp * 1.02 and H[w >= fst / L].max() <= ds * 1.02


def main():
    out = ["# chip_phase_bound.py output (computed here)",
           f"{'filter':28s} {'shortest linear-phase delay (1/fs)':>36s} {'printed':>9s}  verdict"]
    for nm, fp, rip, fst, A, gd in R:
        L = 4 if fst > .8 else 2
        dp = 10 ** (rip / 20) - 1; ds = 10 ** (-A / 20)
        est = max(5, (-10 * np.log10(dp * ds) - 13) / (14.6 * (fst - fp) / L))
        N = next((n for n in range(max(3, int(est * .75)), int(est * 1.5) + 12) if ok(n, L, fp, rip, fst, A)), None)
        if N is None:
            g = est / 2 / L; tag = "(Kaiser estimate)"
        else:
            g = (N - 1) / 2 / L; tag = ""
        v = "cannot be linear phase" if gd < .95 * g else "linear phase possible"
        out.append(f"{nm:28s} {g:30.2f} {tag:>5s} {gd:9.2f}  {v}")
    print("\n".join(out)); open(__file__.replace(".py", ".out"), "w").write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
