#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Can a 44.1 kHz file's top band tell which kind of filter made it?  Simulation with known answers, then a library count (aggregates only).
Usage: python3 band_edge_notch.py sim SRC_CURVES.npz SCRATCH ROOT N_SOURCES SEED
       python3 band_edge_notch.py lib ROOT N_FILES SEED
Idea tested.  Decimation adds the band above fs/2 = 22.05 kHz, mirrored, to the band below:
      P(f) = |H(f)|^2 S(f) + |H(fs-f)|^2 S(fs-f).
A converter that folds nothing must have |H| = 0 at 22.05 kHz, so its files have a NOTCH at Nyquist, however narrow; a converter whose edge
straddles Nyquist (half-band ADC, Saracon, RX default, Pro Tools) leaves P(fs/2) = 2|H(fs/2)|^2 S, no notch.
Feature D = level in 21.0-21.8 kHz, extrapolated to Nyquist with the file's own slope, minus the level in the last 12 Hz (22.038-22.05 kHz).
Decision: D >= 20 dB: "notch"; D < 20 dB and the last 12 Hz more than 6 dB above the word length's dither: "no notch"; else "cannot tell".
sim: real recordings at 88.2 kHz and above (genuine content above 24 kHz required) x converter responses (ADC models by Remez as in
     adc_filter_aliasing.py; mastering converters from the curves digitised by digitise_src_plots.py) x {16-bit TPDF dither, 24-bit}.  P(f) is
     computed from the measured source spectrum by the formula above; one recording is also really decimated as a check, and really clipped
     after conversion (a louder master) to see what later processing does.
     Also the older question: from the residual against a trend line (spectral-forensics.md section 5), which filter?  Linear discriminant,
     always tested on a recording that was left out of the training.
lib: the same decision on 44.1 kHz files of a local library.
Computed here."""
import os
import subprocess
import sys
import time
import numpy as np
from scipy import signal

FS = 44100.0; NF = 65536
F = np.arange(NF // 2 + 1) * FS / NF
FL16 = 10 * np.log10((2.0 ** -15) ** 2 / 4 / (FS / 2)); FL24 = FL16 - 48.16     # flat TPDF, one-sided density re 1.0^2 per Hz


def load(path, sr, dur, length=60.0, ch=1):
    ss = max(0.0, dur / 2 - length / 2)
    r = subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-ss", f"{ss:.2f}", "-t", f"{length}", "-i", path, "-map", "0:a:0",
                        "-f", "f32le", "-acodec", "pcm_f32le", "-"], capture_output=True, timeout=300).stdout
    x = np.frombuffer(r[:len(r) // 8 * 8], np.float32).reshape(-1, 2)
    return x[:, 0].astype(float)


def probe(p):
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries", "stream=sample_rate,bits_per_raw_sample,channels:format=duration",
                        "-of", "default=nw=1", p], capture_output=True, text=True, timeout=60).stdout
    d = dict(l.split("=", 1) for l in r.splitlines() if "=" in l)
    return int(d.get("sample_rate", 0)), int(d.get("bits_per_raw_sample", "0") or 0), int(d.get("channels", 0)), float(d.get("duration", 0) or 0)


def psd(x, sr):
    n = int(round(sr * NF / FS)); n += n % 2
    f, P = signal.welch(x, sr, nperseg=n, noverlap=n // 2, window="blackmanharris", detrend=False)
    return f, P


def feature(P, bits):
    """P on grid F (one-sided density, Nyquist bin doubled back). returns D, level of last 12 Hz above the flat dither of the word length"""
    L = lambda a, b: 10 * np.log10(P[(F >= a) & (F < b)].mean() + 1e-40)
    c = np.arange(21000, 21800, 100.0); y = np.array([L(a, a + 100) for a in c])
    k = np.polyfit(c + 50, y, 1); k[0] = min(max(k[0], -0.02), 0.0)            # slope between 0 and -20 dB per kHz
    base = y.mean() + k[0] * (22044 - (c + 50).mean())
    last = L(22038, 22049.6)
    return base - last, last - (FL16 if bits == 16 else FL24)


def decide(P, bits):
    D, a = feature(P, bits)
    return "notch" if D >= 20 else ("no notch" if a > 6 else "cannot tell")


def remez(pb, sb, att):
    ds = 10 ** (-att / 20); dp = ds if abs(pb + sb - 1) < 1e-9 else 10 ** (0.005 / 20) - 1
    for n in range(31, 401, 2):
        try: h = signal.remez(n, [0, pb / 2, sb / 2, 0.5], [1, 0], weight=[1 / dp, 1 / ds], fs=1.0, maxiter=200)
        except Exception: continue
        w, H = signal.freqz(h, worN=1 << 14, fs=1.0)
        if np.abs(H[w >= sb / 2]).max() <= ds * 1.05 and np.abs(np.abs(H[w <= pb / 2]) - 1).max() <= dp * 1.5: return h
    return h


def curves(npz):
    """|H|^2 on 0-44.1 kHz for every converter: (class, function of Hz)"""
    out = {}
    for name, a in (("ADC half-band 0.4535/0.5465", (0.4535, 0.5465, 100)), ("ADC Cirrus 0.47/0.58", (0.47, 0.58, 95)), ("ADC AKM 0.458/0.581", (22 / 48, 27.9 / 48, 85))):
        w, H = signal.freqz(remez(*a), worN=1 << 15, fs=88200.0); out[name] = ("folds", w, np.abs(H) ** 2)
    Z = np.load(npz)
    for name, key, cl in (("Saracon", "saracon18", "folds"), ("RX 12 default", "rx12def", "folds"), ("Pro Tools", "protools", "folds"), ("Pyramix default", "pyramix", "folds"),
                          ("FinalCD gentle", "finalcd1", "folds"), ("FFmpeg default", "ffdefault", "folds"), ("Live 12", "live", "folds"),
                          ("WaveLab best", "wavelab", "clean"), ("r8brain Pro 99 %", "r8pro", "clean"), ("FinalCD sharp", "finalcd0", "clean"),
                          ("libsoxr HQ", "soxrhq", "empty"), ("Logic", "logic", "empty")):
        f, L = Z[key]; f = f * 1e3
        L = L - np.median(L[f < 20000]) if key not in ("ffdefault", "finalcd1") else L
        g = np.arange(0, 44101, 2.0); y = np.interp(g, f, L, left=0.0 if key not in ("ffdefault", "finalcd1") else L[0], right=L[-1])
        i = g > f[-1]; s = min((L[-1] - L[-40]) / (f[-1] - f[-40]), 0) if L[-1] > -95 else 0
        y[i] = np.maximum(L[-1] + s * (g[i] - f[-1]), -120); y[g > f[L > -97][-1]] = np.minimum(y[g > f[L > -97][-1]], -110) if L[-1] < -95 or L.min() < -97 else y[g > f[L > -97][-1]]
        out[name] = (cl, g, 10 ** (y / 10))
    return out


def fold(S, f, P2):
    """density at 44.1 kHz from source density S on grid f and power response P2 = (w, |H|^2)"""
    s = lambda q: np.interp(q, f, S); h = lambda q: np.interp(q, P2[0], P2[1])
    return s(F) * h(F) + s(FS - F) * h(FS - F)


if sys.argv[1] == "sim":
    npz, SCR, ROOT, NS, SEED = sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5]), int(sys.argv[6])
    C = curves(npz)
    files = []
    for d, _, fs in os.walk(ROOT): files += [os.path.join(d, x) for x in fs if x.lower().endswith(".flac")]
    files.sort(); np.random.default_rng(SEED).shuffle(files)
    src = []; per = {}; t0 = time.time(); keep = None
    for p in files:
        if len(src) >= NS or time.time() - t0 > 600: break
        d = os.path.dirname(p)
        if per.get(d, 0) >= 3: continue
        try: sr, b, ch, dur = probe(p)
        except Exception: continue
        if sr < 88200 or ch != 2 or dur < 70: continue
        per[d] = per.get(d, 0) + 1
        x = load(p, sr, dur); f, P = psd(x, sr); del x
        L = lambda a, c: 10 * np.log10(np.median(P[(f >= a) & (f < c)]) + 1e-40)
        if L(20400, 21400) - L(22600, 23600) > 15 or L(22400, 23200) - L(24800, 25600) > 15 or L(25000, 30000) < -165: continue   # not genuine
        src.append((f[f < 44200], P[f < 44200])); keep = p if dur > 130 else keep
    print(f"{len(src)} genuine high-rate recordings from {len(per)} folders; flat 16-bit dither at {FL16:.1f} dBFS/Hz")
    lev = [10 * np.log10(P[(f > 21900) & (f < 22200)].mean()) for f, P in src]
    print("source density at 21.9-22.2 kHz above 16-bit dither, dB, percentiles 5/25/50/75/95:", " ".join(f"{v - FL16:.0f}" for v in np.percentile(lev, [5, 25, 50, 75, 95])))
    print("\nA. Nyquist-notch decision, share of recordings (notch / no notch / cannot tell)")
    print(f"   {'converter':30s} {'truth':6s} | 16-bit TPDF         | 24-bit              | D at 24 bits: 5 / 50 / 95 %")
    tot = {}
    for name, (cl, w, h2) in C.items():
        row = []
        for bits, fl in ((16, FL16), (24, FL24)):
            dec = [decide(fold(P, f, (w, h2)) + 10 ** (fl / 10), bits) for f, P in src]
            q = [np.mean([d == k for d in dec]) for k in ("notch", "no notch", "cannot tell")]; row.append(q)
            t = tot.setdefault((cl, bits), []); t += dec
        D = [feature(fold(P, f, (w, h2)) + 10 ** (FL24 / 10), 24)[0] for f, P in src]
        print(f"   {name:30s} {cl:6s} | " + " | ".join(" / ".join(f"{100*v:4.0f}%" for v in q) for q in row) + " | " + " / ".join(f"{v:5.1f}" for v in np.percentile(D, [5, 50, 95])))
    for bits in (16, 24):
        a, b = np.array(tot[("folds", bits)]), np.array(tot[("clean", bits)])
        print(f"   {bits} bits: folding converter called 'notch' (false clean) {100*np.mean(a=='notch'):.1f} %; clean converter called 'no notch' (false fold) {100*np.mean(b=='no notch'):.1f} %; "
              f"undecided: folding {100*np.mean(a=='cannot tell'):.1f} %, clean {100*np.mean(b=='cannot tell'):.1f} %")
    # B: which filter? residual against a line fitted over 12-18 kHz, leave one recording out
    pts = [19000, 20000, 20500, 21000, 21500, 21800, 21950, 22040]
    def resid(P):
        c = np.arange(12000, 18000, 200.0); y = np.array([10 * np.log10(P[(F >= a) & (F < a + 200)].mean()) for a in c]); k = np.polyfit(np.log(c + 100), y, 1)
        return [10 * np.log10(P[(F >= q - (100 if q < 21900 else 8)) & (F < q + (100 if q < 21900 else 8))].mean()) - np.polyval(k, np.log(q)) for q in pts]
    names = list(C); X = np.array([[resid(fold(P, f, C[n][1:]) + 10 ** (FL24 / 10)) for f, P in src] for n in names])       # filter x source x feature
    def lda(sets):
        """sets: list of lists of filter indices (classes); returns leave-one-recording-out confusion"""
        m = np.zeros((len(sets), len(sets)))
        for s in range(X.shape[1]):
            tr = [np.concatenate([np.delete(X[i], s, 0) for i in c]) for c in sets]
            mu = [t.mean(0) for t in tr]; W = sum((t - u).T @ (t - u) for t, u in zip(tr, mu)) / sum(len(t) for t in tr) + 0.5 * np.eye(X.shape[2]); Wi = np.linalg.inv(W)
            for a, c in enumerate(sets):
                for i in c:
                    sc = [-(X[i, s] - u) @ Wi @ (X[i, s] - u) for u in mu]; m[a, int(np.argmax(sc))] += 1
        return m
    ix = lambda *n: [names.index(k) for k in n]
    print("\nB. Which filter? Linear discriminant on eight residuals (19-22.04 kHz), 24 bits, each recording tested by a rule trained on the others")
    for title, a, b in (("half-band ADC vs Cirrus ADC", ix("ADC half-band 0.4535/0.5465"), ix("ADC Cirrus 0.47/0.58")),
                        ("half-band ADC vs Saracon", ix("ADC half-band 0.4535/0.5465"), ix("Saracon")),
                        ("half-band ADC vs RX default", ix("ADC half-band 0.4535/0.5465"), ix("RX 12 default")),
                        ("any ADC vs mastering SRC with -6 dB edge", ix("ADC half-band 0.4535/0.5465", "ADC Cirrus 0.47/0.58", "ADC AKM 0.458/0.581"), ix("Saracon", "RX 12 default", "Pro Tools")),
                        ("folding vs clean and full", [i for i, n in enumerate(names) if C[n][0] == "folds"], [i for i, n in enumerate(names) if C[n][0] == "clean"]),
                        ("empty vs all others", [i for i, n in enumerate(names) if C[n][0] == "empty"], [i for i, n in enumerate(names) if C[n][0] != "empty"])):
        m = lda([a, b]); print(f"   {title:44s}: first class missed {100*m[0,1]/m[0].sum():5.1f} %, second class missed {100*m[1,0]/m[1].sum():5.1f} %   (coin toss: 50 %)")
    # C: time-domain check and later processing, one of the recordings
    if keep:
        p = keep; sr, b, ch, dur = probe(p); w88, o = SCR + "/n88.f32", SCR + "/n44.f32"
        subprocess.run(["sox", "-D", p, "-e", "floating-point", "-b", "32", "-t", "f32", w88, "remix", "1", "trim", "60", "60", "rate", "-v", "-b", "99.7", "88200"], check=True, capture_output=True)
        x = np.fromfile(w88, np.float32).astype(float); f, P = psd(x, 88200)
        print("\nC. Real decimation of one recording (88.2 -> 44.1 kHz), and the same file clipped afterwards: D and decision at 24 bits")
        for name in ("ADC half-band 0.4535/0.5465", "Saracon", "Pyramix default", "WaveLab best", "FinalCD sharp"):
            cl, w, h2 = C[name]; g = np.linspace(0, 1, 16385); h = signal.firwin2(8191, g, np.sqrt(np.interp(g * 44100, w, h2)), window=("kaiser", 9))
            y = signal.fftconvolve(x, h, "same")[::2]; pf = feature(fold(P, f, (w, h2)) + 10 ** (FL24 / 10), 24)[0]; line = f"   {name:30s} formula D {pf:5.1f}; decimated D "
            for over in (0, 6, 12):
                z = y if not over else np.clip(y / np.abs(y).max() * 10 ** (over / 20), -1, 1); _, Q = psd(z, FS); d, a = feature(Q + 10 ** (FL24 / 10), 24)
                line += f"{d:5.1f} ({decide(Q + 10 ** (FL24 / 10), 24)}){' ; clipped by %d dB ' % {0: 6, 6: 12}[over] if over < 12 else ''}"
            print(line)
        os.remove(w88)
else:
    ROOT, NFL, SEED = sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    files = []
    for d, _, fs in os.walk(ROOT): files += [os.path.join(d, x) for x in fs if x.lower().endswith(".flac")]
    files.sort(); np.random.default_rng(SEED).shuffle(files); per = {}; R = []; t0 = time.time()
    for p in files:
        if len(R) >= NFL or time.time() - t0 > 900: break
        d = os.path.dirname(p)
        if per.get(d, 0) >= 3: continue
        try: sr, b, ch, dur = probe(p)
        except Exception: continue
        if sr != 44100 or ch != 2 or dur < 70: continue
        per[d] = per.get(d, 0) + 1
        x = load(p, sr, dur); _, P = psd(x, sr); D, a = feature(P, b)
        c = np.arange(12000, 18000, 200.0); y = np.array([10 * np.log10(P[(F >= q) & (F < q + 200)].mean() + 1e-40) for q in c])
        ref = np.polyval(np.polyfit(np.log(c + 100), y, 1), np.log(21500))        # the 12-18 kHz trend continued to 21.5 kHz
        L215 = 10 * np.log10(P[(F > 21400) & (F < 21600)].mean() + 1e-40); full = 10 * np.log10(P[(F > 21000) & (F < 21800)].mean() + 1e-40)
        R.append((D, a, L215 - ref, full - (FL16 if b == 16 else FL24), np.mean(np.abs(x) > 0.985 * np.abs(x).max())))
    R = np.array(R); n = len(R)
    def wil(k): z = 1.96; q = k / n; c = (q + z*z/2/n) / (1 + z*z/n); h = z * np.sqrt(q*(1-q)/n + z*z/4/n/n) / (1 + z*z/n); return f"{k:4d} = {100*q:3.0f} % ({100*(c-h):.0f}-{100*(c+h):.0f})"
    empty = R[:, 2] < -30; low = ~empty & (R[:, 3] < 6); empty_or_low = empty | low
    notch = ~empty_or_low & (R[:, 0] >= 20); no = ~empty_or_low & ~notch & (R[:, 1] > 6); cant = ~empty_or_low & ~notch & ~no
    print(f"{n} files at 44.1 kHz from {len(per)} folders of one library (seed {SEED}); shares with 95 % Wilson intervals")
    print("   top band empty (21.5 kHz more than 30 dB below the 12-18 kHz trend line):                         ", wil(int(empty.sum())))
    print("   not empty by that rule, but 21.0-21.8 kHz within 6 dB of the word length's dither:                ", wil(int(low.sum())))
    print("   occupied, notch at Nyquist (a filter that folds nothing, nothing added later):                    ", wil(int(notch.sum())))
    print("   occupied, no notch (folded, or content made at 44.1 kHz after the last filter):                   ", wil(int(no.sum())))
    print("   occupied, last 12 Hz within 6 dB of dither, cannot tell:                                          ", wil(int(cant.sum())))
    print("   D of the occupied files, percentiles 5/25/50/75/95:", " ".join(f"{v:.1f}" for v in np.percentile(R[~empty_or_low, 0], [5, 25, 50, 75, 95])))
    print("   near misses, D between 12 and 20 dB:", int((~empty_or_low & (R[:, 0] >= 12) & (R[:, 0] < 20)).sum()))
