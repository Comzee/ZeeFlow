# dsp-api: what a DSP part looks like

The small traits and types that every filter, limiter, shaper and modulator is written against, and a list of parts by name. The host knows only this crate,
so a new part is a new crate and one line in the program. No dependency beyond std.

`Status: built by us, not measured`: there is nothing to measure here, the tests are the check.

| File | What |
| --- | --- |
| [`src/api.rs`](src/api.rs) | the traits: `FirDesign`, `Resampler`, `Process`, `LinkedProcess`, `VolumeStage`, `Quantiser`, `Modulator`; the rules they share stand above each |
| [`src/registry.rs`](src/registry.rs) | `Registry`: parts by kind and name, each registered as a function that makes it |

## Rules for a part

- Samples are `f64`, full scale is 1.0, one object per channel. Two channels may run on two threads at once.
- A process that must see both channels at once, like a limiter with one gain for the two, is a `LinkedProcess`: one object for all channels, added with
  `add_linked_process`. It runs behind every per-channel process, on one thread, so keep it cheap.
- Allocate when you are made. After that, processing allocates nothing in the steady state and never waits.
- `reset` brings back the state of a new object: after it, the same input gives the same output.
- Say your delay truthfully. The host removes it, so that a track has exactly as many samples as it should.
- **A maker that cannot do what is asked returns `None`**, for example for a rate it was not designed for. The host then refuses with a reason. It never takes
  another part instead.
- A part that panics ends the play with `dsp_failed`; the host lives on.

## Add a part

```rust
// crates/dsp-mine/src/lib.rs
pub fn register(r: &mut dsp_api::Registry) {
    r.add_process("my-eq", Arc::new(|setup| my_eq(setup.rate_hz, setup.channels)));   // Option<Vec<Box<dyn Process>>>
    r.add_quantiser("my-dither", Arc::new(|setup| my_dither(setup.rate_hz, setup.bits, setup.channels)));
    r.add_modulator("my-dsd", Arc::new(|setup| my_dsd(setup.rate_hz, setup.channels)));
    r.add_filter("my-filter", Arc::new(|source_hz, output_hz, channels| my_filter(source_hz, output_hz, channels)));
    // What the listener reads in the player. Without it the part works, but shows only its name.
    r.describe(Kind::Filter, "my-filter", About::new("Short plain name", "One line: what you gain and what you pay.", Cost::Low)
        .group(Group::LightOnCpu)                                    // where it stands in the list
        .offers(|source_hz, output_hz| output_hz % source_hz == 0)   // cheap: no filter is designed for it
        .measured_ns(12.0));                                         // measured, never guessed; also .recommended(), .recommended_1x(), .recommended_hires(), .only_1x(), .only_hires()
                                                                     // a process: .source_only() (ahead of the filter only), .idle_elsewhere() (nothing to do at other rates)
}
```

1. A folder in `crates/` is a member of the workspace by itself. Depend on `dsp-api`.
2. Add the crate to [`zeeflow-host/Cargo.toml`](../zeeflow-host/Cargo.toml) and its `register` to `parts()` in [`lib.rs`](../zeeflow-host/src/lib.rs).
   `cargo test -p zeeflow-host --test parts` then tries it at the rates it claims.
   A process that changes quiet music on purpose, such as a gain or an equaliser, also goes into the list `CHANGES_QUIET_MUSIC` in
   [`tests/parts.rs`](../zeeflow-host/tests/parts.rs); any other, such as a limiter, must leave quiet music as it is.
3. Filters and dithers are now in the player's list. A process is named in the config: `processes = ["my-eq"]`.

A FIR filter needs only its design: `add_fir(design, convolver)` joins it to a convolution engine. The host passes the one of `dsp-convolver`. Two parts of one kind with the same name stop the program at its start.

A modulator gets music at the DSD rate, 1.0 being 0 dBFS, and makes 50 % modulation of it. Before it the music goes from the chosen filter's rate up to the DSD rate; that
step is one for the whole program, `set_dsd_step`.

A part that has to know the volume is a `VolumeStage`: it takes the place of the volume, one for the whole program (`set_volume_stage`), and is told the volume,
the one the listener called right, and the ceiling, always together. [`dsp-loudness`](../dsp-loudness/src/lib.rs) is the one there is.

## Test

`cargo test -p dsp-api` in `host/engine`.

## Ask your LLM

- "Read `host/engine/crates/dsp-api` and `crates/dsp-basic/src/limiter.rs`. Write a crate `dsp-eq` with a parametric equaliser as a `Process`, test its frequency
  response against the formula, and add it to the host."
- "Read `host/engine/crates/dsp-api/src/api.rs`. Here is my filter in (C, Python). Port it to `FirDesign` and show with a test that both give the same taps."
