#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Turn the saved text of Sautium's HQPlayer atlas (filter and modulator pages) into two compact TSV tables.

usage: python3 -I atlas_extract.py <atlas txt dir> <out dir>
Reads filters__*.txt and modulators__*.txt (page text saved from https://sautium.net/hqplayer/...).
Writes filters.tsv and modulators.tsv. Pure standard library; no numbers are computed, only read off the pages.
"""
import glob
import os
import re
import sys

src, out = sys.argv[1], sys.argv[2]


def field(t, label):
    m = re.search(re.escape(label) + r"\s*([^\n]*)", t)
    return m.group(1).strip() if m else ""


def row(t, label, col=0):
    """Value of a table row 'label<TAB>v1<TAB>v2...' (col 0 = first context)."""
    m = re.search(r"\n\s*" + re.escape(label) + r"\t([^\n]*)", t)
    if not m:
        return ""
    cells = m.group(1).split("\t")
    return cells[col].strip() if col < len(cells) else ""


frows = []
for f in sorted(glob.glob(os.path.join(src, "filters__*.txt"))):
    t = open(f, encoding="utf-8").read()
    name = os.path.basename(f)[len("filters__"):-4]
    head = t.split("\n")
    summary = next((l for l in head if "per the manual" in l and "−3 dB" in l), "")
    phase = summary.split(";")[0] if summary else ""
    frows.append([
        name, phase,
        field(t, "Signalyst's technical rating")[:3],
        field(t, "The author's focus"),
        field(t, "Ratio class"),
        field(t, "Apodizing, HQPlayer's label").replace("\u201c", '"').replace("\u201d", '"'),
        field(t, "Apod, per the manual (§4.6)"),
        field(t, "A variant of, per the manual (§4.6)"),
        row(t, "−3 dB, kHz"), row(t, "−0.1 dB, kHz"),
        row(t, "Transition, as shares of the source Nyquist"),
        row(t, "Attenuation at the source Nyquist, dB"),
        row(t, "Stopband minimum, dB"),
        row(t, "Ringing before the main lobe, above −100 dB, ms"),
        row(t, "Ringing after the main lobe, above −100 dB, ms"),
        row(t, "Length, non-zero samples, ms"),
        row(t, "Ripple, peak to peak, dB"),
        row(t, "Intersample test: output peak, dBFS"),
    ])
hdr = ["filter", "phase", "rating", "focus", "ratio", "HQP apod label", "manual Apod", "variant of",
       "-3dB kHz", "-0.1dB kHz", "transition (x src Nyq)", "atten @ src Nyq dB", "stopband min dB",
       "pre-ring >-100dB ms", "post-ring >-100dB ms", "nonzero length ms", "ripple pp dB", "intersample peak dBFS"]
with open(os.path.join(out, "filters.tsv"), "w", encoding="utf-8") as o:
    o.write("\t".join(hdr) + "\n")
    for r in frows:
        o.write("\t".join(r) + "\n")

mrows = []
for f in sorted(glob.glob(os.path.join(src, "modulators__*.txt"))):
    t = open(f, encoding="utf-8").read()
    name = os.path.basename(f)[len("modulators__"):-4]
    # Contexts differ per page: find the header of the "Idle" table to locate DSD256 · from 44.1k.
    m = re.search(r"\n\s*Quantity\t([^\n]*)", t)
    ctx = m.group(1).split("\t") if m else []
    col = next((i for i, c in enumerate(ctx) if c.startswith("DSD256")), 0)
    mrows.append([
        name, field(t, "HQPlayer's generation field"), field(t, "Structure, read off the name"),
        ctx[col] if ctx else "",
        row(t, "Noise, dB", col), row(t, "A-weighted, dB", col),
        row(t, "−60 dBFS tone: THD+N, dB", col), row(t, "Highest stable tone, dBFS", col),
        row(t, "0 dBFS pair: noise, dB", col),
        row(t, "Crosses −120 dB per Hz for good, kHz", col),
        row(t, "Crosses −100 dB per Hz for good, kHz", col),
        row(t, "At 50 kHz, dB per Hz", col), row(t, "At 100 kHz, dB per Hz", col),
    ])
hdr = ["modulator", "generation", "structure", "context", "idle noise 20-20k dB", "idle A-wtd dB",
       "-60dBFS THD+N dB", "highest stable tone dBFS", "0dBFS pair noise dB",
       "crosses -120dB/Hz kHz", "crosses -100dB/Hz kHz", "NTF @50k dB/Hz", "NTF @100k dB/Hz"]
with open(os.path.join(out, "modulators.tsv"), "w", encoding="utf-8") as o:
    o.write("\t".join(hdr) + "\n")
    for r in mrows:
        o.write("\t".join(r) + "\n")
print(len(frows), "filters,", len(mrows), "modulators")
