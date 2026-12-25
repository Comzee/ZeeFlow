# Adaptive declipping: a lighter repair that leaves more alone

`Status: built and measured by us` (digital measurements, on music and damage we made ourselves, where the truth is known). Nobody has listened yet, and no commercial recording was tried. Code: [`adaptive`](../../host/engine/crates/dsp-source-care/src/adaptive/mod.rs) in `dsp-source-care`.

It rebuilds peaks that mastering cut off flat, and some that it rounded. It listens 0.74 s ahead and takes 1 % of a processor core for each channel. With slight, clean cuts of 1 dB or so it comes nearer to the original than any other repair here. For all other clipped masters we recommend [`rebuild-peaks`](rebuild-peaks.md). All of them side by side: [which repair](source-care.md#which-repair-for-clipped-peaks).

## Two names, one repair

| Name | For | What it costs |
| --- | --- | --- |
| `declip-adaptive-half` | a clipped master at or near full scale, which is nearly every one | **everything is 6 dB quieter**, also where nothing is repaired: that is the room the peaks need. Turn the volume up by as much if your amplifier has no reserve |
| `declip-adaptive` | only a clipped file that lies well under full scale, because it was turned down afterwards | nothing is turned down, but peaks go no higher than full scale: **for peaks cut flat at full scale it does nothing**, and rounded ones gain little (rounded by 6 dB: error −15.6 → −17.4 dB). Take `-half` there |

```toml
[output.speakers]                                # with its other settings
source_processes = ["declip-adaptive-half"]      # the first in the list
processes = ["limiter-patient"]
```

- **It must be the first in `source_processes`.** It takes everything over full scale for damage and makes silence of it, so an equaliser in front of it that raises something would tear holes. The host refuses it in `processes`.
- **Use one repair for clipped peaks, not two.**
- **Keep the limiter.** No *sample* goes over full scale, but the wave between two samples may, by 0.2 dB in our tests.

## What it does

Nine kinds of made music at full scale, 16 bits, 44.1 kHz. Error at the damaged samples relative to the music there, mean, in dB; lower is better. `-half` is compared at its own level.

| | The file | `declip` | `declip-adaptive-half` | `declip-adaptive` |
| --- | --- | --- | --- | --- |
| cut flat by 1 / 3 / 6 dB | −24.9 / −18.5 / −13.7 | −29.3 / −24.5 / −19.0 | **−45.0 / −30.8 / −22.6** | as the file |
| the same, turned down a little and dithered | −24.9 / −18.5 / −13.7 | −29.3 / −24.5 / −19.0 | **−31.5 / −26.3 / −22.6** | −26.7 / −19.7 / −14.5 |
| rounded from 0.6 up, 1 / 3 / 6 dB | −30.3 / −22.1 / −15.6 | as the file | **−33.0 / −29.1 / −23.2** | −31.7 / −25.4 / −17.4 |

With the same music at half of full scale, where both names have room, they gave −35.6, −27.5 and −22.5 dB for flat cuts. Three kinds of damage hardly got better there:

| 6 dB, at half of full scale | The file | either name |
| --- | --- | --- |
| cut, then equalised (a high-pass and a treble shelf) | −17.5 | −17.6 |
| rounded all the way, a cubic curve | −17.8 | −18.0 |
| the same, an arctangent | −14.1 | −14.1 |

- **Drums stay hard to repair:** −18.5 dB at 6 dB over, −17.4 with `declip`, −14.2 in the file.
- **Can you hear it?** By a model of masking `declip-adaptive-half` brings the time with an audible error from 44 % of the file to 26 % for tops cut by 6 dB (`declip`: 34 %), and from 63 to 39 % for rounded ones.
- **Sounds with nothing to repair:** of 49, two were changed audibly, a clipped bass drum and a clipped synthesizer, each alone in the file. Some more changed by less than can be heard. No clean music, no limited master and no mix changed audibly.
- **Distorted instruments alone in the file:** 29 of 72 were changed audibly. Nothing can tell them from clipped music for certain. A lone tube organ stayed as it was.

## What it promises

A sample comes out on its own side, no smaller than in the file, at most twice as large, and never over full scale (with `-half`: of the halved file). Samples that are no number, infinite or over full scale are silence. What shows no damage passes bit for bit, or at exactly half. Silence after loud music is silence.

## Cost

One channel, one core of an i9-12900K, at 44.1 kHz: 1 to 1.6 % on average, 8 % for the dearest file. At 96 kHz about 2 to 3 %, up to 12, at 192 kHz 3.5 and up to 9.5, at 705.6 kHz 8 to 12. The delay is 0.74 s (0.68 s in the 48 kHz family), which a start and a jump wait for once, with about 20 ms of work a channel. The music is judged in passages of 0.37 s, and the repair of a passage is spread over the next one. For a block of 40 ms, as the engine gives them, the longest call was 30 ms or less with 99 of 100 files at 44.1 kHz and 20 at 96, and 30 to 41 ms with the worst, on a busy machine. Half of the files stayed under 7. Memory: up to 12 MB a channel. Nothing is allocated while it runs.

## How it works

1. **Look** at three passages together: the one to repair, one before and one behind. Coarse steps, straight ramps, held samples and music that lies at its top most of the time speak against a repair.
   - *Cut:* the largest value is met again and again, entered by a corner, by tops of different shape. A dither may spread it over two steps.
   - *Cut, then a short low-pass:* a narrow crowd just *below* the largest value, which the wave crosses again and again. An equaliser that tilts the tops is not recognised: the gain was 0.1 dB.
   - *Rounded:* a straight line up to a knee and a tanh above it. Of 88 such curves it takes the one whose inverse makes the twelve loudest moments most predictable, counting how much the inverse stretches them.
2. **Rebuild** in frames of 2048 samples, half over each other. Start with the prediction of [`declip`](source-care-notes.md#declipping). Where the music is noisy, prediction puts every sample on the ceiling; the mean height of a peak over such a bound is put in its place. Where the music has tones, 50 steps towards a spectrum with few strong lines follow, and are believed as far as they make the spectrum simpler.
3. **Add only height.** The repair is a lift that is faded from frame to frame, so a kept sample never passes through a transform.

From 176.4 kHz on it works on every second to eighth sample; the samples between follow by interpolation (16 taps).

**What cannot be known.** A flat top at the level C may have been anything from C to 2C, so no repair can promise to be nearer than C/2. For noise there is a bound even on average: with the spread s, a = C/s and L = φ(a)/(1 − Φ(a)), the least mean square error is s²(1 + aL − L²). At a ceiling of three times the spread that allows a gain of 3.3 dB.

## Sources

| Idea | Source |
| --- | --- |
| Prediction under bounds | A. Janssen, R. Veldhuis, L. Vries 1986, as in `declip` |
| Few lines in the spectrum, consistent with the ceiling | S. Kitić, N. Bertin, R. Gribonval 2015, [A-SPADE](https://arxiv.org/abs/1506.01830); the survey by P. Záviška and others, 2021, [arXiv 2007.07663](https://arxiv.org/abs/2007.07663) |
| The tests of a passage, the fit of the curve, the mix of the two estimates, all limits | new here, measured with [`adaptive_check.py`](../../host/engine/crates/dsp-source-care/design/adaptive_check.py) |

We did not search for patents.

## Repeat it

From `host/engine`, with Python, NumPy and SciPy:

```sh
cargo build --release -p dsp-source-care --example source_care
cd crates/dsp-source-care/design
python3 adaptive_check.py ruler                                  # the meter against known values
python3 adaptive_check.py clean --rate 44100 --seed 93           # sounds nobody clipped
python3 adaptive_check.py compare --rate 44100 --seed 93 --faults hard,soft,filtered
```

These are other test signals than those of the tables above, so the figures differ: there the median gain over `declip` was 5.9, 7.3 and 3.8 dB for tops cut by 1, 3 and 6 dB.
