#!/bin/bash
# SPDX-License-Identifier: MIT
# Sample peaks after sample-rate conversion of a full-scale master (SoX only, no Python). 60 s of the public 24/96
# recording lma-los2018 (left + right) is brought to 0 dBFS sample peak in three ways, then converted 96 -> 44.1 kHz
# with 12 dB of headroom (SoX's pipeline is 32-bit integer and saturates at 0 dBFS), and the result is read back
# relative to the original full scale: sample peak, and the share of samples that would exceed full scale.
#   norm = peak-normalised only; lim = +12 dB into SoX's limiter (gain -l); clip = +12 dB, hard clipped at 24 bits
# Usage: clip_after_src.sh <24/96 flac> <scratch dir>
set -e
in=$1; w=$2; F="-e floating-point -b 32"
sox "$in" $F $w/norm.wav trim 60 60 gain -n -0.001 2>/dev/null
sox $w/norm.wav $F $w/lim.wav gain -l 12 gain -n -0.001 2>/dev/null
sox $w/norm.wav -b 24 $w/clip.wav gain 12 2>/dev/null
st() { sox "$1" -n stats 2>&1 | awk -v k="$2" '$0 ~ "^"k" lev dB" {print $4}'; }
for v in norm lim clip; do
  echo "$v: peak $(st $w/$v.wav Pk) dBFS, RMS $(st $w/$v.wav RMS) dBFS"
  for f in "-v" "-v -s" "-v -M" "-v -b 90"; do
    sox $w/$v.wav $F $w/o.wav gain -12 rate $f 44100
    n=$(sox $w/o.wav -t f32 - | od -An -v -w4 -t f4 | awk 'BEGIN{L=10^(-12/20)} {a=$1<0?-$1:$1; if(a>L)n++; t++} END{printf "%.4f %%", 100*n/t}')
    echo "   rate $f: sample peak $(st $w/o.wav Pk | awk '{printf "%+.2f", $1+12}') dBFS, samples over full scale $n"
  done
done
rm -f $w/{norm,lim,clip,o}.wav
