# The player core

Joins everything: takes the queue from the [control server](../control/README.md), tracks from the [loader](../loader/README.md), runs the DSP and feeds the
[sender](../sender/README.md). The crate is `engine-core`; `CoreEngine` implements the trait `Engine`.

`Status: built by us, not measured`: tested on a simulated output, and through the real sender into the
[reference receiver](../../../../protocol/reference/README.md). Not yet with a DAC.

```
 loader ──> feed ──> source processes ──> filter ──> fade ──> volume ──> processes ──> dither ──> ring ──> pull ──> sender
 (RAM)      └──────────────── dsp-0: left, dsp-1: right ───────────────────────────────────┘    0.4 s     sender's thread
                                                                          └> DSD step ──> modulator ┘   (in place of the dither)
```

| File | What |
| --- | --- |
| [`lib.rs`](src/lib.rs) | the commands; each returns at once |
| [`worker.rs`](src/worker.rs) | the thread `dsp-0`: which samples come next, starts and ends streams |
| [`choice.rs`](src/choice.rs) | what can be chosen for an output and what is chosen; which rate goes out |
| [`speed.rs`](src/speed.rs) | measures what each DSP part costs on this computer; `choice.rs` refuses what is too slow |
| [`chain.rs`](src/chain.rs) | the DSP of a stream, and the thread `dsp-1` |
| [`line.rs`](src/line.rs) | one channel's way from one rate to another: exact in length, and another filter may take over |
| [`design.rs`](src/design.rs) | the thread `design`: makes the next filter while this one plays |
| [`ring.rs`](src/ring.rs) | finished audio, with a label on each piece: which track, which place; and detours around what a change has made old |
| [`audio.rs`](src/audio.rs) | the sender's callback: copies, never waits for a lock |
| [`shared.rs`](src/shared.rs) | what the threads share |

## How it behaves

- **Exact length.** `N` samples in, `N × ratio` out, rounded up: nothing before the first, nothing after the last, nothing between two tracks. The filter's delay is
  removed. Tracks of different source rates share a stream when the rate behind the filter is the same; the end of the one then rings over the beginning of the other. Another output rate means another stream, with a
  short gap.
- **Bit for bit** without filter and source processes, at 0 dB, without trim, when the DAC's word length is at least the file's. Then a configured dither
  stays out of the way too, up to the first sample that a process has made into something between two steps.
- **With a filter** music goes out at the highest rate that the filter offers, the DAC takes and the chosen format allows, in the families that the
  [rule](../../../../docs/dsp/README.md#which-rate-goes-out) allows. Music above that is brought down, if the filter can. What cannot be sent is refused with the reason.
  With `as-needed` music of 44.1 kHz can go to 768 kHz; when the filter has no step to any rate the DAC takes, the music keeps its own. With `all-44k` and `all-48k` a filter for whole ratios plays the tracks it can bring
  to that rate, and each of the others is refused.
- **Another filter, dither or format** ([over the API](../../../../player/control-api.md#choosing-the-dsp)) is heard from the next track, or at once. While the output rate and the
  modulator stay the same, the stream goes on: the new filter is made on a thread of its own and takes over in 20 ms. Otherwise the track starts again where it was, in a new stream. What does not concern the music playing,
  such as the filter for hi-res during a CD, changes nothing there. A choice is checked without designing a filter; a filter that fails later ends the play with `dsp_failed`.
- **DSD** (`dsd64` to `dsd1024`), native or inside PCM (DoP), where the output's config says that the DAC takes it. The chosen filter goes up to 705.6 or 768 kHz, at least 4 times
  the source; volume, fades and limiter work there; then come the step to the DSD rate and the modulator. 0 dBFS becomes 50 % modulation. A pause is modulated silence, and where
  nothing is there to send the DSD silence pattern goes out, never zeros, which in DSD are full scale. PCM to DSD is another stream.
  A stream that plays out ends with 12 to 14 ms in which the modulator's noise is [led to its balance](../../../../docs/dsp/chain-changes.md): the click falls from -37 to -74 dB at DSD64. A stop, a new play or a new stream cuts it where it is.
- **DSD inside FLAC**, with `dop_input`: 24-bit files of 176.4 and 192 kHz whose first 32 frames carry the marks of DoP are DSD64. A PCM format makes PCM of them through
  [`dsd-matched`](../../../../docs/dsp/from-dsd.md), or the filter named in `dsd_to_pcm`, to 176.4 or 192 kHz and then the chosen filter. A DSD format brings the bits to its rate in [one filter](../../../../docs/dsp/dsd-to-dsd.md), `dsd-dsd-matched` or the one named in `dsd_to_dsd`, and modulates them anew. With the format `follow`
  DSD stays DSD at the highest rate allowed and PCM stays PCM. With `direct_dsd` the bits go out as they are, at their own rate: no volume, fade, correction or limiter, a pause and a seek cut them, and the volume is locked at -3 dB for the PCM
  beside them. A frame without its mark in the middle of such a track ends the play with an error.
- **Fades** of 10 ms at pause and seek, and at a stop in PCM, which waits for that up to 0.12 s; a new volume is a ramp of 20 ms. That is `Changes::BehindBuffer`, what an output begins with.
- **Changes in what waits** (`CoreEngine::set_changes(output, Changes::InBuffer)`, in the config `changes = "in-buffer"`): level, pause, resume, seek, stop and the next track go back to the first frame that the target has not taken, cross over there within 6 to 90 ms, practically without a click: [how](../../../../docs/dsp/quiet-changes.md). With `set_soft_edges` a play that begins or ends in the middle of a sound gets 80 ms through the silence beside it. A chain that cannot be wound back, or a target that preloads, has the fades above, and so has a listening test.
- **In a pause** the whole DSP goes on with silence, so that the DAC sees the same noise as in music. With `quick_pause` it gives what it still holds and rests, and the fixed pattern of silence goes out.
- **At the start** the ring first gets 0.5 s: the 0.4 s that the target takes at once, and what it asks for next. `start_silence_ms` of silence go ahead of the music, and a first track that is shorter than that waits up to 0.25 s
  for the next one or its filter. When nothing follows it, the stream ends with its last frame.
- **Commands are heard about `buffer_ms` later**, plus what the target holds: the ring is already full of finished music. Stop is immediate on the host. With `Changes::InBuffer` only what the target holds is left, and a stop returns when the music is down: 0.1 to 0.3 s, 1 s at most.
- **Source processes** run ahead of the filter at the file's own rate, before the volume; the other processes run behind the volume at the output's rate. A correction ahead of the filter has 1/16 of the samples to do at 705.6 kHz. A repair that must see the samples of the file is refused behind the filter.
- **A process with nothing to do at a rate** can say so (`About::idle_elsewhere`): a filter above 20 kHz has no work in a file of 44.1 kHz. The music then passes untouched. Any other process that cannot run at a rate is refused with the reason.
- **A process sees one channel**; one that needs both, such as a limiter with one gain for the two, runs behind the others of its place (`LinkedProcess`).
- **The position is what is heard**, as the target reports its queue with every request; the DAC's own delay is not in it. A switch goes on with the first frame that did not go out, because the target
  plays out what it has: no frame is lost and none comes twice.
- **A target that preloads** (`preload = true`) is silent until it has the end mark, then plays from its memory without a connection. So the host shows `loading` until then, and after it
  `playing` for as long as the stream lasts, with the place reckoned from the clock. While it loads, a stop closes the connection without the end mark and the target drops everything;
  a seek or another filter means to load again. Once it plays, nothing reaches it: seek and switch are refused, and after a stop `plays_on` says for how long it still plays, and how loud. Pause and volume are refused from the
  start of the stream. The next stream starts when the target should be done.
- **Late data**: silence, counted in `underruns`. With `preload = true` the callback waits up to 1.5 s instead, because the target would store the silence. If the music takes longer than that, there is silence in the target's memory.
- **Every stop has a number.** Audio made before it can no longer reach the ring. An output opens only with a level that was checked for it.
- A part that crashes, or gives a value that is no number or 60 dB beyond full scale, ends the play with `dsp_failed`, not the host.
- FLAC only, mono or stereo, 44.1 to 192 kHz. DSF and DSDIFF files are not read.

## Test

In `host/engine`, on simulated devices only:

| Command | What |
| --- | --- |
| `cargo test -p engine-core --test core` | gapless, seek, pause, volume, errors, preload of the next track; every sample is compared; another filter during a play, frame by frame; a target that preloads |
| `… --test changes` | which rate goes out, by rule and DAC, sample by sample; another filter, dither or source rate in one stream; the turning down at pause and stop; quick pause, silence ahead, less level for PCM; the end of a short track; a correction ahead of the filter; parts that give no number |
| `… --test level` | the loudest that can still leave, as the engine tells it, against the words that do leave; a louder moment that a process behind the volume still holds; a level set while a filter is made; a lower level behind busy limiters |
| `… --test loudness` | bass and treble that follow the volume: never over the ceiling, whatever is asked in any order; off is what it was, word by word; a guard waits for them; no click at a pause and at the end |
| `… --test dsd` | the bits turned back into music: level, length, tracks without a seam, pause, the click at the end, native against DoP; and no zeros in a DSD stream, in twelve cases from start to a play given up; DSD inside FLAC untouched, to PCM and to another DSD rate |
| `… --test races` | thousands of commands at random moments, then a play that must be perfect |
| `… --test quiet` | changes in what waits: never louder, whatever is pressed how fast; hot music against a limiter; the music behind a change bit for bit; hard edges. `-- --ignored`: ten thousand commands, 80 s |
| `… --test alloc` | no allocation while music runs, nor in a change of what waits |
| `ZF_CHANGES=in-buffer …` | any of these with changes in what waits; the three tests of the old fades then do nothing |
| `ZF_HEARD=DIR … --test heard` | renders every change, for [`heard.py`](../dsp-change/design/heard.py) to say how loud it is |

## Ask your LLM

- "Read `host/engine/crates/core`. Follow one sample from `Track::read` to `PullSource`, and name the thread and the lock at each step."
- "Read `host/engine/crates/core/src/chain.rs`. I want a crossfade of 3 seconds between tracks as an option. Where does it go, and what happens to the position?"
