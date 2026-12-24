# DSD modulators that follow the loudness

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-dsd-follow`](../../host/engine/crates/dsp-dsd-follow/src/lib.rs). Studies, dead ends and the search for the shapes: [dsd-follow-notes.md](dsd-follow-notes.md).

A [DSD modulator](dsd-compensated.md) turns music into single bits. Every bit is wrong by almost full scale; a feedback loop makes later bits pay for it, so that the error ends up above hearing. How hard the loop works is a trade. A hard-working loop is quieter and loses hold sooner when the music is loud.

Most modulators choose one setting for everything. These choose by the music: **a hard-working loop for quiet and normal passages, a calmer one the louder it gets.** Theoretically that puts the least noise where the music covers it least, and the loop holds when it is loud.

**When you want it.** You play DSD to your DAC and want peaks to +3 dBFS at the computing of one path: 8 % of a core for stereo at DSD256, 31 % at DSD1024.
**When you do not.** You want the noise to be the same at every level, or as low as it gets under a full-level tone at DSD128: see [`seven-roomy` and `seven-strong`](dsd-compensated.md). Or your DAC turns DSD straight into voltage and distorts: see [words](dsd-words.md).

## The choices

**Start: `seven-follow`**, −141 dB in the audio band with a full-level tone at DSD64, −160 at DSD256. Then:

| Your case | Take | Because |
| --- | --- | --- |
| DSD64 or DSD128 into a DAC or amplifier with a simple filter | **`five-follow`** | 4 to 7 dB less ultrasound than `seven-follow` |
| DSD256, and nothing but music up to 100 kHz | `seven-follow-wide` | −178 dB per Hz at 100 kHz, 22 dB below `seven-follow`; at DSD512 −181 at 200 kHz |
| least noise in the audio band, DSD256 and up | `seven-follow-deep` | −187 dB with a full-level tone at DSD256; 8 dB more noise at 50 kHz, 16 dB more at 100 |
| a DAC that errs at every change of the bit, DSD256 and up | `seven-twin` | 0.50 changes a bit instead of 0.69; 4 dB more noise in the audio band, 26 dB more ultrasound, a delay of 32 bits |

### Side by side

dB against a sine of 0 dBFS. "Audio" is everything wrong between 20 Hz and 20 kHz, the tone itself left out, with 997 Hz at the level named. "Ultrasound" is the noise from 40 to 100 kHz by the rule of the SACD format, which allows −20. "Core" is one core of an i9-12900K for **stereo**. In italics, for comparison, modulators of the [other page](dsd-compensated.md).

**DSD64:**

| Name | Audio, silence | −1 dBFS | 0 dBFS | +2 | +2.9 | Ultrasound | Core |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `five-follow` | −129 | −122 | −119 | −112 | −107 | −30 | 2 % |
| **`seven-follow`** | −153 | −144 | −141 | −130 | −122 | −27 | 2 % |
| `seven-follow-wide` | −138 | −130 | −128 | −115 | −107 | −24 | 2 % |
| *`seven-pair`* | −132 | −130 | −130 | clips | clips | −25 | 7 % |
| *`seven-roomy`* | −129 | −128 | −128 | −128 | −128 | −22 | 10 % |

**DSD256:**

| Name | Audio, silence | −1 dBFS | 0 dBFS | +2 | +2.9 | At 50 kHz, dB per Hz | 100 kHz | 200 kHz | Ultrasound | Core |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `five-follow` | −160 | −153 | −151 | −144 | −141 | −171 | −140 | −104 | −81 | 7 % |
| `five-follow-deep` | −191 | −184 | −182 | −175 | −171 | −167 | −134 | −104 | −81 | 7 % |
| **`seven-follow`** | −168 | −162 | −160 | −150 | −143 | −219 | −156 | −100 | −75 | 8 % |
| `seven-follow-deep` | −196 | −189 | −187 | −178 | −170 | −211 | −140 | −105 | −76 | 8 % |
| `seven-follow-wide` | −154 | −148 | −146 | −136 | −130 | −187 | −178 | −104 | −75 | 8 % |
| `seven-twin` | −165 | −158 | −156 | −145 | −138 | −155 | −101 | −78 | −49 | 9 % |
| *`seven-pair`* | −163 | −161 | −161 | clips | clips | −210 | −131 | −94 | −72 | 26 % |

At DSD512 the audio figures are 3 to 33 dB lower, at DSD1024 lower again. All rates: `cargo run --release -p dsp-dsd-follow --example follow_table -- noise 512`.

**How to read it.**

- **For comparison:** the lowest-noise DACs reach about −130 dB. From DSD256 up all figures here lie below that; the options differ in computing, headroom and ultrasound.
- **At DSD64**, up to 0 dBFS, `seven-follow` is 11 to 21 dB below `seven-pair` in the audio band, with 1 dB less ultrasound. It uses the room it has: all its notches lie below 20 kHz there.
- **The noise stays the same within 3 dB up to −3 dBFS**, silence aside. From there to +2.9 dBFS it rises by 13 to 27 dB, because the loop makes room. `seven-roomy` keeps the same noise at every level.
- **Peaks to +3 dBFS** are followed. We ran five hard signals (a steady level, two sines, a square wave, random jumps) at eleven levels from silence to +3 dBFS, 1.3 thousand million bits or more at each level for each option at DSD256: nothing was caught. At +2.9 dBFS, DSD64, DSD128 and DSD256, 16.8 million bits of each signal: nothing. Above +3 dBFS the input is clipped and counted.
- **Below full scale** a loop that is a little too bold loses hold for a moment once in thousands of millions of bits, for instance under a loud bass tone. We counted none in 26 thousand million bits for each option at DSD256, and none in 52 for `seven-follow-wide`. At DSD64 and DSD128 `seven-follow` and `seven-follow-wide` had none in 13 each; the others were not run that long there. The signals: noise with the spectrum of music and tones of 60 and 997 Hz, peaks at 0 and −2 dBFS. 26 thousand million bits are 38 minutes of DSD256 or two and a half hours of DSD64. That is a test, not a proof. To repeat it: `cargo run --release -p dsp-dsd-follow --example slips -- seven-follow 256 30 1 6`.
- **Behind a converter with a fault** `seven-twin` is where its few changes count: 5 dB less error with rises 100 ps late, 5 dB less with slow edges, 1.5 dB less with jitter, against `seven-follow` with a full-level tone at DSD256. The [words](dsd-words.md) go much further, from DSD512.

**Rates.** DSD64 to DSD2048 of both families; the deep ones and `seven-twin` from DSD256.
**Delay, memory.** No delay, `seven-twin` 32 bits. 70 kB for the tables, shared by all channels, 12 ms at the start of a stream, nothing allocated while it runs. Without AVX2, and on ARM, plain code does the same in somewhat under twice the time; the noise is the same, the bits are not.

## How it works

    level = loudest sample of late, falling slowly
    set   = the weights for this level, one of 21
    push  = music + bend(music) + sum of weight * running sum + a little noise
    bit   = +1 if push is positive, else -1
    put (music - bit) into the running sums

**One loop, made calmer.** Each option has one shape for quiet music. The louder ones are the same shape with its poles drawn towards the audio band by one factor, from 1 at −4.4 dBFS (`seven-follow-wide`: 0.97, which it has in quiet music as well) to 0.5 at +3. The notches stay.

**Why the settings can change without a click.** The error of the output is the last running sum, seen through fixed notches. This holds whatever the weights are, or were a moment ago. The weights only decide how large the sums get. So they may move while the music plays, and the notches never do.

**The bend.** A decision with two values treats loud and soft differently, which gives a small error in level and some distortion. For each of the 21 settings the code measures that once at the start and adds the opposite in front of the decision, as the [other modulators](dsd-compensated.md#the-compensation) do. It lowers the distortion of a 997 Hz tone at 0 dBFS by 4 to 19 dB at DSD256 and by 5 to 12 at DSD64. It also gives the loop more room: without it, random jumps to +2.9 dBFS at DSD64 threw `seven-follow` over 159,000 times in six seconds, with it never.

**When it is too much all the same**, the running sums from the second on are held within 4.5 times their usual size, and the calmest setting takes over. The first sum is left alone, because an error there would be heard. After a burst of six times full scale the noise is back to normal within 3 ms at DSD256 and 5 ms at DSD64.

**In silence** a loop can fall into `10101010…` or `01101001…` and stay there, dead quiet, until the music comes back and the noise with it. After 32 equal bytes in a row one bit in 256 gets a strong random push, until the pattern ends. A loop that is awake is left alone, because there the push does harm: about once in 50 million bits it threw one of the bolder loops.

**Two loops in turn.** `seven-twin` is `seven-follow` twice, one loop for the even bits and one for the odd ones. Neighbouring bits then know nothing of each other, so they differ half the time. Each loop runs at half the bit rate; the noise falls again towards half the bit rate, and its peak lies at a quarter of it.

**Eight bits at once.** Each bit needs the one before, so a loop cannot simply be spread over a vector register. But what the running sums contribute to the next eight decisions can be added up in advance; only the effect of the bits on each other is left to do in turn. That makes it as fast as it is.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Weights that follow the level, from a table | J. Yu, PhD thesis, King's College London, 1992, as told by A. J. Magrath, PhD thesis, King's College London, 1996, section 2.5.1 |
| That a louder input needs a calmer loop | L. Risbo, [PhD thesis](https://orbit.dtu.dk/files/5274022/Binder1.pdf), DTU 1994, section 6 |
| Making a loop calmer by one factor for all poles | textbook scaling of the bandwidth in the plane of the bilinear transform; how much at which level: new here, [notes](dsd-follow-notes.md#following-the-level) |
| Moving the weights and never the notches; that nothing clicks then | new here: [notes](dsd-follow-notes.md#the-loop) |
| Chain of resonators; notches at Legendre roots for DSD64 | textbook; R. Schreier, [Delta-Sigma Toolbox](https://www.mathworks.com/matlabcentral/fileexchange/19-delta-sigma-toolbox) |
| The notches' exact place on the circle with both sums delayed | new here: notes, test `weights_give_the_intended_noise_transfer_function` |
| Where the notches are | published curves of the [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/), v1, 2026, CC BY 4.0; the lower ones of the deep shapes: new here |
| Where the poles are | new here: a search that runs the code itself, [`fit.py`](../../host/engine/crates/dsp-dsd-follow/design/fit.py). Its targets are the same curves |
| Two loops in turn | textbook time interleaving without cross-coupling; that it explains the published curves: new here, [notes](dsd-follow-notes.md#two-loops-in-turn) |
| The bend | new here, as in the [other modulators](dsd-compensated.md); one for each level: new here |
| Holding the later sums on overload | P. Naus 1991, A. Thurston 1994, as told by Magrath 1996, section 2.5.1; which sums and how far: new here |
| Strong dither only while the bits repeat | new here: notes |
| Eight bits at once | textbook block form of a recursion |
| Random numbers | G. Marsaglia, "Xorshift RNGs", 2003 |

**Patents.** Known to be near: US 6,169,507 (stabilising such loops, STMicroelectronics, listed as expired 2019) and US 5,144,308 (dither against idle tones, Norsworthy). The first is not used; the second we have not read. We know of no patent that covers the rest; we did not search beyond the sources named here. This is not legal advice.

**The same job** as HQPlayer's publicly documented ASDM5 (`five-follow`), ASDM7 (`seven-follow`), DSD7 (`seven-follow-wide`), the "256+fs" versions of DSD5v2 and DSD7 (the deep ones) and AMSDM7 "512+fs" (`seven-twin`). What "adaptive" and "AM" mean there is not published; following the level and two loops in turn are our readings. Against the [published measurements](../research/hqplayer-public/hqplayer-measurements.md) at DSD128, 256 and 512:

| | Noise from 25 kHz up, mean distance | Audio band, silence to 0 dBFS, average | With two tones at 0 dBFS |
| --- | --- | --- | --- |
| `five-follow` | 1.3 to 1.9 dB | 2 dB less, 7 at DSD128 | the same, 4 dB less at DSD128 |
| `five-follow-deep` | 1.4 to 2.9 | 5 to 6 dB less | 4 dB less at DSD256 |
| `seven-follow` | 1.1 to 2.2 | 0.5 to 1 dB less | 2.5 to 4 dB more |
| `seven-follow-deep` | 1.6 to 3.8 | 7 dB less at DSD256; at DSD512 the published figures end where the measurement did | 4 dB less at DSD256 |
| `seven-follow-wide` | 0.8 to 1.5 | 0.5 to 1 dB more | 5 dB more at DSD128; the published one is unstable at the others |
| `seven-twin` | 1.6 to 2.2 | 1 dB less | 2.5 to 3.5 dB more |

Where one of them is more than 5 dB apart from the published curve, it is quieter; that is at the bottom of the notches.

## A loop that follows, or a fixed one

There are two ways to low noise with music, on two pages:

| | The loop follows the level: `seven-follow` | One fixed loop: [`seven-single`, `seven-strong`](dsd-compensated.md) |
| --- | --- | --- |
| Audio with 1 kHz at 0 dBFS, DSD64 | −141 dB | −123, −133 |
| The same, DSD256 | −160 | −161, −177 |
| Ultrasound, DSD64 / DSD256 | −27 / −75 | −23 / −66, −22 / −68 |
| Loudest peak | +3 dBFS | +1.6, +0.8 |
| Noise from silence to 0 dBFS | rises by 8 to 11 dB | the same within 2 dB |
| Time | 3.4 ns | 4.7 ns |

Few changes of the bit can be had in two ways as well: `seven-twin` here, and `seven-double` and `seven-steady` among the [words](dsd-words.md). Those two have 0.35 and 0.50 changes a bit at DSD512, 7 to 8 dB less noise in the audio band with a full-level tone, and `seven-steady` keeps the number of changes the same when the music gets louder. `seven-twin` takes two thirds of their time.

Also tried: seven more fixed loops, two of which let the dither follow the level. They gave the figures of `seven-single` and `seven-strong` within a few dB, clipped at 0 dBFS and took 11 ns, so they are not included.

## Open

- Measurements behind a real DAC. Listening comparisons: open.
- Faint tones at some steady inputs near silence, of 1/4096, 1/1024 or 1/256 exactly: up to 21 dB above the noise next to them, about −170 dB at DSD256 and −160 at DSD64 for `seven-follow`.
- A steady level of exactly 1.2 or 4/3 times full scale: `seven-follow-wide`, and at 4/3 `seven-follow`, can fall into `11110…` or `111110…` and follow it without any noise, until the level moves.
- ARM: not run.
