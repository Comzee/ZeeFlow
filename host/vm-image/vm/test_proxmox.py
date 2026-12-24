#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Tests of proxmox.py: python3 -I test_proxmox.py. No Proxmox needed: `qm` is a script that writes down what it was asked."""
import os
import shlex
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PROG = os.path.join(HERE, "proxmox.py")
with open(os.path.join(HERE, "vm.conf"), encoding="utf-8") as fh:
    CONF = fh.read()

QM = """#!/bin/sh
case "$1" in
config) [ -f "$FAKE/vm" ] || exit 2; cat "$FAKE/vm" ;;
*) for a in "$@"; do printf '%s\\n' "$a"; done > "$FAKE/asked" ;;
esac
"""


class Case(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.d = tmp.name

    def path(self, *names):
        return os.path.join(self.d, *names)

    def write(self, name, text, mode=0o644):
        os.makedirs(os.path.dirname(self.path(name)), exist_ok=True)
        with open(self.path(name), "w", encoding="utf-8") as f:
            f.write(text)
        os.chmod(self.path(name), mode)

    def run_prog(self, what, conf):
        self.write("vm.conf", conf)
        return subprocess.run([sys.executable, "-I", PROG, what, self.path("vm.conf")], capture_output=True, text=True)

    def run_printed(self, text):
        """Runs the printed commands with a fake qm; the Proxmox machine's fixed directories are moved into the test's own."""
        for real in ("/var/lib/", "/usr/local/sbin/"):
            text = text.replace(real, self.path("root") + real)
        self.write("bin/qm", QM, 0o755)
        env = dict(os.environ, PATH=self.path("bin") + ":" + os.environ["PATH"], FAKE=self.d)
        return subprocess.run(["sh"], input=text, capture_output=True, text=True, env=env, cwd=self.d)

    def release(self):
        self.write("root/usr/local/sbin/pin-vm.sh", "#!/bin/sh\n", 0o755)
        rel = "root/var/lib/zeeflow/r1/"
        self.write(rel + "bzImage", "kernel")
        self.write(rel + "initramfs.cpio.zst", "initramfs")
        sums = subprocess.run(["sha256sum", "bzImage", "initramfs.cpio.zst"], cwd=self.path(rel), capture_output=True, text=True, check=True)
        self.write(rel + "SHA256SUMS", sums.stdout)

    def test_the_example_makes_the_vm(self):
        self.release()
        r = self.run_prog("create", CONF)
        self.assertEqual(r.returncode, 0, r.stderr)
        for want in ("--cpu host", "--cores 4", "--affinity 20-23", "--balloon 0", "--allow-ksm 0", "--cpuunits 10000", "--vga none", "--ostype l26"):
            self.assertIn(want, r.stdout)
        for never in ("--scsi", "--ide", "--virtio0", "--sata", "--efidisk", "--hugepages", "--net1", "firewall", "isolcpus", "nohz_full"):
            self.assertNotIn(never, r.stdout)
        done = self.run_printed(r.stdout)
        self.assertEqual(done.returncode, 0, done.stderr)
        with open(self.path("asked"), encoding="utf-8") as f:
            asked = f.read().splitlines()
        self.assertEqual(asked[:2], ["create", "150"])
        args = shlex.split(asked[asked.index("--args") + 1])  # as Proxmox splits it for QEMU
        self.assertEqual([args[0], args[2], args[4]], ["-kernel", "-initrd", "-append"])
        self.assertIn("zf.ip=192.168.1.50/24", args[5])
        hook = self.path("root/var/lib/vz/snippets/zeeflow-host-150-pin.sh")
        self.assertTrue(os.access(hook, os.X_OK))
        subprocess.run(["sh", "-n", hook], check=True)
        with open(hook, encoding="utf-8") as f:
            self.assertIn('"20 21 22 23" 20 3\n', f.read())

    def test_create_and_set_look_before_they_act(self):
        self.release()
        for what, vm, ok in (("create", "name: other\n", False), ("set", None, False), ("set", "name: other\n", False), ("set", "name: zeeflow-host\n", True)):
            for f in ("vm", "asked"):
                if os.path.exists(self.path(f)):
                    os.remove(self.path(f))
            if vm:
                self.write("vm", vm)
            done = self.run_printed(self.run_prog(what, CONF).stdout)
            self.assertEqual((done.returncode == 0, os.path.exists(self.path("asked"))), (ok, ok), (what, vm, done.stderr))

    def test_a_damaged_release_stops_everything(self):
        self.release()
        self.write("root/var/lib/zeeflow/r1/bzImage", "kernal")
        done = self.run_printed(self.run_prog("create", CONF).stdout)
        self.assertNotEqual(done.returncode, 0)
        self.assertFalse(os.path.exists(self.path("asked")))

    def test_no_real_time_vcpu(self):
        r = self.run_prog("create", CONF.replace("rt_vcpu = 3", "rt_vcpu ="))
        self.assertIn('"20 21 22 23" 20\n', r.stdout)

    def test_bad_definitions(self):
        for old, new, why in (("vcpus = 20 21 22 23", "vcpus = 20 21 23 23", "twice"),
                              ("vcpus = 20 21 22 23", "vcpus = 20 21 22-23", "not allowed"),
                              ("rest = 20", "rest = 23", "the sender's CPU"),
                              ("siblings =", "siblings = 16-17 18-19 20-21 22-23", "shares a core"),
                              ("siblings =", "siblings = 3,20 7,23 20-19", None),
                              ("siblings =", "siblings = 20,23", "shares a core"),
                              ("rt_vcpu = 3", "rt_vcpu = 4", "not a virtual CPU"),
                              ("rt_vcpu = 3", "rt_vcpu = 0", "ordinary work"),
                              ("quiet", "quiet init='/bin/sh'", "not allowed"),
                              ("vmid = 150", "vmid = 150; rm", "not allowed"),
                              ("bridge = vmbr0", "bridge = vmbr0,firewall=1", "not allowed"),
                              ("onboot = 1", "onboot = 1\nscsi0 = x", "unknown"),
                              ("onboot = 1", "onboot = 1\nonboot = 0", "repeated"),
                              ("memory = 4096\n", "", "missing memory"),
                              ("cpuunits = 10000", "cpuunits = 20000", "1 to 10000"),
                              ("mac = 02:5A", "mac = 03:5A", "not allowed"),
                              ("zf.ip=192.168.1.50/24 ", "", "zf.ip")):
            conf = CONF.replace(old, new) if old != "zf.ip=192.168.1.50/24 " else CONF.replace(" zf.ip=192.168.1.50/24", "")
            r = self.run_prog("create", conf)
            if why is None:
                self.assertEqual(r.returncode, 1, new)  # a range that runs backwards
                self.assertIn("backwards", r.stderr)
                continue
            self.assertEqual((r.returncode, r.stdout), (1, ""), new)
            self.assertIn(why, r.stderr, new)

    def test_siblings_that_are_free_are_fine(self):
        r = self.run_prog("create", CONF.replace("siblings =", "siblings = 4,20 5,21 6,22 7,23"))
        self.assertEqual(r.returncode, 0, r.stderr)


if __name__ == "__main__":
    unittest.main()
