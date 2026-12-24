# The player core

Joins everything: takes the queue from the [control server](../control/README.md), tracks from the [loader](../loader/README.md), runs the DSP and feeds the
[sender](../sender/README.md). The crate is `engine-core`; `CoreEngine` implements the trait `Engine`.

`Status: built by us, not measured`: tested on a simulated output, and through the real sender into the
[reference receiver](../../../../protocol/reference/README.md). Not yet with a DAC.

```
 loader ──> feed ──> filter ──> fade ──> volume ──> processes ──> dither ──> ring ──> pull ──> sender
 (RAM)      └───────── dsp-0: left, dsp-1: right ─────────────────────┘    0.4 s     sender's thread
                                                     └> DSD step ──> modulator ┘   (in place of the dither)
```

| File | What |
| --- | --- |
| [`lib.rs`](src/lib.rs) | the commands; each returns at once |
| [`worker.rs`](src/worker.rs) | the thread `dsp-0`: which samples come next, starts and ends streams |
| [`choice.rs`](src/choice.rs) | what can be chosen for an output and what is chosen; which rate goes out |
| [`speed.rs`](src/speed.rs) | measures what each DSP part costs on this computer; `choice.rs` refuses what is too slow |
| [`chain.rs`](src/chain.rs) | the DSP of a stream, and the thread `dsp-1` |
| [`ring.rs`](src/ring.rs) | finished audio, with a label on each piece: which track, which place |
| [`audio.rs`](src/audio.rs) | the sender's callback: copies, never waits for a lock |
| [`shared.rs`](src/shared.rs) | what the threads share |

## How it behaves

- **Exact length.** `N` samples in, `N × ratio` out: nothing before the first, nothing after the last, nothing between two tracks of one rate. The filter's delay is
  removed. Another rate means another stream, with a short gap.
- **Bit for bit** without filter, at 0 dB, without trim, when the DAC's word length is at least the file's. Then a configured dither
  stays out of the way too.
- **With a filter** music goes out at the highest rate in the family of the source that the filter offers, up to the chosen format and never above `max_rate_hz`.
  A source above `max_rate_hz` is refused.
- **Another filter, dither or format** ([over the API](../../../../player/control-api.md#choosing-the-dsp)) is heard from the next track, or at once: then the track starts
  again where it was, in a new stream. What does not concern the music playing, such as the filter for hi-res during a CD, changes nothing there. A choice is checked
  without designing a filter; a filter that fails later ends the play with `dsp_failed`.
- **DSD** (`dsd64` to `dsd1024`), native or inside PCM (DoP), where the output's config says that the DAC takes it. The chosen filter goes up to 705.6 or 768 kHz, at least 4 times
  the source; volume, fades and limiter work there; then come the step to the DSD rate and the modulator. 0 dBFS becomes 50 % modulation. A pause is modulated silence, and where
  nothing is there to send the DSD silence pattern goes out, never zeros, which in DSD are full scale. PCM to DSD is another stream.
  A stream that plays out ends with 12 to 14 ms in which the modulator's noise is [led to its balance](../../../../docs/dsp/chain-changes.md): the click falls from -37 to -74 dB at DSD64. A stop, a new play or a switch cuts it where it is.
- **Fades** of 10 ms at pause and seek; a new volume is a ramp of 20 ms.
- **Commands are heard about `buffer_ms` later**, plus what the target holds: the ring is already full of finished music. Stop is immediate on the host.
- **A process sees one channel**; one that needs both, such as a limiter with one gain for the two, runs behind the others (`LinkedProcess`).
- **The position is what is heard**, as the target reports its queue with every request; the DAC's own delay is not in it. A switch goes on with the first frame that did not go out, because the target
  plays out what it has: no frame is lost and none comes twice.
- **A target that preloads** (`preload = true`) is silent until it has the end mark, then plays from its memory without a connection. So the host shows `loading` until then, and after it
  `playing` for as long as the stream lasts, with the place reckoned from the clock. While it loads, a stop closes the connection without the end mark and the target drops everything;
  a seek or another filter means to load again. Once it plays, nothing reaches it: seek and switch are refused, and after a stop `plays_on` says for how long it still plays, and how loud. Pause and volume are refused from the
  start of the stream. The next stream starts when the target should be done.
- **Late data**: silence, counted in `underruns`. With `preload = true` the callback waits up to 1.5 s instead, because the target would store the silence. If the music takes longer than that, there is silence in the target's memory.
- **Every stop has a number.** Audio made before it can no longer reach the ring. An output opens only with a level that was checked for it.
- A part that crashes ends the play with `dsp_failed`, not the host.
- FLAC only, mono or stereo, 44.1 to 192 kHz.

## Test

In `host/engine`, on simulated devices only:

| Command | What |
| --- | --- |
| `cargo test -p engine-core --test core` | gapless, seek, pause, volume, errors, preload of the next track; every sample is compared; another filter during a play, frame by frame; a target that preloads |
| `… --test dsd` | the bits turned back into music: level, length, tracks without a seam, pause, the click at the end, native against DoP; and no zeros in a DSD stream, in eleven cases from start to a play given up |
| `… --test races` | thousands of commands at random moments, then a play that must be perfect |
| `… --test alloc` | no allocation while music runs |

## Ask your LLM

- "Read `host/engine/crates/core`. Follow one sample from `Track::read` to `PullSource`, and name the thread and the lock at each step."
- "Read `host/engine/crates/core/src/chain.rs`. I want a crossfade of 3 seconds between tracks as an option. Where does it go, and what happens to the position?"
