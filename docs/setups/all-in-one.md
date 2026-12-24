# All in one: player, host and target on one computer

One computer finds the music, does the DSP and feeds the DAC. **Start here.** You need no second machine, you hear your DSP on the first evening, and every
part can move to its own box later.

`Status: written from documentation, not yet tried`, except the script (see the Linux part). We run the three parts on separate machines.

| Who | Advice |
| --- | --- |
| You are new to this | start here, with the computer you have |
| You want to compare filters or upsampling | stay here: the DAC gets the same samples as in any other setup |
| The computer is silent, near the DAC, and plays without clicks | a second box is optional |
| It hums, buzzes or clicks, or you work and play games on it | add a [target](../../target/README.md) |

## What you give up, and how to get it back

| You give up | Effect | What gives it back |
| --- | --- | --- |
| Punctuality: updates, a browser or a game compete with the music | clicks, if the buffer is short | a buffer of seconds, or the whole track in RAM |
| Quiet around the DAC: the PC's supply, graphics card, ground | sometimes measurable at the DAC's output, depends on the DAC and wiring | an isolator or optical link: [electrical side](host-target-one-box.md#the-electrical-side). Software does not cure it |
| A steady load: the DSP runs while you listen | supply current and heat follow the load; what reaches the DAC depends on its supply and ground | compute first, then play |
| A simple system: hundreds of processes beside the audio | none, as long as nothing runs dry | separate boxes |

**Full preloading gives back the first and third.** Compute the finished track into RAM, then only play it. During the music the computer's audio work is copying 6 MB
a second, and a stall of any program matters no more, except to the one that plays. Only its last buffer (0.1 to 0.5 s) must be refilled in time.

The price: a few seconds before the first track, and memory. At 705.6k/32 a 5 minute track is 1.7 GB, so 16 GB of RAM holds it with room for a desktop.
All sizes: [RAM preload](../concepts/ram-preload.md).

## Step 0: the right samples, without DSP

First make sure that nothing between the player and the DAC changes the sound. The system's mixer does: it converts everything to one rate.

| System | Do | Check |
| --- | --- | --- |
| **Linux** | give the player the DAC as `hw:CARD=DAC,DEV=0` ([ALSA](../../target/usb-output.md#set-up-alsa)). On a desktop, switch the DAC off in the sound settings first, or PipeWire holds it | `cat /proc/asound/DAC/pcm0p/sub0/hw_params` shows the track's rate |
| **Windows** | a player with **WASAPI exclusive** (or the DAC's ASIO driver) | the DAC shows the track's rate; other sounds are silent |
| **macOS** | a player with **exclusive (hog) mode** | the same, or *Audio MIDI Setup* shows the rate |

[mpv](https://mpv.io/manual/stable/) is free and does it on all three:

```sh
mpv --audio-device=help                                                        # list the devices
mpv --no-video --audio-device=alsa/hw:CARD=DAC,DEV=0  track.flac               # Linux
mpv --no-video --ao=wasapi --audio-exclusive=yes      track.flac               # Windows; add --audio-device=...
mpv --no-video --ao=coreaudio_exclusive               track.flac               # macOS; add --audio-device=...
```

Leave mpv's volume at 100 and set the level at the DAC or amplifier. **Turn that down first.**

## Step 1: compute, then play

**On Linux** use [`play-whole.sh`](play-whole.sh): it upsamples each track completely into RAM, plays it, and prepares the next one meanwhile. We ran it on ALSA's
pretend device `null`, not on a DAC.

```sh
sudo apt install ffmpeg alsa-utils
DSP_CPU=0-2 OUT_CPU=3 docs/setups/play-whole.sh hw:CARD=DAC,DEV=0 705600 ~/Music/Album/*.flac
```

How it works, its options and its limits: [host and target in one box](host-target-one-box.md#way-1-the-whole-track-first).

**On Windows and macOS** do the same in two commands. The ffmpeg you use must have soxr (`ffmpeg -buildconf` lists `--enable-libsoxr`):

```sh
ffmpeg -i track.flac -map 0:a:0 -af "volume=-3dB:precision=double,aresample=osr=705600:resampler=soxr:precision=33:osf=s32:output_sample_bits=24:dither_method=triangular" -c:a pcm_s32le -rf64 auto now.wav

mpv --no-video --ao=wasapi --audio-exclusive=yes --cache=yes --demuxer-max-bytes=6GiB --demuxer-readahead-secs=36000 now.wav
```

- On a Mac write `--ao=coreaudio_exclusive` in place of the two WASAPI options.
- The cache options make mpv read the whole file into RAM at the start. Then it does not matter that it lies on a disk.
- `-rf64 auto` is for files beyond 4 GB, which plain WAV cannot hold.
- Use 768000 for tracks at 48, 96 or 192 kHz. If the DAC refuses, its driver has a lower limit: try 352800 or 192000, or ASIO.
- Clicks at the start only: wait until the disk is quiet, or raise `--audio-buffer`.

**With live DSP instead** (EQ and volume that act at once): [CamillaDSP](https://github.com/HEnquist/camilladsp) runs on all three systems and has an `exclusive: true` setting for
[WASAPI](https://github.com/HEnquist/camilladsp/blob/master/backend_wasapi.md) and [CoreAudio](https://github.com/HEnquist/camilladsp/blob/master/backend_coreaudio.md). Your
player sends to a virtual sound card, CamillaDSP takes it from there. Give it a large `chunksize` and `queuelimit`.

## Step 2: a real player in front

Any [player](../../player/README.md) that can start a command, or a small web page of your own, can call step 1 for the chosen album. Keep the three jobs as three programs
from the first day, even on one computer:

```
player  -- "play these files" -->  host: file -> finished track in RAM  -->  target: RAM -> DAC
```

The first arrow is the [control interface](../../player/control-api.md). The second is a file in RAM now, and [ZeeFlow](../../protocol/README.md) later. Then moving a part to another
box changes an address and nothing else.

## Step 3: fewer interruptions

In this order; each row removes one cause of a stall:

| Do | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Do not sleep while playing | `systemd-inhibit --what=sleep COMMAND` | power plan: never sleep on mains | `caffeinate -i COMMAND` |
| Keep USB awake | `usbcore.autosuspend=-1` in the boot line | power plan: USB selective suspend off | not needed |
| Give the player priority | `chrt`, own core ([how](host-target-one-box.md#which-core-does-what)) | `start "" /high mpv.exe ...` | leave it |
| Keep big jobs away | a separate login without desktop | updates outside listening hours; no games | the same |
| DAC on its own socket of the PC, not on a hub | yes | yes | yes |

More for each system: [Windows](../../host/windows.md), [macOS](../../host/macos.md), [bare-metal Linux](../../host/bare-metal.md). With a whole track in RAM, a tuned Windows and an untuned one deliver the same samples on time. What is left is electrical: supply and ground, which another box changes and tuning does not.

## Check that it works

1. The DAC shows the computed rate (705.6), not the file's.
2. Play an album while you browse and copy files. No clicks.
3. Pull the network cable during a track: it plays to the end.
4. To compare two settings: same level, and without knowing which is which. [Measure](../measure.md).

## What goes wrong

| You see | Likely reason |
| --- | --- |
| `Device or resource busy` (Linux) | the desktop's PipeWire holds the DAC. Turn its profile off in the sound settings |
| Exclusive mode refused (Windows) | *Sound > device > Advanced*: allow exclusive control; close other programs that use the DAC |
| Rate never changes | you are in shared mode, through the mixer |
| Computer slows to a crawl | RAM is full: shorter tracks, a lower rate, or `S24_3LE` |
| Buzz that changes with the mouse or graphics | ground loop: [electrical side](host-target-one-box.md#the-electrical-side) |

## When to move on

| Because | Next setup |
| --- | --- |
| Noise from the PC, or it stands far away | [player and host here, a small target at the DAC](player-host-one-box.md) |
| You want one quiet box at the DAC, and the PC for everything else | [host and target in one box](host-target-one-box.md) |
| You want each job on its own machine | [three boxes](README.md#three-boxes) |

## Ask your LLM

- "I have (Windows 11 / macOS / Linux), a (DAC) and (RAM). Read `docs/setups/all-in-one.md`. Take me through step 0 and step 1, and check after each command that it worked."
- "Read `docs/setups/play-whole.sh`. Write the same for Windows in PowerShell with ffmpeg and mpv: compute the next track while the current one plays, and delete finished ones."
- "Build a small local web page that lists my music folder and plays an album through step 1. Keep player, host and target as three modules, as step 2 says."
