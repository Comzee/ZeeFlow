# The USB host of the Pi 3 class (`dwc_otg`) and isochronous audio

**Summary.** The Raspberry Pi 3, 3B+ and Compute Module 3 (BCM2837) use the Synopsys DWC OTG core 2.80a. While a high-speed USB DAC plays, this controller needs the
processor once every 125 µs microframe, whatever the driver above it does: 8,000 to 17,000 interrupts a second, against a few hundred on boards with an xHCI host. Packets served late
slip or are lost with little or no trace. A driver that sends long isochronous transfers works here, but must respect the traps in section 4.

**Basis.** Read from the Raspberry Pi kernel `rpi-6.12.y` (6.12.119, arm64); file names below are in `drivers/usb/host/`. Read on a board built around an Allo USBridge and a UAC2 interface with a
data packet every microframe and feedback every 1 ms. Figures marked *measured* come from that board; the rest follow from the source and are estimates.

## 1. Why 8,000 interrupts a second is the floor

1. **The start-of-frame interrupt is never masked** while the driver's state machine runs. A comment in the interrupt handler of `dwc_otg_fiq_fsm.c` calls masking it "death" for the scheduling. On 32-bit kernels this
   work runs in the ARM fast interrupt (FIQ); on arm64 it is an ordinary interrupt, shown as `dwc_otg_sim-fiq`.
2. **Each isochronous packet ends with its own interrupt,** because in buffer-DMA mode a channel is programmed for one microframe at a time. A long transfer saves completions, not these.

A stream with a packet every microframe and feedback every eighth raises 17,000 events a second: 8,000 frame starts, 8,000 packet ends, 1,000 feedback packets. One entry of the handler can serve several, so the count of
entries lies between about 8,000 and 17,000 and depends on the packet size, thus on the sample rate. *Measured:* 17,309 interrupts a second on the whole board with a driver using 100 ms transfers.

With the ordinary `snd-usb-audio` driver there are 1,000 to 3,000 more, since its feedback transfers hold one packet each and the fast path refuses transfers of fewer than two.

## 2. Ways around it, examined

| Route | Possible? | Gain |
| --- | --- | --- |
| Mask the start-of-frame interrupt during long transfers | with a patch of 100 to 200 lines, and only if feedback is not polled all the time | down to about 8,500 to 11,000 in all; a channel left asleep stalls without an error |
| Descriptor DMA | no: both `dwc_otg` and `dwc2` need core 2.90a or later | none |
| Several microframes per channel programming | no: a periodic channel holds one microframe | none |
| Serve everything from the start of frame, with two channels taking turns | in principle, a large change | the same 8,000 |
| A 32-bit kernel with the real FIQ | yes | the count in `/proc/interrupts` falls to hundreds, but the processor is interrupted as often |
| The mainline driver `dwc2` | runs | none; every event is an ordinary interrupt |

**Advice:** if a low interrupt count is the aim, choose a board with an xHCI host. On this one, send long transfers for their other benefit, a deep buffer close to the DAC.

## 3. What happens when service is late

- **Between two transfers:** the next one starts in the microframe after the handler ran. Every microframe of delay is one without a packet, with no error reported. Keep at least two transfers queued.
- **Between two packets:** a late re-arm sends the packet one microframe later, also unreported.
- **At the very end of a microframe** the re-arm can hit the frame's turn. The packet is then lost and its status reads `-ECOMM`. *Measured* at 192 kHz: in 15 of 15 such losses the previous interrupt had been
  served 110 to 124 µs late.
- **What delayed it, measured:** the kernel's page allocator, freeing pages in batches with interrupts off. Setting `vm.percpu_pagelist_high_fraction=1000` removed the late services.

A slip delays everything after it by 125 µs and takes one packet's worth out of the DAC's buffer. The usual XMOS-based interface does not notice: its feedback measures its clock, not its fill, and when the buffer runs empty it
plays zeros until refilled (R-xmos-ep0, R-xmos-epbuffer, R-xmos-decouple).

**Counting slips.** Lost packets can be read from each packet's status. Silent slips cannot be seen above the host driver: `urb->start_frame` is never written, and the frame number it offers counts whole milliseconds.
A driver can sample the hardware's microframe counter (`HFNUM`) together with the audio channel's DMA address and compare how far both moved.

## 4. For a driver author: what holds and what does not

| Assumption | On `dwc_otg` |
| --- | --- |
| One coherent buffer, packets at offsets inside it | holds, **except for the first packet**, which is sent from the transfer's base address whatever its offset says. Give every transfer its own base with the first packet at offset 0 |
| Any packet size | every packet must start on a multiple of 4 bytes and a transfer must have at least 2 packets; one that does not sends the whole transfer down a slow path. Packed 24-bit samples break this |
| `usb_kill_urb` in mid-transfer | **does not hold.** It can return while a packet is still being read, and a feedback channel asleep between packets is never freed. Stop by submitting nothing new and waiting for the queue to end |
| Several transfers queued per endpoint | holds |
| Long feedback transfers, read while in flight | holds; values appear about 1 ms after the device sent them |
| Submitting costs nothing | each submit allocates about 13 KB for 800 packets |

## 5. Network and audio on one bus

On these boards the Ethernet port is itself a USB device, or an adapter on the same bus.

- With an AX88179 adapter the network driver keeps three receive transfers of about 24 KB and has no receive offload, so the many TCP acknowledgements each cost two interrupts: about 300 a second at 44.1 kHz stereo and 1,300 at 192 kHz.
- The path drains at most about 300 Mbit/s (Raspberry Pi's own figure for the 3B+, R-pi-3bplus), shared with the audio.
- **Pace the sender well below that.** *Measured:* at 200 Mbit/s the adapter still dropped frames in the second to fourth transfer of a burst, and TCP repaired some of them only after 200 ms; the route then ran at 64 Mbit/s.
- USB serves periodic traffic first in each microframe; whether bulk traffic can still delay an audio packet inside the core was not settled.

## 6. What others have published

"8000 is one interrupt per microframe", and without the fast interrupt it cost about 20 % of an idle first-generation Pi (R-popcornmix-2012). With it, about 320 ordinary and 25,000 fast interrupts a second (R-pi-193). On
64-bit kernels the fast path "has no real beneficial effect" (R-pi-7119). No published measurement of long high-speed isochronous transfers on this core was found.
