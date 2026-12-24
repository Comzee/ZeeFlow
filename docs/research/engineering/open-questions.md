# Open questions

**Summary.** The questions each engineering page left open, by subject. Most can only be answered by measuring a finished system, not by reading. "We", "our engine" and "our DAC" mean the chain this library was written for: an upsampler in a virtual machine, a Raspberry Pi receiver, and a ladder DAC without oversampling at 705.6 or 768 kHz.
"The reference" is a program whose output one wants to match bit for bit. What no source answered, and which sources were not read, is in [reconciliation-and-gaps.md](reconciliation-and-gaps.md). Letters: [how claims are graded](../README.md#how-claims-are-graded).

## Windowed sinc

Page: [windowed-sinc.md](windowed-sinc.md)

- There is no controlled study that isolates pre-ringing at ≥ 20 kHz cutoff (with music, at a
  fixed passband) from all other factors. The read sources all call it unresolved
  [A1-melchior2019; A1-dunn1998].
- What Jackson et al. (2014) found exactly, and with which filters, has not been verified here.
- Whether the in-band group-delay dispersion of a minimum-phase 44.1k filter (≈ 0.7 ms
  between 1 and 20 kHz, computed on that page) is audible: of the paper by Preis and Bloom only the abstract was read: at 15 kHz, up to four pairs of 7th-order elliptic filters had no audible effect.

## Very long filters

Page: [very-long-filters.md](very-long-filters.md)

- How a 1M-tap filter's 9 Hz transition (22.04–22.05k) differs audibly from a 2 kHz one, given
  that most 44.1k masters already went through an ADC/SRC filter with its own transition below
  22.05k. Content in that band is usually low. No source was found that measures this.
- The exact Herrmann/Bellanger behaviour at δ ≈ 1e-10 (outside their fitted range) and whether
  Remez in double converges for 5k-tap, 200 dB designs (Filip suggests yes, with good initialisation).
- Whether FFT (overlap-save) convolution of a 1M-tap filter keeps −200 dB in double: FFT round-off
  grows with ≈ u·log2(n_fft)·‖h‖. The figures for shorter filters are in [fft-convolution.md](fft-convolution.md).
- Whether glibc's move to CORE-MATH sin/cos lands and in which release. Until then, any coefficient
  generator that calls libm sin at run time is version-sensitive at the last bit.

## Polyphase and multistage

Page: [polyphase-and-multistage.md](polyphase-and-multistage.md)

- Does symmetric-coefficient pre-adding help a polyphase SIMD kernel on Alder Lake (no AVX-512 on 12900K)? Phase k and phase L−1−k are time-reverses of each other, so the pair can share loads. This was not measured here.

## FFT convolution

Page: [fft-convolution.md](fft-convolution.md)

- Do Ooura's pthread paths (`USE_CDFT_PTHREADS`) give bit-identical results to the single-threaded path? They appear to split the recursion without reordering the arithmetic (inference). Not tested.
- PFFFT is single-precision only (table on that page). Some forks add double; not verified.

## Apodizing, polynomials, DACs without oversampling

Page: [apodizing-polynomial-and-nos.md](apodizing-polynomial-and-nos.md)

- The full text of Craven 2004 (the apodizer definition, the target attenuation at fs0/2, the §3.6 minimum-phase method) was not read directly when this page was written; the figures on it come from the patent and a review. Both Craven papers were read later: see [apodizing](../dsp/04-phase-time-domain-apodizing/apodizing.md).
- Does the reference offer apodizing modes at 44.1k with a passband corner below 20 kHz? If so, what corner and depth at 22.05 kHz?
- Which analogue filter (order and corner) does the DAC board actually have after the R-2R? The image levels in the table there depend on it. Does the I2S path deliver 705.6k to the R-2R unchanged (true NOS), or does the DAC board add its own filter or ZOH multiplicity?

## Dither

Page: [dither.md](dither.md)

- The actual analogue noise floor and linearity of *our* NOS R-2R DAC, measured. This decides whether anything
  below about 20 bits even reaches the output.
- Whether the USB interface and I2S carry 24 or 32 bits end to end. If 32, the question becomes whether to quantise
  to 24 bits at all or to a lower word length matched to the ladder (an R-2R ladder has a fixed number of real bits;
  the extra bits are ignored or truncated by the DAC or the receiver). A **second, undithered truncation downstream
  would undo our dither.** Check the receiver ALSA format and the DAC's bit width.

## Noise shaping

Page: [noise-shaping.md](noise-shaping.md)

- What NOS R-2R ladder resolution and linearity do we actually get, measured in-band, with flat TPDF versus N = 3,
  5 and 15 at 705.6k? Do higher orders measurably raise the in-band noise or IMD floor through ladder nonlinearity?
- Is the analogue output filter of the DAC adequate for 200-350 kHz noise at −60 dBFS (N = 15), and does the
  amplifier behave?
- If the target word length is set by the ladder (for example 18 or 20 real bits), the trade-off changes. For a W-bit
  target the total shaped noise is the 24-bit figure +6.02·(24 − W) dB. At W = 20 and N = 15 that is
  −35.5 dBFS total, with a peak bound of −20.6 dBFS. At W = 16 and N = 15 the peak bound is +3.5 dBFS: it cannot be
  stable without clipping. **Do not combine high N with a short word length.**
- Whether a mixed design (optimised zeros, low N, a pole pair to cap ‖NTF‖∞) beats the pure binomial for our DAC.
  That is an empirical question once the DAC is measured.

## Random numbers for dither

Page: [random-numbers-for-dither.md](random-numbers-for-dither.md)

- Seeding policy per track: fixed per-track seed (reproducible captures, identical noise on replay) or fresh entropy
  (no repeat)? Both are defensible; for testing, a fixed seed plus logging it is what matters.

## Gain laws

Page: [volume-and-gain.md](volume-and-gain.md)

- Will the engine's reference implementation be C with glibc, or an MPFR/CORE-MATH style
  correctly rounded build? The answer fixes which column of the table there the engine must reproduce.

## Volume steps

Page: [volume-and-gain.md](volume-and-gain.md)

- Does the USB interface on the receiver expose a UAC2 Feature Unit volume? If it does, is its
  internal coefficient fixed-point, with the coarse steps described on that page? The project should keep it at 0 dB
  (unity) and do all volume in the engine.
- What resolution does the user need? 0.5 dB steps for the UI, or 1/256 dB codes as the internal
  representation (recommended).

## Ramps

Page: [volume-and-gain.md](volume-and-gain.md)

- Zipper audibility thresholds (step size against carrier and level) were not found in a primary
  source.
- Ramp duration preference: 5–50 ms are common engineering values, but no standard was found.

## True peak

Page: [headroom-and-true-peak.md](headroom-and-true-peak.md)

- What true-peak distribution does your library have? This can be measured offline:
  run the engine's own upsampler with no clipping in double and log max |y| per track. It would
  set the limiter's real duty.
- Does the receiver's USB interface do any interpolation before the NOS DAC? If not, the engine's
  705.6k/768k samples are the final codes.

## Worst-case overshoot

Page: [headroom-and-true-peak.md](headroom-and-true-peak.md)

- What are the exact transition band and length of the engine's upsampler? With them,
  the bound for our filter can be computed directly.

## Limiters

Page: [limiting-and-chain-order.md](limiting-and-chain-order.md)

- What release law and hold suit audiophile playback, where the limiter should almost never act?
  The DPL-1 auto-hold on low-frequency gain reduction is a good model. A listening evaluation is
  outside this survey.
- Should the limiter be linked across channels (same gain both channels, as x42-dpl stereo does
  [C-x42-dpl])? Linking keeps the stereo image *(inference)*.

## Math library

Page: [math-library-reproducibility.md](math-library-reproducibility.md)

- Does our toolchain (Yocto for the receiver, the engine's image) ship glibc 2.43 with or without the bug 34183 fix?
- Does LLVM libc's static math build cleanly into our engine as a pinned CR libm? Its licence was not verified here.

## Clocking

Page: [clocking-models.md](clocking-models.md)

- Does the CM4/CM3+ receiver show any line at the packet rate, or at its harmonics, at the DAC analog output? Nothing
  in the literature answers this. It has to be measured on our rig.
- Which input should the servo use? The candidates are the ALSA buffer level (`snd_pcm_avail`/status), the UAC2
  feedback value (the DAC rate against the CM4's USB SOF clock), or a DLL on (local time, frames consumed). The
  feedback value is the most precise, but it measures DAC against the CM4 crystal, and the sender has a third
  crystal. A fill-level loop absorbs all three clocks. *Inference.*
- What pacing jitter does the KVM-guest sender actually produce (hypervisor timer, `SO_TXTIME`/ETF vs busy-poll), and
  does it matter electrically at the receiver? Unknown.
- Does lining the packet rate up with the receiver's USB microframe clock help, for example 8000 packets/s and
  96 frames per packet at 768k? This is an untested hypothesis.

## Network transport

Page: [network-transport.md](network-transport.md)

- Is our KVM guest's virtio-net, or a passed-through NIC, XDP- or zero-copy-capable, and is ETF/`SO_TXTIME` usable
  inside the guest? Not researched (only the generic mechanisms were covered).
- Will the bcmgenet larger-MTU series be merged, and do we want it? For low latency the analysis there favours MTU
  1500 anyway.
- What NACK→repair round trip R does our receiver kernel driver plus the RT sender actually achieve? The table there uses
  100–500 µs as assumptions.
- Does the CM4's BCM54210PE give PHY hardware timestamps in our kernel? It would let us measure arrival jitter
  precisely and timestamp feedback.
- On the CM3+, how much does sharing the single USB 2.0 port between the USB Ethernet chip and the UAC2 interface cost
  in latency jitter and microframe contention? Nothing found.

## Packet pacing

Page: [packet-pacing.md](packet-pacing.md)

1. Our own engine VM's wake-up tail with PREEMPT_RT, isolated pinned vCPUs on P-cores, SCHED_FIFO, invariant TSC
   exposed and haltpoll or `idle=poll`: the published range is 14 µs to 600 µs, so it must be measured (cyclictest
   and the actual pacing loop with `SO_TIMESTAMPING` software TX stamps) on our host.
2. How much the host path (vhost-net thread, bridge or macvtap, physical NIC queue and its coalescing) adds to
   the guest's departure jitter on our Proxmox host, and whether pinning and SCHED_FIFO for the vhost thread fixes
   the 200 to 400 µs outliers seen elsewhere.
3. Whether the generic CPUID 0x40000010 TSC-frequency series [E2-lwn1033783] is in our host and guest kernels (it
   decides whether the guest's TSC frequency is exact or reverse-computed from mul/shift).
4. Whether LaunchTime on a passed-through i210/i226 would change anything for us, given the published result that
   it did not improve end-to-end pacing [E2-kempf2025quicpacing], and that our receiver re-times everything to its
   DAC clock anyway.
5. Behaviour of TPAUSE under KVM in detail (whether `IA32_UMWAIT_CONTROL` is per-guest and whether long C0.2 waits
   trigger exits) was not researched; the measurement there only shows it works and is precise in C0.1.
6. Hybrid-CPU specifics: whether any P-core/E-core TSC or timer-interrupt asymmetry exists on the i9-12900K host.
   Not found in this search.

## Receiver kernel driver

Page: [receiver-kernel-driver.md](receiver-kernel-driver.md)

1. Is a kernel driver needed at all on the receiver? An RT thread on a UDP socket or `AF_PACKET` TPACKET_V2 ring
   on the CM4 is a measurable alternative; the deciding number is wake-up-to-ALSA-write latency and its tail on the
   CM4 (Pi 4B class RT kernels: max 50 to 124 µs under stress [E2-wang2020-pasj-rpi-rt] [E2-dewit2024-ospert]) versus
   the receiver buffer.
2. Merge status of GENET XDP (posted to v7 in April 2026; not in mainline `bcmgenet.c` on the access date per this
   check) and whether the Raspberry Pi downstream kernel carries it.
3. The CM3+ has no Ethernet on the module; the carrier's Ethernet is typically USB-attached (an assumption to check
   against our carrier), in which case Ethernet and the USB audio interface share the SoC's single USB 2.0 host,
   with direct effects on latency and isochronous bandwidth. Not researched here.
4. Whether `snd-usb-audio`'s reported delay and `htimestamp` for an asynchronous UAC2 device are precise enough to
   drive the feedback to the sender directly.
5. Whether our Yocto kernel recipe (`linux-raspberrypi`, not `linux-yocto`) enables `CONFIG_MODULE_SIG_ALL` and
   stages the signing key for `modules_sign`; and how A/B slot updates keep kernel and module `vermagic` matched.

## USB Audio Class 2

Page: [usb-audio-class-2.md](usb-audio-class-2.md)

- What `wMaxPacketSize`, feedback `bInterval`, feedback size (3 vs 4 bytes) and Ff resolution does our actual USB interface advertise at 705.6k/768k? Read `lsusb -v` and `/proc/asound/cardN/stream0` on the receiver; the "Feedback Format" line shows what Linux detected.
- Does our interface's buffer-centering servo (the "endpoint-specific" correction in USB 2.0 §5.12.4.2) react to start-up fill levels quickly or slowly? This sets how long the first seconds of a stream show Ff away from the true crystal ratio.
- Whether the interface advertises 1411.2k/1536k with a high-bandwidth endpoint, and whether the receiver's host controller schedules mult>1 isochronous OUT reliably (see [usb-host-dwc-otg.md](../hardware/usb-host-dwc-otg.md) for `dwc_otg`).
- XMOS's async table lists 44.1k as 5–6, not 4–7 or 5–7; whether that is a strict USB rule or an XMOS design choice for non-integer rates is not stated in what we read.

## ALSA

Page: [alsa-bit-perfect.md](alsa-bit-perfect.md)

- How large is the effective period/URB on our receiver at 705.6k/768k with lowlatency on? Read `hw_params`, and trace URB sizes (`stream0` packet size; or ftrace on `snd_complete_urb`).
- Whether `snd_pcm_status` `audio_tstamp` with link-time is implemented by snd-usb-audio (the timestamping doc names USB frame counters as a possible link-time source, but we did not find a USB implementation in what we read).
- Best start policy: explicit `snd_pcm_start()` after prefill (`start_threshold` > buffer) vs threshold start; and whether free-wheel (stop_threshold = boundary) is worth losing the low-latency path.

## Raspberry Pi and ladder DAC

Page: [raspberry-pi-and-nos-dac.md](raspberry-pi-and-nos-dac.md)

- Does the downstream `dwc_otg` FIQ path on CM3+ sustain a 705.6k/768k S32 stereo isochronous OUT stream plus a feedback IN endpoint plus USB-Ethernet bulk traffic without missed microframes? Raspberry Pi's own docs say 96/192 kHz "is not guaranteed". This must be measured (XRUN counters, `dmesg`, `Momentary freq` stability, USB analyser if available). Compare `dwc2` overlay.
- Does `dwc_otg` support high-bandwidth (mult>1) isochronous OUT at all? Not established from what we read (`fiq_fsm_mask` bit 2 is "multi-transfer isochronous", which reads as several packets per URB, not mult>1).
- Under PREEMPT_RT, how do the dwc_otg FIQ (which by design runs outside Linux's interrupt model and must share a core with its SGI) and core isolation interact? FIQ routing to one core means that core cannot be fully isolated (inference from the FIQ header).
- CM4 with `otg_mode=1` XHCI vs DWC2: which one handles isochronous better at 768k? We found no primary measurement.
- Confirm on CM3+ hardware that `autoboot.txt` + `tryboot_a_b` works with the bootcode.bin flow in the boot partition (RPi docs vs the OTA vendor's statement).
- PS Audio's published I2S-over-HDMI pinout document itself; the receiver's DAC documentation for which pin carries DSD flag and how DSD L/R map onto DATA/LRCK.

## Images and kernels

Page: [minimal-images.md](minimal-images.md)

1. **Does the CM3+ firmware support `autoboot.txt` and tryboot?** The firmware docs describe tryboot without a model list in the parts we read. Bootlin ties the EEPROM bootloader to the Pi 4 and later [H-bootlin-rauc-rpi5], and the CM3+ boots from `bootcode.bin` on its eMMC. Not verified. If tryboot is absent, the CM3+ needs U-Boot (or barebox) for A/B.
2. **Does an arm64 `raspberrypi3-64` image boot and run USB audio cleanly on a CM3+**, with the DWC2/dwc_otg USB host controller under PREEMPT_RT? The CM3+ has a single USB 2.0 port through DWC2. The Pi's DWC OTG driver is known for heavy interrupt load. Under RT it needs measuring with cyclictest plus USB audio running; we have no source for its behaviour.
3. **Do the RPi downstream `rpi-6.18.y` (and later) branches build cleanly with `CONFIG_PREEMPT_RT=y`** on arm64, including the vc4, mailbox and USB drivers? This must be tested on our own build. No source in this survey reports results.
4. **When will RAUC merge a native Raspberry Pi firmware backend**, and will it fix `root=` taking precedence over `get-current` [H-bootlin-rauc-rpi5]?
5. **How much boot time does U-Boot add on CM4 and CM3+** compared with direct firmware boot? Unmeasured; also `BOOT_DELAY` defaults to 1 s in meta-raspberrypi [H-rpi-extra].
6. **What does Proxmox's machine model and firmware cost in engine-guest boot time** compared with `microvm` plus PVH direct boot? Unmeasured here.

## Measurement

Page: [measurement-method.md](measurement-method.md)

1. **The AES17-2020 text.** Exact low-pass filter definition, the dynamic-range clause and any changes from 1998 were not obtained (paywalled). Clauses here are via Dunn's AN-5 (AES17-1998) and a vendor example.
2. **The Benjamin and Gannon preprint** has been read since (2026-12-22): [artefact audibility](../dsp/05-psychoacoustics-audibility/artefact-audibility.md).
3. **Is there a published method** correlating network packet timing with DAC output spurs in network audio (AVB/AES67 receivers)? None found in this pass.
4. **Which receiver-side and capture NICs timestamp *all* RX packets** (`HWTSTAMP_FILTER_ALL`)? For the CM4 BCM54210PE PHY this was not verified: PHY timestamping is often limited to PTP event messages. Intel i210 support for all-packet RX timestamps is commonly cited but was not verified here.
5. **How much do the USB interface's own clock and its supply rejection** contribute relative to everything upstream? It needs per-interface measurement.
6. **DeltaWave's alignment and drift algorithms** are not documented in a paper; for a primary-source analogue null we should write our own (cross-correlation, fractional delay, drift resampling) or treat its numbers as indicative.

## FLAC

Page: [flac-exactness.md](flac-exactness.md)

- Does any file in your library use features claxon/dr_flac lack (escape codes are rare; variable block size,
  mid-stream changes)? A one-off scan with libFLAC `-t` plus our decoder over the whole library answers it.
- Which libFLAC version will the engine image ship; is 1.5.0's multithreaded path relevant (encoder only)?

## Gapless playback

Page: [gapless-playback.md](gapless-playback.md)

- Pre-roll at the very start of play (first track, or after a seek): start from zero state and accept the start-up
  latency, or pre-fill state from the preceding audio when it exists (seek inside a track: we have the whole track in
  RAM, so we can prime the delay line with the K input samples before the seek point and get a ringing-free,
  time-aligned start)?
- Should the noise shaper and dither state also run continuously across tracks (inference: yes for same-rate joins;
  their state is part of "the stream").

## Rate changes

Page: [rate-changes.md](rate-changes.md)

- Our USB interface's real re-lock time (UAC2 clock-validity true after SET_CUR) and whether it outputs anything
  non-zero on I2S during the switch; whether the R-2R DAC's controller has a mute input we can drive.
- Whether the receiver kernel driver should own the mute sequence (it sees the DAC clock) or the sender.

## Loudness tags

Page: [loudness-metadata.md](loudness-metadata.md)

- Track vs album default; whether to re-measure loudness ourselves (BS.1770 integrated loudness and true peak at
  load time — the whole track is in RAM, so this is cheap) instead of trusting tags written by unknown tools.
