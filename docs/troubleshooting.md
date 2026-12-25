# Troubleshooting: which box is it, and what to do

Status: built and measured by us

Most messages and figures here come from faults we made on purpose on one Linux PC: player, host and both receivers, with a file or nothing in the place of the DAC. Lines marked **(code)** are read from the source
and were not provoked. Nothing on this page was tried with a real DAC, so the parts about noise, USB and wrong pitch are the least proven.

**Loud noise? Amplifier off first**, then read [noise](#6-noise).

## First: ask the three boxes

| Box | Ask it | Good |
| --- | --- | --- |
| **Player** | the banner on its page, its log, `curl http://127.0.0.1:8877/api/status` | `"ok":true`, `"host":true`, `"host_fault":null`, and in `stream` all `true` |
| **Host** | `curl http://127.0.0.1:18800/v1/status`, and what the program prints | `last_error` is `null`, `underruns` does not grow |
| **Target** | what the receiver prints; on SIGTERM or Ctrl-C it prints all its counters | no `refused` line; `zeeflow.underruns` and every `errors_*` are 0 |

As a service, each program's lines are in `journalctl -u <service>`. With a token on the host: `curl -H "Authorization: Bearer <token>" ...`; the token belongs in no log and in no question to an LLM.

**Read `last_error` first.** It has a `code` for the box and a `detail` for the cause:

| `code` | Box | Go to |
| --- | --- | --- |
| `fetch_failed` | between player and host | [no sound](#1-no-sound) |
| `bad_audio`, `track_too_large` | the file | [no sound](#1-no-sound) |
| `output_lost` | between host and target, or the target | [not found](#2-host-or-target-not-found) |
| `rate_not_supported` | the file, the host's limit, or the DAC; `detail` says which | [refused](#3-refused) |
| `dsp_failed` | host | [filter refused](#8-filter-refused) |

The **host's log** has one line for each stream, with the reason in brackets:

```
zf-sender: zeeflow:192.168.1.50:18900: stream ended (source-end: the engine ended the stream); connections=8 streams=8 requests=742 ... err.connect=0 err.busy=0 ...
```

`source-end` and `stopped` are normal. The counters add up **since the host started, over all outputs**: compare two lines, not one with zero.

## 1. No sound

| What you see | Box | Cause and fix |
| --- | --- | --- |
| It plays, the time runs, no error | host or behind the target | the level: `level_db` in the status. The host starts at `volume_start_db`, -30 unless you set another. Then the DAC's input, the amplifier, the DAC's own volume in `alsamixer` |
| Time runs, still nothing | host | the wrong output: compare `active_output_id` with the one you want. Or the host was built for tests: it then says `built with the FAKE sender: nothing will be sent` |
| "No host is set. Put its address in HOST_URL and start the player again." | player | `HOST_URL` is empty |
| "The host could not fetch the track from this player (... `HTTP status 403`)" | player | the host's address is not in `STREAM_ALLOWED_CLIENTS`. The player's log: `stream: refused GET /t/... from <address>`: that is the address to allow |
| the same with `connect failed` or `connect deadline` | player | wrong `STREAM_BASE_URL`, or a firewall on port 8878. In a container the player cannot know its address: set it. Test **from the host**: `curl -I http://192.168.1.20:8878/` must answer at all, even with 403 or 404 |
| "The host may not fetch from this player (...)" | host | put the player's address into `source.allow`: `http://`, the number and the port, no name |
| `/api/status` of the player has `"listener": false` | player | the port is taken. Its log: `File listener failed to start on ...: Address already in use`. Another player still runs |
| "The host has restarted: press Play to go on. ..." | host | press Play. The level is back at the start level, on purpose |
| Tracks are marked unavailable, one after the other | file or DAC | the player's log names each: `Track at idx=0 unavailable (rate_not_supported: ...)`. It skips a track that cannot be played and gives up after 10. **All of them** means the DAC or a limit, not your files: [refused](#3-refused) |

Causes in the file, in the log line above or in `detail` after `the track did not load:`

| Text | Meaning |
| --- | --- |
| `not FLAC` | another player sent the host something else. Ours turns MP3 into FLAC first |
| `unsupported sample rate 32000 Hz` | the host takes 44.1, 48, 88.2, 96, 176.4 and 192 kHz |
| `unsupported bit depth (16 and 24 only)`, `unsupported channel count` **(code)** | convert the file: 24 bits, stereo |
| `STREAMINFO has no MD5`, `MD5 mismatch`, `corrupt FLAC` **(code)** | damaged, or written by a program that leaves the checksum out: `flac -t file.flac`; encode it again |
| `over the RAM budget`, `over the size cap` **(code)** | raise `ram_mib` under `[source]`, if the host has the memory |

## 2. Host or target not found

**The host.** The player's banner: "The host is not answering: no connection to http://... (ConnectionRefusedError). Check that it is on and HOST_URL is right."

| Behind it | Do |
| --- | --- |
| `ConnectionRefusedError` | the machine is there, the program is not, or it listens elsewhere. It says at its start `listening on 127.0.0.1:18800`: **that address is reached from the same machine only.** Set `listen` to `0.0.0.0:18800` and a `token` |
| `TimeoutError` **(code)** | wrong address, machine off, or a firewall |
| "The host does not accept this player's token: check HOST_TOKEN." | the two tokens differ |
| the host ended | run it by hand and read the last line; `echo $?` gives the [exit code](../host/engine/crates/zeeflow-host/README.md#configure) |

What the host said when we gave it a wrong config:

| Exit code | Message | Fix |
| --- | --- | --- |
| 3 | `output.a.volume_max is not a setting of this program` | a typing error: the key is `volume_max_db` |
| 3 | `control.token is missing: 0.0.0.0:... can be reached from other machines` | `openssl rand -hex 16` |
| 3 | `output.a.address is zeeflow:<IPv4>:<port>, such as ...` | numbers, no names |
| 4, 5 | `threads.realtime: ... needs the right CAP_SYS_NICE`, `threads.lock_memory: ... CAP_IPC_LOCK` | give the rights, or switch both off for now |
| 7 | `there is no filter named "kaizer"; this program has: ...` | choose from the list it prints |
| 8 | `the control server: Address already in use` | an older host still runs. After a stop, give it a second or two |

**The target.** The player says for every one of these: "The host lost the output (the target did not take the stream). Check that the target is on." The **host's log** knows more:

| Host's log | Cause |
| --- | --- |
| `connect: Connection refused` | the target is on, the receiver does not run, or the port is wrong. On the target: `ss -ltn` must show 18900 |
| `connect: no answer in 2000 ms` | wrong address, target off, cable, firewall |
| `READY: BUSY for 2000 ms (another stream holds the receiver)` | another host or a test program plays to it |
| `READY: status 3, the receiver's device failed` **(code)** | the target is fine, its DAC is not: [DAC not found](#7-dac-not-found-or-busy) |

The host opens the target only when you press Play. So choosing an output that is switched off gives no error yet.

**It played and then stopped:**

| Host's log | `detail` in the status | Cause |
| --- | --- | --- |
| `peer-closed: the receiver closed the connection` | `the target closed the stream` | the receiver ended or its DAC failed. **Or the host itself stood still for more than 2 seconds**: the receiver's log then says `no AUDIO within 2000 ms` **(code)** |
| `peer-silent: no request for 2000 ms` | `the target fell silent` | target switched off, cable out, or the receiver hangs |

## 3. Refused

| Message | Who refuses | Do |
| --- | --- | --- |
| `this output's DAC does not take 192000 Hz, and no filter is chosen that could convert it` | host | the file's rate is above `max_rate_hz` or not in `rates_hz`, and no filter is chosen for it. Choose a filter that also goes down, such as `bell-gentle-linear`. Raise the limit **only** if the DAC takes that rate |
| `the filter "bell-short" cannot make 48000 Hz into 705600 Hz` | host | `rate` is `all-44k` or `all-48k` and the filter does whole ratios only. Choose one for any ratio, such as `deep-linear`, or `rate = "own-family"` |
| `DSD passes untouched (direct_dsd) only with dop_input, and with the lowest and the highest volume at -3 dB` | host, at its start | `direct_dsd = true` needs `dop_input = true`, `volume_min_db = -3` and `volume_max_db = -3`, and a volume control behind the DAC |
| `the target does not take 705600 Hz`; host's log `READY: status 2, the rate or format is not supported` | DAC, through the receiver | `max_rate_hz` is above what the DAC takes. The receiver's log has the reason, for example `alsa: hw:... does not take 705600 Hz` **(code)**. Set the limit to a rate the DAC lists |
| receiver: `does not take S32_LE` **(code)** | DAC | a card that offers only `S24_3LE`: [not written yet](../target/receiver/README.md#how-it-works) |
| "Another player controls the host. Take over from it?" | host | your choice: the other one loses control, its music stops only when you start yours |
| `409 above_ceiling`, "the ceiling of dac is -30 dB" | host | `volume_max_db`. [Think first](first-power-on.md#5-raise-the-ceiling) |
| `409 level_moved` | host | somebody else changed the volume meanwhile. The slider jumps to the true level; move it again |
| receiver ends with `refused: this plays to a real output at full level: say --audible` | receiver | read [first power-on](first-power-on.md), then add `--audible` |

All codes of the interface: [control API](../player/control-api.md#conditions-retries-errors).

## 4. Clicks or dropouts

Note the counters, listen until it has clicked a few times, and look again. **Only one of the three grows:**

| What grows | Box | What we did to get it | Usual cause and fix |
| --- | --- | --- | --- |
| `underruns` in the **host's status** | host: the DSP is late | held the host on one core with 20 busy programs and the filter `lobe-128k`: 130 in 16 s, the time crept, and the target counted none | a filter too heavy for the machine: choose one with a smaller `cpu_share`, or a lower format; [sizing](../host/sizing.md). Keep other work off its cores |
| `zeeflow.underruns` at the **target** | the way between them, or the host stood still | froze the host for 1 s: one underrun at the target, **0 in the host's status**. A freeze of 0.2 s did nothing | Wi-Fi, a busy switch, a VM that is paused or moved, power saving. [Pacing](../protocol/design.md#pacing-and-how-to-choose-the-rate) for a Pi 3 |
| neither, but `state` is `waiting` | player | sent half of a file and waited 7 s: `playing`, `waiting`, `playing`, and no underrun anywhere | a slow disk, share or internet line, at the start of a track |
| nothing | target to DAC, or the file | not tried | USB: [the table there](../target/usb-output.md#what-goes-wrong), and `dmesg` on the target. If the click is always at the same place, it is in the recording, or it is [clipping](dsp/level.md): 3 dB less volume |

The receiver prints its counters only when it is stopped, so stop it after the test. More tools: [verify](kernel/verify.md#1-underruns-first).

A track that **breaks off** with `the track broke off: body shorter than Content-Length`: the player or its line went away in the middle of the file.

## 5. Wrong speed or pitch

Compare two numbers while it plays: `output_rate_hz` in the host's status and the rate on the DAC's display, or `rate:` in `/proc/asound/card*/pcm0p/sub0/hw_params` on the target.

| Difference | Cause |
| --- | --- |
| none, and the pitch is wrong | the file: its header states a wrong rate. Try [the two quiet tones](first-power-on.md#2-make-two-quiet-tones) |
| 48 against 44.1 (1.5 semitones up or down) | a clock of the wrong rate family: an I2S board with one crystal, a wrong overlay ([I2S](../target/i2s-output.md#who-makes-the-clock)); or a rate typed by hand for `aplay` or `nc` |
| exactly double or half | a program that takes stereo for mono, or 16 bits for 32: amplifier off, [noise](#6-noise) comes next |

`output_rate_hz` higher than the file's rate is **not** a fault: that is upsampling, and the pitch stays. Our receiver states each stream's rate to the card and refuses if the card sets another, so with it only the last
step, the DAC's clock, can be wrong. A tiny steady difference, some parts in a million, is how far two crystals differ; the DAC's own clock sets the pace,
and [the buffers take it up](concepts/clocks-and-buffers.md).

## 6. Noise

**Amplifier off.** Then find out which kind it is, on a cheap speaker at the lowest level:

| Kind | Usual cause | Check |
| --- | --- | --- |
| loud hiss or roar in place of the music | samples misread: wrong word length, DSD taken for PCM. [What each mistake looks like](first-power-on.md#what-can-go-wrong-at-full-level) | `format:` in `hw_params` is `S32_LE`. Set the output's `dsd` back to `"none"`. Try the reference receiver: if [its file is right](setups/try-on-one-pc.md#4-is-every-bit-there), the fault is behind the receiver |
| faint noise in place of DSD | the DAC does not know DoP, or something changes the samples on the way | the DAC's display says PCM: use native DSD or none |
| roar over I2S, or swapped channels | the pin order of the HDMI socket | [I2S](../target/i2s-output.md#pins) |
| crackle on loud passages only | clipping | 3 dB less, and the [limiter](dsp/level.md#the-limiter) |
| faint hiss that stops with the music | noise shaping at too low a rate, or a DAC that dislikes much ultrasound | choose `triangular` as dither and compare |
| hum or whine, also without music | a ground loop or the power supply, reaching the DAC through a cable's shield | an isolator, an optical link or another supply: [the electrical side](setups/host-target-one-box.md#the-electrical-side). Measurements with and without an isolator: [what matters](concepts/what-matters.md#what-is-measured-so-far) |

## 7. DAC not found or busy

The receiver starts without looking at the DAC and says `listening on TCP 18900, output hw:CARD=DAC,DEV=0`. **It opens the card only when music comes**, so a missing DAC shows at the first Play, as a `refused` line in **its** log:

| Receiver's log | Do |
| --- | --- |
| `alsa: cannot open hw:CARD=...: No such device` | DAC off, cable, or another name: `aplay -L \| grep ^hw:`. Use the name, not the number |
| `...: Device or resource busy (another program plays to it)` **(code)** | who holds it: `sudo fuser -v /dev/snd/*`. Usually PipeWire, PulseAudio or MPD: remove it from the target |
| `...: Permission denied` **(code)** | the user is not in the group `audio`: `sudo usermod -aG audio <user>`, then log in again |
| `alsa: default may change the samples on their way: name the hardware itself` (exit code 2) | use a name that begins with `hw:` |
| `built without ALSA: install libasound2-dev and run build.sh again` (exit code 2) | do that |
| `bind/listen on TCP 18900: Address already in use` (exit code 1) | the receiver runs already |
| `timed sink: cannot examine /dev/zfrelease: No such file or directory (is zfrelease.ko loaded?)` | you want ALSA and forgot `--alsa`; or the module is not loaded: [its page](../target/driver/README.md) |

With the timed-release module the DAC is missing from `aplay -L`. That is right: the module has it.

## 8. Filter refused

A choice that this output cannot use is grey in the player, with the reason. Those we met, on an output with `max_rate_hz = 96000`:

| Reason | Meaning |
| --- | --- |
| `it works at no rate up to 96000 Hz, this output's limit` | this noise shaper needs room above the audible range: 176.4 kHz or more. Take `ladder-quiet` or `triangular` |
| `this output takes 96000 Hz at most` | the format is above `max_rate_hz` |
| `no filter is chosen for music of 88200 Hz: the dither "deep-9" does not work at 88200 Hz with 24 bits` | also on a DAC that takes 768 kHz, and only after you choose it: the list does not mark it before. The filter for music above 48 kHz is `none`, so such files stay at 88.2 kHz, too low for this shaper. Choose a filter there too |

The same in the config stops the host with exit code 7: `output a: music of 44100 Hz: the dither "shaped" does not work at 88200 Hz with 24 bits`.

- **`dsp_failed`** in `last_error`: the part failed while it was made or while it ran. Choose another; the host never does so by itself.
- **The choice is back to the old one after a restart:** the host could not write its state file, or the config was changed, which wins over an older choice.
- **A long filter starts late:** it is computed at the first play of each rate.

## 9. The player does not see files

| What you see | Cause |
| --- | --- |
| "Directory not found" | `MUSIC_ROOT` is wrong. The log says at the start which folder it uses: `Player started: host=... music=...` |
| "Permission denied" **(code)** | the user that runs the player may not read the folder. A service often runs as another user than you |
| the folder is there, some files are missing | the list shows `.flac` and `.mp3` only. In our test folder the `.wav` and the `.m4a` were left out without a word. Convert: `ffmpeg -i in.wav out.flac` |
| a folder is missing | folders that are links are not shown, nor names that begin with a dot **(code)** |
| empty in a container | the folder is not mounted: [`compose.yaml`](../player/app/compose.yaml) |

## 10. Position or gaps wrong

| What you see | Why |
| --- | --- |
| a gap between two tracks | **another output rate**: that is a new stream, and always a short gap. By itself the host sends music of 44.1 kHz at 705.6 and music of 48 kHz at 768. With `rate = "all-44k"` both go out at 705.6 kHz, in one stream without a gap |
| a gap at the same rate | the modulator was changed "from the next track"; or the next file was not there in time: `queue.items[].load` in the status must be `ready` before the track ends. A long hi-res track may not fit beside the present one: raise `ram_mib` |
| the time jumps ahead by up to 0.4 s at a change of filter | the target first plays out what it holds; no music is lost. Otherwise the time is what is heard: the filter's delay and the target's buffer are taken off, only the DAC's own delay is not |
| long silence at the start, then no pause, seek or volume | `preload = true`: the target first takes the whole stream, then plays it [from its memory](../player/control-api.md#an-output-that-plays-from-memory) |
| pause, volume or a filter react late | `buffer_ms` (400) and the target's buffer are already filled with the old sound. That is the price of having no dropouts. `changes = "in-buffer"` [takes the first half away](dsp/quiet-changes.md), but not for a filter |
| a tick at a pause, a stop or a turn of the volume | the old fades of 10 and 20 ms, heard with bass and organ notes: [`changes = "in-buffer"`](dsp/quiet-changes.md). At the start or end of one track of a live album: `soft_edges = true` |
| the time stands still and the page says it plays | the host is gone: read the banner |
| silence between songs that is not in the album | tracks from different masters often have it in the file. Compare with another player |

## Still stuck

Take one box out at a time, always with the amplifier off:

1. **Without the DAC:** point the output at the [reference receiver](../protocol/reference/README.md). Right there, wrong at the DAC: it is the target.
2. **Without the host:** `python3 protocol/reference/zeeflow_sender.py 192.168.1.50 quiet-44.wav` plays a file straight to the target. It passes **no volume control**: take the
   [quiet tone](first-power-on.md#2-make-two-quiet-tones), as WAV (`ffmpeg -i quiet-44.flac quiet-44.wav`).
3. **Without the player:** use the calls in the [control API's example](../player/control-api.md#example).

## Ask your LLM

- "Read `docs/troubleshooting.md`. Here are the host's status, its last 20 log lines and the receiver's log: (paste, without the token). Which box is it? Say which line proves it, then give me one thing to try."
- "My music clicks. Write a script that reads `underruns` and `state` from the host's status every second and writes a line whenever one changes, so that I can compare it with what I hear."
