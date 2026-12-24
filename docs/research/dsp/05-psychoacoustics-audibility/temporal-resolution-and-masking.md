# Temporal resolution of hearing, and what it does and does not imply for sample rate; temporal masking

**Summary.** Hearing resolves interaural time differences of about 10 µs and, in some monaural tasks, microsecond-
scale changes; it also has a temporal window of about 8 ms and a gap-detection threshold of about 2 ms. None of these
numbers is a requirement on the sample period: a band-limited sampled channel carries inter-channel and
event timing with a precision set by bandwidth and noise, not by 1/fs (here 16-bit 44.1 kHz noise carries a 0.1 µs
inter-channel delay to within 10 ps, computed). What a 44.1 kHz channel cannot carry is content above 22.05 kHz; every
"microsecond" experiment that has been offered as evidence against 44.1 kHz turns out, on its own numbers, to involve
either an in-band spectral change (which 44.1 kHz carries) or ultrasonic content (which only matters if heard).
Backward masking (pre-masking) is strong only in the last 1-2 ms before a sound and falls fast: a click is heard at about
-12 dB when it comes 1 ms before a louder one, -30 dB at 2 ms and -40 dB at 5 ms (§5). That is the real basis of the
pre-ringing worry; its relevance depends on the frequency at which a filter rings.

## Contents
1. The numbers: ITD, monaural fine structure, gap detection, temporal window
2. Sampling and time: what a sampled channel can and cannot represent (computed here)
3. Kunchur's experiments, the claims, and the critiques
4. "Beating the uncertainty principle" (Oppenheim and Magnasco) and the comment on it
5. Temporal masking: forward, backward, and why pre-masking matters to filter design
6. What this means for the chain

The engineering notes have nothing on temporal resolution of hearing beyond a pre-ringing paragraph ([windowed sincs](../../engineering/windowed-sinc.md)); topic
`04-phase-time-domain-apodizing/` owns the filter time-domain design, this file owns the hearing side.

---

## 1. The numbers

| measure | value | source | class |
|---|---|---|---|
| interaural time difference (ITD) threshold, low-frequency tones | about 10 µs at its best (≈ 9 µs at 700-900 Hz) | Klumpp and Eady 1956; Brughera, Dunai and Hartmann 2013 (cited by [kunchur2022] and [kunchur2023]; Brughera full text not read) | (b), secondary here |
| ITD, best stimulus and method | 6.9 µs mean of 9 trained listeners, 18.1 µs mean of 52 untrained (noise 20-1400 Hz, 70 dB SPL, two-interval task) | Thavam and Dietz 2019 [thavam2019] (abstract) | (b) |
| ITD for high-frequency pure tones | rises steeply; tone ITD sensitivity is lost above about 1.4 kHz | Brughera 2013 title/abstract record [brughera2013] | (b), record only |
| monaural fine-structure discrimination with excitation patterns matched | limit "similar to that in the binaural system", 10-20 µs class | Krumbholz, Patterson, Nobbe, Fastl 2003 [krumbholz2003] (abstract) | (b) |
| click vs click pair (equal energy) | discriminable down to Δt ≈ 10 µs, explained by spectral differences | Leshowitz 1971, via [kunchur2008] | (b), secondary |
| isospectral pulse pairs (order reversed) | sources disagree: about 200 µs (Ronken 1970; Henning and Gaskell 1981, via [kunchur2008]); 2 ms for Ronken's own study according to Feth and O'Malley, who found it depends strongly on level, on the ratio of the clicks and on the listener (below 0.5 ms to 1.8 ms at 45 dB SL) | [feth1977] (full) | (b) |
| fine structure of high harmonics | usable well above the usual 5 kHz limit for complex tones; expert estimates of the limit of phase locking run from 1.5 to 10 kHz | Moore and Sek 2009 [moore2009]; Verschooten et al. 2019 [verschooten2019] (abstracts) | (b), contested |
| gap detection in broadband noise | of the order of 2 ms | via [kunchur2008] (Plomp; Moore) | (b), secondary |
| temporal window (equivalent rectangular duration) | about 8 ms, asymmetric: shallower slope for times before the window centre than after | Moore, Glasberg, Plack, Biswas 1988 [moore1988] (abstract) | (b) |

How to read them (a/f): the 10 µs ITD is a *difference in arrival time between two ears* of two otherwise identical
low-frequency signals. It is computed by the binaural system from phase-locked firing over many cycles. It says the
reproduction chain must keep the two channels' relative timing stable to a few µs (it does: both channels share one
clock and one filter), and says nothing about the time resolution within a channel.

## 2. Sampling and time (computed here)

`scripts/temporal_checks.py`, output `scripts/temporal_checks.out`.

**Delay resolution is not 1/fs (a, e).** A band-limited signal sampled at fs is fully determined by its samples, so
*any* delay, integer or fractional, is representable: the delayed signal is another band-limited signal. What limits
how finely a delay can be detected or estimated is noise and bandwidth (the Cramér-Rao bound for time-delay
estimation is σ_τ ≥ 1 / (2π B_rms √(2 E/N0)), with B_rms the rms bandwidth and E/N0 the energy-to-noise-density
ratio). Numerical check: band-limited noise (100 Hz-16 kHz, -12 dBFS rms, 1 s) at 44.1 kHz, one channel delayed by a
fractional delay, both channels requantised to 16 bits with TPDF dither, the delay re-estimated from the cross-
spectrum phase slope:

| true delay | estimated | error |
|---|---|---|
| 10 µs | 10.000004 µs | 3.8 ps |
| 1 µs | 1.000000 µs | 0.09 ps |
| 0.1 µs | 0.099993 µs | 7.4 ps |

The sample period is 22.68 µs. A 16-bit 44.1 kHz stereo channel therefore carries interaural time differences three
orders of magnitude finer than the 10 µs the ear can use. The often-quoted "time resolution of a 16-bit sampled
system", σ ≈ 1/(2π f 2^N) (about 110 ps for 16 bits at a full-scale 20 kHz tone (e)), is the same statement for a
single sinusoid. Stuart, later the seller of MQA, wrote the same in 2004: "there is no direct relationship between the attainable temporal resolution and the sampling interval"; all questions "come down to
the same point: the bandwidth limitation is either audible or not" [stuart2004 §5.1]. In 2019 the target of 3 µs "blur" for archives is taken from interaural thresholds and Kunchur's figure,
which are about other things (§1, §3), and 10 µs for distribution from the bandwidth of today's microphones and recordings [stuart-craven2019h §2.3]; no test of blur as such is cited.

**What a sampled channel cannot do (a).** It cannot represent two events closer than about 1/(2B) as *two* separate
peaks; Kunchur's "temporal smear" (an impulse through a 44.1 kHz system has a full width at half maximum of about
29 µs, measured on a real DAC) [kunchur2023 §3.10] is correct as a statement about waveforms. The question is whether
the ear can tell. The ear's own front end is a band-limited filter bank whose highest channel is centred near 15 kHz
(§1 of `hearing-limits-and-ultrasound.md`), so it cannot resolve them as two peaks either; what it can detect is the
*spectral* consequence of the pair, and that consequence lies in the band the channel carries:

| Δt between two clicks (each half amplitude) | pair minus single click, dB at 4 / 8 / 12 / 16 / 20 kHz |
|---|---|
| 5 µs | -0.02 / -0.07 / -0.16 / -0.28 / -0.44 |
| 10 µs | -0.07 / -0.28 / -0.63 / -1.15 / -1.84 |
| 20 µs | -0.28 / -1.15 / -2.75 / -5.42 / -10.20 |
| 50 µs | -1.84 / -10.20 / -10.20 / -1.84 / 0.00 |

(|H_pair(f)| = |cos(π f Δt)|.) With equal *energy* normalisation instead, the pair is simply 3 dB louder at low
frequencies, a plain level cue. Either way, a 10 µs pair differs from a single click by a 1-2 dB tilt in the
12-20 kHz region: an in-band difference, carried exactly by any channel whose passband reaches 20 kHz. This is
Leshowitz's own explanation of the 10 µs result [via kunchur2008].

## 3. Kunchur's experiments and claims

**Kunchur 2007 (Technical Acoustics) and 2008 (Acta Acustica)** [kunchur2007] [kunchur2008] (read in full; the 2008
paper's numbers used here). A 7 kHz square wave from an analogue generator, through a switchable first-order RC
low-pass, to Grado RS1 headphones, at 69 dB SPL. (The "±3 dB, 4 Hz-120 kHz" figure in the paper is the microphone chain
used to measure the sound, not the playback chain.)
Listeners did forced-choice discrimination of filtered against unfiltered; the threshold time constant was τ ≈ 4.7 µs
(-3 dB at 34 kHz). Kunchur measured the acoustic harmonics: at threshold the 7 kHz fundamental dropped 0.18 dB and the
total level 0.23 dB, which Kunchur compares with an intensity JND of about 0.7 dB at that frequency and level (Jesteadt,
Wier and Green 1977) and concludes the discrimination is not by level but by phase/timing, giving "an upperbound of
τ ≈ 5 µs" for human temporal resolution. The 21 kHz harmonic was at about 55.5 dB SPL, below any threshold.

**Computed check (e)** (`temporal_checks.py` part 3). A first-order RC with τ = 4.7 µs gives -0.182 dB, -11.7° at
7 kHz; -1.41 dB, -31.8° at 21 kHz; -3.16 dB, -46.0° at 35 kHz. Kunchur's measured 0.183 and 1.41 dB match.

**Results as reported (b).** Group 1: five listeners aged 26-46, 10 blind trials each per τ
(τ = 0, 3.9, 4.7, 5.6, 6.8, 7.7, 10, 30 µs). At τ = 4.7 µs 86 % correct pooled (χ² = 25.9, d' = 2.26, criterion
c = 0.92); at 3.9 µs 54 % (chance); 100 % for τ ≥ 5.6 µs; two further listeners 25/25 at 5.6 µs. The trial
procedure was slow (about 20 s per stimulus, a switch with a potentiometer cross-fade variant to rule out switching
transients). In level terms the psychometric function goes from chance at 0.13 dB (7 kHz attenuation at 3.9 µs) to
86 % at 0.18 dB and 100 % at 0.25 dB (e: computed from the RC response).

**The paper's own counter-example (b/e).** Its Table III includes a listener whose upper hearing limit was **9.4 kHz** (at
69 dB SPL) and who scored 4/10 at 3.9 µs, 7/10 at 4.7 µs and 10/10 at 5.6 µs. That listener cannot have used the 14 kHz
region, let alone 21 kHz: only the 7 kHz fundamental was audible to them. The paper restricts its explanation by nonlinear
interaction to listeners whose limit is above 14 kHz. For this listener what remains is a change of the fundamental
itself: 0.18-0.25 dB and about 12-14° of phase, and the phase of a lone sinusoid is not audible. (7/10 alone is not
significant, one-sided p = 0.17; the 10/10 at 5.6 µs is, p = 0.001.) So for one listener in five the simplest reading is a
level cue of about 0.25 dB, below the usual JND, and critique 1 below is not hypothetical. It is not a switching
artefact: the paper controlled for that well (120/120 correct at 5.6 µs by three more listeners with a gradual
potentiometer in place of the switch; 46 % of 100 trials when listening for the switch itself under a 22 kHz tone).

**Critiques (d/f; stated so they can be checked).**
1. *The 0.18 dB may not be safely below threshold.* A JND from adaptive tracking (about 0.7 dB at 71-79 % correct; the
   published fit gives 0.69 dB at 60 dB sensation level (e) [jesteadt1977]) is
   not a floor for every paradigm, and the experiment has no control that applies the same 0.18-0.25 dB of flat
   attenuation (or the same 7 kHz attenuation alone) without the phase change; without it, "heard a level change"
   cannot be separated from "heard a phase/timing change". The criterion c = 0.92 also shows a strong response bias.
   The paper read in full describes three supplementary checks, all of the switching; none is a level-only control.
2. *τ is a filter time constant, not a sampling interval.* A digital channel at 44.1 kHz with a flat linear-phase
   passband to 20 kHz makes no change at 7 kHz (no phase error, ripple far below 0.01 dB for any decent filter); what it
   does is remove the 21 kHz harmonic (and above). The experiment did not test that.
3. *But Kunchur's own explanation does bear on bandwidth.* The interpretation (2008, elaborated in the 2023 review) is
   that the 21 kHz harmonic, although at about 55 dB SPL and inaudible alone, interacts nonlinearly in the cochlea with
   the 7 kHz fundamental, so its 32° phase shift is heard [kunchur2008] [kunchur2023]. If that is right, removing the
   21 kHz component entirely (what a 44.1 kHz channel does to this stimulus) should be at least as audible. That is a
   clean, cheap, testable prediction: 7 kHz square wave at 69 dB SPL with and without its harmonics above 20 kHz,
   level-matched at 7 kHz, through a measured-linear wide-band chain. I found no published test of it (open question,
   `README.md`). It would be a test of *bandwidth*, not of time resolution, and it involves a synthetic stimulus with
   a strong 21 kHz component, which music rarely has at those levels.
4. *Kunchur's reply to critics* [kunchur2022] argues temporal resolution "has no direct connection with 1/f", cites
   the 10 µs ITD, and distinguishes "temporal smear" (~1/fs) from "time-shift discrimination" (~T/2^N). Both points
   are correct as stated; neither connects the smear of an ultrasonic impulse to anything the ear's 15-20 kHz
   filter bank can resolve. The reply is addressed to a forum host's video and adds no data.
5. *Later work.* Kunchur's 2023 review [kunchur2023] restates the 4.7 µs result and adds a second experiment on
   loudspeaker driver offsets (τ = d/v = 6.7 µs) and an argument from the cochlear nucleus and VNLL's onset timing;
   the 2024-2026 magazine pieces (audioXpress, Physics Today) present the same results for a general audience
   [kunchur2024] [kunchur2026]. I found no independent replication.

**Grade: C** for "human temporal resolution of ~5 µs" (one lab, a cue not controlled, unreplicated); **not
applicable** to the sample-rate question (the stimulus difference was in-band).

## 4. "Beating the Fourier uncertainty principle"

Oppenheim and Magnasco (PRL 2013) reported listeners judging timing and frequency of Gaussian tone packets jointly
better than Δt Δf ≥ 1/4π [oppenheim2013] (author's manuscript): 12 subjects, 26 daily sessions
with Gaussian packets and 12 with note-like ones, at least 100 presentations each. The best session beat the limit by a
factor of about 13 (a professional musician, equally better in time and in frequency); the finest timing limen was 3 ms, by
another subject. In most subjects the gain came from timing. Majka et al. 2015 is similar. Thekkadath and Spanner's comment [thekkadath2015] (record only), in Reiss's words,
"showed that the conclusions drawn from the experiments were far too strong" [reiss2016 §1.3.1]. (a) The uncertainty relation bounds the *joint spread of one signal's* time
and frequency distributions; it does not bound how precisely a nonlinear observer can *estimate* a parameter (the
time of an onset, the frequency of a known sinusoid) from a noiseless signal, which is a Cramér-Rao question. So
"beating" it does not imply that anything outside the channel bandwidth is used. Kunchur makes the same point in the
review [kunchur2023 §3.9]; the inference to sample-rate requirements does not follow.

## 5. Temporal masking

**Definitions (a).** Forward (post-) masking: a sound raises the threshold for a sound that *follows* it.
Backward (pre-) masking: a sound raises the threshold for a sound that *precedes* it. Simultaneous masking spreads
mostly upward in frequency.

**Durations (b/secondary).** Forward masking lasts up to about 100-200 ms after a masker ends; backward masking only
up to about 20 ms before a masker begins, and its effective, strong part is much shorter: the offline Wikipedia
article gives "onset attenuation lasting approximately 20 ms and the offset attenuation lasting approximately 100 ms"
[wiki-masking]; a CCRMA coder project gives "post-masking ... up to 200 ms" and pre-masking "relatively short and may
last up to 20 ms" [jos-bosse]. Those round numbers hide the shape, which the hearing literature measured:

| study | probe before masker | result | read |
|---|---|---|---|
| Feth and O'Malley 1977 [feth1977], fig. 3 | a click before a click at 45 dB SL; three practised listeners, two-interval forced choice, 75 % points (read off the figure, about ±1.5 dB) | threshold re the later click: **-12 dB at 1 ms, -22 at 1.5, -29 at 2, -33 at 2.5, -34 to -45 at 5 ms** (the last is close to absolute threshold). The same gaps *after* the loud click mask more | full |
| Raab 1961 | click before click | masking falls quickly for gaps over 2 ms, more steeply than forward masking | via [rizzo1980] |
| Chistovich and Ivanova 1959 | click pairs | under 2 ms heard as one click; two clicks by 10 ms | via [rizzo1980] |
| Elliott 1962 | short tone before a 90 dB SPL noise, same ear | threshold raised by about 60 dB at 1 ms, slope change near 15 ms, about 4 dB left at 50 ms; with the masker in the other ear only about 16 dB at 1 ms | via [rizzo1980] |
| Dolan and Small 1984 [dolan1984] | tones of 0.5 to 7 kHz before noise | decays about exponentially, **faster at higher frequency**, as expected if the cause is overlap of the cochlear filters' responses | abstract |

(e/f) Three consequences. Strong pre-masking covers about 2 ms, not 20. It is weaker, not stronger, where the ear's
filters are fast (high frequencies). And for echoes 0.5-1.3 ms early it amounts to roughly -10 to -20 dB re the
transient, so an echo at -65 dB is hidden by 45 dB or more: `filter-phase-and-ringing-audibility.md` §6 uses this.

Moore's temporal-window fit has an equivalent rectangular duration of about 8 ms and is asymmetric, wider for the masker-before-signal side
[moore1988].

**Why this is the basis of the pre-ringing argument (f).** Audio codecs taught the field that noise spread *ahead* of
a transient (pre-echo) is audible when it extends beyond the few milliseconds of pre-masking, while the same noise
after the transient is hidden by tens of milliseconds of post-masking; hence block switching in AAC and MP3. The
analogy to a linear-phase filter is that its pre-ringing is a pre-echo. The analogy holds only if the pre-echo is
(1) in a frequency region where the ear is sensitive and (2) above threshold there. Codec pre-echo is broadband
quantisation noise in the 1-15 kHz region at 20-40 dB below the transient; a linear-phase reconstruction filter's
pre-ring is a tone *at the filter's cutoff frequency*. For a 44.1 kHz source that is 20-22 kHz, where thresholds are
75-100 dB SPL for the young and unreachable for most adults (`hearing-limits-and-ultrasound.md` §2-3). The size of
the pre-ring for our filters is computed in `filter-phase-and-ringing-audibility.md` §2.

**Additivity (b).** Forward and backward masking from two maskers combine more than additively in intensity terms
(Oxenham and Moore 1994, record only [oxenham1994]); this matters for codec models, not for the single-transient
filter question.

## 6. What this means for the chain

- Inter-channel timing: keep both channels in one clock domain and one filter (already the case); µs-level
  hearing does not ask for more.
- Sample rate: no temporal-resolution result found here requires an output rate above that needed to carry the
  audible band; what higher rates buy is room for a gentle filter whose ringing lies far above hearing (that is the
  design freedom an upsampler exploits; see `04-phase-time-domain-apodizing/`).
- Pre-ringing: the masking argument is only as strong as the level of the pre-ring in the audible band; at a
  20-22 kHz cutoff it is a near-ultrasonic tone (computed in the next file), so the argument is weak for 44.1 kHz
  sources and void for 88.2 kHz and above (ring frequency ≥ 40 kHz).
