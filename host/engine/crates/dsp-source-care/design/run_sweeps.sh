#!/bin/sh
# SPDX-License-Identifier: MIT
# Sensitivity of the tuned constants; every value needs a build. usage: run_sweeps.sh counter | declip   (a few minutes each)
cd "$(dirname "$0")" && mkdir -p out && export OMP_NUM_THREADS=1
s() { python3 sweep.py "$@" >> "out/sweep-$1.txt" 2>&1; }
rm -f "out/sweep-$1.txt"
case "$1" in
counter)
  s counter RISE_DB 8.0 10.0 12.0 14.0 18.0
  s counter OPEN_DB -26.0 -20.0 -14.0
  s counter FAINT_DB -115.0 -105.0 -95.0
  s counter PEAK_DB -90.0 -80.0 -70.0
  s counter JUST_BELOW "(0.980, 0.0195)" "(0.990, 0.0095)" "(0.993, 0.0065)" ;;
declip)
  s declip ORDER 16 32 64
  s declip FRAME 1024 2048 4096
  s declip ROUNDS 1 2 3 5
  s declip RUN 2 3 4
  s declip PROOF 1 3 6
  s declip STEP "4.0 * SAME" "8.0 * SAME" "12.0 * SAME" "16.0 * SAME" ;;
esac
