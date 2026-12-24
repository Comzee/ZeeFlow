#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Collapse a YouTube auto-subtitle SRT (rolling, duplicated lines) into plain text with a [mm:ss] mark every ~30 s.

usage: python3 -I srt_to_text.py <in.srt> <out.txt>
"""
import re
import sys

src, out = sys.argv[1], sys.argv[2]
blocks = open(src, encoding="utf-8").read().split("\n\n")
words, last_mark, prev = [], -999, ""
for b in blocks:
    lines = b.strip().splitlines()
    if len(lines) < 3:
        continue
    m = re.match(r"(\d+):(\d+):(\d+)", lines[1])
    if not m:
        continue
    t = int(m.group(1)) * 3600 + int(m.group(2)) * 60 + int(m.group(3))
    text = " ".join(l.strip() for l in lines[2:] if l.strip())
    text = re.sub(r"<[^>]+>", "", text)
    # keep only the part not already emitted (auto-subs repeat the previous line)
    if text.startswith(prev):
        new = text[len(prev):].strip()
    else:
        new = text
    prev = lines[-1].strip()
    if not new:
        continue
    if t - last_mark >= 30:
        words.append("\n[%02d:%02d] " % (t // 60, t % 60))
        last_mark = t
    words.append(new + " ")
open(out, "w", encoding="utf-8").write("".join(words))
