# Other boards, small chips, and ordinary PCs as targets

What to look for when the target is neither a [Raspberry Pi](raspberry-pi.md) nor an [x86 machine](x86.md). A target's work is tiny: 768 kHz stereo is 6 MB/s. So
speed hardly counts. Drivers and clocks do.

`Status: written from documentation, not yet tried`, all of this page. We have built targets only on Raspberry Pi hardware.

## What to look for in a board

| Question | Look for | Why |
| --- | --- | --- |
| Does it run a **mainline** kernel (from kernel.org), or Debian or [Armbian](https://www.armbian.com/) with one? | yes | you can update and tune it. A vendor's old kernel ties you to its bugs |
| Are **USB and Ethernet separate** hardware? | Ethernet from the chip itself or by PCIe, USB from the chip | on boards where the network hangs on USB, music comes in and goes out over the same bus |
| Which USB controller? | xHCI (often "DWC3") or EHCI | they work through a list alone. A "DWC2" as in the Pi 3 needs the processor for every packet: about 18,000 interrupts a second in our measurement |
| For I2S: can the **sound clock come from outside**? | the board can be I2S *slave*, or takes a master clock pin | then two oscillators (one per rate family) or the DAC set the pace |
| For I2S: how fast is the **driver**? | your highest rate | see the table; often far below what the pins could do |
| RAM | 2 GB; 8 GB for [preload](../docs/concepts/ram-preload.md) | |
| Several cores | 2 or more | one for the output alone |

**With a USB DAC, any board that passes the first three rows will do.** The DAC has the clock. Only I2S makes the choice hard.

## Families

The I2S column is the limit written in the mainline driver (checked in the current source). The hardware may do more after a change to that driver, or less in practice.

| Chip | Boards, for example | Ethernet and USB | I2S driver, up to | Remarks |
| --- | --- | --- | --- | --- |
| Rockchip RK3566/RK3568 | Radxa ROCK 3, Quartz64 | own gigabit, xHCI | 192 kHz | with the limit lifted, [one developer](https://lists.infradead.org/pipermail/linux-arm-kernel/2023-September/864095.html) found 384 kHz without errors in a loop test and **768 kHz broken** |
| Rockchip RK3588 | ROCK 5, Orange Pi 5 | own gigabit, or 2.5 Gbit by PCIe; xHCI | 192 kHz | four A76 cores: can be host too ([ARM hosts](../host/arm.md)). [Well supported in mainline](https://www.collabora.com/news-and-blog/blog/2026/03/02/running-mainline-linux-u-boot-and-mesa-on-rockchip-a-year-in-review/) |
| Allwinner H3, H5, H6, H616 | NanoPi, Orange Pi | own, EHCI; check for 100 Mbit | 192 kHz | small, cheap, enough for USB |
| NXP i.MX 8M | modules, evaluation boards | own gigabit, xHCI | no limit at audio rates | made for audio: two audio PLLs, DSD. Yet a user found [no data at 768 kHz/32 bit](https://community.nxp.com/t5/i-MX-Processors/imx8mmini-sai1-max-sample-rates/m-p/2394875) on the Mini |
| Amlogic G12, SM1 | ODROID-N2, -C4 | own gigabit, xHCI | 768 kHz | the driver allows it; try before you rely on it |
| TI AM335x | BeagleBone Black | own 100 Mbit; its own USB type (MUSB) | 192 kHz | takes external master clocks. The hobby driver [Botic](https://github.com/coroner21/linux-am33xbot) adds 384 kHz and DSD256; its users say 768 is too much. Only 512 MB RAM |
| StarFive JH7110 (RISC-V) | VisionFive 2 | own gigabit; USB through a PCIe chip (xHCI) | 192 kHz | works; its kernel support is young |

100 Mbit Ethernet is enough for one 768k/32 stream (49 Mbit/s), but makes preloading slow: 157 s for a 5 minute track.

**Steps** are those of the Pi: a minimal Debian or Armbian without desktop, [ALSA](usb-output.md#set-up-alsa), then `irqaffinity=0 isolcpus=domain,3` in the boot line (Armbian: `extraargs=` in
`/boot/armbianEnv.txt`), then a [small kernel](../docs/kernel/build-arm.md) if you like. For I2S you need a *device tree overlay*, a small text that tells the kernel what is
wired where. If the board's community has none for your DAC, expect an evening's work.

**Check:** `/proc/interrupts` shows `xhci-hcd` or `ehci_hcd`; `iperf3` reaches the network's speed; an album plays without underruns while you copy a file over SSH.

## Microcontrollers

A microcontroller runs one program and no operating system. Nothing else competes for its time. As a target it has two limits, memory and the USB host side.

| | |
| --- | --- |
| **Memory** | a Teensy 4.1 can take [16 MB extra](https://www.pjrc.com/store/psram.html): 2.7 s at 768k/32, 95 s at CD quality. Enough for a buffer, not for preload |
| **USB DACs** | the chip must be the USB *host* at 480 Mbit/s with isochronous transfers and feedback. Few libraries do this; plan to write it |
| **I2S** | the natural output. Use external oscillators; the clocks made inside are fractions of another clock |
| **Network** | needs a real Ethernet port. ESP32 over Wi-Fi is fine for CD quality ([squeezelite-esp32](https://github.com/sle118/squeezelite-esp32) is a finished project), not for 768 kHz |

ZeeFlow suits them: four fixed messages over one TCP connection, and the receiver asks for what it can store. One request in v1 is 100 to 300 ms, which at 768 kHz is 0.6 to 1.8 MB: outside
RAM is needed at high rates.

## XMOS and FPGAs

**XMOS** chips are found in many USB DACs and converters, as the USB *receiver*. They take audio from a computer, ask for the right amount by their own clock, and
hand it on as I2S. [XMOS's reference software](https://github.com/xmos/sw_usb_audio) is public. So an XMOS board is not a target: it belongs behind one. `target -> USB -> XMOS board -> I2S -> DAC` is the
usual way to I2S from any computer.

**An FPGA** is a chip whose circuits you define. It can receive network packets, keep them in RAM and clock them out with an accuracy no processor reaches, from a good oscillator beside it.
It is also a large project, even with an LLM: TCP alone is one. A smaller first step: let a small Linux board receive, and let the FPGA be only the last buffer with the clock.

## A Windows PC or a Mac as target

It works, with software you already have. Such a machine runs hundreds of processes, updates and notifications. A deep buffer keeps their delays away from the samples.

| System | Way past the mixer | Ready-made |
| --- | --- | --- |
| **Windows** | **WASAPI exclusive**: [one program owns the DAC](https://learn.microsoft.com/en-us/windows/win32/coreaudio/exclusive-mode-streams), at the track's rate. Windows' own [USB Audio 2 driver](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/usb-2-0-audio-drivers) (since 10, 1703) is enough for most DACs | MPD: `type "wasapi"`, `exclusive "yes"`; mpv |
| | **ASIO**: the DAC maker's own driver and interface. Take it when the exclusive mode refuses your rate or DSD. Microsoft is [writing one for all USB DACs](https://github.com/microsoft/low-latency-audio), not released when we looked | foobar2000 with its ASIO component |
| **macOS** | **Hog mode**: [`kAudioDevicePropertyHogMode`](https://developer.apple.com/documentation/coreaudio/kaudiodevicepropertyhogmode), one program owns the DAC | MPD: `type "osx"`, `hog_device "yes"`; mpv `--ao=coreaudio_exclusive` |
| | **Integer mode**: the program picks a physical format marked [non-mixable](https://developer.apple.com/documentation/coreaudiotypes/kaudioformatflagisnonmixable), so samples are not turned into floating point and back. Not every driver offers one. 24-bit samples survive the usual 32-bit floating point too | some players |

**Take it when** the PC is silent, stands near the DAC anyway, and buffers a second or more, or the [whole track](../docs/setups/all-in-one.md). **Not when** you hear hum or
buzz ([electrical side](../docs/setups/host-target-one-box.md#the-electrical-side)), it is used for games or work during music, or it restarts by itself. Then use a 30-dollar board as target: it takes the PC's supply, ground and restarts away from the DAC, which tuning does not.

**Check:** the DAC's display shows the track's rate and changes with it. Other sounds are silent while music plays.

## What goes wrong

| You see | Likely reason |
| --- | --- |
| `Invalid argument` above 192 kHz on I2S | the driver's limit (table above) |
| 44.1 kHz plays slightly fast or slow on I2S | the chip cannot divide its clock to that rate. Use an external clock |
| Clicks during network traffic | USB and Ethernet share a bus, or one core serves both |
| Windows or Mac: rate on the DAC never changes | shared mode. Turn exclusive or hog mode on |

## Ask your LLM

- "I have a (board). Read `target/other-boards.md`. Find in the mainline kernel source which drivers it uses for Ethernet, USB and I2S, and tell me whether it suits a USB DAC at 768 kHz."
- "Read `target/raspberry-pi.md`. Translate grades 1 and 2 for (board) with Armbian."
- "Read `protocol/zeeflow-v1.md`. Plan a receiver for a Teensy 4.1 with Ethernet, 16 MB PSRAM and I2S at 192 kHz: memory layout, request size, what happens when the network stalls."
