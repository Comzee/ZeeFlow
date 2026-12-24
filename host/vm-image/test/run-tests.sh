#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# run-tests.sh [--only t_name[,t_name]] [--host DIR]: build the VM image and run every check of it. No root.
#
#   1. builds the image with the stand-in (standin/) as its program
#   2. reproducibility: builds again from a copy of the sources in another directory, compares
#   3. build checks (buildtest.sh: unit tests, the payload check, refusals)
#   4. builds the test images: test knobs on; one with another id; one without /proc; one with a wrong thread placement
#   5. boots them under QEMU/KVM (vmtest.py: user-mode network, restrict=on, no tap, no disk)
# --host DIR also boots an image with the real zeeflow-host: DIR is the --out of a build.sh run without --program. The network
# reaches no target, so this shows that it starts, not that it plays.
#
# Kernel: $KERNEL, else kernel/build.sh's production kernel. Debug images boot on $DEBUG_KERNEL, else its debug kernel. Any
# x86-64 kernel with virtio_net, devtmpfs and the zstd initramfs built in will do for a try: Ubuntu's has them
#   sudo cat /boot/vmlinuz-$(uname -r) > /var/tmp/vmlinuz; KERNEL=/var/tmp/vmlinuz DEBUG_KERNEL=/var/tmp/vmlinuz ./run-tests.sh
# (a kernel that has messages may write some to the serial port in the production tests: those checks then fail).
# Everything goes below ZF_IMAGE_BASE (/var/tmp/zeeflow-vm/image). Results: out/test-results.txt there (exit 0 only if every check
# passed); a run with --only writes test-results-partial.txt.
set -euo pipefail

only="" only_given=0 host=""
while [ $# -gt 0 ]; do
    case "$1" in
        --only) [ $# -ge 2 ] || { echo "run-tests.sh: --only needs test names" >&2; exit 2; }; only=$2; only_given=1; shift 2 ;;
        --host) [ $# -ge 2 ] || { echo "run-tests.sh: --host needs a directory" >&2; exit 2; }; host=$(realpath -m -- "$2"); shift 2 ;;
        *) echo "run-tests.sh: unknown argument $1 (usage: run-tests.sh [--only t_name[,t_name]] [--host DIR])" >&2; exit 2 ;;
    esac
done
[ "$only_given" = 0 ] || [ -n "$only" ] || { echo "run-tests.sh: --only names no test" >&2; exit 2; }

here=$(cd "$(dirname "$0")/.." && pwd)
export ZF_IMAGE_BASE=${ZF_IMAGE_BASE:-/var/tmp/zeeflow-vm/image}
out=$ZF_IMAGE_BASE/out-standin
work=$ZF_IMAGE_BASE/build
t=$ZF_IMAGE_BASE/test
kernels=${ZF_KERNEL_WORK:-/var/tmp/zeeflow-vm/kernel}/out
kernel=${KERNEL:-$kernels/bzImage}
debug_kernel=${DEBUG_KERNEL:-$kernels/debug/bzImage}
for k in "$kernel" "$debug_kernel"; do
    [ -r "$k" ] || { echo "run-tests.sh: no kernel $k: run kernel/build.sh, or set KERNEL and DEBUG_KERNEL (see the header)" >&2; exit 2; }
done
[ -r /dev/kvm ] && [ -w /dev/kvm ] || { echo "run-tests.sh: no access to /dev/kvm (group kvm)" >&2; exit 2; }
results=$ZF_IMAGE_BASE/test-results.txt
[ -z "$only" ] || results=$ZF_IMAGE_BASE/test-results-partial.txt

echo "== build (the stand-in as the program)"
"$here/build.sh" --standin --out "$out" --work "$work"
(cd "$out" && sha256sum -c --quiet SHA256SUMS)

echo "== reproducibility: second build from a copy of the sources, another work directory"
rm -rf "$t/repro" && mkdir -p "$t/repro/src/host" "$t/repro/work"
cp -R "$here" "$t/repro/src/host/vm-image"
cp -R "$work/dl" "$t/repro/work/dl" # the checked downloads, so nothing is fetched twice
"$t/repro/src/host/vm-image/build.sh" --standin --out "$t/repro/out" --work "$t/repro/work" > /dev/null
if cmp -s "$out/SHA256SUMS" "$t/repro/out/SHA256SUMS"; then
    repro="PASS  two builds (different source path, different work directory) give identical images"
else
    repro="FAIL  two builds differ: diff $out/SHA256SUMS $t/repro/out/SHA256SUMS"
fi
echo "$repro"

echo "== build checks"
buildchecks=$("$here/test/buildtest.sh") || true
echo "$buildchecks"

echo "== build (test images)"
image() { "$here/build.sh" --standin --config "$1" --out "$2" --work "$work" > /dev/null; }
sed -e 's/^audit = false/audit = true/' -e 's/^idle_timeout_s = 30/idle_timeout_s = 10/' "$here/test/standin.toml" > "$t/host.toml"
grep -q '^audit = true' "$t/host.toml" && grep -q '^idle_timeout_s = 10$' "$t/host.toml"
{ cat "$t/host.toml"; echo "# image B of the update test"; } > "$t/host2.toml"
image "$t/host2.toml" "$t/out2"
# A planted wrong thread placement: the output thread on vCPU 0, workers on every vCPU.
sed -e 's/^output_cpu = "last"/output_cpu = 0/' -e 's/^worker_cpus = "middle"/worker_cpus = "0-3"/' "$t/host.toml" > "$t/misplaced.toml"
grep -q '^output_cpu = 0$' "$t/misplaced.toml" && grep -q '^worker_cpus = "0-3"$' "$t/misplaced.toml"
image "$t/misplaced.toml" "$t/out-misplaced"
image "$t/host.toml" "$t/out"
# The same test image without its /proc directory: the init's mount of /proc must fail.
. "$here/inputs.lock"
. "$here/kernel/kernel.version"
mkdir -p "$t/out-noproc"
for n in initramfs initramfs-debug; do
    v=production; [ "$n" = initramfs ] || v=debug
    grep -v '^dir /proc ' "$work/$n.spec" > "$t/$n-noproc.spec"
    SOURCE_DATE_EPOCH=$SOURCE_DATE_EPOCH python3 -I "$here/mkimage.py" "$t/$n-noproc.spec" "$t/$n-noproc.cpio" "$t/out-noproc/$n.manifest" --variant "$v" > /dev/null
    "$work/zstd-$ZSTD_VERSION/programs/zstd" -q -f -3 "$t/$n-noproc.cpio" -o "$t/out-noproc/$n.cpio.zst"
done

echo "== boot tests (kernel: $kernel; debug kernel: $debug_kernel)"
rc=0
python3 -I "$here/test/vmtest.py" --kernel "$kernel" --debug-kernel "$debug_kernel" --shipped "$out" --test "$t/out" --test2 "$t/out2" \
    --noproc "$t/out-noproc" --misplaced "$t/out-misplaced" ${host:+--host "$host"} --results "$results" --run "$t/run" ${only:+--only "$only"} || rc=$?
[ "$rc" != 2 ] || exit 2 # vmtest.py refused its arguments: nothing ran, nothing was written
printf '\nbuild:\n%s\n%s\n' "$repro" "$buildchecks" >> "$results"
case "$repro$buildchecks" in *FAIL*) rc=1 ;; esac
case "$buildchecks" in *PASS*) ;; *) rc=1 ;; esac
exit $rc
