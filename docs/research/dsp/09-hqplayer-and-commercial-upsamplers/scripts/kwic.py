#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Keyword in context over saved text files (whitespace collapsed), de-duplicated.

usage: python3 -I kwic.py <regex> <width> <max-per-file> <file> [file ...]
Prints "[file] ...context..." for each match; case-insensitive.
"""
import os
import re
import sys

rx = re.compile(sys.argv[1], re.I)
w, cap = int(sys.argv[2]), int(sys.argv[3])
for path in sys.argv[4:]:
    try:
        t = re.sub(r"\s+", " ", open(path, encoding="utf-8", errors="replace").read())
    except OSError:
        continue
    seen, n, last = set(), 0, -10 ** 9
    for m in rx.finditer(t):
        if m.start() - last < 2 * w:  # skip matches inside the previous snippet
            continue
        s = t[max(0, m.start() - w):m.end() + w]
        key = s[w - 20:w + 40]
        if key in seen:
            continue
        seen.add(key)
        last = m.start()
        print("[%s] %s" % (os.path.basename(path), s))
        n += 1
        if n >= cap:
            break
