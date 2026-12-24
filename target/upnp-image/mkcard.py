#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""mkcard.py: the SD card file of the UPnP renderer image and its read-back check, without root.

  mkcard.py make  FAT CARD START DISKID     CARD = an MBR, zeros up to sector START, then FAT as the one partition (type 0x0c, FAT32 LBA;
                                            DISKID is the MBR's 8-hex-digit disk signature)
  mkcard.py check CARD START MIB BASEFAT SYSINIT keys|no-password SECRET...
                                            read CARD back and refuse it unless it is the card build.sh means to make

check: the partition table; the boot files, each the same as in BASEFAT (the unpacked base) but for the RAM system; no watchdog; the RAM
system: the renderer, the base's start lines (SYSINIT) in its start list, no receiver and no slot program, root's login as asked, every
other account locked; and that no key of a SECRET file (the base's SSH host key, its authorized keys) is anywhere on the card.
"""
import base64
import hashlib
import os
import shutil
import struct
import subprocess
import sys
import tempfile


SECTOR = 512


def make(fat, card, start, diskid):
    size = os.path.getsize(fat)
    if size % SECTOR:
        sys.exit("mkcard: the FAT image is not a whole number of sectors")
    sectors = size // SECTOR
    mbr = bytearray(SECTOR)
    mbr[440:444] = bytes.fromhex(diskid)[::-1]
    # one entry: not bootable flag needed by the Pi; CHS fields say "use LBA" (0xfe 0xff 0xff)
    mbr[446:462] = struct.pack("<B3sB3sII", 0x00, b"\xfe\xff\xff", 0x0C, b"\xfe\xff\xff", start, sectors)
    mbr[510:512] = b"\x55\xaa"
    with open(card + ".part", "wb") as out, open(fat, "rb") as src:
        out.write(mbr)
        out.truncate(start * SECTOR)
        out.seek(start * SECTOR)
        shutil.copyfileobj(src, out, 1 << 20)
    os.replace(card + ".part", card)
    print(f"mkcard: {card}: {start * SECTOR + size} bytes, partition 1 type 0x0c at sector {start}, {sectors} sectors")


def cpio_entries(data):
    """newc cpio -> {path: (mode, bytes)}"""
    out, off = {}, 0
    while True:
        if data[off:off + 6] != b"070701":
            sys.exit(f"mkcard: the initramfs is not a newc cpio at offset {off}")
        f = [int(data[off + 6 + 8 * i:off + 14 + 8 * i], 16) for i in range(13)]
        mode, fsize, nsize = f[1], f[6], f[11]
        name = data[off + 110:off + 110 + nsize - 1].decode()
        off = (off + 110 + nsize + 3) & ~3
        body = data[off:off + fsize]
        off = (off + fsize + 3) & ~3
        if name == "TRAILER!!!":
            return out
        out["/" + name] = (mode, body)


def key_needles(path):
    """byte strings that must not be on the card: a dropbear key file and its key material, or the keys of an authorized_keys file"""
    data = open(path, "rb").read()
    if os.path.basename(path) != "authorized_keys":
        # dropbear's ed25519 key file ends with the 32-byte private seed and the 32-byte public key
        return {f"the key file {path}": data, f"the private key of {path}": data[-64:-32], f"the public key of {path}": data[-32:]}
    out = {}
    for ln in data.splitlines():
        for f in ln.split():
            if f.startswith(b"AAAA") and len(f) >= 40:
                out[f"a key of {path} (base64)"] = f
                out[f"a key of {path} (raw)"] = base64.b64decode(f)[-32:]
    return out


def check(card, start, mib, basefat, sysinit, login, secrets):
    bad = []
    raw = open(card, "rb").read()
    ents = [struct.unpack("<B3sB3sII", raw[446 + 16 * i:462 + 16 * i]) for i in range(4)]
    used = [e for e in ents if e[2] != 0]
    if raw[510:512] != b"\x55\xaa" or len(used) != 1 or used[0][2] != 0x0C or used[0][4] != start or used[0][5] != mib * 2048:
        bad.append(f"the partition table is not one FAT32 (0x0c) partition at {start} of {mib} MiB: {used}")
    if len(raw) != (start + mib * 2048) * SECTOR:
        bad.append(f"the card is {len(raw)} bytes, not the partition's end")
    with tempfile.TemporaryDirectory(dir=os.path.dirname(card)) as t:
        subprocess.run(["mcopy", "-i", f"{card}@@{start * SECTOR}", "-s", "::*", t], check=True)
        have = {n: open(os.path.join(t, n), "rb").read() for n in os.listdir(t)}
    base = {n: open(os.path.join(basefat, n), "rb").read() for n in os.listdir(basefat)}
    want = set(base) - {"target.txt"} | {"zf-upnp.txt"}
    if set(have) != want:
        bad.append(f"the boot partition's files are {sorted(have)}, not {sorted(want)}")
    bad += [f"{n} is not the base's" for n in sorted(set(have) & set(base) - {"initramfs.zst"}) if have[n] != base[n]]
    for n in ("config.txt", "cmdline.txt"):
        text = b"\n".join(ln.split(b"#")[0] for ln in have.get(n, b"").splitlines()).lower()
        if b"watchdog" in text or b"wdt" in text:
            bad.append(f"{n} names a watchdog")
    cpio = subprocess.run(["zstd", "-dcq"], input=have.get("initramfs.zst", b""), check=True, capture_output=True).stdout
    ent = cpio_entries(cpio) if cpio else {}
    text = lambda p: ent.get(p, (0, b""))[1].decode()
    programs = ["/init", "/bin/busybox", "/usr/bin/mpd", "/usr/bin/upmpdcli", "/usr/bin/zf-sntp", "/usr/bin/zf-upnp", "/usr/bin/zf-upnp-run",
                "/usr/sbin/dropbear", "/usr/bin/dropbearkey", "/etc/upnp/rcS", "/etc/upnp/udhcpc.script"]
    lines = open(sysinit).read().splitlines()
    programs += [ln.split(":", 3)[3].split()[0] for ln in lines]
    files = ["/etc/upnp/mpd.conf", "/etc/upnp/upmpdcli.conf", "/etc/target/image.conf", "/etc/ssl/certs/ca-certificates.crt",
             "/usr/share/upmpdcli/description.xml", "/usr/lib/aarch64-linux-gnu/libc.so.6"]
    files += [w for ln in lines for w in ln.split() if w.endswith(".ko")]
    bad += [f"the RAM system has no {p}" for p in programs + files if p not in ent]
    bad += [f"{p} is not executable" for p in programs if p in ent and not ent[p][0] & 0o100]
    for p in ent:
        n = os.path.basename(p)
        if "host_key" in n or n in ("zeeflow-receiver", "zf-slot", "LIBS.txt", "DOCKER_ID") or (n == "authorized_keys" and login != "keys"):
            bad.append(f"the RAM system has {p}")
    tab = text("/etc/inittab").splitlines()
    ours = [f"::respawn:/usr/bin/zf-upnp-run {n}" for n in ("dropbear", "ntpd", "mpd", "upmpdcli", "trim")]
    bad += [f"/etc/inittab has no line '{ln}'" for ln in ["::sysinit:/etc/upnp/rcS"] + lines + ours if ln not in tab]
    shadow = [ln.split(":") for ln in text("/etc/shadow").splitlines()]
    if [f[1] for f in shadow if f[0] == "root"] != (["*"] if login == "keys" else [""]):
        bad.append("root's password field is not what was asked for")
    if any(f[1] not in ("*", "!") for f in shadow if f[0] != "root") or ent.get("/etc/shadow", (0, b""))[0] & 0o077:
        bad.append("/etc/shadow has another account that is not locked, or others may read it")
    if login == "keys" and not ent.get("/root/.ssh/authorized_keys", (0, b""))[1].strip():
        bad.append("nobody could log in: no authorized key")
    if [ln for ln in text("/etc/passwd").splitlines() if ln.split(":")[2] == "0"] != ["root:x:0:0:root:/root:/bin/sh"]:
        bad.append("/etc/passwd has not exactly one account with uid 0, root")
    for path in secrets:
        for what, needle in key_needles(path).items():
            if needle in raw or needle in cpio:
                bad.append(f"{what} is on the card")
    for b in bad:
        print(f"mkcard: CHECK FAILED: {b}", file=sys.stderr)
    if bad:
        return 1
    print(f"mkcard: CARD OK: 1 partition, {len(have)} boot files, {len(ent)} entries in the RAM system, login: {login}; sha256 {hashlib.sha256(raw).hexdigest()}")
    return 0


if __name__ == "__main__":
    a = sys.argv[1:]
    if len(a) == 5 and a[0] == "make":
        make(a[1], a[2], int(a[3]), a[4])
    elif len(a) >= 8 and a[0] == "check" and a[6] in ("keys", "no-password"):
        sys.exit(check(a[1], int(a[2]), int(a[3]), a[4], a[5], a[6], a[7:]))
    else:
        sys.exit(__doc__)
