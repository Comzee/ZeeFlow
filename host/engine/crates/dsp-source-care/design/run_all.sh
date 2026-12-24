#!/bin/sh
# SPDX-License-Identifier: MIT
# Runs every study, two at a time, and keeps what it prints in out/. Needs `cargo build --release -p dsp-source-care --example source_care` first.
# If cargo puts its output elsewhere, set SOURCE_CARE to the program. Needs Python 3 with numpy, scipy and mpmath, and ffmpeg for the codecs. The first run also makes the test music.
cd "$(dirname "$0")" && mkdir -p out && export OMP_NUM_THREADS=1
{
  for k in rock electronic jazz piano strings speech; do
    echo "detector_study.py converters $k"
    echo "detector_study.py after $k"
    echo "detector_study.py predict $k"
    echo "declip_check.py $k"
    echo "lift_check.py $k"
    echo "steady_check.py $k"
    echo "repair_study.py files $k"
    echo "declip_study.py $k"
    echo "delimit_study.py $k"
  done
  echo "detector_study.py noise"
  echo "repair_study.py bound"
  echo "cleanup_design.py edges"
  echo "cleanup_design.py soft"
  echo "cleanup_design.py cepstrum"
  echo "cleanup_design.py built"
} | grep "${1:-.}" | xargs -P 2 -I{} sh -c 'f=out/$(echo "{}" | tr " " "-" | sed "s/.py//").txt; python3 {} > "$f" 2>&1 || echo "FAILED: {}"'
