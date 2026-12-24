# Try it all on one PC, without a DAC

Status: built and measured by us

Player, host and target on one Linux computer, all three real except the DAC: the target here is the small Python receiver, which writes a file where a DAC would play.
**Nothing makes a sound.** At the end you know that your build works, and you have a chain to change and try things on before any hardware is involved.
On Windows, do it in WSL.

You need: a C++ compiler, `make`, [rustup](https://rustup.rs), [uv](https://docs.astral.sh/uv/getting-started/installation/), Python 3, `ffmpeg`, and a folder with a few FLAC files.
The first build takes a few minutes. All commands start in the top folder of this repo.

## 1. Build the host

```sh
host/sender/build.sh --out /var/tmp/zf-try/sender
(cd host/engine && ZF_SENDER_LIB_DIR=/var/tmp/zf-try/sender cargo build --release -p zeeflow-host)
```

## 2. A config for this trial

```sh
cat > /var/tmp/zf-try/host.toml <<'END'
[control]
listen = ["127.0.0.1:18800"]
[source]
allow = ["http://127.0.0.1:8878"]
[output.trial]
address = "zeeflow:127.0.0.1:18900"
max_rate_hz = 768000
bits = 24
filter = "none"
dither = "none"
processes = []
volume_start_db = 0
END
```

No filter, no dither, full volume: the file must arrive unchanged. **This config is for the trial only.** With a DAC and an amplifier, start from
[`host.example.toml`](../../host/engine/crates/zeeflow-host/host.example.toml), which begins quietly.

## 3. Start the three, each in its own terminal

```sh
python3 protocol/reference/zeeflow_receiver.py --bind 127.0.0.1 --out /var/tmp/zf-try/received.wav      # the target
```
```sh
host/engine/target/release/zeeflow-host --config /var/tmp/zf-try/host.toml                              # the host
```
```sh
cd player/app && MUSIC_ROOT=~/Music HOST_URL=http://127.0.0.1:18800 uv run zeeflow-player               # the player
```

Open <http://127.0.0.1:8877>, go to your local files and play one track to its end.

**Without a browser**, for example when an assistant does it: the page uses plain HTTP calls, and so can you. List a folder below `MUSIC_ROOT`, then send back a track exactly as it was listed:

```sh
P=http://127.0.0.1:8877; J='Content-Type: application/json'                      # every POST needs this header
curl -s "$P/api/local/browse?path=" | python3 -m json.tool                        # folders and tracks; then path=<folder>
curl -s -G --data-urlencode "path=<folder>" "$P/api/local/browse" -o /var/tmp/zf-try/tracks.json
python3 -c "import json; t=json.load(open('/var/tmp/zf-try/tracks.json'))['tracks'][:1]; print(json.dumps({'tracks': t, 'play': True}))" |
  curl -s -H "$J" -d @- "$P/api/queue/add-bulk"                                    # plays the first one
curl -s "$P/api/player/status"                                                    # "state":"2" plays, "0" has stopped: then do step 4
```

For step 5, after step 4. The host remembers the filter, over a restart too; for another bit-for-bit check choose `none` again.

```sh
curl -s "$P/api/host/dsp?output=trial" | python3 -m json.tool                     # the choices, each with its trade-off
curl -s -H "$J" -d '{"output":"trial","choose":{"filter_1x":"kaiser"},"when":"now"}' "$P/api/host/dsp"
curl -s -H "$J" -d '{}' "$P/api/queue/clear"
```

(`/api/queue/add` takes TIDAL tracks only.)

## 4. Is every bit there?

```sh
ffmpeg -v error -i ~/Music/your-track.flac -c:a pcm_s32le -f md5 -
ffmpeg -v error -i /var/tmp/zf-try/received.wav -c:a pcm_s32le -f md5 -
```

The same line twice: the player, the host and the network protocol changed nothing. (One track per stream. If you let a second track of the same rate follow, both are in the
file, without a gap.) A stop, a skip or a seek gives another line, because then part of the track is missing.

## 5. Now with DSP

In the player, open the sound settings of the output, choose a filter and play again. `ffprobe /var/tmp/zf-try/received.wav` now shows the higher rate, for example 705600 Hz.
Look at the result with the tools in [measure](../measure.md); change the filter during a track and listen to the file afterwards.
The receiver writes one file for each stream and replaces the last one: copy a file you want to keep.

## What we saw

On one PC with an Intel i9-12900K, two 24-bit tracks of 44.1 kHz went through all three programs and came out equal in all 264,600 frames, with no gap. A 1 kHz tone at
705.6 kHz went on at the same place when the filter was changed during play, and the largest step between two samples was no larger than the tone itself makes.

## Next

Put a real target in the place of the Python one: the [receiver](../../target/receiver/README.md) with your DAC. Change `address`, `max_rate_hz` and the volume limits in the
config, and leave everything else as it is. **Before the DAC gets an amplifier, read [first power-on](../first-power-on.md).** If something does not play: [troubleshooting](../troubleshooting.md). Then choose a [setup](README.md) and move the parts to their machines.

## Ask your LLM

- "Read `docs/setups/try-on-one-pc.md` and do it on this computer. Stop at the first step that does not give what the page says, and find out why."
- "The trial works. My target is a (Raspberry Pi 4) with a (USB DAC, at most 384 kHz). Write the config for it and tell me what to run there."
