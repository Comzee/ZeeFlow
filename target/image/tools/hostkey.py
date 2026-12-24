#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""hostkey.py DIR NAME: the SSH host key of one target, made once and kept.

Writes DIR/dropbear_ed25519_host_key (dropbear's own file format, goes into the image; private) and DIR/known_hosts (one line,
`NAME ssh-ed25519 <key>`: with it zf-update knows the board from any other). Does nothing when both are there: an image with a new key
would be a stranger to your PC. ssh-keygen makes the pair.
"""
import base64
import os
import struct
import subprocess
import sys


def main():
    d, name = sys.argv[1], sys.argv[2]
    os.makedirs(d, mode=0o700, exist_ok=True)
    if all(os.path.exists(os.path.join(d, f)) for f in ("dropbear_ed25519_host_key", "known_hosts")):
        return
    tmp = os.path.join(d, "openssh_key")
    for f in (tmp, tmp + ".pub"):
        if os.path.exists(f):
            os.unlink(f)
    subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", name, "-f", tmp], check=True)
    with open(tmp) as f:
        blob = base64.b64decode("".join(ln for ln in f.read().splitlines() if not ln.startswith("-----")))
    assert blob.startswith(b"openssh-key-v1\0"), "not an OpenSSH private key"
    pos = 15

    def string():
        nonlocal pos
        n, = struct.unpack_from(">I", blob, pos)
        pos += 4 + n
        return blob[pos - n:pos]
    assert string() == b"none" and string() == b"none", "the key is encrypted"
    string()
    pos += 4                                  # number of keys
    string()                                  # the public key
    priv = string()
    blob, pos = priv, 8                       # two check integers
    assert string() == b"ssh-ed25519"
    pub, sec = string(), string()
    assert len(pub) == 32 and len(sec) == 64 and sec[32:] == pub
    def s(b):
        return struct.pack(">I", len(b)) + b
    fd = os.open(os.path.join(d, "dropbear_ed25519_host_key"), os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "wb") as f:
        f.write(s(b"ssh-ed25519") + s(sec[:32] + pub))
    with open(os.path.join(d, "known_hosts"), "w") as f:
        f.write(name + " ssh-ed25519 " + base64.b64encode(s(b"ssh-ed25519") + s(pub)).decode() + "\n")
    os.unlink(tmp)
    os.unlink(tmp + ".pub")


if __name__ == "__main__":
    main()
