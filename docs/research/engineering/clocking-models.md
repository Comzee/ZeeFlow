# Clocking models for networked audio

## What is established

**Three clocking models.** Every networked audio link has to answer one question: whose oscillator decides when a
sample is converted? There are three answers.

1. **Receiver-clocked (asynchronous, the DAC is master).** The converter runs from its own local oscillator, and the
   source is told, by explicit feedback or by back-pressure, how much data to deliver. The reference design is the USB
   Audio asynchronous isochronous endpoint. The device returns a feedback value of *samples per (micro)frame* in
   fixed point. The Linux host driver documents the formats: "Full speed devices report feedback values in 10.14
   format as samples per frame, high speed devices in 16.16 format as samples per microframe". The driver turns the
   value into integer packet sizes with a phase accumulator, so the host's data rate follows the device clock and the
   host never touches the samples [E1-linux-usb-endpoint]. Pull-over-TCP players work the same way in effect. The
   player fills a buffer at its own pace, and TCP flow control throttles the server, so the player's DAC clock rules.
   The server-side control protocol of those players is a separate command channel and the audio itself comes over
   HTTP. This comes from a developer-forum post found in search results: a lead, not verified in a spec.
   **A chain can follow this model end to end.** The network stage is receiver-clocked by feedback, and the USB stage
   behind it is receiver-clocked by the UAC2 async feedback endpoint.
2. **Sender-clocked (adaptive receiver).** The source's clock defines the rate. The receiver has to estimate it from
   arrival times or buffer fill, then either pull a VCXO/PLL toward it or resample (ASRC) into its own clock domain.
   Examples:
   - A multiroom player tags chunks with server time. Its clients "play faster/slower, which is done by
     removing/duplicating single samples", with typical deviation below 0.2 ms [E1-snapcast-readme].
   - A popular open AirPlay receiver adds or removes frames ("stuffing") by one of three methods: `basic` (insert or
     delete frames), `vernier` (recode a packet to more or fewer frames) or `soxr` (resampling). Its defaults are
     `drift_tolerance_in_seconds = 0.002` and `resync_threshold_in_seconds = 0.050`
     [E1-shairport-sync-conf].
   - Adriaensen's general analysis of resampling control applies to all of these
     [E1-adriaensen2012-adaptresamp].
3. **Network-time-disciplined (PTP).** Every node locks a local clock to a common network time: IEEE 1588-2008
   PTPv2, or its 802.1AS profile gPTP for AVB/TSN. Each node then *synthesises* its media clock from that time.
   - AES67 / RAVENNA / SMPTE ST 2110-30: the RTP timestamp is the media clock count (32 bits for linear PCM), and the
     SDP signals the reference clock (`a=ts-refclk:ptp=IEEE1588-2008:<GMID>:<domain>`) and the offset
     (`a=mediaclk:direct=<offset>`, RFC 7273) [E1-ravenna-aoip-transport-sync; E1-aims-aes67-101; E1-rfc7273].
   - AVB/Milan uses gPTP plus a *Clock Reference Format* (CRF) media-clock stream. For a 48 kHz domain: "Each PDU
     shall contain 1 timestamp, and the timestamp interval shall be 96 (i.e. 2ms, leading to a timestamp frequency of
     500Hz)" [E1-avnu-milan-mediaclocking-2.0].
   - A widely deployed proprietary system publicly documents PTPv1, plus PTPv2 domain 0 for its AES67 mode. Its AES67
     mode uses DSCP "PTP EF (46) / RTP AF41 (34)" and lists ST 2110-30 conformance levels "A – 48KHz streams, 1 to 8
     audio channels, 1 ms packet times; B – Level A plus: 1 to 8 audio channels, 125 μs packet times; C – Level A
     plus: 1 to 64 audio channels, 125 μs packet times" [E1-audinate-dante-aes67-st2110].

**PTP mechanics (reference).**
- The master time-stamps Sync (T1). The slave receives it (T2), sends Delay_Req (T3), and the master's receive time
  comes back (T4). Offset and mean path delay follow from the four timestamps under a symmetric-path assumption
  [E1-fosdem2017-aes67-slides].
- The gPTP profile of linuxptp uses `logSyncInterval -3` (125 ms), `logAnnounceInterval 0` (1 s), peer-to-peer delay
  (`delay_mechanism P2P`), Layer-2 transport to `01:80:C2:00:00:0E`, and `neighborPropDelayThresh 800` ns
  [E1-linuxptp-gPTP]. PTP has its own EtherType, 0x88F7 [E1-iana-ieee-802-numbers].
- The IEEE 802.1 AVB working assumptions (2007) targeted "any 2 PTP clocks separated by at most 7 Hops differ by no
  more than 1 uSec" and Class A latency "Less than 2 mSec over 7 Hops" with a 125 µs class interval
  [E1-ieee802-avb-assumptions-2007]. This is a working document. Secondary sources give the published values as
  Class A 2 ms / 125 µs and Class B 50 ms / 250 µs. The 125 µs and 2 ms figures also match the Milan formats spec
  (6/12/24 samples per PDU at 48/96/192 kHz = 125 µs) [E1-avnu-milan-formats-2.1].

**PTP does not remove the need for a clean local clock.** It delivers *time*, updated a few to tens of times per
second, with a sub-microsecond error at best. A sample clock needs femto- to picosecond-class short-term jitter. So
every PTP-disciplined converter still has a local VCXO/PLL that low-pass filters the network time. The quality of
that disciplining loop and oscillator decides the converter's jitter. The PTP accuracy only decides the alignment
between nodes. This is the clock-recovery flywheel argument of Dunn's AP note: below the PLL corner the reference's
jitter passes through, and above it the oscillator's own jitter dominates [E1-dunn-ap-measurement-techniques].
*Inference:* for a single-receiver playback chain, network time buys nothing. There is only one DAC and nothing to
align it with. PTP is the right tool for many-device systems, for capture/playback alignment and for multi-room sync,
and an unnecessary source of oscillator pulling here.

**Buffer-level and rate-ratio feedback control (the servo).**
- Adriaensen's DLL paper gives the standard second-order loop for turning noisy timestamps into a smooth
  time ↔ sample mapping. The loop filter has two integrators, so a constant-rate input gives zero mean error. The
  coefficients for loop bandwidth B and update rate F are `ω = 2πB/F, a = 0, b = √2·ω, c = ω²`, with b chosen for
  critical damping. The paper reports timer jitter falling from ±2 ms (a USB card's raw interrupt times) to about
  ±10 µs [E1-adriaensen2005-dll].
- His adaptive-resampling paper applies the same loop to the resampling ratio. It feeds the loop the *delay error*
  `E = W(t) − R(t) + d_res − Δ` (frames written minus frames read, plus the resampler's internal fractional delay,
  minus the target). Counters stay integers and only differences are taken, so wraparound does no harm. The ratio
  must change "only slow[ly] and very smooth[ly]" because "a variable resampling ratio results in delay modulation
  ... the same as for jitter on a AD or DA converter". Realistic loop bandwidths are "0.01 ... 0.10 Hz", with about
  0.05 Hz in the implementation. Convergence is helped by a first-measurement jump and 4 s of wider bandwidth. The
  measured residual is below 0.5° peak-to-peak on a 1 kHz tone, which is about 1.4 µs p-p delay wander
  [E1-adriaensen2012-adaptresamp; E1-adriaensen2012-adaptresamp-pres].
- The USB async feedback loop is the hardware analogue. The device measures its own sample clock against the bus
  frame clock and reports the exact rate ratio. The host's phase accumulator turns the fractional rate into integer
  packet sizes, so no samples are altered. Linux accepts a feedback value only within
  `[nominal − nominal/8, freqmax]`, where `freqmax = 1.5 × nominal`. It auto-detects mis-scaled formats by shifting,
  and it carries firmware quirks for devices whose feedback jumps by ±1.0 frame [E1-linux-usb-endpoint].

**Asynchronous sample-rate conversion (ASRC) vs pulling the source rate.**
- ASRC: a typical dedicated ASRC chip specifies THD+N of −140 dB full scale, a 16:1 to 1:16 continuous ratio,
  −144 dB stop-band attenuation, and a group delay of 102.53125/fs_in (decimation filter, 64 samples pre-buffered)
  [E1-ti-src4392]. Its weak point is the ratio estimator: tracking noise in the ratio becomes delay modulation, which
  is jitter-equivalent [E1-adriaensen2012-adaptresamp].
- Pulling: when the source can deliver at whatever rate the sink asks for (USB async, pull-over-TCP, or a file in
  RAM), no resampling happens and the samples arrive bit-exact.

**The "packet noise" argument.** The mechanism: packet arrival at the receiver causes bursts of current in the PHY, the
MAC/DMA, the CPU wake-up and the memory traffic. These bursts put noise on supply and ground at the packet rate and its
harmonics, and that noise reaches the audio either
(a) as jitter on the sample clock, through the oscillator's or PLL's power-supply sensitivity, or
(b) as an additive tone through shared ground or supply in the analog stage.
The evidence for each link in that chain:

- *Supply noise → clock jitter is established.* An oscillator app note: "Power supply influences the propagation
  delay by affecting both the switching voltage threshold of logic gates as well as the output resistance". It
  measures ripple-induced side-band spurs in dBc and converts them to RMS jitter (Equation 1, below)
  [E1-skyworks-an491-psr]. Vendors publish this sensitivity directly, for example "power-supply-induced jitter
  sensitivity as low as 0.01 ps/mV" (a vendor product page; search snippet only).
- *Clock jitter → output spurs is established* (standard narrow-band phase modulation, Formulas below; Dunn's
  sampling-jitter models in [E1-dunn-ap-measurement-techniques]).
- *Periodic bus activity reaching an analog output was measured, as a lead only* (blog). A measurement blog recorded
  the 8 kHz USB microframe tone (125 µs) at **−102.5 dB** through a noise-sensitive unbalanced preamp input. Its
  harmonics at 16 and 24 kHz were also visible. With an optical USB link plus a powered hub the tone fell to about
  **−118 dB** (15.5 dB lower), and a cheap hub brought it back to −107.5 dB. The author adds: "The 8kHz tone is NOT
  something I have ever heard / measured coming out of a reputable DAC's analogue outputs" [E1-archimago2015-lead].
- *Traffic patterns shaping cable emissions is measured* (peer-reviewed security work). Raw UDP packet patterns and
  link-speed toggling were used to modulate the RF emission of an Ethernet cable, received meters away around the
  125 MHz / 250 MHz carriers. "The data and link layers activities determine the current flow on the copper wires in
  the Ethernet cables" [E1-guri2021-lantenna]. This proves that traffic patterns shape EMI. It says nothing about
  audio-band coupling into a DAC.
- *PHY power state becomes traffic-dependent with Energy Efficient Ethernet* (IEEE 802.3az). In Low Power Idle the
  PHY cycles Sleep / Quiet / Refresh / Wake. For a 100BASE-TX PHY the timings are Ts 200–220 µs, Tq 20–22 ms,
  Tr 200–220 µs and Tw 30–36 µs. Without EEE "there is a constant stream of IDLES between frames" [E1-ti-snla328-eee].
  *Inference:* with EEE off, a 1000BASE-T line carries symbols continuously, so line-side PHY activity varies little
  with traffic. The traffic-correlated current then comes mostly from the MAC, DMA, interrupts, CPU and DRAM. With EEE
  on, the PHY itself switches state with traffic.
- **No measurement links Ethernet traffic pattern to DAC output spurs or jitter.** No AES paper, AES convention paper,
  vendor app note or independent lab report turned up. So the first links of the chain are established and the whole of it
  is open. That regular pacing sounds better is so far stated by makers and forum users only, without measurements.

## Formulas

```
Drift between two crystals (relative error ε, e.g. 100 ppm = 1e-4):
  drift_frames_per_s = ε · fs

Fill-level plant (receiver buffer L in frames; sender rate r_s, DAC rate r_d):
  dL/dt = r_s(t) − r_d                 (discrete: L[n+1] = L[n] + (r_s[n] − r_d)·T_upd)

Second-order loop (PI controller plus the plant's integrator = type-2 loop; Adriaensen 2005):
  e[n]   = (L_target − L_meas[n]) / fs          (error in seconds)
  ω      = 2π·B / F_upd;  b = √2·ω;  c = ω²   (critically damped, B = loop bandwidth in Hz)
  I[n]   = I[n−1] + c·e[n]·F_upd                (integrator: learns the rate ratio r_d/r_nom − 1)
  ratio  = 1 + b·e[n]·F_upd + I[n]              (sender pacing ratio; next_send += T_nom / ratio)
  Natural frequency ω_n ≈ 2πB; settling (2 %) ≈ 4/(ζ·ω_n) with ζ ≈ 0.707

Adriaensen 2012 delay error (frames):  E = [k_A0 − k_J] + d_A + d_res − Δ
  minimum target delay (A→J): Δ_min = T_res + 2·T_J + (1 + c)·T_A

USB async feedback value (high speed, Q16.16 samples per 125 µs microframe; Linux get_usb_high_speed_rate):
  F = ((fs << 10) + 62) / 125   →   705.6 kHz: 5780275 = 0x00583333 (88.2 frames/µframe)
                                    768 kHz:   6291456 = 0x00600000 (96 frames/µframe)
  resolution: 1 LSB = 0.173 ppm (705.6k), 0.159 ppm (768k)              [computed here]
  host phase accumulator: phase = (phase & 0xffff) + (F << datainterval); frames = phase >> 16

PTP two-way exchange (symmetric path):
  offset = ((T2 − T1) − (T4 − T3)) / 2;  mean_path_delay = ((T2 − T1) + (T4 − T3)) / 2

Supply-ripple spur → RMS jitter (oscillator app note Eq. 1; x = spur in dBc, one side band):
  J_rms = √2 · 10^(x/20) / (2π · f_carrier)

Sinusoidal sampling jitter of peak Δt at frequency f_j on a tone f (narrow-band PM):
  side bands at f ± f_j, each at  20·log10(π · f · Δt_pk)  dBc
```

## Numbers

**Drift (computed here).** Frames per second of buffer drift, and how long 1536 frames of headroom (half of a
3072-frame, 4 ms buffer at 768k) lasts with no feedback at all:

| Relative clock error | 705.6 kHz | 768 kHz | Headroom lasts |
|---|---|---|---|
| 20 ppm | 14.1 frames/s | 15.4 frames/s | about 100 s |
| 50 ppm | 35.3 | 38.4 | about 40 s |
| 100 ppm | 70.6 | 76.8 | about 20 s |
| 200 ppm | 141.1 | 153.6 | about 10 s |

**Second-order fill-level servo, simulated (computed here).** Setup: 768 kHz, true DAC offset +73 ppm, 1 kHz updates,
±96-frame uniform measurement noise (one 125 µs packet of granularity), target 3072 frames, 600 s run with the last
300 s kept:

| Loop bandwidth B | Learned offset | Sender pacing-ratio jitter (rms) | Fill range |
|---|---|---|---|
| 0.01 Hz | 73.003 ppm | 6.4 ppm | 3071..3073 |
| 0.1 Hz | 72.996 ppm | 64 ppm | 3067..3077 |
| 1 Hz | 72.933 ppm | 645 ppm | 3049..3088 |
| 5 Hz | 72.848 ppm | 3307 ppm | 3023..3121 |

Settling time with ζ = 0.707: about 18 s at 0.05 Hz, 9 s at 0.1 Hz and 0.9 s at 1 Hz. *Interpretation (inference):*
in a pull design the pacing-ratio jitter changes only *when* packets leave, never *which* samples the DAC plays.
645 ppm rms at 1 Hz moves a 235 µs packet interval by about 0.15 µs. Bandwidth can therefore be chosen for buffer
margin and quick start-up. In ASRC designs, by contrast, it must sit near 0.01–0.1 Hz for audio reasons.

**Jitter → side-band level (computed here):**

| Peak jitter Δt | 1 kHz tone | 10 kHz tone | 20 kHz tone |
|---|---|---|---|
| 1 ps | −170 dBc | −150 dBc | −144 dBc |
| 10 ps | −150 | −130 | −124 |
| 100 ps | −130 | −110 | −104 |
| 1 ns | −110 | −90 | −84 |

So a packet-rate disturbance has to put on the order of 100 ps of *periodic* jitter on the DAC's bit clock before
side bands of a 10 kHz full-scale tone reach −110 dBc. *Inference:* that needs gross coupling. A directly coupled
additive tone, the Archimago-type path, is the more plausible route.

**Convergence references:**
- Adriaensen's ASRC control: about 15 s to stabilise at 0.05 Hz.
- Snapcast-style systems: deviation below 0.2 ms; one sample at 48 kHz is about 0.02 ms.
- AirPlay-receiver defaults: drift tolerance 2 ms, resync at 50 ms.

## What it means for a build

- Keep the pure pull model. The DAC crystal is the only audio clock, and the sender adapts pacing only and never
  resamples. This is the only model compatible with bit-exact output. PTP adds an oscillator-pulling loop and buys
  nothing for one receiver.
- Use a type-2 loop (PI plus the plant's integrator) on a fill-level or frames-consumed error, with Adriaensen's
  coefficients. Run it wide (0.5–2 Hz) for the first seconds and narrower (0.05–0.2 Hz) in steady state. Keep the
  learned ratio across track changes and restarts. Carry integer frame counters and take only differences.
- Feedback format: a Q16.16 or wider fixed-point rate ratio, or a 64-bit "frames consumed at receiver time t" pair.
  The sender then uses a phase accumulator, as USB hosts do. Clamp implausible values as Linux does (±12.5 % / +50 %
  windows).
- Treat "packet noise" as a hypothesis to measure, not as an established fact. Turn EEE off on both ends (`ethtool
  --set-eee <if> eee off`). Pace regularly. Then measure the DAC output FFT for lines at `f_pkt·k` and `f ± f_pkt`
  with packet rates of about 1.4k, 4.2k and 8k packets/s, regular vs randomised pacing, 100M vs 1G and EEE on/off.
- *Inference:* regular pacing concentrates any coupled disturbance into discrete lines at `k·f_pkt`. Irregular pacing
  smears it into a raised floor. Neither is clean by itself. Pick `f_pkt` where lines do the least harm: above
  20 kHz, or coinciding with the 8 kHz microframe family the USB stage already produces.
