# Engineering notes

**Summary.** These pages answer the building questions of an upsampling player from published sources, source code and small computations: how to design and run the filters, how to dither and set levels, how to get the
same bits from every build, how to carry the samples over a network, and how to run it all on a quiet real-time system. Each page has the same parts: what is established, formulas, numbers to use, and what it means for a build. Sources have
keys in [sources.md](sources.md). How claims are graded: [index](../README.md#how-claims-are-graded). The deeper theory is in [dsp](../dsp/findings.md).

The topic pages often cite these notes under their older name, "PAPER" or "paper", with a part and a section. The parts are now these pages: **A1** [windowed-sinc.md](windowed-sinc.md) (§1), [very-long-filters.md](very-long-filters.md) (§2);
**A2** [polyphase-and-multistage.md](polyphase-and-multistage.md), [fft-convolution.md](fft-convolution.md) (§4), [apodizing-polynomial-and-nos.md](apodizing-polynomial-and-nos.md) (§5); **B** [dither.md](dither.md), [noise-shaping.md](noise-shaping.md),
[random-numbers-for-dither.md](random-numbers-for-dither.md); **C** [volume-and-gain.md](volume-and-gain.md) (§9.1 to 9.3), [headroom-and-true-peak.md](headroom-and-true-peak.md), [limiting-and-chain-order.md](limiting-and-chain-order.md) (to §9.9);
**D** [floating-point-reproducibility.md](floating-point-reproducibility.md), [math-library-reproducibility.md](math-library-reproducibility.md), [testing-for-bit-exactness.md](testing-for-bit-exactness.md); **E** the pages under Transport;
**F** [realtime-linux.md](realtime-linux.md) (§17), [kvm-tuning.md](kvm-tuning.md) (§18); **G** USB, ALSA and the Raspberry Pi; **H** [minimal-images.md](minimal-images.md), [measurement-method.md](measurement-method.md).

## The findings that change how one builds

**Filters and convolution**

1. **A million taps buy transition width, not accuracy below 20 kHz.** From 20 to 22.05 kHz at 705.6k a Kaiser design reaches 200 dB with about 4,700 taps, and is as accurate below 20 kHz as a million-tap filter. The million taps narrow
   the transition to about 9 Hz and cost about 0.7 s of delay. → [very-long-filters.md](very-long-filters.md)
2. **Kaiser's textbook β falls short at high attenuation:** 189 dB where 200 was asked. Scan β and check every table by FFT. → [windowed-sinc.md](windowed-sinc.md)
3. **Make coefficient tables once, offline, correctly rounded, and ship them with checksums.** 32-bit coefficients cap any design near −157 dB. → [very-long-filters.md](very-long-filters.md)
4. **Making a filter minimum phase by the cepstrum needs an FFT 50 to 200 times its length** to keep 200 dB. → [windowed-sinc.md](windowed-sinc.md)
5. **FFT convolution is 100 to 1,800 times cheaper than direct form for long filters,** and in double precision also more accurate. → [fft-convolution.md](fft-convolution.md)
6. **A cascade with the sharp filter first, at the lowest rate, costs 4 to 6 times less** than one stage at ×16. → [polyphase-and-multistage.md](polyphase-and-multistage.md)
7. **Upsampling is what makes a non-oversampling ladder DAC behave:** 3.17 dB of loss at 20 kHz when fed 44.1k, 0.01 dB when fed 705.6k, with the images far out of band. → [apodizing-polynomial-and-nos.md](apodizing-polynomial-and-nos.md)

**Dither, noise shaping, level**

8. **At 24 bits, dither keeps the output linear:** rounding errors become plain noise, far below hearing. Plain independent TPDF dither does this. → [dither.md](dither.md)
9. **Shaper orders above about 3 to 5 gain nothing in band at 705.6k,** and high orders send much ultrasonic noise into the DAC. → [noise-shaping.md](noise-shaping.md)
10. **A simple 32-bit random generator repeats within half an hour at these rates.** Use xoshiro256++ or PCG64 with one stream per channel. → [random-numbers-for-dither.md](random-numbers-for-dither.md)
11. **Keep the volume as an integer code** and look its gain up in a table; run-time formulas differ in the last bit between systems. → [volume-and-gain.md](volume-and-gain.md)
12. **No fixed headroom prevents overs.** Clipped loud masters reach +2.4 to +4.7 dB between samples, so a look-ahead limiter is needed, at the output rate, where samples show the true peak within 0.04 dB. → [headroom-and-true-peak.md](headroom-and-true-peak.md)
13. **The chain order follows from the arithmetic:** volume, upsampler, limiter, safety clip, dither and shaper. → [limiting-and-chain-order.md](limiting-and-chain-order.md)

**The same bits every time**

14. **A noise shaper turns the smallest difference upstream into a different file:** one changed rounding altered 78 % of the 24-bit samples. Compare builds before the shaper. → [floating-point-reproducibility.md](floating-point-reproducibility.md)
15. **Compilers fuse multiply-adds silently.** Build with `-ffp-contract=off`, and never link anything with `-ffast-math`. → [floating-point-reproducibility.md](floating-point-reproducibility.md)
16. **Math library results depend on version and processor.** Keep `sin` and `exp` out of the per-sample path. → [math-library-reproducibility.md](math-library-reproducibility.md)

**Network and clocks**

17. **When the DAC's clock is the only audio clock, the sender's pace is adjusted and no sample is ever changed.** → [clocking-models.md](clocking-models.md)
18. **32-bit stereo at 705.6k or 768k needs 45 to 54 Mbit/s,** so plan for gigabit; the CM4's Ethernet allows no jumbo frames. → [network-transport.md](network-transport.md)
19. **A pacing thread must be real-time.** Then it hits its time within microseconds, and the virtual network card becomes the largest source of delay. → [packet-pacing.md](packet-pacing.md)
20. **Packet timing on the network has a possible path to the sound,** through supply noise and the clock. Parts of that path are measured; the whole of it, from traffic to the DAC's output, is not measured yet. → [clocking-models.md](clocking-models.md)

**The systems**

21. **Real-time Linux is in the mainline kernel since 6.12,** but an isolated core must have nothing else to run. → [realtime-linux.md](realtime-linux.md)
22. **A virtual machine needs one-to-one pinning, locked huge pages and an exposed stable TSC;** a hypervisor's simple affinity setting is not enough. → [kvm-tuning.md](kvm-tuning.md)
23. **On the CM4 the USB 2.0 port is off until `otg_mode=1` is set;** 768k stereo in 32 bits fits one USB packet per microframe. → [raspberry-pi-and-nos-dac.md](raspberry-pi-and-nos-dac.md), [usb-audio-class-2.md](usb-audio-class-2.md)
24. **Accept a chain by a bit-exact digital null first,** then look for spurs at the DAC's output while the packet timing is disturbed on purpose. → [measurement-method.md](measurement-method.md)

## Pages

| Page | What is in it |
| --- | --- |
| **Filters** | |
| [windowed-sinc.md](windowed-sinc.md) | Windows, transition width, phase, coefficient precision |
| [very-long-filters.md](very-long-filters.md) | What length buys, precision of long tables, delay |
| [polyphase-and-multistage.md](polyphase-and-multistage.md) | Cost of one stage and of several |
| [fft-convolution.md](fft-convolution.md) | Block and partitioned convolution, error, FFT libraries |
| [apodizing-polynomial-and-nos.md](apodizing-polynomial-and-nos.md) | Apodizing, polynomial interpolators, ladder DACs without oversampling |
| **Words and levels** | |
| [dither.md](dither.md), [random-numbers-for-dither.md](random-numbers-for-dither.md) | Dither theory in practice; generators |
| [noise-shaping.md](noise-shaping.md) | Error feedback, order, stability, exact integers |
| [volume-and-gain.md](volume-and-gain.md) | Gain laws, ramps, smoothing |
| [headroom-and-true-peak.md](headroom-and-true-peak.md), [limiting-and-chain-order.md](limiting-and-chain-order.md) | Peaks between samples; limiters and where to put them |
| [loudness-metadata.md](loudness-metadata.md) | ReplayGain and EBU R128 tags |
| **Exactness** | |
| [floating-point-reproducibility.md](floating-point-reproducibility.md), [math-library-reproducibility.md](math-library-reproducibility.md) | Why builds differ and how to stop it |
| [testing-for-bit-exactness.md](testing-for-bit-exactness.md) | Golden vectors, property tests, what formal tools can prove |
| [flac-exactness.md](flac-exactness.md) | Decoding FLAC exactly and proving it |
| [gapless-playback.md](gapless-playback.md), [rate-changes.md](rate-changes.md) | Joining tracks; what happens when the rate changes |
| **Transport** | |
| [clocking-models.md](clocking-models.md) | Who owns the clock in a networked chain |
| [network-transport.md](network-transport.md) | Raw Ethernet, IPv6 link-local, frame sizes, resend |
| [packet-pacing.md](packet-pacing.md) | Sending on time from Linux, bare or virtual |
| [receiver-kernel-driver.md](receiver-kernel-driver.md) | Receiving in the kernel |
| [usb-audio-class-2.md](usb-audio-class-2.md), [alsa-bit-perfect.md](alsa-bit-perfect.md) | Asynchronous USB; ALSA settings |
| **Systems** | |
| [realtime-linux.md](realtime-linux.md) | PREEMPT_RT, isolation, memory, how to measure latency |
| [kvm-tuning.md](kvm-tuning.md) | A real-time guest on a hybrid processor |
| [minimal-images.md](minimal-images.md) | Yocto, A/B updates, small kernels, reproducible builds |
| [raspberry-pi-and-nos-dac.md](raspberry-pi-and-nos-dac.md) | CM3+ and CM4, I2S over HDMI, ladder DACs |
| [measurement-method.md](measurement-method.md) | Nulls, jitter tests, an acceptance plan |
| **Legal** | |
| [licences.md](licences.md), [patents.md](patents.md) | Licences of audio code; patents to know about |
| **Gaps** | |
| [open-questions.md](open-questions.md) | What each page left open, by subject |
| [reconciliation-and-gaps.md](reconciliation-and-gaps.md) | Where pages differ and what to follow; what no source gave; what was not read |
| **Sources** | |
| [sources.md](sources.md) | Every source with its key |
