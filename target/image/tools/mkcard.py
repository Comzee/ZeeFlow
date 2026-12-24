#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""mkcard.py LAYOUT P1.vfat SLOT.vfat|- OUT.img: the whole card as one file: the partition table, partition 1 and slot A ("-": left empty).
The file ends with the last thing written; slot B lies behind it and is filled by the first update."""
import re
import struct
import sys

MIB = 1 << 20


def layout(path):
    v = dict(re.findall(r"^([A-Z0-9_]+)=(\w+)", open(path).read(), re.M))
    return {k: int(x, 16 if k == "DISK_ID" else 10) for k, x in v.items()}


def table(c):
    """bytes 440 to 511 of the card: signature, four partition entries (type 0c, FAT32), 55aa. zf-slot knows the card by exactly these."""
    def entry(start, size):
        return struct.pack("<B3sB3sII", 0, b"\xfe\xff\xff", 0x0C, b"\xfe\xff\xff", start, size)
    return (struct.pack("<I", c["DISK_ID"]) + b"\0\0" + entry(c["P1_START"], c["P1_SECTORS"]) + entry(c["P2_START"], c["SLOT_SECTORS"])
            + entry(c["P3_START"], c["SLOT_SECTORS"]) + bytes(16) + b"\x55\xaa")


def main():
    conf, p1, slot, out = sys.argv[1:]
    c = layout(conf)
    with open(out, "wb") as card:
        card.write(bytes(440) + table(c))
        end = 0
        for path, start, room in ((p1, c["P1_START"], c["P1_SECTORS"]), (slot, c["P2_START"], c["SLOT_SECTORS"])):
            if path == "-":
                continue
            with open(path, "rb") as f:
                pos = start * 512
                while chunk := f.read(MIB):
                    if chunk.count(0) != len(chunk):     # leave holes for zeros
                        card.seek(pos)
                        card.write(chunk)
                    pos += len(chunk)
            if pos > (start + room) * 512:
                sys.exit(f"mkcard: {path} is larger than its partition")
            end = pos
        card.truncate(end)


if __name__ == "__main__":
    main()
