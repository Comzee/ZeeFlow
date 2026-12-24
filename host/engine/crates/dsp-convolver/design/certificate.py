# SPDX-License-Identifier: MIT
"""How far two stages can be from one, for ANY input within full scale, not only for the signals somebody tried.

Both forms are linear, so their difference is a filter of its own: e = (first stage's taps, spread out) * (second stage's)
minus the single stage's taps. An output sample sees one column of e, every L-th value; the worst input has the sign of
each of them, so no input can give more than the largest column sum of |e|. Taps as the Rust code writes them, sums in
80-bit arithmetic. The first filter is a Kaiser-windowed sinc with a -279 dB stopband (448 periods, cut 0.95, beta 30).

usage: certificate.py RESAMPLE_PROGRAM"""
import math
import subprocess
import sys
import tempfile
import numpy as np

L = np.longdouble


def taps(source, output, mode):
    with tempfile.TemporaryDirectory() as d:
        np.zeros(1).tofile(f"{d}/in")
        subprocess.run([sys.argv[1], f"{d}/in", f"{d}/out", "--from", str(source), "--to", str(output), "--periods", "448",
                        "--cut", "0.95", "--beta", "30", "--write-taps", f"{d}/t", *mode], check=True, stderr=subprocess.DEVNULL)
        return [np.fromfile(f"{d}/t{i}.f64").astype(L) for i in range(2 if mode else 1)]


print("source    output   second stage   largest possible difference, inputs within +-1      dB")
for source, output, mode in [(44100, 705600, "--two-stage"), (44100, 11289600, "--two-stage"), (44100, 705600, "--bridged"),
                             (44100, 11289600, "--bridged"), (44100, 48000, "--bridged"), (44100, 768000, "--bridged")]:
    up = output // math.gcd(source, output)
    (single,), (first, second) = taps(source, output, []), taps(source, output, [mode])
    spread = up // 8                                      # ticks of the common grid between the first stage's taps
    pair = np.zeros(len(first) * spread + len(second), dtype=L)
    for r in range(spread):                               # spread(first) * second, one residue at a time
        part = np.convolve(first, second[r::spread])
        pair[r:r + spread * len(part):spread] += part
    # the centres: the first stage's in its middle, the second's likewise; its last tap, a zero, is left out
    middle = (len(first) - 1) // 2 * spread + len(second) // 2
    at = middle - (len(single) - 1) // 2
    pair[at:at + len(single)] -= single
    columns = np.abs(np.pad(pair, (0, -len(pair) % up))).reshape(-1, up).sum(axis=0)
    print(f"{source:6d} {output:9d}   {mode[2:]:12s}   {float(columns.max()):.2e} {20 * np.log10(float(columns.max())):40.1f}")
