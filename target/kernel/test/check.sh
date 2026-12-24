#!/bin/bash
# SPDX-License-Identifier: MIT
# Check the Pi kernel recipe without compiling a kernel: about 2 minutes, 3 GB of disk for the unpacked source.
#   test/check.sh                every variant's configuration, the patches, and planted mistakes that must be caught
#   test/check.sh --build VARIANT    also: that finished build is complete, and a small module builds for it
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
. "$here/lib.sh"
pass=0 failed=0
ok() { pass=$((pass + 1)); echo "ok    $*"; }
bad() { failed=$((failed + 1)); echo "FAIL  $*"; }
finish() { echo "check: $pass passed, $failed failed"; [ "$failed" = 0 ]; }

fetch_kernel; fetch_toolchain; toolchain "$WORK/toolchain"
t=$(mktemp -d "$WORK/check.XXXXXX"); trap 'rm -rf "$t"' EXIT
if [ "${1:-}" = --build ]; then
    valid_variant "${2:-}"; (check_build "$WORK/out/$2" "$2") && ok "$2: complete, every file as its manifest says" || bad "$2: see above"
    "$here/modbuild.sh" "$2" "$here/test/hello" "$t/ko" && [ -s "$t/ko/hello.ko" ] && ok "$2: a module builds for it" || bad "$2: no module"
fi
tar -C "$t" -xzf "$kernel_tar"; src=$t/linux-$KERNEL_COMMIT
gen() { "$here/genconfig.sh" "$1" "$src" "$2" "${margs[@]}" > "$t/log" 2>&1; }

for v in $(all_variants); do
    gen "$v" "$t/$v" || { bad "$v: $(cat "$t/log")"; continue; }
    grep -qx "CONFIG_LOCALVERSION=\"$(release_of "$v" | sed "s/^$KERNEL_VERSION//")\"" "$t/$v/.config" && ok "$(tail -1 "$t/log")" || bad "$v: wrong name in uname -r"
    for d in $(dtbs_of "$v"); do [ -f "$src/arch/arm64/boot/dts/${d%.dtb}.dts" ] || bad "$v: the source has no $d"; done
done
# std, rt and nohz of one board differ in the name and the one option they stand for
want() { diff <(grep '^CONFIG' "$t/$1/fragments.merged") <(grep '^CONFIG' "$t/$2/fragments.merged") | grep '^[<>]' | grep -v LOCALVERSION | tr -d '\n ' || true; }
for b in $BOARDS; do
    [ "$(want "$b-std-prod" "$b-rt-prod")" = "<CONFIG_PREEMPT=y>CONFIG_PREEMPT_RT=y>CONFIG_RCU_BOOST=y" ] && ok "$b: rt differs from std in the preemption only" || bad "$b: std and rt differ in more"
    [ "$(want "$b-std-prod" "$b-nohz-prod")" = "<CONFIG_NO_HZ_IDLE=y>CONFIG_NO_HZ_FULL=y" ] && ok "$b: nohz differs from std in the tick only" || bad "$b: std and nohz differ in more"
done

# planted mistakes: each must stop genconfig.sh with its own message
plant() {  # DESCRIPTION LINE MESSAGE
    printf '%s\n' "$2" > "$t/extra.cfg"
    if GENCONFIG_EXTRA=$t/extra.cfg gen cm4-std-dev "$t/plant"; then bad "not caught: $1"
    elif grep -q -- "$3" "$t/log"; then ok "caught: $1"; else bad "$1: stopped for another reason: $(head -2 "$t/log")"; fi
}
plant "a misspelt option" "CONFIG_SND_USB_AUDOI=y" "SND_USB_AUDOI"
plant "an option set twice" "CONFIG_SMP=y" "set more than once: CONFIG_SMP"
plant "a misspelt 'is not set'" "# CONFIG_FUTEX is not sett" "malformed line"
plant "an option whose dependency is missing" "CONFIG_SND_USB_CAIAQ_INPUT=y" "did not take"
plant "a forbidden option" "CONFIG_CGROUPS=y" "policy.txt forbids CONFIG_CGROUPS"

for b in $BOARDS; do
    [ -d "$here/patches/$b" ] || continue
    (apply_patches "$b-std-dev" "$src") > "$t/log" 2>&1 && ok "$b: $(grep -c applied "$t/log") patches fit the source exactly" || bad "$b: $(cat "$t/log")"
done
finish
