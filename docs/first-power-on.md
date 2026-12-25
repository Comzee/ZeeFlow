# First power-on: protect ears, headphones and speakers

Status: built by us, not measured

A mistake in software can send noise at full level, and full level is as loud as your amplifier goes. This page is the order that keeps such a mistake harmless. Use it for the first sound, and again
after **every change of DAC, output, driver, format or program**.

What we tried: the config, the refusals and the tones below, on one PC with a file in the place of the DAC; the noise levels of wrong formats are computed from our own test tone. No DAC and no amplifier took part.

**In one line:** amplifier off, a ceiling in the host's config, a quiet tone, the right rate on the DAC's display, and only then the amplifier, at its lowest setting.

## 1. Before anything is switched on

Set the limits in the host's config, `host.toml`. For the first evening take much less than you will need:

```toml
[output.dac]
address = "zeeflow:192.168.1.50:18900"
max_rate_hz = 192000        # what your DAC's manual says, never more
bits = 24
filter = "kaiser"
dither = "triangular"
processes = ["limiter"]
volume_min_db = -80
volume_start_db = -60       # the level after every start of the host
volume_max_db = -30         # the ceiling; raise it in step 5
max_step_up_db = 3          # a larger raise must be confirmed
```

| Setting | What it protects against | What it does not do |
| --- | --- | --- |
| **`volume_max_db`** | everything that asks for more, from any player: refused, not lowered to fit. **The only firm limit on loudness.** Never above 0 | it scales samples. It cannot help when the samples are misread, see [below](#what-can-go-wrong-at-full-level) |
| **`volume_start_db`** | a loud level left over from yesterday: the host never keeps a level over a restart. Default -30 | while the host keeps running, last night's level stays |
| **`max_step_up_db`** | a slip of the finger: our player asks "Much louder: ...?" first. Default 6 | many small steps still reach the ceiling, and a program can confirm by itself |
| **`max_rate_hz`** | a rate the DAC does not take. A file above it is brought down by the filter, or refused if no filter is chosen that can do it | the receiver has no such limit: it takes what the card takes |
| **`processes = ["limiter"]`** | clipping of peaks after upsampling | **it does not protect ears.** It works after the volume and acts only at full scale. [Which limiter](dsp/level.md#the-limiter) |

Without these lines the defaults are 0 dB as the ceiling, -30 dB at the start, 6 dB a step, and no limiter. A setting with a typing error stops the host with a message; it is never ignored.
All keys: [`host.example.toml`](../host/engine/crates/zeeflow-host/host.example.toml).

The start level stands in the config, so every start is quiet: after a power cut, an update or a crash the host is stopped and at `volume_start_db`, and our player waits for you to press Play.

## 2. Make two quiet tones

```sh
ffmpeg -f lavfi -i "aevalsrc=0.001*sin(2*PI*1000*t):s=44100:d=30" -sample_fmt s32 quiet-44.flac
ffmpeg -f lavfi -i "aevalsrc=0.001*sin(2*PI*1000*t):s=48000:d=30" -sample_fmt s32 quiet-48.flac
```

1 kHz at -60 dBFS: a thousandth of full scale. Put both in your music folder. (The tone of `zeeflow_sender.py --tone` is at -20 dBFS and passes no volume control: too loud for this.)

## 3. Switch on, amplifier last

1. **Amplifier off.** Headphones unplugged, not only lying on the table.
2. DAC, then target, then host, then player.
3. Read what the host says: `listening on ...`. Then `curl http://127.0.0.1:18800/v1/status` on the host (with a token add `-H "Authorization: Bearer <token>"`): `state` is `stopped`, and your
   output has the `level_db` and `ceiling_db` from the config.
4. Play `quiet-44.flac`. The DAC's display shows a multiple of 44.1 kHz, never more than your `max_rate_hz`. Play `quiet-48.flac`: a multiple of 48 kHz.
   No display? On the target: `cat /proc/asound/card*/pcm0p/sub0/hw_params` while it plays ([USB output](../target/usb-output.md#check-that-it-is-bit-perfect)).
5. Press Stop, then Play, then change the track. No error in the player, the host or the receiver.
6. Still with the tone: now the amplifier, **at its lowest setting**, or a cheap small speaker first. At -60 dB for the file and -60 dB for the volume you must hear **nothing at all**. Any noise, hiss or crackle that
   comes with Play and goes with Stop is a fault: switch off and go to [noise](troubleshooting.md#6-noise).
7. Raise the host's volume to its ceiling of -30 dB, 3 dB at a time. The tone is now at -90 dBFS: still nothing, or almost nothing.
8. Then a quiet piece of music, from -60 dB upwards.

To switch off: Stop, **amplifier first**, then the rest in any order. Many DACs click when their clock starts or stops, or when they lose power.

## 4. The two proofs

- **Same pitch.** At a level where you hear them, both tones have the same pitch. If not: [wrong speed](troubleshooting.md#5-wrong-speed-or-pitch).
- **The volume works.** 10 dB less on the slider is clearly quieter. If nothing changes, the music does not come through this host, and none of the limits above holds.

## 5. Raise the ceiling

With the amplifier where you normally have it, raise `volume_max_db` a few dB at a time and restart the host, until the loudest music you own is as loud as you will ever want it. Stop there. That number is your ceiling, and it is
right for this amplifier setting only.

If you would like to use the DAC near full scale (that is where its noise matters least), turn the **amplifier** down, not the ceiling up. For upsampled music end at -3 dB, not 0:
[how much room to leave](dsp/level.md#how-much-room-to-leave).

The filter and the dither above are only for this first test. Which ones to take afterwards: [sound settings](sound-settings.md).

## Headphones

The special case: no distance, no time to react, and some are far more sensitive than others. Give them an output of their own in the config, with their own limits. A level belongs to one output, so the level of the loudspeakers never
reaches the headphones.

**Work the ceiling out first.** From the data sheets take the headphones' sensitivity in dB SPL at 1 volt, and the highest voltage your headphone output gives:

```
loudest possible = sensitivity + 20 x log10(volts)
ceiling          = the loudest you want - loudest possible
```

Example: 100 dB at 1 V, and an output of 2 V, give 106 dB SPL. If no peak should ever pass 85 dB: `volume_max_db = -21`. If the sheet gives dB for 1 **milliwatt**, convert: dB at 1 V = dB at 1 mW + 10 x log10(1000 / ohms).
With a volume knob after the DAC, this holds for the knob's highest position.

For scale: the World Health Organization calls [80 dB for up to 40 hours a week](https://www.who.int/news-room/questions-and-answers/item/deafness-and-hearing-loss-safe-listening) safe, and 90 dB for only four hours a week.

- First sound with the headphones **on the table**, then held away from the ear, then on the head.
- Take them off before you change the output, format, filter or DAC settings.
- For a test at a lower ceiling than the config's, the control API has the [guard](../player/control-api.md#volume): no client can play above it until it is ended. Our player has no button for it.

## What can go wrong at full level

**A quiet file is no protection when the samples are misread.** We took the tone at -60 dBFS and read it in the wrong way:

| Mistake | What the DAC plays | Level |
| --- | --- | --- |
| none | the tone | peak -60 dBFS |
| 24 bits in 32-bit words, read as 16-bit samples | noise in one channel | **peak 0, average -5 dBFS** |
| 24 bits packed in 3 bytes, read as 32-bit words | noise | **peak 0, average -9 dBFS** |
| native DSD (DSD64), read as 32-bit PCM | noise, and a strong DC voltage | **peak -1, average -5 dBFS** |
| DSD silence, read as 32-bit PCM | a constant DC voltage | **-1.7 dBFS** |
| DoP (DSD inside PCM), at a DAC that does not know it | a tone at 88.2 kHz and faint noise | -27 dBFS, of which -63 dBFS in the audible range |

In the second row the host's volume does not help either: with the tone at -90 dBFS the peaks were still at 0. That is why the amplifier stays off until the DAC has shown that it understands the stream.

| Danger | Protected? |
| --- | --- |
| **Wrong word length or format** | Yes with our receiver and `--alsa`: it opens the card with exactly the rate, 32-bit words and two channels, all conversion off, and refuses the stream otherwise. **No** with `aplay`, `nc` or your own program, where you state the format by hand, nor against a fault in the DAC's driver |
| **Native DSD to a DAC without it** | Yes with `--alsa`: refused unless the card lists a DSD format. The host sends no DSD unless the output has `dsd = ` in its config |
| **DoP to a DAC that does not know it** | **No.** Nobody can ask a DAC. You hear little, but the tone at 88.2 kHz goes to amplifier and tweeter. Try DoP with the amplifier off: the display must say DSD |
| **PCM and DSD at different loudness** | **No.** With many DACs the same volume differs by [up to 6 dB](dsp/level.md) between the two. The host takes the difference off PCM only when you name it: [`pcm_trim_db`](sound-settings.md#pcm-louder-than-dsd). Turn down before you change the format |
| **A DAC without a volume control** | Only by the host. The receiver has none and never touches a mixer; ZeeFlow carries no volume on purpose |
| **A DAC with a volume control over USB** | **No.** It stays as it was, and nothing here reads it back. Set it by hand (`alsamixer`), and look again after the DAC was unplugged |
| **A second player on the same host** | Yes: one player is in control, and all are under the same ceiling |
| **A second program on the target** (desktop sounds, MPD) | **Only while music plays**: the receiver then holds the card alone. Between streams the card is free, and another program plays at its own level. Remove such programs from the target |
| **Another sender in your network** | **No.** While a stream runs it gets BUSY. In between, anyone who reaches port 18900 of the target can play at full level, past every limit of the host. Let a firewall admit only the host's address |
| **A stop, a lost host or network** | Yes: a stop drops what is queued or ends in silence; when the host is lost the queue (under half a second) runs out into silence. Never the last buffer over and over |
| **A loud track after a quiet one** | **No**, unless you turn on volume matching in the player and your files have ReplayGain tags: it turns loud tracks down, never a quiet one up |
| **The first sample of a track** | **No fade.** A track that starts at full level does so at once. Fades exist only at pause, resume and seek (10 ms) and for a new volume (20 ms) |
| **Full scale itself** | **No.** 0 dB is allowed unless you set `volume_max_db` |

With the [timed-release module](../target/driver/README.md) the DAC leaves ALSA, so no other program on the target can open it. But the module is a kernel driver that forms the USB packets itself: for every first test of it, amplifier off.

**A target that is not our receiver** (MPD, UPnP, a stick with its own player) obeys none of the host's limits. Its own start level counts, and that is often [full level](../protocol/upnp/as-target.md).

## Ask your LLM

- "Read `docs/first-power-on.md`. My DAC is (name, highest rate, output volts), my amplifier (name), my headphones (sensitivity, ohms). Work out `volume_max_db` for both outputs, show the
  calculation, and write the two `[output]` sections. Do not start anything."
- "Guide me through part 3 of `docs/first-power-on.md`, one step at a time. Before each play ask me whether the amplifier is off. After each, read the host's status and the receiver's log and tell me what they show."
- "Write firewall rules for my target so that only (host address) reaches port 18900, and show me how to check it from another computer."
