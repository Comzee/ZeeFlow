# SPDX-License-Identifier: MIT
"""How far are the pre-echoes of reconstruction filters from anything a listener has been shown to detect?

Two routes by which a filter's echo pair 1 + d cos(2 pi f tau) could be heard, each bounded by a published measurement:
 A. spectral: the echo is heard as coloration (comb filter). Brunner, Maempel, Weinzierl 2007: 3AFC, 36 listeners with audio
    experience, one echo 0.1-15 ms after the direct sound, thresholds re the direct sound (best mean 18.2 dB, best single
    listener 27 dB, snare drum roll).
 B. temporal: the pre-echo is heard as an event before the transient. Feth and O'Malley 1977, fig. 3: 2IFC, three practised
    listeners, a click 1-5 ms BEFORE a click at 45 dB SL; 75 % points read off the figure by eye (about +-1.5 dB).
Plain arithmetic, no numpy.
"""
from math import log10

db = lambda x: 20 * log10(x)
amp = lambda d: 10 ** (d / 20)

print("A. Spectral route: peak ripple (dB) that an echo makes")
print("   echo re direct    one echo (Brunner's case): peak / dip      symmetric pair (linear-phase filter): peak")
for name, e in [("Brunner, mean of 12, piano", -13.2), ("Brunner, mean of 12, snare", -18.2), ("Brunner, best listener, piano", -21.5),
                ("Brunner, best listener, snare", -27.0), ("Dunn 1998, worst filter", -51.0), ("+-0.01 dB equiripple", -66.1),
                ("+-0.005 dB (Purifi's chip)", -73.0), ("225-tap, 0.006 dB p-p", -75.5), ("601-tap Kaiser", -116.0),
                ("32,767-tap Kaiser", -186.0)]:
    g = amp(e)
    print(f"   {name:32s} {e:7.1f}   {db(1+g):+.6f} / {db(1-g):+.6f} dB      {db(1+2*g):+.7f} dB")
best = db(1 + amp(-27.0))
for name, e in [("Dunn worst", -51.0), ("+-0.01 dB", -66.1), ("Purifi's chip", -73.0), ("601-tap Kaiser", -116.0)]:
    print(f"   ripple of {name}: {best/db(1+2*amp(e)):.0f} times smaller than the best listener's threshold ripple ({best:.2f} dB)")

print("\nB. Temporal route: click before a click at 45 dB SL, 75 % correct, dB re the later click (Feth and O'Malley fig. 3)")
feth = {"S2": {1: -12, 1.5: -23, 2: -31, 2.5: -32, 5: -42}, "S3": {1: -14.5, 1.5: -23, 2: -30, 2.5: -33, 5: -34},
        "S5": {1: -11, 1.5: -20, 2: -27, 2.5: -34, 5: -45}}
for t in (1, 1.5, 2, 2.5, 5):
    v = [feth[s][t] for s in feth]
    print(f"   {t:3} ms before: mean {sum(v)/3:6.1f} dB, most sensitive {min(v):6.1f} dB")
print("   (S5 at 5 ms is the converter's limit, not a threshold. A probe 45 dB down is at absolute threshold here.)")
m = sum(feth[s][1] for s in feth) / 3; m15 = sum(feth[s][1.5] for s in feth) / 3
for name, t, e in [("+-0.01 dB equiripple", 1.24, -66.1), ("225-tap", 1.26, -75.5), ("601-tap Kaiser", 0.85, -116.0)]:
    thr = m + (m15 - m) * (max(t, 1) - 1) / 0.5
    print(f"   {name} at {t} ms: {e} dB against a threshold of about {thr:.0f} dB: {thr - e:.0f} dB below it")

print("\nHow loud must the transient be for the echo merely to reach absolute threshold in quiet (no masking at all)?")
for e in (-51, -66, -73, -116, -186):
    print(f"   echo {e} dB: transient at {-e} dB sensation level")
print("Cross-check: Lagadec and Stockham's +-0.5 dB ripple gives echoes of "
      f"{db((amp(0.5)-1)/2):.1f} dB, audible at 40 ms; route B at 5 ms already reaches -34 to -45 dB.")
