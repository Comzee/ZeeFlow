#!/bin/sh
# SPDX-License-Identifier: MIT
# play-whole.sh DEVICE RATE FILE...   e.g.  play-whole.sh hw:CARD=DAC,DEV=0 705600 *.flac
# Each track is upsampled completely into RAM, then played from there.
set -eu
dev=$1 rate=$2; shift 2
ram=$(mktemp -d /dev/shm/zee.XXXXXX) player=
# However this script ends, the music stops with it.
trap '[ -z "$player" ] || kill "$player" 2>/dev/null || :; rm -rf "$ram"' EXIT
trap 'exit 130' INT; trap 'exit 143' TERM
dsp_cpu=${DSP_CPU:-1-2} out_cpu=${OUT_CPU:-3}

render() {   # 3 dB of headroom, long linear-phase filter, 24 bits with dither, in 32-bit words
    taskset -c "$dsp_cpu" nice -n 10 ffmpeg -nostdin -hide_banner -loglevel error -y -i "$1" -map 0:a:0 -ac 2 \
        -af "volume=-3dB:precision=double,aresample=osr=$rate:resampler=soxr:precision=33:osf=s32:output_sample_bits=24:dither_method=triangular" \
        -f s32le "$2"
}

render "$1" "$ram/now"
while [ $# -gt 0 ]; do
    shift
    taskset -c "$out_cpu" ${RT:-} aplay -q -D "$dev" --disable-resample -t raw -f S32_LE -r "$rate" -c 2 \
        -B 500000 -F 100000 "$ram/now" &
    player=$!
    # The next track is worked out in the first seconds of this one; after that the DSP cores are idle.
    [ $# -gt 0 ] && render "$1" "$ram/next"
    wait "$player"; player=
    [ $# -gt 0 ] && mv "$ram/next" "$ram/now"
done
exit 0
