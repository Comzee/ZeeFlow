# Credits

What this repo uses or builds on from others: what it is, where it comes from, its licence, and where it is used here. A file taken or adapted from elsewhere also keeps its own licence header.

Our own code and text are under the [MIT licence](LICENSE); the kernel module in `target/driver/` and the kernel patches are GPL-2.0, as Linux requires, and the MPD output and the small time client in `target/upnp-image/` are GPL-2.0-or-later.

## Included or adapted here

| Work | Source | Licence | Used in |
| --- | --- | --- | --- |
| Sautium HQPlayer atlas: measurements of filters, dithers and modulators | <https://sautium.net/hqplayer/atlas/> | CC BY 4.0; tables adapted | `docs/research/hqplayer-public/`, `docs/dsp/`, the filter shapes in `host/engine/crates/dsp-source-care/src/clean_edge.rs`, the noise shapes in `host/engine/crates/dsp-dsd-compensated`, and the tests and design scripts of several `host/engine/crates/dsp-*` |
| Archimago: noise curves of dithers and shapers, 2019 and 2022 | <http://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html>, <http://archimago.blogspot.com/2022/02/using-mele-mini-pc-for.html> | no licence stated; numbers read from the plots, no picture | `host/engine/crates/dsp-dither/design/published.csv`, `docs/dsp/dither-notes.md` |
| GoldenSound: noise curve of a shaper, 2024 | <https://www.head-fi.org/posts/17974612/> | no licence stated; numbers read from the plot, no picture | `host/engine/crates/dsp-dither/design/published.csv`, `docs/dsp/dither-notes.md` |
| A collaborator's work on very precise oversampling | its public repository no longer exists | used with permission | `docs/research/dsp/15-extended-precision-reconstruction/` |
| A collaborator's decimator for DACs that stop at 48 kHz | private | used with permission, MIT here | `target/upnp-image/decimator/` |
| Plus Jakarta Sans, the player's typeface (two subsets) | <https://github.com/tokotype/PlusJakartaSans> | SIL OFL 1.1 | `player/app/src/zeeflow_player/static/` |
| Feather, most of the player's icons | <https://github.com/feathericons/feather> | MIT | same |
| Colour combinations after Sanzo Wada, *A Dictionary of Color Combinations* | book, 1930s | idea only | same |
| libbs2b, cross-feed for headphones: its formulas and presets, B. Mikhaylov | <https://github.com/alexmarsev/libbs2b> | MIT, notice in the file | `host/engine/crates/dsp-tone/src/crossfeed.rs` |
| libDSP 5.1.0, its default FFT filter design, J. Laako | <https://sourceforge.net/projects/libdsp/> | GPL-2.0-or-later; the script too | `docs/research/dsp/09-hqplayer-and-commercial-upsamplers/scripts/libdsp_fft_filter.py` |
| Numbers from standards on hearing: ISO 226:2003 and :2023; ANSI S3.4 and ISO 532-2 (Moore and Glasberg); DIN 45631 and ISO 532-1 (Zwicker) | written down from memory, no text and no code of theirs | the standards are their publishers' | `host/engine/crates/dsp-loudness/design/hearing.py`, for design only; nothing of it is in the program |
| libebur128, loudness: the constants of its two filters, J. Kokemüller | <https://github.com/jiixyj/libebur128> | MIT, `LICENSE-libebur128` | `host/engine/crates/dsp-source-care/` |
| Random number generators xoshiro256++ and xoroshiro128+, D. Blackman and S. Vigna | <https://prng.di.unimi.it> | public domain | `host/engine/crates/dsp-dither/` (also used by `dsp-ladder`, `dsp-ladder-steady` and `dsp-dither-follow`), `target/upnp-image/decimator/` |
| Hearing threshold data, ISO 389-7:2005 | [Research notes, section 1](docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md) | ISO standard, some numbers from our notes | `host/engine/crates/dsp-dither/`, `host/engine/crates/dsp-dither-follow/`, `host/engine/crates/dsp-ladder/design/`, `host/engine/crates/dsp-ladder-steady/design/` |
| Linux kernel drivers `bcm2835-i2s`, `bcm2835-dma`, `clk-bcm2835`, `dwc_otg`: register names and some sequences | <https://github.com/raspberrypi/linux> | GPL-2.0 | `target/driver/` |
| Linux `irq-bcm2836.c` and `dwc_otg`, changed by our patches | <https://github.com/raspberrypi/linux> | GPL-2.0 or later; see the files' headers | `target/kernel/patches/` |

## Downloaded by a script when you build, not included

| Work | Source | Licence | Used by |
| --- | --- | --- | --- |
| Alpine Linux packages: kernel, busybox, systemd-boot | <https://alpinelinux.org> | GPL-2.0 (kernel, busybox); see each package | `host/ram-image/` |
| Linux 6.18 source, and kernel.org's ready-made gcc and binutils | <https://www.kernel.org> | GPL-2.0; GPL-3.0 with the GCC runtime exception | `host/vm-image/kernel/` |
| Zstandard 1.5.7, GNU gzip 1.14 | <https://github.com/facebook/zstd>, <https://www.gnu.org/software/gzip/> | BSD-3-Clause or GPL-2.0; GPL-3.0 | `host/vm-image/` |
| Debian's static busybox, debug image only | <https://snapshot.debian.org> | GPL-2.0 | `host/vm-image/` |
| The Rust crate `libc` | <https://github.com/rust-lang/libc> | MIT or Apache-2.0 | `host/vm-image/` |
| Debian packages: kernel, busybox, alsa-utils, util-linux, systemd-boot | <https://www.debian.org> | see each package | `target/x86/` |
| Ubuntu cross-compiler packages (GCC, binutils, glibc, alsa-lib) | <https://packages.ubuntu.com> | GPL, LGPL; see each package | `target/receiver/toolchain.sh` |
| The player's Python packages: tidalapi (LGPL-3.0-or-later), FastAPI, uvicorn, SQLAlchemy, requests, tinytag, youtube-title-parse, yt-dlp, and psycopg (LGPL-3.0, only for PostgreSQL) | <https://pypi.org> | each its own; exact versions in `uv.lock` | `player/app/` |
| Rust packages `libc`, `rustfft`, `realfft` and what they need | <https://crates.io> | MIT or Apache-2.0; `realfft` MIT | `host/engine/`, `host/vm-image/` |
| Raspberry Pi's Linux kernel and firmware | <https://github.com/raspberrypi> | GPL-2.0; firmware under Broadcom's own licence | `target/kernel/`, `target/image/` |
| MPD (GPL-2.0-or-later), upmpdcli, libupnpp, FFmpeg and soxr (LGPL-2.1-or-later), libnpupnp (BSD), dropbear (MIT) | <https://www.musicpd.org>, <https://www.lesbonscomptes.com/upmpdcli/>, <https://ffmpeg.org>, <https://sourceforge.net/projects/soxr/>, <https://matt.ucc.asn.au/dropbear/dropbear.html> | as named | `target/upnp-image/` |
| Cross compiler from kernel.org | <https://mirrors.edge.kernel.org/pub/tools/crosstool/> | GPL | `target/kernel/` |
| Debian packages: busybox, dropbear, glibc, libxcrypt, zlib, libtomcrypt, libtommath, GMP | <https://www.debian.org> | see each package | `target/image/` |
| Debian packages: compilers and the libraries MPD and upmpdcli load, such as FLAC, curl and OpenSSL | <https://www.debian.org> | see each package | `target/upnp-image/` |
| Container images of Python and uv; Debian's tini and ffmpeg | <https://hub.docker.com/_/python>, <https://github.com/astral-sh/uv> | see each | `player/app/Dockerfile` |
| NumPy, for the trial of a correction | <https://numpy.org> | BSD-3-Clause | `docs/correction/trial.py` |

## Icons on the front page

Six of the nine tiles in [`docs/assets/`](docs/assets/) (`icon-*.svg`) are our remixes of icons from [Flaticon](https://www.flaticon.com): recoloured, rearranged and with parts of our own. The originals are under Flaticon's own licence, **not** under this repo's MIT licence:
[The whole track in RAM](https://www.flaticon.com/free-icon/loading_603698), [100+ filters](https://www.flaticon.com/free-icon/setting_7094601), [Rounding noise](https://www.flaticon.com/free-icon/slider_4699736), [No clipped peaks](https://www.flaticon.com/free-icon/mountains_15802920), [20 interrupts](https://www.flaticon.com/free-icon/money-loss_2762682), [Late by 13 µs](https://www.flaticon.com/free-icon/mammal_15707345).

## Programs the guide tells you to use

Not included; you install them yourself. ffmpeg (LGPL or GPL, for some of the player's formats), [tidalapi](https://github.com/EbbLabs/python-tidal) (LGPL-3.0-or-later), which our player uses for TIDAL, MPD (GPL-2.0-or-later), upmpdcli and libupnpp (LGPL-2.1), libnpupnp (BSD-style), alsa-lib (LGPL-2.1, which the receiver links to), the Linux kernel (GPL-2.0), Raspberry Pi OS, NumPy, SciPy (both BSD-3-Clause) and mpmath (BSD) for the design and research scripts, NVIDIA's CUDA toolkit (NVIDIA's own licence) for filters on a graphics card, CamillaDSP, UTM, Lima, for corrections [Room EQ Wizard](https://www.roomeqwizard.com) (free of charge, not open source, may not be passed on), [AutoEq](https://github.com/jaakkopasanen/AutoEq) (MIT) and [OPRA](https://github.com/opra-project/OPRA) (data CC BY-SA 4.0), and others named and linked where they are used.

## References

Papers, standards, manuals and measurements are cited where they are used. The research library lists them in the `sources.md` page of each topic.

HQPlayer is a product of Signalyst. This project is not connected with it. What is said about it here comes from its public manuals, its author's public posts and published measurements.
