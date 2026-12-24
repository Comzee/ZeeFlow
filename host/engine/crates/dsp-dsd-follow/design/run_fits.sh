#!/bin/sh
# SPDX-License-Identifier: MIT
# The fits behind the constants in src/shapes.rs: ./run_fits.sh five-follow ...   (default: all, about 4 minutes)
# Each starts from the file in fits/ and overwrites it; constants.py then prints the constants. A fit stops after a set
# time, so a repetition ends at slightly other numbers of the same quality. History: docs/dsp/dsd-follow-notes.md.
cd "$(dirname "$0")" || exit 1
for n in ${*:-five-follow five-follow-deep seven-follow seven-follow-deep seven-follow-wide}; do case $n in
    five-follow) set -- .04 .45;;
    five-follow-deep) set -- .05 .45;;
    *) set -- .03 .42;;
esac; python3 fit.py "$n" "$1" "$2" 45 "fits/$n.json" "fits/$n.json"; done
