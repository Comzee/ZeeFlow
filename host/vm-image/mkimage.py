#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""mkimage.py SPEC OUT.cpio OUT.manifest --variant NAME [--release KEY=VALUE ...]: write the VM's initramfs archive.

A deterministic `newc` cpio made without root: every entry is uid 0, gid 0, with the mtime of
SOURCE_DATE_EPOCH, numbered in the order of the sorted paths, so the same inputs give the same
bytes. SPEC lines (as the kernel's gen_init_cpio, the subset the image uses):

    dir   <path> <mode>
    file  <path> <source file> <mode>
    slink <path> <target>

It adds /etc/zeeflow-vm/release itself: the variant and an id that is the sha256 of the manifest of
every other entry, so a running VM can say exactly which image it is. Each --release KEY=VALUE adds a
line after those two (build.sh: `sender=fake` for an image that can only pretend to play). The manifest lists every entry:
type, mode, size, sha256 (files), path and the link target.
"""
import hashlib
import os
import re
import sys

RELEASE = "/etc/zeeflow-vm/release"


def main() -> int:
    args = sys.argv[1:]
    if len(args) < 5 or args[3] != "--variant" or (len(args) - 5) % 2 or any(a != "--release" for a in args[5::2]):
        print(__doc__, file=sys.stderr)
        return 2
    spec, out_cpio, out_manifest, variant = args[0], args[1], args[2], args[4]
    extra = args[6::2]
    for line in extra:
        key, sep, value = line.partition("=")
        if not sep or not re.fullmatch(r"[a-z_]+", key) or key in ("variant", "id") or not re.fullmatch(r"[A-Za-z0-9_.:-]+", value):
            sys.exit(f"bad --release {line!r} (key=value, a lower-case key, a plain value, not variant or id)")
    mtime = int(os.environ["SOURCE_DATE_EPOCH"])
    entries = {}  # path -> (type, mode, data)
    for n, line in enumerate(open(spec, encoding="utf-8"), 1):
        f = line.split()
        if not f or f[0].startswith("#"):
            continue
        kind, path = f[0], f[1]
        if not path.startswith("/") or path in entries or ".." in path.split("/"):
            sys.exit(f"{spec}:{n}: bad or repeated path {path}")
        if kind == "dir" and len(f) == 3:
            entries[path] = ("dir", int(f[2], 8), b"")
        elif kind == "file" and len(f) == 4:
            with open(f[2], "rb") as fh:
                entries[path] = ("file", int(f[3], 8), fh.read())
        elif kind == "slink" and len(f) == 3:
            entries[path] = ("slink", 0o777, f[2].encode())
        else:
            sys.exit(f"{spec}:{n}: cannot read line")
    if RELEASE in entries:
        sys.exit(f"{RELEASE} is written by mkimage.py")

    def manifest_lines(items):
        lines = []
        for path in sorted(items):
            kind, mode, data = items[path]
            digest = hashlib.sha256(data).hexdigest() if kind == "file" else "-"
            target = data.decode() if kind == "slink" else "-"
            size = len(data) if kind == "file" else 0
            lines.append(f"{kind}\t{mode:04o}\t{size}\t{digest}\t{path}\t{target}")
        return lines

    image_id = hashlib.sha256("\n".join(manifest_lines(entries)).encode()).hexdigest()
    entries[RELEASE] = ("file", 0o644, (f"variant={variant}\nid={image_id}\n" + "".join(f"{e}\n" for e in extra)).encode())
    for path in entries:  # every parent directory is an entry of its own
        parent = os.path.dirname(path)
        if parent != "/" and entries.get(parent, ("",))[0] != "dir":
            sys.exit(f"{path}: parent directory {parent} is not in the spec")

    type_bits = {"dir": 0o040000, "file": 0o100000, "slink": 0o120000}
    out = bytearray()

    def member(name: str, mode: int, nlink: int, data: bytes, ino: int) -> None:
        raw = name.encode() + b"\0"
        fields = (ino, mode, 0, 0, nlink, mtime, len(data), 0, 0, 0, 0, len(raw), 0)
        out.extend(b"070701" + b"".join(b"%08X" % v for v in fields) + raw)
        out.extend(b"\0" * (-len(out) % 4))
        out.extend(data)
        out.extend(b"\0" * (-len(out) % 4))

    for ino, path in enumerate(sorted(entries), 1):
        kind, mode, data = entries[path]
        member(path[1:], type_bits[kind] | mode, 2 if kind == "dir" else 1, data, ino)
    member("TRAILER!!!", 0, 1, b"", 0)
    out.extend(b"\0" * (-len(out) % 512))

    with open(out_cpio, "wb") as fh:
        fh.write(out)
    with open(out_manifest, "w", encoding="utf-8") as fh:
        fh.write(f"# host VM initramfs, variant {variant}, image id {image_id}\n")
        fh.write(f"# cpio sha256 {hashlib.sha256(out).hexdigest()} ({len(out)} bytes)\n")
        fh.write("# type\tmode\tsize\tsha256\tpath\tlink target\n")
        fh.write("\n".join(manifest_lines(entries)) + "\n")
    print(f"{variant}: image id {image_id[:16]}, {len(entries)} entries, cpio {len(out)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
