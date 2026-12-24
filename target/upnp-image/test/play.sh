#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# play.sh [--jobs N]: the renderer end to end on a PC, with no Pi, no DAC and no network. In a container that has only a dummy network
# card, the image's own arm64 MPD and upmpdcli run under QEMU with the image's own configuration files; upnpctl.py finds the renderer and
# plays test tracks to it; fake_zfrelease.c stands for the kernel module and keeps what was played; play_test.py compares.
# What it cannot show: real timing, the real module, sound.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd -P)
TAG=zeeflow-upnp-test
"$HERE/../userland/build.sh" --test-image "$TAG" "$@"
exec docker run --rm --network none --cap-add NET_ADMIN --cpus 2 --memory 2g "$TAG" python3 /test/play_test.py
