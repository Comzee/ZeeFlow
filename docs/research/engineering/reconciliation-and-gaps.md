# Reconciliation and gaps

**Summary.** Where the engineering pages disagree with each other or with common belief, and which statement to follow; then what no source answered, and what could not be read.
Questions to be answered by measuring are in [open-questions.md](open-questions.md). *Inference* marks a conclusion that no source states.

## 1. Corrections to common assumptions

| Often said | Found | Page |
| --- | --- | --- |
| glibc's math functions changed around 2.28 | The new double-precision `exp`, `exp2`, `log` and `pow` came in **2.29**, with new `@GLIBC_2.29` symbols. 2.28 removed the old slow paths that had kept `exp`, `log`, `pow`, `sin` and `cos` correctly rounded. Results changed in both | [math library](math-library-reproducibility.md) |
| The CM4's USB is an xHCI chip behind PCIe | There is no VL805 on the CM4 or its IO board. The USB 2.0 port uses the xHCI controller inside the processor, and only with `otg_mode=1` | [Raspberry Pi](raspberry-pi-and-nos-dac.md) |
| UDP payloads are 1,472 and 8,972 bytes | Those are IPv4 figures. IPv6 at an MTU of 1,500 leaves 1,452, and the CM4 cannot send jumbo frames | [network transport](network-transport.md) |
| FFT convolution error grows as O(log N) rms | O(√log N) rms with accurate twiddle factors (Schatzman); O(log N) is the worst case | [FFT convolution](fft-convolution.md) |
| `kthread_cpus=` isolates kernel threads | Not a mainline boot parameter as of v7.4-rc5. Their placement follows `isolcpus=domain` and cpuset partitions | [real-time Linux](realtime-linux.md) |

## 2. Where the pages differ, and what is recommended

- **ALSA by memory map or by read and write.** The [kernel driver page](receiver-kernel-driver.md) suggests a UDP or TPACKET_V2 socket, a real-time thread and memory-mapped ALSA. The [ALSA page](alsa-bit-perfect.md) found that the low-latency mode of `snd-usb-audio` sets `SYNC_APPLPTR`, which makes every commit a system call anyway. Recommended: read and write access, unless a measurement shows that the memory map is better on your board.
- **Size of the receiver's buffer.** The network part, two selective resends, needs about 1 to 2 ms. A sender's worst case is about 0.5 ms when tuned; virtio outliers of about 400 µs are reported, and OSADL saw host housekeeping stalls of about 4 ms reach isolated guests. *Inference:* buffer = time for resends + the sender's worst case + 1 ms for USB service + a margin. That puts a first target at 3 to 5 ms, plus room for a 4 ms stall if the host is not tuned for real time. Set the final figure from `timerlat` runs on your own system.
- **Order of the noise shaper.** Orders above 3 to 5 gain nothing in the audio band at 705.6k and send much ultrasonic energy into the DAC ([noise shaping](noise-shaping.md)). Matching a reference bit for bit still means using the reference's order; with exact integers a high order is cheap and repeatable. For a default of your own, measure the DAC at orders 3, 5, 9 and 15 first ([measurement](measurement-method.md)).
- **FFT convolution against exact bits.** It is cheaper and more accurate than direct form, but it reproduces a reference only with the same FFT algorithm, block size, twiddle bits and order of operations. *Inference:* if the reference runs a stage in direct polyphase form, a bit-exact port must too, and FFT convolution is only for a mode that need not match.
- **Headroom for the shaper.** 1.5·2^N steps and 1.5 steps times the sum of the noise transfer function's absolute coefficients are the same bound, because that sum is 2^N for a plain Nth-order difference shaper.
- **A/B start on the CM3+.** Raspberry Pi's documentation says that all models support tryboot; a maker of update tools says the CM3+ boot ROM complicates it. Unresolved: test it on the board, and fall back to U-Boot's boot counter.
- **Ethernet on the CM3+.** The module has none. The carrier board's network chip shares the one USB 2.0 port with the DAC. 768k in 32 bits is about 6.1 MB/s of audio each way on a 480 Mbit/s bus. *Inference:* it fits, but the contention and the `dwc_otg` interrupt handling make the CM4 the better receiver.

## 3. Facts no source gave

- Any measurement of Ethernet packet timing against spurs or jitter at a DAC's output. There are leads only: a blog's 8 kHz USB microframe tone at −102.5 dB (about −118 dB with optical isolation), and security research on cables that radiate with the traffic.
- Why many ladder DACs accept up to 1.536 MHz, and which analogue filters follow them.
- A survey of true peaks in commercial releases. The +2.4 to +4.7 dB used here comes from models of clipped masters.
- A hearing threshold for zipper noise, and a standard length for volume ramps; 5 to 50 ms is common practice.
- A DAC chip's datasheet that states the headroom of its interpolator.
- A controlled test that isolates ringing at 20 kHz and above, with music, from every other difference.
- Whether `dwc_otg` supports several isochronous transactions per microframe, and how it behaves under PREEMPT_RT.
- Whether the CM4's network chip or an Intel i210 stamps the arrival time of *every* packet in hardware.
- Whether the patches for larger frames and XDP on the CM4's network driver have been merged.
- Whether a statically linked glibc still chooses its fused multiply-add versions at start, and whether old symbol versions run different arithmetic.
- How often the thermal interrupts of a hybrid Intel processor reach isolated cores.
- How DeltaWave aligns two recordings. Treat its numbers as indicative.

## 4. Sources not read, or read second-hand

| Subject | Not read in the original | Used instead |
| --- | --- | --- |
| Filters | Kaiser 1974, Bellanger's book, Schatzman 1996 (abstract only), Farrow 1988, Unser on B-splines, Higham 1993 | library sources, lecture notes, later papers that quote them |
| Multistage | Crochiere and Rabiner 1975 | their tutorial of 1981, partly from a scan |
| Dither and shaping | Gerzon and Craven 1989, Wannamaker 1992, Lipshitz and others 1991, Lee 1987, Risbo 1995 | theses and SoX's source; that SoX's nine coefficients are Wannamaker's is often said and not checked |
| Level | McNally 1984, Lund 2006 (slides only), Zölzer's *DAFX* | later sources; the EBU test signals were synthesised |
| Hearing | Reiss 2016, Preis and Bloom 1984 (abstracts only) | later reviews |
| Standards | AES17-2020, AES67-2018, IEEE 1722, 802.1AS, 802.1Qav, SMPTE RP120, IEC 60268-3, USB Audio Data Formats 2.0 | open implementations, vendor guides, the Linux parser |
| Hardware | LAN7515 and AD1862 datasheets, Analog Devices MT-014 and MT-015 | kernel sources, the PCM1704 datasheet, derivations made here |
| Licences | libsoxr, glibc and CRlibm at their first homes; LLVM libc not confirmed | mirrors |
| Patents | fee status at the patent offices | Google Patents; none of this is legal advice |

The [signal processing topics](../README.md#the-signal-processing-topics) were researched later and read several of these in full; where a page there and a page here differ, follow the later one.
