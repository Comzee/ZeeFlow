#!/bin/bash
# SPDX-License-Identifier: MIT
# Make a Pi kernel's .config from the fragments: `make allnoconfig` (everything off) with the fragments as the only answers, then
# prove that every fragment line is in the result.
#   genconfig.sh VARIANT SOURCE BUILDDIR [make arguments, for example ARCH=arm64 CROSS_COMPILE=...]
# Fragments of a variant: fragments/[0-9]*.cfg (always), board-<board>, opt-preempt-<std|rt>, opt-tick-<idle|full>, variant-<prod|dev>.
#   std   PREEMPT, the tick stops on idle cores
#   rt    PREEMPT_RT
#   nohz  PREEMPT, built so that the tick can also stop on a busy core (NO_HZ_FULL)
# GENCONFIG_EXTRA=FILE adds one more fragment (yours; test/check.sh plants mistakes with it).
# Exit 1, naming the line, when an option is misspelt or unknown, is set twice, did not take (a missing dependency), is on although a
# line says off, or breaks a rule of policy.txt.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
variant=${1:?variant} src=${2:?kernel source} out=${3:?build directory}; shift 3
F=$here/fragments
IFS=- read -r board preempt type rest <<< "$variant"
[ -z "$rest" ] && [ -f "$F/board-$board.cfg" ] && [[ $preempt =~ ^(std|rt|nohz)$ ]] && [[ $type =~ ^(prod|dev)$ ]] \
    || { echo "genconfig: unknown variant '$variant'" >&2; exit 2; }
suffix=-zeeflow-$board
[ "$preempt" = std ] || suffix+=-$preempt
[ "$type" = prod ] || suffix+=-dev
tick=idle; [ "$preempt" != nohz ] || { preempt=std; tick=full; }
mkdir -p "$out"
printf 'CONFIG_LOCALVERSION="%s"\n' "$suffix" > "$out/00-name.cfg"      # the end of `uname -r`
files=("$out/00-name.cfg" "$F"/[0-9]*.cfg "$F/board-$board.cfg" "$F/opt-preempt-$preempt.cfg" "$F/opt-tick-$tick.cfg" "$F/variant-$type.cfg")
[ -z "${GENCONFIG_EXTRA:-}" ] || files+=("$GENCONFIG_EXTRA")
merged=$out/fragments.merged
cat "${files[@]}" > "$merged"

# An option in two fragments is a mistake: the later line would win without a word.
dups=$(sed -n -E 's/^(CONFIG_[A-Za-z0-9_]+)=.*/\1/p; s/^# (CONFIG_[A-Za-z0-9_]+) is not set$/\1/p' "$merged" | sort | uniq -d)
[ -z "$dups" ] || { echo "genconfig: set more than once:" $dups >&2; exit 1; }
# Kconfig reads a misspelt "off" line as a comment and leaves the option on, so a comment may not begin with CONFIG_.
odd=$(awk '/^$/ || /^# CONFIG_[A-Za-z0-9_]+ is not set$/ || /^CONFIG_[A-Za-z0-9_]+=.+$/ { next } /^#[ \t]*CONFIG_/ || !/^#/ { print }' "$merged")
[ -z "$odd" ] || { echo "genconfig: malformed line: $(head -1 <<< "$odd")" >&2; exit 1; }

# Kconfig checks every name against the options it knows for this processor; anything it prints is a line that did not take.
KCONFIG_WARN_UNKNOWN_SYMBOLS=1 KCONFIG_WERROR=1 make -s -C "$src" O="$out" KCONFIG_ALLCONFIG="$merged" "$@" allnoconfig 2> "$out/kconfig.err" \
    || { sed 's/^/genconfig: kconfig: /' "$out/kconfig.err" >&2; exit 1; }
[ ! -s "$out/kconfig.err" ] || { sed 's/^/genconfig: kconfig: /' "$out/kconfig.err" >&2; exit 1; }

bad=0
while IFS= read -r line; do
    case $line in
    CONFIG_*=*) grep -qxF -- "$line" "$out/.config" || { echo "genconfig: did not take (a missing dependency?): $line" >&2; bad=1; } ;;
    "# CONFIG_"*" is not set")
        opt=${line#\# }; opt=${opt% is not set}
        ! grep "^$opt=" "$out/.config" >&2 || { echo "genconfig: should be off: $opt" >&2; bad=1; } ;;
    esac
done < "$merged"
while read -r verb rule; do
    case $verb in
    forbid) ! grep -q "^$rule=" "$out/.config" || { echo "genconfig: policy.txt forbids $rule" >&2; bad=1; } ;;
    require) grep -qxF -- "$rule" "$out/.config" || { echo "genconfig: policy.txt requires $rule" >&2; bad=1; } ;;
    esac
done < "$here/policy.txt"
[ $bad = 0 ] || exit 1
echo "genconfig: $variant: $(grep -c '^CONFIG_' "$out/.config") options set, every fragment line present"
