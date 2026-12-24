# Hardware

**Summary.** Three pages on the parts between the network and the DAC: a survey of devices that reach the DAC without USB, a build of one of them, and
a close reading of the USB controller of the older Raspberry Pi boards, which interrupts the processor at least 8,000 times a second while music plays.

| Page | What is in it |
| --- | --- |
| [network-to-i2s-survey.md](network-to-i2s-survey.md) | Devices from Ethernet to I2S with no USB inside: which ones really are, highest rates, clocks, prices |
| [fifopi-receiver-build.md](fifopi-receiver-build.md) | Parts, assembly and settings for a Raspberry Pi with a FifoPi reclocker and I2S over HDMI (not yet tried) |
| [usb-host-dwc-otg.md](usb-host-dwc-otg.md) | The `dwc_otg` USB host of the Pi 3 and CM3 class: interrupt floor, late packets, traps for a driver author |

If you are choosing a board: one with an xHCI USB host (Pi 4, CM4, Pi 5 class) can play long transfers with a few hundred interrupts a second; the older ones cannot.
Sources with an `R-` key are in the [engineering sources](../engineering/sources.md).
