# The reference implementation

Two small Python programs that speak [ZeeFlow v1](../zeeflow-v1.md), one file each, standard library only. Use them to understand the protocol, to test
your own sender or receiver, and as a model for another language. They are **not** the way to play music: the receiver's DAC is a clock
in software, and Python is not made for real-time work. For music use the C++ [sender](../../host/sender/README.md) and [receiver](../../target/receiver/README.md).

`Status: built by us, not measured`: the tests pass on Linux with Python 3.12 and 3.14, over the loopback. For Windows and macOS it is written from
documentation, not yet tried.

| File | What |
| --- | --- |
| `zeeflow_sender.py` | sends a WAV file (16, 24 or 32-bit PCM, mono or stereo), a DSD file (`.dsf`) or a test tone |
| `zeeflow_receiver.py` | receives, with a simulated DAC clock; writes a WAV file (native DSD: raw frames) or throws the samples away |
| `test_reference.py` | 23 tests, also usable against a receiver of your own |

## Run it

```sh
python3 zeeflow_receiver.py --bind 127.0.0.1 --out received.wav --once     # window 1
python3 zeeflow_sender.py 127.0.0.1 music.wav                              # window 2
```

On Windows write `py` instead of `python3`, and allow the program in the firewall when it asks. Between two machines leave out `--bind`.

**It worked** when both print the same `sha256 of the samples`. Mind that `received.wav` is always 32-bit stereo, so the files
themselves differ although the samples are equal.

| Option | Program | Does |
| --- | --- | --- |
| `--tone 1000 --rate 768000 --seconds 5` | sender | a sine wave at -20 dBFS instead of a file |
| `--dop` | sender | sends a `.dsf` file as DoP, not as native DSD ([both explained](../zeeflow-v1.md#dsd)) |
| `--pace 8000000` | sender | the pacing rate, for a target with a USB network adapter ([how to choose](../design.md#pacing-and-how-to-choose-the-rate)) |
| `--preload` | receiver | asks until END, closes the connection, only then "plays" |
| `--preload-mb 1024` | receiver | the memory for that; a longer stream starts when it is full |
| `--queue-ms 400` | receiver | the depth of the queue, 400 at least |
| `--speed 10` | receiver | runs the DAC clock faster, to save time |

Ctrl-C in the sender ends the stream properly, with END.

## Test

```sh
python3 test_reference.py
```

About 6 seconds. It checks bit-exact transfer (with and without preload, for streams of 0, 1 and many frames), BUSY, END with and without samples,
close without END, late and half answers, every malformed message of the specification, the bytes of its test vectors, and DSD both ways: every
bit, the markers, and DSD silence first, last and at a stop.

### Check a receiver of your own

Start yours, let it be idle, and run:

```sh
ZEEFLOW_RECEIVER=192.168.1.50:18900 python3 test_reference.py ReceiverRules
```

In PowerShell: `$env:ZEEFLOW_RECEIVER="192.168.1.50:18900"; py test_reference.py ReceiverRules`. It needs 48 kHz. **Turn the amplifier off:** the test sends short pieces of noise at
full level.

For a sender of your own: run `zeeflow_receiver.py` and compare the checksums.

## Checked against the real thing

[`host/sender/tests/interop.sh`](../../host/sender/tests/interop.sh) runs both files on one machine against our C++ sender and receiver, with a file in place of
the sound device: noise at 44.1, 192 and 768 kHz, native DSD64 and DSD1024, and DoP at DSD64 and DSD256 arrive bit for bit in both directions. The C++ receiver passes `ReceiverRules` ([`target/receiver/test.sh`](../../target/receiver/test.sh)).
Earlier we also tried `--preload`, BUSY and stop both ways by hand.

## Where to change it

- **A target that is not Linux** (for Linux there is [our receiver](../../target/receiver/README.md)): replace the class `SimulatedDac`. The pull loop needs only `fill()`, `capacity`, `write()` and the time until there is room. With a
  sound device, take the fill level from the device, never from a clock. See [the target chapter](../../target/README.md).
- **Your DSP as source:** `send_stream()` takes any function `read_frames(n)` that returns up to `n` frames as bytes. Fewer than `n` means the music ends.
  A DSD modulator goes through the class `DsdSource`, which adds the silence and the markers.
- **Heavy use:** let the kernel wake you once for each message (`SO_RCVLOWAT`), copy straight into the output's memory, and do not
  look for a stop signal ten times a second as this code does.

## What goes wrong

| Message | Cause |
| --- | --- |
| `connect ... refused` or `timed out` | receiver not running, wrong address, firewall on port 18900 |
| `the receiver is busy` | another stream runs; also a sender that hangs, for up to 2 s |
| `unknown format` for a WAV file | floating-point samples, or a 24-bit file with the newer header, which needs [Python 3.12](https://docs.python.org/3/library/wave.html) |
| underruns with a tone at a high rate | a slow machine: Python computes the sine sample by sample; use a WAV file |

## Ask your LLM

- "Read `protocol/zeeflow-v1.md` and both files in `protocol/reference/`. Port the receiver to (language) for (system). Keep one thread and the same
  states. Run `ReceiverRules` against it until it passes."
