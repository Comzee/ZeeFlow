# UPnP into the host: any phone app drives your DSP

**What it is:** your DSP host pretends to be a streamer. An app finds it, says "play this address", and the host fetches the track, upsamples it
and sends it to the target by [ZeeFlow](../zeeflow-v1.md). To the app it is a normal renderer.
**You want it when** you like an existing app and want your own DSP too. If you write the player yourself, the [control API](../../player/control-api.md) is
simpler and safer.

```
APP --"play http://.../track.flac"--> HOST: UPnP side -> fetch, decode -> DSP -> ZeeFlow --> TARGET --> DAC
```

**We have not built this.** Our host takes its commands from our own player. The page is a design; what we tried of it is marked.
Terms are explained in the [README](README.md).

## Three ways

| | A. upmpdcli + MPD + pipe | B. own small renderer | C. a finished one on the player machine |
| --- | --- | --- | --- |
| UPnP side | [upmpdcli](https://www.lesbonscomptes.com/upmpdcli/) | you write it, on a library | upmpdcli and MPD on another box, sending your host a stream |
| Who fetches and decodes | MPD | your DSP program | MPD |
| Your DSP gets | samples, in real time | **the whole file, early** | samples, in real time |
| Extra on the host | 2 programs and their libraries | one | nothing |
| Work | an evening | days, with an LLM | an evening, plus a network step |
| Choose it for | trying it out | the clean host, preloading, exact gapless | keeping the host untouched |

For C, MPD's `httpd` output with FLAC is one possible stream; it is live, so it ties two clocks together
([why that matters](../../docs/concepts/clocks-and-buffers.md)).

**Our advice: try with A, stay with B.** B gives the DSP complete files: it knows length and rate beforehand, can compute ahead of time, and
nothing but your own code runs on the clean machine.

## A. MPD pipes into the DSP

`Status: written from documentation, not yet tried` with a real DSP. In a container (Debian 13, MPD 0.24.5, upmpdcli 1.10.2) we tried it with a
stand-in that only copied samples at the right speed: what came out was the source, bit for bit, across a gapless join.

Install and set up as in [as-target.md](as-target.md#stage-1-mpd-and-upmpdcli-on-a-normal-linux), with this output in place of ALSA:

```
audio_output {
    type        "pipe"
    name        "DSP"
    command     "/usr/local/bin/to-dsp"
    format      "*:32:2"
    mixer_type  "null"
}
```

`format "*:32:2"`: 32-bit stereo, the file's own rate. The pipe carries bare samples, no header, so the script asks MPD for the rate:

```sh
#!/bin/sh
# /usr/local/bin/to-dsp : MPD starts this for each stream; samples arrive on standard input
fmt=$(mpc -h 127.0.0.1 status '%audioformat%')      # for example 96000:24:2
exec /usr/local/bin/my-dsp --rate "${fmt%%:*}" --in-format s32le
```

What we saw, and what the MPD source says:

- **The DSP must take samples at playing speed.** When our stand-in swallowed them as fast as they came, MPD finished a 20 s track at once, reported "stopped"
  before the app had named the next track, and gapless was gone. A small input buffer and a blocking read are enough.
- **Same rate, next track:** the program keeps running; samples follow without a gap. **Other rate:** MPD closes the pipe and starts the program again;
  `mpc` then showed the new rate.
- **Stop, pause and seek are not told to the program.** Pause closes the pipe. Whatever the DSP has already read still plays. Keep its input short, below
  half a second, or let upmpdcli call a script on stop (`onstop`, `onpause` in `upmpdcli.conf`) that tells the DSP to go silent.
- **The time in the app** runs ahead by what the DSP and the target hold.
- **Use `pipe`, not `fifo`.** MPD's `fifo` output runs by the computer's clock and *empties the pipe* when it is full: you lose music.
- **Volume:** `mixer_type "null"` shows a slider but changes nothing. Your DSP reads the number (`mpc volume`) and applies it at high precision, before
  dither. Start low: MPD says 100 at the start. `"none"` removes the slider.
- **DSD** arrives converted to PCM.

## B. An own small renderer

`Status: written from documentation, not yet tried`. Sources: [AVTransport:1](http://www.upnp.org/specs/av/UPnP-av-AVTransport-v1-Service.pdf),
[RenderingControl:1](http://upnp.org/specs/av/UPnP-av-RenderingControl-v1-Service.pdf), [ConnectionManager:1](http://upnp.org/specs/av/UPnP-av-ConnectionManager-v1-Service.pdf),
[Device Architecture 1.1](http://upnp.org/specs/arch/UPnP-arch-DeviceArchitecture-v1.1.pdf) and
[2.0](https://openconnectivity.org/upnp-specs/UPnP-arch-DeviceArchitecture-v2.0-20200417.pdf), and the source of upmpdcli.

### Do not write the network part yourself

| Library | Language | Licence |
| --- | --- | --- |
| [async_upnp_client](https://github.com/StevenLooman/async_upnp_client) | Python; has a server side | Apache-2.0 |
| [pupnp](https://github.com/pupnp/pupnp) | C | BSD-3-Clause |
| [libnpupnp](https://framagit.org/medoc92/npupnp) with [libupnpp](https://framagit.org/medoc92/libupnpp) | C++ | BSD-style; LGPL-2.1 |
| [GUPnP](https://gitlab.gnome.org/GNOME/gupnp) | C, GLib | LGPL-2.1 |

### The smallest renderer that works

Device type `urn:schemas-upnp-org:device:MediaRenderer:1`, a fixed unique id (UDN) that never changes, and three services. `InstanceID` is always 0.

**AVTransport:1**

| Action | Standard says | What yours does |
| --- | --- | --- |
| `SetAVTransportURI` | required | remember address and metadata, **begin to fetch at once**; the play state does not change |
| `SetNextAVTransportURI` | optional; **needed for gapless** | remember and fetch the next track; a new call replaces it; an empty address removes it |
| `Play`, `Stop`, `Seek` | required | seek with unit `REL_TIME`, target `H:MM:SS` |
| `Pause` | optional; apps expect it | keep the position |
| `Next`, `Previous` | required | you have no list: answer error 711 or go to the next track if you have one |
| `GetTransportInfo` | required | `STOPPED`, `PLAYING`, `PAUSED_PLAYBACK`, `TRANSITIONING`; status `OK`; speed `1` |
| `GetPositionInfo` | required | track 1, length, address, metadata, `RelTime`. Apps ask every second |
| `GetMediaInfo` | required | current and next address with metadata, `NrTracks` 1 |
| `GetDeviceCapabilities`, `GetTransportSettings` | required | fixed answers: `NETWORK`; `NORMAL`; the rest `NOT_IMPLEMENTED` |
| `GetCurrentTransportActions` | optional | for example `Play,Stop,Pause,Seek` |

**RenderingControl:1**: required are only `ListPresets` and `SelectPreset` (`FactoryDefaults`). In practice you need `GetVolume`, `SetVolume`, `GetMute`,
`SetMute` for channel `Master`, 0 to 100. Be careful with `SelectPreset`: it must not make anything louder.

**ConnectionManager:1**: `GetProtocolInfo` (a list like `http-get:*:audio/flac:*`; name only what you decode, with the odd spellings too: `audio/x-flac`),
`GetCurrentConnectionIDs` (`0`), `GetCurrentConnectionInfo`.

**Error codes you will use:** 402 bad arguments, 701 not possible now, 710 seek unit unknown, 711 seek target impossible, 714 file type unknown, 716 not found,
718 wrong instance.

### Events, where most own renderers fail

An app *subscribes* and then waits for messages.

- **Only one variable is sent:** `LastChange`. Its value is itself an XML text, *escaped inside* the outer XML. Metadata inside that is escaped **again**.

```xml
<Event xmlns="urn:schemas-upnp-org:metadata-1-0/AVT/"><InstanceID val="0">
  <TransportState val="PLAYING"/>
  <CurrentTrackURI val="http://192.168.1.10:9790/a.flac"/>
</InstanceID></Event>
```

- **For RenderingControl** the namespace ends in `/RCS/`, and volume has a channel: `<Volume channel="Master" val="40"/>`. Older texts, and upmpdcli, use
  `/AVT_RCS` for both; read by tag name and do not insist on either.
- **The first message** goes out right after the answer to the subscription, number `SEQ: 0`, with **all** variables. Later ones only what changed.
- **At most one message per 0.2 s.** Collect changes in between.
- **Never send the position** as an event. Apps ask for it.
- **Subscriptions end** after the time you granted (30 minutes is usual) unless renewed. Drop a subscriber that does not answer.
- **Accept only callback addresses in your own network.** Otherwise your host can be made to call strangers: the *CallStranger* fault. The 2.0 standard
  has required this since 2020.

### The track change, exactly

1. The app has sent track 1 and, during it, `SetNextAVTransportURI` for track 2.
2. Track 1's last sample is followed by track 2's first. **State stays `PLAYING`.**
3. Now send one event with the new `AVTransportURI`, `CurrentTrackURI`, metadata and length, and an empty `NextAVTransportURI`.
4. The app sees its next track is running and sends track 3.

If you report `STOPPED` in between, many apps believe the track ended and push the next one: a track is skipped. If there is no next track: play
to the very last sample, *then* report `STOPPED`. That is the app's sign to send the next one.

Send the event when the listener **hears** the change: subtract what is still in your DSP and target. Early is a wrong title; but do not be later than about
a second, or apps lose patience.

### Between UPnP and the DSP

```
SetAVTransportURI -> fetch the whole file to RAM -> decode -> DSP -> queue -> ZeeFlow
SetNext...        -> the same, waiting behind it;  same rate family: no break in the DSP
```

- **Fetch at once and completely.** Addresses from streaming services are valid only for a while.
- **State `TRANSITIONING`** while you load. Answer the *command* at once: the limit is 30 s, users wait about one.
- **Different rate for the next track:** finish the filter's tail, end the ZeeFlow stream, start a new one. Same rate: let the filter run through.
- **Stop:** close the ZeeFlow connection. The target goes silent at once.
- **Volume** belongs in the DSP, before dither. After a restart begin at a low level, **not** at the last one, and refuse a jump upward that no hand would
  make. The reasons and rules are in the [control API](../../player/control-api.md#volume).
- **Two masters:** if your own player also controls the host, decide who wins. Simplest: the last one who said "play"; tell the other by an event.
- **Where it runs:** UPnP, fetching and decoding go to the housekeeping core, never to a DSP core: [clean host](../../host/README.md).
- **An address is an order to fetch.** Accept only `http` and `https`, limit size and time, never `file:`.

## Known behaviour of control points

| Behaviour | What you do | From |
| --- | --- | --- |
| sets the address, never sends `Play` | an option "play when set"; upmpdcli has `avtautoplay` for it | upmpdcli's source names Raumfeld |
| sends a new address while playing, expects it to play | if you were playing, play the new one | upmpdcli does this |
| sends empty or odd metadata | play anyway, show the file name | our test; upmpdcli `checkcontentformat = 0` |
| gapless off until you find the switch | tell your users | [BubbleUPnP's change log](https://bubblesoftapps.com/bubbleupnp/changelog.html) |
| asks `GetProtocolInfo` and hides or converts what is missing | list all types, `audio/dff` for DSD | [Audirvana's help](https://help.audirvana.com/en/support/solutions/articles/202000059923-how-to-troubleshoot-upnp-connection) |
| never subscribes, only asks every second | make all `Get...` answers right too | the standard allows it |
| sends "next" twice | replace, do not append | upmpdcli guards against it |
| sends the next address after the end | accept it; the state is `STOPPED`, wait for `Play` | our test |

## Check that it works

1. Two different apps find the host; both show title, length and a moving time.
2. A 30 s track, then another, same rate: record what leaves the host. Its samples equal those of one joined file through the same DSP.
3. Stop, pause and seek take effect within a second at the DAC.
4. Send `SetNextAVTransportURI` 1 s before the end, and once after it. Nothing hangs.
5. Pull the phone out of the network during a track: the track and the known next one still play.
6. Restart the host: volume is low.

## What goes wrong

| You see | Cause |
| --- | --- |
| app shows "playing" but no title or time | events escaped once in place of twice, or no first event |
| every second track skipped | `STOPPED` reported between gapless tracks |
| app loses the device after half an hour | announcements not repeated before their `max-age` ran out |
| two devices with one name | the unique id changed at restart |
| tracks end at once | version A: the DSP does not hold back the pipe |

## Ask your LLM

- "Read `protocol/upnp/as-host-input.md`. Set up version A in a container with a stand-in for the DSP, silent. Prove that two joined tracks come out bit for bit."
- "Read the same page and `player/control-api.md`. Write a renderer with async_upnp_client that turns the UPnP actions into calls of my host's control API.
  First list the actions and events and your tests, then code."
- "Here is a network recording of [app] with my renderer. Compare it with 'The track change, exactly' and tell me where they differ."
