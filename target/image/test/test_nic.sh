#!/bin/bash
# SPDX-License-Identifier: MIT
# The two network card tools against a model of the card, on this PC: values, read-back, refusals, wrong use.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
for n in nic-coalesce nic-txcsum; do ${CC:-gcc} -O2 -Wall -Wextra -Werror -DNIC_MODEL_TEST -o "$t/$n" "$here/src/$n.c"; done
pass=0 fail=0
ck() { if [ "$2" = "$3" ]; then pass=$((pass + 1)); else fail=$((fail + 1)); echo "FAIL $1: '$2', expected '$3'"; fi; }
code() { local rc=0; "$@" > /dev/null 2>&1 || rc=$?; echo $rc; }
ck "coalesce get" "$("$t/nic-coalesce" eth0 get)" "COAL eth0 rx_usecs=18 rx_frames=1 adaptive_rx=1 tx_usecs=18 tx_frames=128"
ck "coalesce set, read back in the card's steps" "$("$t/nic-coalesce" eth0 set 500 64)" "COAL eth0 rx_usecs=507 rx_frames=64 adaptive_rx=0 tx_usecs=18 tx_frames=128"
ck "a value the driver refuses" "$(code "$t/nic-coalesce" eth0 set 500 0)" 1
ck "no such card" "$(code "$t/nic-coalesce" nonic0 get)" 1
# shellcheck disable=SC2086
for bad in "eth0" "eth0 set" "eth0 set 500" "eth0 set x 64" "eth0 set 500 -1" "eth0 set 2000000 64" "eth0 set 500 70000" "eth0 get extra" "eth0 frob" ""; do
    ck "coalesce wrong use '$bad'" "$(code "$t/nic-coalesce" $bad)" 2
done
ck "txcsum get" "$("$t/nic-txcsum" eth0 get)" "eth0 tx-checksum on"
ck "txcsum off" "$("$t/nic-txcsum" eth0 off)" "eth0 tx-checksum off"
ck "a card that stays on" "$(code "$t/nic-txcsum" stuck0 off)" 1
ck "no such card" "$(code "$t/nic-txcsum" nonic0 get)" 1
# shellcheck disable=SC2086
for bad in "eth0" "eth0 on" "eth0 get extra" "" "0123456789abcdef get"; do ck "txcsum wrong use '$bad'" "$(code "$t/nic-txcsum" $bad)" 2; done
echo "test_nic: $pass passed, $fail failed"
[ $fail = 0 ]
