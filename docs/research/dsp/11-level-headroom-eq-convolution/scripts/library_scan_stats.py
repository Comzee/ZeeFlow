#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Statistics over the TSV written by library_truepeak_scan.py. Prints aggregates only: no path, album or artist name
is printed (the paths stay in the scratch TSV outside git). Groups: format (rate/bits), decade of the date tag, coarse
genre family from the genre tag, and a "vinyl rip" flag from the folder name. Albums = tracks sharing a folder.
Quantities: ideal true peak (8x FFT-interpolated plus parabolic refinement; "ideal TP"), the BS.1770 4x meter's
reading (files <= 48 kHz only), sample peak, integrated loudness (BS.1770 gating), PLR = TP - LUFS, flat-topped
full-scale runs (clip signature), DC offset, and what common level policies leave over 0 dBFS.
Usage: python3 library_scan_stats.py <scan.tsv>"""
import sys
import os
import math
import numpy as np


def fam(g):
    g = (g or "").lower()
    for key, name in (("classical", "classical"), ("house", "electronic/disco/dance"), ("techno", "electronic/disco/dance"),
                      ("hip-hop", "hip-hop/R&B/soul"), ("hip hop", "hip-hop/R&B/soul"),
                      ("r&b", "hip-hop/R&B/soul"), ("soul", "hip-hop/R&B/soul"), ("funk", "hip-hop/R&B/soul"),
                      ("rap", "hip-hop/R&B/soul"), ("disco", "electronic/disco/dance"),
                      ("electronic", "electronic/disco/dance"), ("dance", "electronic/disco/dance"),
                      ("house", "electronic/disco/dance"), ("techno", "electronic/disco/dance"),
                      ("jazz", "jazz/blues"), ("blues", "jazz/blues"), ("folk", "folk/country/bluegrass"),
                      ("country", "folk/country/bluegrass"), ("bluegrass", "folk/country/bluegrass"),
                      ("metal", "rock/metal"), ("rock", "rock/metal"), ("punk", "rock/metal"), ("pop", "pop"),
                      ("soundtrack", "soundtrack"), ("vocal", "jazz/blues")):
        if key in g:
            return name
    return "untagged/other" if not g else "other"


def load(p):
    rows = []
    with open(p) as f:
        hdr = f.readline().rstrip("\n").split("\t")
        for line in f:
            v = line.rstrip("\n").split("\t")
            if len(v) != len(hdr):
                continue
            d = dict(zip(hdr, v))
            try:
                for k in ("fs", "bits", "ch"):
                    d[k] = int(float(d[k]))
                for k in ("dur_s", "sp_dbfs", "tp_bs1770_dbtp", "tp_8xgrid_db", "tp_ideal_db", "lufs", "dc_dbfs"):
                    d[k] = float(d[k]) if d[k] not in ("", "nan") else float("nan")
                for k in ("n_over_8x", "n_over_events", "fullscale_runs3"):
                    d[k] = int(float(d[k]))
            except (ValueError, KeyError):
                continue
            if not math.isfinite(d["tp_ideal_db"]):
                continue
            y = d.get("date", "")[:4]
            d["year"] = int(y) if y.isdigit() else None
            d["fam"] = fam(d.get("genre"))
            d["vinyl"] = "vinyl" in d["path"].lower() or "lp rip" in d["path"].lower()
            d["album"] = os.path.dirname(d["path"])
            d["fmt"] = f"{d['fs']/1000:g}k/{d['bits']}"
            # lossy-decoded group: 48 kHz/24-bit files with no date tag are, in this library, audio downloaded from a
            # lossy source (Opus) and decoded to FLAC (checked by folder, not printed)
            d["lossy"] = d["fs"] == 48000 and d["year"] is None
            rows.append(d)
    return rows


def pct(a, q):
    return float(np.percentile(a, q)) if len(a) else float("nan")


def tp_line(name, rs):
    tp = np.array([r["tp_ideal_db"] for r in rs])
    if len(tp) == 0:
        return
    print(f"  {name:28s} n={len(tp):4d}  >0: {100*np.mean(tp > 0):5.1f}%  >+0.5: {100*np.mean(tp > 0.5):5.1f}%  "
          f">+1: {100*np.mean(tp > 1):5.1f}%  >+2: {100*np.mean(tp > 2):4.1f}%  median {np.median(tp):+.2f}  "
          f"p90 {pct(tp, 90):+.2f}  p99 {pct(tp, 99):+.2f}  max {tp.max():+.2f}", flush=True)


def main(p):
    R = load(p)
    print("(tracks whose sample peak is below -6 dBFS have no ideal TP by the scanner's design and are left out here)")
    print(f"tracks {len(R)}, albums (folders) {len(set(r['album'] for r in R))}, hours "
          f"{sum(r['dur_s'] for r in R)/3600:.1f}")
    print("\n1. Ideal true peak (dBFS) by group")
    tp_line("all", R)
    for k in sorted(set(r["fmt"] for r in R), key=lambda s: (float(s.split('k')[0]), s)):
        tp_line("format " + k, [r for r in R if r["fmt"] == k])
    tp_line("vinyl rips (folder name)", [r for r in R if r["vinyl"]])
    tp_line("not vinyl, 44.1k/16", [r for r in R if not r["vinyl"] and r["fmt"] == "44.1k/16"])
    tp_line("not vinyl, hi-res, not lossy", [r for r in R if not r["vinyl"] and not r["lossy"] and r["fmt"] != "44.1k/16"])
    tp_line("lossy-decoded group", [r for r in R if r["lossy"]])
    tp_line("all except lossy-decoded", [r for r in R if not r["lossy"]])
    for dec in sorted(set((r["year"] // 10) * 10 for r in R if r["year"])):
        tp_line(f"decade {dec}s (date tag)", [r for r in R if r["year"] and (r["year"] // 10) * 10 == dec])
    tp_line("no date tag", [r for r in R if not r["year"]])
    for fm in sorted(set(r["fam"] for r in R)):
        tp_line("genre " + fm, [r for r in R if r["fam"] == fm])

    print("\n2. Sample peak vs ideal TP (ideal - sample peak, dB)")
    d = np.array([r["tp_ideal_db"] - r["sp_dbfs"] for r in R])
    print(f"  median {np.median(d):.3f}  p90 {pct(d, 90):.3f}  p99 {pct(d, 99):.3f}  max {d.max():.3f}; "
          f"share > 0.1 dB {100*np.mean(d > 0.1):.1f}%, > 0.5 dB {100*np.mean(d > 0.5):.1f}%")
    for k in sorted(set(r["fmt"] for r in R), key=lambda s: float(s.split('k')[0])):
        dd = np.array([r["tp_ideal_db"] - r["sp_dbfs"] for r in R if r["fmt"] == k])
        print(f"  {k:10s} n={len(dd):4d} median {np.median(dd):.3f}  p99 {pct(dd, 99):.3f}  max {dd.max():.3f}")
    sp = np.array([r["sp_dbfs"] for r in R])
    print(f"  sample peak at full scale (>= -0.01 dBFS): {100*np.mean(sp >= -0.01):.1f}% of tracks")

    print("\n3. BS.1770 4x meter vs ideal TP (files <= 48 kHz; meter - ideal, dB; negative = under-read)")
    m = [r for r in R if math.isfinite(r["tp_bs1770_dbtp"])]
    e = np.array([r["tp_bs1770_dbtp"] - r["tp_ideal_db"] for r in m])
    if len(e):
        print(f"  n={len(e)}  median {np.median(e):+.3f}  p1 {pct(e, 1):+.3f}  p5 {pct(e, 5):+.3f}  p95 {pct(e, 95):+.3f}  "
              f"min {e.min():+.3f}  max {e.max():+.3f}")
        for thr in (0.05, 0.1, 0.2, 0.3):
            print(f"  under-read by more than {thr} dB: {100*np.mean(e < -thr):.1f}%   over-read by more than {thr} dB: "
                  f"{100*np.mean(e > thr):.1f}%")
        ov = [r for r in m if r["tp_ideal_db"] > 0]
        e2 = np.array([r["tp_bs1770_dbtp"] - r["tp_ideal_db"] for r in ov])
        if len(e2):
            print(f"  tracks with ideal TP > 0 (n={len(e2)}): meter-ideal median {np.median(e2):+.3f}, min {e2.min():+.3f}; "
                  f"meter says <= 0 dBTP while ideal > 0: {sum(1 for r in ov if r['tp_bs1770_dbtp'] <= 0)}")
        lim = [r for r in m if r["tp_bs1770_dbtp"] <= -1.0]
        bad = [r for r in lim if r["tp_ideal_db"] > -1.0]
        print(f"  tracks the meter passes at <= -1.0 dBTP: {len(lim)}; of these ideal TP > -1.0: {len(bad)}"
              + (f" (worst {max(r['tp_ideal_db'] for r in bad):+.3f})" if bad else ""))
    g = np.array([r["tp_ideal_db"] - r["tp_8xgrid_db"] for r in R])
    print(f"  refinement check: ideal - 8x grid: median {np.median(g):.4f}, max {g.max():.4f} dB")

    print("\n4. Overs and clipping signatures")
    ev = np.array([r["n_over_events"] for r in R])
    cr = np.array([r["fullscale_runs3"] for r in R])
    print(f"  tracks with any over event (8x grid > 0 dBFS): {100*np.mean(ev > 0):.1f}%; median events among them "
          f"{np.median(ev[ev > 0]) if np.any(ev > 0) else 0:.0f}; p90 {pct(ev[ev > 0], 90) if np.any(ev > 0) else 0:.0f}")
    print(f"  tracks with flat-topped runs (>=3 equal samples at the track peak): {100*np.mean(cr > 0):.1f}%; "
          f">=10 runs {100*np.mean(cr >= 10):.1f}%; >=100 runs {100*np.mean(cr >= 100):.1f}%")
    tp = np.array([r["tp_ideal_db"] for r in R])
    print(f"  ideal TP > 0 among tracks with >=10 runs: {100*np.mean(tp[cr >= 10] > 0) if np.any(cr >= 10) else float('nan'):.1f}%; "
          f"among tracks with none: {100*np.mean(tp[cr == 0] > 0):.1f}%")
    for dec in sorted(set((r["year"] // 10) * 10 for r in R if r["year"])):
        sel = np.array([bool(r["year"]) and (r["year"] // 10) * 10 == dec for r in R])
        if sel.sum() >= 10:
            print(f"  decade {dec}s n={sel.sum():4d}: runs>=10 {100*np.mean(cr[sel] >= 10):5.1f}%  median LUFS "
                  f"{np.median([r['lufs'] for r, s in zip(R, sel) if s]):6.1f}  median PLR "
                  f"{np.median([r['tp_ideal_db'] - r['lufs'] for r, s in zip(R, sel) if s]):5.1f}")

    print("\n5. Loudness and PLR")
    L = np.array([r["lufs"] for r in R])
    ok = np.isfinite(L)
    print(f"  integrated LUFS: median {np.median(L[ok]):.1f}, p10 {pct(L[ok], 10):.1f}, p90 {pct(L[ok], 90):.1f}, "
          f"min {L[ok].min():.1f}, max {L[ok].max():.1f}; louder than -14: {100*np.mean(L[ok] > -14):.1f}%, "
          f"louder than -10: {100*np.mean(L[ok] > -10):.1f}%")
    plr = tp[ok] - L[ok]
    print(f"  PLR (ideal TP - LUFS): median {np.median(plr):.1f}, p10 {pct(plr, 10):.1f}, p90 {pct(plr, 90):.1f} dB")
    print(f"  correlation of ideal TP over sample peak with LUFS: "
          f"{np.corrcoef(L[ok], (tp - sp)[ok])[0, 1]:+.2f}")

    print("\n6. Level policies: share of tracks whose output would exceed 0 dBFS (ideal TP + gain > 0), and the "
          "attenuation they cost")
    for fixed in (0.0, -1.0, -2.0, -3.0, -3.5, -4.0, -6.0):
        print(f"  fixed {fixed:+.1f} dB: over {100*np.mean(tp + fixed > 0):5.1f}%   worst {tp.max() + fixed:+.2f} dB")
    # per-track gain from ideal TP with 0.1 dB margin, at unity user volume
    need = np.maximum(0, tp + 0.1)
    print(f"  per-track gain min(0, -0.1 - TP): tracks attenuated {100*np.mean(need > 0):.1f}%, mean attenuation over "
          f"all tracks {need.mean():.2f} dB, p99 {pct(need, 99):.2f}, max {need.max():.2f} dB; over: 0%")
    # album gain
    alb = {}
    for r in R:
        alb.setdefault(r["album"], []).append(r["tp_ideal_db"])
    atp = np.array([max(alb[r["album"]]) for r in R])
    an = np.maximum(0, atp + 0.1)
    print(f"  per-album gain from the album's max TP: tracks attenuated {100*np.mean(an > 0):.1f}%, mean "
          f"{an.mean():.2f} dB, max {an.max():.2f}")
    # ReplayGain 2 (ref -18 LUFS), reduced-gain clip prevention using the SAMPLE peak, as specified
    rg = -18.0 - L
    for pre in (0.0, +6.0):
        gs = np.minimum(rg + pre, -sp)
        over = (tp + gs)[ok]
        print(f"  RG2 track gain, pre-amp {pre:+.0f} dB, clip prevention by SAMPLE peak: over {100*np.mean(over > 0):5.1f}%, "
              f"worst {over.max():+.2f} dB; positive gain on {100*np.mean((rg + pre)[ok] > 0):.1f}% of tracks")
        gt = np.minimum(rg + pre, -tp - 0.1)
        print(f"  RG2 track gain, pre-amp {pre:+.0f} dB, clip prevention by IDEAL TP:   over 0%; tracks held below their "
              f"RG gain {100*np.mean(((rg + pre) > (-tp - 0.1))[ok]):.1f}%")
    # Spotify-style: -14 LUFS, positive gain limited to TP <= -1 dB
    gsp = -14.0 - L
    gsp = np.where(gsp > 0, np.minimum(gsp, -1.0 - tp), gsp)
    print(f"  Spotify-style (-14 LUFS, positive gain capped at TP -1): over {100*np.mean((tp + gsp)[ok] > 0):.1f}%; "
          f"tracks reaching -14: {100*np.mean(np.abs((L + gsp - -14.0)[ok]) < 0.05):.1f}%")

    print("\n7. DC offset")
    dc = np.array([r["dc_dbfs"] for r in R])
    dc = dc[np.isfinite(dc)]
    print(f"  median {np.median(dc):.1f} dBFS, p90 {pct(dc, 90):.1f}, p99 {pct(dc, 99):.1f}, max {dc.max():.1f}; "
          f"share above -60 dBFS {100*np.mean(dc > -60):.1f}%, above -40 {100*np.mean(dc > -40):.1f}%")
    vv = [r["dc_dbfs"] for r in R if r["vinyl"] and math.isfinite(r["dc_dbfs"])]
    if vv:
        print(f"  vinyl rips: median {np.median(vv):.1f} dBFS, max {max(vv):.1f}")


if __name__ == "__main__":
    main(sys.argv[1])
