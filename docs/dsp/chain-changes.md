# Changes in the middle of the music

`Status: built and measured by us` (digital measurements; the player core uses `end_dsd`, and for the filter a [line of its own](../../host/engine/crates/core/src/line.rs) that works like `Seam` and at any ratio). Code: [`host/engine/crates/dsp-seam`](../../host/engine/crates/dsp-seam/src/lib.rs). The core that plays today: [`host/engine/crates/core`](../../host/engine/crates/core/README.md).

A player is a chain: decode, filter, volume, corrections, dither or DSD modulator, output. The steps themselves have pages of their own. This page is about the moments at which the chain *changes*: you try another filter, a track of another rate follows, a DSD stream ends. Without special care each of them is a gap or a click. Volume, pause, seek, stop and "next" have [a page of their own](quiet-changes.md).

## What there is

| Part | What it does | What you gain | What you pay |
| --- | --- | --- | --- |
| **`Seam`** with `fade` 20 ms | another filter while the music runs | compare two filters without a gap: nothing above −149 dBFS is added | both filters run for 20 ms and until the old one has rung out; 20 ms more delay all the time |
| **`Seam`** with `fade` 0 | the next track has another source rate, the output rate stays (44.1 kHz, then 88.2 kHz, both to 705.6) | an album of mixed rates without a gap, exact to −301 dB with filters that ring no longer than 20 ms before a sound | the same 20 ms of delay |
| **`end_dsd`** | ends a DSD stream | the click at the end falls from −36 to −75 dB at DSD64, from −50 to −93 at DSD256 (`seven-pair`) | about 14 ms of silence at the end of the stream |

All three are meant as defaults; the figures are in the table. What the core does today: another filter, or a track of another rate, goes on in the same stream when the output rate stays the same; another output rate starts a new stream with a short gap; a DSD stream that plays out ends with `end_dsd`; one that you stop is cut at whatever bit it has reached, or, with [`changes = "in-buffer"`](quiet-changes.md), turned down and ended the same way.

## Another filter, another rate

**The idea.** A filter begins before its first sample and ends after its last: it rings. Put two outputs end to end and both rings are cut off. The right answer is their *sum*: the end of the old one lies over the beginning of the new one. This is exact, because filtering a sum is the same as summing the filtered parts.

- **Between two tracks** the old filter gets its music, the new one gets its own, and the overlap is added.
- **In the middle of a track** the old filter gets the music times a weight that falls from 1 to 0 in 20 ms, and the new one gets the rest. What is faded is the *input*. Each filter sees a smooth end or beginning.

A 1 kHz tone at half level, 44.1 to 705.6 kHz. The loudest thing above 3 kHz around the change, in dBFS (−150 is the floor of the measurement); `cargo run --release --example filters -- kaiser closed-linear`:

| From, to | At once | 1 ms | 5 ms | 20 ms |
| --- | --- | --- | --- | --- |
| `kaiser` to `closed-linear` | −46 | −134 | −150 | −150 |
| `kaiser-long` to `quick-linear` | −38 | −126 | −149 | −150 |
| `closed-linear` to `closed-minimum` | −16 | −83 | −126 | −149 |
| `deep-linear` to `deep-minimum` | −16 | −84 | −127 | −149 |
| `closed-long-linear` to `gauss-early` | −57 | −150 | −150 | −150 |
| `closed-linear` to itself | −150 | −150 | −150 | −150 |

From a linear-phase to a minimum-phase filter the tone's phase moves a little during the change. That is the difference between the filters, not a fault.

**How it fits any filter.** Our filters give their output with the delay taken off, so nothing comes before the first sample. To get the beginning, `Seam` feeds zeros ahead of the music, and zeros behind it until the old filter has rung out. No filter had to be changed, and it works with [the engine](resampling.md), the [adjustable convolver](convolver.md) and anything else that is a `Resampler`, at any ratio: also from 44.1 to 768 kHz, where a source sample is 2560/147 outputs. New zeros are counted so that the two filters' outputs fall on the same places. Without a filter the samples go through unchanged, except that NaN, infinity and values above 10¹² or below 10⁻¹⁰⁰ become silence, as in the engines.

**The reserve.** What the next filter may still change cannot be given out yet, so the last 20 ms are held back.

- **In the middle of a track** 20 ms are enough for every filter. If the new one rings longer before each sound than what is still open, the fade begins that much later: 0.1 s with `sinh-sinc-16k`, 0.45 s with `sinh-sinc-1m`, both to 705.6 kHz.
- **Between two tracks** nothing can wait. Of what the new filter rings ahead of a track that begins loud, only the last 20 ms are kept, or more if the old filter is further behind its input. The old filter's ringing is kept in full.

Loud noise and tones up to the change and from it on, against the exact sum, largest error:

| | Error |
| --- | --- |
| `free-ratio` to `free-ratio-closed`, 44.1 → 705.6 kHz or 48 → 44.1 | −313 dBFS |
| `free-ratio` to `sinh-sinc-16k`, → 705.6 or 768 kHz | −165 |
| `sinh-sinc-16k` to `sinh-sinc-8k` | −160 |
| `free-ratio` to `sinh-sinc-1m` | −136 |
| `sinh-sinc-1m` to `free-ratio` | −309 |
| a track of 44.1 kHz, then one of 88.2 or 96 kHz, both with `sinh-sinc-8k` | −148 |
| the same, 44.1 then 48 kHz to 768 kHz, `free-ratio` | −295 |

**Memory** is asked for only by `Next::new`, never while the music runs. It lets the new filter run through a single click to see how far it is behind its input and how long it rings (down to −140 dB); that takes a moment, up to seconds with 16 million taps, so make it on another thread, like the filter itself. After the change the replaced one comes back through `take_retired`: keep it for the way back, or throw it away elsewhere.

**Limits.** One change at a time. A filter that is far behind its input (1.1 s with `sinh-sinc-16k`) gives nothing until it has read that much, so the host must feed the music ahead of time.

```rust
let reserve = 705_600 / 50;                                        // 20 ms, in output samples
let mut left = Seam::new(Next::new(filter, 16, 1, 0, reserve));    // per channel; 16 outputs for 1 input
left.feed(&input, &mut output);
let next = Next::new(other, 16, 1, 882, reserve);                  // elsewhere; hands over in 20 ms of source
left.change(next)?;                                                // from the next sample on
left.end(&mut output);                                             // exactly 16 outputs per input have come out
```

## The end of a DSD stream

**The problem.** A DSD stream is music plus very loud noise above hearing. It stays above hearing only while it runs on. Stop it at any bit, let the silence pattern follow, and the balance of the noise is left open. That is a click.

**What we tried first** was to wait up to 4 ms for the byte at which the noise adds up to least. While music plays this works well. At the end of a stream, in silence, it lowers the click by 0 to 1 dB in the median, by up to 4 in the worst case:

| Loudest moment below 20 kHz, median / worst of 40 ends, dB | Cut at once | Best byte of 4 ms | `end_dsd` | Never ended |
| --- | --- | --- | --- | --- |
| `simple-2`, DSD64 | −37 / −28 | −37 / −31 | **−65 / −61** | −66 / −63 |
| `seven-single`, DSD64 | −36 / −27 | −37 / −31 | **−71 / −60** | −109 / −107 |
| `seven-pair`, DSD64 | −36 / −27 | −37 / −31 | **−75 / −63** | −117 / −115 |
| `seven-pair`, DSD128 | −43 / −35 | −43 / −37 | **−83 / −75** | −151 / −148 |
| `seven-pair`, DSD256 | −50 / −39 | −51 / −43 | **−93 / −84** | −154 / −152 |

0 dB is a sine at 0 dBFS. `cargo run --release --example clicks`

**Why waiting fails.** In silence the bits are the noise, all +1 or −1. Eight of them add up to an even number. So the sum at the end of every byte is an even number plus one fixed fraction, which the music left behind. If the fraction is 0.6, no byte is better than 0.6.

**What `end_dsd` does.** It reads the fraction off 2 ms of silence. Then it feeds the modulator a very slow swell whose sum is just that fraction: 9 ms long, at most −76 dBFS at DSD64, and next to nothing above 250 Hz. After it there are bytes at which the sum is nought, and it ends at the one where the next sum is smallest too. No clock, no state from before is needed: it looks at the bits only.

Then comes the byte `0x69`, over and over. Of all 256 bytes only it and its inverse have as many ones as zeros *and* balanced first and second moments, so it adds nothing of its own, wherever it starts.

The modulators that look ahead give their last 2048 bits only when that much silence has been fed after the music. `end_dsd` expects this to have happened.

## What the core could take over

Proposals, in the order in which we would do them. Each stands alone.

1. **`end_dsd` at the end of a DSD stream: done.** When the queue has played out, or the next track needs a new stream, the core feeds as much silence as the modulator says it holds back (`Modulator::delay`), and the `end_bytes(rate)` bytes of `end_dsd` follow: 14 ms at DSD64, 12.5 at DSD256. Not at a stop, a new play or another filter with "now": there the stream is cut at once. The modulator is ahead by all the music that waits in the ring, so a quiet end could come only behind that, up to 0.4 s later. With `changes = "in-buffer"` it can: the modulator [goes back](quiet-changes.md#how-it-works) to where the stream is, and a stop ends with `end_dsd` too.
2. **The exchange of filters in the core: done,** in [`line.rs`](../../host/engine/crates/core/src/line.rs), for whole and broken ratios. A chosen filter is heard without a new stream if the output rate stays, and a track of another rate needs a new stream only if the output rate changes.
3. **A list of the DAC's rates** beside `max_rate_hz`**: done,** `rates_hz = [48000, 96000, 192000]`. Some devices take only one family, or leave out 176.4.
4. **A rule for the case that no rate of the source's family fits: done,** the setting `rate`, see below.
5. **Say what would help.** When a setting is refused, try single changes (another filter, format, rate) and name those that work. Each piece of advice has then been tried. With single changes alone 40 % of the refusals in our tests stayed without advice; pairs that begin with the format or the rule covered the rest.

### Which rate to send

| Rule | Takes | 48 kHz music, limit 705.6 kHz, DAC takes both families |
| --- | --- | --- |
| **own family** (`own-family`, the start) | the highest rate up to the limit in the source's family | 384 kHz |
| as needed (`as-needed`) | the highest rate up to the limit that the DAC takes and the filter reaches, from either family | 705.6 kHz |
| fixed (`all-44k`, `all-48k`) | one rate for all music | 705.6 kHz or 384 kHz; a track that the filter cannot bring there is refused |

Three details that matter:

- **Highest number or highest multiple.** 705.6 and 768 kHz are both 16 times their base. `as-needed` takes the higher number: it sends CD music to 768 kHz, at the ratio 2560/147. That took 1.3 to 1.6 times the computing time of a whole ratio in the whole player. `own-family` stays at 705.6.
- **Write a wish as `16x` or `DSD256`**, not in hertz. A limit of 705,600 shuts out 768,000, so 48 kHz music falls to 384.
- **"As needed" is for DACs that lack a family or some rates.** Where both families are there, it costs the broken ratio.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| The end of one filtered part lies over the beginning of the next | overlap-add, common knowledge |
| Fade the input and not the output; 20 ms; zeros ahead and behind; the reserve; waiting for a long filter; measuring its reach with a click | worked out here: [`filters.rs`](../../host/engine/crates/dsp-seam/examples/filters.rs), [`seam.rs`](../../host/engine/crates/dsp-seam/tests/seam.rs) |
| That filters can be changed while music plays is useful | [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, pp. 53 to 55 |
| Shape of the fade | quintic smoothstep, common knowledge |
| A cut DSD stream clicks; wait for a better moment | J. Reiss, M. Sandler, "Digital audio effects applied directly on a DSD bitstream", 7th Conference on Digital Audio Effects (DAFx), Naples 2004, section 3.6 |
| The two sums as the measure | worked out here: [`clicks.rs`](../../host/engine/crates/dsp-seam/examples/clicks.rs) |
| The sum of the bits is even whatever is decided | [parallel-modulators.md](../research/dsp/10-numerics-realtime-implementation/parallel-modulators.md), section 4 |
| The swell that takes the fraction away | new here: [`quiet_end.rs`](../../host/engine/crates/dsp-seam/src/quiet_end.rs) |
| `0x69` for silence | DSD file formats ask for equal ones and zeros; that it is the only one with balanced moments was found here (a test goes through all bytes) |
| Three rate rules, a filter for 1x and one for higher rates | the settings in the [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, sections 4.2 and 4.4; the order by multiples is ours |

## Open

- What a given DAC does by itself when a stream ends. Many mute.
- Listening comparisons: open. `clicks` and `filters` write out the figures.
- Two tracks with a filter that rings long before each sound (`sinh-sinc-1m`): what it rings more than 20 ms ahead of the second track is lost, if the first track's filter is a quick one. A host that knows the next track early could begin sooner.
- `Seam` itself does not run inside the player; the core's own line does. `end_dsd` runs there: over 40 ends through the whole chain at DSD64 the click is −74 / −60 dB with `seven-pair` (cut at once −37 / −27) and −65 / −62 with `simple-2`, the same bits native and as DoP (`cargo test -p engine-core --test dsd`).
- With `changes = "behind-buffer"`, the start without that line, a stop in DSD still clicks, on top of the step in the music itself: up to 67 dB over the threshold of hearing. `"in-buffer"` [turns it down](quiet-changes.md).
