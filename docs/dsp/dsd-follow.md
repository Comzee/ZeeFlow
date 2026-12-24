# DSD modulators that follow the loudness

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-dsd-follow`](../../host/engine/crates/dsp-dsd-follow/src/lib.rs). Studies, dead ends and the search for the shapes: [dsd-follow-notes.md](dsd-follow-notes.md).

A [DSD modulator](dsd-compensated.md) turns music into single bits. Every bit is wrong by almost full scale; a feedback loop makes later bits pay for it, so that the error ends up above hearing. How hard the loop works is a trade. A hard-working loop is quieter and loses hold sooner when the music is loud.

Most modulators choose one setting for everything. These choose by the music: **a hard-working loop for quiet and normal passages, a calmer one the louder it gets.** Theoretically that puts the least noise where the music covers it least, and the loop holds when it is loud.

**When you want it.** You play DSD to your DAC and want peaks to +3 dBFS at the computing of one path: 10 % of a core for stereo at DSD256, 40 % at DSD1024.
**When you do not.** Your DAC or amplifier filters little and you play DSD64 or DSD128: most of the modulators [with several paths](dsd-compensated.md) have 3 to 9 dB less of it at DSD64, and more than that at DSD128. Or your DAC turns DSD straight into voltage and distorts: see [words](dsd-words.md).

## The choices

**Start: `seven-follow`**, −143 dB in the audio band with a full-level tone at DSD64, −162 at DSD256. Then:

| Your case | Take | Because |
| --- | --- | --- |
| DSD64 or DSD128 into a DAC or amplifier with a simple filter | **`five-follow`** | 5 to 10 dB less ultrasound than `seven-follow` |
| DSD256, and nothing but music up to 100 kHz | `seven-follow-wide` | −177 dB per Hz at 100 kHz, 21 dB below `seven-follow`; at DSD512 the same at 200 kHz |
| the least computing | `seven-follow-wide`, `seven-follow-deep` | 3.5 instead of 4.4 ns a bit |
| least noise in the audio band, DSD256 and up | `seven-follow-deep` | −192 dB with a full-level tone at DSD256; 14 dB more noise at 50 and 100 kHz |

### Side by side

dB against a sine of 0 dBFS. "Audio" is everything wrong between 20 Hz and 20 kHz, the tone itself left out, with 997 Hz at the level named. "Ultrasound" is the noise from 40 to 100 kHz by the rule of the SACD format, which allows −20. "Core" is one core of an i9-12900K for **stereo**. In italics, for comparison, modulators of the [other page](dsd-compensated.md).

**DSD64:**

| Name | Audio, silence | −1 dBFS | 0 dBFS | +1.5 | +2.9 | Ultrasound | Core |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `five-follow` | −131 | −125 | −123 | −118 | −112 | −27 | 2 % |
| **`seven-follow`** | −154 | −146 | −143 | −136 | −128 | −22 | 2 % |
| *`seven-pair`* | −132 | −130 | −130 | −129 | clips | −25 | 7 % |
| *`seven-roomy`* | −129 | −128 | −128 | −128 | −128 | −22 | 10 % |

**DSD256:**

| Name | Audio, silence | −1 dBFS | 0 dBFS | +1.5 | +2.9 | At 50 kHz, dB per Hz | 100 kHz | 200 kHz | Ultrasound | Core |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `five-follow` | −159 | −154 | −152 | −147 | −142 | −172 | −145 | −107 | −79 | 10 % |
| `five-follow-deep` | −181 | −180 | −179 | −177 | −171 | −163 | −132 | −102 | −70 | 8 % |
| **`seven-follow`** | −171 | −165 | −162 | −156 | −148 | −222 | −156 | −102 | −70 | 10 % |
| `seven-follow-deep` | −196 | −193 | −192 | −186 | −181 | −208 | −142 | −101 | −71 | 8 % |
| `seven-follow-wide` | −154 | −151 | −149 | −144 | −136 | −190 | −177 | −104 | −69 | 8 % |
| *`seven-pair`* | −163 | −161 | −161 | −160 | clips | −210 | −131 | −94 | −72 | 26 % |

At DSD512 the audio figures are 4 to 33 dB lower, at DSD1024 lower again. All rates: `cargo run --release -p dsp-dsd-follow --example follow_table -- noise 512`.

**How to read it.**

- **For comparison:** the lowest-noise DACs reach about −130 dB. From DSD256 up all figures here lie below that; the options differ in computing, headroom and ultrasound.
- **At DSD64**, up to 0 dBFS, `seven-follow` is 13 to 22 dB below `seven-pair` in the audio band, for 3 dB more ultrasound. It uses the room it has: all its notches lie below 20 kHz there.
- **The noise rises with the level**, by 2 to 11 dB from silence to full scale and 9 to 15 more to +2.9 dBFS. With `seven-follow` it never rose above −128 dB. `seven-roomy` keeps the same noise at every level.
- **Peaks to +3 dBFS** are followed. At +2.9 dBFS we ran 16.8 million bits each of a steady level, two sines, a square wave and random jumps, at DSD64, DSD128 and DSD256. Nothing was clipped or caught, except `five-follow-deep` three times at DSD256; up to +1.6 dBFS it was clean too. That is a test, not a proof. Above it the input is clipped and counted.

**Rates.** DSD64 to DSD2048 of both families; the deep ones from DSD256, `seven-follow-wide` from DSD128, because at DSD64 it would break the rule for ultrasound.
**Delay, memory.** No delay. 100 kB for the tables, shared by all channels, 34 ms at the start of a stream, nothing allocated while it runs. Stereo at DSD1024 takes 40 % of a core. Without AVX2, and on ARM, plain code does the same in somewhat under twice the time; the noise is the same, the bits are not.

## How it works

    level = loudest sample of late, falling slowly
    set   = the weights for this level, one of 33
    push  = music + bend(music) + sum of weight * running sum + a little noise
    bit   = +1 if push is positive, else -1
    put (music - bit) into the running sums

**Why the settings can change without a click.** The error of the output is the last running sum, seen through fixed notches. This holds whatever the weights are, or were a moment ago. The weights only decide how large the sums get. So they may move while the music plays, and the notches never do.

**The bend.** A decision with two values treats loud and soft differently, which gives a small error in level and some distortion. For each of the 33 settings the code measures that once at the start and adds the opposite in front of the decision, as the [other modulators](dsd-compensated.md#the-compensation) do. It lowers the distortion of a 997 Hz tone at 0 dBFS by 11 to 18 dB, in the deep ones by 3 to 6. It also gives the loop more room: without it, random jumps to +2.9 dBFS at DSD64 threw `seven-follow` over 33,000 times in six seconds, with it never.

**When it is too much all the same**, the running sums from the second on are held within 4.5 times their usual size, and the calmest setting takes over. The first sum is left alone, because an error there would be heard. After a burst of six times full scale the noise is back to normal within 2 ms at DSD256 and 5 ms at DSD64.

**In silence** a loop can fall into `10101010…` and stay there, dead quiet, until the music comes back and the noise with it. One bit in 4,096 therefore gets a strong random push while the input is below −94 dBFS. That ends it.

**Eight bits at once.** Each bit needs the one before, so a loop cannot simply be spread over a vector register. But what the running sums contribute to the next eight decisions can be added up in advance; only the effect of the bits on each other is left to do in turn. That makes it as fast as it is.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Weights that follow the level, from a table | J. Yu, PhD thesis, King's College London, 1992, as told by A. J. Magrath, PhD thesis, King's College London, 1996, section 2.5.1 |
| That a louder input needs a calmer loop, and how calm | L. Risbo, [PhD thesis](https://orbit.dtu.dk/files/5274022/Binder1.pdf), DTU 1994, section 6 |
| Moving the weights and never the notches; that nothing clicks then | new here: [notes](dsd-follow-notes.md#the-loop) |
| Chain of resonators; notches at Legendre roots for DSD64 | textbook; R. Schreier, [Delta-Sigma Toolbox](https://www.mathworks.com/matlabcentral/fileexchange/19-delta-sigma-toolbox) |
| The notches' exact place on the circle with both sums delayed | new here: notes, test `weights_give_the_intended_noise_transfer_function` |
| Where notches and poles are | new here: a search that runs the code itself, [`fit.py`](../../host/engine/crates/dsp-dsd-follow/design/fit.py). Its targets are measured curves of the [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/), v1, 2026, CC BY 4.0 |
| The bend | new here, as in the [other modulators](dsd-compensated.md); one for each level: new here |
| Holding the later sums on overload | P. Naus 1991, A. Thurston 1994, as told by Magrath 1996, section 2.5.1; which sums and how far: new here |
| Rare strong dither in silence | new here: notes |
| Eight bits at once | textbook block form of a recursion |
| Random numbers | G. Marsaglia, "Xorshift RNGs", 2003 |

**Patents.** Known to be near: US 6,169,507 (stabilising such loops, STMicroelectronics, listed as expired 2019) and US 5,144,308 (dither against idle tones, Norsworthy). The first is not used; the second we have not read. We know of no patent that covers the rest; we did not search beyond the sources named here. This is not legal advice.

**The same job** as HQPlayer's publicly documented ASDM5 (`five-follow`), ASDM7 (`seven-follow`), DSD7 (`seven-follow-wide`) and the "256+fs" versions of DSD5v2 and DSD7 (the deep ones). What "adaptive" means there is not published; following the level is our reading. Against the [published measurements](../research/hqplayer-public/hqplayer-measurements.md), in silence at DSD128, 256 and 512: `seven-follow` has 4 to 6 dB less audio-band noise, `five-follow` 2 to 7 dB less, `seven-follow-wide` the same within 1 dB, `seven-follow-deep` 7 dB less, `five-follow-deep` 2 dB more. Close to full scale the published ones are quieter: before the bend was added by up to 3 dB at −1 dBFS and up to 12 dB for two tones at 0 dBFS.

## Two versions

There are two ways to get a low figure with music, on two pages:

| | The loop follows the level: `seven-follow` | One fixed loop: [`seven-single`, `seven-strong`](dsd-compensated.md) |
| --- | --- | --- |
| Audio with 1 kHz at 0 dBFS, DSD64 | −143 dB | −123, −133 |
| The same, DSD256 | −162 | −161, −177 |
| Ultrasound, DSD64 / DSD256 | −22 / −70 | −23 / −66, −22 / −68 |
| Loudest peak | +3 dBFS | +1.6, +0.8 |
| Noise from silence to 0 dBFS | rises by 10 dB | the same within 2 dB |
| Time | 4.4 ns | 4.9, 4.7 ns |

Also tried: seven more fixed loops, two of which let the dither follow the level. They gave the figures of `seven-single` and `seven-strong` within a few dB, clipped at 0 dBFS and took 11 ns, so they are not included. Also tried: a plain and a wide fifth order that follow the level. In the audio band at DSD256 `five-follow` is 2 and 25 dB quieter than they are, so they are not included. The plain one saves a fifth of the time; the wide one has at most 4 dB less noise at 200 kHz, and more by the SACD rule.

## Open

- Measurements behind a real DAC. Listening comparisons: open; all versions are there to try.
- Faint tones at some steady inputs near silence: up to 16 dB above the noise next to them, about −174 dB at DSD256 and −164 at DSD64 for `seven-follow`.
- Long programmes. The longest run was 16.8 million bits per signal, six seconds of DSD64.
- The poles were found without the bend. A search with it might find bolder loops.
- ARM: not run.
