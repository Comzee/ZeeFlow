# SPDX-License-Identifier: MIT
"""Checks the tables the Rust code builds: against the formulas in 64-bit-mantissa arithmetic, and their response in the image bands.

Every figure is computed from the taps as stored (f64), with the sums in long double.  A tone at f in the music gives lines at
k*Fi - f and k*Fi + f; 'worst line' is the largest of them over all f up to half the source rate, relative to the tone itself;
'all lines' is the power of all of them together, for the worst f.

usage: check_tables.py ROUTES_PROGRAM [0 or 1, for every other source]   (cargo build --release --example routes)"""
import numpy as np, subprocess, sys
L = np.longdouble
PI = L('3.14159265358979323846264338327950288')
BIN = sys.argv[1]                                          # the built example `routes`

def load(src, frm, dsd):
    out = subprocess.run([BIN, "--taps", str(src), str(frm), str(dsd)], capture_output=True, text=True, check=True).stdout.splitlines()
    vec = lambda s: np.array([float(v) for v in s[s.index("[")+1:-1].split(",") if v.strip()], dtype=np.float64)
    steps = []
    for l in out[1:]:
        _, u, d, _ = l.split(" ", 3); steps.append((int(u), int(d), vec(l)))
    return vec(out[0]), steps

def exact(up, order, band):
    """The comb by its definition: order running sums, each turned by its own zero offset, convolved. Complex, no pairing trick."""
    t = np.ones(1, dtype=np.clongdouble)
    n = np.arange(up, dtype=L) - L(up - 1) / 2
    for j in range(1, order + 1):
        w = L(band) * np.cos((2*j-1) * PI / (2*order)) if 2*j != order + 1 else L(0)
        ang = 2 * PI * w * n / up
        t = np.convolve(t, np.cos(ang) + 1j * np.sin(ang)); t /= up ** 0.5
    t = t.real
    return t * up / t.sum()

def response(taps, f, up):
    """Zero-phase gain at f (cycles per input sample, array) of taps at `up` per input sample; DC gain sum/up."""
    c = L(len(taps) - 1) / 2
    n = np.arange(len(taps), dtype=L) - c
    h = taps.astype(L)
    half = len(taps) // 2
    res = np.empty(f.shape, dtype=L)
    for i, v in enumerate(f.ravel()):
        res.ravel()[i] = np.dot(h, np.cos(2 * PI * (v / up) * n)) / up
    return res

db = lambda x: 20 * np.log10(np.maximum(np.abs(np.asarray(x, dtype=float)), 1e-300))
SOURCES = (44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000)
half = int(sys.argv[2]) if len(sys.argv) > 2 else None      # 0 or 1: every other source, so that two processes share the work
designs = 0
print("source from     DSD        order  tap error  worst line  all lines  ripple dB   largest gain outside the music")
worst_all = -999; ripple_all = 0; tap_all = 0
for src in SOURCES if half is None else SOURCES[half::2]:
    frm = src * 4
    while frm < 705600: frm *= 2
    for base in (2822400, 3072000):
        for k in range(6):
            dsd = base << k
            if dsd == frm: continue
            flat, steps = load(src, frm, dsd)
            band = L(src) / 2 / frm
            grid = band * np.cos(np.linspace(0, float(PI) / 2, 25)).astype(L); grid[-1] = 0     # denser at the edge, and DC
            pass_ = response(flat, grid, 1)
            rate = L(frm); power = np.zeros(grid.shape, dtype=L); worst = L(0); chain = []; terr = 0
            for up, down, taps in steps:
                order = -(-len(taps) // up); order = (len(taps) - 1) // (up - 1)
                b = L(src) / 2 / rate
                ref = exact(up, order, b)
                terr = max(terr, float(np.max(np.abs(ref - taps.astype(L))) / np.max(ref)))
                chain.append((up, taps, rate)); rate = rate * up / down
            own = pass_.copy()
            for up, taps, r in chain: own = own * response(taps, grid * frm / r, up)
            for i, (up, taps, r) in enumerate(chain):
                ks = list(range(1, up // 2 + 1))
                if len(ks) > 40: ks = ks[:12] + ks[12:-6:max(1, len(ks) // 20)] + ks[-6:]
                f = grid * frm / r
                other = own / response(taps, f, up)
                for kk in ks:
                    for s in (-1, 1):
                        g = np.abs(response(taps, kk + s * f, up) * other / own)
                        worst = max(worst, g.max()); power += g * g
            out = np.linspace(float(band), 0.5, 60).astype(L)
            total = response(flat, out, 1)
            for up, taps, r in chain: total = total * response(taps, out * frm / r, up)
            rip = float(20 / np.log(10) * np.max(np.abs(own - 1)))
            orders = "+".join(str((len(t) - 1) // (u - 1)) for u, _, t in steps)
            print(f"{src:6d} {frm:8d} {dsd:9d}  {orders:6s} {terr:9.1e}  {db(worst):9.1f}  {10*np.log10(float(power.max())):9.1f}   {rip:8.1e}   {float(np.max(np.abs(total[1:]))):.5f}")
            worst_all = max(worst_all, float(db(worst))); ripple_all = max(ripple_all, rip); tap_all = max(tap_all, terr); designs += 1
print(f"\nworst of these {designs}: line {worst_all:.1f} dB, ripple {ripple_all:.1e} dB, tap error {tap_all:.1e} of the largest tap")
