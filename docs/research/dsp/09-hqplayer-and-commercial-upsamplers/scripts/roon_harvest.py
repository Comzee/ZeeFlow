# SPDX-License-Identifier: MIT
"""Harvest one member's public posts from a Discourse forum, slowly and resumably (topic 09).
index : the member's public activity feed (/user_actions.json, 30 per page) -> index.jsonl
topics: whole topics as JSON (/t/<id>.json?print=true&page=n, up to 1000 posts a page); keeps the member's posts -> posts.jsonl
Uses only paths the site's robots.txt allows (not /search). Usage: python3 roon_harvest.py index|topics OUTDIR [topic ids]"""
import json, os, re, sys, time, html, urllib.request, urllib.error
B, USER = "https://community.roonlabs.com", "jussi_laako"
mode, out = sys.argv[1], sys.argv[2]
def get(path, pause):
    wait = 30
    while True:
        time.sleep(pause)
        try:
            r = urllib.request.Request(B + path, headers={"User-Agent": "Mozilla/5.0 (research reader)"})
            return json.load(urllib.request.urlopen(r, timeout=120))
        except urllib.error.HTTPError as e:
            if e.code in (403, 404, 410): return None
            time.sleep(wait); wait = min(wait * 2, 300)
        except Exception: time.sleep(wait)
def text(c):
    c = re.sub(r"<aside class=\"quote.*?</aside>", " [quoting] ", c, flags=re.S)
    c = re.sub(r"</(p|li|h\d|div)>|<br ?/?>", "\n", c)
    return re.sub(r"\n\s*\n+", "\n", html.unescape(re.sub(r"<[^>]+>", "", c))).strip()
if mode == "index":
    f = os.path.join(out, "index.jsonl"); n = sum(1 for _ in open(f)) if os.path.exists(f) else 0
    with open(f, "a") as o:
        while True:
            d = get(f"/user_actions.json?username={USER}&filter=5&offset={n}", 1.5)
            a = (d or {}).get("user_actions", [])
            if not a: break
            for x in a: o.write(json.dumps({k: x[k] for k in ("created_at", "topic_id", "post_number", "title", "excerpt")}) + "\n")
            o.flush(); n += len(a)
    print("index", n)
else:
    f = os.path.join(out, "posts.jsonl"); done = os.path.join(out, "topics.done")
    seen = set(open(done).read().split()) if os.path.exists(done) else set()
    for t in sys.argv[3:]:
        if t in seen: continue
        p, k = 1, 0
        while True:
            d = get(f"/t/{t}.json?print=true&page={p}", 12)
            ps = (d or {}).get("post_stream", {}).get("posts", [])
            with open(f, "a") as o:
                for x in ps:
                    if x["username"] == USER:
                        k += 1; o.write(json.dumps(dict(date=x["created_at"], topic=int(t), post=x["post_number"], title=d["title"], text=text(x["cooked"]))) + "\n")
            if not ps or p * 1000 >= d["posts_count"] + 50: break
            p += 1
        open(done, "a").write(t + "\n"); print(t, d and d.get("title"), k, flush=True)
