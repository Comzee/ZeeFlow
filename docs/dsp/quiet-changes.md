# Changes in the buffer

`Status: built and measured by us` (digital measurements on tones and synthetic music, through the player's core and the reference receiver; not yet with a DAC, and nobody has listened). Code: the curve, the length and the way beside a hard edge in [`dsp-change`](../../host/engine/crates/dsp-change/src/lib.rs); the rest in the [core](../../host/engine/crates/core/README.md).

Turn the volume, pause, seek, stop, and with a loud bass or organ note there is a tick of its own, up to 71 dB over the threshold of hearing. It also comes late, because it is made behind the 0.4 s of finished music that waits in the host.

If you ask for it, the change is made in what waits: about 0.4 s sooner, and practically without a click. The price is computing time at each change, a lot of it at DSD256, and some 40 MB of memory ([in full](#what-you-gain-and-what-you-pay)).

```toml
[output.dac]
changes = "in-buffer"      # "behind-buffer", without the line: behind it, with short fades
soft_edges = true          # false, without the line
```

Both are off until you write them. Off, every word that goes out is the one that went out before there was a choice; only the code that feeds the network is new for both.

## What you gain and what you pay

The worst of eleven tones from 30 Hz to 16 kHz at full scale, 0 dB = the threshold of hearing in quiet, full scale = 100 dB SPL. Time: from the command to the last sample that is not the new state yet, in what the host sends; what the [target holds](#what-is-left-of-the-delay) comes on top in all of them. PCM from 44.1 to 176.4 kHz, `kaiser`, dither.

| Change | `behind-buffer`: heard, takes | `in-buffer`: heard, takes | Shortest that could go unheard |
| --- | --- | --- | --- |
| Volume by 20 dB, down or up | +44 dB, 429 ms | **−3.9 dB, 72 ms** | 64 ms |
| Volume dragged by 45 dB and back, ten steps a second | +37 dB, 444 ms behind the hand | **−9.4 dB, 69 ms** | |
| Volume shaken by 20 dB, ten times a second | +50 dB | **−2.0 dB** | |
| Pause, resume, pause, seek and volume within 0.5 s | +63 dB, 450 ms behind the last | **−2.5 dB, 82 ms** | |
| Mute and back | +45 dB, 429 ms | **−3.0 dB, 73 ms** | 65 ms |
| Pause | +57 dB, 423 ms | **−2.9 dB, 73 ms** | 65 ms |
| Resume | +57 dB, 429 ms | **−2.9 dB, 74 ms** | 65 ms |
| Seek, the worst of 16 places | +62 dB, 462 ms | **−0.4 dB, 88 ms** | 65 ms; 73 from a tone to its opposite |
| Next track, in the middle of a song | +61 dB, a new stream and its gap | **−3.6 dB, 83 ms**, the same stream | the same |
| Stop | +57 dB, 23 ms | **−5.0 dB, 75 ms** | 65 ms |
| Start of a track that is cut hard (`soft_edges`) | +67 dB | **−3.0 dB**, 80 ms ahead of the first sample | 65 ms |
| End of such a track (`soft_edges`) | +67 dB | **−2.9 dB**, 80 ms behind the last sample | 65 ms |
| Another filter or dither | −53 dB, 20 ms | the same | it was below hearing already |
| Another output rate, PCM to DSD | the old stream is cut: as a stop | the old one ends as a stop does; the gap stays | the DAC decides |

Treble needs less time and gets less: a change under a tone of 4 kHz takes 14 ms, of 16 kHz 6 ms. The same at 705.6 kHz and with a limiter, measured with 40, 400 and 4000 Hz. In DSD64 and DSD256 with `seven-pair` everything is at −0.5 dB or lower, with `quick_pause` too; there stop, next and start were at +67 dB, cuts in the bits.

A second measurement, with other tones, music at 44.1 and 176.4 kHz and a ruler of its own, found the same for all but one: −1.1 dB or lower, in 58 to 190 ms, and **+3.3 dB for "next"** in one of two cases, where the new track itself began in the middle of a sound (−3.3 in the other; +71 behind the buffer). A stop in DSD64 lies at the noise floor of DSD64. So: practically without a click, not without one.

**In music** ([`in_music.py`](../../host/engine/crates/dsp-change/design/in_music.py): six made-up mixes, an organ chord, a piano note, eight moments each), worst case, against the threshold in quiet / against what the music itself hides by a rough model of masking:

| | `behind-buffer` | `in-buffer` |
| --- | --- | --- |
| Volume by 20 dB | +31 dB / +3.8 dB | −13 / −43 or less |
| Pause, mute, stop | +48 / +9.3 | −13 / −43 or less |
| Seek | +47 / +7.9 | −13 / −43 or less |
| A cut, for comparison | +56 / +15 | |

The two views disagree about how long is long enough. If what the music hides were counted on, 10 to 32 ms would do for a mute in a dense mix; the threshold in quiet asks for 80. We take the second: the model of masking is rough, the next moment may be silent, and the 50 ms are little beside what the target holds.

**The price:**

- One change costs the host 8 to 12 ms of processor time in PCM at 705.6 kHz, about 0.2 s at DSD256 with `seven-pair`, because what waits is made a second time; `behind-buffer` takes 3 to 4 ms. While nothing changes: about 1 % of a core for remembering at 705.6 kHz.
- Some 40 MB at 705.6 kHz for what is remembered: 0.65 s of both channels, four times.
- A volume knob turned without a pause is followed about 10 times a second, as often as the target asks for more. The steps between are left out, not queued. At 705.6 kHz that takes 8 to 11 % of a core instead of 3 to 4; at DSD256 3 times a second and 1.3 cores, on two threads, instead of 0.5. So long as the knob turns, the ring is kept filled between the changes: a gap would be the loudest click of all.
- A stop answers after 0.1 to 0.3 s, no longer at once, because the music is first turned down. If the target asks for nothing any more, it is over after 0.25 s, and after 1 s in any case.
- With a slow chain, or a busy computer, the change begins later: a DSD256 change took 74 to 280 ms on our computer, depending on what else it had to do, and 0.4 s once.
- With `soft_edges` a stream that begins or ends in the middle of a sound is 80 ms longer at that end. No sample of the music changes, but a checksum over the whole stream does.
- A limiter gets 0.1 s of the music to find its gain again. The seconds of patience that `limiter-patient` had gathered are gone behind a change, as at the start of a play. Nothing passes full scale.
- [Loudness](loudness.md) jumps with the volume and finds its state in the 0.1 s ahead of the change; its bass and treble cross over with the rest.

## How it works

**1. A change does not wait for its turn.** 0.4 s of finished music lie in the ring between the DSP and the network. The worker goes back to the first word that the network has not taken yet, makes everything from there on once more as it is to be now, and sets a *detour* in the ring: from this word on, go on at that one. One number decides who was first, the network's thread or the detour, so it is either seen whole or refused, never half. If it is refused, the worker begins again further ahead. The network's thread never waits and allocates nothing.

**2. Between old and new there is one curve.** From the frame of the detour on, each sample is `old × (1 − w) + new × w`, and w goes along

```
w(x) = x − 0.550931 sin(2πx)/π + 0.058732 sin(4πx)/(2π) + 0.001376 sin(6πx)/(3π)
```

A change of level throws a tone's energy onto other frequencies; which, and how much, is the spectrum of the curve's slope. These three cosines in its slope are the answer of a convex program over all tones from 25 Hz to 16 kHz; a fourth would gain 0.3 dB ([`curve.py`](../../host/engine/crates/dsp-change/design/curve.py)).

**3. The music says how long.** `Ear` looks at the difference between old and new over the next 90 ms, band by band, and takes the shortest of 6, 10, 15, 22, 32, 45, 60, 80 and 90 ms at which all bands together stay 3 dB under the threshold. A hi-hat alone is muted in 6 ms, a bass note in 80. From one piece of music to another it is at least 60 ms, a matter of taste: less sounds like a cut, however clean it is.

**4. Never louder.** A mean of two numbers that keep to full scale keeps to full scale. So the crossing sits behind the limiter, and no limiter is needed behind the crossing. A boost cannot be left standing when the volume jumps, because old and new are finished signals, each with its own volume.

**5. Changes that come close together.** Two curves over the same music multiply to a sharper one: two steps of a knob at once came to +2 dB. So a change takes the place of the one before it if nobody has heard that yet: one curve, from what was there before both. If the first is on its way, the second begins where it ends. And what the ear gathers over half a second is one budget: the more the last changes have used up, the longer the next one gets, up to 90 ms.

**6. DSD has no seam.** The chain keeps the state of the modulator every 4 ms. It goes back to one, and the crossing happens in the PCM ahead of the modulator. The bits are then those of one modulator that has run through, with a noise floor that knows nothing of the change.

**7. "Next" stays in the stream** when the output rate and the modulator stay: the old song goes on until the new one has loaded, 0.12 s at most, then it is turned down; the new one comes in under it. An album that runs through is not touched: sample for sample the files, one behind the other.

**8. Beside a hard edge there is silence, and in it there is room.** One track of a live album begins and ends in the middle of a sound. The track itself stays as it is. `Lead` looks at the 93 ms at the edge, works out by linear prediction how the music would have gone on, and puts 80 ms of that, turned down on the same curve, into the silence beside it. It is never louder than the music next to it. A track that begins by itself gets nothing: the first four samples (0.1 ms) must already have a tenth of the level of what follows. That finds 95 of 100 cuts, and spares a plucked string, a note that rises in 0.3 ms and most drums on the first sample; [not every snare](#open).

Cut at the end, dB over the threshold for tones, worst phase; for music by how many dB a band gets louder at the cut than it was before, worst of 24 cuts ([`hard_edge.py`](../../host/engine/crates/dsp-change/design/hard_edge.py)):

| | Tones 30 Hz to 16 kHz | Six mixes | Organ chord | Piano note |
| --- | --- | --- | --- | --- |
| Nothing | +68 | 13 to 18 | 56 | 50 |
| The last value let down slowly | +69 | 11 to 18 | 45 | 40 |
| The music mirrored | +75 | 14 to 24 | 43 | 40 |
| Prediction after Burg, order 32 | +27 | 13 to 18 | 37 | 24 |
| **Prediction both ways, order 128** | **−2.9** | 13 to 18 | 8 | 23 |
| The recording itself, had it gone on, turned down | −2.9 | 19 to 31 | 2 | 6 |

## The bound

How short can a full mute of a tone at 100 dB SPL be before it is heard as a sound of its own, **whatever its curve**? The energy in a band is a square of something linear in the curve's slope, so this is a convex problem with one answer ([`bound.py`](../../host/engine/crates/dsp-change/design/bound.py)):

| Tone | 30 Hz | 40 | 60 | 100 | 200 | 400 | 1 kHz | 2 | 4 | 8 | 16 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Shortest mute, ms | 64 | 65 | 65 | 62 | 53 | 38 | 19 | 11 | 5.6 | 2.3 | 0.9 |

- One curve for all tones, 3 cosines: 65 ms leave +5.5 dB, 70 +1.8, 75 −1.8, **80 −4.7**, 90 −12.8. So 80 ms are 15 ms from the bound: 7 are the price of one curve for all tones, 8 buy the margin.
- A straight line of 20 ms leaves up to 49 dB, a smoothstep of 10 ms up to 60: the present fades. No shape could save them.
- At 80 ms a Kaiser slope leaves −1.0 (β = 7) or +5.6 dB (β = 9), a polynomial of degree 9 +10. A curve that suits a hi-hat loses at 40 Hz.
- Silence around it is the case above. In dense music that masks, 10 to 32 ms (see above).

## What is left of the delay

| | `behind-buffer` | `in-buffer` |
| --- | --- | --- |
| The ring in the host | 0.4 s | 0: a change goes into it. It can be as long as you like |
| The change | 10 to 29 ms, audible | 6 to 90 ms, practically not |
| Until the target asks again | up to 0.1 s | the same |
| What the target holds | 0.3 to 0.4 s | the same |
| **From the knob to the ear** | **0.7 to 0.9 s** | **0.4 to 0.6 s** |

What still lags is the target's buffer. It is the one thing between the host and the DAC when the network stalls, so it is worth its delay, and this page does not touch it. Two ways to shorten it, neither tried:

1. **A shorter queue in the target**, 150 ms and requests of 50 ms: 0.2 s sooner. It risks a gap at every stall above 0.1 s. On a wired network of your own that may never happen; your [receiver's log](../troubleshooting.md) knows how low the queue has been.
2. **The volume in the target**, a few milliseconds ahead of the DAC: at once, but the target must then compute, dither and know the curve, and in DSD it cannot.

## What protects your ears

Each line is held by a test ([`quiet.rs`](../../host/engine/crates/core/tests/quiet.rs), [`ring.rs`](../../host/engine/crates/core/src/ring.rs), [`dsp-change`](../../host/engine/crates/dsp-change/src/lib.rs)).

- **The volume guard** counts what can still be heard: the old level up to the change, the louder of both while they cross over, and nothing of what the change has thrown away. [`level.rs`](../../host/engine/crates/core/tests/level.rs) holds every word against it, with both ways to make a change.
- **Ten thousand commands** of every kind at any moment, the next one while the last is under way: never louder than the loudest level asked for lately. Then an album, bit for bit.
- **Music twice over full scale** against a limiter for each channel and one for both, 300 random commands each: not one sample over the limit.
- **A knob that never rests** leaves no gap in the music, though each turn throws away what was ready.
- **Two changes at once** are as soft and as soon over as one, and two in a row do not overlap.
- **A change of level never leaves** what lies between the old level and the new, and goes one way only.
- **A part that gives no number, an infinite one or one 60 dB beyond full scale** during a change ends the play, and nothing of it is heard. For what is no number in the difference the change takes its longest time.
- **Behind a change** the music is the same, bit for bit, that it would have been.
- **The same commands at the same places give the same output.** (When a command arrives between two requests of the target decides where the change begins.)
- **No memory** is asked for in 40 changes, in PCM and DSD. Two threads and some million words with thousands of detours: none lost, none twice.
- **In a DSD stream there is never a zero**, also when a pause, a stop and a next track come at once.

## When it does as before

- **While a [listening test](listening-test.md) plays.** Its versions are finished already.
- **A shaper that adds a constant** (`ladder-lifted`): the constant has to come and go slowly, and going back would make a step of it. Chosen in the middle of the music, it ends the changes in the buffer until the next play.
- A target that **preloads**: nothing in it can be reached.
- **DSD that passes untouched** (`direct_dsd`): bits of the music's own have no way between them. A pause and a seek cut them.
- **DSD to DSD** above 3.1 MHz, which would have to be remembered at the full rate.
- A modulator that cannot keep its state. All in this repo can; one of your own needs `save` and `restore` of [`Modulator`](../../host/engine/crates/dsp-api/src/api.rs).
- **Another output rate** is another stream, with the gap that the target and the DAC make of it. The old stream now ends softly, and the new one can begin so.
- **Corrections** (`processes`) are chosen in the config, not while music plays. So there is no change to hear.

## What was tried and dropped

| Idea | Why not |
| --- | --- |
| Shorter with a better curve | no curve is better than the bound: 65 ms for a bass note at full scale |
| Kaiser, raised cosine, polynomials | 4 to 16 dB worse at the same 80 ms |
| The treble in 10 ms and the bass in 80 | the two no longer add up to something between old and new: up to 0.3 dB over full scale in our music, and it is finished no sooner |
| Waiting for the right moment, up to 100 ms ahead | in music with a bass there is none: 2 of 100 places gained anything, 0.1 ms on average |
| Equal power between two songs | up to 2.8 dB over full scale. The dip of 3 dB in the middle of ours lasts 30 ms |
| Counting on masking | 50 ms sooner in dense music, at the word of a rough model |
| Turning down the finished words in the network's thread | needs a second rounding with dither there, and cannot be done in DSD |
| DSD: a second modulator from silence, spliced where the running sums meet | the noise shapers do not agree at the splice; going back to a kept state has no splice at all |
| A shorter ring | gains the delay and gives up the protection. With the detour the ring costs no delay |

## Try it

In `host/engine`; nothing here makes a sound. `DIR` is an empty folder.

```sh
python3 crates/dsp-change/design/heard.py signals DIR
ZF_HEARD=DIR ZF_HEARD_SETUP="pcm176 in-buffer soft-edges" cargo test -p engine-core --test heard     # "pcm176" alone: as before; "seeks" with it: 16 seeks
python3 crates/dsp-change/design/heard.py judge DIR
```

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Threshold of hearing | ISO 389-7:2005, table 1, the values as in [`ramp_study.py`](../../host/engine/crates/dsp-level/design/ramp_study.py) |
| Auditory bands | B. Glasberg, B. Moore, "Derivation of auditory filter shapes from notched-noise data", Hearing Research 47, 1990 |
| What a fade throws onto other frequencies is the spectrum of its slope | common knowledge; the bound as a convex program, and its answer by cutting planes, worked out here |
| Cosine sums as a window with few terms | common knowledge (Blackman and Tukey 1958, Nuttall 1981); these three terms were found here |
| Length from the music, 3 dB of margin, nine lengths, the table | new here: [`lengths.py`](../../host/engine/crates/dsp-change/design/lengths.py) |
| 60 ms at least between two songs | chosen, a matter of taste |
| Changes in close succession share a budget: whole for 0.25 s, gone after 0.5 | worked out here; the times are those over which the ear and our ruler gather |
| A ring with one writer and one reader; compare-and-swap | common knowledge; the detour was worked out here |
| Going back to a kept state of the modulator | common knowledge in search algorithms; its use for a change here |
| Forward-backward linear prediction by least squares | T. Ulrych, R. Clayton 1976; L. Marple 1980; in the textbooks since. Order 128, 93 ms, the damping and the test for a cut: worked out here |
| Prediction to continue a sound that breaks off | common knowledge: used for gaps in recordings and lost packets since the 1980s |
| Rough model of masking | spreading of 27 and 12 dB a band as in common textbooks; 15 dB below, chosen |

We know of no patent in force on any of this, and have not searched for any.

## Ask your LLM

- "Read `docs/dsp/quiet-changes.md`. My target is on the same table as the host. Shorten its queue to 150 ms, and tell me how to see when that is too little."
- "Read `host/engine/crates/dsp-change/src/length.rs`. I play at 80 dB, not at 100. Make the reference level a setting and tell me how much sooner a pause is over."
- "Read `tests/quiet.rs` in `engine-core`. I want a cross-fade of 3 s between songs when I press next. Where does it go, and what keeps it from getting louder?"

## Open

- **Nobody has listened.** All figures are thresholds and models.
- A real target and DAC: the reference receiver on the same computer got all changes in one stream without a step; a Raspberry Pi and a DAC have not been tried.
- Our "music" has no voice, no room and no quiet passages.
- A snare whose noise is at full level on the very first sample of a track is taken for a cut, and its tone swells up ahead of it for 80 ms, 5 dB softer than the beat. That is worse than before. In our mixes 3 to 6 of 100 real cuts are not found and click as before.
- Between two tracks of an album chosen to run through, a cut in the recording is left alone: it is the album's.
- A track added to the queue in the last 0.4 s of a play that ends hard follows behind the way out, not without a gap.
- From one bass note to its exact opposite a crossing needs 90 ms. Under the way into a track that is cut hard there are only 80: +2 dB at 40 Hz.
