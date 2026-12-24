# Formats: rates, DSD, DoP, MQA

## 1. What passes

As stated by the maker, the standard or the code. "Native" DSD means raw one-bit data, not packed as PCM.

| System | Highest PCM | DSD | Source |
| --- | --- | --- | --- |
| **ZeeFlow** | 768 kHz / 32 bit in our chain | native to DSD1024, DoP to DSD256; tested on a simulated card, not yet on a DAC | [specification](../../../protocol/zeeflow-v1.md#dsd) |
| Roon Ready | 768 kHz / 32 bit | yes | [roon-ready] (c) |
| NAA | not stated on the pages read | native, up to DSD1024 with some DACs, says its author | [naa-dsd] (c) |
| Squeezelite | tests a DAC for up to 1,536 kHz | DoP or native, five layouts | [squeezelite-h, squeezelite-man] |
| UPnP, HTTP, NFS | any file the player can read | DSF and DFF files, if the player can | [mpd-user] |
| VBAN | 705.6 kHz; 768 kHz is not in its list | no | [vban] |
| RAVENNA | 384 kHz | native in Merging's products, up to DSD256; their ALSA driver has no DoP | [ravenna-cmp, ravenna-lkm] |
| AVB, Milan | 192 kHz | not in the formats we read | [packet formats](../engineering/network-transport.md) |
| AES67 | 48 kHz required; 44.1 and 96 optional; 24 bit | no | [aes67-wiki] |
| Chromecast Audio | FLAC to 96 kHz / 24 bit | no | [cast-media] |
| Sendspin | whatever player and server agree on; every server must offer FLAC at 44.1 and 48 kHz, 16 and 24 bit | no | [sendspin] |
| Snapcast | set in the server; 48 kHz / 16 bit by default | no | [snapserver-conf] |
| AirPlay 2 | 48 kHz / 24 bit stereo is what an open receiver gets | no | [shairport-airplay2] |
| Sonos | 48 kHz / 24 bit, from files | no | [sonos-formats] |

**High rates and small packets do not go together.** A packet on ordinary Ethernet holds at most 1,460 bytes after the RTP header, 182 stereo samples of 32 bits. At 768 kHz that is 4,220 packets a second, each with its own deadline (computed). TCP needs as many packets, but the
target's program need not wake for each.

**Say a no that helps.** Sendspin's player lists its formats in order of preference. SlimProto's player sends its highest rate. A UPnP renderer has a list of types. Dante uses the common subset. ZeeFlow v1 only answers "not supported", and the host must know or try.

## 2. DSD

The theory is in [topic 07](../dsp/07-delta-sigma-dsd/README.md). This is what a transport has to get right.

### Raw DSD

- **Bit order.** Linux knows five layouts: bytes, 16-bit and 32-bit words, each word little- or big-endian [alsa-asound]. Files differ too: DSF usually holds the oldest bit in the lowest place [dsf], DFF in the highest. A protocol should fix one order, and let each end convert. The big-endian
  32-bit layout is the simplest to state: *the oldest bit is the highest bit of the first byte*.
- **What "rate" means.** MPD counts bytes for each channel, so DSD512 is 2,822,400 [mpd-user]. ALSA counts words of the chosen layout. In 32-bit words, two channels take 8 bytes, the same as a ZeeFlow frame, and the numbers become (computed):

  | | Bits per second and channel | 32-bit frames per second | As DoP, frames per second |
  | --- | --- | --- | --- |
  | DSD64 | 2,822,400 | 88,200 | 176,400 |
  | DSD128 | 5,644,800 | 176,400 | 352,800 |
  | DSD256 | 11,289,600 | 352,800 | 705,600 |
  | DSD512 | 22,579,200 | 705,600 | 1,411,200 |
  | DSD1024 | 45,158,400 | 1,411,200 | 2,822,400 |

- **Silence is 0x69, not zero.** All zeros is not silence in DSD but the most negative signal there is. Linux fills every DSD format with 0x69 [alsa-pcm-misc]; Squeezelite and MPD use the same byte [squeezelite-dsd, mpd-silence].
- **A DAC does not say that it can.** The USB audio class has no bit for DSD. Linux keeps a list of known devices, some with reversed bits, some that take DoP only, some that need a private command first [linux-quirks]. So a target knows what works only from that list or from its owner.
- **Changing over makes noise in some DACs.** MPD can play DSD silence before a stop, "a workaround for some DACs which emit noise" [mpd-plugins]. Squeezelite can add a pause of silence, half before and half after a change between PCM and DSD [squeezelite-output].

### DoP: DSD dressed as PCM

DoP 1.1 [dop] puts 16 DSD bits into the lower part of a 24-bit sample and a marker into the top 8 bits. The marker alternates between 0x05 and 0xFA from one frame to the next, and is the same in all channels.

- **The recommended receiver enters DSD after 32 correct markers and leaves it at the first wrong one.** One frame of ordinary zeros is enough.
- So **silence in DoP is not zero either:** it is the marker, correctly alternating, with 0x69 0x69 behind it.
- **The alternation must hold across everything the target inserts.** Squeezelite writes the markers anew on all output, silence included, to keep the phase [squeezelite-dop]. A target that passes samples along and inserts nothing has nothing to do. A target that fills an underrun must first know that the stream is DoP. Nobody has to tell it: it can count 32 markers in turn, as a DAC does [dop].
- A second marker pair, 0x06 and 0xF9, is for links that cannot double their rate: two PCM channels then carry one DSD channel.
- Mistaken for PCM, DoP is quiet noise: a tone near 88 kHz at about −34 dB, says the standard, "nothing harmful"; from the marker bytes we compute −27 dBFS. The opposite mistake can be worse. MPD therefore leaves DoP off until the user says that the DAC can do it, as it "may be harmful to other hardware" [mpd-plugins].
- **Any volume control or dither on the way destroys it.** Squeezelite forces its gain to 1 for DSD.

Raw DSD needs half the words of DoP and no trick, but a DAC and driver that take it. DoP passes through anything that is bit-exact at 24 bits.

## 3. MQA

MQA packs a lossy description of the high frequencies into the lower bits of a 24-bit file; the upper bits stay playable as PCM [mqa-wiki]. The format is owned by Lenbrook since 2023, and a decoder needs a licence.

For a transport this is easy: **the file is ordinary PCM, and nothing has to be announced.** The DAC finds the MQA data in the samples. What it cannot survive is a change in the lower bits: volume, dither, resampling, crossfade, or cutting to 16 bits (inferred from the packing). A bit-exact protocol such as ZeeFlow therefore
passes MQA, but a host that upsamples has destroyed it before the protocol sees it. Whether the result is worth having is a matter for [topic 12](../dsp/12-decimation-adc-src-quality-mqa/README.md).

Useful as a test: a DAC with an MQA or DSD light is a crude bit-exactness meter. If the light stays on, the path did not touch the samples it looks at.

## 4. What changes bits without being asked

- multi-room correction ([clocks and sync](clocks-and-sync.md) §3)
- a sound server: PipeWire and PulseAudio mix and convert by default
- a renderer that converts to what its DAC takes. Roon asks makers to let its core convert instead, or to show the conversion to the user [roon-ready] (c)
- a volume control in software, anywhere

ZeeFlow's answer is a checksum at both ends. Among the systems here we saw nothing like it; Roon shows the path in words instead ("signal path").
