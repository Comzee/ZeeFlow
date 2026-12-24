# The digital side of audiophile gear: what each device and technique does

**Summary.** A plain guide to the boxes and terms between a music file and a DAC: interfaces, clocks, jitter, reclocking, isolation, the mechanism of each and what has been measured. The clock beside the converter is the only one that
matters for timing; everything before it can be cleaned up by a buffer. Good sources already measure far below any proven threshold of hearing. The Gustard R26 and the Raspberry Pi serve as worked examples.

## How to read this page

Every claim carries one of these marks:

| Mark | Meaning |
|---|---|
| **DATASHEET** | A chip maker's datasheet or standards text |
| **MEASURED** | A published instrument measurement (Audio Precision, scope, etc.) |
| **MANUFACTURER** | What the maker of a product says about it |
| **PAPER** | A peer-reviewed or convention paper (often read via its abstract) |
| **FORUM** | A user, reviewer or designer post that has not been verified |
| **CALC** | Arithmetic from the stated numbers |
| **INFERENCE** | Reasoning, not a source |
| **GENERAL** | Textbook engineering fact, stated without a specific source |

Access limits: head-fi.org and diyaudio.com refused every automated fetch (bot challenges), and analog.com returned 403.
Claims from those sites come from search-engine extracts of the posts, which are weaker than reading the posts. No
teardown of the original R26 and no dCS or MSB internals were found. Where something stayed unknown, the text says so.

Units used throughout: one sample lasts 22.7 µs at 44.1 kHz and 1.42 µs at 705.6 kHz. A clock error of `e` ppm moves a
buffer by `e x 1e-6 x fs` samples per second: at 1770 ppm that is 78 samples/s at 44.1 kHz and 1249 samples/s at
705.6 kHz (CALC). A pitch change of 1770 ppm is 3.1 cents, far below what anyone hears as a pitch error (CALC).

## 1. Network protocols: who paces the stream

The key question is whether the clock next to the DAC pulls data at its own rate, or the sender pushes at the sender's
rate. If the sender pushes, the receiver must speed up or slow down its clock, drop or stuff samples, or resample.

Takeaway (INFERENCE): Ethernet packet timing and sample timing are separate. Every one of these protocols ends in a
buffer next to a local clock. Packet-arrival jitter only matters if it empties the buffer, or through the electrical
activity it causes, an argument some makers use and for which no measurement was found.

## 2. The interfaces

### I2S, and I2S over HDMI (LVDS)

* **What it is:** I2S is a chip-to-chip bus: BCLK (bit clock), LRCK (word clock, = fs), SDATA, and optionally MCLK
  (256/512 x fs). The clock travels on its own wire, so there is no clock recovery and no data-dependent jitter. As an
  external interface it has **no standard**. The PS Audio pinout over an HDMI connector with LVDS signalling became
  the de facto reference (FORUM/community, https://forum.psaudio.com/t/looking-for-hdmi-i2s-pin-out-diagram/40110).
* **PS Audio-style pinout** (community spreadsheet,
  https://docs.google.com/spreadsheets/d/1h5PMUBkldkpt1rCnAR4ZHYGZNeCe-vwIFyKWYMZWsX0):

  | Pins | Signal |
  |---|---|
  | 1/3 | DATA (DSD right) |
  | 4/6 | BCLK |
  | 7/9 | LRCK (DSD left) |
  | 10/12 | MCLK (marked "not used" on PS Audio's own DACs, sent by most sources) |
  | 15 | DSD flag on many devices |
  | 18 | +5 V |

  PS Audio uses the I2C pins between its own products to signal pre-emphasis.
* **Variants:** Gustard has its own line order (pairs 1/3 and 7/9 swapped versus PS Audio), and newer Gustard DACs
  have a selectable mode (see R30 below). Holo Red (DIP switches), Matrix (types A-D), HdmiPi Pro (switches),
  Eversolo, and iFi all differ in data/LRCK order, DSD flag and MCLK. A typical failure is that PCM plays but DSD
  channels are swapped, or the reverse. Matrix Audio support (a manufacturer) explains: "There is no standard for IIS
  connection in the industry" (MANUFACTURER, https://www.matrix-digi.com/forums/printthread.php?tid=464;
  https://www.matrix-digi.com/forums/printthread.php?tid=713).
* **Who is master:** whoever drives BCLK/LRCK. The DAC either converts directly on those edges (slaved), or puts a
  PLL, FIFO or ASRC between them and its own clock (section 5). With MCLK on pin 10/12 a DAC can also run its
  modulator from the source's MCLK. Over I2S, a source "is literally replacing the 45.1584/49.152 MHz clocks in your
  DAC" unless the DAC buffers or uses a PLL (MANUFACTURER/reviewer, GoldenSound,
  https://goldensound.audio/2022/04/14/gustard-x26-pro-measurements-f20-firmware-10mhz-clock/).

### USB Audio Class 1 and 2

* **Modes** (GENERAL, Apple TN2274 https://developer.apple.com/library/mac/technotes/tn2274/_index.html; XMOS
  https://www.xmos.com/documentation/XM-012296-UG/html/doc/rst/sw_ep0.html):

  | Mode | Who is the clock master | How the rate is matched |
  |---|---|---|
  | Synchronous | Host's USB frame clock (1 kHz SOF) | DAC locks to SOF |
  | Adaptive | Host | DAC's PLL tracks the data rate |
  | **Asynchronous** | DAC's own oscillator | A feedback endpoint tells the host how many samples per (micro)frame to send |

* **UAC1 vs UAC2:** UAC1 runs on full speed (12 Mb/s), practically up to 96 kHz/24-bit. UAC2 on high speed supports
  384 kHz in XMOS's reference firmware, and 768 kHz plus native DSD on many products (MANUFACTURER, XMOS; GENERAL).
* **Chips and drivers:** XMOS xCORE (XU208/XU216/XU316) runs most audiophile USB inputs; Amanero Combo384 is a
  CPLD+MCU design; Thesycon supplies the Windows UAC2/ASIO driver most brands rebadge. Windows 10 (1703) and later
  ship a native UAC2 driver (GENERAL).
* **What goes wrong:** the USB link carries the host's ground and noise to the DAC (section 6). Isolation chips:
  ADuM4160 is full speed only, so it caps the DAC at UAC1 rates. The Intona 7055-C isolates high speed and SuperSpeed
  (MANUFACTURER/MEASURED, https://archimago.blogspot.com/2023/02/intona-7055-c-usb-30-superspeed.html).

### Ethernet audio

In every consumer protocol the network only delivers buffers; the sample clock is at the
endpoint. AES67/Dante/Ravenna are the exception: there the network distributes time itself (PTP), and each device
regenerates its sample clock from that.

## 3. Clocks

### Oscillator classes and what their figures mean

Class figures are GENERAL. Benchmark quote: https://benchmarkmedia.com/blogs/application_notes/13127245-ultralockdds-clock-system

Three different properties get confused:

1. **Frequency accuracy (ppm):** whether 44.1 kHz is really 44 100.000 Hz. For playback it changes pitch and speed by
   cents at most (1770 ppm = 3 cents, CALC). It matters only when two clocks must agree, such as a buffer between
   them, video sync, or multi-device studios.
2. **Short-term stability (Allan deviation, tau >= ~1 s):** how the frequency wanders over seconds to days. It is the
   right descriptor for references and wander. For conversion it matters little: "long-term stability is irrelevant"
   for digital-to-analog conversion (FORUM, diyaudio via search; consistent with GENERAL engineering).
3. **Phase noise / jitter:** the timing error of each edge, as a spectrum versus offset from the carrier. This is what
   modulates the converted signal. Jitter is the integral of phase noise over a band. TI recommends integrating from
   near DC (e.g. 20 Hz) upwards for converters (MANUFACTURER, TI, https://ti.com/document-viewer/lit/html/ssztak9).
   For audio the important offsets run from about a hertz to tens of kHz (they become audio-band sidebands), plus
   higher offsets that a delta-sigma DAC can fold into the band.

**"Femto" clocks.** Crystek's CCHD-957, sold as a "FEMTO Clock" for "High Definition Audio", specifies -100 dBc/Hz at
10 Hz offset (-95 max) and a -169 dBc/Hz floor at 45.1584/49.152 MHz (DATASHEET,
https://www.mouser.com/datasheet/2/94/CCHD_957-41401.pdf). Integrated "femtosecond" jitter figures are usually
quoted over telecom bands (e.g. 12 kHz-20 MHz) that leave out the close-in region where audio is most sensitive. So
"femto" on its own says little about audio-band performance (INFERENCE). Denafrips (Terminator) and many DDCs use the
CCHD-957 (MANUFACTURER via search).

### The two audio clock families

* 44.1 kHz family: 22.5792 MHz (512 fs) and 45.1584 MHz (1024 fs).
* 48 kHz family: 24.576 MHz and 49.152 MHz.
* A good DAC or DDC carries one oscillator per family, so every rate comes from an integer division. Alternatively it
  synthesises both from one reference. Mutec uses a single 1 GHz "1G-Clock" with DDS; GoldenSound notes that
  synthesising both families from a non-multiple "will inevitably not be perfect"
  (MEASURED/reviewer, https://goldensound.audio/2021/10/05/mutec-mc3-usb-ddc-reclocker-measurements/).

### Fractional-N synthesis and MASH dividers

A fractional-N PLL or divider makes a non-integer ratio by switching between N and N+1 in a pattern. MASH (multi-stage
noise shaping) pushes the resulting phase error to high offset frequencies, but the edges are still dithered by whole
VCO periods.

* Jitter cleaners (CS2000, Si5317) follow the divider with a narrow PLL (1-128 Hz, 60 Hz-8.4 kHz) to filter this
  (DATASHEET).
* A bare MASH divider (the Raspberry Pi's, section 9) does not.
* Benchmark's UltraLockDDS shows that a DDS (500 MHz) can be clean enough if it is FPGA-filtered. Benchmark claims
  jitter-induced distortion "at least 135 dB below the level of the music" (MANUFACTURER, link above).

### 10 MHz reference inputs and word clock

* **Word clock** (44.1/48 kHz family) or an external MCLK can directly replace a DAC's sample clock, if the DAC uses
  it directly.
* **A 10 MHz reference cannot clock a DAC directly:** 10 MHz is not a multiple of either family. The DAC multiplies it
  in a PLL or synthesiser, and its own oscillator still clocks the converter, now only "kept in time long term".
* **Measured:** the Gustard X26 Pro had "notably poorer" jitter with the APx555's 10 MHz reference than on its
  internal clock (MEASURED, GoldenSound X26 Pro link above).
* **Studio view:** Sound On Sound and Benchmark advise running converters from their internal crystals where possible.
  A good converter isolates interface jitter, and an external clock is for sync, not quality (GENERAL/MANUFACTURER,
  https://www.soundonsound.com/techniques/does-your-studio-need-digital-master-clock).
* **Where an external clock can help:** a DAC with a wide-bandwidth PLL and a poor internal reference. A reviewer
  explains this with Mutec products, which is plausible but unmeasured (FORUM/reviewer via search).
* **Chaining clocks does not add up:** three reclockers in a chain measured the same as or slightly worse than one
  (MEASURED, GoldenSound Mutec page).

## 4. Jitter

* **What it is:** timing error of the sample instants. The DAC outputs the right value at the wrong moment. The error
  equals the signal's slope times the timing error, so it grows with signal frequency and level (GENERAL; Dunn, AP
  "Jitter Theory"; Dunn 1992 AES Conv. 93 "Jitter: Specification and Assessment in Digital Audio Equipment",
  https://aes2.org/publications/elibrary-page/?id=6111).
* **Periodic (sinusoidal) jitter** of peak `dt` at frequency `fj` on a tone `f` puts a pair of sidebands at f +/- fj,
  each at about `20 log10(pi f dt)` relative to the tone. For a 10 kHz tone that is -70 dB at 10 ns, -60 dB at 30 ns,
  and -42 dB at 250 ns (CALC). Periodic jitter (power-supply ripple, MASH patterns, data-correlated jitter) gives
  discrete spurs, which are more likely to be audible than noise.
* **Random jitter** of rms `s` raises the noise floor to about `20 log10(2 pi f s)` relative to a full-scale tone `f`
  (CALC):

  | rms jitter | 1 kHz tone | 10 kHz tone |
  |---|---|---|
  | 680 ps | -107 dB | -87 dB |
  | 100 ps | -124 dB | -104 dB |
  | 10 ps | -144 dB | -124 dB |

* **Where it matters:** only at the converter's clock. "A highly jittered clock can be cleaned up just before the DAC
  with no penalty" (Stereophile, https://stereophile.com/content/jitter-game-page-2).
* **DAC sensitivity:** delta-sigma DACs are sensitive in two bands. ADI's Maxim article cites tested tolerance of
  0.5 ns in the 0-40 kHz band and 12 ns above 40 kHz for the devices it examined (MANUFACTURER via search extract;
  https://www.analog.com/en/resources/technical-articles/analyzing-audio-dac-jitter-sensitivity.html). An R2R ladder
  updated once per sample is sensitive to the update edge only (INFERENCE).
* **The J-test** (Julian Dunn, Prism Sound, mid-1990s): an fs/4 tone at -3 dBFS plus an LSB-level square wave at
  fs/192. The square wave is the worst case for data-dependent jitter on embedded-clock links; any jitter shows as
  sidebands at multiples of fs/192. It assumes a steep reconstruction filter, so NOS DACs look misleadingly bad
  (GENERAL/MEASURED practice; https://stereophile.com/content/jitterbuggin-2020-measurements).
* **Typical measured levels:**
  * Benchmark DAC3 J-test: 23.4 ps (MEASURED, ASR via search extract).
  * Good DDCs differ by tens of ps rms. GoldenSound: SU-6 and DI20HE are ~50 ps lower than the MC-3+, and the Holo
    Red is the best GoldenSound has tested (MEASURED).
  * Old receiver PLL corners ran from 13 Hz to over 10 kHz across products (MEASURED, Stereophile,
    https://stereophile.com/content/bits-bits-page-6, https://stereophile.com/content/jitter-digital-interface-page-4).
* **Audibility** (PAPER):

  | Study | Jitter | Threshold |
  |---|---|---|
  | Benjamin & Gannon 1998 (AES Conv. 105, preprint 4826) | Sinusoidal, chosen to be most audible | ~30 ns worst case in music, ~10 ns with a high-frequency pure tone |
  | Ashihara et al. 2005, Acoust. Sci. & Tech. 26(1):50-54 (https://www.jstage.jst.go.jp/article/ast/26/1/26_1_50/_article) | Random, music, 2AFC, trained listeners | "several hundreds of nanoseconds" |

  Both are controlled tests. Both thresholds are 2-5 orders of magnitude above the tens to hundreds of picoseconds of
  ordinary modern gear.

## 5. Reclocking: the mechanisms

| Mechanism | Buffer depth | At 44.1 kHz / 705.6 kHz | If the source rate differs from the local clock | Jitter passed |
|---|---|---|---|---|
| (a) Flip-flop re-latch on a local clock | 0 (one clock edge) | none | Works only if that local clock is the system master. A free-running one slips: at 1770 ppm a sample is lost or repeated every ~565 samples, ~12.8 ms (CALC) | Removes jitter added after the master (cables, isolators, logic), not the master's own |
| (b) PLL / jitter-attenuator recovery | ~0 (bits to one frame) | ~none | Follows the source: output rate = input rate | Jitter below the loop corner passes |
| (c) ASRC | tens to ~100 samples | ~1-2.3 ms / ~0.1 ms | Recomputes samples on the local clock; any rate works; not bit-perfect | Very little (servo corner sub-Hz to Hz) |
| (d) FIFO + slowly steered VCXO/DPLL | hundreds of samples to seconds | ms to s | Follows the long-term average; the buffer absorbs short-term differences | Only wander below the steering bandwidth |
| (e) Large memory, fixed clock | 0.5-64 MB, ~0.5-0.75 s working delay | ~0.7 s | Does not follow. The buffer drains or fills at the ppm difference and must be re-centred (a gap or mute) when it runs out, unless the source is slaved to the FIFO's clock | Essentially none |

**Examples and numbers:**

* **(a)** The Allo Kali re-latches the FPGA's I2S outputs with flip-flops on its own 45.1584/49.152 MHz oscillators
  and claims "<4 ps" (MANUFACTURER, https://allo.com/sparky/kali-reclocker.html). Ian Canada's boards re-latch after
  the isolators (FORUM).
* **(b)** Datasheet loop corners (DATASHEET):
  * SRC4392 receiver: ~50 kHz.
  * CS2000: 1-128 Hz, "jitter frequencies below the loop bandwidth corner are passed ... without attenuation"
    (https://statics.cirrus.com/pubs/proDatasheet/CS2000-CP_F3.pdf).
  * Si5317: 60 Hz-8.4 kHz
    (https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5317.pdf).
  * DIR9001: 50 ps rms output.
* **(c)** SRC4392: group delay 102.5/fs_in with 64 samples pre-buffered (2.3 ms at 44.1 kHz); servo loops roll off at
  80 dB/decade with corners that scale with the sample rate (DATASHEET).
  * Benchmark's earlier UltraLock used an ASRC with ~1 ms latency (MANUFACTURER).
  * Emotiva published J-tests of an AD1896 ASRC on and off (MANUFACTURER via
    https://thewelltemperedcomputer.com/KB/ASRC.htm).
  * ESS Sabre's "Jitter Eliminator" is a DPLL plus ASRC on the chip's MCLK, with a register-set DPLL bandwidth; ESS
    reportedly advises the lowest stable setting (FORUM, diyaudio; ESS product brief
    https://mouser.com/pdfDocs/ESS_ES9038PRO_PB.pdf).
* **(d)**
  * **Lavry CrystalLock:** a pullable crystal steered "just fast enough to make sure that the buffer memory does not
    overfill or become empty" (MANUFACTURER, https://lavryengineering.com/wp-content/uploads/2022/01/lavry-da924-manual.pdf).
  * **Chord:** an FPGA DPLL for asynchronous inputs (MANUFACTURER via Head-Fi).
  * **PS Audio DirectStream:** "doesn't use the recovered clock from any input in any manner - it just pattern matches
    the data and dumps the decoded data in a buffer" (MANUFACTURER, Ted Smith,
    https://forum.psaudio.com/t/ds-and-jitter-rejection-with-toslink/4057).
  * **Denafrips Terminator:** FIFO "to ensure the DAC clock is independent to the input signal" (MANUFACTURER via
    search).
  * No public depths or bandwidths for any of these.
* **(e)**
  * **Genesis Digital Lens (1990s):** a 500 kB RAM FIFO clocked by a fixed temperature-controlled oscillator
    (MANUFACTURER, https://www.psaudio.com/blogs/copper/ps-audio-celebrates-50-years-part-two-the-beginnings-of-the-digital-lens).
  * **Ian Canada FifoPi:** 64 MB RAM (McFifo 256 MB), ~0.7 s delay, constant across rates; outputs MCLK so the DAC
    runs synchronously from the FifoPi's clocks (FORUM/MANUFACTURER, https://github.com/iancanada/DocumentDownload,
    FifoPi Q7 manual). A sibling design: 4 MB, 0.743 s half-full at 44.1 kHz, 1486 s to overflow at 500 ppm (FORUM).
    At 1770 ppm the same buffer reaches an end after ~420 s (CALC).
  * **Mutec MC-3+ USB:** 1 GHz DDS clock, claims <0.1 ppm accuracy (MANUFACTURER). GoldenSound measured coax jitter
    "very high", worse than every other DDC tested there, and AES only at the level of the $199 Pi2AES (MEASURED).
* **What reclocking cannot do:** stacking reclockers does not compound. Jitter is set by the last clock that times the
  conversion (MEASURED, GoldenSound Mutec page). And a reclocker in front of a DAC that ignores the incoming clock
  (ASRC/FIFO DACs) leaves the timing as it was; what it can still change is the electrical noise (INFERENCE).

## 6. Isolation and noise: why bit-identical sources can still differ electrically

* **Mechanism:**
  1. Leakage current from switch-mode supplies (through their Y-capacitors) and ground-loop currents flow along
     cable shields (USB, HDMI, coax) into the DAC's ground plane.
  2. The resulting voltage adds to the analog output.
  3. It can also modulate the DAC's oscillator supply or ground, which adds jitter (GENERAL; diyaudio explanation via
     search).
  4. RF and fast digital edges from a busy source can couple the same way.
* **Measured evidence:**
  * GoldenSound measured a Gustard X26 Pro on USB directly from a PC and through an Intona 7055-C. Without the
    isolator there was added ultrasonic noise and additional jitter spurs; the review notes that isolation can also make things
    worse on DACs that rely on USB ground (MEASURED,
    https://goldensound.audio/2022/04/14/gustard-x26-pro-measurements-f20-firmware-10mhz-clock/).
  * Archimago (RME ADC): "a very busy and electrically noisy computer can add anomalies" to a USB DAC's output, and the
    Intona made "a huge difference" on a single-ended DAC in a ground-loop setup (MEASURED,
    https://archimago.blogspot.com/2018/12/measurements-intel-i7-pc-and-raspberry.html,
    https://archimago.blogspot.com/2023/02/intona-7055-c-usb-30-superspeed.html).
  * exaSound reports noise 30 dB higher without galvanic isolation (MANUFACTURER, via forum).
  * GoldenSound's Pi2AES floating outputs showed 50 Hz-family noise that disappeared when grounded to the analyzer
    (MEASURED).
* **Isolation options** (DATASHEET/GENERAL):

  | Option | Limits |
  |---|---|
  | Digital isolators (ADuM, Si86xx, ISO77xx) on I2S | Add their own edge jitter, so good designs re-latch after them (FORUM: Ian Canada) |
  | ADuM4160 for USB | Full speed only |
  | Intona for USB | Supports high speed |
  | Pulse transformers on AES/coax | Isolates the link |
  | Toslink | Isolates fully, but has the worst jitter of the links |
  | HDMI-I2S | Usually **not** isolated: it carries ground and often +5 V between source and DAC |

* **The caveat:** where there is no ground loop, isolation changes nothing, and the effect of noise depends heavily
  on the particular DAC (FORUM, Roon community). Any difference between sources must be shown at the DAC's analog
  output, in that system.

## 7. Digital signal processing in the chain

### Oversampling and reconstruction filters

* **What they do:** a DAC must remove spectral images above fs/2. Oversampling interpolates new samples (2x-16x or
  more) with a digital low-pass FIR filter, which leaves only a gentle analog filter to do.
* **Filter shapes:** linear phase (symmetric pre- and post-ringing); minimum phase (all ringing after the transient,
  phase shift in the passband); "apodizing" (rolls off just below fs/2 to suppress the recording's own ringing); and
  slow roll-off (less ringing, some imaging and droop) (GENERAL).
* **Long filters:** see [very long filters](engineering/very-long-filters.md).

### NOS (non-oversampling)

The ladder is updated once per input sample (zero-order hold), with no interpolation filter.

### Dither, noise shaping, digital volume

* Each bit is ~6 dB. Digital attenuation of 48 dB applied to a 16-bit signal in a 24-bit or wider path keeps all 16
  bits. Problems arise only if the result is truncated without dither to the DAC's real resolution (GENERAL).
* TPDF dither turns truncation distortion into benign noise. Noise shaping moves that noise to where the ear is less
  sensitive, worth up to ~4 bits of perceived range (GENERAL).
* Chord quotes 768 kHz noise shapers on its truncators (MANUFACTURER via search).
* An R2R ladder with ~16 bits of real linearity benefits from dithered or noise-shaped volume (INFERENCE).

### R2R versus delta-sigma, seen from the digital side

* **Delta-sigma:** oversampling, a multi-bit modulator, and a few-level DAC. Linearity is excellent, and jitter
  sensitivity extends to high frequencies because of the high internal rate.
* **R2R (resistor ladder):** one weighted resistor per bit, switched each sample. Linearity is limited by resistor
  matching: "all R2R ladder DACs have similar accuracy not exceeding 16 bits unless resistors are laser trimmed"
  (FORUM). Holo's May uses a second ladder to compensate the first, driven by its FPGA (MANUFACTURER via search).
* **The FPGA or CPLD in front of a ladder:**
  * Input routing and format detection (I2S/DSD, DoP decoding).
  * The oversampling filter (or NOS bypass) and digital volume.
  * Converting to the ladder's code (offset/sign-magnitude).
  * Error correction or compensation, DSD paths (R26: "R2R + 1bit").
  * De-pop switching.
  * Clock management: the R26 II quotes "2nd-PLL digital shaping" (MANUFACTURER for the R26 II,
    https://6moons.com/audioreview_articles/gustard-r26-mk2/2/).
* **Measured R26:** L7 Audiolab's SINAD corresponds to ~15.7 effective bits (FORUM report of a measurement; primary
  page l7audiolab.com/f/gustard-r26/ not fetched).

## 8. Worked examples

### Gustard R26 (original)

**What the manual says** (MANUFACTURER, https://www.manualslib.com/manual/2766568/Gustard-R26.html; PDF copy
https://cdn.shopify.com/s/files/1/0153/8863/files/Headphone-Zone-Gustard-R26-Manual.pdf):
* Inputs: COAX, AES, IIS, USB, OPT, BT, LAN.
* IIS: PCM 16-32 bit/44.1-768 kHz; DoP64-256; native DSD64-DSD1024.
* Clock: "built in clock is generated by Gustard-K2, a low noise clock synthesizer ... Thanks to the high-precision
  divider, the frequency accuracy of its synthesized audio clock reaches ppb level."
* REF CLOCK: INT, or EXT 10 MHz (50 ohm BNC, 0-20 dBm). "EXTERR" shows when the reference is lost or more than
  +/-150 ppm off.
* PCM NOS and DSD DIRECT each "bypass the internal interpolating FIR filter" and also bypass volume.
* The manual gives no HDMI pinout and no MCLK requirement.

**When the K2 clock is used:**
* A listing spec (Linsoul, quoted on Head-Fi): the K2 "10M clock synthetization ... function off when using IIS, AES,
  COAX, OPT, BT, PCM NOS, and 1Bit; function on when using USB and LAN" (MANUFACTURER via reseller; search extract).
* Gustard's later replies on Head-Fi qualify this:
  * "In most cases, R26 will retime. When nos is enabled, the IIS clock will be used in pcm. Enabling dsd direct will
    use IIS clock in dsd."
  * With PCM NOS off, the external-clock improvement "applies to all R26 inputs"; with NOS on, only to USB and LAN.
  * If oversampling is enabled it "will always use internal K2+ext.10M, even if I2S is used."
  * Source: MANUFACTURER, quoted by users on the R26 thread
    (https://www.head-fi.org/threads/gustard-dac-r26-balanced-decoder-r2r-1bit-dual-native-decoding-music-bridge.963630/page-357,
    /page-118; search extracts). A Chinese summary of the same replies agrees.

In NOS mode, Gustard says the ladder
runs directly on the source's I2S clock, with no reclocking at all. **So the R26's sensitivity to the source's clock
depends on the NOS setting.**

**MCLK:** unknown for the R26. The R30 manual (a newer Gustard) shows MCLK+/- on pins 10/12 of both its IIS inputs, a
fixed Gustard line order on IIS(G), and selectable modes on IIS(M*) (MANUFACTURER,
https://cdn.head-fi.org/a/12811110.pdf). The X26 manual reportedly says IIS MCLK "must be 90.3168M or 98.304M" or
high-rate playback may go silent (MANUFACTURER via search extract). Gustard's older X12 lists pins 10/12 as unused
(community sheet).

**Other observations:**
* Measurements: a Head-Fi user describes L7 Audiolab's R26 jitter plot as "lots of side spurs on an otherwise low
  jitter floor" (FORUM).
* Clicks: users report clicks/pops on Gustard I2S chains at track starts or dropouts, attributed to the mute relay
  (FORUM: https://www.head-fi.org/threads/gustard-u18.960682/post-17180163). A Matrix Element S into an X26 Pro gives a
  "pop/bump" at each rate start (FORUM, https://www.matrix-digi.com/forums/printthread.php?tid=713).

## 9. The Raspberry Pi as an audio transport

* **Clock tree (BCM2711, Pi 4 and CM4):** 54 MHz crystal -> PLLD (~3 GHz) -> PLLD_PER (750 MHz) -> the PCM clock's
  MASH fractional divider (12-bit integer, 12-bit fraction) -> BCLK. The 2017 kernel patches by Phil Elwell restrict
  the PCM clock to OSC or PLLD_PER and add a "low_jitter" choice: OSC if an integer divisor works, otherwise PLLD_PER
  (MANUFACTURER, https://lkml.indiana.edu/hypermail/linux/kernel/1705.3/04486.html,
  https://lists.infradead.org/pipermail/linux-rpi-kernel/2017-May/006417.html).
* **No integer divisor exists for the standard rates** (CALC):

  | BCLK | From 750 MHz | From 54 MHz |
  |---|---|---|
  | 48 kHz x 64 | 244.14 | 17.58 |
  | 44.1 kHz x 64 | 265.73 | 19.13 |

  So a Pi 4/CM4 in I2S master mode always uses the fractional divider. The forum example alternates 244 and 245 (577
  of every 4096 cycles at 245), giving 3,071,997 Hz instead of 3,072,000 Hz (FORUM,
  https://www.diyaudio.com/community/posts/6774155).
* **Size of the jitter:**
  * One PLLD_PER step is 1.33 ns; a two-level divider pattern gives ~0.46 ns rms period jitter (CALC).
  * Measured: Pi 4B, 44.1 kHz, BCLK on a LeCroy LC584AXL, 682.7 ps rms period jitter (FORUM report of a
    MEASUREMENT, diyaudio FIFO thread, search extract).
  * The pattern repeats, so its spurs can fall inside the audio band (INFERENCE).
  * Upper bound if all of it counted as random jitter in the audio band: about -87 dB under a full-scale 10 kHz tone
    (CALC, section 4). Simulated with the real divider pattern, the in-band error is much smaller, -118 dB at
    705.6k and nothing at 768k (a model: it assumes a DAC that latches on this clock with no clean-up loop, and leaves out the
    driver's fraction steps).
* **Pi 5 (RP1):** a dedicated audio PLL that the kernel re-programs for each family, giving "perfect clocks for all the
  standard audio rates" (MANUFACTURER, https://github.com/raspberrypi/linux/pull/5999). Not available on a CM4.
* **How add-ons avoid the divider** — they make the Pi the slave:
  * **HiFiBerry DAC+ Pro / DAC2 Pro:** two oscillators (44.1k and 48k families), the board is I2S master by default
    (`hifiberry-dacplus-pro` overlay) (MANUFACTURER, https://www.hifiberry.com/docs/hardware/dac-pro-connect-external-i2s-dacs/).
  * **Allo Kali:** FPGA FIFO, Pi slaved, outputs re-latched, "<4 ps" claimed, nothing independently measured
    (MANUFACTURER).
  * **Ian Canada FifoPi:** ~0.7 s RAM FIFO on its own clocks, outputs MCLK to the DAC. Ian Canada notes a DAC that
    insists on being master (e.g. HiFiBerry Pro) "doesn't work (or benefit from)" a reclocker (FORUM/designer).
  * **Pi2Design Pi2AES:** its own clocks. GoldenSound measured "AMAZING performance for a device this affordable",
    beating a $1000 Denafrips Hermes (MEASURED, link in section 2).
  * Conclusion: a well-designed Pi-based product measures among the best digital sources. The Pi itself does not limit
    jitter; the clock that times the output does.

## 10. What is measured and what is open

### Supported by measurement or controlled test

* The clock that times the conversion is the only one that matters for jitter. Interface jitter can be removed by a
  narrow PLL, an ASRC or a FIFO (DATASHEET, MEASURED).
* Sources measure differently by tens of ps of jitter, and by noise and leakage at the DAC's output. Galvanic isolation
  measurably helps where a ground loop exists (MEASURED: GoldenSound, Archimago).
* 10 MHz references made a measured DAC's jitter worse, not better (MEASURED).
* Chained reclockers do not improve on the last one (MEASURED).
* Controlled listening tests put jitter thresholds at ~10-30 ns (sinusoidal, best case) and hundreds of ns (random,
  music) (PAPER).

### Open or contested

* What femto clocks, OCXO or rubidium references, reclockers, special packet pacing and million-tap filters do for the
  sound. Each has a mechanism by which it could act: less timing error at the converter (section 4), less jitter picked up on the
  way (section 5), less disturbance on supply and ground (section 6, and [clocking models](engineering/clocking-models.md)
  for packets), a narrower transition band ([very long filters](engineering/very-long-filters.md)). The reports about the
  sound come from manufacturers and listeners, without controls. No controlled blind test was found that shows
  bit-identical sources to differ audibly into one DAC, so the question is open.

### Clicks at track starts

**The click** when I2S clocks return after a pause fits a DAC losing lock, muting, then re-locking and
releasing the mute relay (FORUM reports on Gustard chains). Keeping BCLK/LRCK running with digital silence through a
pause, instead of stopping the clocks, should avoid it. This is an untested mitigation (INFERENCE).
