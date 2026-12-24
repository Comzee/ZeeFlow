#!/bin/sh
# SPDX-License-Identifier: MIT
# The fits behind the constants in src/shapes.rs: ./run_fits.sh five ...   (default: all, about 15 minutes)
# Each starts from the files in fits/ and overwrites them; constants.py then prints the constants. A fit stops after a set
# time, so a repetition ends at slightly other numbers of the same quality. History: docs/dsp/dsd-follow-notes.md.
cd "$(dirname "$0")" || exit 1
fit() { # name mask dither range advantage seconds
    python3 fit.py open "$2" "$3" "$4" "$6" "fits/$1_full.json" "fits/$1_full.json" "$5" .354
    python3 fit.py loud "$2" "$3" 0 40 "fits/$1_full.json" "fits/$1_loud.json"
}
quiet() { # name mask dither range advantage
    python3 fit.py poles "$2" "$3" "$4" 28 "fits/$1_full.json" "fits/$1_quiet.json" "$5"
}
for d in ${*:-five_deep seven_wide seven_deep five seven}; do case $d in
    five_deep) fit $d "five-follow-deep" .08 .50 1 50;;
    seven_wide) fit $d "seven-follow-wide" .04 .50 1 60;;
    seven_deep) fit $d "seven-follow-deep" .04 .53 1 60;;
    five) fit $d "five-follow" .08 .52 2 50; quiet $d "five-follow" .08 .42 5;;
    seven) fit $d "seven-follow" .04 .42 1 60; quiet $d "seven-follow" .04 .32 8;;
esac; done
