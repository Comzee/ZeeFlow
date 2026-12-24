#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Collect Jussi Laako's Roon Community posts from saved Discourse search JSON into one TSV, oldest first.

usage: python3 -I roon_posts.py <dir of *.json search results> <out.tsv>
The search results are Discourse /search.json answers saved with curl (user:jussi_laako plus a keyword).
Rate-limited answers ({"failed": ...}) are skipped. Output columns: date, topic/post URL, topic title, query file, blurb.
"""
import glob
import json
import os
import sys

src, out = sys.argv[1], sys.argv[2]
seen = {}
for f in sorted(glob.glob(os.path.join(src, "*.json"))):
    try:
        d = json.load(open(f, encoding="utf-8"))
    except (OSError, ValueError):
        continue
    if "posts" not in d:
        continue
    titles = {t["id"]: t.get("title", "") for t in d.get("topics", [])}
    for p in d["posts"]:
        if p.get("username") != "jussi_laako":
            continue
        key = (p["topic_id"], p["post_number"])
        url = "https://community.roonlabs.com/t/%d/%d" % key
        q = os.path.basename(f).rsplit("-p", 1)[0]
        if key in seen:
            seen[key][3] += "," + q
            continue
        seen[key] = [p["created_at"][:10], url, titles.get(p["topic_id"], ""), q,
                     " ".join(p.get("blurb", "").split())]
rows = sorted(seen.values())
with open(out, "w", encoding="utf-8") as o:
    o.write("date\turl\ttopic\tqueries\tblurb\n")
    for r in rows:
        o.write("\t".join(r) + "\n")
print(len(rows), "posts")
