#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""elfcheck.py [--libc glibc|musl] FILE: is FILE a program the VM can run by itself? Exit 0 if so, 1 with the reason if not.

The VM holds no dynamic loader and no library, so the host program must be one self-contained x86-64 Linux
executable. Checked, from the file's own headers (no external tool):
  - ELF, 64-bit, little-endian, version 1, machine x86-64, OS ABI System V or GNU/Linux;
  - type EXEC, or DYN for a static PIE;
  - an entry point that is not zero and lies in the file-backed bytes of a loadable segment with the
    execute flag;
  - no PT_INTERP (it asks for no dynamic loader);
  - no DT_NEEDED in its dynamic section (it needs no shared library);
  - no DT_RPATH or DT_RUNPATH (a static program has no library search path; one means a dynamic link was meant);
  - every header and table it names lies inside the file;
  - with --libc: the C library it was linked with. A static glibc program carries the string GLIBC_TUNABLES (the tunables
    parser of `__libc_early_init`, in every static glibc link); a musl one never does. zeeflow-host is `--libc glibc`: under
    musl `sched_setscheduler()` always fails, and the sender's stream thread needs it. The init is `--libc musl`.
"""
import struct
import sys

PT_LOAD, PT_DYNAMIC, PT_INTERP = 1, 2, 3
PF_X = 1
DT_NULL, DT_NEEDED, DT_RPATH, DT_RUNPATH = 0, 1, 15, 29
GLIBC_MARK = b"GLIBC_TUNABLES"
OSABI = {0: "System V", 3: "GNU/Linux"}


def check(data: bytes, libc: str | None = None) -> str | None:
    """None if the program is acceptable, else the reason it is not. `libc`: "glibc" or "musl" to require that C library."""
    if len(data) < 64 or data[:4] != b"\x7fELF":
        return "not an ELF file"
    ei_class, ei_data, ei_version, ei_osabi = data[4], data[5], data[6], data[7]
    if ei_class != 2 or ei_data != 1 or ei_version != 1:
        return "not a 64-bit little-endian ELF (version 1)"
    if ei_osabi not in OSABI:
        return f"OS ABI {ei_osabi} is not System V (0) or GNU/Linux (3)"
    e_type, e_machine, _e_version, e_entry, e_phoff = struct.unpack_from("<HHIQQ", data, 16)
    e_phentsize, e_phnum = struct.unpack_from("<HH", data, 54)
    if e_machine != 0x3E:
        return f"machine {e_machine:#x} is not x86-64"
    if e_type not in (2, 3):
        return f"ELF type {e_type} is not an executable (EXEC) or a static PIE (DYN)"
    if e_phnum == 0 or e_phentsize != 56 or e_phoff + e_phnum * 56 > len(data):
        return "no usable program header table"
    segments = [struct.unpack_from("<IIQQQQQQ", data, e_phoff + i * 56) for i in range(e_phnum)]
    for p_type, _flags, p_offset, _vaddr, _paddr, p_filesz, _memsz, _align in segments:
        if p_type in (PT_LOAD, PT_DYNAMIC, PT_INTERP) and p_offset + p_filesz > len(data):
            return "a segment lies outside the file (truncated?)"
    if any(s[0] == PT_INTERP for s in segments):
        return "it asks for a dynamic loader (PT_INTERP): not a static program"
    for p_type, _flags, p_offset, _vaddr, _paddr, p_filesz, _memsz, _align in segments:
        if p_type != PT_DYNAMIC:
            continue
        for pos in range(p_offset, p_offset + p_filesz - 15, 16):
            tag, _value = struct.unpack_from("<qQ", data, pos)
            if tag == DT_NULL:
                break
            if tag == DT_NEEDED:
                return "it needs a shared library (DT_NEEDED): not a static program"
            if tag in (DT_RPATH, DT_RUNPATH):
                return "it has a library search path (DT_RPATH or DT_RUNPATH): a dynamic link was meant, not a static program"
    if e_entry == 0:
        return "its entry point is 0: a library, not a program"
    # The first instruction must be bytes of this file: inside the segment's size ON DISK (p_filesz),
    # not its size in memory. A debug-symbol file keeps the headers and has no code bytes at all.
    if not any(s[0] == PT_LOAD and s[1] & PF_X and s[3] <= e_entry < s[3] + s[5] for s in segments):
        return f"its entry point {e_entry:#x} is not inside the file-backed part of an executable loadable segment"
    if libc is not None:
        has_glibc = GLIBC_MARK in data
        if libc == "glibc" and not has_glibc:
            return "it is not linked with glibc (no GLIBC_TUNABLES in it; a musl program?)"
        if libc == "musl" and has_glibc:
            return "it is linked with glibc (GLIBC_TUNABLES is in it), not musl"
    return None


def main() -> int:
    args = sys.argv[1:]
    libc = None
    if len(args) == 3 and args[0] == "--libc" and args[1] in ("glibc", "musl"):
        libc, args = args[1], args[2:]
    if len(args) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        with open(args[0], "rb") as fh:
            reason = check(fh.read(), libc)
    except (OSError, struct.error) as e:
        reason = f"cannot be inspected ({e})"
    if reason:
        print(f"{args[0]}: {reason}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
