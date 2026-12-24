# SPDX-License-Identifier: MIT
# The programs of the UPnP renderer image, cross-built for arm64 in an amd64 Debian trixie root (Debian multiarch). ../build.sh makes the
# build context (this file, collect.py, the three upstream tarballs it has checked by sha256, plugin/ with MPD's zfrelease output,
# zfrelease.h and the decimator, and the SNTP client) and copies /stage/root out of the finished image.
#
# Why not Debian's packages: Debian's mpd pulls 305 packages (589 MB: ffmpeg whole, pipewire, samba, mesa) and Debian has no
# upmpdcli. Here MPD is built with only what a UPnP renderer needs (the curl input, FLAC, a cut-down FFmpeg for MP4/ALAC/AAC/WAV/AIFF,
# MP3, Vorbis, Opus, WavPack, DSD to PCM, the SoX resampler for a rate the module does not offer) and with one output, ours: type
# "zfrelease" (no ALSA). upmpdcli is upstream's release with its two libraries.
#
# Pins: the base image by digest, every Debian package and source by one dated snapshot (apt verifies them), the upstream
# tarballs by sha256 (build.sh). JOBS is the number of compiler processes; each may take about 700 MB.
FROM debian@sha256:3cda3ca472ce45507a5109c6a3907093e24d9ae67d55954c9a07a45665dafba2 AS root
ARG SNAPSHOT=20261215T000000Z
ENV DEBIAN_FRONTEND=noninteractive
RUN rm -f /etc/apt/sources.list.d/* \
 && printf 'deb [check-valid-until=no] http://snapshot.debian.org/archive/debian/%s trixie main\ndeb-src [check-valid-until=no] http://snapshot.debian.org/archive/debian/%s trixie main\n' "$SNAPSHOT" "$SNAPSHOT" > /etc/apt/sources.list \
 && dpkg --add-architecture arm64 \
 && apt-get update \
 && apt-get install -y --no-install-recommends \
      ca-certificates build-essential crossbuild-essential-arm64 meson ninja-build pkgconf dpkg-dev xz-utils file python3 \
      libc6:arm64 libstdc++6:arm64 \
      libfmt-dev:arm64 libflac-dev:arm64 libcurl4-openssl-dev:arm64 libssl-dev:arm64 zlib1g-dev:arm64 \
      libmpg123-dev:arm64 libwavpack-dev:arm64 libvorbis-dev:arm64 libopus-dev:arm64 libogg-dev:arm64 libsoxr-dev:arm64 \
      libmicrohttpd-dev:arm64 libjsoncpp-dev:arm64 libmpdclient-dev:arm64 \
      dropbear-bin:arm64 \
 && mkdir /src && cd /src && apt-get source mpd ffmpeg \
 && rm -rf /var/lib/apt/lists/*
RUN printf '%s\n' "[binaries]" "c = 'aarch64-linux-gnu-gcc'" "cpp = 'aarch64-linux-gnu-g++'" "ar = 'aarch64-linux-gnu-gcc-ar'" \
      "strip = 'aarch64-linux-gnu-strip'" "pkg-config = 'aarch64-linux-gnu-pkg-config'" "" \
      "[built-in options]" "c_args = ['-mcpu=cortex-a72']" "cpp_args = ['-mcpu=cortex-a72']" "" \
      "[host_machine]" "system = 'linux'" "cpu_family = 'aarch64'" "cpu = 'cortex-a72'" "endian = 'little'" > /etc/meson-arm64.ini
ARG JOBS=2
ENV MESON_COMMON="--cross-file /etc/meson-arm64.ini --buildtype release --prefix /usr --libdir lib/aarch64-linux-gnu -Db_ndebug=true"

# FFmpeg, static, only the containers and codecs a streamed or served music file can be in; no network, no devices, no filters.
RUN cd /src/ffmpeg-7.1.5 \
 && ./configure --prefix=/opt/ff --enable-cross-compile --cross-prefix=aarch64-linux-gnu- --arch=aarch64 --cpu=cortex-a72 --target-os=linux \
      --pkg-config=aarch64-linux-gnu-pkg-config --disable-everything --disable-programs --disable-doc --disable-autodetect \
      --disable-network --disable-avdevice --disable-avfilter --disable-swscale --disable-postproc --disable-debug \
      --enable-static --disable-shared --enable-pic \
      --enable-demuxer=mov,flac,wav,w64,aiff,ogg,matroska,mp3,aac \
      --enable-decoder=flac,alac,aac,aac_latm,mp3,vorbis,opus,pcm_s16le,pcm_s24le,pcm_s32le,pcm_s16be,pcm_s24be,pcm_s32be,pcm_f32le,pcm_f32be,pcm_f64le,pcm_f64be,pcm_u8,pcm_s8 \
      --enable-parser=flac,aac,aac_latm,mpegaudio,vorbis,opus \
 && make -j"$JOBS" && make install

# MPD with the zfrelease output, and in it the decimator when the context has it (without decim.h MPD's resampler does its rates)
COPY plugin/ /src/plugin/
RUN cd /src/mpd-0.24.4 \
 && cp /src/plugin/* src/output/plugins/ && if [ -f /src/plugin/decim.c ]; then DECIM="\n  'decim.c',"; else DECIM=; fi \
 && sed -i "s|^  'NullOutputPlugin.cxx',|  'NullOutputPlugin.cxx',\n  'ZfreleaseOutputPlugin.cxx',$DECIM|" src/output/plugins/meson.build \
 && sed -i 's|^#include "plugins/NullOutputPlugin.hxx"|#include "plugins/NullOutputPlugin.hxx"\n#include "plugins/ZfreleaseOutputPlugin.hxx"|; s|^\t&null_output_plugin,|\t\&null_output_plugin,\n\t\&zfrelease_output_plugin,|' src/output/Registry.cxx \
 && grep -q ZfreleaseOutputPlugin.cxx src/output/plugins/meson.build && [ "$(grep -c zfrelease_output_plugin src/output/Registry.cxx)" = 1 ] && grep -q 'ZfreleaseOutputPlugin.hxx' src/output/Registry.cxx \
 && meson setup /build/mpd $MESON_COMMON -Dpkg_config_path=/opt/ff/lib/pkgconfig -Db_lto=true \
      -Dauto_features=disabled -Ddocumentation=disabled -Dhtml_manual=false -Dmanpages=false -Dtest=false -Dfuzzer=false \
      -Ddatabase=false -Dneighbor=false -Dinotify=false -Dcue=false -Dfifo=false -Dpipe=false -Dhttpd=false -Drecorder=false \
      -Dsnapcast=false -Dwave_encoder=false -Ddsd=true -Ddaemon=true -Dtcp=true -Dlocal_socket=true \
      -Dcurl=enabled -Dflac=enabled -Dffmpeg=enabled -Dmpg123=enabled -Dvorbis=enabled -Dopus=enabled -Dwavpack=enabled \
      -Dsoxr=enabled -Dzlib=enabled \
 && ninja -j"$JOBS" -C /build/mpd && DESTDIR=/stage meson install -C /build/mpd --no-rebuild

# upmpdcli and its two libraries (upstream releases; picoxml, no expat)
COPY libnpupnp-6.3.3.tar.gz libupnpp-1.0.5.tar.gz upmpdcli-1.10.2.tar.gz /src/
RUN cd /src && for t in libnpupnp-6.3.3 libupnpp-1.0.5 upmpdcli-1.10.2; do tar xzf $t.tar.gz || exit 1; done \
 && meson setup /build/npupnp /src/libnpupnp-6.3.3 $MESON_COMMON && ninja -j"$JOBS" -C /build/npupnp && meson install -C /build/npupnp --no-rebuild && DESTDIR=/stage meson install -C /build/npupnp --no-rebuild \
 && meson setup /build/upnpp /src/libupnpp-1.0.5 $MESON_COMMON && ninja -j"$JOBS" -C /build/upnpp && meson install -C /build/upnpp --no-rebuild && DESTDIR=/stage meson install -C /build/upnpp --no-rebuild \
 && meson setup /build/upmpdcli /src/upmpdcli-1.10.2 $MESON_COMMON && ninja -j"$JOBS" -C /build/upmpdcli && DESTDIR=/stage meson install -C /build/upmpdcli --no-rebuild

# the one-shot SNTP client (the image's busybox has no ntpd), static
COPY zf-sntp.c /src/zf-sntp.c
RUN aarch64-linux-gnu-gcc -static -O2 -Wall -Wextra -Werror -s -o /stage/zf-sntp /src/zf-sntp.c

# /stage/root, the stage build.sh takes: the files of the image that come from here: the two programs, upmpdcli's data, dropbear, the SNTP client, the CA bundle,
# and every arm64 shared library they need (collect.py walks DT_NEEDED from the programs; a name it cannot find stops the build)
COPY collect.py /src/collect.py
RUN python3 /src/collect.py /stage /stage/root

# `--target test`: the same arm64 programs under QEMU's user emulation, playing into a simulated module (../test/play.sh)
FROM root AS test
RUN apt-get update && apt-get install -y --no-install-recommends qemu-user flac iproute2 && rm -rf /var/lib/apt/lists/*
COPY test/ /test/
COPY plugin/zfrelease.h /test/
RUN aarch64-linux-gnu-gcc -std=c11 -O2 -Wall -Wextra -Werror -shared -fPIC -o /test/fake_zfrelease.so /test/fake_zfrelease.c

FROM root
