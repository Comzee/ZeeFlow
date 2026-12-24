# Audio patents that may still be in force

Status and expiry are as shown by Google Patents in late 2026 (its "Active/Expired" and "Anticipated/Adjusted
expiration" fields; maintenance-fee status was not checked with the patent offices). A listed patent is a candidate to
review, not a finding that any design infringes. Patents whose priority predates ~2006 are expired by the 20-year rule
unless term-adjusted. Details per number: [I-patents] (extract) and each Google Patents URL in the References.

| # | Number | Title | Assignee (current) | Priority | Status / expiry (Google Patents) | What it covers |
|---|---|---|---|---|---|---|
| 4 | US 12,183,356 B2 (and pending US 2025/0061907 A1; JP 6700507) | Digital encapsulation of audio signals | Lenbrook (Craven, Stuart) | 2014-06-10 | Active; anticipated 2034-06-10 (pending continuation) | Short-impulse-response ("apodising"-style) down/upsampling filters; claim 1 of the B2 is an encoder downsampling filter with double zeros at aliasing frequencies and a Nyquist slope > −13 dB/oct. Pending continuation could claim decoder/upsampler sides. Earlier WO 2014/108677 (priority 2013-01-08) shows "Ceased". |
| 5 | US 11,095,304 B2 | Discrete dither | MQA Ltd (Craven, Law) | 2018-12-18 | Active; anticipated 2039-12-18 | Claim 1: one-bit word-length reduction choosing between two adjacent values with 75 %/25 % probabilities, lower noise than TPDF. TPDF dither is prior art; relevant only to "discrete"/non-TPDF dither for the last bit. |
| 6 | US 9,548,055 B2 | Doubly compatible lossless audio bandwidth extension | (Craven, Law, Stuart) | 2012-06-12 | Active; adjusted expiry 2033-08-27 | Lossless/fold-down schemes; relevant only to players that read or imitate such encodings. |
| 7 | GB 2 613 064 B (US counterpart likely US 11,889,280 B2, not verified) | Filters and filter chains | Cirrus Logic | 2021-10-05 | Active; anticipated 2042-09-22 | Tunable chain combining minimum-phase and linear-phase filter modules to trade latency, pre- and post-ringing. Relevant to a user-selectable "minimum/linear/intermediate phase" upsampler. |
| 8 | US 7,747,725 B2 | Method for transporting digital media | Audinate Holdings | 2005-04-22 | Active; adjusted expiry 2028-07-24 | Networked media transport where devices derive a local media clock synchronised to a master via a network time protocol. Relevant to designs with a network-wide master time; one where the DAC clock paces the sender has none. Family members US 8,005,939 B2, US 8,478,856 B2, US 10,097,296 B2, US 11,271,666 B2 show expired (2026). |
| 9 | US 11,019,381 B2 | Configuring receiver latency | Audinate Holdings | 2007-05-11 | Google shows "Expired - Fee Related" (anticipated 2028-05-12) | Receiver-side latency configuration for networked media; likely lapsed. |
| 10 | US 8,369,973 B2 | Efficient asynchronous sample rate conversion | Texas Instruments | 2008-06-19 | Active; adjusted expiry 2031-07-23 | ASRC in a digital audio receiver. Only relevant to a design with an ASRC. |
| 11 | US 8,782,109 B2 | ASRC using a polynomial interpolator with minimax stopband attenuation | Texas Instruments | 2010-09-10 | Active; adjusted expiry 2032-10-05 | Time-varying polyphase + polynomial interpolation (as 10). |
| 12 | US 8,849,883 B2 | Adaptive control of the decimation ratio in ASRCs | Analog Devices | 2011-03-23 | Active; adjusted expiry 2033-03-31 | As 10. |
| 13 | US 8,405,532 B1 | Asynchronous sample rate converter | Samsung Electronics | 2009-05-28 | Active; adjusted expiry 2031-04-14 | As 10. |
| 14 | US 7,876,247 B1 | Signal dependent dither | individual (S. D. Hunt) | 2007-11-29 | Active; adjusted expiry 2029-06-08 | Deciding per signal whether dither is needed when reducing bit depth. Relevant only to signal-dependent dither. |
| 15 | US 12,003,247 B2 | Noise shaper variable quantizer | STMicroelectronics | 2022-06-22 | Active; adjusted expiry 2042-10-25 | Noise-shaping loop with a scaled quantizer (hardware-oriented). Low relevance. |
| 16 | US 8,194,889 B2 | Hybrid digital/analog loudness-compensating volume control | Dolby | 2007-01-03 | Active; adjusted expiry 2029-01-06 | Relevant only to loudness-compensated (frequency-dependent) volume. |
| 17 | US 9,515,626 B2 | Digital/analogue conversion (dynamic digital + analogue gain) | Cirrus Logic | 2012-10-19 | Active; anticipated 2033-10-10 | Relevant only to volume split between digital gain and an analogue attenuator. |

Expired anchors (usable as prior art): Analog Devices US 5,475,628 A "Asynchronous digital sample rate
converter" (priority 1992-09-30, expired 2012-12-12); Gerzon/Craven "Dithered digital signal processing system"
WO 1994/003988 (priority 1992, lapsed); Craven US 6,760,451 B1 "Compensating filters" (priority 1993); Craven's 2004
JAES paper "Antialias filters and system transient response at high sample rates" itself [I-craven2004-lead]. In
Craven's inventor list there is **no patent on the 2004 apodising-filter concept itself**; the MQA-era filings (rows
4-6) are the ones still in force. Searches for receiver-clock-master audio transport with sender pacing by receiver
feedback, and for minimum-phase upsampling as such, returned no specific in-force audio patent (the queries returned
unrelated networking/SerDes and spatial-audio patents). Absence in a keyword search is weak evidence.

## What it means for a build

- Plain linear-phase or plain minimum-phase windowed-sinc upsampling, TPDF dither and classic error-feedback noise
  shaping rest on decades-old, expired art; the flagged in-force claims concern specific variants (75/25 discrete dither; tunable min/linear-phase filter chains;
  network-master clock derivation). Before shipping any of those variants, get a proper claim review.
