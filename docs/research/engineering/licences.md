# Licences of audio code

All texts below were read from the projects' own licence files in late 2026. Not legal advice.

| Component | Licence (exact) | Source of the text | Key obligations / notes |
|---|---|---|---|
| Ooura FFT (fft4g/fftsg) | Custom permissive notice. readme: "Copyright(C) 1996-2001 Takuya OOURA ... You may use, copy, modify this code for any purpose and without fee. You may distribute this ORIGINAL package." Web page: "You may use, copy, modify and distribute this code for any purpose (include commercial use) and without fee. Please refer to this package when you modify this code." | [I-ooura] | The two wordings differ (readme restricts *distribution* to the original package; page allows distribution of modified code with a reference). Keep the notice, cite the package, prefer the web-page wording's condition. |
| FFTW 3.3.11 | GPL-2.0-or-later; "Non-free versions of FFTW are available under terms different from those of the General Public License ... you must purchase a license from MIT's Technology Licensing Office" | [I-fftw] | Linking into a distributed engine makes it GPL unless a commercial licence is bought. Private, undistributed use has no distribution obligations (inference). |
| PFFFT (Pommier; marton78 fork) | BSD-like FFTPACK/UCAR licence: copyright 2004 UCAR plus 2013 J. Pommier (and 2019-2020 fork authors); no-endorsement, retain notices in source, reproduce in binary docs | [I-pffft] | Permissive. |
| KISS FFT | BSD-3-Clause ("SPDX-License-Identifier: BSD-3-Clause"), © 2003-2010 M. Borgerding | [I-kissfft] | Permissive. |
| pocketfft (C / C++ header) | BSD-3-Clause, © 2010-2018 Max-Planck-Society | [I-pocketfft] | Permissive. |
| libsamplerate (Secret Rabbit Code) | BSD-2-Clause, © 2012-2016 E. de Castro Lopo; "In 2016 ... relicensed under the 2-clause BSD license" (previously GPL or commercial) | [I-libsamplerate-license] | Permissive; old versions (< 0.1.9) remain GPL. |
| libsoxr (SoX Resampler) | LGPL-2.1-or-later, © 2007-18 robs; "If building with pffft.c, see the licence embedded in that file" | [I-soxr-licence] (GitHub mirror of the SourceForge repo) | Dynamic linking or providing relinkable objects; modifications to the library must be released under LGPL. |
| r8brain-free-src | MIT, © 2013-2026 A. Vaneev | [I-r8brain-license] | Permissive. |
| zita-resampler | GPL-3.0-or-later, © 2006-2023 F. Adriaensen (Debian machine-readable copyright) | [I-zita] | Copyleft; incompatible with GPL-2.0-only code. |
| Speex resampler (speexdsp) | BSD-3-Clause (Xiph.org and others) | [I-speexdsp] | Permissive. |
| libFLAC / libFLAC++ | BSD-3-Clause-style (COPYING.Xiph, © 2000-2009 J. Coalson, © 2011-2025 Xiph.Org); `flac`/`metaflac` tools and plugins GPL; docs GFDL | [I-libflac-copying, I-libflac-readme] | Use the library, not the tools' code. libFLAC's md5.c is public domain (Colin Plumb). |
| dr_flac | Public domain (Unlicense) **or** MIT No Attribution, user's choice | [I-dr_flac] | No obligations. |
| claxon | Apache-2.0 | [I-claxon] | Patent grant + NOTICE handling; GPL-2.0-only incompatible without the author's exception. |
| FFmpeg libavcodec flac | LGPL-2.1-or-later (default build) | [I-ffmpeg-flacdec-excerpt] | As libsoxr. |
| CORE-MATH | MIT | [I-coremath] (via GitLab API) | Permissive; also shipped inside glibc's `sysdeps/ieee754/flt-32` under MIT [I-glibc-licenses]. |
| CRlibm | LGPL "version 2 of the License, or (at your option) any later version" (header text; COPYING.LIB in the tree is LGPL-2.1) | [I-crlibm] (unofficial GitHub mirror) | Copyleft library terms; original upstream site no longer reachable (not verified). |
| musl libc (incl. its libm) | MIT, © 2005-2020 Rich Felker et al. | [I-musl] | Permissive (some files carry their own permissive notices, e.g. FreeBSD/fdlibm-derived math; inference from the COPYRIGHT file's later sections). |
| OpenLibm | Mixed: FreeBSD msun BSD-2, ISC (Moshier), MIT (Julia project), Sun fdlibm notice, some public domain; test files LGPL | [I-openlibm] | Permissive for the library; keep each file's notice. |
| Arm optimized-routines | "MIT OR Apache-2.0 WITH LLVM-exception" | [I-arm-or] | Choose MIT for simplicity. |
| glibc libm | LGPL-2.1-or-later (FSF files) plus notices in LICENSES (4.4BSD, Sun fdlibm "freely granted, provided that this notice is preserved", Moshier LGPL-2.1+, CORE-MATH MIT in flt-32) | [I-glibc-licenses] | Dynamically linked glibc is the normal case; static linking triggers LGPL relinking terms. |
| Linux kernel module | Kernel: "GPL-2.0 WITH Linux-syscall-note". `MODULE_LICENSE("Proprietary")` "taint[s] the kernel with the 'P' flag ... and the kernel module loader refuses to link such modules against symbols which are exported with EXPORT_SYMBOL_GPL" [I-kernel-license-rules]. `EXPORT_SYMBOL_GPL` symbols "can only be seen by modules with a MODULE_LICENSE that specifies a GPLv2 compatible license" [I-kernel-hacking]. | [I-kernel-license-rules, I-kernel-hacking] | See below. |

**Which kernel symbols the receiver driver would touch** (checked in current mainline source)
[I-kernel-exports]: `hrtimer_setup`, `hrtimer_start_range_ns`, `hrtimer_cancel`, `hrtimer_forward` are
**EXPORT_SYMBOL_GPL**; `snd_pcm_period_elapsed`, `snd_pcm_lib_ioctl`, `snd_pcm_hw_constraint_list`, `kthread_*`,
`__alloc_skb`, `__netdev_alloc_skb`, `dev_add_pack`, `__dev_queue_xmit`, `netif_receive_skb` are plain EXPORT_SYMBOL.
So any driver that paces or times with hrtimers must declare a GPL-compatible `MODULE_LICENSE` ("GPL", "Dual MIT/GPL",
"Dual BSD/GPL"). Declaring "Dual MIT/GPL" keeps the source reusable under MIT elsewhere while satisfying the loader.

## What it means for a build

- Engine: everything an upsampler needs is available permissively: pocketfft/PFFFT/KISS/Ooura (FFT), r8brain/libsamplerate/
  speex (reference resamplers for cross-checks), CORE-MATH/musl/OpenLibm/Arm routines (libm), libFLAC (decode).
  Avoid FFTW and zita-resampler in anything you distribute under other terms; libsoxr/FFmpeg only as dynamically linked reference tools.
- If bit-exact reproducibility depends on libm, vendoring a correctly-rounded MIT libm (CORE-MATH) removes the
  glibc-version dependency without licence friction.
- Receiver kernel module: license it "Dual MIT/GPL" (or GPL); a proprietary tag would lose hrtimers and taint.
