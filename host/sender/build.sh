#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# build.sh [--out DIR]: the ZeeFlow sender as one static library, libzfsender.a, in DIR (default: build/ here).
#
# Any C++20 compiler for Linux will do: CXX (default g++) and AR (default ar) name it, a cross compiler too. The checkout's path is mapped to
# /src, so the same compiler makes the same archive from any path. JOBS: compiles at once (default 1).
# The engine links it: ZF_SENDER_LIB_DIR=$PWD/host/sender/build cargo build --release (host/engine/crates/sender/build.rs).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=$here/build
while [ $# -gt 0 ]; do
    case "$1" in
        --out) [ $# -ge 2 ] || { echo "build.sh: --out needs a directory" >&2; exit 2; }; out=$(realpath -m -- "$2"); shift 2 ;;
        *) echo "build.sh: unknown argument $1 (--out DIR)" >&2; exit 2 ;;
    esac
done
export CXX=${CXX:-g++}
command -v "$CXX" >/dev/null || { echo "build.sh: no C++ compiler ($CXX): on Debian and Ubuntu, apt install g++" >&2; exit 1; }
flags=(-std=c++20 -O2 -ffp-contract=off -pthread -Wall -Wextra -Werror -fno-lto -fPIC -ffile-prefix-map="$root"=/src)
mkdir -p "$out"
rm -rf "$out/obj" "$out/libzfsender.a"
mkdir "$out/obj"
printf '%s\0' "$here"/src/*.cpp | xargs -0 -P "${JOBS:-1}" -I{} \
    sh -c 'src=$1; obj=$2; shift 2; exec "$CXX" "$@" -c "$src" -o "$obj/$(basename "$src" .cpp).o"' sh {} "$out/obj" "${flags[@]}" -I"$here/include" -I"$here/src"
"${AR:-ar}" rcsD "$out/libzfsender.a" "$out"/obj/*.o
echo "libzfsender.a built in $out"
