# Reading an FFT correctly

1. A tone's height does not depend on FFT length. The noise floor beside it does: 3 dB lower for each doubling. Never read a noise level off the floor.
2. To state noise, sum the power over a band and divide by the window's noise bandwidth.
3. ADC and DAC run on separate clocks, so our captures are never coherent. Use a window with sidelobes below the smallest line sought.
4. Averaging power makes the floor smoother, not lower. Averaging waveforms in step makes it lower.
5. A harmonic near the floor reads high, by 3 dB when it equals the noise in its bin. Subtract the neighbouring noise or lengthen the capture.

**Contents:** 1 Tone and noise scaling · 2 Windows · 3 Coherent or windowed · 4 Averaging · 5 How long to capture · 6 THD from an FFT · 7 Settings to use · 8 Mistakes

Numbers marked (e) come from `scripts/fft_practice.py` and `scripts/adc_limits.py`.

## 1. Tone and noise scaling

With the spectrum scaled so that a sine reads its rms level, white noise of total level L in band B shows per bin at

    L + 10·log10( (fs/N) · E / B )

with fs the rate, N the FFT length and E the window's noise bandwidth in bins (a) [ap-fft-noise]. For N = 2^17, a Blackman-Harris window and B = 20 kHz the
floor sits 44 dB below the true noise level at 48k, and 32 dB below at 768k (e). The same DAC, plotted at two rates, seems to differ by 12 dB.

To get noise back: sum the bin powers over the band and divide by E. To get density: divide each bin's power by E·fs/N.

## 2. Windows

| Window | Noise bandwidth, bins | Worst reading error of a tone between bins | Highest sidelobe | Use |
|---|---|---|---|---|
| none | 1.00 | 3.9 dB | −13 dB | only coherent captures |
| Hann | 1.50 | 1.4 dB | −31 dB, falling fast | general looks |
| Blackman-Harris, 4 terms | 2.00 | 0.8 dB | −92 dB | noise and lines to −90 dBc |
| flat-top | 3.8 | 0.01 dB | −93 dB | tone level |
| Dolph-Chebyshev 200 dB | 2.7 | 0.5 dB | −196 dB (−200 by design) | everything here |
| Kaiser, β = 20 | 2.6 | 0.5 dB | −156 dB | everything here |

All computed (e); the published noise bandwidths [ap-fft-noise] agree. The AES78id draft asks for sidelobes
below −140 dB with a main lobe of at most 14 bins [aes78id-draft]. That suits our work too.

## 3. Coherent or windowed

A coherent capture holds a whole number of tone periods, N·f/fs an integer, best odd so that every phase differs [ti-coherent]. Then no window is needed and each
line falls in one bin. It requires one clock for DAC and ADC. The R26 on I2S and a USB ADC have two, a few ppm apart: at 10 kHz and 1 ppm the tone moves
0.01 Hz, which is 0.03 of a bin in a 3 s capture. Without a window that alone leaks to about −50 dBc ten bins away and −90 dBc a thousand bins away,
above the lines sought here.

Two remedies: a strong window (always), or resampling the capture to the DAC's clock from a pilot tone's phase (needed for synchronous averaging).

The test files still use coherent frequencies, so that a *digital* capture can be read without a window and the tone's quantisation error does not repeat quickly.

## 4. Averaging

- **Power averaging** of K spectra leaves the noise level and shrinks its spread to 4.34/√K dB (a). With 16 averages each bin still wanders by about 1 dB; with 100, 0.4 dB.
  Dunn's example goes from 16 to 256 averages, and only then do small spurious lines stand clear [dunn-an5].
- **Synchronous averaging** adds waveforms in step. Noise falls 10·log10(K) dB, anything periodic stays. It shows only what repeats with the file.
- **Peak hold** is for finding intermittent events. Never read a level from it.
- Averaging dB values instead of powers reads noise 2.5 dB low (a).

## 5. How long to capture

*Noise change.* To see a change of D dB in a band B with three-sigma confidence, from two equal captures: T = 2·(13/D)²/B seconds.

| Change | in 1 kHz | in 20 kHz | in 100 kHz |
|---|---|---|---|
| 1 dB | 0.34 s | 0.02 s | under 0.01 s |
| 0.1 dB | 34 s | 1.7 s | 0.34 s |
| 0.02 dB | 14 min | 42 s | 8.5 s |

Statistics are therefore never the limit; gain stability is. Below about 0.05 dB the DAC's and ADC's own drift decides (f), so play A, B, A.

*Steady line.* To lift a line 10 dB above the noise in its bin, on the R26 through a Cosmos-class ADC (59 nV/√Hz), with a Blackman-Harris window:

| Line | Capture |
|---|---|
| −120 dBFS | 0.003 s |
| −130 dBFS | 0.03 s |
| −140 dBFS | 0.3 s |
| −150 dBFS | 2.7 s |
| −160 dBFS | 27 s |

The resolution needed to separate two lines sets its own minimum: about 8 bins of a strong window, so 10 Hz apart needs about 0.8 s.

This is why a DAC with a −116 dBFS noise level can still show the C19 divider's −119 dBc line at once.

## 6. THD from an FFT

Adding the power in bins 2f, 3f… also adds the noise there. Cordell shows a 10 dB error on the QA403 from a short FFT and a Hann window alone [cordell-qa403] (b). A harmonic
equal to the noise in its bin reads 3.0 dB high; 10 dB above it, 0.4 dB. Remedy: subtract the median noise of the bins around, or lengthen the FFT until each harmonic stands 20 dB clear.

THD+N needs no such care, but the tone must be removed by its true bins: with a strong window, about 8 each side.

## 7. Settings to use

| Purpose | Rate | FFT | Window | Averages |
|---|---|---|---|---|
| Tones, harmonics, IMD | 192 kHz | 2^19 (2.7 s) | Kaiser β 20 or Dolph 200 dB | 8, power |
| Audio-band noise | 192 kHz | 2^16 | Blackman-Harris 4 | 80 or more |
| Images, shaper noise | 768 kHz | 2^18 | Kaiser β 20 | 30, power |
| Sidebands near a tone | 192 kHz | 2^20 (5.5 s) | Kaiser β 20 | 4, power |

One 30 s capture serves each row.

## 8. Mistakes

- Setting a SINAD from one program against another without checking dBFS convention, bandwidth and window correction.
- Reading ADC harmonics as the DAC's. Keep the DAC's level and make the ADC one range less sensitive: harmonics that change relative to the tone are the ADC's. A converter that cancels its own harmonics at one level [es9822pro] is caught this way and not by its data sheet.
- Reading a fold as a spur. Repeat at another ADC rate: a folded line moves, a true line stays.
- Mains lines (50 or 60 Hz and multiples) read as distortion. They stay when the tone stops.
