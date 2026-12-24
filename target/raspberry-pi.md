# A target on a Raspberry Pi

From a stock system in an evening (grade 1) to a clean image that runs from RAM (grade 3). The grades are introduced in
[README.md](README.md).

## Which Pi

What matters is not processor speed but how USB and Ethernet are connected.

| | Pi 3, 3B+, CM3, CM3+ | Pi 4, CM4 | Pi 5, CM5 |
| --- | --- | --- | --- |
| **USB controller** | one old USB 2.0 controller (`dwc_otg`) | Pi 4: a USB 3 chip on PCIe. CM4: the chip's own xHCI, with `otg_mode=1` | two xHCI controllers in the RP1 chip |
| **Ethernet** | a USB device: **shares the one USB bus with the DAC** | its own controller (GENET), gigabit | its own controller in RP1, gigabit |
| **Interrupts while a USB DAC plays** | 17,000 to 18,000 a second measured; 8,000 is the floor whatever you do | tens to a few thousand: the driver decides | the same kind of controller; not measured by us |
| **Choose the core for USB interrupts** | no, not with the stock kernel | CM4: yes. Pi 4B: no, its PCIe interrupts have no affinity | yes |
| **Fewer network interrupts (coalescing)** | no setting | yes, up to hundreds of ms | yes, up to 204 µs |
| **I2S** | one port, a fractional clock divider | the same kind of port | a new block with its own audio PLL |
| **Tried by us** | to 192 kHz, no underrun | CM4: 705.6 kHz over USB and 768 kHz over I2S, no underrun. **Start here**: 226 interrupts a second against 18,428 | not built by us |

*xHCI* is the modern USB controller type: it takes a long list of packets and works through it alone. The Pi 3's controller needs
the processor for every packet, every 125 µs. No setting removes that. On our CM3+ it still played 192 kHz with no lost
packet, once the kernel was tuned (below).

Sources: [USB on the Pi](https://www.raspberrypi.com/documentation/computers/raspberry-pi.html),
[RP1](https://www.raspberrypi.com/documentation/computers/io-controllers.html),
[Pi 3B+, "300Mbps" over USB 2.0](https://www.raspberrypi.com/products/raspberry-pi-3-model-b-plus/), the drivers in
[Raspberry Pi's kernel](https://github.com/raspberrypi/linux) (`bcmgenet.c`, `macb_main.c`, `pcie-brcmstb.c`, `rp1.c`), and our own reads
of a CM3+ and two CM4 boards.

**Also get:** the official power supply, a wired network port, and for a Pi 5 a cooler. Plug the DAC straight into the Pi, not
through a hub.

## Grade 1: Raspberry Pi OS Lite and ALSA

`Status: written from documentation, not yet tried`

**1. Install.** With [Raspberry Pi Imager](https://www.raspberrypi.com/software/) write *Raspberry Pi OS Lite (64-bit)*. In its settings
give a host name (`target`), a user and SSH. Boot with Ethernet connected, then:

```sh
ssh you@target.local
sudo apt update && sudo apt full-upgrade -y
sudo apt install -y alsa-utils ethtool
```

**2. Find the DAC.** `aplay -l` lists cards. Use the name, not the number (numbers can change): a line `card 1: DAC [...]` gives
`hw:CARD=DAC,DEV=0`. `cat /proc/asound/DAC/stream0` lists the formats and rates a USB DAC takes.

**3. Turn the Pi's own audio off**, so that the DAC is the only card. In `/boot/firmware/config.txt`:

```ini
dtparam=audio=off
dtoverlay=vc4-kms-v3d,noaudio
```

(Change the existing `vc4-kms-v3d` line; do not add a second one.) For an I2S board, add its overlay: [i2s-output.md](i2s-output.md).

**4. Choose how music arrives.** Each can play at full level. Before the first track, amplifier off or headphones unplugged:
[before the first sound](README.md#before-the-first-sound).

*A. MPD*, controlled from a phone or by the player: `sudo apt install -y mpd mpc`, then in `/etc/mpd.conf` (change its `bind_to_address` line, keep `user "mpd"`):

```
bind_to_address "any"
audio_output {
    type            "alsa"
    name            "DAC"
    device          "hw:CARD=DAC,DEV=0"
    auto_resample   "no"
    auto_format     "no"
    auto_channels   "no"
    mixer_type      "none"
    buffer_time     "500000"
    period_time     "100000"
}
```

`sudo systemctl restart mpd`. This MPD has no password: keep it on your home network. Settings:
[MPD's ALSA plugin](https://mpd.readthedocs.io/en/stable/plugins.html#alsa-plugin).

*B. UPnP*, for apps that look for a "renderer": [as-target.md](../protocol/upnp/as-target.md).

*C. ZeeFlow*, when a host does the DSP. Build [our receiver](receiver/README.md) on the Pi and start it, with your DAC's name from step 2 (`<this repository>` is
the address you cloned this guide from):

```sh
sudo apt install -y git g++ libasound2-dev
git clone <this repository> ~/zeeflow
~/zeeflow/target/receiver/build.sh                    # its last line must say "ALSA output: yes"
~/zeeflow/target/receiver/build/native/zeeflow-receiver --audible --alsa hw:CARD=DAC,DEV=0
```

`--audible` is your word that you know it plays at full level; without it the receiver refuses to start. It answers `listening on TCP 18900` and waits for the host.
Ctrl-C ends it. To have it start with the Pi: [the service](receiver/README.md#start-it-at-boot).

*D. Preloaded*, the plainest test there is. On your PC, for a 24-bit track and a DAC that wants 32-bit words:

```sh
ffmpeg -i track.flac -c:a pcm_s32le now.wav
scp now.wav you@target.local:/dev/shm/now.wav
ssh you@target.local 'setsid nohup aplay -D hw:CARD=DAC,DEV=0 --disable-resample \
  --buffer-time=500000 --period-time=100000 /dev/shm/now.wav >/dev/shm/log 2>&1 </dev/null &'
```

`/dev/shm` is RAM. Once `aplay` runs you can pull the network cable and the track plays to its end. `free -m` shows what fits. A WAV
file ends at 4 GB; beyond that use raw samples (`-f s32le`, and `aplay -t raw -f S32_LE -r RATE -c 2`).

**5. Check** that nothing converts the sound: [usb-output.md](usb-output.md#check-that-it-is-bit-perfect).

## Grade 2: the same system, tuned

`Status: written from documentation, not yet tried. The values in steps 3 and 4 are the ones we measured on our own grade 3 image.`

Do one step at a time and measure before and after (below). Undo what brings nothing.

**1. Radios off**, in `/boot/firmware/config.txt` (you must be on Ethernet):

```ini
dtoverlay=disable-wifi
dtoverlay=disable-bt
```

**2. Nothing on a schedule.** Look first, then switch off what a target does not need:

```sh
systemctl list-timers --all; systemctl list-units --type=service --state=running
sudo systemctl disable --now apt-daily.timer apt-daily-upgrade.timer man-db.timer
```

Leave the network, SSH and time services alone. Update by hand once a month.

**3. Give audio a core of its own.** Save a copy of `/boot/firmware/cmdline.txt`, then add to the end of its **one** line:

```
irqaffinity=0 isolcpus=domain,3
```

Interrupts default to core 0, and the scheduler puts nothing on core 3 by itself. Then place the receiver there:
`sudo systemctl edit mpd` (or `zeeflow-receiver`, [the receiver's service](receiver/README.md#start-it-at-boot)):

```ini
[Service]
CPUAffinity=3
```

On a Pi 3 the USB interrupt still moves from core to core, so this gains little there. What the words mean:
[isolation and interrupts](../docs/kernel/isolation-and-interrupts.md).

**4. Fewer network interrupts** (Pi 4, CM4). By default the driver interrupts for nearly every packet. This waits up to 3 ms or 128 packets:

```sh
sudo ethtool -C eth0 adaptive-rx off rx-usecs 3000 rx-frames 128
ethtool -c eth0        # rx-usecs reads 3006: the hardware counts in steps of 8.192 µs
```

It is forgotten at a reboot; put the first line in a small systemd service. On a Pi 5 the most is `rx-usecs 204`. The added 3 ms does
not matter with a buffer of 300 ms.

**5. Read-only card.** `sudo raspi-config`, *Performance Options*, *Overlay File System*: all writes then go to RAM and vanish at a
reboot, and pulling the plug is harmless. Do it last, and switch it off before every update.

**6. A different kernel?** `sudo apt install linux-image-rpi-v8-rt` is Raspberry Pi's real-time kernel. It shortens the *worst* delay. With a
0.5 s buffer you should not need it: [realtime.md](../docs/kernel/realtime.md).

### Measure

Save as `irqrate`, run `sh irqrate 10` while music plays. It prints interrupts per second for each core and source:

```sh
#!/bin/sh
s=${1:-10}; a=$(mktemp); b=$(mktemp)
cat /proc/interrupts > "$a"; sleep "$s"; cat /proc/interrupts > "$b"
awk -v s="$s" 'FNR==1 {file++; n=NF; next}
  {sum=0; line=""
   for (i=2; i<=n+1 && $i ~ /^[0-9]+$/; i++)
     if (file==1) old[$1,i]=$i
     else {d=($i-old[$1,i])/s; tot[i]+=d; sum+=d; line=line sprintf("%10.1f", d)}
   if (file==2 && sum>0.05) print line "  " $1 " " $NF}
  END {line=""; for (i=2; i<=n+1; i++) line=line sprintf("%10.1f", tot[i]); print line "  TOTAL"}' "$a" "$b"
rm -f "$a" "$b"
```

More ways to look: [measure.md](../docs/measure.md), [verify.md](../docs/kernel/verify.md).

## Grade 3: the clean RAM image

`Status: built and measured by us (CM4 and CM3+; not on a Pi 5). The code here is a cleaned copy, not yet started on a board.`

A kernel you built, a RAM system with a handful of programs, a rescue system without audio, and updates over the network with a safe way
back. The card is read once at power-on; only an update touches it again. What is in it: [raspberry-pi-ram-image.md](raspberry-pi-ram-image.md). The code:
[`target/kernel`](kernel/README.md), [`target/image`](image/README.md).

To make this image a UPnP renderer instead of a ZeeFlow receiver: [target/upnp-image](upnp-image/README.md).

## What goes wrong

| Symptom | Likely cause |
| --- | --- |
| Clicks on a Pi 3 when something else uses the network | DAC and Ethernet share one USB bus: slow the sender down (we use 8 MB/s), use nothing else on USB |
| `aplay`: *Sample format non available* | the DAC wants 32-bit words: convert the file, do not reach for `plughw` ([why](usb-output.md)) |
| `aplay`: *Device or resource busy* | another player holds the DAC: `sudo fuser -v /dev/snd/*` |
| USB ports dead on a CM4 | `otg_mode=1` missing under `[cm4]` in `config.txt` |
| Changes vanish at a reboot | the overlay file system is on |
| SSH gone after grade 2 | Wi-Fi was your only connection; edit `config.txt` on the card in a PC |

## Ask your LLM

> Read `target/raspberry-pi.md`. Here are `/proc/cpuinfo`, `aplay -l`, `/proc/asound/cards` and `ip addr` from my Pi. Give me grade 1 with
> MPD for this DAC, one command at a time, and tell me what each output should look like.

> Read "Grade 2" in `target/raspberry-pi.md`. Here is `irqrate 10` during playback, before any change. Which step will change most on this
> board? Apply one, let me measure again, and undo it if nothing improved.
