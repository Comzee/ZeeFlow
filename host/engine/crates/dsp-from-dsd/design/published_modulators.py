# SPDX-License-Identifier: MIT
"""Noise left behind our filters by the modulators of a commercial player, from published plots of their noise.

Data: Sautium, HQPlayer atlas, dataset hqp-atlas v1, HQPlayer engine 6.2.3, published 2026-11-19, https://sautium.net/hqplayer/atlas/ ,
licence CC BY 4.0. Changed here: curves read back from the plots, multiplied by our filters' responses and summed.

Run: python3 design/published_modulators.py        fetches four small plots and builds the example `table` for the filters
Levels: 0 dBFS = full-scale sine. Sum from 20 kHz to half the output rate (1/16 of the DSD rate) at DSD256.
"""
import os, re, subprocess, tempfile, urllib.request
import numpy as np

CRATE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
URL = "https://sautium.net/hqplayer/modulators/{}/plots/dsd256-44.1k-shaping.svg"
PAGES = {"ASDM5": "asdm5", "ASDM5EC, 7th generation": "asdm5ec-gen7", "ASDM7": "asdm7", "ASDM7EC, 7th generation": "asdm7ec-gen7"}
FILTERS = ["dsd-open-gentle-lin", "dsd-sacd-50k", "dsd-flat-floor", "dsd-even-floor", "dsd-steep-floor", "dsd-matched", "dsd-fast-lin", "dsd-wall"]
BIT_RATE = 4 * 2822400.0


def curves(svg):
    """Every solid curve of a plot as (Hz, dB per Hz). The plot area is x 38 to 308 from 20 kHz, y 24 to 174."""
    grid = re.search(r'id="grid" d="([^"]+)"', svg)[1]
    x100k, x1m = [float(v) for v in re.findall(r"M([\d.]+),24V174", grid)[1:3]]
    labels = {float(y): float(t.replace("\u2212", "-")) for y, t in re.findall(r'<text[^>]* y="([\d.]+)"[^>]*text-anchor="end"[^>]*>([\u2212\-\d.]+)<', svg)}
    (y1, d1), (y2, d2) = min(labels.items()), max(labels.items())
    for tag in re.findall(r"<path [^>]+>", svg):
        line = re.search(r' d="M([-\d.]+,[-\d.]+)l([^"]+)"', tag)
        if not line or 'stroke-width="1.5"' not in tag: continue  # grid, floor, marks and legend
        start, rest = line.groups()
        steps = np.array([[float(v) for v in p.split(",")] for p in [start] + rest.split()])
        x, y = np.cumsum(steps, 0).T
        yield 1e5 * 10 ** ((x - x100k) / (x1m - x100k)), d1 + (y - 24.0) * (d2 - d1) / (y2 - y1)


def response(name, hz):
    path = os.path.join(tempfile.gettempdir(), "published_modulators.f64")
    subprocess.run(["cargo", "run", "-q", "--release", "-j2", "--example", "table", "--", "taps", name, path], cwd=CRATE, check=True)
    taps = np.fromfile(path, "<f8"); os.remove(path)
    n = 1 << 18
    return np.interp(hz, np.fft.rfftfreq(n, 1 / BIT_RATE), np.abs(np.fft.rfft(taps, n)))


hz = np.arange(20e3, 4 * 88.2e3, 50.0)
power = {f: response(f, hz) ** 2 for f in FILTERS}
print(f"{'dBFS, DSD256':26s}" + "".join(f"{f[4:]:>17s}" for f in FILTERS))
for title, page in PAGES.items():
    svg = urllib.request.urlopen(URL.format(page), timeout=30).read().decode()
    # A page of a group has one curve per member: their mean.
    found = [10 ** (np.interp(np.log(hz), np.log(f), d) / 10) for f, d in curves(svg)]
    density = np.mean(found, 0)
    print(f"{title:26s}" + "".join(f"{10 * np.log10(np.sum(density * power[f]) * 50.0):17.1f}" for f in FILTERS) + f"   {len(found)} curve(s)")
