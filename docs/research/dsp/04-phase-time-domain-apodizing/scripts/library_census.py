# SPDX-License-Identifier: MIT
"""Experiment A: what real 44.1k files hold between 19 kHz and Nyquist.  Read-only survey of a local music library.
Usage: python3 library_census.py ROOT N_TRACKS SEED      (writes library_census.out: aggregates only, no names)
Per track (random sample, at most 3 per folder, FLAC, 44.1 kHz): 90 s from the middle (whole track if shorter), decoded by ffmpeg.
Measured per track:
 - long-term power spectrum of the left channel, 4096-point 4-term Blackman-Harris blocks (-92 dB leakage), 50 % overlap, 10.8 Hz bins;
 - level at 1 kHz (800-1250 Hz), 19-20, 20-21, 21.0-21.05 and 21.95-22.05 kHz as a spectral DENSITY relative to 1 kHz's;
 - 'edge' = lowest frequency above 14 kHz where the 100 Hz density falls 20 dB below its value 1 kHz lower;
 - floor test: density at 21.95-22.05 kHz against flat TPDF dither at the file's word length;
 - peak-hold: the largest single-block density at 21.0-21.06 kHz re the largest single-block density at 1 kHz;
 - topic 12's classes (spectral-forensics.md section 6): edge = highest 100 Hz band within 40 dB of the 12-15 kHz level; cliff = level 500 Hz
   below the edge minus level 500 Hz above it;
"""
import os, subprocess, sys, time
import numpy as np
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)
FS = 44100


def bh4(n):
    a = 2 * np.pi * np.arange(n) / n
    return 0.35875 - 0.48829 * np.cos(a) + 0.14128 * np.cos(2 * a) - 0.01168 * np.cos(3 * a)


def probe(path):
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
                        "stream=sample_rate,bits_per_raw_sample,channels:format=duration", "-of", "default=nw=1", path],
                       capture_output=True, text=True, timeout=60).stdout
    d = dict(l.split("=", 1) for l in r.splitlines() if "=" in l)
    return int(d.get("sample_rate", 0)), int(d.get("bits_per_raw_sample", 0) or 0) if d.get("bits_per_raw_sample", "0").isdigit() else 0, int(d.get("channels", 0)), float(d.get("duration", 0) or 0)


def load(path, dur):
    ss = max(0.0, dur / 2 - 45)
    r = subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-ss", f"{ss:.2f}", "-t", "90", "-i", path, "-map", "0:a:0", "-ac", "2",
                        "-f", "f32le", "-acodec", "pcm_f32le", "-"], capture_output=True, timeout=120).stdout
    return np.frombuffer(r, dtype=np.float32).reshape(-1, 2).astype(float)


def spec(x, n=4096):
    w = bh4(n); hop = n // 2; m = (len(x) - n) // hop + 1
    S = np.zeros(n // 2 + 1); hold = np.zeros(n // 2 + 1)
    for i in range(0, m, 256):
        k = min(256, m - i)
        X = np.abs(np.fft.rfft(x[(np.arange(i, i + k) * hop)[:, None] + np.arange(n)] * w, axis=1)) ** 2
        S += X.sum(0); hold = np.maximum(hold, X.max(0))
    c = 2 / (FS * (w ** 2).sum())
    return S / m * c, hold * c                    # one-sided density, full scale^2 per Hz


def main(root, n, seed):
    files = []
    for d, _, fs in os.walk(root):
        files += [os.path.join(d, f) for f in fs if f.lower().endswith(".flac")]
    files.sort(); rng = np.random.default_rng(seed); rng.shuffle(files)
    f = np.arange(2049) * FS / 4096
    band = lambda S, a, b: 10 * np.log10(S[(f >= a) & (f < b)].mean() + 1e-40)
    rows = []; per = {}; seen = skipped = 0; t0 = time.time()
    for p in files:
        if len(rows) >= n or time.time() - t0 > 900: break
        d = os.path.dirname(p)
        if per.get(d, 0) >= 3: continue
        try:
            sr, bits, ch, dur = probe(p); seen += 1
            if sr != 44100 or dur < 45 or ch not in (1, 2): skipped += 1; continue
            x = load(p, dur)
        except Exception:
            skipped += 1; continue
        if len(x) < 40 * FS or np.abs(x).max() < 1e-3: skipped += 1; continue
        per[d] = per.get(d, 0) + 1
        S, H = spec(x[:, 0])
        g = np.array([band(S, a, a + 100) for a in range(13000, 22000, 100)])
        fr = np.arange(13000, 22000, 100)
        e = [fr[i] for i in range(10, len(g)) if g[i] < g[i - 10] - 20]
        ref = band(S, 800, 1250)
        gg = np.array([band(S, a, a + 100) for a in range(12000, 22000, 100)]); r12 = 10 * np.log10(np.mean(10 ** (gg[:30] / 10)))
        ab = np.nonzero(gg > r12 - 40)[0]; k12 = ab[-1]; e12 = 12000 + 100 * k12 + 50
        cliff = gg[max(k12 - 5, 0)] - gg[min(k12 + 5, 99)]
        dither = 10 * np.log10(2 * (2.0 ** (1 - (bits or 16))) ** 2 / 4 / FS)       # TPDF + quantisation: 3 LSB^2/12, one-sided
        rows.append([ref, band(S, 19000, 20000), band(S, 20000, 21000), band(S, 21000, 21060), band(S, 21950, 22050), e[0] if e else np.nan,
                     band(H, 21000, 21060), band(H, 800, 1250), dither, bits, np.abs(x).max(), 10 * np.log10(H.max() + 1e-40),
                     g[-1], band(S, 16000, 17000), e12, cliff, band(S, 21450, 21550) - r12])
    R = np.array(rows, float)
    np.save("census.npy", R)
    ref, a19, a20, a21, a22, edge, h21, h1, dith, bits, peak = R.T[:11]
    P("# library_census.py output (computed here from a local library; aggregates only)")
    P(f"{len(files)} FLAC files; {seen} probed, {skipped} skipped (other rate, too short); {len(R)} tracks analysed from {len(per)} folders; word length 16 bits: {(bits==16).sum()}, 24 bits: {(bits==24).sum()}")
    q = lambda v: "  ".join(f"{np.nanpercentile(v, p):7.1f}" for p in (5, 25, 50, 75, 95))
    P("\n## Long-term spectral density, dB re the track's own density at 1 kHz: percentiles 5 / 25 / 50 / 75 / 95")
    for nm, v in (("16-17 kHz", R[:, 13]), ("19-20 kHz", a19), ("20-21 kHz", a20), ("21.0-21.06 kHz (a 21 kHz edge)", a21), ("21.95-22.05 kHz", a22)):
        P(f"  {nm:34s} {q(v - ref)}")
    P("\n## Absolute density, dBFS per Hz; and above flat dither of the file's own word length")
    P(f"  21.0-21.06 kHz                     {q(a21)}")
    P(f"  21.95-22.05 kHz                    {q(a22)}")
    P(f"  21.95-22.05 kHz above dither       {q(a22 - dith)}")
    P(f"  21.0-21.06 kHz above dither        {q(a21 - dith)}")
    P("\n## Band edge: lowest frequency at which the density is 20 dB below its value 1 kHz lower")
    for lo, hi in ((14000, 16500), (16500, 19000), (19000, 20000), (20000, 20500), (20500, 21000), (21000, 21500), (21500, 22050)):
        P(f"  {lo/1e3:5.1f}-{hi/1e3:5.2f} kHz: {100*np.mean((edge>=lo)&(edge<hi)):5.1f} % of tracks")
    P(f"  no such edge below 22.0 kHz: {100*np.mean(np.isnan(edge)):5.1f} %")
    P("\n## Share of tracks whose level at 21.95-22.05 kHz is more than 10 dB above dither / within 10 dB / and the same at 21.0-21.06 kHz")
    P(f"  Nyquist: {100*np.mean(a22-dith>10):.0f} % / {100*np.mean(a22-dith<=10):.0f} %;  21.0 kHz: {100*np.mean(a21-dith>10):.0f} % / {100*np.mean(a21-dith<=10):.0f} %")
    e12, cliff, r215 = R[:, 14], R[:, 15], R[:, 16]
    lossy = (e12 <= 20500) & (cliff > 40); src = (~lossy) & (e12 < 21500) & (r215 < -30); occ = e12 >= 21900
    P("\n## Topic 12's classes")
    P(f"  edge <= 20.5k with a cliff over 40 dB: {100*lossy.mean():.0f} %; edge below 21.5k and under -30 dB at 21.5k: {100*src.mean():.0f} %; occupied to 21.9k or more: {100*occ.mean():.0f} %; other: {100*(~(lossy|src|occ)).mean():.0f} %")
    P(f"  edge frequency: {q(e12)}")
    P("\n## Loudest single 93 ms block at 21.0-21.06 kHz re the loudest block at 1 kHz (transients drive the edge): percentiles")
    P(f"  {q(h21 - h1)}")
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]), int(sys.argv[3]))
