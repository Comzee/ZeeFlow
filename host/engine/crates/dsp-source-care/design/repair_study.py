# SPDX-License-Identifier: MIT
"""What the edge repair takes away, what it costs, and what no repair can do.

usage: repair_study.py files KIND[,KIND..]   |   repair_study.py bound
files: per source and converter: incidents, share of samples changed, energy above 21.2 kHz during incidents (dB re before),
       ringing above 21.2 kHz in the 8 to 1 ms before a sound starts (dB re before), all that is taken away (dB re the
       whole track), and the distance to an ideal file (a steep converter that folds nothing) before and after, over
       18-22.05 kHz, dB re that band of the ideal file (not for minimum phase: the delay differs, not the content).
bound: the best linear correction if the converter were known exactly (Wiener), against doing nothing.
"""
import sys
import numpy as np
from scipy import signal
import corpus as c
import run

FS = 44100


def files(kinds):
    hp212 = signal.firwin(801, 21300, window=("kaiser", 12), fs=FS, pass_zero=False)
    hp18 = signal.firwin(801, 18000, window=("kaiser", 12), fs=FS, pass_zero=False)
    f = lambda h, x: signal.oaconvolve(x, h, mode="same")
    print(f"{'source':12s}{'converter':20s}{'incidents':>10s}{'changed':>9s}{'>21.2k':>8s}{'pre-ring':>9s}{'removed':>9s}{'to ideal: before':>18s}{'after':>7s}")
    for kind in kinds:
        ideal = c.cached_44k1(kind, 1, "sharp_full_src")
        for name in ("halfband_adc", "early_stop58_adc", "minphase_adc", "sharp_full_src", "empty_top_src", "nonaliasing_adc"):
            x = c.cached_44k1(kind, 1, name)
            y = run.through(["repair"], x, FS, (FS / 2,))       # forced; left to itself the program asks the scan first
            offered = run.scan({"a": x}, FS)["a"]["folded_edge_hz"] is not None
            ev = run.incidents(x, FS)
            if len(ev) == 0:
                print(f"{kind:12s}{name:20s}{0:10d}   {'identical' if np.array_equal(x, y) else 'CHANGED'}")
                continue
            onset = (ev[:, 0] * FS).astype(int)
            on = onset[(onset > 3000) & (onset < len(x) - 3000)]
            during = np.unique(np.concatenate([np.arange(o - 200, o + 400) for o in on]))
            # refine the onset with the wide-band signal: first sample over a tenth of the local peak above 5 kHz
            wide = np.abs(f(signal.firwin(255, 5000, fs=FS, pass_zero=False), x))
            pre = []
            for o in on:
                w = wide[o - 400: o + 400]
                k = o - 400 + np.argmax(w > 0.1 * w.max())
                pre.append(np.arange(k - 353, k - 44))
            pre = np.unique(np.concatenate(pre))
            e = lambda q, i: np.sum(q[i] ** 2)
            a, b = f(hp212, x), f(hp212, y)
            i18, x18, y18 = f(hp18, ideal), f(hp18, x), f(hp18, y)
            d = lambda q: 10 * np.log10(np.sum((q - i18)[2000:-2000] ** 2) / np.sum(i18[2000:-2000] ** 2) + 1e-20)
            print(f"{kind:12s}{name:20s}{len(ev):10d}{100 * np.mean(x != y):8.1f}%{10 * np.log10(e(b, during) / e(a, during)):8.1f}{10 * np.log10(e(b, pre) / e(a, pre)):9.1f}{10 * np.log10(np.sum((x - y) ** 2) / np.sum(x ** 2)):9.1f}" + ("                        -" if "minphase" in name else f"{d(x18):18.1f}{d(y18):7.1f}") + ("   offered by the scan" if offered else "   NOT offered"), flush=True)


def bound(_):
    f = np.linspace(19000, 22049, 2000)
    print("mean square error in 19-22.05 kHz against the unfolded signal, dB re that signal; spectrum falling 12 dB/oct")
    for name in ("halfband_adc", "early_stop58_adc", "slow_adc"):
        h = c.converters()[name]
        H = lambda q: np.abs(signal.freqz(h, worN=2 * np.pi * q / 88200)[1])
        s, sa = f ** -4.0, (44100 - f) ** -4.0
        true, folded = H(f), H(44100 - f)
        nothing = np.sum((1 - true) ** 2 * s + folded ** 2 * sa) / np.sum(s)
        w = true * s / (true ** 2 * s + folded ** 2 * sa)
        best = np.sum((1 - w * true) ** 2 * s + (w * folded) ** 2 * sa) / np.sum(s)
        print(f"{name:20s} as it is {10 * np.log10(nothing):6.1f}   best possible linear correction {10 * np.log10(best):6.1f}   band removed   0.0")


if __name__ == "__main__":
    globals()[sys.argv[1]](sys.argv[2].split(",") if len(sys.argv) > 2 else None)
