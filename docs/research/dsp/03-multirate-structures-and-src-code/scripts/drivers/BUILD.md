# How the real-library drivers were built

`measure_src.py` and `measure_real.py` call small programs that read raw float64 on stdin and write raw float64 on stdout.
Sources are here; the libraries and the binaries are not in this repository. Paths: `C=` the folder you fetch the libraries into (the scripts use `build/code`),
`B=` the folder for the binaries (`build`), `D=` this folder. Machine: x86-64, Ubuntu, system g++ unless stated. Library versions: `sources.md`.

| Binary | Command (after fetching the library into `$C`) |
|---|---|
| `r8b_ir`, `r8b_run` | `g++ -O2 -I$C/r8brain -I$D -o $B/r8b_run $D/r8b_run.cpp -lpthread` |
| `r8b_run_patched` | copy `$C/r8brain` to `$B/r8b-patched`; in `CDSPResampler.h:219` change `( IsThirdFirst \|\| i > 1 )` to `( IsThirdFirst )`; same command with `-I$B/r8b-patched` |
| `zita_ir` | `g++ -O2` with zita's `resampler.cc` and `resampler-table.cc` |
| `rubato_run` | copy `rubato_run.rs` to `$C/rubato/examples/process_raw_profiles.rs`; `cargo build --release --example process_raw_profiles`; copy the binary |
| `ssrc_run` | build SSRC with CMake (`-DCMAKE_BUILD_TYPE=Release`; it builds its own SLEEF), then `g++ -std=c++20 -O2 -I$C/ssrc/src/include -I$B/ssrc/inst/include -I$D $D/ssrc_run.cpp $B/ssrc/lib/libshibatchdsp.a -L$B/ssrc/inst/lib -lsleefdft -lsleef -ltlfloat -lgomp -lpthread` |
| `kfr_run` | KFR needs clang; zig's bundled one does: `zig c++ -std=c++20 -O2 -mcpu=x86_64_v3 -I$C/kfr-full/include -I$D $D/kfr_run.cpp $C/kfr-full/src/dsp/sample_rate_conversion.cpp` (zig from the PyPI wheel `ziglang` 0.17.1, unpacked, not installed) |
| `pw_run` | `P=$C/pipewire/spa/plugins/audioconvert`; `gcc -O2 -Ipw-stub -I<spa headers 1.4.9> -I$P $D/pw_run.c $P/resample-native.c $P/resample-native-c.c -lm`. `pw-stub/resample-native-precomp.h` holds an empty precomputed-table list, so every table is computed at start (plain C path, no SIMD) |
| `webrtc_run` | `g++ -std=c++20 -O2 -I$B/webrtc-stub -I$C/webrtc -I$D $D/webrtc_run.cpp $C/webrtc/common_audio/resampler/sinc_resampler.cc`. The stub folder replaces five `rtc_base` headers (checks, cpu_info, aligned_malloc, arch, gtest_prod_util) by minimal ones |
| `silk_run` | compile `silk/resampler*.c` and `resampler_rom.c` with `gcc -O2 -DVAR_ARRAYS -DOPUS_BUILD -Iinclude -Icelt -Isilk -Isilk/fixed`, link with `silk_run.cpp` |
| `android_gen` | `g++ -std=c++20 -O2 -I$B/aosp-stub -I$C/aosp-av/media/libaudioprocessing -I$D $D/android_gen.cpp`. Only AOSP's filter generator runs (`AudioResamplerFirGen.h`); the mixing loop does not |
| `libdsp_run` | in libDSP 5.0.2: `g++ -std=gnu++98 -O2 -w -fpermissive -include string.h -D_REENTRANT -D_GNU_SOURCE -DUSE_MEMMOVE -I. -I../Inlines-1.4.0 -I../DynThreads-1.0.2 -c` on DSPOp, FFTInterpolator, FFTMultiRate, Filter, FIRInterpolator, FIRMultiRate, IIRCascade, IIRInterpolator, IIRMultiRate, ReBuffer, RecInterpolator, Transform4, Transform8, TransformS; link with `libdsp_run.cc -lpthread` |

libsoxr, libsamplerate, libspeexdsp (all through `ctypes`) and FFmpeg are the system packages.

## libsoxr's dither routine (`soxr_dither.c`)
`I=$CODE/soxr/src; gcc -O2 -w -I$I soxr_dither.c -o $BUILD/soxr-dither/d64 -lm`; the same with `-DLONG32` as `d32`, `-DPORTABLE` as `d64p`, both as `d32p`.
`$CODE` and `$BUILD` are `$C` and `$B` above. `rint-clip.h` and `rint.h` are included unmodified. Used by `../lists_check.py`.
