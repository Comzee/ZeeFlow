# Classic sinc filters: notes

The long version of [classic-sinc.md](classic-sinc.md): where the numbers come from, what we tried, and what is open. Published figures are those of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (dataset hqp-atlas v1, 2026-11-19, CC BY 4.0).

## Two sets of numbers

With three free numbers a Kaiser window passes through the published −0.1, −3 and −100 dB points within 1 Hz, for all seven responses. That shows that a Kaiser window can do the job, not that the published filters are made with one.

- **Shortest length.** Fix the depth first: 200 dB, and 246 dB for `steep-` and `deep-`, because HQPlayer's author gives "> −192 dB" for the ordinary filters of this kind and "over −240 dB" for the extreme ones ([Roon forum, 2017-05-23](https://community.roonlabs.com/t/25687/18)). For `crisp-` and `gentle-` the published images set it: 122 and 114 dB. Beta follows from the depth by a known rule. Then take the shortest length at which one cut meets all published points at once, and among
  the near ones that with the best ringing times. The cuts as shares of the lower rate: 0.4767 (balanced, crisp), 0.4652 (quick, closed), 0.4941 (steep), 0.4700 (deep), 0.4310 (gentle).
- **Best fit.** Solve for all three numbers, then round the length to a convenient one and move beta so that the points stay.

| Response | Solved: cut, length, beta | Shortest length: length, beta | Best fit: length, beta |
| --- | --- | --- | --- |
| balanced | 21,026 Hz, 119.9, 22.99 | 116, 21.27 (`-trim-`) | **120, 23.0** |
| quick | 20,513 Hz, 72.8, 23.04 | 70, 21.27 (`-trim-`) | **72, 22.55** |
| closed | 20,512 Hz, 214.5, 23.42 | **203, 21.27** | 212, 22.9 (`-long-`) |
| crisp | 21,024 Hz, 118.6, 12.41 | **120, 12.55** | 130, 14.58 (`-long-`) |
| steep | 21,792 Hz, 563.7, 26.41 | 570, 26.46 (`-trim-`) | **584, 28.1** |
| deep | 20,723 Hz, 258.1, 28.08 | 252, 26.46 (`-trim-`) | **256, 27.6** |
| gentle | 18,998 Hz, 47.6, 12.40 | **46, 11.67** | 52, 14.15 (`-long-`) |

Bold ships under the plain name.

**One filter, two depths.** The published `crisp-` filter is 114 dB down at the images from 44.1 kHz, but 145 dB from 88.2. No Kaiser window does both. With 120 samples the images are at −129 and −141 dB, with 130 at −146 dB and lower; 123 samples would meet the deeper value but miss 14 published figures instead of 6. So there are two:
`crisp-linear` for the ringing, `crisp-long-linear` for the depth. `gentle-` is the same story, with −116 and −137 dB. For the other five the two sets differ below −146 dB.

## Other designs we looked at

- **Another window.** The ultraspherical family at its best saves 1.2 % of the length for `balanced-` (113.1 against 114.5 samples). It takes a fourth number per filter; we stayed with three.
- **Minimax designs** (Remez) are about 3 % shorter at 200 dB and 5 % at 120 dB with equal errors in both bands. They save more only if the passband may be less exact, and that puts [a faint pair of echoes](../research/dsp/02-fir-design-long-filters/optimal-design-methods.md) at both ends of the ringing. We took the formula, because anyone can check it.

## The change of phase

**What goes wrong.** We compared taps, not loudness, and that made the difference: in ordinary 64-bit arithmetic the loudness of a converted filter looks perfect while its taps are wrong by −120 to −160 dB.

| Way | Loudness error | Taps against a wider calculation |
| --- | --- | --- |
| 64 bits, lift 20 dB under the stopband | below −225 dB, `gentle-` −146 | −163 dB at 200 dB of depth, −127 at 246 |
| 64 bits, lift, and the logarithm smoothed by a 97-tap filter along the frequencies | below −280 dB | not known: it was checked by loudness and by counting zeros |
| **first transform in 106 bits, lift 6 dB under the stopband** | −205 dB or better (`gentle-` −120), below 20 kHz −214 (`gentle-` −135) | −314 dB |

**The lift.** Largest sample outside the taps that the filter should fill, `balanced-minimum` on a grid of 8 per sample:

| Lift under the stopband | 2¹⁶ points | 2¹⁸ | 2²⁰ |
| --- | --- | --- | --- |
| none | −73 dB | −88 | −102 |
| 0 dB | −118 | −200 | −209 |
| 6 dB | −139 | −175 | −203 |
| 20 dB | −84 | −126 | −174 |

Too high a lift fills the stopband, too low a one needs an endless transform. Smoothing works too, if the smoother is long enough: 63 taps damaged the passband (−177 dB), 97 did not (−290 dB).

A lift can also be put into the filter itself: raise the middle tap a little, and the whole spectrum moves up until it has no zeros left. That is exact and needs no added power, but costs depth: 222 become 201 dB for `balanced-`.

**The grid.** The curve is computed on 4 points per sample. For `gentle-minimum`, 2 points let sound at −94 dB come before the start; 4, 8 and 16 give −116 to −119.

**How much minimum phase.** A quarter gives the published ringing of `closed-intermediate`:

| Share of minimum phase | Ringing above −60 dB, before / after | Above −140 dB |
| --- | --- | --- |
| **0.25** | 0.65 / 1.30 ms | 1.87 / 2.42 |
| 0.34 | 0.57 / 1.40 | 1.85 / 2.57 |
| 0.5 | 0.33 / 1.63 | 1.73 / 2.82 |

The published times are 0.6 / 1.3 and 1.9 / 2.4 ms. A mixed filter never quite ends. Cut to half its length before the peak, it is wrong by −161 dB; three quarters before and seven eighths after give −207 dB or better.

**Minimum phase needs headroom.** We found this only when we pushed music through: the ringing that a linear filter spreads over both sides adds up on one side. A full-scale step reaches 127 % instead of 113 %, loud clipped noise +5.9 instead of +3.4 dB (`options -- sound`).

## Public words, checked

- poly-sinc-xtr is five times as long as poly-sinc, says HQPlayer's author ([Roon forum, 2017-05-23](https://community.roonlabs.com/t/25687/18)): 564 / 120 = 4.7. poly-sinc-ext is of "roughly equal length to poly-sinc" ([manual 5.7.3](https://cdn.head-fi.org/a/12503835.pdf), filter table): 119 against 120. Both fit.
- "Extreme roll-off and attenuation" is what the [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6, says of poly-sinc-xtr, and it lists xtr-short as its short version. The [Sautium atlas](https://sautium.net/hqplayer/atlas/) measured 145.5 dB at Nyquist for xtr-short. For xtr it measured 34 dB there, and 100 dB only 240 Hz further.
- A ripple of 0.1000 dB in the atlas is the edge of the fall inside the measured band, not ripple. None of these filters ripples.

## Open

- Why the published `crisp-` and `gentle-` filters have a stopband of another shape than a Kaiser window's.
- The true depth of the published stopbands below about −165 dB, and how the published phases are made.
- Listening comparisons, above all between the phases.
