#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""mkcpio.py STAGE OUT.cpio OUT.manifest [--node PATH MODE MAJOR MINOR]...: the image's RAM file system as one archive.

A deterministic `newc` cpio made without root from a staging directory: every entry is uid 0, gid 0, mtime
SOURCE_DATE_EPOCH, numbered in the order of the sorted paths, so the same tree gives the same bytes whoever
builds it and wherever. Regular files, directories and symlinks are taken from STAGE (their permission bits as
staged; nothing else about them: no owner, no time, no extended attribute); character device nodes cannot be
staged without root, so they come from --node. A hard link, a socket, a FIFO or a device in STAGE is an error.
OUT.manifest lists every entry (type, mode, size, sha256, path, link target), sorted, one tab-separated line each.
"""
import hashlib
import os
import stat
import sys


def entries(stage, nodes):
    out = {}
    for top, dirs, files in os.walk(stage):
        dirs.sort()
        for name in dirs + files:
            full = os.path.join(top, name)
            path = "/" + os.path.relpath(full, stage)
            st = os.lstat(full)
            if stat.S_ISLNK(st.st_mode):
                out[path] = ("slink", 0o777, os.readlink(full).encode(), (0, 0))
            elif stat.S_ISDIR(st.st_mode):
                out[path] = ("dir", stat.S_IMODE(st.st_mode), b"", (0, 0))
            elif stat.S_ISREG(st.st_mode):
                if st.st_nlink != 1:
                    sys.exit(f"mkcpio: {path} is a hard link")
                with open(full, "rb") as f:
                    out[path] = ("file", stat.S_IMODE(st.st_mode), f.read(), (0, 0))
            else:
                sys.exit(f"mkcpio: {path} is neither a file, a directory nor a symlink")
    for path, mode, major, minor in nodes:
        if path in out:
            sys.exit(f"mkcpio: {path} is in the staging tree and a --node")
        out[path] = ("chr", mode, b"", (major, minor))
    for path in out:
        parent = os.path.dirname(path)
        if parent != "/" and out.get(parent, ("",))[0] != "dir":
            sys.exit(f"mkcpio: {path}: its parent directory {parent} is not in the image")
    return out


def main():
    args = sys.argv[1:]
    if len(args) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    stage, out_cpio, out_manifest = args[:3]
    nodes, rest = [], args[3:]
    while rest:
        if rest[0] != "--node" or len(rest) < 5:
            print(__doc__, file=sys.stderr)
            return 2
        nodes.append((rest[1], int(rest[2], 8), int(rest[3]), int(rest[4])))
        rest = rest[5:]
    mtime = int(os.environ["SOURCE_DATE_EPOCH"])
    ent = entries(stage, nodes)
    bits = {"dir": 0o040000, "file": 0o100000, "slink": 0o120000, "chr": 0o020000}
    out = bytearray()

    def member(name, mode, nlink, data, ino, rdev=(0, 0)):
        raw = name.encode() + b"\0"
        fields = (ino, mode, 0, 0, nlink, mtime, len(data), 0, 0, rdev[0], rdev[1], len(raw), 0)
        out.extend(b"070701" + b"".join(b"%08X" % v for v in fields) + raw)
        out.extend(b"\0" * (-len(out) % 4))
        out.extend(data)
        out.extend(b"\0" * (-len(out) % 4))

    lines = []
    for ino, path in enumerate(sorted(ent), 1):
        kind, mode, data, rdev = ent[path]
        member(path[1:], bits[kind] | mode, 2 if kind == "dir" else 1, data, ino, rdev)
        digest = hashlib.sha256(data).hexdigest() if kind == "file" else "-"
        target = data.decode() if kind == "slink" else "-"
        lines.append(f"{kind}\t{mode:04o}\t{len(data) if kind == 'file' else 0}\t{digest}\t{path}\t{target}")
    member("TRAILER!!!", 0, 1, b"", 0)
    out.extend(b"\0" * (-len(out) % 512))
    with open(out_cpio, "wb") as f:
        f.write(out)
    with open(out_manifest, "w", encoding="utf-8") as f:
        f.write("# type\tmode\tsize\tsha256\tpath\tlink target\n")
        f.write("\n".join(lines) + "\n")
    print(f"mkcpio: {len(ent)} entries, cpio {len(out)} bytes, sha256 {hashlib.sha256(out).hexdigest()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
