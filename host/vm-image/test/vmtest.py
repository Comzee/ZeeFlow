#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""vmtest.py: boot the host VM's image under QEMU/KVM and check it. Run by run-tests.sh.

Everything stays on this machine: the VM's network card is on QEMU's user-mode network with `restrict=on` (no route out; one port
on 127.0.0.1 forwarded to the guest's :18800), there is no tap, no bridge and no disk. Frames the guest sends are captured on the
outer side of the virtio card by QEMU's filter-dump. No root is needed (the user is in group kvm).

Arguments: --kernel FILE --debug-kernel FILE --shipped DIR --test DIR --test2 DIR --noproc DIR --misplaced DIR [--host DIR]
           --results FILE --run DIR [--only t_name[,t_name]]
  kernel:       the kernel the production images boot on
  debug-kernel: the kernel the debug images boot on (one that has printk)
The program in these images is the stand-in (standin/: it looks inside the VM and exits on command):
  shipped: its test knobs off
  test:    its test knobs on (self-report, exit)
  test2:   as test with one config comment changed (another image id; the update test)
  noproc:  the test image without its /proc directory (a mount that must fail)
  misplaced: the test image with a wrong thread placement in its config (the placement check must catch it)
  host:    an image with the real zeeflow-host (optional)
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import time

GUEST_IP = "10.0.2.15"
GUEST_MAC = "52:54:00:12:34:56"
PORT = 18800  # the control port
NET = f"zf.ip={GUEST_IP}/24 zf.gw=10.0.2.2"
# The console is the null tty, so nothing a program writes to /dev/console reaches the serial port.
PROD_APPEND = f"console=ttynull quiet loglevel=0 panic=-1 {NET}"
DEBUG_APPEND = f"console=ttyS0,115200 panic=-1 {NET}"
UID = 1000
PROGRAM_CAPS = (1 << 12) | (1 << 23)  # NET_ADMIN, SYS_NICE
SMP = 4

results = []  # (ok, name, detail)
records = []  # measurements and facts for the results file


def check(ok, name, detail=""):
    results.append((bool(ok), name, detail))
    print(("PASS  " if ok else "FAIL  ") + name + (f"  [{detail}]" if detail else ""), flush=True)
    return bool(ok)


def record(line):
    records.append(line)
    print("      " + line, flush=True)


class VM:
    def __init__(self, run_dir, name, kernel, initrd, append, mem=1024, no_reboot=False, nic=True):
        self.dir = os.path.join(run_dir, name)
        shutil.rmtree(self.dir, ignore_errors=True)
        os.makedirs(self.dir)
        self.kernel, self.initrd, self.append, self.mem, self.no_reboot = kernel, initrd, append, mem, no_reboot
        self.nic = nic
        self.proc = None
        self.qmp_sock = None
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        self.port = s.getsockname()[1]
        s.close()

    def path(self, name):
        return os.path.join(self.dir, name)

    def argv(self):
        a = ["qemu-system-x86_64", "-enable-kvm", "-cpu", "host", "-smp", str(SMP), "-m", str(self.mem),
             "-nodefaults", "-no-user-config", "-display", "none",
             "-kernel", self.kernel, "-initrd", self.initrd, "-append", self.append]
        if self.nic:
            a += ["-netdev", f"user,id=n0,restrict=on,hostfwd=tcp:127.0.0.1:{self.port}-{GUEST_IP}:{PORT}",
                  "-device", f"virtio-net-pci,netdev=n0,mac={GUEST_MAC}",
                  "-object", f"filter-dump,id=d0,netdev=n0,file={self.path('net.pcap')}"]
        a += ["-chardev", f"socket,id=s0,path={self.path('serial.sock')},server=on,wait=off,"
                         f"logfile={self.path('serial.log')},logappend=off",
             "-serial", "chardev:s0",
             "-qmp", f"unix:{self.path('qmp.sock')},server=on,wait=off"]
        if self.no_reboot:
            a.append("-no-reboot")
        return a

    def start(self):
        self.t0 = time.monotonic()
        self.proc = subprocess.Popen(self.argv(), stdout=subprocess.DEVNULL, stderr=open(self.path("qemu.err"), "w"))
        deadline = time.monotonic() + 5
        while not os.path.exists(self.path("qmp.sock")) and time.monotonic() < deadline:
            time.sleep(0.01)
        self.qmp_sock = socket.socket(socket.AF_UNIX)
        self.qmp_sock.connect(self.path("qmp.sock"))
        self.qmp_file = self.qmp_sock.makefile("rw")
        self.qmp_file.readline()
        self.events = []
        self.qmp("qmp_capabilities")
        return self

    def qmp(self, command):
        self.qmp_file.write(json.dumps({"execute": command}) + "\n")
        self.qmp_file.flush()
        while True:
            msg = json.loads(self.qmp_file.readline())
            if "event" in msg:
                self.events.append(msg["event"])
                continue
            return msg.get("return")

    def control(self, path, timeout=3.0, method="GET"):
        """One HTTP request on a new connection: (status, body)."""
        with socket.create_connection(("127.0.0.1", self.port), timeout=timeout) as s:
            s.sendall(f"{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{self.port}\r\nConnection: close\r\n\r\n".encode())
            data = b""
            while chunk := s.recv(1 << 16):
                data += chunk
        head, sep, body = data.partition(b"\r\n\r\n")
        if not sep:
            raise OSError("no complete HTTP answer")
        return int(head.split(b" ", 2)[1]), body.decode()

    def wait_control(self, timeout=30.0):
        """Seconds from QEMU's start until the control port speaks HTTP, or None. Any status counts: a real host may want a token."""
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.proc.poll() is not None:
                return None
            try:
                self.control("/v1/info", timeout=0.5)
                return time.monotonic() - self.t0
            except OSError:
                time.sleep(0.01)
        return None

    def report(self):
        return json.loads(self.control("/standin/report")[1])

    def serial_send(self, text, settle=1.0):
        """Type `text` on the serial port, then read the port for `settle` seconds (an unread
        socket fills after a few hundred one-byte writes and QEMU then holds the guest's output)."""
        with socket.socket(socket.AF_UNIX) as s:
            s.connect(self.path("serial.sock"))
            s.sendall(text.encode())
            s.settimeout(0.1)
            deadline = time.monotonic() + settle
            while time.monotonic() < deadline:
                try:
                    if not s.recv(1 << 16):
                        break
                except socket.timeout:
                    pass

    def serial_log(self):
        """What the guest wrote to its serial port. QEMU makes the file when it starts: a missing
        file is an error (FileNotFoundError), never "no output"."""
        with open(self.path("serial.log"), "rb") as f:
            return f.read()

    def wait_exit(self, timeout):
        """True if QEMU ended by itself (with -no-reboot: the guest rebooted) inside `timeout` seconds."""
        try:
            self.proc.wait(timeout=timeout)
            return True
        except subprocess.TimeoutExpired:
            return False

    def wait_serial(self, needle, timeout=20.0, since=0):
        """True when `needle` is in the serial output after byte offset `since` (an earlier run's marker does not count)."""
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if needle in self.serial_log()[since:]:
                return True
            time.sleep(0.05)
        return False

    def host_rss_kb(self):
        for line in open(f"/proc/{self.proc.pid}/status"):
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
        return 0

    def stop(self):
        if self.proc and self.proc.poll() is None:
            try:
                self.qmp_file.write('{"execute":"quit"}\n')
                self.qmp_file.flush()
            except OSError:
                pass
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        if self.qmp_sock:
            self.qmp_sock.close()

    def frames(self):
        """Ethernet frames of the capture: (dst, src, ethertype, payload). A capture that is
        missing, empty or not a pcap file is an error (CaptureError), never "no frames"."""
        return read_pcap(self.path("net.pcap"))


class CaptureError(Exception):
    pass


def read_pcap(path):
    try:
        data = open(path, "rb").read()
    except OSError as e:
        raise CaptureError(f"no capture file: {e}") from e
    if len(data) < 24 or struct.unpack("<I", data[:4])[0] != 0xA1B2C3D4 or struct.unpack("<I", data[20:24])[0] != 1:
        raise CaptureError(f"{path}: not an Ethernet pcap file ({len(data)} bytes)")
    out = []
    pos = 24
    mac = lambda b: ":".join(f"{x:02x}" for x in b)
    while pos < len(data):
        if pos + 16 > len(data):
            raise CaptureError(f"{path}: cut off inside a record header")
        _, _, incl, _ = struct.unpack("<IIII", data[pos:pos + 16])
        frame = data[pos + 16:pos + 16 + incl]
        if len(frame) != incl:
            raise CaptureError(f"{path}: cut off inside a frame")
        pos += 16 + incl
        if len(frame) >= 14:
            out.append((mac(frame[0:6]), mac(frame[6:12]), struct.unpack(">H", frame[12:14])[0], frame[14:]))
    return out


def control_frames(frames):
    """The guest's own control traffic in a capture: IPv4 TCP segments from its MAC, source port PORT."""
    hits = []
    for _dst, src, ethertype, payload in frames:
        if src != GUEST_MAC or ethertype != 0x0800 or len(payload) < 24 or payload[9] != 6:
            continue
        ihl = (payload[0] & 0x0F) * 4
        if len(payload) >= ihl + 2 and struct.unpack(">H", payload[ihl:ihl + 2])[0] == PORT:
            hits.append(payload)
    return hits


def check_recorded(vm, what):
    """The boot was really recorded: a valid capture holding the guest's answers on the control port, and a
    serial log file. Only then does "no other frame" or "0 bytes on the serial port" mean anything.
    Returns the frames, or None."""
    try:
        frames = vm.frames()
        answers = control_frames(frames)
        log_bytes = len(vm.serial_log())
    except (CaptureError, OSError) as e:
        check(False, f"{what}: the boot was recorded (capture and serial log)", str(e))
        return None
    if not check(len(answers) >= 1, f"{what}: the capture is valid and holds the guest's control traffic, the serial log exists",
                 f"{len(frames)} frames, {len(answers)} TCP segments from the guest's control port, serial log {log_bytes} bytes"):
        return None
    return frames


def check_ipv4_only(frames):
    other = [f for f in frames if f[1] == GUEST_MAC and f[2] not in (0x0800, 0x0806)]
    check(not other, "the guest sent IPv4 and ARP frames only", f"{len(frames)} frames captured in all" if not other else str([hex(f[2]) for f in other[:5]]))


def manifest(image_dir, name="initramfs"):
    """(image id, {path: (type, mode, size)}) of a built image."""
    entries, image_id = {}, None
    for line in open(os.path.join(image_dir, name + ".manifest")):
        m = re.match(r"# host VM initramfs, variant \S+, image id (\w+)", line)
        if m:
            image_id = m.group(1)
        if line.startswith("#"):
            continue
        kind, mode, size, _digest, path, _target = line.rstrip("\n").split("\t")
        entries[path] = (kind, mode, int(size))
    return image_id, entries


def distinct_ids(id1, id2):
    """Two real image ids (64 hex digits) that differ."""
    return all(isinstance(i, str) and re.fullmatch(r"[0-9a-f]{64}", i) for i in (id1, id2)) and id1 != id2


POLICY = {0: "OTHER", 1: "FIFO", 2: "RR", 3: "BATCH"}


def placement_errors(tasks, smp):
    """What is wrong with the program's thread placement, judged from the kernel's own per-thread
    view (/proc/<pid>/task/<tid>: comm, Cpus_allowed_list, policy and rt_priority of stat). The
    rule: the output thread alone on the last vCPU, SCHED_FIFO 99; the DSP workers one per middle vCPU, SCHED_BATCH; every other thread on vCPU 0,
    SCHED_OTHER. An empty list means the placement is right."""
    errors = []
    last, middle = str(smp - 1), [str(c) for c in range(1, smp - 1)]
    out = [t for t in tasks if t["comm"] == "output"]
    dsp = [t for t in tasks if t["comm"].startswith("dsp")]
    rest = [t for t in tasks if t not in out and t not in dsp]
    if len(out) != 1:
        errors.append(f"{len(out)} output threads")
    for t in out:
        if t["cpus_allowed"] != last:
            errors.append(f"output thread allowed on cpus {t['cpus_allowed']}, not {last} only")
        if (t["policy"], t["rt_priority"]) != (1, 99):
            errors.append(f"output thread is {POLICY.get(t['policy'], t['policy'])} {t['rt_priority']}, not FIFO 99")
    if sorted(t["cpus_allowed"] for t in dsp) != middle:
        errors.append(f"DSP workers allowed on cpus {sorted(t['cpus_allowed'] for t in dsp)}, not one each on {middle}")
    for t in dsp:
        if t["policy"] != 3:
            errors.append(f"{t['comm']} is {POLICY.get(t['policy'], t['policy'])}, not BATCH")
    if not rest:
        errors.append("no main thread seen")
    for t in rest:
        if t["cpus_allowed"] != "0" or t["policy"] != 0:
            errors.append(f"{t['comm']} (tid {t['tid']}) allowed on cpus {t['cpus_allowed']}, {POLICY.get(t['policy'], t['policy'])}: not vCPU 0, OTHER")
    for t in dsp + rest:
        if last in cpus_of(t["cpus_allowed"]):
            errors.append(f"{t['comm']} may run on the output thread's vCPU {last}")
    return errors


def cpus_of(text):
    """'0-2,5' -> {'0','1','2','5'}"""
    out = set()
    for part in text.split(","):
        if "-" in part:
            a, b = part.split("-")
            out.update(str(c) for c in range(int(a), int(b) + 1))
        elif part:
            out.add(part)
    return out


def release_id(rep):
    return dict(l.split("=", 1) for l in rep["release"].split("\n") if "=" in l).get("id")


def status_field(rep, key):
    for line in rep["proc_status"].split("\n"):
        if line.startswith(key + ":"):
            return line.split(":", 1)[1].strip()
    return None


def meminfo(rep, key):
    for line in rep["meminfo"].split("\n"):
        if line.startswith(key + ":"):
            return int(line.split()[1])
    return None


def exit_program(vm):
    try:
        vm.control("/standin/exit", timeout=2, method="POST")
    except OSError:
        pass


# ---- the tests ---------------------------------------------------------------------------------------

def t_standin_shipped(a):
    """The stand-in image with its test knobs off: boots with no disk, the control port answers, the knobs are shut."""
    print("== stand-in image, test knobs off")
    vm = VM(a.run, "standin-shipped", a.kernel, os.path.join(a.shipped, "initramfs.cpio.zst"), PROD_APPEND).start()
    try:
        argv = vm.argv()
        check(not any(x in argv for x in ("-drive", "-hda", "-cdrom", "-blockdev")), "QEMU is started with no disk option")
        up = vm.wait_control()
        if not check(up is not None, "boots from kernel + initramfs; the control port answers", f"{up:.2f} s after QEMU start" if up else vm.serial_log()[-300:].decode(errors="replace")):
            return
        record(f"production image: the control port answered {up:.2f} s after QEMU start")
        code, info = vm.control("/v1/info")
        record("GET /v1/info -> " + info.strip())
        check(code == 200 and json.loads(info)["image"] == manifest(a.shipped)[0], "/v1/info names the image: its id is the manifest's")
        code, state = vm.control("/v1/status")
        check(code == 200 and json.loads(state)["state"] == "stopped", "/v1/status answers stopped", state.strip())
        check(vm.qmp("query-block") == [], "QMP query-block: the VM has no block device")
        check(vm.control("/standin/report")[0] == 404 and vm.control("/standin/exit", method="POST")[0] == 404, "with its test knobs off the stand-in refuses report and exit")
        check(vm.control("/v1/transport", method="POST")[0] == 404, "an unknown request is refused")
        vm.serial_send("\n\nid\necho MARK-$((6*7))\n")
    finally:
        vm.stop()
    frames = check_recorded(vm, "stand-in image")
    if frames is None:
        return
    check_ipv4_only(frames)
    check(len(vm.serial_log()) == 0, "production: nothing on the serial port, input included", f"{len(vm.serial_log())} bytes")


def t_production(a):
    """The production image with the stand-in's self-report on: what the VM is from the program's seat."""
    print("== production image, stand-in test knobs on")
    image_id, entries = manifest(a.test)
    vm = VM(a.run, "production", a.kernel, os.path.join(a.test, "initramfs.cpio.zst"), PROD_APPEND).start()
    try:
        up = vm.wait_control()
        if not check(up is not None, "boots; the control port answers"):
            return
        rep = vm.report()
        json.dump(rep, open(vm.path("report.json"), "w"), indent=1)
        check(rep["variant"] == "production" and release_id(rep) == image_id, "the running image is the built one (id in /etc/zeeflow-vm/release = manifest id)", image_id[:16])

        # identity and privilege (the init hands the program its capabilities)
        caps = {k: int(status_field(rep, k), 16) for k in ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb")}
        check(rep["uid"] == UID and rep["gid"] == UID and status_field(rep, "Groups") == "", f"the program runs as uid/gid {UID}, no extra groups")
        check(all(v == PROGRAM_CAPS for v in caps.values()), "program holds exactly CAP_NET_ADMIN, CAP_SYS_NICE (permitted, effective, bounding, ambient)", f"{PROGRAM_CAPS:#x}")
        check(status_field(rep, "NoNewPrivs") == "1", "program has no_new_privs")
        check(rep["stdio"] == ["/dev/null"] * 3, "program's stdin/stdout/stderr are /dev/null")

        # threads, read from /proc/<program>/task/* in the guest
        tasks = rep["tasks"]
        errors = placement_errors(tasks, SMP)
        check(not errors, f"thread placement: output thread SCHED_FIFO 99 alone on vCPU {SMP - 1}, DSP workers SCHED_BATCH one each on vCPUs 1-{SMP - 2}, the rest on vCPU 0",
              "; ".join(errors) if errors else " ".join(f"{t['comm']}:cpu{t['cpus_allowed']}:{POLICY.get(t['policy'], t['policy'])}" for t in sorted(tasks, key=lambda t: t["tid"])))
        check(all(t["setup_errno"] == 0 for t in rep["threads"]), "the program's own affinity and policy calls all succeeded")
        check(rep["sched_rt_runtime_us"] == "-1", "real-time throttling is off (sched_rt_runtime_us=-1)")
        check(rep["mlockall_errno"] == 0, "mlockall(MCL_CURRENT|MCL_FUTURE) succeeded")
        record(f"guest: cpus online {rep['cpus_online']}, clocksource {rep['clocksource']}, kernel command line: {rep['cmdline']}")

        # network
        check(f"|-- {GUEST_IP}\n" in rep["fib_trie"] or f"{GUEST_IP}" in rep["fib_trie"], f"IPv4 address {GUEST_IP} from the kernel command line is on the NIC")
        check(rep["if_inet6"].strip() == "", "no IPv6 address, the loopback's included", rep["if_inet6"])
        listen = [l.split()[1] for l in rep["net_tcp"].split("\n")[1:] if l.split()[3:4] == ["0A"]]
        listen6 = [l.split()[1] for l in rep["net_tcp6"].split("\n")[1:] if l.split()[3:4] == ["0A"]]
        udp = [l for l in (rep["net_udp"] + rep["net_udp6"]).split("\n") if l and not l.lstrip().startswith("sl")]
        check(listen == [f"00000000:{PORT:04X}"] and not listen6, f"the only TCP listener is 0.0.0.0:{PORT}", f"{listen} {listen6}")
        check(not udp, "no UDP socket")

        # no shell, nothing else running, nothing writable
        procs = [(p["pid"], p["cmdline"]) for p in rep["user_processes"]]
        check(len(procs) == 2 and procs[0] == (1, "/init") and procs[1][1] == "/host/zeeflow-host --config /etc/zeeflow/host.toml",
              "the only user processes are /init (PID 1) and the program", str(procs))
        mounts = {l.split()[1]: (l.split()[2], l.split()[3].split(",")) for l in rep["mounts"].split("\n") if l}
        check(sorted(mounts) == ["/", "/dev", "/proc", "/sys"], "mounts are /, /dev, /proc, /sys and nothing else", " ".join(f"{k}:{v[0]}" for k, v in sorted(mounts.items())))
        check("ro" in mounts["/"][1] and "ro" in mounts["/sys"][1], "the RAM root and /sys are mounted read-only", f"/ {','.join(mounts['/'][1])}")
        check(rep["block_devices"] == [], "the guest sees no block device (/sys/block is empty)")
        check(all(v.startswith("refused") for v in rep["write_probes"].values()), "the program can create a file nowhere", json.dumps(rep["write_probes"]))
        seen = {}
        for line in rep["files"]:
            f = line.split(" ")
            if f[0].endswith("/"):
                seen[f[0].rstrip("/") or "/"] = ("dir",)
            else:
                seen[f[0]] = ("file", int(f[2]))
        want = {p: (("dir",) if e[0] == "dir" else ("file", e[2])) for p, e in entries.items()}
        # The kernel's own built-in initramfs adds an empty /root (and /dev/console, under the /dev mount).
        kernel_made = {"/root": ("dir",)}
        extra = {p: v for p, v in seen.items() if p not in want and kernel_made.get(p) != v}
        missing = {p: v for p, v in want.items() if seen.get(p) != v}
        check(not extra and not missing, "the files in the running VM are exactly the manifest's (plus the kernel's own empty /root)",
              f"{len(seen)} entries" if not extra and not missing else f"extra {extra} missing {missing}")
        execs = sorted(p for p, e in entries.items() if e[0] == "file" and int(e[1], 8) & 0o111)
        check(execs == ["/host/zeeflow-host", "/init"], "the image's only executables are /init and /host/zeeflow-host", " ".join(execs))
        check(rep["config"].get("control.listen") == f"0.0.0.0:{PORT}" and rep["config"].get("threads.output_cpu") == "last" and rep["config"].get("standin.audit") == "true",
              "the program read the config inside the image", f"{len(rep['config'])} keys from {rep['config_path']}")

        vm.serial_send("\n\nid\necho MARK-$((6*7))\n")
        check(len(vm.serial_log()) == 0, "production: nothing on the serial port, input included", f"{len(vm.serial_log())} bytes")

        # memory and boot time
        total, free, avail = meminfo(rep, "MemTotal"), meminfo(rep, "MemFree"), meminfo(rep, "MemAvailable")
        record(f"boot time: program started {rep['uptime_at_start'].split()[0]} s after the kernel's clock began; the control port answered {up:.2f} s after QEMU start (-m {vm.mem}, {SMP} vCPUs)")
        record(f"guest memory (kB) with -m {vm.mem}: MemTotal {total}, MemFree {free}, MemAvailable {avail}, in use {total - avail}; "
               f"program (stand-in) VmRSS {status_field(rep, 'VmRSS')}, Mlocked {meminfo(rep, 'Mlocked')} kB")
        record(f"host: QEMU process RSS {vm.host_rss_kb()} kB")
    finally:
        vm.stop()
    frames = check_recorded(vm, "production image")
    if frames is None:
        return
    check_ipv4_only(frames)


def t_prod_console(a):
    """Production with a serial console on the kernel command line: still no shell behind it."""
    print("== production image booted with console=ttyS0")
    vm = VM(a.run, "prod-console", a.kernel, os.path.join(a.test, "initramfs.cpio.zst"), "console=ttyS0,115200 " + PROD_APPEND).start()
    try:
        if not check(vm.wait_control() is not None, "boots; the control port answers"):
            return
        before = len(vm.serial_log())
        vm.serial_send("\n\nid\necho MARK-$((6*7))\n", settle=1.5)
        log = vm.serial_log()
        check(b"MARK-42" not in log and len(log) == before, "keystrokes on the serial console get no answer: no shell, no getty", f"{before} bytes before, {len(log)} after")
    finally:
        vm.stop()


def t_restart(a):
    """Restart policy: a program exit is a restart in place; five inside a minute reboot the VM."""
    print("== restart policy")
    vm = VM(a.run, "restart", a.kernel, os.path.join(a.test, "initramfs.cpio.zst"), PROD_APPEND).start()
    try:
        if not check(vm.wait_control() is not None, "boots; the control port answers"):
            return
        first = vm.report()
        t = time.monotonic()
        exit_program(vm)
        vm.t0 = t
        back = vm.wait_control(10)
        second = vm.report() if back else {}
        check(back is not None and second.get("pid") != first["pid"] and float(second["uptime_now"].split()[0]) > float(first["uptime_now"].split()[0]),
              "program exit -> restarted in place by init (new pid, same boot)", f"pid {first['pid']} -> {second.get('pid')}, control back after {back:.2f} s" if back else "")
        if back:
            record(f"program restart in place: control answers again {back:.2f} s after the exit")
        for _ in range(3):
            exit_program(vm)
            if vm.wait_control(10) is None:
                check(False, "program restarts after each exit")
                return
        before = float(vm.report()["uptime_now"].split()[0])
        t = time.monotonic()
        exit_program(vm)  # the fifth exit inside the window
        vm.t0 = t
        time.sleep(0.3)
        back = vm.wait_control(30)
        after = vm.report() if back else {}
        vm.qmp("query-status")
        check(back is not None and float(after["uptime_now"].split()[0]) < before and "RESET" in vm.events,
              "fifth exit inside 60 s -> the VM reboots and comes back", f"uptime {before:.1f} s -> {after.get('uptime_now', '?').split()[0]} s, QMP events {sorted(set(vm.events))}, control back after {back:.2f} s" if back else str(vm.events))
        if back:
            record(f"VM reboot by the restart policy: control answers again {back:.2f} s after the fifth exit")
    finally:
        vm.stop()


def t_debug(a):
    """The debug variant on the debug kernel: kernel, init and program log on the console, a shell on the serial port, a writable /tmp."""
    print("== debug image (debug kernel)")
    vm = VM(a.run, "debug", a.debug_kernel, os.path.join(a.test, "initramfs-debug.cpio.zst"), DEBUG_APPEND).start()
    try:
        if not check(vm.wait_control() is not None, "boots; the control port answers"):
            return
        rep = vm.report()
        check(rep["variant"] == "debug" and release_id(rep) == manifest(a.test, "initramfs-debug")[0], "the running image is the debug build")
        vm.wait_serial(b"[standin] up:")
        vm.wait_serial(b"Run /init as init process", 10)  # the kernel's console output is flushed on its own schedule, after the init's
        log = vm.serial_log().decode(errors="replace").replace("\r", "")
        # Each source by a line only it writes: the kernel's printk (timestamp, its own boot
        # messages), the init's "[init <uptime>]" lines, the program's stderr. The console is shared, so a kernel message can land inside
        # another source's line: the kernel's lines are found anywhere in a line, then cut out of the log before the others are matched.
        kernel = re.findall(r"\[ *\d+\.\d+\] [^\n]*?(?:Linux version|Run /init as init process)", log)
        log = re.sub(r"\[ *\d+\.\d+\] [^\n]*\n", "", log)
        # (the shell's prompt and the program write to the same console, so a line may not start at the margin)
        init = re.findall(r"\[init \d+\.\d+\] (?:host VM init, debug variant|network: \w+ up|debug shell: pid \d+ on \S+|program: started pid \d+)", log)
        # (the program's line can follow the shell's prompt on the same console line)
        program = re.findall(r"\[standin\] up: control \S+, \d+ dsp workers on cpus .*$", log, re.M)
        check(len(kernel) >= 2, "console shows the kernel's log (printk: version line and the hand-over to /init)", " | ".join(k.strip()[:70] for k in kernel[:2]))
        check(len(set(i.split("] ")[1].split(" ")[0] for i in init)) >= 3, "console shows the init's log lines", " | ".join(i.strip() for i in init)[:240])
        check(len(program) == 1, "console shows the program's log line (its stderr)", program[0].strip()[:120] if program else "")
        # Answers that are not in the typed text: arithmetic done by the shell, a pattern written
        # so that it does not match itself.
        before = len(vm.serial_log())
        vm.serial_send("echo MARK-$((6*7)); grep '/tmp tmpf[s]' /proc/mounts; echo payload > /tmp/w && echo TMP-$((40+2))-$(cat /tmp/w)\n", settle=1.5)
        out = vm.serial_log()[before:]
        check(b"MARK-42" in out, "serial shell answers (busybox sh on ttyS0)")
        mount = re.search(rb"^tmpfs /tmp tmpfs (rw\S*)", out, re.M)
        check(mount is not None, "debug: /tmp is a tmpfs mounted read-write", mount.group(0).decode() if mount else "")
        check(b"TMP-42-payload" in out, "debug: a file written to /tmp reads back")
        caps = int(status_field(rep, "CapEff"), 16)
        check(rep["uid"] == UID and caps == PROGRAM_CAPS, "debug: the program runs with the same identity and capabilities as in production")
    finally:
        vm.stop()


def startup_refused(a, name, image, kernel, append, reason, nic=True, timeout=25):
    """Boots a VM whose startup must fail: QEMU has to end by the guest's reboot (-no-reboot),
    the control port must never answer, and on a debug image the console names the reason and
    shows no program start. Returns the serial log."""
    vm = VM(a.run, name, kernel, image, append, no_reboot=True, nic=nic).start()
    try:
        answered = False
        deadline = time.monotonic() + timeout
        while vm.proc.poll() is None and time.monotonic() < deadline:
            if nic:
                try:
                    vm.control("/v1/info", timeout=0.3)
                    answered = True
                except OSError:
                    pass
            time.sleep(0.1)
        ended = vm.proc.poll() is not None
        log = vm.serial_log().decode(errors="replace").replace("\r", "")
    finally:
        vm.stop()
    took = time.monotonic() - vm.t0
    ok = ended and not answered
    detail = f"QEMU ended after {took:.1f} s" if ended else f"still running after {timeout} s"
    if reason is not None:
        # The kernel's printk can land inside a line the init is writing (both write the same
        # port): take the kernel's lines out, which joins the init's line again.
        log = re.sub(r"\[ *\d+\.\d{6}\] [^\n]*\n", "", log)
        line = re.search(r"^\[init [\d.]*\] startup failure: (.*)$", log, re.M)
        ok = ok and line is not None and reason in line.group(1) and "program: started" not in log
        detail += "; " + (line.group(0).strip()[:150] if line else "no startup-failure line") + ("; PROGRAM STARTED" if "program: started" in log else "")
    return ok, detail


def t_bad_network(a):
    """No usable IPv4 address (missing, empty, wrong), a wrong gateway, or a network that cannot be set up: no program, the VM reboots."""
    print("== network settings: a missing, empty or invalid address is refused")
    debug = os.path.join(a.test, "initramfs-debug.cpio.zst")
    prod = os.path.join(a.test, "initramfs.cpio.zst")
    base = "console=ttyS0,115200 panic=-1 "
    cases = [
        ("net-empty", "zf.ip= zf.gw=10.0.2.2", "network settings: no IPv4 address", "an explicitly empty zf.ip="),
        ("net-omitted", "", "network settings: no IPv4 address", "no address at all (the control port is IPv4)"),
        ("net-prefix33", f"zf.ip={GUEST_IP}/33 zf.gw=10.0.2.2", "network settings: ip", "an address with prefix /33"),
        ("net-badip", "zf.ip=10.0.2/24", "network settings: ip", "an address that is not A.B.C.D/N"),
        ("net-badgw", f"zf.ip={GUEST_IP}/24 zf.gw=10.0.2", "network settings: gw", "a gateway that is not an address"),
        ("net-gw-offlink", f"zf.ip={GUEST_IP}/24 zf.gw=192.168.77.1", "network: default route", "a gateway the address cannot reach (the route is refused)"),
        ("net-noif", f"zf.ip={GUEST_IP}/24 zf.if=eth9", "network: no interface 'eth9'", "an interface name that does not exist"),
    ]
    for name, words, reason, what in cases:
        ok, detail = startup_refused(a, name, debug, a.debug_kernel, base + words, reason, timeout=40)
        check(ok, f"debug image, {what}: the program is not started and the VM reboots", detail)
    ok, detail = startup_refused(a, "net-nonic", debug, a.debug_kernel, base + NET, "network: no network interface", nic=False, timeout=40)
    check(ok, "debug image, a VM with no NIC: the program is not started and the VM reboots", detail)
    ok, detail = startup_refused(a, "net-prefix33-prod", prod, a.kernel, f"console=ttynull quiet loglevel=0 panic=-1 zf.ip={GUEST_IP}/33 zf.gw=10.0.2.2", None)
    check(ok, "production image, prefix /33: the control port never answers and the VM reboots", detail)

    ok, detail = startup_refused(a, "net-empty-prod", prod, a.kernel, "console=ttynull quiet loglevel=0 panic=-1 zf.ip= zf.gw=10.0.2.2", None)
    check(ok, "production image, an empty zf.ip=: the control port never answers and the VM reboots", detail)


def t_bad_mount(a):
    """A required mount that fails (the image has no /proc directory): no program, the VM reboots."""
    print("== a failed mount")
    ok, detail = startup_refused(a, "noproc-debug", os.path.join(a.noproc, "initramfs-debug.cpio.zst"), a.debug_kernel, DEBUG_APPEND, "mount /proc")
    check(ok, "debug image without /proc: the program is not started and the VM reboots", detail)
    ok, detail = startup_refused(a, "noproc-prod", os.path.join(a.noproc, "initramfs.cpio.zst"), a.kernel, PROD_APPEND, None)
    check(ok, "production image without /proc: the control port never answers and the VM reboots", detail)


def t_control_limits(a):
    """Idle control connections cannot use the guest up: at most 8 are served, and an idle one is dropped at its deadline."""
    print("== control connections: cap and deadlines")
    vm = VM(a.run, "limits", a.kernel, os.path.join(a.test, "initramfs.cpio.zst"), PROD_APPEND, mem=128).start()
    socks = []
    try:
        if not check(vm.wait_control() is not None, "boots; the control port answers"):
            return
        first = vm.report()
        cap = int(first["control_max_clients"])
        idle = int(first["config"]["control.idle_timeout_s"])
        t_first = time.monotonic()
        for _ in range(3 * cap):
            socks.append(socket.create_connection(("127.0.0.1", vm.port), timeout=3))
        t0 = time.monotonic()  # the last connection is open: every idle deadline is counted from before here
        time.sleep(0.5)
        if not check(time.monotonic() - t_first < idle - 1, "the connections were opened well inside the idle time", f"{t0 - t_first:.1f} s of {idle} s"):
            return

        def closed_by_guest(sock):
            sock.setblocking(False)
            try:
                return sock.recv(16) == b""
            except BlockingIOError:
                return False
            except OSError:
                return True

        closed = sum(closed_by_guest(s) for s in socks)
        check(closed == len(socks) - cap, f"of {3 * cap} idle connections the program keeps {cap} and closes the rest at once", f"{closed} closed 0.5 s after the last was opened")
        while time.monotonic() - t0 < idle + 2.5:
            time.sleep(0.1)
        closed = sum(closed_by_guest(s) for s in socks)
        check(closed == len(socks), f"the {cap} idle connections are dropped at the idle deadline ({idle} s in the test image)", f"{closed} of {len(socks)} closed {time.monotonic() - t0:.1f} s after opening")
        rep = vm.report()
        threads = int(status_field(rep, "Threads"))
        check(rep["control_clients"] == 1 and rep["control_refused"] >= len(socks) - cap and threads <= SMP + 1,
              "afterwards the program answers, holds one client and no leftover thread",
              f"clients {rep['control_clients']}, refused {rep['control_refused']}, threads {threads} (main + {SMP - 2} dsp + output + this client)")
        grown = meminfo(rep, "Mlocked") - meminfo(first, "Mlocked")
        check(grown < 1024, "locked memory did not grow", f"Mlocked {meminfo(first, 'Mlocked')} -> {meminfo(rep, 'Mlocked')} kB with -m {vm.mem}")
    finally:
        for sock in socks:
            sock.close()
        vm.stop()


def t_placement(a):
    """A planted wrong placement (the image's config puts the output thread on vCPU 0 and workers on every vCPU) is caught."""
    print("== thread placement: a planted wrong one is caught")
    vm = VM(a.run, "misplaced", a.kernel, os.path.join(a.misplaced, "initramfs.cpio.zst"), PROD_APPEND).start()
    try:
        if not check(vm.wait_control() is not None, "boots; the control port answers"):
            return
        rep = vm.report()
        check(rep["config"].get("threads.output_cpu") == "0" and rep["config"].get("threads.worker_cpus") == f"0-{SMP - 1}",
              "the image under test is the one with the planted placement", f"output_cpu={rep['config'].get('threads.output_cpu')} worker_cpus={rep['config'].get('threads.worker_cpus')}")
        errors = placement_errors(rep["tasks"], SMP)
        wanted = ["output thread allowed on cpus 0", "DSP workers allowed on cpus", "may run on the output thread's vCPU"]
        check(all(any(w in e for e in errors) for w in wanted), "the placement check reports the misplaced output thread and the misplaced workers", "; ".join(errors)[:300])
    finally:
        vm.stop()


def t_harness(a):
    """The harness itself: an unrecorded boot, equal images or a mistyped test name cannot pass."""
    print("== harness self-checks")
    d = os.path.join(a.run, "harness")
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)

    def raises(exc, fn, *args):
        try:
            fn(*args)
        except exc:
            return True
        return False

    empty, junk, cut = (os.path.join(d, n) for n in ("empty.pcap", "junk.pcap", "cut.pcap"))
    open(empty, "wb").close()
    open(junk, "wb").write(b"x" * 64)
    open(cut, "wb").write(struct.pack("<IHHiIII", 0xA1B2C3D4, 2, 4, 0, 0, 65535, 1) + struct.pack("<IIII", 0, 0, 60, 60) + b"\0" * 10)
    check(all(raises(CaptureError, read_pcap, p) for p in (os.path.join(d, "missing.pcap"), empty, junk, cut)),
          "a missing, empty, garbage or cut-off capture is an error, not zero frames")
    header_only = os.path.join(d, "header.pcap")
    open(header_only, "wb").write(struct.pack("<IHHiIII", 0xA1B2C3D4, 2, 4, 0, 0, 65535, 1))
    check(read_pcap(header_only) == [] and control_frames([]) == [], "a capture with no guest control traffic is told apart (no frames, no control segments)")
    ghost = VM(a.run, "harness-ghost", a.kernel, "none", "")
    check(raises(FileNotFoundError, ghost.serial_log), "a missing serial log is an error, not zero bytes")
    check(not distinct_ids("a" * 64, "a" * 64) and not distinct_ids(None, "b" * 64) and distinct_ids("a" * 64, "b" * 64),
          "the update test's precondition refuses equal or missing image ids")
    good = [{"tid": 1, "comm": "main", "cpus_allowed": "0", "policy": 0, "rt_priority": 0},
            {"tid": 2, "comm": "dsp1", "cpus_allowed": "1", "policy": 3, "rt_priority": 0},
            {"tid": 3, "comm": "dsp2", "cpus_allowed": "2", "policy": 3, "rt_priority": 0},
            {"tid": 4, "comm": "output", "cpus_allowed": "3", "policy": 1, "rt_priority": 99},
            {"tid": 5, "comm": "control", "cpus_allowed": "0", "policy": 0, "rt_priority": 0}]

    def changed(index, **fields):
        return [dict(t, **fields) if i == index else t for i, t in enumerate(good)]

    wrong = [changed(3, cpus_allowed="0-3"), changed(3, cpus_allowed="2"), changed(3, policy=0, rt_priority=0), changed(3, rt_priority=1),
             changed(1, cpus_allowed="0-3"), changed(1, cpus_allowed="2"), changed(2, policy=0), changed(0, cpus_allowed="0-3"),
             changed(4, cpus_allowed="3"), changed(4, policy=1, rt_priority=99), good[:3] + good[4:], good[:1] + good[2:], good[1:4]]
    check(placement_errors(good, 4) == [] and all(placement_errors(w, 4) for w in wrong),
          "the placement check accepts the right placement and names each of 13 wrong ones")
    check(raises(ValueError, select_tests, "t_typo") and raises(ValueError, select_tests, "t_debug,t_typo") and raises(ValueError, select_tests, ",")
          and [t.__name__ for t in select_tests("t_debug")] == ["t_debug"] and len(select_tests("")) == len(TESTS),
          "--only with an unknown name or an empty selection is refused")


def t_update(a):
    """An update is two files and a new QEMU process: a reset of the guest keeps the old image. """
    print("== update: replace the file, restart the VM")
    id1, _ = manifest(a.test)
    id2, _ = manifest(a.test2)
    if not check(distinct_ids(id1, id2), "the update test has two different images (A and B have different ids)", f"A {str(id1)[:16]} B {str(id2)[:16]}"):
        return
    live = os.path.join(a.run, "update-initramfs.cpio.zst")
    shutil.copyfile(os.path.join(a.test, "initramfs.cpio.zst"), live)
    vm = VM(a.run, "update-1", a.kernel, live, PROD_APPEND).start()
    try:
        if not check(vm.wait_control() is not None and image_of(vm) == id1, "VM runs image A", id1[:16]):
            return
        tmp = live + ".new"
        shutil.copyfile(os.path.join(a.test2, "initramfs.cpio.zst"), tmp)
        os.replace(tmp, live)  # the update: the file is replaced while the VM runs
        check(image_of(vm) == id1, "replacing the file does not touch the running VM")
        vm.qmp("system_reset")  # a reboot from the guest's side: the same QEMU process
        time.sleep(0.3)
        up = vm.wait_control(30)
        rid = image_of(vm) if up else None
        check(up is not None and "RESET" in vm.events and rid == id1, "a reset of the guest still runs image A (QEMU keeps the files it loaded at start)", f"after reset: {str(rid)[:16]}")
    finally:
        vm.stop()
    vm = VM(a.run, "update-2", a.kernel, live, PROD_APPEND).start()
    try:
        up = vm.wait_control()
        check(up is not None and image_of(vm) == id2, "a new QEMU process (stop + start) runs image B", id2[:16])
        if up:
            record(f"update: stop + start of the VM, control answers {up:.2f} s after the new QEMU process starts")
    finally:
        vm.stop()


def t_memory(a):
    """How little RAM the image boots in (a record; the real program then holds whole tracks: host/sizing.md)."""
    print("== memory")
    booted = []
    for mem in (2048, 1024, 512, 384, 256, 192, 128):
        vm = VM(a.run, f"mem-{mem}", a.kernel, os.path.join(a.shipped, "initramfs.cpio.zst"), PROD_APPEND, mem=mem, no_reboot=True).start()
        try:
            up = vm.wait_control(20)
            if up is None:
                record(f"-m {mem}: does not come up")
                break
            booted.append(mem)
            record(f"-m {mem}: up in {up:.2f} s, host RSS of QEMU {vm.host_rss_kb() // 1024} MB")
        finally:
            vm.stop()
    check(2048 in booted, "the image boots with 2048 MB", f"smallest tried that boots: {min(booted) if booted else '-'} MB")


def image_of(vm):
    """The image id the program itself reports in /v1/info, or None."""
    try:
        return json.loads(vm.control("/v1/info")[1]).get("image")
    except ValueError:
        return None


def t_host(a):
    """The real zeeflow-host in the image (only with --host): it starts, its port answers, it goes on running, and production stays silent."""
    print("== zeeflow-host")
    vm = VM(a.run, "host", a.kernel, os.path.join(a.host, "initramfs.cpio.zst"), PROD_APPEND, mem=2048).start()
    try:
        up = vm.wait_control()
        if not check(up is not None, "production image with zeeflow-host: boots, the control port answers", f"{up:.2f} s after QEMU start" if up else ""):
            return
        record("zeeflow-host: GET /v1/info -> %s %s" % vm.control("/v1/info"))
        time.sleep(3)
        check(vm.control("/v1/info")[0] < 500 and "RESET" not in vm.events, "it still answers 3 s later and the VM was not reset")
        check(len(vm.serial_log()) == 0, "nothing on the serial port", f"{len(vm.serial_log())} bytes")
    finally:
        vm.stop()
    vm = VM(a.run, "host-debug", a.debug_kernel, os.path.join(a.host, "initramfs-debug.cpio.zst"), DEBUG_APPEND, mem=2048).start()
    try:
        if not check(vm.wait_control() is not None, "debug image with zeeflow-host: boots, the control port answers"):
            return
        before = len(vm.serial_log())
        vm.serial_send("p=$(pidof zeeflow-host); grep -E '^(Uid|CapEff|NoNewPrivs)' /proc/$p/status; echo STARTS-$((40+2))\n", settle=2)
        out = vm.serial_log()[before:].decode(errors="replace").replace("\r", "")
        check(re.search(rf"^Uid:\s+{UID}\s+{UID}\s", out, re.M) and re.search(rf"^CapEff:\s+{PROGRAM_CAPS:016x}$", out, re.M) and re.search(r"^NoNewPrivs:\s+1$", out, re.M),
              f"it runs as uid {UID} with its two capabilities only")
# The kernel's lines can land inside the init's (both write the same port): take them out first.
        log = re.sub(r"\[ *\d+\.\d{6}\] [^\n]*\n", "", vm.serial_log().decode(errors="replace").replace("\r", ""))
        starts, ends = log.count("program: started"), re.findall(r"program: pid \d+ ended[^\n]*", log)
        check(starts == 1 and not ends, "it was started once, not restarted", f"{starts} starts {'; '.join(ends)}")
    finally:
        vm.stop()


TESTS = [t_harness, t_standin_shipped, t_production, t_placement, t_prod_console, t_restart, t_control_limits, t_bad_network, t_bad_mount,
         t_debug, t_update, t_memory, t_host]


def select_tests(only):
    """The tests `--only` names, in suite order. An unknown name or an empty selection is an error."""
    if only == "":
        return list(TESTS)
    names = [n for n in only.split(",") if n]
    known = {t.__name__ for t in TESTS}
    unknown = [n for n in names if n not in known]
    if unknown or not names:
        raise ValueError(f"--only: unknown test {', '.join(unknown) or '(none named)'}; tests are {', '.join(sorted(known))}")
    return [t for t in TESTS if t.__name__ in names]


def main():
    p = argparse.ArgumentParser(allow_abbrev=False)
    for name in ("kernel", "debug-kernel", "shipped", "test", "test2", "noproc", "misplaced", "results", "run"):
        p.add_argument("--" + name, required=True)
    p.add_argument("--host", default="")
    p.add_argument("--only", default="")
    a = p.parse_args()
    try:
        tests = select_tests(a.only)
    except ValueError as e:
        print(f"vmtest.py: {e}", file=sys.stderr)  # before anything is run or written
        return 2
    if not a.host and t_host in tests:
        tests.remove(t_host)
        record("t_host: not run, no image with zeeflow-host was given")
    os.makedirs(a.run, exist_ok=True)
    for label, path in (("kernel under test", a.kernel), ("debug kernel", a.debug_kernel)):
        version = subprocess.run(["file", "-b", path], capture_output=True, text=True).stdout.strip()
        record(f"{label}: {path} sha256 {hashlib.sha256(open(path, 'rb').read()).hexdigest()}")
        record(f"{label}: {version[:150]}")
    record("QEMU: " + subprocess.run(["qemu-system-x86_64", "--version"], capture_output=True, text=True).stdout.split("\n")[0])
    for d, n in ((a.shipped, "initramfs"), (a.shipped, "initramfs-debug")):
        f = os.path.join(d, n + ".cpio.zst")
        record(f"image {n}.cpio.zst: {os.path.getsize(f)} bytes, sha256 {hashlib.sha256(open(f, 'rb').read()).hexdigest()}")
    for t in tests:
        try:
            t(a)
        except Exception as e:  # a broken test is a failed test, and the rest still run
            check(False, f"{t.__name__} ran to its end", f"{type(e).__name__}: {e}")
    failed = [r for r in results if not r[0]]
    if not results:
        print("vmtest.py: no check ran", file=sys.stderr)
        return 2
    with open(a.results, "w") as f:
        f.write(f"host VM image tests, {time.strftime('%Y-%m-%d %H:%M:%S UTC', time.gmtime())}\n")
        if a.only:
            f.write(f"PARTIAL RUN: only {', '.join(t.__name__ for t in tests)}\n")
        f.write(f"{len(results) - len(failed)} passed, {len(failed)} failed\n\n")
        for ok, name, detail in results:
            f.write(("PASS  " if ok else "FAIL  ") + name + (f"  [{detail}]" if detail else "") + "\n")
        f.write("\nrecorded:\n" + "\n".join(records) + "\n")
    print(f"\n{len(results) - len(failed)} passed, {len(failed)} failed; results in {a.results}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
