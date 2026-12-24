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
| `clipped_runs` | tops that were cut flat | 0 or 1 in files that were never clipped, square waves and saws included. Three at one level are taken as proof |
| `limiting` | a limiter pressed the peaks to one level, and by how much on average | not in untouched music, loops, saws or tones; a slow sweep fools it; very light limiting is missed |
| `integrated_lufs`, `range_lu`, `true_peak_db` | loudness and real peak by the broadcast standards | all test cases of the EBU that need no recording: within 0.04 LU, peaks within 0.09 dB |
| `word_bits`, `dc`, `bad_samples`, `rising_noise` | real word length, offset, broken samples, noise of a DSD or shaped converter | plain counting |

**What no program can tell from the file:** which converter made it; whether a quiet track without counts had a good one (slow strings count 0 through any); how much a limiter took at one moment; whether an empty top was cut or never there. And folded sound cannot be separated from the music it landed on: the file holds one number where there were two.

Counts of other programs are not comparable. The rule of ten is HQPlayer's, for its own counter, and fits ours because clean files give 0 here.

## The choices

### A filter that closes early

For recordings with counts. It replaces your upsampling filter. Three of a kind, from a CD:

| Name | −0.1 / −6 / −100 dB at, kHz | At 20.6 kHz | Rings each side, over −60 dB | |
| --- | --- | --- | --- | --- |
| [`bell-clean`](gauss.md) | 18.1 / 19.4 / 21.8 | −36 dB | 0.61 ms | rings least |
| `clean-edge-round` | 18.3 / 19.4 / 21.2 | −48 dB | 0.71 ms | the middle |
| `clean-edge-tight` | 18.4 / 19.4 / 20.9 | −64 dB | 0.81 ms | removes most, keeps most treble |

With 88.2 kHz and up they close at 32 kHz and above and ring 0.2 ms. For a CD that somebody upsampled, `CleanEdge::for_edge` puts the edge where the scan found the fault. These filters take the top 2 kHz from every track, clean ones too.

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

These must see the samples of the file, so they stand in front of the upsampling filter: `ahead(processes, filter)`.

| Name | What you gain | What you pay | Take it |
| --- | --- | --- | --- |
| `declip` | cut-off peaks rebuilt: 5 to 10 dB nearer to the original with sustained music | drums gain next to nothing. **Peaks go up to 6 dB over full scale**: turn the volume down that much | for a master the scan calls clipped |
| `edge-repair` | the folded top is emptied, only for some hundredths of a second at each sharp sound | the music above 19 kHz goes with it there | to keep an open filter for the rest of the track; otherwise a filter that closes early removes the same |
| `PeakLift` | 0.4 to 1.6 dB nearer to the original | an average, not a reconstruction | to try out; needs the scan's figures |

`declip` on eight files we clipped, error on the cut samples:

| | 3 dB over | 6 dB over |
| --- | --- | --- |
| held chords | −16.5 → −24.0 dB | −11.6 → −17.6 |
| plucked strings | −17.1 → −21.2 | −11.3 → −16.6 |
| chords with dull cymbals | −15.3 → **−15.1** | −15.7 → −21.9 |
| drums | −19.5 → −19.6 | −16.7 → −17.1 |

One of the eight, with only 263 samples cut, came out 0.2 dB worse. Files that were never clipped pass bit for bit. A synthesizer pulse that jumps to one level and back looks like a cut-off peak: that is why it is off by default.

## Cost

ns per sample and channel, one core of an i9-12900K, busy, best of seven (`cargo run --release -p dsp-source-care --example bench`):

| | 44.1 kHz | 192 kHz | 705.6 kHz | Delay at 44.1 kHz |
| --- | --- | --- | --- | --- |
| clean-up filters | 5 to 10 | 4 to 10 | 7 to 26 | 26 ms, the walls 100 |
| `declip`, clean / clipped by 6 dB | 5 / 70 | 6 / 87 | 7 / 84 | 46 ms |
| `edge-repair` | 22 | 21 | 25 | 19 ms |
| `clean-edge-*`, from a CD | 4 | 20 | 2.7 | |
| the whole scan | 54 | 116 | 211 | |

100 ns at 44.1 kHz is 0.4 % of a core. The scan takes a stereo CD of an hour in about 15 seconds and 4 MB; a 192 kHz file runs at 24 times its playing speed. ARM boards: not measured.

## In the player

- `register(&mut registry, &convolver)` adds the two filters, and the clean-up filters as processes. The host does not call it yet: depend on the crate and add the line to `parts()` in [`zeeflow-host`](../../host/engine/crates/zeeflow-host/src/lib.rs).
- `register_source` fills a second registry with the parts that belong in front of the filter. [`ahead`](../../host/engine/crates/dsp-source-care/src/ahead.rs) joins them to any filter; the core sees an ordinary filter with nothing shifted in time. It needs a key in the host's config, such as `source_processes = ["declip"]`. **Not built.** The channel by channel setups of the [tone part](tone.md) fit there too.
- `Scan` is for the player's library, `LevelMeter` and `Spectrogram` for its display. Not connected yet.
- By hand on raw 64-bit files: `cargo run --release -p dsp-source-care --example source_care`.

## How it works

- **The counter** watches the last 400 Hz of the band against its own mean of the 70 ms before. A jump of 12 dB that is not much weaker than the treble below counts as one.
- **The class** comes from the averaged spectrum: a filter that folds nothing leaves a notch at 22.05 kHz, a folding one does not.
- **Declipping** finds three equal samples or more, entered by a jump, at the same level three times. Then it asks which values make the music around most predictable, knowing that they were at least as large as the ceiling.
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
