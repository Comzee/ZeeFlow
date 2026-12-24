# Plateau filters, and some that listen

`Status: built and measured by us` (the filters; digital measurements). Code: [`host/engine/crates/dsp-plateau`](../../host/engine/crates/dsp-plateau/src/lib.rs), those that listen in [`adaptive.rs`](../../host/engine/crates/dsp-plateau/src/adaptive.rs).

Most of these filters are fixed. Compared with the [classic sincs](classic-sinc.md) their fall is straighter: `plateau-sharp` is within 0.1 dB to 20.6 kHz and at −295 dB by 22.05, `closed-linear` to 19.8 kHz and at −208 dB.
The `tidy-` filters hear what the recording holds near that edge, and choose while playing between cutting early and keeping the treble.

**Start within this family: `plateau-sharp`**, −0.1 dB at 20.6 kHz and −100 dB from 21.7 kHz, with 1.3 ms of ringing above −60 dB (3.5 above −100) at 0.3 % of a core. Derivations and what we tried: [plateau-notes.md](plateau-notes.md).

## The choices

From 44.1 kHz to 705.6 kHz. The recording's own band ends at 22.05 kHz (Nyquist); what a filter leaves above that is an image, a mirrored copy above the audible band that the converter has to handle.

| Name | −0.1 / −3 dB at, kHz | Under −100 dB from, kHz | At Nyquist | Stopband | What sets it apart |
| --- | --- | --- | --- | --- | --- |
| `plateau-sharp` | 20.6 / 20.9 | 21.7 | −295 dB | −295 dB | 1.1 kHz from −0.1 to −100 dB, closed by Nyquist |
| `plateau-gentle` | 19.5 / 20.6 | 23.5 | −21 dB | −230 dB | 1.0 ms of ringing above −100 dB; image between 22 and 23.5 kHz |
| `plateau-medium` | 19.7 / 20.3 | 21.7 | −218 dB | −231 dB | 2.0 ms of ringing, `plateau-long` 3.5 |
| `plateau-long` | 20.1 / 20.4 | 21.2 | −300 dB | −300 dB | like `sharp`, closing 0.5 kHz earlier |
| `plateau-steep` | 20.5 / 20.5 | 20.6 | −290 dB | −290 dB | the same early close, eight times steeper and longer |
| `plateau-full` | 21.7 / 21.8 | 21.9 | −290 dB | −290 dB | the latest fall here; passes what the recording holds up to 21.7 kHz |
| `plateau-early-` | 17.7 / 18.3 | 20.0 | −290 dB or less | −290 dB or less | meant for hi-res: from 88.2 kHz the fall starts at 35 kHz, from a CD at 17.7 |
| `tidy-plateau`, clean | 18.1 / 19.0 | 21.4 | −248 dB | −267 dB | see "The filters that listen" |
| `tidy-plateau`, open | 19.9 / 20.8 | | | | |
| `tidy-steep`, clean | 18.5 / 19.2 | 21.0 | −233 dB | −229 dB | the same with a steeper fall |

Stopbands under about −290 dB are the limit of 64-bit numbers. For scale: the data sheet of a [PCM1792A converter](../research/dsp/08-dac-architecture/chip-dac-signal-chains.md) states 127 dB of dynamic range, 132 in mono.

| Name | Delay, ms | Ringing on each side above −60 / −100 / −140 dB, ms |
| --- | --- | --- |
| `plateau-sharp`, `plateau-long` | 6.3 | 1.3 / 3.5 / 4.4 |
| `plateau-gentle` | 1.5 | 0.4 / 1.0 / 1.2 |
| `plateau-medium` | 3.1 | 0.8 / 2.0 / 2.4 |
| `plateau-steep`, `plateau-full` | 51 | 5.3 / 22.7 / 32.7, 5.1 / 22.5 / 32.6 |
| `plateau-early-linear` | 3.2 | 0.7 / 1.8 / 2.2 |
| `plateau-early-mixed` | 6.1 | before 0.4 / 1.5 / 2.2, after 1.0 / 2.2 / 2.9 |
| `plateau-early-minimum` | 0.2 | before none, after 2.6 / 3.6 / 4.2 |
| `tidy-plateau` | 2.0 | 0.5 / 1.3 / 1.5 |
| `tidy-steep` | 2.0 | 0.8 / 1.3 / 1.5 |

`cargo test -p dsp-plateau -- --nocapture` prints these, and those from 88.2 kHz. There every frequency doubles and every time halves; the two `tidy-` filters have their own, gentler shape for such sources (clean: −3 dB at 30.5 and 31.0 kHz).

- **Ringing** lies at the frequency of the cut, 18 kHz and higher. What linear, mixed and minimum phase do with it is on the [classic page](classic-sinc.md#which-phase). `plateau-early-minimum` delays treble at 17 kHz by 0.5 ms against the bass, `plateau-early-mixed` by 0.1 ms.
- **All but `plateau-gentle` and `plateau-full`** close early enough to remove ringing which the recording's own filter left at 22.05 kHz.
- **Any two rates**, up or down, except that the `tidy-` filters only go up or stay. **Equal rates** pass untouched through the others; the `tidy-` filters clean there too.
- **Headroom:** loud, clipped music comes out 2.8 to 3.8 dB higher in linear phase, 4.2 dB in mixed and 5.6 dB in minimum phase; a jump overshoots by 12 to 14, 25 and 27 %.

### The ramp filters, and the other ways to be tidy

Every filter above has a second version made with another window ("How it works"). The edges are the same within 60 Hz, the ringing within 0.1 ms (0.35 ms for the two longest), and the depth is 245 dB or more. Two of them answer much sooner:

| Name | Beside | What differs |
| --- | --- | --- |
| `ramp-steep`, `ramp-full` | `plateau-steep`, `-full` | hold back 0.05 s of music instead of 0.30: 4096 samples fit the convolver's blocks, 4472 do not |
| `ramp-sharp`, `-long`, `-early-` | the same names | 8 to 10 % shorter |
| `ramp-gentle`, `ramp-medium` | the same names | 7 % longer, 21 to 24 dB deeper |
| `tidy-ramp`, `tidy-plain` | `tidy-plateau`, `tidy-steep` | 2 % shorter and 2 % longer; `tidy-plain` is 23 dB deeper |
| `tidy-plateau-fixed`, `tidy-steep-fixed` | `tidy-plateau`, `tidy-steep` | always closed: the same treble taken from every recording, nothing changes while playing, a quarter of the computing |

### What they cost

One channel; share of one core, and what one channel holds and waits for. Each channel can have its own core.

| | 176.4 kHz | 705.6 kHz | 768 kHz from 44.1 | DSD256 | Memory | Music held back at 705.6 kHz |
| --- | --- | --- | --- | --- | --- | --- |
| up to 559 samples | 0.05 to 0.06 % | 0.2 to 0.3 % | 0.5 to 0.6 % | 1.1 to 1.5 % | 0.6 to 3 MB | 16 (`-gentle`), 31 (`-medium`, `-early-`), 62 ms (`-sharp`, `-long`) |
| `plateau-steep`, `-full` | 0.1 % | 0.4 to 0.5 % | 0.8 to 1.1 % | 1.6 to 2 % | 12 to 14 MB | 0.30 s |
| `ramp-steep`, `-full` | 0.1 % | 0.5 % | 0.9 to 1 % | 2.3 to 2.6 % | 9 to 11 MB | 0.05 s |
| `tidy-`, listening | 0.4 % | 0.9 % | 1.1 % | 1.7 % | 2 to 5 MB, in stereo 5 to 7.5 MB | 21 ms, and in stereo one block of the player, 40 ms |
| `tidy-`, fixed | 0.05 % | 0.2 % | 0.5 % | 1.1 to 1.2 % | 1 to 1.5 MB | 21 ms |

Linear filters start within 12 ms, the mixed and minimum ones need 0.1 (`ramp-`) to 0.3 s. All measured on one core of an i9-12900K that was busy with other work, best of several runs, with [our convolver](convolver.md); print them with `cargo run --release -p dsp-fir-tools --example options -- cost`. Memory is for one channel alone; the program prints the share of each of two channels, which is lower, because they share the tables. Only with the listening filters is it higher: each linked channel keeps 3.7 MB for its music and its decisions. Not measured on a small ARM board or an old PC.

## How it works

With t in samples of the lower rate and u = 2t/length, each tap is `sinc(cut·t) · cos(π·spread·u/2) · I0(beta·√(1 − u²)) / I0(beta)`, scaled so that a constant keeps its level.

Without the cosine this is a [classic sinc](classic-sinc.md#how-it-works) under a Kaiser window. With it, it is the mean of two of them, whose cuts lie 2·spread/length of Nyquist apart: 2 sin a cos b = sin(a+b) + sin(a−b).
One fall follows on the other, so the sum falls evenly over a stretch where one alone is steepest at a single point: a plateau in the slope.

The **ramp** filters have the parabola 1 − c·u² in place of the cosine. Its c is not a free number: it is the one that makes the slope of the fall stationary at the middle, c = 11.37 for the beta of 32 used throughout ([derivation](plateau-notes.md#the-two-windows)). So such a filter has only a length and a cut:

| `ramp-` | sharp | gentle | medium | long | steep | full | early | `tidy-ramp`, `tidy-plain` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Length, samples | 512 | 144 | 288 | 512 | 4096 | 4096 | 256 | 176, hi-res 88 |
| Cut, share of Nyquist | 0.9535 | 0.9535 | 0.9303 | 0.9303 | 0.9303 | 0.9884 | 0.844 | 0.88, hi-res 0.725 |

| `plateau-` | sharp, long | gentle | medium | steep, full | early | `tidy-plateau` | `tidy-steep` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Length, samples | 559 | 134 | 269 | 4472 | 283 | 180, hi-res 89 | 173, hi-res 86 |

The published decay in every bin of time settles length, `beta` and `spread`, the three edges the cut. [`fit.py`](../../host/engine/crates/dsp-classic-sinc/design/fit.py), shared with the classic sincs, holds each filter against both ([all numbers](plateau-notes.md#the-two-windows)).
The phase conversion, the work in two stages and the exact arithmetic are those of the [classic page](classic-sinc.md#the-change-of-phase). The linear taps are right to 1.4·10⁻¹⁵ of full scale against 40-digit values. The two other phases of `plateau-early-` have the gain of the linear one within −190 dB below 0.4 of the sampling rate and −120 dB above, from 44.1 to 705.6 kHz; those of `ramp-early-` within −137 and −120 dB. From 96 to 48 kHz it is −157 and −87 dB for all four.

## The filters that listen

**The problem.** The last filter in many recording converters is not yet silent at Nyquist. Sound from just above is *folded* to just below, where it is out of tune with the music. A filter that falls early removes that, together with the music's own top.

**What can be known.** A folded tone is a tone like any other; nothing in the file marks it. But the sound before the converter had no edge at Nyquist. If the file's treble runs level into it, there was about as much just above, and a leaky converter folded it. If it has died away before, next to nothing was folded.

**What the filter does.** It runs a clean and an open filter of the same length and delay, and fades between them without steps ([how](plateau-notes.md#moving-gain)). The listener compares the power per hertz in the top tenth of the band (0.90 to 1.0 of Nyquist) with that below it (0.74 to 0.86):

| Treble above 14 kHz falls by | Top against reference | Opening | Folded sound left / music lost, clean | The same, open |
| --- | --- | --- | --- | --- |
| 0 dB per kHz | −0.4 dB | 0 | −48 / −5 dB | −23 / −12 dB |
| 2 dB per kHz | −7 dB | 0.02 | −60 / −9 dB | −33 / −18 dB |
| 4 dB per kHz | −14 dB | 0.70 | −74 / −15 dB | −44 / −26 dB |
| 6 dB per kHz | −21 dB | 1 | −88 / −22 dB | −56 / −35 dB |

(Noise through a model of a common converter whose filter stops at 0.58 of the sampling rate, `tidy-plateau`, against the music from 16 kHz up. [`adaptive.py`](../../host/engine/crates/dsp-plateau/design/adaptive.py) prints this and all that follows.)

- **Cleaning always loses more than it removes**, in plain energy. It pays only if folded sound counts for more than missing treble. The thresholds (clean above −10 dB, open below −20 dB) weigh it 20 to 30 dB heavier. That weighting is our choice, made because folded sound is out of tune with the music and missing treble is not; these are the two numbers to turn when you compare by ear.
- **Steady treble:** a real tone at 19.5 kHz passes at −0.0 dB when open and −7 dB when clean. A tone folded to 21.6 kHz comes out at −123 dB when clean (`tidy-steep`: below −180 dB), and at −12 dB when open.
- **Clicks** run level into Nyquist, so the filter closes for them, 24 to 46 samples after they arrive and before its middle reaches them. The output around a click is exactly that of the clean filter. It opens again after 65 to 200 ms.
- **Nothing below 16 kHz ever changes** (from 44.1 kHz) when it moves, because both states agree there, and the timing never moves, because both delays are the same.
- **Hi-res:** converter noise that rises towards Nyquist keeps it clean. Without such noise it half opens.
- **It cannot** undo folding further down, distortion, or clipping. Those lie where the music is.
- **Isolated treble** keeps the filter clean. It opens only if there is sound lower in the band too: from 4 % of the whole power fully, below 1 % not at all. So a measuring sweep gives the response of the clean filter ([why](plateau-notes.md#isolated-treble)).
- **Left and right decide together.** Each channel is heard on its own and all follow the one that most needs cleaning, sample by sample. If each had its own opening, the treble from 17 to 21 kHz would shift between the speakers whenever they differ. To know the other channel's wish, a filter works one block of the player (40 ms) later. The output does not depend on the length of the blocks, however long, or on which channel is computed first ([how](plateau-notes.md#left-and-right-together)).

The crate agrees with the slow model in `adaptive.py`, separate code, to −298 dB of full scale over two seconds of noise with a click.

**Hearing the recording first.** Another way to adapt is one setting per recording, found before it plays; then nothing changes during the music. `Plateau::lowered(strength)` moves the cut of a fixed filter down for that, by up to 0.05 of the band (0.12 from hi-res). The player has no step that hears a recording in advance, so this is
for programs that do; [the notes](plateau-notes.md#hearing-the-recording-first) have the rule we tried.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Windowed sinc, Kaiser window, sum of two sines | textbook |
| Mean of two neighbouring cuts as a window | new here; the need for it showed when a plain Kaiser window could not meet the published edges and ringing together |
| The ramp window: a parabola with no curvature at the middle of the fall; beta 32 | new here: [notes](plateau-notes.md#the-two-windows), `windows.py` |
| Length, beta, spread and cut of all but two | solved here from published curves of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (CC BY 4.0): `fit.py` |
| `plateau-steep` and `-full`: eight times `plateau-long` | [HQPlayer manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, p. 31, "8 times longer"; cut from the published −3 dB point |
| Another shape for sources from 50 kHz up | the atlas shows it for the two `tidy-` filters; the limit is the manual's, p. 27 |
| Mixed phase, 0.75 linear | the published delay varies by 245 µs, that of the minimum-phase version by 979 µs: a quarter |
| That such a filter "adapts to the source content" and is aimed at converter errors | its maker, [forum, 2026](https://community.roonlabs.com/t/261032/1447); he does not say how |
| Clean or open by the level near Nyquist; the bands, thresholds and times | new here: `adaptive.py` |
| Fading between two filters of equal delay | [our survey](../research/dsp/13-frontier-optimal-reconstruction/adaptive-and-time-varying-reconstruction.md), sections 2 and 3 |
| Sound lower in the band as a condition | new here: [notes](plateau-notes.md#isolated-treble); the mean of neighbouring samples it uses is textbook |
| Lowest value, then a smooth mean | textbook: look-ahead limiters |
| Cubic B-spline between the openings | textbook |
| Models of recording converters | data sheet figures quoted on the atlas's [method page](https://sautium.net/hqplayer/atlas/method/) |
| Published figures in the tests | Sautium atlas, CC BY 4.0 |

Choosing a filter by what the signal holds is old: [US 5,388,221](https://patents.google.com/patent/US5388221A/en) (Meitner, Gendron, filed 1992) switches on transients. A gentle fall near Nyquist against folded sound is in [US 6,337,645](https://patents.google.com/patent/US6337645B1/en) (Pflaumer, filed 1999).

They do the same job as HQPlayer's publicly documented poly-sinc-ext2 (`plateau-sharp`), -ext2-short, -medium and -long (`-gentle`, `-medium`, `-long`), -ext2-xla (`-steep`), -ext2-xl (`-full`), -ext2-hires-lp, -ip and -mp (`-early-linear`, `-mixed`, `-minimum`), poly-sinc-aclean-ext2 (`tidy-plateau`) and -aclean-xtr (`tidy-steep`).
How that program computes them is not published. Ours are fitted to public measurements of its output: from 44.1, 48, 88.2 and 96 kHz every published −0.1, −3 and −100 dB point is met within 4 Hz, and 257 of 264 ringing times to the printed 0.1 ms, the worst missing by 0.1 ms. The decay in every bin of time down to −150 dB is met within 0.05 to 0.17 dB rms in linear phase, 0.7 to 1.0 dB in the other two.

## The two windows

| | Cosine, `plateau-` | Parabola, `ramp-` |
| --- | --- | --- |
| Mean miss of the published −0.1 / −3 / −100 dB points | 0.4 / 0.7 / 0.7 Hz | 31 / 12 / 36 Hz |
| Ringing times off the printed value, of 264 | 7 | 86 |
| Numbers to choose per filter | four | two |
| Depth | 229 to 300 dB | 247 to 257 dB |

The start is a plateau filter because its points lie within 1 Hz of the measured curves on average. A new ramp filter takes two numbers. The control works while playing because a player gets its music as it plays.

## What is not known

- What the published filters adapt to, and how. Under test signals they look like fixed filters.
- How the control behaves on real recordings. It was studied on noise, tones and clicks through models of converters.
- Listening comparisons: open; both windows, and the `tidy-` filters with and without the control, are there to try.
