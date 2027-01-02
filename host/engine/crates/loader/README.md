# loader: from an address to samples in RAM

Status: built by us, not measured

The player names a track by an address, such as `http://192.168.1.20:8878/t/4711.flac`. This crate fetches it, decodes the FLAC, and keeps the list: the
current track, and the next one, loaded while the current one plays. The whole track ends up in RAM ahead of the output, so neither disk nor
network can disturb the music. It plays nothing and writes nothing to disk.

`std` only, no other crate. The FLAC decoder is our own ([`src/decode.rs`](src/decode.rs)), written from [RFC 9639](https://www.rfc-editor.org/rfc/rfc9639) and compared
sample for sample with ffmpeg's in the tests.

```sh
cargo test -p engine-loader                                   # a small HTTP server on 127.0.0.1 plays the player
ZF_REQUIRE_FFMPEG=1 cargo test -p engine-loader --test ffmpeg # fails, instead of skipping, without ffmpeg
cargo test --release -p engine-loader --test memory -- --ignored --nocapture   # 10 minutes of 192 kHz / 24 bit: needs 3 GB
```

## Use

| Call | Does |
| --- | --- |
| `Config::new(&["http://192.168.1.20:8878"])` | the only origins ever fetched from, and the defaults below |
| `Loader::start(config)` | one worker thread; dropping the loader ends it |
| `set_list(&[Entry { id, uri }], start)` | replaces the list. A row whose id and address stay keeps what is loaded. Without `start` the current row must be in the list while it is in use. An error changes nothing |
| `select(id)` | starts loading this row now |
| `advance()` | the next row becomes the current one, without a second fetch if it was preloaded |
| `stop()` | gives up every load and the RAM; keeps the list |
| `current()`, `next()`, `slots()`, `wait_*()` | `Loading`, `Streaming(track)`, `Ready(track)`, `Failed(why)` ... |
| `Track::read(frame, &mut [i32])` | copies samples: no lock, no allocation, no system call |

| Setting | Default | |
| --- | --- | --- |
| `lead` | 3 s | audio decoded before a track may start (`Streaming`), while the rest still arrives |
| `connect_timeout`, `header_timeout`, `body_timeout` | 3, 5, 120 s | |
| `max_body_bytes`, `max_pcm_bytes` | 1 GiB, 2.5 GiB | per track |
| `ram_budget_bytes` | 2.5 GiB | everything held at once. Small computer: lower all three |
| `max_entries` | 256 | rows of the list |
| `require_md5` | on | refuse a FLAC that carries no checksum |

It takes FLAC with 16 or 24 bit, 1 or 2 channels, 44.1 to 192 kHz in both rate families. Anything else is refused by name and never converted.

**RAM.** 16-bit samples take 2 bytes each, 24-bit ones 4. Ten minutes of 192 kHz / 24-bit stereo are 879 MiB, plus the FLAC file while it loads, so up to about 1.5 GiB for
one track. The default budget takes one of about 20 minutes. A next track that does not fit waits until the current one is done. A CD track of five minutes needs 50 MiB.

## How it works, and why

- **Progressive.** After every read from the network the decoder takes each FLAC frame that is complete. A frame is shown to readers only after its checksum passed. The first bytes
  give the whole length, so the memory is reserved at once and a track that is too big fails early.
- **The same result as a whole load.** The end of the file, the number of samples and the MD5 are checked when the last byte is in. A track that fails there
  says so itself (`Track::failure`), and what was decoded stays readable.
- **Generations.** Each selection and each stop raises a number, and a load that finishes under an old number is thrown away. So a slow load can never start the wrong song.
- **Cancel within 20 ms.** Every wait is cut into short pieces that look at a flag. That is why the connect in [`src/sys.rs`](src/sys.rs) uses system calls directly: Linux only.
- **The allow list compares addresses, not text.** `http://192.168.1.20:8878@evil/` begins like an allowed origin. The address is parsed once, strictly; names are refused, because
  whoever answers a name decides where it points. No redirect is followed.
- **One declared length.** The answer needs a `Content-Length`; a body that is shorter or longer is an error. A cut-off file can so never pass for a whole one.

## Not here

WAV and files on the host's own disk. Both fit behind the `Source` trait in [`src/lib.rs`](src/lib.rs), which turns an address into a `Track`.

## Ask your LLM

- "Read `crates/loader`. Add WAV: 16 and 24 bit PCM, `WAVE_FORMAT_EXTENSIBLE` too, decoded as the bytes arrive like FLAC, with tests for cut-off and lying headers. Then add `audio/wav` to the formats the core reports."
- "My host has 2 GB of RAM. Choose the limits in `Config` for it and explain what happens to a long high-rate track."
