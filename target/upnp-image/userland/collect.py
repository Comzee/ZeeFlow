#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""collect.py STAGE ROOT: gather the cross-built userland of the UPnP renderer image into ROOT, inside the build root.

ROOT gets: usr/bin/mpd, usr/bin/upmpdcli (both stripped), usr/share/upmpdcli (the renderer's description and service files only),
usr/sbin/dropbear, usr/bin/dropbearkey, usr/bin/zf-sntp (ours, static), the CA bundle, and in
usr/lib/aarch64-linux-gnu every arm64 shared library those programs name in DT_NEEDED, followed to the end, under its SONAME,
with the dynamic loader. A library that cannot be found stops the build. LIBS.txt lists what was taken and from where.
"""
import os
import shutil
import subprocess
import sys

STAGE, ROOT = sys.argv[1], sys.argv[2]
TRIPLE = "aarch64-linux-gnu"
SEARCH = [f"{STAGE}/usr/lib/{TRIPLE}", f"/usr/lib/{TRIPLE}", f"/lib/{TRIPLE}"]
LIBDIR = f"{ROOT}/usr/lib/{TRIPLE}"


def needed(path):
    out = subprocess.run([f"{TRIPLE}-readelf", "-d", path], capture_output=True, text=True, check=True).stdout
    return [ln.split("[")[1].split("]")[0] for ln in out.splitlines() if "(NEEDED)" in ln]


def find(name):
    for d in SEARCH:
        p = os.path.join(d, name)
        if os.path.exists(p):
            return os.path.realpath(p)
    sys.exit(f"collect: no arm64 library {name} in {SEARCH}")


def put(src, dst, mode, strip=False):
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(src, dst)
    if strip:
        subprocess.run([f"{TRIPLE}-strip", "--strip-unneeded", dst], check=True)
    os.chmod(dst, mode)


programs = {
    f"{STAGE}/usr/bin/mpd": "usr/bin/mpd",
    f"{STAGE}/usr/bin/upmpdcli": "usr/bin/upmpdcli",
    "/usr/sbin/dropbear": "usr/sbin/dropbear",
    "/usr/bin/dropbearkey": "usr/bin/dropbearkey",
}
for p in programs:
    kind = subprocess.run(["file", "-b", os.path.realpath(p)], capture_output=True, text=True, check=True).stdout
    if "aarch64" not in kind:
        sys.exit(f"collect: {p} is not an arm64 program: {kind}")
todo, libs = [], {}
for src, rel in programs.items():
    put(os.path.realpath(src), f"{ROOT}/{rel}", 0o755, strip=True)
    todo += needed(src)
while todo:
    name = todo.pop()
    if name in libs:
        continue
    libs[name] = find(name)
    todo += needed(libs[name])
for name, src in sorted(libs.items()):
    put(src, f"{LIBDIR}/{name}", 0o755 if name.startswith("ld-linux") else 0o644, strip=True)
if "ld-linux-aarch64.so.1" not in libs:
    sys.exit("collect: no program names the dynamic loader")
os.makedirs(f"{ROOT}/lib", exist_ok=True)
os.symlink(f"../usr/lib/{TRIPLE}/ld-linux-aarch64.so.1", f"{ROOT}/lib/ld-linux-aarch64.so.1")
os.symlink(f"../usr/lib/{TRIPLE}", f"{ROOT}/lib/{TRIPLE}")

put(f"{STAGE}/zf-sntp", f"{ROOT}/usr/bin/zf-sntp", 0o755)
put("/etc/ssl/certs/ca-certificates.crt", f"{ROOT}/etc/ssl/certs/ca-certificates.crt", 0o644)

# upmpdcli's data: what a plain UPnP AV renderer reads at start (no OpenHome radio list, no media server plugins, no web UI)
share = f"{STAGE}/usr/share/upmpdcli"
for name in sorted(os.listdir(share)):
    full = os.path.join(share, name)
    if os.path.isfile(full) and name.endswith((".xml", ".txt", ".html", ".png", ".conf-xml")):
        put(full, f"{ROOT}/usr/share/upmpdcli/{name}", 0o644)

with open(f"{ROOT}/LIBS.txt", "w") as f:
    for name, src in sorted(libs.items()):
        f.write(f"{name}\t{src}\n")
print(f"collect: {len(libs)} libraries, root {sum(os.path.getsize(os.path.join(d, x)) for d, _, fs in os.walk(ROOT) for x in fs if not os.path.islink(os.path.join(d, x))) // 1024} KiB")
