# ZeeFlow, the protocol between host and target

ZeeFlow brings finished audio from the machine that computes it (the **host**) to the small computer beside the DAC (the **target**). The
target asks for 100 ms of audio whenever it has room; the host answers with exactly that. Four small messages over one TCP connection.

```
PLAYER ── any way you like ──> HOST ── ZeeFlow ──> TARGET ── USB or I2S ──> DAC
```

What it does:

- **The DAC sets the pace.** No clock crosses the network and nothing is resampled or dropped to keep up.
- **Every sample arrives, unchanged**, up to 32 bit / 768 kHz stereo in our chain, and you can prove it with a checksum.
- **Few wake-ups on the target:** one short burst every 100 ms, sleep in between. Or none during play, if it [preloads the track](../docs/concepts/ram-preload.md).
- **Clear faults:** a lost host means silence at once, never old samples.

What it does not do: find devices, choose tracks, set volume, or keep several rooms in step. It is designed for exact samples, the DAC's own pace, and little work for the target while the music plays. What that could change at the DAC, and what is measured so far: [what matters](../docs/concepts/what-matters.md).

## Do you need it?

| Your setup | Use |
| --- | --- |
| Player, DSP and DAC on one machine | no network protocol: [one box](../docs/setups/README.md) |
| Host does DSP to a high rate, separate target | **ZeeFlow** |
| Phone or player app straight to a target, no DSP | [UPnP](upnp/README.md): existing apps already speak it |
| A player that should feed your host | [UPnP into the host](upnp/as-host-input.md), or files over HTTP |
| Several rooms playing the same thing | Snapcast or another system from the [comparison](comparison.md) |
| A bought streamer as the target | what it speaks: UPnP, RAAT, AirPlay ... it will not know ZeeFlow |

## The pages

| Page | Read it to |
| --- | --- |
| [zeeflow-v1.md](zeeflow-v1.md) | build a sender or a receiver: every byte, limit and error, a checklist, test vectors |
| [reference/](reference/README.md) | run it now: both ends in Python, one file each, and tests for your own receiver |
| [design.md](design.md) | understand why it is so, choose the pacing rate, know the delay |
| [comparison.md](comparison.md) | see how others do it: UPnP, AES67, AirPlay, RAAT, SlimProto, Snapcast ... |
| [upnp/](upnp/README.md) | use the standard that player apps speak, at either end of the chain |

## Try it in two minutes

With Python 3.8 or newer on both machines, in `protocol/reference`:

```sh
python3 zeeflow_receiver.py --out received.wav                 # on the target
python3 zeeflow_sender.py 192.168.1.50 --tone 1000 --seconds 5   # on the host, with the target's address
```

Both print a checksum of the samples. The same checksum means bit-perfect. Nothing plays aloud: this receiver's DAC is simulated. The ones for music are the C++ [sender](../host/sender/README.md) and [receiver](../target/receiver/README.md).

Every message starts with the letters `ZFL1`: ZeeFlow, version 1. TCP port 18900 is
not registered to anyone in the [IANA list](https://www.iana.org/assignments/service-names-port-numbers/).

## Ask your LLM

- "Read `protocol/zeeflow-v1.md` and `protocol/reference/zeeflow_receiver.py`. Write a ZeeFlow receiver in (Swift, C#) for (macOS, Windows) that
  plays through (Core Audio, WASAPI exclusive), then check it with `ReceiverRules` in `test_reference.py`."
- "Read `protocol/zeeflow-v1.md`. My DSP program writes 32-bit stereo samples to a pipe. Write the sender that takes them from there."
