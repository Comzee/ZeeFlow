# Source care: what a recording went through, and careful repairs

`Status: built and measured by us` (digital measurements, on music and faults we made ourselves, where the truth is known). Code: [`host/engine/crates/dsp-source-care`](../../host/engine/crates/dsp-source-care/src/lib.rs). Derivations, studies, dead ends: [source-care-notes.md](source-care-notes.md).

A digital recording passes through several filters and often a loudness tool before it reaches you. Each can leave a mark. This part does two things:

- **It looks**, and says what it finds: treble that folded back in the converter, peaks that were cut off, a false high-resolution file, the loudness, the real peak. Looking never changes the music.
- **It repairs**, if you ask: clean-up filters, rebuilt peaks, an emptied top. All off by default.

**Start:** scan the library. For a CD track with more than ten counts, a filter that closes early (images at −135 dB or lower instead of −42 to −79). For a master the scan calls clipped, `declip` (cut samples 5 to 10 dB nearer to the original with sustained music). Everything else stays off.

## What it finds, and how sure that is

| It says | What it means | How sure |
| --- | --- | --- |
| **counts at the edge** (`incidents`) | moments when a sudden sound reached the very top of the band. Over 10 in a track: play it with a filter that closes early. Clipping is counted too, its splinters reach the edge | in 90 made tracks from converters that fold: over 10 in all that have sharp sounds. In 54 from converters that leave the top empty: none |
| `top`: Open, Clean, Empty | what the last filter did at 22 kHz: folded, folded nothing, or cut lower | no folding file was called Clean, no Clean one Open, in 162 |
| `Upsampled { from_hz }` | a 96 or 192 kHz file that holds no more than a lower rate can | sees a cliff of 30 dB. A gentle upsampler leaves none, and then the file passes as genuine |
| `clipped_runs` | tops that were cut flat | 0 in twelve test tracks that were never clipped, in square waves and in steady noise. Runs count only at a level that was met three times |
| `limiting` | a limiter pressed the peaks to one level, and by how much on average | no finds in the tested loops, saws, steady tones and sweeps. Light limiting and limited pure tones can be missed |
| `integrated_lufs`, `range_lu`, `true_peak_db` | loudness and real peak by the broadcast standards | test cases of the EBU that need no recording: integrated loudness within 0.03 LU, the short windows within 0.05, peaks within 0.09 dB |
| `word_bits`, `dc`, `bad_samples`, `rising_noise` | real word length, offset, broken samples, noise of a DSD or shaped converter | plain counting |

**What no program can tell from the file:** which converter made it; whether a quiet track without counts had a good one (slow strings count 0 through any); how much a limiter took at one moment; whether an empty top was cut or never there. And folded sound cannot be separated from the music it landed on: the file holds one number where there were two.

`Report::incidents` is the largest count of a single channel at one edge. `Scan::channel_incidents()` adds the channels and gives the largest sum at any one edge. One click in both channels gives 1 and 2.

Counts of other programs are not comparable. The rule of ten is HQPlayer's, for its own counter, and fits ours because clean files give 0 here.

## The choices

### A filter that closes early

For recordings with counts. It replaces your upsampling filter. Six of a kind, from a CD to 705.6 kHz:

| Name | −0.1 / −6 / −100 dB at, kHz | At 20.6 kHz | Rings each side, over −60 dB | |
| --- | --- | --- | --- | --- |
| `clean-edge-bell` | 18.13 / 19.40 / 21.80 | −35.7 dB | 0.61 ms | smooth fall, short quiet tail |
| `clean-edge-wide` | 18.15 / 19.40 / 21.42 | −35.7 dB | 0.48 ms | shortest ringing above −60 dB |
| `clean-edge-steep` | 18.47 / 19.40 / 21.04 | −56.3 dB | 0.76 ms | most treble before the fall |
| [`bell-clean`](gauss.md) | 18.1 / 19.4 / 21.8 | −36 dB | 0.61 ms | nearly the same as `clean-edge-bell`, from another family |
| `clean-edge-round` | 18.3 / 19.4 / 21.2 | −48 dB | 0.71 ms | the middle |
| `clean-edge-tight` | 18.4 / 19.4 / 20.9 | −64 dB | 0.81 ms | removes most at 20.6 kHz |

The bell, wide and steep filters have the edges that were [published](https://sautium.net/hqplayer/concepts/aclean-filters/) for three filters of this purpose, within 15 Hz at 44.1, 48, 88.2 and 96 kHz ([figures](source-care-notes.md#three-measured-falls)).

With 88.2 kHz and up all of them close at 32 kHz and above and ring 0.2 ms. In the 48 kHz family all frequencies are 48/44.1 times as high. For a CD that somebody upsampled, `CleanEdge::for_edge` puts the edge where the scan found the fault. These filters take the top 2 kHz from every track, clean ones too.

### Clean-up filters

At one rate, before or after upsampling. Each is there only at rates where it has something to remove.

| Name | Untouched to, kHz | Closed from (−100 dB) | Rings before / after, over −60 dB | For |
| --- | --- | --- | --- | --- |
| **`edge20-linear`** | 20.4 | 21.9 | 1.2 / 1.2 ms | false high-resolution files; the one to start with |
| `edge20-minimum` | 20.4 | 21.9 | 0.1 / 2.8 | the same, nothing before a sound |
| `wall18-linear` | 18.1 | 18.4 | 4.0 / 4.0 | a distorted or noisy top; a whistle at 19 kHz |
| `wall18-minimum` | 18.1 | 18.4 | 0.1 / 12.4 | the same, nothing before a sound |
| `soft30` / `soft40` / `soft50` | 20 | 49 / 78 / 106 | 0.09 / 0.05 / 0.04 | ultrasonic noise, with the least ringing |
| `slope30` / `slope40` / `slope50` | 26 / 34 / 37 | 37 / 50 / 72 | 0.21 / 0.15 / 0.07 | the same, more ultrasound kept, more noise removed |
| `band2x` / `band4x` / `band8x` | 44.6 / 89 / 178 | 47.8 / 96 / 191 | 0.5 / 0.3 / 0.1 | a 192, 384 or 768 kHz file that holds only what one of 96, 192 or 384 could |

(48 kHz family; for 44.1 the last row is 0.92 times that.) The sharp ones are at least 150 dB down.

### Repairs

These must see the samples of the file, so they stand in front of the upsampling filter: [in the player](#in-the-player) under `source_processes`.

| Name | What you gain | What you pay | Take it |
| --- | --- | --- | --- |
| `declip` | cut-off peaks rebuilt: 5 to 10 dB nearer to the original with sustained music | drums gain next to nothing. **Peaks go up to 6 dB over full scale**: turn the volume down that much | for a master the scan calls clipped |
| [`rebuild-peaks`](rebuild-peaks.md), [`declip-adaptive`, `declip-adaptive-half`](adaptive-declip.md) | the same, nearer to the original, and rounded peaks too | more work and a longer wait | [see below](#which-repair-for-clipped-peaks) |
| `edge-repair` | the folded top is emptied, only for some hundredths of a second at each sharp sound | the music above 19 kHz goes with it there | to keep an open filter for the rest of the track; otherwise a filter that closes early removes the same |
| `PeakLift` | 0.4 to 1.6 dB nearer to the original | an average, not a reconstruction | to try out; needs the scan's figures |

`declip` on eight files we clipped, error on the cut samples:

| | 3 dB over | 6 dB over |
| --- | --- | --- |
| held chords | −16.5 → −24.0 dB | −11.6 → −17.6 |
| plucked strings | −17.1 → −21.2 | −11.3 → −16.6 |
| chords with dull cymbals | −15.3 → **−15.1** | −15.7 → −21.9 |
| drums | −19.5 → −19.6 | −16.7 → −17.1 |

On a single clipped sine wave, pairs of uncut samples can determine the missing peaks. At 44.1 kHz with a ceiling of 0.8 a sine of 997 Hz is recovered to within 0.000001. This needs a steady frequency and level across the whole frame. The figures for mixtures above are a better guide to music.

One of the eight, with only 263 samples cut, came out 0.2 dB worse. Files that were never clipped pass bit for bit. A synthesizer pulse that jumps to one level and back looks like a cut-off peak: that is why it is off by default.

#### Which repair for clipped peaks

**For a clipped master take [`rebuild-peaks`](rebuild-peaks.md)**, with the volume 6 dB lower. The others win in one case each. Take one of them, not two.

| | `rebuild-peaks` | `declip-adaptive-half` | `declip-adaptive` | `declip` |
| --- | --- | --- | --- | --- |
| **Take it** | for most clipped masters: cut by 3 dB or more, rounded, dithered or equalised afterwards | for slight, clean cuts; on a smaller computer | only for a file that was turned down well under full scale after clipping | for the least work and wait; for steady tones |
| Cut flat by 1 / 3 / 6 dB (file: −24.9 / −18.5 / −13.7) | −35.2 / **−31.2** / **−26.3** | **−45.0** / −30.8 / −22.6 | nothing: a peak cut flat at full scale has no room above | −29.3 / −24.5 / −19.0 |
| Rounded, 1 / 3 / 6 dB (file: −30.3 / −22.1 / −15.6) | **−35.5** / **−36.7** / **−38.2** | −33.0 / −29.1 / −23.2 | −31.7 / −25.4 / −17.4 | nothing |
| Time with audible error, cut by 6 dB (file: 44 %) | **20 %** | 26 % | 44 % | 34 % |
| Cut by 6 dB, then equalised (file: −17.5)* | **−24.9** | −17.6 | −17.6 | nothing |
| False repairs: distorted instruments alone in the file, changed audibly, of 72* | 36 | **29** | **29** | 35 |
| Room it needs | volume 6 dB down: peaks rise to twice full scale | built in: **always 6 dB quieter** | in the file itself | volume 6 dB down |
| Delay | 1.72 s | 0.74 s | 0.74 s | 0.05 s |
| Work, one channel, of one core | 11 % | 1.2 % | 1.2 % | 0.4 % |

Error at the damaged samples in dB, lower is better: nine kinds of made music, 16 bits, 44.1 kHz, **at full scale** as masters are; the rows with * at half of it, so that all had room. The −45.0 is for clean cuts: with a dither behind the clipping it is −31.5, and `rebuild-peaks` stays at −35.2. `declip-adaptive` cannot raise a peak that was cut flat at full scale; rounded ones, and those turned down a little afterwards, have a little room and gain a little (rounded by 6 dB: −15.6 → −17.4). Nobody has listened yet. In mixes with a distorted guitar or a square synthesizer neither `rebuild-peaks` nor the adaptive pair changed anything audibly. An instrument alone that was driven softly into a round curve is safest with `declip`: it changed 0 of 36, the adaptive pair 4, `rebuild-peaks` 11.

## Cost

ns per sample and channel, one core of an i9-12900K, busy, lowest of three times seven (`cargo run --release -p dsp-source-care --example bench`):

| | 44.1 kHz | 192 kHz | 705.6 kHz | Delay at 44.1 kHz |
| --- | --- | --- | --- | --- |
| clean-up filters | 5 to 6 | 4 to 7 | 5 to 9 | 26 ms, the walls 100 |
| `declip`, clean / clipped by 6 dB | 5 / 79 | 6 / 102 | 6 / 89 | 46 ms |
| `edge-repair` | 20 | 20 | 21 | 19 ms |
| `clean-edge-*`, from a CD | 4 | 18 | 2.6 | |
| the whole scan | 52 | 114 | 181 | |

100 ns at 44.1 kHz is 0.4 % of a core. The scan takes a stereo CD of an hour in about 17 seconds and 4 MB; a 192 kHz file runs at 23 times its playing speed. A stereo scan at 768 kHz holds about 7 MiB. At DSD rates the long clean-up filters are expensive: `wall18-linear` in stereo at 49.152 MHz needs 810 MB. Put clean-up before the upsampling there. ARM boards: not measured.

## In the player

The five `clean-edge` filters are in the player's list of filters. Clean-up filters and repairs are named in the host's config:

```toml
[output.speakers]                            # with its other settings
source_processes = ["declip", "soft30"]      # ahead of the filter, on the samples of the file
processes = ["edge20-linear", "limiter-patient"]    # behind it, at the output's rate
```

- **`declip`, the other repairs of peaks and `edge-repair` stand in `source_processes` only**; the host refuses them in `processes`. They run at every rate up to 768 kHz.
- **A clean-up filter stands in either.** At a rate where it has nothing to remove the music passes untouched.
- **`PeakLift` and the scan are not in the host yet.** `Scan` is for the player's library, `LevelMeter` and `Spectrogram` for its display.
- **In a program of your own:** `register` adds the `clean-edge` filters and the clean-up filters, `register_repairs` the repairs; `rebuild-peaks` has a crate of its own. [`ahead`](../../host/engine/crates/dsp-source-care/src/ahead.rs) joins processes to a filter where the engine has no place in front of it.
- By hand on raw 64-bit files: `cargo run --release -p dsp-source-care --example source_care`.

## How it works

- **The counter** watches the last 400 Hz of the band against its own mean of the 70 ms before. A jump of 12 dB that is not much weaker than the treble below counts as one.
- **The class** comes from the averaged spectrum: a filter that folds nothing leaves a notch at 22.05 kHz, a folding one does not.
- **Declipping** first tries a single steady tone and keeps it only if it predicts the whole frame. Else it looks for three equal samples or more, entered by a jump, at the same level three times. Only then is the level a ceiling, and the first sample above it ends that. Then it asks which values make the music around most predictable, knowing that they were at least as large as the ceiling.
- **Loudness** and **true peak** follow the standards; the peak is searched on a grid of 64 points between two samples.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Which functions to offer; 18 and 20 kHz, 30 to 50 kHz, 2x to 8x; ten counts a track | [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, pp. 27, 53, 54, 57 |
| Converters fold 20 to 24 kHz; the notch; the 30 dB cliff | [adc-and-decimation-chains.md](../research/dsp/12-decimation-adc-src-quality-mqa/adc-and-decimation-chains.md), [spectral-forensics.md](../research/dsp/12-decimation-adc-src-quality-mqa/spectral-forensics.md) |
| −80 dB under the peak does not count | P. Craven, JAES 52(3), 2004, after M. Gerzon |
| How the counter looks, its bands and limits | new here: [notes](source-care-notes.md#the-counter), [`sweep.py`](../../host/engine/crates/dsp-source-care/design/sweep.py), [`detector_study.py`](../../host/engine/crates/dsp-source-care/design/detector_study.py) |
| Edges of the clean-up filters | new here: [`cleanup_design.py`](../../host/engine/crates/dsp-source-care/design/cleanup_design.py) |
| −6 dB points of the clean edges | measured by the [Sautium atlas](https://sautium.net/hqplayer/concepts/aclean-filters/) (CC BY 4.0) |
| Shape of the bell, wide and steep edges | fitted to figures measured by the [Sautium atlas](https://sautium.net/hqplayer/atlas/), 2026 ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)); the fits are new here: [notes](source-care-notes.md#three-measured-falls) |
| Single tones, nearest peak, sweep check, sliding RMS | new here: [notes](source-care-notes.md#reliable-pairs) |
| Rebuilding by prediction | Janssen, Veldhuis, Vries 1986, as in the [survey](https://arxiv.org/abs/2007.07663) by Záviška and others, 2021 |
| "At least the ceiling", finding and proving a ceiling | new here: [`declip_study.py`](../../host/engine/crates/dsp-source-care/design/declip_study.py) |
| The mark of a limiter | new here: [`delimit_study.py`](../../host/engine/crates/dsp-source-care/design/delimit_study.py), [`steady_check.py`](../../host/engine/crates/dsp-source-care/design/steady_check.py) |
| Loudness, range, true peak | [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770), [EBU Tech 3341](https://tech.ebu.ch/docs/tech/tech3341.pdf) and [3342](https://tech.ebu.ch/docs/tech/tech3342.pdf) |
| K filters at any rate | [libebur128](https://github.com/jiixyj/libebur128), J. Kokemüller, MIT |
| Display black at −300 dB | J. Laako, [Roon forum](https://community.roonlabs.com/t/166213/1822) |

This part does the jobs of HQPlayer's publicly documented apodizing counter, clean-up filters, peak recovery, converter correction and library analysis. What its counter looks at is not published.

## Open

- Real recordings: all figures come from made music. Albums whose history you know are a good first test of the scan.
- Listening comparisons: open. Every repair can be switched on and off to compare.
- How other AAC and MP3 encoders than ffmpeg's behave at the edge.
