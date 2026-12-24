#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The host VM's Proxmox definition as code: reads a definition (vm.conf), checks it, and prints the commands. It runs nothing.

  proxmox.py create FILE   the commands that make the VM: the start hook, then `qm create`
  proxmox.py set FILE      the commands that bring an existing VM back to the definition: the hook, then `qm set`
                           (it takes effect at the VM's next `qm stop` and `qm start`)

Read what it prints, then run it as root on the Proxmox machine, for example
  ./proxmox.py create my-vm.conf > create.sh;  ssh root@192.168.1.5 sh < create.sh
`create` stops at a VM number that is taken; `set` stops at a VM with another name.

What the VM is: no disk; QEMU loads the kernel and the initramfs itself (`args`); one virtio network card without the Proxmox
firewall (it would add a second bridge to the path); `cpu: host`; no balloon, no memory merging, no NUMA, no screen, no USB tablet;
the console is serial0 (`qm terminal <vmid>`). Every thread of it stays on the CPUs named in the definition: Proxmox's `affinity`
confines the process, and the hook runs pin-vm.sh (../../pin-vm.sh, to be put in /usr/local/sbin) for each thread.
"""
import re
import shlex
import sys

HOOK_DIR = "/var/lib/vz/snippets"  # where the storage `local` keeps hook scripts
KERNEL_NAME, INITRD_NAME = "bzImage", "initramfs.cpio.zst"


class Refused(Exception):
    pass


CPULIST = r"\d{1,3}(-\d{1,3})?(,\d{1,3}(-\d{1,3})?)*"
RULES = {
    "vmid": r"[1-9]\d{2,8}",
    "name": r"[a-z][a-z0-9-]{0,40}",
    "release": r"/[A-Za-z0-9._/-]{1,200}",
    "vcpus": r"\d{1,3}( \d{1,3})*",
    "rest": r"\d{1,3}",
    "rt_vcpu": r"\d{0,2}",
    "siblings": rf"({CPULIST}( {CPULIST})*)?",
    "cpuunits": r"[1-9]\d{0,4}",
    "memory": r"[1-9]\d{2,5}",
    "bridge": r"[a-z][a-z0-9_.-]{0,14}",
    "mac": r"[0-9A-Fa-f][26AEae](:[0-9A-Fa-f]{2}){5}",
    "onboot": r"[01]",
    "append": r"[A-Za-z0-9 ._=,:/-]{1,400}",
}


def cpus_of(text: str) -> list:
    """A CPU list as the kernel writes one (`0,2-23`) -> the sorted CPUs."""
    out = set()
    for part in text.split(","):
        a, _, b = part.partition("-")
        lo, hi = int(a), int(b or a)
        if hi < lo:
            raise Refused(f"CPU range {part} runs backwards")
        out.update(range(lo, hi + 1))
    return sorted(out)


def cpulist(cpus) -> str:
    """The CPUs -> the kernel's own form (`0,2-23`)."""
    cpus, parts, i = sorted(set(cpus)), [], 0
    while i < len(cpus):
        j = i
        while j + 1 < len(cpus) and cpus[j + 1] == cpus[j] + 1:
            j += 1
        parts.append(str(cpus[i]) if i == j else f"{cpus[i]}-{cpus[j]}")
        i = j + 1
    return ",".join(parts)


def load_conf(path: str) -> dict:
    conf = {}
    with open(path, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            k, sep, v = line.partition("=")
            k, v = k.strip(), v.strip()
            if not sep or k not in RULES or k in conf:
                raise Refused(f"{path}:{n}: unknown or repeated line {line!r}")
            if not re.fullmatch(RULES[k], v):
                raise Refused(f"{path}:{n}: {k} = {v!r} is not allowed")
            conf[k] = v
    missing = sorted(set(RULES) - set(conf))
    if missing:
        raise Refused(f"{path}: missing {', '.join(missing)}")
    check(conf)
    return conf


def check(conf: dict) -> None:
    """The placement rules: one physical CPU per virtual CPU, the sender's CPU (rt_vcpu) for the sender alone, and nothing of the VM
    on the other hyperthread of that core."""
    vcpus = [int(c) for c in conf["vcpus"].split()]
    rest = int(conf["rest"])
    if len(set(vcpus)) != len(vcpus):
        raise Refused("vcpus names a physical CPU twice: two virtual CPUs would take turns on it")
    if not re.search(r"(^| )zf\.ip=\d+\.\d+\.\d+\.\d+/\d+( |$)", conf["append"]):
        raise Refused("append has no zf.ip=A.B.C.D/N: the image's init starts nothing without an address")
    if not 1 <= int(conf["cpuunits"]) <= 10000:
        raise Refused(f"cpuunits {conf['cpuunits']}: Proxmox takes 1 to 10000")
    if not conf["rt_vcpu"]:
        return
    rt = int(conf["rt_vcpu"])
    if rt >= len(vcpus):
        raise Refused(f"rt_vcpu {rt} is not a virtual CPU of this VM (0-{len(vcpus) - 1})")
    if rt == 0:
        raise Refused("rt_vcpu 0: virtual CPU 0 takes the guest's interrupts and ordinary work; the sender gets another")
    cpu = vcpus[rt]
    if rest == cpu:
        raise Refused(f"rest = {rest} is the sender's CPU: the VM's other threads must stay off it")
    for group in conf["siblings"].split():
        beside = set(cpus_of(group)) - {cpu}
        if cpu in cpus_of(group) and beside & set(vcpus + [rest]):
            raise Refused(f"CPU {cpulist(beside)} shares a core with the sender's CPU {cpu}: nothing of the VM may run there")


def hook_name(conf: dict) -> str:
    return f"{conf['name']}-{conf['vmid']}-pin.sh"


def hook_script(conf: dict) -> str:
    """Proxmox runs it at every phase of a start and stop: `<script> <vmid> <phase>`."""
    rt = f" {conf['rt_vcpu']}" if conf["rt_vcpu"] else ""
    return f"""#!/bin/sh
# Made by proxmox.py from the VM's definition: change that, not this.
[ "$1" = {conf['vmid']} ] && [ "$2" = post-start ] || exit 0
exec /usr/local/sbin/pin-vm.sh "$(cat /run/qemu-server/{conf['vmid']}.pid)" "{conf['vcpus']}" {conf['rest']}{rt}
"""


def desired(conf: dict) -> dict:
    """The VM's config, key by key, as `qm config` prints it."""
    vcpus = conf["vcpus"].split()
    d = conf["release"].rstrip("/")
    return {
        "name": conf["name"],
        "ostype": "l26",  # also leaves out the slow HPET timer
        "cpu": "host",
        "sockets": "1",
        "cores": str(len(vcpus)),
        "numa": "0",
        "affinity": cpulist([int(c) for c in vcpus + [conf["rest"]]]),
        "memory": conf["memory"],
        "balloon": "0",
        "allow-ksm": "0",
        "cpuunits": conf["cpuunits"],
        "net0": f"virtio={conf['mac'].upper()},bridge={conf['bridge']}",
        "serial0": "socket",
        "vga": "none",
        "tablet": "0",
        "onboot": conf["onboot"],
        "hookscript": f"local:snippets/{hook_name(conf)}",
        "args": f"-kernel {d}/{KERNEL_NAME} -initrd {d}/{INITRD_NAME} -append '{conf['append']}'",
    }


def commands(conf: dict, what: str) -> str:
    vmid, d = conf["vmid"], conf["release"].rstrip("/")
    options = [x for k, v in desired(conf).items() for x in (f"--{k}", v)]
    out = ["set -eu", "# run as root on the Proxmox machine",
           f"(cd {d} && sha256sum -c SHA256SUMS)",
           "[ -x /usr/local/sbin/pin-vm.sh ] || { echo 'put host/pin-vm.sh in /usr/local/sbin first' >&2; exit 1; }"]
    if what == "create":
        out.append(f"! qm config {vmid} >/dev/null 2>&1 || {{ echo 'VM {vmid} exists already' >&2; exit 1; }}")
    else:
        out.append(f"qm config {vmid} | grep -qx 'name: {conf['name']}' || {{ echo 'VM {vmid} is not {conf['name']}' >&2; exit 1; }}")
    out += [f"mkdir -p {HOOK_DIR}", f"cat > {HOOK_DIR}/{hook_name(conf)} <<'HOOK'\n{hook_script(conf)}HOOK",
            f"chmod 755 {HOOK_DIR}/{hook_name(conf)}", shlex.join(["qm", what, vmid, *options])]
    return "\n".join(out) + "\n"


def main() -> int:
    if len(sys.argv) != 3 or sys.argv[1] not in ("create", "set"):
        print(__doc__, file=sys.stderr)
        return 2
    try:
        print(commands(load_conf(sys.argv[2]), sys.argv[1]), end="")
    except (Refused, OSError) as e:
        print(f"proxmox.py: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
