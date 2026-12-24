#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# build.sh [--out DIR] [--tests] [--no-alsa] [--static] [--aarch64-tc DIR [--twice]]
#
# Builds zeeflow-receiver for this computer with its own C++ compiler: OUT/native/zeeflow-receiver. CXX names another compiler (default g++).
#   --tests           the test programs beside it (test.sh runs them)
#   --no-alsa         without the ALSA output. It is left out by itself, with a line that says so, when libasound's headers are missing
#                     (Debian, Ubuntu, Raspberry Pi OS: apt install libasound2-dev). ALSA_CFLAGS and ALSA_LIBS (default -lasound) name another place.
#   --static          one stripped file that needs no library on the target, for a RAM image; no ALSA output. With the distribution's cross compiler:
#                     CXX=aarch64-linux-gnu-g++ build.sh --static
#   --aarch64-tc DIR  instead of the native build: a static, stripped receiver for 64-bit ARM boards, made on an x86-64 PC with the pinned cross
#                     toolchain toolchain.sh unpacked into DIR: OUT/aarch64/zeeflow-receiver and SHA256SUMS. For a RAM image; no ALSA output.
#   --twice           builds that one twice and fails unless the two are identical
# Default OUT: build/ here (git-ignored). JOBS: compiles at once (default 1).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
die() { echo "build.sh: $*" >&2; exit 2; }
out=$here/build a64tc="" twice=0 tests=0 alsa=1 static=0
while [ $# -gt 0 ]; do
    case "$1" in
        --aarch64-tc) a64tc=$(realpath -- "${2:?}"); shift 2 ;;
        --out) out=$(realpath -m -- "${2:?}"); shift 2 ;;
        --twice) twice=1; shift ;;
        --tests) tests=1; shift ;;
        --no-alsa) alsa=0; shift ;;
        --static) static=1 alsa=0; shift ;;
        *) die "unknown argument $1 (--out DIR, --tests, --no-alsa, --static, --aarch64-tc DIR, --twice)" ;;
    esac
done
export LC_ALL=C SOURCE_DATE_EPOCH=0
driver=$root/target/driver/include   # zfrelease.h, the module's interface
[ -f "$driver/zfrelease.h" ] || die "$driver/zfrelease.h is missing: this folder builds inside the whole repo"
flags=(-std=c++20 -O2 -ffp-contract=off -pthread -Wall -Wextra -Werror -fno-lto -ffunction-sections -fdata-sections
       -ffile-prefix-map="$root"=. -I"$here/src" -I"$driver")

if [ -z "$a64tc" ]; then
    [ $twice = 0 ] || die "--twice goes with --aarch64-tc"
    export CXX=${CXX:-g++}
    command -v "$CXX" > /dev/null || die "no C++ compiler ($CXX): on Debian and Ubuntu, apt install g++"
    read -ra alsa_cflags <<< "${ALSA_CFLAGS:-}"
    read -ra alsa_libs <<< "${ALSA_LIBS:--lasound}"
    if [ $alsa = 1 ] && ! echo '#include <alsa/asoundlib.h>' | "$CXX" "${alsa_cflags[@]}" -x c++ -E - > /dev/null 2>&1; then
        echo "build.sh: ALSA output: NOT BUILT (no alsa/asoundlib.h: apt install libasound2-dev)"
        alsa=0
    fi
    objs=(main receiver timed_sink)
    src=("$here"/src/{main,receiver,timed_sink}.cpp)
    libs=()
    [ $static = 0 ] || libs=(-static -s)
    if [ $alsa = 1 ]; then
        flags+=(-DZF_WITH_ALSA "${alsa_cflags[@]}")
        objs+=(alsa_sink) src+=("$here/src/alsa_sink.cpp") libs=("${alsa_libs[@]}")
    fi
    if [ $tests = 1 ]; then
        src+=("$here"/tests/{receiver_test,timed_sink_test,zfrelease_model}.cpp)
        [ $alsa = 0 ] || src+=("$here/tests/alsa_sink_test.cpp")
    fi
    n=$out/native
    rm -rf "$n"
    mkdir -p "$n/obj"
    printf '%s\0' "${src[@]}" \
        | xargs -0 -P "${JOBS:-1}" -I SRC sh -c 'src=$1 o=$2; shift 2; exec "$CXX" "$@" -c "$src" -o "$o/$(basename "$src" .cpp).o"' sh SRC "$n/obj" "${flags[@]}"
    link() { local to=$1 o; shift; o=(); while [ $# -gt 0 ] && [ "$1" != -- ]; do o+=("$n/obj/$1.o"); shift; done; shift || true; "$CXX" "${flags[@]}" "${o[@]}" -Wl,--gc-sections -o "$n/$to" "$@"; }
    link zeeflow-receiver "${objs[@]}" -- "${libs[@]}"
    if [ $tests = 1 ]; then
        link receiver_test receiver_test zfrelease_model receiver timed_sink
        link timed_sink_test timed_sink_test zfrelease_model timed_sink
        [ $alsa = 0 ] || link alsa_sink_test alsa_sink_test alsa_sink timed_sink   # the test is the ALSA library itself: no -lasound
    fi
    echo "built: $n/zeeflow-receiver (ALSA output: $([ $alsa = 1 ] && echo yes || echo no))"
    exit 0
fi

# shellcheck source=toolchain.lock
. "$here/toolchain.lock"
tcrun() { LD_LIBRARY_PATH=$a64tc/usr/lib/x86_64-linux-gnu "$a64tc/usr/bin/aarch64-linux-gnu-$1" "${@:2}"; }
[ -x "$a64tc/usr/bin/aarch64-linux-gnu-g++-15" ] || die "$a64tc is not the unpacked pinned toolchain (toolchain.sh)"
got=$(tcrun g++-15 --version)
[ "${got%%$'\n'*}" = "$GXX_AARCH64_VERSION" ] || die "the cross g++ reports '${got%%$'\n'*}', toolchain.lock pins '$GXX_AARCH64_VERSION'"
rm -rf "$out/aarch64" "$out/aarch64-2"
a64() {   # a64 DIR: the static, stripped receiver into DIR
    mkdir -p "$1"
    tcrun g++-15 --sysroot="$a64tc" "${flags[@]}" "$here"/src/{main,receiver,timed_sink}.cpp -static -Wl,--gc-sections -Wl,--build-id=none -o "$1/zeeflow-receiver"
    tcrun strip --strip-all "$1/zeeflow-receiver"
    (cd "$1" && sha256sum zeeflow-receiver > SHA256SUMS)
}
a64 "$out/aarch64"
if [ $twice = 1 ]; then
    a64 "$out/aarch64-2"
    cmp "$out/aarch64/zeeflow-receiver" "$out/aarch64-2/zeeflow-receiver" || { echo "build.sh: two aarch64 builds differ" >&2; exit 1; }
    echo "aarch64: two builds identical"
fi
echo "built: $out/aarch64/zeeflow-receiver $(cut -d' ' -f1 "$out/aarch64/SHA256SUMS")"
