# SPDX-License-Identifier: MIT
"""Builds the example program `level` and says where it is. The studies measure the crate itself through it."""
import json, os, subprocess
CRATE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

def build(crate=CRATE):
    out = subprocess.run(["cargo", "build", "--release", "-j2", "--example", "level", "--message-format=json"],
                         cwd=crate, check=True, stdout=subprocess.PIPE, text=True).stdout
    return next(j["executable"] for j in map(json.loads, out.splitlines()) if j.get("executable"))

EXE = build()
