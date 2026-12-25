# What listeners prefer in PCM filters: blind tests, sighted reports, and where they agree

**Summary.**
1. No blind test found shows that a group prefers one phase type. The blind positives come from single listeners, on filters that also differ in response at the band edge (§1).
2. The trait with most support among sighted listeners is neither a phase nor a tap count. It is the absence of audible droop and of an audible edge (§2, §3).
3. Four people who tuned by ear ended near the same shape: linear or nearly linear phase, flat to about 20 kHz, a transition of a few kHz around half the sample rate (§4). A large camp prefers the opposite, very steep and long filters.
4. This is evidence of direction, not of proportion: forum pages are self-selected, and some people may be counted twice.

Labels: **blind**, n = listeners; **sighted**, n; *maker claims*; *measured*; *computed*. Keys are in [`sources.md`](sources.md). Theory, computed audibility and the grading of older tests:
[`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md).

## 1. Blind tests

| Test | What was compared | Result | What it can say |
|---|---|---|---|
| Archimago 2015 [archimago2015-linmin], **blind, 45** | steep linear against minimum phase, 44.1 to 176.4k | no significant preference on any of three tracks. Five people chose linear every time, five minimum every time; chance gives 5.6. The same words ("natural", "wider", "harsh") were used for both | the best group test; its filter rings long, so it is a hard case. Counts per track: [`hi-res-listening-evidence.md`](hi-res-listening-evidence.md) §8 |
| GoldenSound 2024 [goldensound-abx2024], **blind, 1** | two resampled files: HQPlayer's sinc-L and a typical lazy DAC filter | **18/20** (p = 0.0002) | that listener, aged 26, hears 21 kHz; the thread explains the result by the response near and above 20 kHz. Intermodulation in the headphone is not excluded. Nothing about phase |
| Putzeys 2026 [putzeys2026], **blind, 1, a designer** | round trips of high-rate files through 44.1k | very sharp filter **20/20**; half-band "virtually transparent" | unpublished data, against the designer's own earlier choice. Putzeys adds that the sharp one can "sound better and still be wrong". Details: [`filter-phase-and-ringing-audibility.md`](filter-phase-and-ringing-audibility.md) §5 |
| Archimago 2024 [archimago2024-dac], **blind, about 105, 86 ranked** | three devices recorded at 24/96: one minimum-phase, two linear-phase | all listeners: p = 0.175. The 42 on headphones ranked the minimum-phase one worst (p = 0.0008) | not a filter test: the devices differ in noise and jitter too |
| RME forum [rme-31302], **single-blind, 1, no score** | the DAC's filters, switched by somebody else | "almost always" the slow one: "I think I like the rolloff" | the listener names the droop as the cause |
| Audio Science Review [asr-filters], **single-blind, 1, no score** | a DAC's filters | the sharp one: "more forward, surrounding" | an anecdote |
| A Soekris user [soekris-filters-diy], **random switching, 1, no score** | two pairs of near-NOS filters on a ladder DAC | the pair with a band-limited second stage: "fuller, more intimate" | an anecdote |

A DAC-against-DAC result of 110/112 [mound2026] is sometimes quoted here. Its author removed the filters as a cause, so it says nothing about them.

**Not found:** a blind test of NOS against oversampling; of apodizing against non-apodizing by a group (one listener could not tell them apart [roon-kirollos2023]); of intermediate phase; of length
alone, with passband and phase held.

## 2. Sighted reports: where they agree and contradict each other

**Sharp or slow, in DAC menus at 44.1/48k.** Counts of people on the pages read:

| Place | Slow | Sharp | Other |
|---|---|---|---|
| RME forum [rme-31302] | 7 | 4 | 1 NOS with treble correction, 1 short delay |
| Audiogon [audiogon-fastslow] | 4 | 2 | 1 mid, 1 changes with the recording |
| Gustard R26 owners, Dec 2022 [headfi-r26-poll] | 0 | 1 | 4 mid, 2 with NOS off, 2 NOS with external upsampling, 1 NOS |

- **They agree on the words.** Slow: relaxed, organic, less tiring; also dull, less dynamic. Sharp: crisp, detailed, wider; also harsh in the treble. The measured droop of slow filters predicts this (§3).
- At least five people in one thread hear no difference [asr-filters], and several who do call it subtle.

**Phase: they contradict each other.** Minimum phase is called livelier with better attack, and also a "hyped top end" with a hole in the lower mids. Linear phase is called right in tone and stage, and also cold or
slightly smeared. Several people settled between the two, but their amounts run from a quarter linear to nearly linear [archimago2018-goldilocks; soekris-filters-2015; audirvana-sox].

**Length: they contradict each other.** Three HQPlayer users [headfi-hqp-impressions] and dCS [dcs-filters] (*maker claims*) choose shorter filters for fast, dense music and longer ones for classical and jazz. GoldenSound
recommends the very long sinc-L for transients and sinc-Mx for vocals [goldensound-guide]. Watts says that more taps improve transients [watts-headfi-p134] (*maker claims*).

**HQPlayer's filters by name.** On the pages read, about eight people name a very long sinc (sinc-L, M, Mx), about seven the Gaussian family and three the ext2 family [headfi-hqp-impressions; roon-hqp-filters]. There is no winner, and
the program's default for 44.1/48k, gauss-long, influences the count. One R26 owner takes gauss-long for instruments and sinc-Mx for voices [headfi-r26-poll]; eight R26 owners who name their filters split between the same two
families, but most post in one thread and read each other. Users who wrote their own filters for a Soekris ladder favoured slow, near-NOS and mixed-phase ones at first [soekris-filters-2015]. So ladder DACs do not point to one filter either.

**From 88.2k up,** people hear no difference or choose a shorter, gentler filter. Nobody on the pages read argues for a steep one there with a listening result.

**Under level matching** a short minimum-phase DAC and a very long linear-phase one sounded strikingly similar to one reviewer, who then heard small differences [stereophile-qx5] (**sighted, 1**).

## 3. Droop, and the words for it

| | 10 kHz | 15 kHz | 17 kHz | 20 kHz |
|---|---|---|---|---|
| Zero-order hold at 44.1k (*computed*) | −0.75 dB | −1.72 dB | −2.24 dB | −3.17 dB |
| The same at 705.6k (*computed*) | −0.003 dB | −0.006 dB | −0.008 dB | −0.011 dB |
| "Slow" on a Topping E30 (*measured* [a2a-filters]) | −0.1 dB | | about −3 dB | −5 dB |

- The same fall is called warm, relaxed and analogue by some, and veiled, foggy, dull or "behind the curtain" by others.
- **One case separates two faults (sighted, 1)** [as-70670]. A ladder DAC fed 352.8k from an interpolator without a proper filter sounded "behind the curtain". Raising the treble removed the curtain, but the highs were clean only after
  a real filter had removed the images. Droop was the curtain; images were the uncleanness.
- Some users who like NOS add a treble correction [rme-31302]: they do not want the droop.
- Small differences are hard. One listener could not reach 10/10 reliably on a drop of up to 0.5 dB above 6 kHz [asr-filters].
- **Level is a trap.** NOS and slow filters are quieter in the treble. In one review a 3 dB error between two DACs changed the bass that was reported, until it was corrected [stereophile-qx5].
- No source gives a preferred amount of droop for the top octave.

## 4. Four people who tuned by ear

| Who | Where they ended, at 44.1k | Basis |
|---|---|---|
| A community filter designer for the Soekris dam1021 ladder, five months of trials [soekris-filters-2015] | linear phase, edge 19.5 kHz, stopband from about 23.2 kHz, −0.008 dB at 20 kHz, 168 dB deep. The path went from NOS through slow, mixed-phase and near-NOS filters | **sighted**, with users; NOS stayed a favourite of some |
| A studio owner choosing for 36 channels of Soekris DACs [soekris-filters-diy] | linear phase, −6 dB at 22.05 kHz, 4k taps, 170 dB deep; preferred to a Kaiser design and to a minimum-phase one | **sighted, 1** |
| Archimago, "Goldilocks" [archimago2018-goldilocks] | flat to 20.95 kHz, about −6 dB at 22.05 kHz, stopband from 23.15 kHz, slightly towards minimum phase (SoX phase 45, where 50 is linear), 4 dB of headroom | measurements and own listening |
| Putzeys [putzeys2026] | linear phase, −0.1 dB at 20 kHz, a gentle transition that lets some images through, very low passband ripple | **blind, 1**, self-administered |

**In common:** linear or nearly linear phase, almost no droop at 20 kHz, a transition of a few kHz that lets some images through just above 22.05 kHz. The first three also have a deep stopband.

**Limits.** The first two worked on the same DAC and in the same community, so they are not fully independent. Four people are not a sample. The other camp (Chord, GoldenSound, users of HQPlayer's sinc filters) wants everything
removed by 22.05 kHz with very long filters. It is large, and its evidence is sighted too: the 18/20 of §1 shows that a difference was heard, not which filter is better.

## 5. Repeated often, without support found

- *More taps keep improving the sound.* One designer's sighted listening.
- *Long filters for vocals, short ones for rock,* or the reverse. The advisers contradict each other (§2).
- *Pre-ringing smears the music.* The 45-listener test used a steep, long-ringing filter and found no preference against it.
- *Minimum phase, or linear phase, sounds more natural.* Both were said of the same files in the same test.
- *Apodizing repairs bad masters audibly.* Users repeat the maker's reason; no report separates it from edge position and length.
- *A ladder DAC wants a certain filter.* No mechanism or measurement was found ([ladder DACs](../08-dac-architecture/r2r-ladder-dacs.md) §7).
- *NOS is purer.* The warmth that listeners like comes together with 3 dB less at 20 kHz, and no test separates the two.

## 6. What this leaves

The public evidence cannot choose between a gentle transition centred on 22.05 kHz and a steep one that ends there, nor between linear and slightly mixed phase. A level-matched blind test on one's own system can:
[`design-decisions-evidence-map.md`](design-decisions-evidence-map.md) §3 has the protocol, and [listening test](../../../dsp/listening-test.md) the one built into the host.

Not covered: two large forums whose pages could not be opened, and several makers for whom only marketing text was found.
