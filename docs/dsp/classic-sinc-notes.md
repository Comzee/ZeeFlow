# Classic sinc filters: notes

The long version of [classic-sinc.md](classic-sinc.md): where the numbers come from, what we tried, and what is open. Published figures are those of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (dataset hqp-atlas v1, 2026-11-19, CC BY 4.0).

## Two sets of numbers

**What the plain names have** was read from the published decay curves, not only from three points of the response. [`fit.py`](../../host/engine/crates/dsp-classic-sinc/design/fit.py) holds a sinc under any taper against every bin of the published decay (sixteen per decade of time, down to −150 dB) and the three edges. Each filter then shows its taper:

| Response | In the code | Decay misses by, dB rms / largest | Edges by, Hz | Best of the other tapers, same figures |
| --- | --- | --- | --- | --- |
| `balanced-` | 117 samples, Dolph-Chebyshev 192.66 dB | 0.04 / 0.07 | 0.5 | Kaiser, 119.5 samples: 0.04 / 0.14, 1.4 |
| `quick-` | 71, Dolph-Chebyshev 192.66 dB | 0.04 / 0.07 | 0.4 | Kaiser, 72.3: 0.10 / 0.37, 2.6 |
| `closed-` | 207, Dolph-Chebyshev 192.66 dB | 0.04 / 0.07 | 0.5 | Kaiser, 211.4: 0.05 / 0.20, 0.9 |
| `crisp-` | 117, four cosines | 0.04 / 0.07 | 0.2 | Kaiser, 109.7: 0.82 / 5.8, 167 |
| `gentle-` | 47, four cosines | 0.04 / 0.07 | 0.7 | Dolph-Chebyshev, 46.8: 3.5 / 21 |
| `steep-` | 577, Kaiser 27.48 | 0.04 / 0.18 | 0.5 | Dolph-Chebyshev, 566.8: 0.04 / 0.18, 1.2 |
| `deep-` | 255, Kaiser 27.46 | 0.06 / 0.25 | 0.6 | Dolph-Chebyshev, 251.3: 0.05 / 0.19, 1.6 |

The curves are printed in steps of 0.13 dB, so 0.04 dB rms is as close as they can be read. A table like this shows that a formula gives the measured curve. It does not show how the measured filter is made.

- **The four cosines settle `crisp-` and `gentle-`.** Their published stopband begins at −112 dB and falls by 18 dB per octave. No Kaiser window does that: one that meets the ringing of `crisp-` misses the depth, and the other way round.
- **192.66 dB is 20·log₁₀ 2³²**, the step of a 32-bit word, and all three lengths then come out as whole samples. For the first three filters Kaiser and Dolph-Chebyshev lie within 0.1 dB of each other where the curves can be seen; whole lengths and the round depth decided it.
- **`steep-` and `deep-`** fit both tapers equally well down to −150 dB. Kaiser gives them 250 dB of depth.

**The second lengths** are Kaiser windows from the edges alone. "Trim" fixes the depth first: 200 dB, and 246 dB for `steep-` and `deep-`, because HQPlayer's author gives "> −192 dB" for the ordinary filters of this kind and "over −240 dB" for the extreme ones ([Roon forum, 2017-05-23](https://community.roonlabs.com/t/25687/18)). It then takes the shortest length at which one cut meets
the edges. "Long" goes deeper: `crisp-long-` 141 and `gentle-long-` 137 dB, `closed-long-` 216 dB.

| Response | Second length: samples, beta |
| --- | --- |
| balanced | 116, 21.27 (`-trim-`) |
| quick | 70, 21.27 (`-trim-`) |
| closed | 212, 22.9 (`-long-`) |
| crisp | 130, 14.58 (`-long-`) |
| steep | 570, 26.46 (`-trim-`) |
| deep | 252, 26.46 (`-trim-`) |
| gentle | 52, 14.15 (`-long-`) |

## The taper between two taps

The published linear filters are not quite even. Their decay before and after the peak differs by a hair, and the delay at 20 kHz of the shorter ones is printed as −0.1 to −0.3 µs instead of 0. A taper of exactly length × ratio taps explains both. That is an even number, so its middle lies between two taps, and it stands half a tap early against the sinc: 0.7 µs at 705.6 kHz.

The filters here take the mean of such a kernel and its mirror image. That has the same loudness at every frequency, is even to the last bit, and delays all frequencies alike. It is the one published figure left out on purpose.

**The window by a sum.** Dolph-Chebyshev windows are usually made by transforming a Chebyshev polynomial. At −193 dB nearly all digits cancel in that, and the ends of the window become rounding noise. The sum used here has positive terms only:

    w(n) = M c · Σ C(n−1, m) · C(M−n−1, m) · cᵐ / (m+1),   c = tanh²(acosh(10^(dB/20)) / M),   M = taps − 1

with 1 at both ends. [`reference_taps.py`](../../host/engine/crates/dsp-classic-sinc/design/reference_taps.py) compares it with the definition in 60 digits: the taps agree within 8·10⁻¹⁶ of the peak.

## Other designs we looked at

- **Another window.** The ultraspherical family at its best saves 1.2 % of the length for `balanced-` (113.1 against 114.5 samples of a Kaiser window). It takes a fourth number per filter.
- **Minimax designs** (Remez) are about 3 % shorter at 200 dB and 5 % at 120 dB with equal errors in both bands. They save more only if the passband may be less exact, and that puts [a faint pair of echoes](../research/dsp/02-fir-design-long-filters/optimal-design-methods.md) at both ends of the ringing. We took the formula, because anyone can check it.

## Other phases

The new phase follows from the logarithm of the loudness ([how](classic-sinc.md#the-change-of-phase)). Three choices decide how right it is:

- **At the output rate.** The conversion sees the taps as they run, 16 per sample from 44.1 to 705.6 kHz. A shorter grid leaves out part of the stopband, and the delay of a minimum-phase filter depends on all of it. With 4 taps per sample the treble of `balanced-minimum` at 20 kHz comes 2.7 µs less late than with 16.
- **128 transform points per tap**, up to 2²⁰. With 16 the taps were wrong by −80 to −93 dB of the peak; every doubling takes 28 dB off the error of the loudness. The test `a_longer_transform_changes_nothing` holds the result against one eight times as long.
- **106 bits for the first transform.** At −250 dB the rounding noise of 64 bits is as large as the signal, and the logarithm turns it into phase. A transform of 2²⁰ points in 106 bits would be slow, so it is cut into many short ones, each for its own set of frequencies.

**The floor.** At a zero of the stopband the logarithm is infinite, so a constant −300 dB is added in power. Its size shows in the delay: the deeper a stopband counts, the later the treble. At −300 dB five of the seven published spreads of delay from 44.1 kHz, 216 to 834 µs, are met within 0.7 µs, `closed-minimum` within 1.3 and `plateau-early-minimum` within 29 (of 979). The last would prefer −290 dB, `steep-minimum` −300; at that depth the rounding of 64-bit taps decides, and public figures cannot say more.

**How much minimum phase.** A quarter gives the published ringing of `closed-intermediate`, 0.6 / 1.3 ms above −60 dB before and after the main lobe, and the published energy before it, −32 dB:

| Share of minimum phase | Ringing above −60 dB, before / after | Above −140 dB |
| --- | --- | --- |
| **0.25** | 0.65 / 1.30 ms | 1.87 / 2.42 |
| 0.34 | 0.57 / 1.40 | 1.85 / 2.57 |
| 0.5 | 0.33 / 1.63 | 1.73 / 2.82 |

A mixed filter never quite ends. Cut to 15/16 of its length before the peak and 21/16 after it, it is wrong by less than −245 dB.

**Minimum phase needs headroom.** We found this only when we pushed music through: the ringing that a linear filter spreads over both sides adds up on one side. A full-scale step reaches 127 % instead of 113 %, loud clipped noise +5.9 instead of +3.4 dB (`options -- sound`).

## Public words, checked

- poly-sinc-xtr is five times as long as poly-sinc, says HQPlayer's author ([Roon forum, 2017-05-23](https://community.roonlabs.com/t/25687/18)): 577 / 117 = 4.9. poly-sinc-ext is of "roughly equal length to poly-sinc" ([manual 5.7.3](https://cdn.head-fi.org/a/12503835.pdf), filter table): 117 and 117. Both fit.
- "Extreme roll-off and attenuation" is what the [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6, says of poly-sinc-xtr, and it lists xtr-short as its short version. The [Sautium atlas](https://sautium.net/hqplayer/atlas/) measured 145.5 dB at Nyquist for xtr-short. For xtr it measured 34 dB there, and 100 dB only 240 Hz further.
- A ripple of 0.1000 dB in the atlas is the edge of the fall inside the measured band, not ripple. None of these filters ripples.

## Open

- The true depth of the published stopbands below about −165 dB. For `steep-` and `deep-` this also leaves the taper open.
- How the published phases are made. Minimum phase at the output rate gives their figures.
- Listening comparisons, above all between the phases.
