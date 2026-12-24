# control: the server the player talks to

Status: built by us, not measured

The host's side of the [control API](../../../../player/control-api.md): that page explains the rules, the
[OpenAPI file](../../../../player/control-api.openapi.yaml) has every field. This crate serves both and calls the player core through one trait. `std` only, no
other crate: the JSON and the HTTP it needs are small and strict.

## Try it without sound

```sh
cd host/engine
cargo run -p engine-control --features fake --bin fake-host            # port 18800, on this machine only
cargo run -p engine-control --features fake --bin fake-host -- 18801 my-secret-token-of-22-chars
curl -s http://127.0.0.1:18800/v1/status
```

The fake host is the real server over an engine that only counts time. Every `http://` address "plays" for its `duration_s` (or three minutes); an address with `fail` in it
fails to load. It offers a few made-up filters to choose from. With `--preload`
the output `headphones` has a target that plays from its memory. Write your player against it. It ends when its standard input closes, or with Ctrl-C.

## Files

| File | What |
| --- | --- |
| [`src/engine.rs`](src/engine.rs) | the `Engine` trait, the types for levels, and `activate`, the only way an output opens |
| [`src/host.rs`](src/host.rs) | the rules: session, queue, repeated commands, levels, guards, status. No sockets |
| [`src/keep.rs`](src/keep.rs) | the file that keeps the DSP choices over a restart |
| [`src/request.rs`](src/request.rs) | every request body, field by field |
| [`src/server.rs`](src/server.rs) | listeners, threads, event streams |
| [`src/http.rs`](src/http.rs), [`src/json.rs`](src/json.rs) | the two formats |
| [`src/fake.rs`](src/fake.rs) | the fake engine, with faults to plant (feature `fake`) |

## Configure

`Config::new(name, outputs)` in `src/server.rs`; the host program fills it from its configuration file.

| Setting | Default | |
| --- | --- | --- |
| `listen` | `127.0.0.1:18800` | several addresses are possible; one can be tied to one output, so that a firewall gives a player only that one |
| `token` | none | one shared secret of 22 characters or more. **Set it before you listen on the network** |
| `host_names` | none | names clients use for this host, beside its addresses |
| `outputs` | | per output: id, lowest, highest and start level, largest single raise, highest rate |
| `state_file` | none | where the DSP choices are kept over a restart. Without it, or when it cannot be written, the interface says `kept: false`. Levels are never kept |
| `max_clients` | 16 | connections at once; event streams take half at most, so `stop` always gets through |

## How the safety rules are held

- `Level` has no public constructor. It comes from `OutputLimits::level`, which refuses and never moves a number into range.
- `activate` closes everything, puts the new output's own level in force, reads it back, and only then hands out the permit the engine needs to open the output. If a step
  fails, it mutes again and reads that back too.
- Before a play the server compares the engine's level with the one it believes. They differ: no play.
- `tests/safety.rs` plants eight faults in the engine, and sends 4000 random requests from two clients, old ones repeated among them: no level may rise except by a raise that
  was accepted, from the level its sender saw.

No thread here is an audio thread. The engine is locked for short calls only (up to 2.5 s in one case: a stop while a target loads a stream into its memory), and the number of threads never changes after the start.

## Test

```sh
cargo test -p engine-control
cargo build -p engine-control --features fake --bin fake-host
python3 crates/control/tests/openapi_check.py target/debug/fake-host   # needs PyYAML and jsonschema
```

The last one checks the examples of the page, every operation and the events against the OpenAPI file.

## Ask your LLM

- "Read `player/control-api.md` and `crates/control`. Add a token per client with the right to `read` or to `control`, stored as a hash, with tests. Update the page."
- "Read `crates/control/src/host.rs`. Look for a sequence of late, repeated or reordered requests that makes the host play louder than the user asked. If you find one, write it as a test first."
