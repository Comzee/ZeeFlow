#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Second part of experiment X1 and a false-positive test of the MQA marker, on a local music library (read-only; aggregates only, no names).
Usage: python3 library_payload_scan.py ROOT N_FILES SEED [PARTS] [CAP]
Random FLAC files, at most CAP (3) per folder, whole tracks. Per file:
 1. MQA. b[n] = (bit p of L[n]) xor (bit p of R[n]) for each of the 24 bit positions of the 24-bit word (p = 0 is the least significant).
    The datasync packet starts with 40 bits, sent least significant bit first: packet type 5 (4 bits), then the 36-bit magic 0x11319207d, i.e.
    the integer 0x11319207d5 [rullgard-mqa, mqascan.c]. Counted: matches of its first 24 bits and first 32 bits (to test whether real music
    behaves like coin tosses: expected n/2^24 and n/2^32), of all 40, and of all 40 plus plausible header fields (rate codes valid, src_rate = the
    file's own rate, orig_rate >= src_rate in the same family, 1 to 8 data items).
 2. HDCD, for 16-bit 44.1 kHz files: FFmpeg's hdcd filter reports whether packets with a valid code were found, and which features.
 3. Tags that name MQA, HDCD or pre-emphasis.
 4. For files at 88.2 kHz and above: the step in the long-term spectrum across 22.05 kHz and across 24 kHz (fake hi-res leaves a cliff).
Computed here."""
import os
import re
import subprocess
import sys
import time
import numpy as np

ROOT, NF, SEED = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
PARTS = sys.argv[4] if len(sys.argv) > 4 else "mqa,hdcd,hires"
CAP = int(sys.argv[5]) if len(sys.argv) > 5 else 3
W40 = 0x11319207D5
PB = np.array([(W40 >> (8 * i)) & 255 for i in range(5)], np.uint8)
RC = {44100: 0, 88200: 1, 176400: 2, 352800: 3, 48000: 8, 96000: 9, 192000: 10, 384000: 11}


def probe(p):
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
                        "stream=sample_rate,bits_per_raw_sample,channels:format=duration:format_tags", "-of", "default=nw=1", p],
                       capture_output=True, text=True, timeout=60, errors="replace").stdout
    d = dict(l.split("=", 1) for l in r.splitlines() if "=" in l)
    tags = " ".join(l for l in r.splitlines() if l.upper().startswith("TAG:")).upper()
    return int(d.get("sample_rate", 0)), int(d.get("bits_per_raw_sample", "0") or 0), int(d.get("channels", 0)), float(d.get("duration", 0) or 0), tags


def scan(z, sr):
    """z: L xor R as 24-bit integers"""
    n24 = np.zeros(24, np.int64); n32 = np.zeros(24, np.int64); h40 = []; bits = 0; const = 0
    for p in range(24):
        b = ((z >> p) & 1).astype(np.uint8)
        m = b.mean() if len(b) else 0
        if m == 0 or m == 1: const += 1; continue               # an empty bit plane (16-bit file) cannot match and is not a trial
        bits += len(b)
        for a in range(8):
            B = np.packbits(b[a:], bitorder="little")
            k = (B[:-4] == PB[0]) & (B[1:-3] == PB[1]) & (B[2:-2] == PB[2])
            i = np.flatnonzero(k); n24[p] += len(i)
            i = i[B[i + 3] == PB[3]]; n32[p] += len(i)
            i = i[B[i + 4] == PB[4]]
            h40 += [(p, a + 8 * int(j)) for j in i]
    good = 0
    for p, k in h40:
        b = ((z[k + 40:k + 90] >> p) & 1).tolist()
        if len(b) < 40: continue
        q = 0; v = []
        for w in (1, 1, 5, 5, 5, 2, 2, 4, 4, 4, 7):
            v.append(sum(b[q + j] << j for j in range(w))); q += w
        if v[3] == RC.get(sr, -1) and v[2] >> 3 == v[3] >> 3 and v[2] >= v[3] and 1 <= v[10] <= 8: good += 1
    return bits, n24.sum(), n32.sum(), h40, good


def hires(x, sr):
    from scipy import signal
    f, P = signal.welch(x, sr, nperseg=16384, window="blackmanharris")
    lev = lambda a, b: 10 * np.log10(np.median(P[(f >= a) & (f < b)]) + 1e-40)
    top = min(sr / 2 * 0.95, 60000)
    ref = lev(800, 1250)
    return (lev(20400, 21400) - lev(22600, 23600), lev(22400, 23200) - lev(24800, 25600), lev(25000, 30000) - ref, lev(20400, 21400) - ref,
            lev(top - 4000, top) - ref, lev(26000, 30000))


files = []
for d, _, fs in os.walk(ROOT):
    files += [os.path.join(d, f) for f in fs if f.lower().endswith(".flac")]
files.sort(); np.random.default_rng(SEED).shuffle(files)
per, cnt, rates = {}, 0, {}
B24 = [0, 0, 0]; perfile = []; sync1 = 0; sync2 = 0; ok = 0; lone = []
hd = {"tested": 0, "code": 0, "pe": 0, "lle": 0}; tagc = {"MQA": 0, "HDCD": 0, "EMPHASIS": 0}
HR = []; t0 = time.time(); nm = 0
for p in files:
    if cnt >= NF or time.time() - t0 > 1080: break
    d = os.path.dirname(p)
    if per.get(d, 0) >= CAP: continue
    try: sr, bps, ch, dur, tags = probe(p)
    except Exception: continue
    if ch != 2 or dur < 45 or dur > 900: continue
    if PARTS == "hires" and sr < 88200: continue
    per[d] = per.get(d, 0) + 1; cnt += 1; rates[(sr, bps)] = rates.get((sr, bps), 0) + 1
    for k in tagc: tagc[k] += k in tags
    if "mqa" in PARTS or sr >= 88200:
        lim = ["-ss", f"{max(0, dur/2-45):.1f}", "-t", "90"] if sr >= 88200 else []
        raw = subprocess.run(["ffmpeg", "-v", "quiet", "-nostdin", *lim, "-i", p, "-map", "0:a:0", "-f", "s32le", "-"], capture_output=True, timeout=300).stdout
        s = np.frombuffer(raw[:len(raw) // 8 * 8], "<i4").reshape(-1, 2)
        if "mqa" in PARTS:
            z = (s[:, 0] ^ s[:, 1]) >> 8
            bits, a, b, h, g = scan(z, sr); nm += 1
            if len(h) < 2: B24[0] += bits; B24[1] += a; B24[2] += b      # totals over files that are not MQA
            if h: sync1 += 1; (lone.append(g) if len(h) == 1 else None)
            sync2 += len(h) >= 2; ok += g >= 1
            (perfile.append(a / (bits / 2 ** 24)) if bits and len(h) < 2 else None)
        if sr >= 88200: HR.append((sr, bps) + hires(s[:, 0] / 2.0 ** 31, sr))
        del s, raw
    if "hdcd" in PARTS and sr == 44100 and bps == 16:
        r = subprocess.run(["ffmpeg", "-hide_banner", "-nostdin", "-i", p, "-map", "0:a:0", "-af", "hdcd", "-f", "null", "-"], capture_output=True, text=True, timeout=300, errors="replace").stderr
        m = re.search(r"HDCD detected: (\w+)(.*)", r); hd["tested"] += 1
        if m and m.group(1) == "yes":
            hd["code"] += 1
            hd["pe"] += bool(re.search(r"peak_extend: (?!never)", m.group(2)))
            g = re.search(r"max_gain_adj: (-?[\d.]+)", m.group(2)); hd["lle"] += bool(g and float(g.group(1)) != 0)

print(f"{len(files)} FLAC files in the library; {cnt} read from {len(per)} folders (seed {SEED}, parts {PARTS})")
print("rate/word length:", ", ".join(f"{a/1000:g}k/{b}: {n}" for (a, b), n in sorted(rates.items())))
if nm:
    e = B24[0]
    print(f"\n1. MQA marker, {nm} files; in the {nm - sync2} without a repeated marker {e:.4g} bit positions were examined (all bit planes that are not constant)")
    print(f"   first 24 bits: {B24[1]} matches, {e/2**24:.0f} expected of coin tosses; first 32 bits: {B24[2]} matches, {e/2**32:.1f} expected")
    if perfile: print("   per-file ratio found/expected for 24 bits, percentiles 5/50/95/max:", " ".join(f"{v:.2f}" for v in np.percentile(perfile, [5, 50, 95, 100])))
    print(f"   files with the 40-bit word at least once: {sync1}; twice or more: {sync2}; with a plausible header: {ok}; lone hits with/without plausible header: {sum(1 for g in lone if g)}/{sum(1 for g in lone if not g)}")
if hd["tested"]: print(f"\n2. HDCD in 16-bit 44.1 kHz files: {hd['tested']} tested, code found in {hd['code']}, of them with peak extension {hd['pe']}, with low-level gain {hd['lle']}")
print("\n3. Tags naming", tagc)
if HR:
    A = np.array(HR)
    print(f"\n4. {len(A)} files at 88.2 kHz and above. Step across 22.05 kHz (20.4-21.4 minus 22.6-23.6 kHz) and across 24 kHz (22.4-23.2 minus 24.8-25.6), dB: percentiles 5/25/50/75/95")
    print("   22.05:", " ".join(f"{v:6.1f}" for v in np.percentile(A[:, 2], [5, 25, 50, 75, 95])), "  24:", " ".join(f"{v:6.1f}" for v in np.percentile(A[:, 3], [5, 25, 50, 75, 95])))
    print("   level at 25-30 kHz re 1 kHz density:", " ".join(f"{v:6.1f}" for v in np.percentile(A[:, 4], [5, 25, 50, 75, 95])))
    for th in (15, 20, 30, 40):
        print(f"   step over {th} dB: across 22.05 kHz {np.sum(A[:,2]>th)}, across 24 kHz {np.sum(A[:,3]>th)}")
    print("   sorted larger of the two steps:", " ".join(f"{v:.0f}" for v in np.sort(np.maximum(A[:, 2], A[:, 3]))))
    print("   density at 26-30 kHz, dBFS/Hz, percentiles 5/50/95:", " ".join(f"{v:.0f}" for v in np.percentile(A[:, 7], [5, 50, 95])))
