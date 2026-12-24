#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Carry rows of the first library scan (v1) over to the corrected one (v2) without redoing the whole 8x interpolation.
v1's only fault was in the 8x path: a core of B samples at the edge of a 2^20-frame chunk was interpolated without its
full M-sample guard, so the FFT's wrap-around could make phantom peaks there. All other columns are unaffected.
For each track this decodes the file, recomputes ONLY those edge cores, both as v1 did and with proper guards, and
  - if v1's true peak is higher than every faulty core's v1 value, it came from a sound core: the row is kept, with the
    over counts corrected (minus the faulty cores' counts, plus the properly guarded ones);
  - otherwise the row is NOT written: library_truepeak_scan.py (v2) then scans that track in full (it skips rows present).
Usage: library_scan_repair.py <v1.tsv> <v2.tsv> [budget_s=300] [--check]
--check: writes nothing; runs on tracks present in both files and compares the outcome with v2's own rows."""
import sys, os, time, subprocess
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
from library_truepeak_scan import interp8, HDR, B, M, L

CH = 1 << 20


def measure(seg, lead, n):
    """8x peak (grid, refined) and over counts of the n-sample core that starts `lead` samples into seg."""
    yc = np.abs(interp8(seg)[lead * L:(lead + n) * L])
    i = int(np.argmax(yc)); v = ref = float(yc[i])
    if 0 < i < len(yc) - 1:
        ym, y0, yp = yc[i - 1], yc[i], yc[i + 1]
        den = ym - 2 * y0 + yp
        if den < 0:
            ref = y0 - 0.25 * (ym - yp) * (0.5 * (ym - yp) / den)
    ov = yc > 1.0
    ev = int(np.count_nonzero(np.diff(ov.astype(np.int8)) == 1)) + int(ov[0]) if ov.any() else 0
    return v, ref, int(np.count_nonzero(ov)), ev


def chunks(path, ch):
    p = subprocess.Popen(["ffmpeg", "-v", "error", "-i", path, "-map", "0:a:0", "-f", "f32le", "-acodec", "pcm_f32le",
                          "-"], stdout=subprocess.PIPE)
    while True:
        raw = p.stdout.read(CH * ch * 4)
        if not raw:
            break
        x = np.frombuffer(raw, dtype=np.float32)
        yield x[: (len(x) // ch) * ch].reshape(-1, ch).T.astype(np.float64)
    p.wait()


def edge_cores(path, ch):
    """(v1 stats, sound stats) over the faulty cores: [grid, refined, points over, events]."""
    bad = [0.0, 0.0, 0, 0]; good = [0.0, 0.0, 0, 0]
    def add(acc, r):
        acc[0] = max(acc[0], r[0]); acc[1] = max(acc[1], r[1]); acc[2] += r[2]; acc[3] += r[3]
    sp = 0.0; prev = None; pending = []  # pending: (left guard + core) waiting for the next chunk's first M samples
    z = np.zeros(M)
    for x in chunks(path, ch):
        for c, s in pending:
            r = x[c][:M]
            add(good, measure(np.concatenate([s, r, np.zeros(M - len(r))]), M, len(s) - M))
        pending = []
        sp = max(sp, float(np.abs(x).max()))
        thr = max(sp * 10 ** (-6 / 20), 10 ** (-6 / 20))
        off = 0 if prev is None else prev.shape[1]
        buf = x if prev is None else np.concatenate([prev, x], axis=1)
        N = buf.shape[1]
        for pos in range(off, N, B):
            if pos >= M and pos + B + M <= N:
                continue  # sound core
            e = min(N, pos + B); a = max(0, pos - M); b = min(N, pos + B + M)
            for c in range(ch):
                core = buf[c][pos:e]
                if np.max(np.abs(core)) < thr:
                    continue
                add(bad, measure(buf[c][a:b], pos - a, e - pos))
                left = buf[c][a:e] if pos >= M else np.concatenate([z[: M - (pos - a)], buf[c][a:e]])
                right = buf[c][e:e + M]
                if len(right) == M:
                    add(good, measure(np.concatenate([left, right]), M, e - pos))
                elif len(right) == 0:
                    pending.append((c, left))
                else:  # partial guard: only in the last (short) chunk of a track
                    add(good, measure(np.concatenate([left, right, np.zeros(M - len(right))]), M, e - pos))
        prev = x[:, -M:] if x.shape[1] >= M else x
    for c, s in pending:
        add(good, measure(np.concatenate([s, z]), M, len(s) - M))
    return bad, good


def rows(p):
    with open(p) as f:
        next(f)
        return {l.split("\t")[0]: l.rstrip("\n").split("\t") for l in f}


db = lambda v: 20 * np.log10(v) if v > 0 else -999.0

if __name__ == "__main__":
    check = "--check" in sys.argv; a = [s for s in sys.argv[1:] if s != "--check"]
    v1, v2 = rows(a[0]), rows(a[1]); budget = float(a[2]) if len(a) > 2 else 300
    t0 = time.time(); keep = redo = n = 0; worst = 0.0; missed = 0; caught = 0; cerr = 0
    if check:
        both = [p for p in v1 if p in v2 and v2[p][1] != "skip" and v1[p][10] != "nan"]
        diff = [p for p in both if abs(float(v1[p][10]) - float(v2[p][10])) > 0.01]
        todo = diff + both[:: max(1, len(both) // 40)]
    else:
        todo = [p for p in v1 if p not in v2]
    out = None if check else open(a[1], "a")
    for p in todo:
        if time.time() - t0 > budget:
            break
        r = list(v1[p]); n += 1
        if r[1] == "skip" or r[10] == "nan":  # nothing interpolated in v1 (too short, or peak below the scan's floor)
            if not check and r[1] != "skip":
                out.write("\t".join(r) + "\n"); keep += 1
            continue
        bad, good = edge_cores(p, int(r[3]))
        sound = float(r[10]) > db(bad[1]) + 0.0011  # v1's printed value has 3 decimals
        r[9] = f"{max(float(r[9]), db(good[0])):.3f}"; r[10] = f"{max(float(r[10]), db(good[1])):.3f}"
        r[11] = str(int(r[11]) - bad[2] + good[2]); r[12] = str(int(r[12]) - bad[3] + good[3])
        if not sound:
            redo += 1
            caught += check and abs(float(v1[p][10]) - float(v2[p][10])) > 0.01
            continue
        keep += 1
        if check:
            d = abs(float(r[10]) - float(v2[p][10])); worst = max(worst, d); missed += d > 0.01
            cerr = max(cerr, abs(int(r[11]) - int(v2[p][11])) / max(100, int(v2[p][11])))
        else:
            out.write("\t".join(r) + "\n"); out.flush()
    print(f"{n} of {len(todo)} tracks in {time.time()-t0:.0f} s: kept {keep}, left for a full v2 scan {redo}")
    if check:
        print(f"check: tracks whose v1 peak was wrong: {len(diff)}, sent to a full scan: {caught}; wrong rows kept: {missed}; "
              f"largest true-peak difference among kept rows {worst:.4f} dB; largest relative over-count error {cerr:.3f}")
