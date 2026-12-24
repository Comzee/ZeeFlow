# The ZeeFlow receiver

`zeeflow-receiver` is the one program a target needs. It listens on TCP 18900, asks the host for 100 ms of audio at a time ([ZeeFlow
v1](../../protocol/zeeflow-v1.md)) and plays it, samples unchanged, through one of two outputs:

| Output | Option | For |
| --- | --- | --- |
| **ALSA** | `--alsa hw:CARD=...,DEV=...` | any Linux computer with any sound card; start here |
| **timed release** | `--device /dev/zfrelease` | our kernel module, [`target/driver`](../driver/), with the fewest wake-ups ([why](../timed-release.md)) |

`Status: built and measured by us` with the timed release: the [figures of the target chapter](../README.md#what-we-measured-on-grade-3) come from it. The ALSA output is
newer: its tests pass on a simulated card and on ALSA's `null` and `file` devices, but it has **not yet played on a real card**, PCM or DSD.

## Build

On the target itself, or on any computer of the same kind:

```sh
sudo apt install g++ libasound2-dev         # Debian, Ubuntu, Raspberry Pi OS
target/receiver/build.sh                    # target/receiver/build/native/zeeflow-receiver
```

Without `libasound2-dev` it builds without the ALSA output and says so.

**For a RAM image** you want one file that needs no library on the target. It has the timed-release output only:

```sh
sudo apt install crossbuild-essential-arm64                                # on an x86-64 PC, for a 64-bit ARM board
CXX=aarch64-linux-gnu-g++ target/receiver/build.sh --static                # target/receiver/build/native/zeeflow-receiver
```

On the board itself, leave `CXX=...` out. If you want the same bytes from every build, `toolchain.sh --fetch DIR` downloads and checks one pinned cross compiler
(for Debian and Ubuntu PCs), and `build.sh --aarch64-tc DIR` builds with it into `build/aarch64/`.

## Run

**Turn the amplifier off first**: samples leave at the level they came with, and there is no volume control here.
There is no password either: it listens on every address of the computer, and [whoever reaches port 18900 can play to your DAC](../../protocol/zeeflow-v1.md). Let the firewall accept that port from the host alone.

```sh
aplay -L | grep ^hw:                                                    # the names of your cards
target/receiver/build/native/zeeflow-receiver --audible --alsa hw:CARD=DAC,DEV=0
```

Then play something quiet to it, for example `python3 protocol/reference/zeeflow_sender.py 192.168.1.50 quiet.wav`.

| Option | Does |
| --- | --- |
| `--audible` | required: says that you know that it plays |
| `--alsa NAME` | a card by its hardware name. `default`, `plughw` and the like are refused, because they may resample or mix |
| `--device PATH` | the timed-release module's device, the default |
| `--cpu N` | the CPU it runs on. With the module: 0 unless you say otherwise, and never the module's own. With ALSA: any |
| `--port N`, `--counters FILE` | another port; the counters in a file when it is stopped (SIGTERM, Ctrl-C) |

Raise `net.core.rmem_max` to 2097152 or more (the command is in the next section). The kernel does not say so when it gives a smaller receive buffer.

## Start it at boot

`Status: written from documentation, not yet tried`. The unit passes `systemd-analyze verify`. It is for a system with systemd, such as Raspberry Pi OS or Debian, and the ALSA output;
the [RAM image](../image/README.md) starts the receiver by itself.

1. Stop a receiver that you started by hand. Then install the program, give it an ordinary user of its own in the `audio` group, and allow the network buffer:

   ```sh
   sudo install -m 755 target/receiver/build/native/zeeflow-receiver /usr/local/bin/
   sudo useradd --system --no-create-home --shell /usr/sbin/nologin --groups audio zeeflow-receiver
   echo 'net.core.rmem_max = 2097152' | sudo tee /etc/sysctl.d/60-zeeflow.conf && sudo sysctl --system
   ```

2. `/etc/systemd/system/zeeflow-receiver.service`, with your card's name:

   ```ini
   [Unit]
   Description=ZeeFlow receiver
   After=network.target sound.target

   [Service]
   User=zeeflow-receiver
   ExecStart=/usr/local/bin/zeeflow-receiver --audible --alsa hw:CARD=DAC,DEV=0
   Restart=on-failure
   RestartSec=5
   NoNewPrivileges=yes
   ProtectSystem=strict
   ProtectHome=yes
   PrivateTmp=yes

   [Install]
   WantedBy=multi-user.target
   ```

3. Amplifier off, then `sudo systemctl daemon-reload && sudo systemctl enable --now zeeflow-receiver`. Check: `journalctl -u zeeflow-receiver` says `listening on TCP 18900`.

It opens the card only when a stream begins, so the DAC may be switched on later, and it needs no address before it starts. It asks for no realtime priority and locks no
memory, so the unit sets no limits for them. After a new build, repeat the `install` line and `sudo systemctl restart zeeflow-receiver`.

## How it works

One thread, in [`src/receiver.cpp`](src/receiver.cpp): wait until the output has room for 100 ms, send one REQUEST, read exactly one AUDIO, write it to the
output. It wakes about three times for each 100 ms, because the kernel is told how many bytes to wait for (`SO_RCVLOWAT`). END plays out what is queued. Anything
else that ends a stream (a close, 2 s of silence from the host, a wrong message, a fault of the output) drops the queue at once. Then it listens again.

- **ALSA** ([`src/alsa_sink.cpp`](src/alsa_sink.cpp)): a second thread moves 300 ms of queue into the card's own buffer of about 200 ms whenever the card has room, so **the
  card's clock pulls the data**. Rate, format (S32_LE) and channels must be exactly what the card takes; if not, the host gets READY 2, "not supported". A 24-bit card that
  offers only `S24_3LE` is refused too: packing three bytes would lose nothing, but nobody has written it yet. If the queue runs dry, silence is played and one underrun counted.
- **DSD** ([how it travels](../../protocol/zeeflow-v1.md#dsd)): DoP goes through both outputs as PCM. Native DSD needs `--alsa` and a card with one of ALSA's five DSD formats; otherwise, and always
  with the timed release, the host gets READY 2. DSD silence is a pattern, not zeros: the ALSA output plays it before the first bits of native DSD, in every gap, and while it stops the card. It knows DoP
  by its markers and continues them. The timed-release module fills a gap in DoP with zeros, which a DAC plays as PCM silence, perhaps with a click.
- **Timed release** ([`src/timed_sink.cpp`](src/timed_sink.cpp)): writes into memory the module shares, 400 ms ahead of the DAC, with no system call for each write. The contract is
  in [`target/driver`](../driver/).

A third output is one class: `Sink` in [`src/sink.hpp`](src/sink.hpp), six functions.

**Counters**, printed at the end: `zeeflow.*` for the network (`requests`, `audio_msgs`, `underruns`, `answer_us_max`, `ends_*`, `errors_*`) and `sink.*` for the output. In a healthy
run `requests` equals `audio_msgs`, and `underruns` and every `errors_*` are 0.

## Test

```sh
target/receiver/test.sh          # no sound device, no root
host/sender/tests/interop.sh     # real streams against the C++ sender and the Python reference, bit for bit
```

| File | What |
| --- | --- |
| `tests/receiver_test.cpp` | the protocol over loopback, with a fake output and with the timed release over a model of the module |
| `tests/timed_sink_test.cpp`, `tests/zfrelease_model.*` | the timed-release output on a virtual clock |
| `tests/alsa_sink_test.cpp` | the ALSA output on a card that exists only in the test: refusals, gaps, a card that stops or is unplugged, and every place where DSD needs its own silence |

## Ask your LLM

> Read `target/receiver/README.md` and `target/usb-output.md`. I have a (board) with (distribution) and a (DAC). Build the receiver there, find the card's name and the formats it takes
> (`/proc/asound/card*/stream0`), test it with a -60 dBFS tone, then make a systemd service that starts it at boot.

> Read `src/sink.hpp`, `src/alsa_sink.cpp` and `tests/alsa_sink_test.cpp` in `target/receiver`. My card takes only S24_3LE. Add that format: the upper three bytes of each sample,
> and a refusal when the lowest byte is not 0. Extend the simulated card and the tests first.
