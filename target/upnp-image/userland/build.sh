#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# userland/build.sh [--out DIR] [--test-image TAG] [--cache DIR] [--jobs N]: the image's arm64 programs, built in Docker (Dockerfile).
#
#   --out DIR         put the finished tree (usr/bin/mpd, usr/bin/upmpdcli, their libraries, ...) into DIR, which must not exist
#   --test-image TAG  also build the test image ../test/play.sh runs, under this tag
#   --cache DIR       where the three upstream tarballs are kept (default ${TMPDIR:-/var/tmp}/zeeflow-upnp/dl)
#   --jobs N          compiler processes (default 2)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd -P)
UP=$(cd "$HERE/.." && pwd -P)
HEADER=$UP/../driver/include/zfrelease.h
die() { printf 'userland/build.sh: %s\n' "$*" >&2; exit 1; }
sha() { sha256sum < "$1" | cut -d' ' -f1; }
OUT="" TEST_TAG="" CACHE=${TMPDIR:-/var/tmp}/zeeflow-upnp/dl JOBS=2
while [ $# -gt 0 ]; do
    case $1 in
        --out) OUT=$(realpath -m -- "${2:?}"); shift 2 ;;
        --test-image) TEST_TAG=${2:?}; shift 2 ;;
        --cache) CACHE=$(realpath -m -- "${2:?}"); shift 2 ;;
        --jobs) JOBS=${2:?}; shift 2 ;;
        *) die "unknown argument $1" ;;
    esac
done
[ -n "$OUT$TEST_TAG" ] || die "give --out DIR, --test-image TAG or both"
[ -z "$OUT" ] || [ ! -e "$OUT" ] || die "$OUT exists already"
command -v docker > /dev/null || die "no docker on this computer"
# shellcheck source=/dev/null
. "$UP/inputs.lock"
ctx=$(mktemp -d); trap 'rm -rf "$ctx"' EXIT
mkdir -p "$CACHE" "$ctx/plugin" "$ctx/test"
for l in "${UPSTREAM_TARBALLS[@]}"; do
    read -r f want <<< "$l"
    if [ ! -f "$CACHE/$f" ] || [ "$(sha "$CACHE/$f")" != "$want" ]; then
        echo "userland/build.sh: downloading $f"
        curl -fsSL -o "$CACHE/$f.part" "$UPSTREAM_URL/$f" && mv "$CACHE/$f.part" "$CACHE/$f"
    fi
    [ "$(sha "$CACHE/$f")" = "$want" ] || die "$CACHE/$f is not the tarball inputs.lock pins"
    cp "$CACHE/$f" "$ctx/"
done
cp "$HERE/Dockerfile" "$HERE/collect.py" "$UP/sntp/zf-sntp.c" "$ctx/"
cp "$UP"/mpd-zfrelease/ZfreleaseOutputPlugin.* "$HEADER" "$ctx/plugin/"
if [ -f "$UP/decimator/decim.c" ]; then cp "$UP"/decimator/{decim.c,decim.h,coeffs.h} "$ctx/plugin/"; fi
cp "$UP"/test/{fake_zfrelease.c,play_test.py,upnpctl.py} "$UP/rootfs/etc/upnp/mpd.conf" "$UP/rootfs/etc/upnp/upmpdcli.conf" "$ctx/test/"
if [ -n "$TEST_TAG" ]; then docker build --build-arg JOBS="$JOBS" --target test -t "$TEST_TAG" "$ctx"; fi
if [ -n "$OUT" ]; then
    id=$(docker build -q --build-arg JOBS="$JOBS" "$ctx") || die "the build failed (docker build shows where: run it without -q)"
    mkdir -p "$OUT"
    # a tar stream, not a bind mount: Docker may map user ids, and the files must be yours to read
    docker run --rm --network none "$id" tar -C /stage/root -cf - . | tar -C "$OUT" -xf -
    echo "$id" > "$OUT/DOCKER_ID"
fi
