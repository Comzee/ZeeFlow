#!/bin/sh
# SPDX-License-Identifier: MIT
# test.sh: the decimator gives the same bits here as on the Pi (hash.expected), with no memory error and no undefined behaviour.
# CC names another compiler, RUN what runs its programs: CC=aarch64-linux-gnu-gcc CFLAGS="-O3 -static" RUN=qemu-aarch64 ./test.sh
set -eu
cd "$(dirname "$0")"
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
# shellcheck disable=SC2086  # the flags are separate words
${CC:-cc} ${CFLAGS:--O2 -fsanitize=address,undefined -fno-sanitize-recover=all} -Wall -Wextra -Werror -o "$t/hash" hash.c decim.c -lm
${RUN:-} "$t/hash" > "$t/out"
if cmp -s "$t/out" hash.expected; then echo "decimator: PASS ($(wc -l < hash.expected) hashes the same)"; else diff hash.expected "$t/out" || true; echo "decimator: FAIL"; exit 1; fi
