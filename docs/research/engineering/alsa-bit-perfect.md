# ALSA for bit-perfect output

## What is established

**Device naming: why `hw:`.** The `hw` device "uses the hw plugin" with arguments CARD, DEV, SUBDEV; `plughw` "uses the plug plugin and hw plugin as slave"; the `default` device "is equal to plug plugin with hw plugin as slave" [G-alsalib-pcm, "PCM naming conventions"]. The plug plugin converts format, rate and channels as needed, so only `hw:` guarantees that what the application writes is what the driver gets. (dmix/dsnoop/softvol are other alsa-lib plugins that are added only through configuration; opening `hw:` bypasses all of them — inference from the naming rules, consistent with the alsa-lib plugin model.) A second, belt-and-braces guard: `snd_pcm_hw_params_set_rate_resample(pcm, params, 0)` sets `SND_PCM_HW_PARAMS_NORESAMPLE` and is documented as "Restrict a configuration space to contain only real hardware rates" [G-alsalib-src l.4983–5001]; the kernel flag is `SNDRV_PCM_HW_PARAMS_NORESAMPLE (1<<0) /* avoid rate resampling */` [G-lx-asound l.388]. `snd_pcm_set_params(..., soft_resample=0, ...)` is the convenience form ("0 = disallow alsa-lib resample stream") [G-alsalib-src l.8815].

**Hardware parameters.** A refinement system: "application choose the full-range of configurations at first and then application sets single parameters until all parameters are elementary" [G-alsalib-pcm]. Access modes: `MMAP_INTERLEAVED`, `MMAP_NONINTERLEAVED`, `MMAP_COMPLEX`, `RW_INTERLEAVED`, `RW_NONINTERLEAVED` [G-alsalib-pcm]. Formats relevant here: `S24_LE` = 24 bits in the "low three bytes" of a 4-byte container; `S32_LE` = full 32-bit; `S24_3LE` = 24 bits "in three bytes" (packed) [G-lx-asound l.188, 197, 218]. For USB, snd-usb-audio exposes exactly one integer PCM format per alt setting from the subslot size: 3 → S24_3LE, 4 → S32_LE (never S24_LE) [G-lx-format]. Consequence: on a 4-byte-subslot UAC2 DAC, a player that only offers S24_LE needs `plughw` and conversion; a bit-perfect player must speak S32_LE (24-bit data left-justified, low byte zero) — the conversion is trivial but must be ours, not a plugin's.

`snd-usb-audio`'s hardware template: `SNDRV_PCM_INFO_MMAP | MMAP_VALID | BATCH | INTERLEAVED | BLOCK_TRANSFER | PAUSE`, `period_bytes_min 64`, `periods_min 2`, `periods_max 1024` [G-lx-pcm l.739–752]. `BATCH` (`/* double buffering */`) [G-lx-asound l.279] tells applications the position is updated in chunks, not per sample.

**Software parameters** [G-alsalib-pcm, "Software related parameters"]:
- `avail_min`: "If the count of available frames is equal or greater than this value, then application will be activated."
- `start_threshold`: playback starts automatically when the buffered frame count reaches it; "If you want to use explicit start (snd_pcm_start), you can set this value greater than the ring buffer size".
- `stop_threshold`: "automatically stop the running stream, when the available frames crosses this boundary" (for playback: empty space). Setting it to the boundary keeps the stream running through an underrun ("free-wheel").
- `silence_threshold` / `silence_size`: fill ahead of the application pointer with silence before an underrun, "usable for applications when an underrun is possible (like tasks depending on network I/O etc.)".
- `tstamp_mode`: `SND_PCM_TSTAMP_MMAP` timestamps at period boundaries, readable with `snd_pcm_htimestamp`.

**Position and delay semantics.**
- `snd_pcm_avail_update` is cheap but uses the pointer as of the last interrupt; `snd_pcm_avail` "reads the current hardware pointer in the ring buffer from hardware and calls snd_pcm_avail_update then"; `snd_pcm_avail_delay` returns both "in sync" [G-alsalib-pcm].
- `snd_pcm_delay`: "For playback the delay is defined as the time that a frame that is written to the PCM stream shortly after this call will take to be actually audible ... in case of a playback underrun this value will not necessarily got down to 0 ... If the application is interested in the fill level of the playback buffer of the device, it should use #snd_pcm_avail* functions" [G-alsalib-src l.1125–1150].
- `snd_pcm_htimestamp(pcm, &avail, &tstamp)`: "Obtain last position update hi-res timestamp" with the avail at that moment [G-alsalib-src l.1196–1225].
- Kernel model: `trigger_tstamp` at start; `tstamp` at the last update; the ASCII diagram splits delay into codec delay + hw delay + queued samples; the "link time" can be "indirectly estimated (e.g. with the frame counter in USB)"; the link-time/system-time ratio "can be used to track long-term drifts between audio and system time" [G-lx-tstamp].
- For USB specifically: `snd_usb_pcm_delay` estimates the in-flight frames as `queued − frame_diff·rate/1000`, where `frame_diff` is the USB frame number (1 ms units, low 8 bits) since the last completed URB: "Approximation based on number of samples per USB frame (ms), some truncation for 44.1 but the estimate is good enough" [G-lx-pcm l.32–66]. The pointer callback is "just based on the hwptr_done value", advanced at URB completion [G-lx-pcm].

**XRUN and recovery.** `-EPIPE` means underrun (playback) / overrun (capture); "It is recommended to use the helper function snd_pcm_recover" [G-alsalib-pcm]. `snd_pcm_recover` handles `-EINTR` (no-op), `-EPIPE` (calls `snd_pcm_prepare`), `-ESTRPIPE` (loops `snd_pcm_resume` while `-EAGAIN`, sleeping 1 s per poll, then prepare); anything else is returned unchanged [G-alsalib-src l.8774–8810]. After `prepare` the stream is PREPARED, so with the normal `start_threshold` it restarts on the next write that crosses the threshold; data in the ring is discarded. `snd_pcm_hw_params` itself leaves the stream PREPARED [G-alsalib-pcm, "Managing the stream state"].

**mmap vs read/write.** mmap gives "direct pointers" to the ring buffer and requires `snd_pcm_mmap_commit`; it is "zero-copy" [G-alsalib-pcm]. With USB low-latency playback, however, the driver sets `SNDRV_PCM_INFO_SYNC_APPLPTR` (`/* need the explicit sync of appl_ptr update */`) so the kernel sees every application-pointer update even in mmap mode [G-lx-pcm l.1250–1254; G-lx-asound l.280; G-iwai2021]. In effect each commit becomes a syscall, so mmap brings little over `snd_pcm_writei` for this driver (inference from the flag's purpose). `use_vmalloc` defaults to yes; "For architectures with non-coherent memory like ARM or MIPS, the mmap access may give inconsistent results with vmalloc'ed buffers. If mmap is used on such architectures, turn off this option" [G-lx-alsaconf] — directly relevant to an ARM receiver that would use mmap.

**Verifying bit-perfect output.** `/proc/asound/cardN/pcmXp/subY/hw_params` prints `access`, `format`, `subformat`, `channels`, `rate: R (num/den)`, `period_size`, `buffer_size`; `sw_params` prints `tstamp_mode`, `avail_min`, `start_threshold`, `stop_threshold`, `silence_threshold`, `silence_size`; `status` prints `state`, `delay`, `avail`, `avail_max`, `hw_ptr`, `appl_ptr` [G-lx-corepcm l.379–462; G-lx-procfile]. For USB, `/proc/asound/cardN/stream0` adds the selected interface/alt setting, format, "Bits:", rates, data packet interval, momentary frequency and feedback format [G-lx-proc]. `xrun_debug` (with `CONFIG_SND_PCM_XRUN_DEBUG`) logs XRUNs; `xrun_injection` forces one for testing [G-lx-procfile]. These confirm the configuration path; they do not prove sample identity. Sample identity needs an end-to-end test: a known pattern (e.g. a pseudo-random 24-bit sequence) captured digitally after the DAC's receiver (an S/PDIF or I2S capture) or a DoP stream that the DAC must recognise (any modification breaks the marker sequence, so a DAC lighting its DSD indicator is a cheap bit-transparency check — inference from [G-dop11]).

## Formulas

```
frames(ms)       = rate * ms / 1000;  bytes = frames * channels * bytes_per_sample
latency(buffer)  = buffer_size / rate
USB delay granularity ~ 1 ms (frame counter); pointer granularity = one URB (<= period / urbs_per_period)
low-latency USB playback active  <=>  lowlatency=1  AND  !implicit_fb_sink  AND  stop_threshold <= buffer_size
Rate estimate from ALSA: Fs_est = d(hw_ptr) / d(t)  over windows >> URB period (or read Momentary freq)
```

## Numbers

ALSA sizes at S32_LE stereo (8 bytes/frame), computed here:

| Frames | at 705.6k | at 768k | Bytes |
|---|---|---|---|
| 512 | 0.726 ms | 0.667 ms | 4096 |
| 1024 | 1.451 ms | 1.333 ms | 8192 |
| 2048 | 2.902 ms | 2.667 ms | 16384 |
| 4096 | 5.805 ms | 5.333 ms | 32768 |
| 8192 | 11.61 ms | 10.67 ms | 65536 |
| 16384 | 23.22 ms | 21.33 ms | 131072 |

- 1 ms of 768k stereo S32 = 768 frames = 6144 B; one USB microframe = 96 frames = 768 B.
- USB delay estimate resolution: 1 ms = 768 frames at 768k (from the 1 ms frame-number basis) — coarse compared with the 96-frame microframe.
- snd-usb-audio limits: `period_bytes_min` 64, 2–1024 periods [G-lx-pcm].

## What it means for a build

- Open `hw:CARD=<id>,DEV=0` by card id (stable across USB re-enumeration), call `set_rate_resample(0)`, request `S32_LE`, `RW_INTERLEAVED` (mmap gains little with `SYNC_APPLPTR`, and mmap on ARM with vmalloc buffers is warned against), the exact rate, and check the chosen values back; fail loudly rather than fall back to `plughw`.
- Set `stop_threshold = buffer_size` (default) to keep the low-latency USB path; handle `-EPIPE` with `snd_pcm_recover` (or explicit prepare + prefill), and report each XRUN upstream as an event, since the ring contents are lost.
- Use `silence_threshold/size` only as a safety net for network gaps; it inserts zeros that are not in the source.
- Derive the receiver's "consumption clock" from `hw_ptr` progression with `snd_pcm_status`/`htimestamp` over long windows, or from `stream0`'s "Momentary freq"; do not servo on `snd_pcm_delay` jitter, which is quantised to 1 ms for USB.
- Verification checklist per boot: `hw_params` shows `format: S32_LE`, `rate: 768000 (768000/1)` (or 705600), `stream0` shows the expected alt setting, "Bits: 24/32", "Feedback Format 16.16"; plus one end-to-end bit-exact capture test per image release.
