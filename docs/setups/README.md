# The setups

Every setup is the same chain, `PLAYER -> HOST -> TARGET -> DAC`, cut in different places. Find your row, then follow the links from left to right.
Not sure that it will work for you? [Try it all on one PC, without a DAC](try-on-one-pc.md) first.

## 1. Which cut?

| Setup | Boxes | Must be clean | Take it when | Page |
| --- | --- | --- | --- | --- |
| **A. Three boxes** | player / host / target | target, and the host reasonably | you have a server or NAS, a PC to spare and a small board; heavy DSP | this page, "Three boxes" |
| **B. Player + host, target apart** | PC / target | target | one PC that is fast enough for the DSP, and may be busy | [player and host in one box](player-host-one-box.md) |
| **C. Player, host + target** | anything / clean box at the DAC | the whole clean box | a silent small PC beside the DAC; or light DSP on a small board | [host and target in one box](host-target-one-box.md) |
| **D. All in one** | one | as far as possible | you are starting, or want one box | [all in one](all-in-one.md) |
| **E. Preloaded target** | A or B, and the target holds the whole finished track in RAM | target only | the host is busy, far away, on Wi-Fi, or should be off during the music | [RAM preload](../concepts/ram-preload.md) |
| **F. No host** | UPnP app / target | target | no DSP wanted, or the DAC does it | [UPnP target](../../protocol/upnp/as-target.md) |
| **G. Phone app, with DSP** | UPnP app / host / target | as A | you like your app and want our DSP | [UPnP into the host](../../protocol/upnp/as-host-input.md) |

E is not a separate cut: it is a way to run A or B. It is what allows a busy host.

## 2. Which machine for which part?

| | As player | As host | As target |
| --- | --- | --- | --- |
| **Windows PC** | [yes](../../player/windows.md) | [yes, with a deep buffer or preload; or a Linux VM on it](../../host/windows.md) | [possible, exclusive mode](../../target/other-boards.md) |
| **Mac** | [yes](../../player/macos.md) | [yes, same advice](../../host/macos.md) | [possible](../../target/other-boards.md) |
| **Linux PC** | [yes](../../player/linux-and-containers.md) | [yes; cores and interrupts can be set by hand](../../host/bare-metal.md) | [yes](../../target/x86.md) |
| **NAS or server with containers** | [yes; it is always on and has the files](../../player/linux-and-containers.md) | [as a VM](../../host/clean-vm.md) | no, it is not beside the DAC |
| **Virtual machine** | yes | [yes, with its own cores](../../host/clean-vm.md) | no |
| **Raspberry Pi 5, RK3588 board** | yes | [light to medium DSP](../../host/arm.md) | [yes](../../target/raspberry-pi.md) |
| **Raspberry Pi 4 or CM4** | yes | no DSP, or light | [yes, what we use most](../../target/raspberry-pi.md) |
| **Raspberry Pi 3 or CM3** | light use | no | [yes, up to 192 kHz in our use; its USB controller makes 17,000 to 18,000 interrupts a second](../../target/raspberry-pi.md) |
| **Old thin client or fanless x86** | yes | light DSP | [yes; up to 32 GB of RAM, so it holds the most for preload](../../target/x86.md) |

How much computer the DSP needs is in [sizing](../../host/sizing.md); it is the one question that decides the host.

## 3. Which link?

| Between | Take | Instead |
| --- | --- | --- |
| player and host | the player tells the host what to play, the host fetches the file over HTTP: [control interface](../../player/control-api.md) | [UPnP](../../protocol/upnp/as-host-input.md), or a local file |
| host and target | [ZeeFlow](../../protocol/README.md) over a cable | [UPnP](../../protocol/upnp/README.md) when there is no DSP; the [comparison](../../protocol/comparison.md) has the others |
| host and target in one box | a buffer in memory | ZeeFlow over loopback, with nothing new to write |
| target and DAC | [USB](../../target/usb-output.md) | [I2S](../../target/i2s-output.md), or S/PDIF up to 192 kHz |

## 4. What each step changes

Go down this list only as far as you like. Each step works by itself, and the music plays after every one.

| Step | You do | What changes, measurably |
| --- | --- | --- |
| 1 | any player, any PC, exclusive or bit-perfect output | the DAC gets the right samples |
| 2 | add DSP in the host | upsampling and noise shaping are done by your filters, not the DAC's |
| 3 | move the DAC to a small target | the PC's load, fans and supply leave the DAC's side |
| 4 | deepen the target's buffer, or preload | stalls of the PC and network no longer matter |
| 5 | tune the target: isolated core, tickless kernel | fewer interrupts and more even wake-ups |
| 6 | RAM-only images, own kernel, timed release | a handful of programs; about 230 interrupts a second on the whole board on a CM4 |

Steps 1 to 4 decide whether the music plays right and without gaps. Steps 5 and 6 lower the number of events in the machine beside the DAC. That effect is measured in the machine; at the DAC's output it is not measured yet ([what matters](../concepts/what-matters.md)).

## Three boxes

`Status: built and measured by us`, with a Linux VM as host and Raspberry Pi compute modules as targets.

| Order | Do | Check before going on |
| --- | --- | --- |
| 1 | [Target](../../target/README.md): an ordinary Linux with [our ZeeFlow receiver](../../target/receiver/README.md) and its ALSA output | the [reference sender](../../protocol/reference/) plays a test file on it |
| 2 | [Host](../../host/README.md): the DSP program on any Linux, sending to the target | an album plays through the DSP without an underrun |
| 3 | [Player](../../player/README.md) on the box that is always on | play, pause, next and volume from a phone |
| 4 | Make the target clean, then the host | [measure](../measure.md) before and after each change |

Network: a wired switch, ordinary 1500-byte packets, fixed addresses or DHCP reservations. No special cable or switch is needed for the bits to arrive: TCP repairs what is lost.

## Ask your LLM

- "I have these computers: (list, with CPU, RAM and operating system) and this DAC: (model). Read `docs/setups/README.md` and `docs/concepts/premise.md`. Which setup should I build first, and what would the next step be?"
- "Read the page of setup (letter). Make a plan of small steps, each with a check, and start with the first."
