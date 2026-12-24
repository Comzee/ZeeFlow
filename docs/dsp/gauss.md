# Gaussian filters

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-gauss`](../../host/engine/crates/dsp-gauss/src/lib.rs). More detail, failed attempts and open questions: [gauss-notes.md](gauss-notes.md).

An upsampling filter works out the points between the samples of a recording and removes the mirror images that lie above the music. The sharper its edge, the longer it rings: a click gets a faint whistle before and after it, at the pitch of the edge.
Here the edge has the shape of the bell curve, so it closes smoothly and goes on closing until nothing is left, and the ringing dies away the same way, within a few milliseconds.

**What they are for:** any rate to any other, up and down, with ringing of 0.5 to 3 ms and an edge that closes below 22.05 kHz with CDs. **What others do differently:** for the same edge at −100 dB a Kaiser window rings a quarter shorter
([figures](gauss-notes.md#what-optimal-time-frequency-response-can-mean)); sharper edges are in [long-sinc.md](long-sinc.md).

## The choices

| If you want | Take | You pay |
| --- | --- | --- |
| **CDs. Start within this family** | `bell-long`: −0.1 dB at 20.0 kHz, −100 dB from 21.45 kHz, 0.3 % of a core | 2.4 ms of ringing on each side, above −100 dB |
| **88.2 kHz and up. Start here** | `bell-gentle-linear`: −0.1 dB at 35 kHz (at 88.2), rings 0.6 ms above −100 dB | ultrasound above 35 kHz fades |
| Less ringing with CDs | `bell-medium`, then `bell-short` | `-short` leaves 5 % of what lies at 22.05 kHz: some ultrasound reaches the DAC |
| Nothing before the click | `bell-gentle-minimum`; `-blend` lies between | longer ringing after it, twice the overshoot, high notes a little late (0.03 ms at 10 kHz, 0.4 ms at 17 kHz), and with CDs −3 dB at 18.3 kHz |
| The sharpest edge here | `bell-xlong-full` (keeps all up to 21.7 kHz), `bell-xlong-low` (ends at 20.5 kHz) | 16 ms of ringing on each side, 45 ms delay |
| Every source sample kept exactly | `bell-half`, `bell-half-short` | mirror images just above 22.05 kHz pass, and so does what the recording's converter left there |
| Less of the recording's converter | `bell-clean`, or one of its two listening forms (below) | with CDs −0.1 dB at 18.1 kHz, −3 dB at 19.1 |

**By DAC.** A delta-sigma chip has its own filter; at the highest rate it takes, that filter works furthest from the music. A DAC without a filter plays everything it gets: with `bell-short` and the two `half` filters at 44.1 kHz its amplifier gets ultrasound close to the
loudest treble, with the others it does not. **By recording.** Music that went through MP3 has a cut at 16 to 20 kHz already; a gentle filter takes little more from it.

### Sound figures, 44.1 → 705.6 kHz

Measured from the taps (`cargo run --release --example figures`). Ringing in ms above −60 / −100 / −140 dB. For 48 kHz multiply frequencies by 1.088, for 88.2 kHz by 2, and halve the times.

| Name | −0.1 / −3 / −100 dB at, kHz | At 22.05 kHz | Rings before | Rings after | Overshoot |
| --- | --- | --- | --- | --- | --- |
| `bell-short` | 19.59 / 20.68 / 23.72 | −26 dB | 0.54 / 0.89 / 1.16 | the same | 13 % |
| `bell-medium` | 19.80 / 20.34 / 21.85 | −126 dB | 0.99 / 1.72 / 2.28 | the same | 13 % |
| **`bell-long`** | 20.01 / 20.39 / 21.45 | −238 dB | 1.31 / 2.43 / 3.21 | the same | 13 % |
| `bell-xlong-low` | 20.45 / 20.50 / 20.63 | −300 dB | 5.2 / 16.1 / 23.3 | the same | 13 % |
| `bell-xlong-full` | 21.73 / 21.78 / 21.91 | −300 dB | 5.0 / 16.0 / 23.3 | the same | 14 % |
| `bell-gentle-linear` | 17.63 / 18.37 / 20.44 | −300 dB | 0.77 / 1.30 / 1.69 | the same | 12 % |
| `bell-gentle-blend` | 17.63 / 18.37 / 20.44 | −300 dB | 0.50 / 1.01 / 1.37 | 1.03 / 1.59 / 2.00 | 25 % |
| `bell-gentle-minimum` | 17.63 / 18.37 / 20.44 | −299 dB | none | 1.85 / 2.46 / 2.94 | 27 % |
| `bell-half` | 21.48 / 21.91 / 23.11 | −6 dB | 1.17 / 2.15 / 2.85 | the same | 14 % |
| `bell-half-short` | 21.21 / 21.85 / 23.62 | −6 dB | 0.85 / 1.49 / 1.94 | the same | 14 % |
| `bell-clean` | 18.13 / 19.10 / 21.80 | −118 dB | 0.61 / 1.00 / 1.30 | the same | 13 % |
| `bell-clean`, 88.2 kHz | 26.83 / 30.74 / 41.62 | −148 dB | 0.16 / 0.25 / 0.32 | the same | 11 % |

Overshoot is the peak of a jump in the music from 0 to full scale. Leave headroom before the filter: 3 dB covers these jumps, no fixed amount covers everything (a made-up worst case reaches +7 to +13 dB). For scale: one step of 24 bits is −138 dB of full scale, and −130 dB is near the noise of the quietest DACs.

### The recording's own ringing

A click recorded through a steep converter filter (flat to 21 kHz, closed at 22.05) already rings. After our filter it rings above −60 dB for so long on each side ([`07_old_ringing.py`](../../host/engine/crates/dsp-gauss/design/07_old_ringing.py)):

| `bell-half` | `bell-long` | `bell-short` | `bell-medium` | `bell-gentle-linear` | `bell-clean` | `bell-xlong-low` |
| --- | --- | --- | --- | --- | --- | --- |
| 1.69 ms | 1.33 | 1.04 | 1.01 | 0.80 | 0.63 | 5.18 |

So a filter that closes early and gently shortens an old ringing, and one that closes early and steeply replaces it by a longer one. What is known about hearing such differences: [the evidence](../research/dsp/05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md).

### Cost

One channel to 705.6 kHz, share of one core of an i9-12900K:

| | The engine's [convolver](resampling.md) | Plain sums, one stage |
| --- | --- | --- |
| `bell-short`, `-gentle-*`, `-clean` | 0.2 % | 1.4 to 2.6 % |
| `bell-medium`, `-long`, `-half` | 0.2 to 0.3 % | 2.5 to 4.1 % |
| `bell-xlong-*` | 0.4 to 0.7 % | 37 % |
| `bell-clean-follow` | not used, its taps move | 1.3 to 1.5 % |

To 352.8 kHz about half of that. Above 16 times the source rate, and from one family of rates to the other, the convolver runs [two stages](edge-sinc.md#two-stages): 6 to 10 ns a sample from 44.1 to 768 kHz, 1 to 2 ns to DSD256, and at most 17 MB for two channels at DSD2048.
Not measured on an ARM board. Tables take 25 to 500 kB, a design 0.1 to 2 ms (the two phase versions 20 ms). The filter's own delay is 0.2 ms (`-minimum`), 2 to 6 ms, or 45 ms (`-xlong`); a fast-transform engine adds its block.

## The filters that adapt

A fixed clean-up filter takes the same treble from every recording. "Adaptive" can mean two things, and both are here:

| | `bell-clean-follow` | `bell-clean` with a survey |
| --- | --- | --- |
| When it measures | while the music plays, a 10 s average | before: the whole file or a part of it |
| What it asks, 44.1/48 kHz | did the converter fold sound from above 22.05 kHz back down? | does the noise rise strongly in the last eighth of the band? |
| What it does | opens from 0.88 of Nyquist to at most 0.93 when little or nothing was folded: −0.1 dB at 19.8 instead of 18.1 kHz; stays at 0.88 when noise rises in the last quarter of the band | closes by up to one edge width, 560 Hz |
| Above 50 kHz | closes to where noise begins (files made from DSD), never touching 20 kHz | the same rule as at 44.1 kHz |
| Changes while playing | in glides of half a second per 220 Hz step, seldom | never: one filter for the whole recording |
| Made for | live streams, radio, mixed lists; DSD-born high-rate files | albums on disk, when nothing may move |
| Misled by | broken samples, one a second or more: it then stays at 0.88 | a recording that really is that bright |

In simulated 96 kHz files with DSD noise from 25 kHz on, `bell-clean` leaves the noise 8 dB lower than it was and `bell-clean-follow` 34 dB. At 44.1 kHz the two differ by up to 12 dB in what folded sound is left ([table](gauss-notes.md#what-adaptive-can-mean)). Measured on simulated recordings; real ones are still to come.
The host asks for each channel separately, so with `bell-clean-follow` left and right can choose edges up to 1.1 kHz apart, above 18 kHz. `Follow` in the code takes all channels and gives them one edge. The survey is a function for a host that can read ahead; ours does not call it yet.

## How it works

Every tap is `sinc × bell`. The bell's width σ, in samples of the lower rate, sets steepness and ringing together; the cut says where the level is −6 dB. The spectrum of a sinc is a box and that of a bell is a bell, so the edge is exactly the normal distribution curve:

`level(f) = Φ((cut − f) / w)`, w = 1/(πσ), in units of Nyquist. −0.1 dB lies 2.28 w below the cut, −3 dB 0.55 w below, −100 dB 4.26 w above.

- **σ** follows from a window of a round number of source samples and how many σ it holds on each side: 128 samples and 5.76 for `short`, 256 and 5.74 for `medium`, 512 and 8.02 for `long`, 4096 and 8 for `xlong`, 256 and 7.84 for `gentle`, 448 and 7.95 for `half`, 192 and 5.03 for `half-short`,
  160 and 6.39 for `clean` (80 and 6.42 above 50 kHz). That gives 11.1, 22.3, 31.9, 256, 16.3, 28.2, 19.1, 12.5 and 6.2. Twice the σ rings twice as long and falls twice as fast. [Why the window counts](gauss-notes.md#the-window-behind-the-width).
- **The cut** is a fraction of Nyquist. With CDs it lies 1/2 (`short`), 3/4 (`medium`, `long`, `xlong-low`) or 1/8 (`xlong-full`) of the way from 22.05 down to 20 kHz; `gentle` has 27/32 of Nyquist, `half` Nyquist itself.
- **The length** is 7.75 σ on each side, whatever the window's round number: shorter leaves a residue, longer changes nothing in 64 bits.
- **Minimum phase** is computed from this formula and not from finished taps, whose rounding errors would spoil the logarithm. The finished filter follows the formula to −287 dB; the taps agree with 40-digit arithmetic to −299 dB.
- All designs use only `+ − × ÷` and square roots, so their taps have the same bits on every machine.
- Up, down and between the 44.1 and 48 kHz families are the same code; the edge belongs to the lower of the two rates. `bell-short` offers whole multiples up only and `bell-clean` only up.
- `stages()` gives the conversion as it runs: up to 16 times the lower rate this filter alone, beyond that and at odd ratios a short second one behind it. The two forms differ by less than −225 dB on full-scale noise.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Gaussian window on a sinc | textbook; F. J. Harris's 1978 survey of windows |
| That a set of such filters is of use, the rate pairs, "1x" below 50 kHz | [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6 |
| The edge is the normal distribution | textbook: transform of a product. That the published filters have it: new here, [`01_atlas_fit.py`](../../host/engine/crates/dsp-gauss/design/01_atlas_fit.py): two printed figures predict the other two in all 44 rows |
| Cuts, windows and their ends | new here, fitted to the edges the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (CC BY 4.0) printed for four source rates: [`11_window_law.py`](../../host/engine/crates/dsp-gauss/design/11_window_law.py), within the 1 Hz they are rounded to |
| 7.75 σ; a quarter of the minimum phase in `blend` | new here: [`02_phase_and_length.py`](../../host/engine/crates/dsp-gauss/design/02_phase_and_length.py) |
| −326 dB floor of the logarithm | new here, from the published group delay: [`12_floor.py`](../../host/engine/crates/dsp-gauss/design/12_floor.py) |
| Minimum phase from the cepstrum | [Damera-Venkata, Evans, McCaslin 2000](https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf), equations 9, 16, 17 |
| Blending two phases | the SoX `rate` effect, as [our survey](../research/dsp/04-phase-time-domain-apodizing/phase-and-minimum-phase.md) describes it |
| Clean-up filter adapts to the recording | [public statement](https://community.roonlabs.com/t/261032/1447), which does not say how. Both ways of doing it are new here |
| Resting at 0.88 of Nyquist | new here: where a common converter chip folds 1 %, [`04_converter_leak.py`](../../host/engine/crates/dsp-gauss/design/04_converter_leak.py); the same number in the atlas |
| Resting at 0.725 above 50 kHz | the atlas |
| An empty last hertz proves that nothing was folded | [our survey, spectral forensics 5.1](../research/dsp/12-decimation-adc-src-quality-mqa/spectral-forensics.md) |
| Limits of the two adaptive forms | new here, tried in `06_adaptive.py`, `08_hard_signals.py`, `09_listener.py`; reasons in the [notes](gauss-notes.md#what-adaptive-can-mean) |
| Two stages at 16 times the source rate | the manual, p. 37; [the shared second stage](edge-sinc.md#two-stages) |
| Where `bell-clean-follow` splits | new here: [notes](gauss-notes.md#one-stage-or-two) |

They do the same job as HQPlayer's publicly documented poly-sinc-gauss-short, -medium, -long, -xla, -xl, -hires-lp, -hires-ip, -hires-mp, -halfband, -halfband-s and poly-sinc-aclean-gauss, in the order of the figures table. How that program does it is not published.

## Against the published figures

The [Sautium atlas](https://sautium.net/hqplayer/atlas/) prints 1,441 figures for the eleven published filters, at four rate pairs. These filters agree with 1,353 of them to the last printed digit. The rest, in one line each (more in the [notes](gauss-notes.md#what-does-not-agree)):

- The published linear filters lie one output sample off the middle of their window. That makes their group delay vary by 0.1 to 0.7 µs and moves some levels by up to 0.1 dB. Here the window is centred and the delay is the same at every frequency.
- `poly-sinc-gauss-halfband-s` ends after about 191 source samples and leaves images at −150 dB. `bell-half-short` goes on to 296 samples and leaves none above −300 dB; it holds the music back 1.2 ms longer.
- The phase versions differ in figures that depend on where the click falls between two output samples.

## Open

- Listening comparisons, and real recordings for the adaptive filters.
- The published measurements end near −170 dB. Deeper figures rest on formulas and on our own arithmetic.
- What the published adaptive filter adapts to; the measurements of it used flat test signals.
