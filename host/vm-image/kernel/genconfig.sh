#!/bin/bash
# SPDX-License-Identifier: MIT
# Generate a kernel .config from the fragments: `make allnoconfig` plus the variant's
# fragment files, then prove every fragment line is in the result.
#   genconfig.sh <variant> <kernel source dir> <build dir> [make arguments, e.g. CROSS_COMPILE=…]
# Variants (fragments/[0-9]*.cfg are in all of them):
#   production  + opt-preempt-rt + opt-mitigations    + variant-production   the kernel for daily use
#   debug       + opt-preempt-rt + opt-mitigations    + variant-debug        development
#   nort                           opt-mitigations    + variant-production   measurement: no PREEMPT_RT
#   nomit       + opt-preempt-rt + opt-no-mitigations + variant-production   measurement: mitigations off
# GENCONFIG_EXTRA=<file> adds one more fragment (check.sh's planted-failure tests use it).
# The .config is written to <build dir>/.config. Exit 1, naming each line, when:
#   - an enabled line is not in the result (a typo, a renamed option, an unmet dependency);
#   - a line names an option Kconfig does not know (Kconfig's own check, as an error);
#   - a disabled line names an option that is on;
#   - an option is set in two fragments;
#   - something this kernel must never have is on.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
variant=${1:?variant}; src=${2:?kernel source dir}; out=${3:?build dir}; shift 3
F=$here/fragments
case $variant in
production) parts="opt-preempt-rt opt-mitigations variant-production" ;;
debug)      parts="opt-preempt-rt opt-mitigations variant-debug" ;;
nort)       parts="opt-mitigations variant-production" ;;
nomit)      parts="opt-preempt-rt opt-no-mitigations variant-production" ;;
*) echo "genconfig: unknown variant '$variant' (production, debug, nort, nomit)" >&2; exit 2 ;;
esac
mkdir -p "$out"
merged=$out/fragments.merged
: > "$merged"
files=("$F"/[0-9]*.cfg)
for p in $parts; do files+=("$F/$p.cfg"); done
[ -z "${GENCONFIG_EXTRA:-}" ] || files+=("$GENCONFIG_EXTRA")
for f in "${files[@]}"; do
    printf '# --- %s\n' "$(basename "$f")" >> "$merged"
    cat "$f" >> "$merged"
done
# An option set twice across fragments is a mistake: the later one would win silently.
dups=$(sed -n -E 's/^(CONFIG_[A-Za-z0-9_]+)=.*/\1/p; s/^# (CONFIG_[A-Za-z0-9_]+) is not set$/\1/p' "$merged" | sort | uniq -d)
if [ -n "$dups" ]; then echo "genconfig: set in more than one fragment:" $dups >&2; exit 1; fi
# Anything that looks like a config line but is neither form is a typo.
odd=$(grep -n -E 'CONFIG_[A-Za-z0-9_]+' "$merged" | grep -v -E '^[0-9]+:(CONFIG_[A-Za-z0-9_]+=.+|# CONFIG_[A-Za-z0-9_]+ is not set|# .*)$' || true)
if [ -n "$odd" ]; then echo "genconfig: malformed fragment line: $odd" >&2; exit 1; fi

# Kconfig itself checks every name in the fragments against the options it has loaded for
# this architecture: an unknown name, enabled or disabled, is an error.
KCONFIG_WARN_UNKNOWN_SYMBOLS=1 KCONFIG_WERROR=1 \
    make -s -C "$src" O="$out" ARCH=x86_64 KCONFIG_ALLCONFIG="$merged" "$@" allnoconfig 2> "$out/kconfig.err" \
    || { sed 's/^/genconfig: kconfig: /' "$out/kconfig.err" >&2; exit 1; }

bad=0
while IFS= read -r line; do
    case $line in
    CONFIG_*=*)
        grep -qxF -- "$line" "$out/.config" || { echo "genconfig: not in .config: $line" >&2; bad=1; } ;;
    "# CONFIG_"*" is not set")
        opt=${line#\# }; opt=${opt% is not set}
        if grep -q "^$opt=" "$out/.config"; then
            echo "genconfig: should be off but is: $(grep "^$opt=" "$out/.config")" >&2; bad=1
        fi ;;
    esac
done < "$merged"
[ $bad = 0 ] || exit 1
# Things that must stay off whatever a later fragment or dependency does.
for opt in MODULES BLOCK SOUND USB_SUPPORT DRM FB VT VIRTIO_BALLOON SWAP; do
    if grep -q "^CONFIG_$opt=" "$out/.config"; then
        echo "genconfig: CONFIG_$opt must be off" >&2; exit 1
    fi
done
echo "genconfig: $variant: $(grep -c '^CONFIG_' "$out/.config") options set, every fragment line present"
