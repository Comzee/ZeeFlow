#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Flatten Signalyst's release posts (WordPress REST API JSON pages) into one plain-text change log, oldest first.

usage: python3 -I signalyst_changelog.py <out.txt> posts-1.json [posts-2.json ...]
Input: https://signalyst.com/wp-json/wp/v2/posts?per_page=100&page=N&_fields=id,date,title,content,link
"""
import html
import json
import re
import sys

out, files = sys.argv[1], sys.argv[2:]
posts = []
for f in files:
    posts += json.load(open(f, encoding="utf-8"))
posts.sort(key=lambda p: p["date"])
with open(out, "w", encoding="utf-8") as o:
    for p in posts:
        body = p["content"]["rendered"]
        body = re.sub(r"<li[^>]*>", "\n  - ", body)
        body = re.sub(r"<br\s*/?>|</p>", "\n", body)
        body = html.unescape(re.sub(r"<[^>]+>", "", body))
        body = "\n".join(l.rstrip() for l in body.splitlines() if l.strip())
        o.write("== %s | %s | %s\n%s\n\n" % (p["date"][:10], html.unescape(p["title"]["rendered"]), p["link"], body))
print(len(posts), "posts")
