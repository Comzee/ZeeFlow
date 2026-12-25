# Loudness: notes

What we found out beyond [loudness.md](loudness.md). Scripts are in [`host/engine/crates/dsp-loudness/design`](../../host/engine/crates/dsp-loudness/design). In this order they make every figure here, with two processes:

| Script | What it answers | Time on a shared i9-12900K |
| --- | --- | --- |
| `hearing.py` | can the ear models and the tables be trusted? | 9 s |
| `needs.py /tmp/needs.npz` | which gain does each kind of music need, by each view? | 1 min 45 s, 3 to 5 min while other things ran: four ear models, 48 cases, six volumes, each solved by itself |
| `fit.py /tmp/needs.npz` | which filters come nearest, and what is the loss? | 12 s |
| `law.py` | the curve, its phase, the digital filters | 40 s |
| `compare.py /tmp/needs.npz` | against nothing, the older shelves, common practice, the best fixed curve | 60 to 90 s |

## The ruler

All tables were written down from memory: ISO 226 (2003 and 2023), the Moore and Glasberg model (ANSI S3.4, ISO 532-2), Zwicker's (ISO 532-1, DIN 45631). They are checked against each other and should not be trusted beyond that:

- **The tables fit together.** The threshold of ISO 226 seen through the outer and middle ear of the model has to be one number from 500 Hz up. It is, within 0.2 dB (2.2 to 2.4 dB) at 15 frequencies. A slip of a decibel in one entry would show.
- **The two editions of ISO 226** differ by 0.32 dB at most from 20 to 80 phon. The new exponents come with a new exponent of loudness (0.300 in place of 0.25), and the two changes cancel. Which edition is used does not matter here.
- **Both models give tones too little bass change.** From 80 to 40 phon the published Moore model asks for 6 dB less at 50 to 100 Hz than ISO 226:2023, Zwicker's for 5 dB less. Both therefore got a map of level at each frequency that makes their tones follow the standard. With it they are within 0.2 dB (Moore; 6 dB off at 25 Hz, where the model ends) and 1.1 dB (Zwicker, at 31.5 Hz; elsewhere 0.4).

The four views in all tables are: Moore with that map, Moore as published, Zwicker with the map, and a fourth that adds up nothing: each band by itself is a tone at the phons of ISO 226. The first two follow the sound in time as Glasberg and Moore (2002) do, by the spectrum of each moment.

Tried first: free exponents at each place of the ear, fitted to ISO 226. In the bass they came out negative, which means nothing. Dropped.

## What "balance" means

A band is in balance if its share of the whole loudness is the one it had at the right volume. What is left over is told as a gain: how many dB that band has too much or too little, by how fast its loudness grows with level. Everything is held against 500 Hz to 2 kHz. A band counts by the root of its share; one under 0.2 % of the largest counts nothing. A band that has fallen silent can be short by no more than what the volume took from it.

The other possible meaning is that every band should go down by the same number of phons, as single tones of equal loudness do. This is what the contours give:

| Error against the contours for 80 phon, dB rms, 20 Hz to 12.5 kHz | 10 dB down | 20 | 30 | 40 |
| --- | --- | --- | --- | --- |
| nothing | 1.41 | 2.80 | 4.16 | 5.48 |
| shelves of `dsp-tone` | 0.30 | 0.61 | 0.92 | 1.26 |
| this | 0.98 | 1.83 | 2.66 | 3.51 |
| of that at 8 and 10 kHz | +1.6, +2.1 | +3.8, +4.3 | +5.9, +6.0 | +7.8, +7.4 |

For music we take the first meaning. In a tone of 80 phon at 10 kHz and one of 80 phon at 1 kHz the ear works in the same range. In music the treble is near the threshold and the middle is not, and there loudness falls faster. That is no matter of frequency: it would hold for a soft tone at 1 kHz too. **The two meanings part in the treble only**, and a listening test would settle it.

## What music needs

Gain in dB, 20 dB down, mean over the views, three listening levels (70, 78, 86 dB SPL) and two variants of each piece:

| | 40 Hz | 63 | 100 | 160 | 250 | 400 | 630 | 1 k | 1.6 k | 2.5 k | 4 k | 6.3 k | 10 k | 14 k |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| pop | 9.0 | 7.0 | 4.4 | 2.7 | 1.4 | 0.3 | −0.3 | −0.2 | −0.4 | −1.4 | −1.0 | 1.8 | 5.2 | 8.4 |
| dance | 8.6 | 6.8 | 4.7 | 3.1 | 1.7 | 0.5 | −0.2 | −0.3 | −0.1 | −1.0 | −0.9 | 1.8 | 5.0 | 7.9 |
| rock | 11.8 | 9.0 | 5.7 | 3.2 | 1.6 | 0.7 | 0.1 | −0.2 | −0.4 | −1.3 | −0.7 | 2.0 | 5.8 | 9.5 |
| orchestra | 13.9 | 10.4 | 6.9 | 3.9 | 1.8 | 0.2 | −0.4 | −0.2 | 0.0 | −0.4 | 0.3 | 3.6 | 7.9 | 12.0 |
| jazz | 10.8 | 8.3 | 4.9 | 2.5 | 1.1 | 0.0 | −0.5 | −0.3 | −0.4 | −1.2 | −0.6 | 2.3 | 5.7 | 8.9 |
| singer | 14.5 | 10.7 | 6.2 | 3.1 | 1.4 | 0.4 | −0.2 | −0.2 | −0.1 | −0.6 | 0.3 | 3.4 | 7.2 | 10.9 |
| speech | 15.0 | 11.3 | 7.2 | 3.9 | 1.7 | 0.1 | −0.4 | 0.0 | 0.1 | −0.3 | 0.5 | 2.9 | 5.6 | 8.0 |
| organ | 11.3 | 8.4 | 5.4 | 3.0 | 1.3 | 0.2 | −0.5 | −0.2 | 0.1 | 0.0 | 1.3 | 5.1 | 9.9 | 14.3 |
| **mean** | 11.0 | 8.4 | 5.5 | 3.1 | 1.5 | 0.3 | −0.3 | −0.2 | −0.2 | −0.8 | −0.2 | 2.7 | 6.1 | 9.2 |
| tones (ISO 226) | 8.7 | 7.5 | 6.0 | 4.6 | 3.1 | 1.8 | 0.7 | 0.0 | −0.6 | −0.7 | −0.8 | −0.5 | 1.4 | 3.0 |

- **Less than tones from 100 to 630 Hz**, by 0.5 to 1.6 dB. Loud bands beside a band fill it in the ear. Boost there by the contours, and voices get thick: the same was found by ear for the patent of 1982.
- **As much or more below 60 Hz, and more above 5 kHz**, because these bands are near the threshold.
- The kinds differ by 2 to 4 dB in the same place, one view from the next by 2 to 3 dB in the bass (the published Moore model wants least). No fixed curve can be nearer than that.
- Another start of the search gives the same answer within 0.4 dB.

## The filters, and what was left out

Each of these was given its best corners, and its best gains at every volume, with the largest sample in mind. "Room" is the ceiling over the right volume:

| Filters beside the plain way | rms, dB, no room | 6 dB of room | |
| --- | --- | --- | --- |
| one low-pass, one high-pass | 1.19 | 1.16 | the skirt of the high-pass reaches down to 1 kHz |
| low-pass, two high-passes in a row | 0.89 | 0.84 | opposite in phase below their corner: 1.5 dB less at 3 kHz, 20 dB down, where music asks for 0.8 less |
| two low-passes, one high-pass | 1.14 | 1.14 | the second low-pass is hardly used |
| two low-passes, two high-passes in a row | 0.82 | 0.82 | 0.02 to 0.08 dB for one more filter |
| **low-pass, two high-passes in a row and a fifth of the first** | **0.77** | **0.69** | costs nothing: the first is there anyway |

Then the free gains were replaced by two slopes in dB of drop:

| Corners, share of the first | rms, dB | Worst signal over the right volume | A tone gets louder on the way down |
| --- | --- | --- | --- |
| 30 Hz, 10 kHz, 0.2 | 0.68 | 6.3 dB | by up to 0.05 dB per 0.25 dB |
| 30 Hz, 9 kHz, 0.2 | 0.69 | 5.6 | by up to 0.01 dB |
| **30 Hz, 8 kHz, 0.2** | **0.72** | **4.9** | never |
| 30 Hz, 6 kHz, none | 0.82 | 3.7 | never |

8 kHz is the highest corner with which no tone ever rises, and 0.04 dB from the best. The slope of the low way is limited near the right volume for the same reason: l may not be more than what brings 0 Hz back to where it was, 10^(d/20) − 1 at a drop of d dB.

Also dropped:

- **A closed formula with an exponent for each filter's gain:** 1.06 dB, worse than two straight slopes.
- **The right volume itself as the ceiling**, so that no signal at all could pass it: 10 dB down the error is 0.92 in place of 0.60. The boost is missing where people listen most, to protect from a signal nobody has. The real ceiling is the output's.
- **Shelves that are designed anew for each volume**, with a fade from the old to the new, as in `dsp-tone`. Two filters run during each fade, the volume has to wait for the boost to leave, and the safety is a promise that the program has to keep.
- **A filter driven by the music.** It would fit each piece better and change the mix with every bar; and there are patents on it.

## Digital filters

Each is y = b₀x + b₁x₋₁ + p·y₋₁ with b₀ + b₁ + p = 1 and none of them negative. So its impulse response is positive and sums to 1 at every rate, and the sum of the upper way is known in closed form ([`curve.rs`](../../host/engine/crates/dsp-loudness/src/curve.rs)). A test holds it against the filters themselves at 122 rates from 32 kHz to 12.3 MHz, to 10⁻⁹.

Three small corrections in p and b₁ were fitted to bring the response near the analog one: two starts, one answer. The largest distance to 20 kHz: 0.33 dB at 44.1 kHz, 0.29 at 48, 0.10 at 96, 0.03 at 176.4. Below 32 kHz the part refuses.

A filter's memory below 10⁻⁶⁰ is set to zero every 64 samples, counted from the start and not from the block, so silence costs nothing extra and blocks of any length give the same bits. Samples over +12 dBFS count as +12 dBFS in all three ways. Without that a damaged sample of 10³⁰⁰ would come out as a click at full scale at any volume, and ring in the low filter for seconds.

## Phase and pitch

| Down | Largest turn | Where | 150 Hz to 4 kHz |
| --- | --- | --- | --- |
| 10 dB | 31° | 53 Hz | 21° |
| 20 dB | 44° | 71 Hz | 37° |
| 40 dB | 60° | 6.2 kHz | 52° |

Both channels turn alike, so the image stays. While the volume moves by 1 dB, a tone turns by 3.6° at most in 100 ms, which is 0.25 Hz at the steepest moment; 40 dB at once is 4.1 Hz for a moment, while its level changes by 40 dB.

## How loud it is as a whole

By BS.1770 the music is 1.4, 3.4, 5.2, 6.8 dB louder with loudness on than off at 10, 20, 30, 40 dB down (mean of eight kinds; most: 3.3, 6.8, 9.4, 11.4, for dance music with its deep bass; least: 0.4, 1.3, 2.4, 3.5, for the orchestra). Two things follow. In a comparison by ear, turn the version with loudness down by that much, or it will win for being louder. And the volume in dB says less about loudness than it did.

## Is it really safe?

The proof is in [loudness.md](loudness.md#why-it-cannot-be-too-loud).

The hardest test builds the worst signal there is: it measures what every single past sample does to the output at one moment, in the middle of random moves of the volume, and gives each the sign that hurts most. It gets to more than 95 % of the ceiling, and never over it.

## In the engine

- **The interface** is one trait, `VolumeStage`, and one small struct, `Level`: the volume, the reference, the ceiling. The three always travel together, so a stage can never know one without the others. A program registers one stage; the core uses it in place of its own gain while a reference is set.
- **Off is off:** without a reference the core's own gain works as before, to the bit.
- **How loud a block can be** stands in its record in the ring twice: the gain of the volume, and what full scale can have become with bass and treble. A guard looks at both, of all that is sent, waiting, held by a process behind the volume, and still to be made. The host refuses it with `retryable` until they are under it.
- **A move is longer than the core's own**, 100 ms, and up to eight overlap. After a knob that went up and down at once the loudest moment can still be to come, and louder than both the start and the goal. So the stage itself tells the most that can come.
- **The end of the music and a quick pause** let the low filter ring out, up to 0.1 s.
- The volume that is right is kept per output and over a restart, like the other sound choices.

## Patents

We made no legal search. What we know, partly from [our survey](../research/dsp/11-level-headroom-eq-convolution/volume-loudness-normalisation.md): US 4,490,843 (Bose, filed 1982, granted 1984) is expired. US 8,090,120 (Dolby) and US 9,391,579 (DTS) are probably in force; both let the measured loudness of the running signal set the correction. This part has no such measurement: two fixed filters and gains that follow from the volume setting.
