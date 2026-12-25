# The control API between player and host

Status: built by us, not measured

Small, plain JSON over HTTP, with the safety rules we learned from daily use built in. The host's side is
[`host/engine/crates/control`](../host/engine/crates/control/README.md): its tests cover this page over real sockets, with an engine that makes no
sound. It also has a **fake host** you can start with one command and write a player against. We have not used this interface for daily listening yet.

Use it when you write both player and host, or want either to work with somebody else's. To accept ordinary hi-fi apps as
well, add a [UPnP input to the host](../protocol/upnp/as-host-input.md).

The machine-readable schema is [`control-api.openapi.yaml`](control-api.openapi.yaml) (OpenAPI 3.1). It holds every field and limit.
This page holds the meaning.

## The shape

The **host is the server**. The player calls it, and fetches nothing from it but state. The host fetches the tracks from the player over
HTTP ([what the player's file listener must do](README.md#how-a-track-gets-to-the-host)).

| Call | Does |
| --- | --- |
| `GET /v1/info` | name, version, features, accepted formats, outputs and their limits |
| `GET /v1/status` | the whole state, once |
| `GET /v1/events` | the whole state again after every change (server-sent events) |
| `POST /v1/session` | take control |
| `PUT /v1/queue` | the list the host holds: load, preload next, hand over |
| `POST /v1/transport` | `play`, `pause`, `seek` |
| `POST /v1/stop` | stop |
| `PUT /v1/active-output` | switch the output |
| `PUT /v1/outputs/{id}/volume` | set a level |
| `PUT`, `DELETE /v1/outputs/{id}/guard` | hold a lower ceiling, end it |
| `GET`, `PUT /v1/outputs/{id}/dsp` | list the filters, shapers, modulators and formats; choose |
| `GET`, `PUT`, `POST /v1/listening-test` | a blind test between two settings: see it, prepare it, take it |

Server-sent events rather than a WebSocket: the traffic goes one way, it is ordinary HTTP, and it reconnects simply.

Every command says **what should be**, never "a bit more" or "the other one". There is no toggle, no "volume up" and no "next": to skip,
the player says `play` with the row it wants. So a command that arrives twice does no harm.

## State machine

```mermaid
stateDiagram-v2
    [*] --> stopped
    stopped --> loading: play, or queue with start
    loading --> playing: enough of the track is in RAM
    loading --> paused: start with play=false
    loading --> stopped: load failed / stop
    playing --> paused: pause
    paused --> playing: play
    playing --> waiting: data not there yet
    waiting --> playing: data arrived
    waiting --> paused: pause
    waiting --> stopped: load failed / stop
    playing --> loading: play another row
    paused --> loading: play another row
    playing --> stopped: end of list / stop / output lost
    paused --> stopped: stop / output lost
```

- `waiting` means the output runs and carries silence because the next samples have not arrived. It is neither a pause nor the end.
- When one track runs into the next, the state stays `playing`; `play_serial` goes up and `current_item_id` changes in the **same** status.
  A player must use these two, not the clock, to follow the host.
- At the end of the list the state is `stopped` and the last row stays current. `stopped_by` says why the music ended: `end`, `command` (a stop, or a switch
  of the output) or `error`. A load that fails gives `stopped` **with** `last_error`, so it
  can never look like a normal end. The host does not skip a bad track; the player decides.
- `play_serial` goes up when a start is *accepted*: the answer to your `play` already has the new number, in the state `loading`. A `last_error`
  names the number it belongs to. Pause, resume and seek leave the number alone.
- `play` with a row always starts that row, also when it is the current one and paused. `play` without a row goes on with the current one; when stopped, from its beginning. `pause` while loading: the load ends in `paused`. `pause` when stopped, or `play`
  when playing, changes nothing. A `seek` past a known end is refused (`invalid`), and so is one to a row that is not the current one (`expectation_failed`).
- `position_s` is what is heard now: the delay of the filter and what the target still holds are taken off. Only the DAC's own delay is not. While `loading` it is the
  place the track will start or go on from. It is sent about once a second while playing.

## One client wins

`POST /v1/session {"client_name": "living room"}` answers a random `session_id`. Commands carry it. The host knows one session at a time.

- If nobody holds a session, or its holder has no event stream open and sent nothing for 30 seconds, you get it. The host knows whose stream it is
  by its address: open `GET /v1/events?session_id=...`.
- Otherwise the answer is 409 `session_held` with the holder's name. Ask the user, then send `"takeover": true`. The newest wins.
- The loser's next command gets 409 `superseded`. It must show that and must not take control back by itself.
- A takeover does not disturb the music. Nor does a player that disappears: the host plays its list to the end.
- Anyone with a valid token may read the state, **stop**, and **turn the volume down**, session or not.

## The queue

One call covers three jobs. `PUT /v1/queue` replaces the whole list:

| You send | It means |
| --- | --- |
| one item and `start` | load and play this |
| the current item and the one after | preload the next, for gapless play |
| the whole album | hand over the queue: the player may now be switched off, if its files stay reachable |

`max_queue_items` in `/info` is at least 2. The host loads the current track first, then the one after.

- `item_id` names the row and never changes its content. The same song twice has two ids.
- Without `start`, while something plays, loads or is paused, the current item must be in the new list; it plays on untouched and everything around it changes. If the host has
  moved to the next track in the meantime, that item is missing from your list and you get 409 `current_missing`: read the status, build the list again.
- `queue_revision` is the number you last saw. If someone changed the list since, you get 409 `stale_queue`.
- When stopped, any list is taken, also an empty one. The current row stays current if it is in it.
- If the replaced next track is already on its way to the output, you get 409 `too_late`. Wait for the new `play_serial`.
- `trim_db` makes one track quieter, for loudness matching. The host applies it exactly at the track change, so gapless keeps working. It can
  never make anything louder.

## Volume

| Rule | How the interface holds it |
| --- | --- |
| Safe after a restart | each output starts at `start_db`; the last level is not restored |
| A level belongs to one output | the output is in the address; switching loads that output's own level |
| No jump from a stale slider | going louder needs `from_db`, the level the user saw. If the real one differs by more than 0.5 dB: 409 `level_moved` |
| No big jump | a raise above `max_step_up_db` needs `allow_large_step`, which a player sends only after asking the user |
| Quieter is always allowed | going down needs no session and no `from_db`. Below `min_db`: 422 `invalid`. The one exception is [an output that plays from memory](#an-output-that-plays-from-memory) |
| A raise that arrives twice counts once | going louder needs a `command_id`: without it a late repeat could undo the user's step down |
| A ceiling | above it: 409 `above_ceiling`. **Refused, never clamped** |

A player with a slider sends the next raise only when the last one was answered. The host moves to a new level in a short ramp, to avoid clicks.

Switching the output stops the music, keeps the queue, and sets the other output's own level before that output opens. If it does not come up, the answer is 503
`output_unavailable` and everything stays muted; send `active-output` again. Choosing the output already in use changes nothing.

**The guard** is a lower ceiling for a while, for example for a test through headphones. It carries a `generation`, a number the client raises
every time.

- A newer generation replaces the guard. The *same* generation may only lower it. An older one is refused (`old_generation`).
- `DELETE` ends it only with the exact generation, and that number is then used up. It needs no session; the same `DELETE` again is fine. So a request that was stuck in the network cannot
  loosen or reopen anything.
- Setting a guard while the output is louder than its ceiling is refused (`above_ceiling`): set the level first. Louder samples may still be on their way out for a
  moment, also from a raise that was taken back at once: then the refusal has `retryable: true`, and the same request works a little later.
- Nothing may make sound on that output above the guard, whichever client asks. Stop never ends a guard.
- The host forgets guards when it restarts. Send `expect.guard_generation` with `play`: without that guard in force the play is refused.

## An output that plays from memory

Some targets take the whole stream into their memory and play it with the connection closed. `/info` marks such an output with `preload: true`. While it plays **nothing reaches
it, not even a stop**, so tell the user to have a way to turn the sound down at the amplifier.

| State | What is different |
| --- | --- |
| `loading` | lasts until the target has the whole stream, which may be an album; it is silent until then. A stop silences it for good. A seek, or a DSP choice with `now`, makes it load again. With `play: false` it stays `loading` and nothing is sent until `play` |
| `playing` | `position_s` is reckoned from the clock. A seek, and a DSP choice with `now`, are refused |
| both | `pause` and a new level, quieter too, are refused from the start of the stream on. To change the level: stop, set it, play again |

- These refusals are 409 `out_of_reach`, with the reason in `detail` and `retryable: false`.
- While `loading`, a stop, a seek, a switch to another output or a DSP choice with `now` may take up to 3 seconds to answer, and every other call waits as long. Give your requests more time than that.
- `plays_on_s` in the output's status says how many seconds the target will still play, whatever the host does. It is `null` when nothing plays from memory.
- After a stop, or a switch to another output, the state is `stopped`, and `plays_on_s` goes on counting down. Show it: the user hears music from a host that says "stopped". It is the host's reckoning: it cannot know that
  somebody switched the target off.
- A new play on that output before it is over ends with `last_error` `out_of_reach`. The host does try, in case the target was restarted.
- A guard below the level of what still plays is refused with `above_ceiling` until it is over.
- So for such an output hide pause, let the level be set only while `stopped`, and offer DSP choices for the next track.

## Choosing the DSP

A host with the feature `dsp` offers more than one way to compute the sound, and each output has its own choice. `GET /v1/outputs/{id}/dsp` lists the options by kind:

| Kind | Chooses |
| --- | --- |
| `filter_1x` | the upsampling filter for sources of 44.1 and 48 kHz |
| `filter_hires` | the filter for sources above that |
| `shaper` | dither or noise shaper, for PCM |
| `modulator` | what makes DSD |
| `format` | rate and kind of what is sent, such as "PCM up to 768 kHz" |
| `rate` | from which family the rate comes: the file's own (705.6 kHz for a CD), the highest of either, or one rate for all music |
| `loudness` | whether [bass and treble follow the volume](../docs/dsp/loudness.md), and from which volume down |

A `format` whose `id` begins with `dsd` always sends DSD, native or as DoP. Its `rates_hz` are then the DSD rates, 2822400 or more, and never empty unless the option is refused. With the `id` `follow` the music decides: PCM goes out as PCM, and DSD inside a FLAC file as DSD; `rates_hz` then has the PCM rates, and `output_rate_hz` in the status tells which it is at the moment.
`shaper` has no effect with DSD, and `modulator` has none with PCM, so a player can grey it out; with `follow` both can count, and neither is.

`loudness` has the ids `none` and `here`: the volume set now is the one at which music sounds as loud as it should. It is refused for an output that is not in use. What `here` leaves as `chosen`, in the list and over a restart, is `from-` and that volume without its minus sign: `from-14.5` for −14.5 dB. A client may send any
such id from `from-0` to `from-120` itself. Like the volume, this kind is heard at once, also with `next_track`, without a gap and without `pending`. The one exception is an output that plays from memory: while it is `loading`, `now` makes it load again, and `next_track` changes only what the target does not have yet. Peaks are then higher than the level says, but never above full scale at the output's ceiling, or at the guard's while there is one; a guard may be refused with `retryable: true` until they are under it. `max_level_db` in `expect` means the level alone.

All other ids mean nothing to a client.

A host leaves out a kind it has nothing for. Each option has a short `name`, a `summary` of what you gain and what you pay, a `cost` class, `recommended`, and:

- `rates_hz`: the rates this output can be sent with it. Some noise shapers, for example, work only at high rates. An empty list means not known, or none if the option is refused.
- `group`: a heading, such as "Long" or "Minimum phase". The list comes in the order to show it: group by group, recommended ones first in each.
- `cpu_share`: the share of one processor core it takes at this output's present format. `cpu_share_from` says where the figure is from: `host`, measured on this
  host; or `author`, measured on the machine of whoever wrote the option (for the parts in this repo one core of an Intel i9-12900K) and scaled to the rate. A slower computer needs
  more than an author's figure says, so label it. `null` means not measured. A host may
  measure later, while nothing plays, so read the list again when you show it.
- `refused`: why this output cannot use it, for example its rate limit or too little processor. Show it, greyed out, with the reason.

`PUT` changes only the kinds you name in `choose`, all of them or none:

- `"when": "next_track"` (the default): from the next track that starts. If the output rate and the modulator stay the same, there is no gap; otherwise a short one. Until then the
  status has the new choice with `pending: true`.
- `"when": "now"`: the music goes on with it. If the output rate and the modulator stay the same, it takes over without a gap; otherwise the current track starts again at the place it had reached. `play_serial` stays, and paused stays paused. `position_s` jumps ahead by up to
  0.4 s at once, because the target first plays out what it holds; no music is lost.
- An id the host does not have is 404 `no_such_option`. One this output cannot use, alone or together with the other choices, is 409 `option_refused`, with the reason in `detail`.
- The volume and its rules are untouched. An option that fails while it plays ends the play with `last_error` `dsp_failed`; the host never takes another one by itself.
- The host keeps the choice over a restart if `kept` is true. A host that lives in RAM may have nowhere to write it. If the default in the host's own configuration is
  changed, that newer default wins.

## Listening test

A host with the feature `listening_test` can make two versions of a passage and play them blind. How it works and what it shows is in
[docs/dsp/listening-test.md](../docs/dsp/listening-test.md); this is how a player drives it.

1. `PUT /v1/listening-test` names what B differs in from what plays now, and the passage, or leaves the passage to the host. The answer comes at
   once; the versions are made in the background (`stage` is `preparing`), and the music goes on. Ask again with `GET` until `stage` is `ready` or
   `failed`; `failed` has the reason in `why`, for people. Pause the music if a person is going to read the report: when the track ends and leaves the
   queue, its test cannot be played any more.
2. `report` says what the hearing model thinks of the difference. **Show it before the test begins**: below the threshold means an evening for
   nothing.
3. `POST` with `do: begin`, the `task` and the most `rounds` (one of `lengths`). The order is drawn then, and `session.seal` is its checksum.
4. `do: listen` with a `button`: `a`, `b`, `x`, `y`; in the rounds of a preference test `one` and `two`. Then `do: answer`: `a` or `b` for what X is,
   `one` or `two` for what is liked better. An answer is taken once what is hidden **was heard** (`may_answer`), about 0.6 s after the
   `listen` (show that it is on its way); before that, or when the `listen` was refused, it is `not_listened`. The next round begins with the answer,
   and with A (or One).
5. The first rounds are the **check** (`stage` is `check`): known differences, and `last_right` says after each answer whether it was right.
   `skip_check` goes on to the rounds. In the `rounds` nothing says how it goes.
6. The test ends by itself: `stage` is `over`, and `result` has the verdict, the figures, the whole order (`opened`) and the `key`, whose
   SHA-256 is the seal. `give_up` ends it early, and then it shows nothing. The versions stay for another test until `close`, or until nothing was sent
   with `POST` for 10 minutes: then `left_alone` is true, the music pauses, and a test under way is given up. Asking with `GET` does not count.

- **The host keeps the secret.** No answer, event or status depends on what X is before the test is over, and every `listen` does the same work. A player
  should not log the presses' answers anyway: there is nothing to see in them.
- What each version is turned down by is in `report.down_db`, before the test and the same for all rounds. `applied_db` in the status is the
  level of the test for both.
- While the test plays the volume goes down as always, and not above the level it was prepared with: `out_of_reach`. A
  guard that is lower than what [bass and treble](#choosing-the-dsp) were given brings both versions down alike. `seek` and a new DSP choice are refused
  the same way. Every start of another track, and `stop`, takes the output from the test; the next `listen` takes it back and goes on in the same round. A
  start also lets go of the versions, which can be a gigabyte: then the next `listen` makes them again (`progress`)
  and plays by itself when they are there, unless a start, `transport`, `stop` or another output came behind it. A start while the versions are
  made for the first time ends that: `failed`.
- A test needs PCM on the way out, one rate for both versions, and a target that does not play from its memory. What does not fit is refused with the
  reason.

## Conditions, retries, errors

`expect` lists conditions that are checked at the moment the command runs, not when it was sent: `output_id`, `max_level_db`, `guard_generation`,
`play_serial`. One fails: 409 `expectation_failed`, nothing changed.

**Retries.** Each command has a fresh `command_id`. No answer? Send the same body with the same id. The host remembers at least the last 64 of the session
and carries out each one once; a repeat gets the same outcome with the present status. A refusal with
`retryable: true` is not remembered: send the same command again. The same id with another body is 422 `command_id_reused`.

**Unknown fields in a request are refused** (422 `unknown_field`). An old host that ignored a new safety field would play without it. In
answers it is the other way round: a client ignores fields it does not know.

Errors use [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457) problem JSON with two more fields: `code` for programs and `retryable`.

| HTTP | `code` | |
| --- | --- | --- |
| 400, 404, 405, 411, 413, 415, 431 | `bad_request` | not a request of this interface: wrong path or method, no `Content-Length`, too long, not `application/json` |
| 401, 403 | `unauthorized`, `forbidden` | no token or a wrong one; a web page, a foreign `Host` name, or a listener for another output |
| 404 | `no_such_output`, `no_such_item`, `no_such_option` | |
| 409 | `session_held`, `superseded`, `stale_queue`, `current_missing`, `too_late`, `level_moved`, `step_too_large`, `above_ceiling`, `old_generation`, `option_refused`, `out_of_reach`, `expectation_failed` | the world is not as you thought: read `current`, decide again |
| 422 | `invalid`, `unknown_field`, `command_id_reused`, `url_not_allowed`, `too_many_items` | a bug: do not retry |
| 503 | `output_unavailable`, `busy` | the target is away, or the host is occupied: may work later |

What fails later is in `last_error`: `fetch_failed`, `bad_audio`, `track_too_large`, `rate_not_supported`, `dsp_failed`, `output_lost`, `out_of_reach`. It is cleared by the next play.

## Example

Take control, then start an album with its second track preloaded. `$H` is `http://host.local:18800/v1`, `$T` the token.

```sh
curl -s -X POST $H/session -H "Authorization: Bearer $T" -H 'Content-Type: application/json' \
     -d '{"client_name": "living room"}'
```

```json Session
{"session_id": "s-7f3a90c1d2e84b55", "boot_id": "b-19c2"}
```

`PUT /v1/queue`:

```json QueueRequest
{"session_id": "s-7f3a90c1d2e84b55", "command_id": "c-0001-a9f3", "queue_revision": 0,
 "items": [
   {"item_id": "e101", "url": "http://192.168.1.20:8878/t/4711.flac", "mime": "audio/flac", "size_bytes": 31457280, "title": "One"},
   {"item_id": "e102", "url": "http://192.168.1.20:8878/t/4712.flac", "mime": "audio/flac", "title": "Two", "trim_db": -2.5}],
 "start": {"item_id": "e101", "play": true},
 "expect": {"output_id": "speakers", "max_level_db": -16}}
```

The event stream, a moment later:

```
event: status
id: b-19c2-8
data: {"boot_id":"b-19c2","seq":8, ... }

: keepalive
```

```json Status
{"boot_id": "b-19c2", "seq": 8, "session": {"session_id": "s-7f3a90c1d2e84b55", "client_name": "living room"},
 "state": "playing", "stopped_by": null, "active_output_id": "speakers", "play_serial": 1, "current_item_id": "e101",
 "position_s": 0.4, "duration_s": 201.3, "source": {"rate_hz": 44100, "bits": 16, "channels": 2},
 "output_rate_hz": 705600, "underruns": 0,
 "queue": {"revision": 1, "items": [{"item_id": "e101", "load": "ready"}, {"item_id": "e102", "load": "loading"}]},
 "outputs": [{"output_id": "speakers", "level_db": -16, "ceiling_db": 0, "guard": null, "plays_on_s": null,
              "dsp": {"chosen": {"filter_1x": "kaiser-long", "filter_hires": "kaiser", "shaper": "shaped", "format": "pcm768"}, "pending": false}}],
 "last_error": null}
```

Skip, seek, and a little louder:

```json TransportRequest
{"session_id": "s-7f3a90c1d2e84b55", "command_id": "c-0002-b1c7", "action": "play", "item_id": "e102"}
```

```json TransportRequest
{"session_id": "s-7f3a90c1d2e84b55", "command_id": "c-0003-77d0", "action": "seek", "item_id": "e102", "position_s": 60}
```

```json VolumeRequest
{"session_id": "s-7f3a90c1d2e84b55", "command_id": "c-0004-02ee", "level_db": -14, "from_db": -16}
```

Another filter for CDs, heard at once:

```json DspRequest
{"session_id": "s-7f3a90c1d2e84b55", "command_id": "c-0005-91ab", "choose": {"filter_1x": "kaiser"}, "when": "now"}
```

A stale slider is refused:

```json Problem
{"type": "about:blank", "title": "Conflict", "status": 409, "code": "level_moved", "retryable": false,
 "detail": "speakers is at -30 dB, not at -16 dB"}
```

## Events in detail

Each connection begins with a full status, so a client that reconnects has missed nothing it needs. A client drops an event with
a lower `seq` than it has seen under the same `boot_id`. A new `boot_id` means the host restarted: session, queue, levels and guards are gone.
Show that and wait for the user; do not start playing again by yourself. A comment line comes every 15 seconds; after 45 seconds of silence, reconnect.

The player's backend reads this stream and passes state on to its own web pages. A browser should not call the host directly: the browser's
`EventSource` [has no way to send a token header](https://html.spec.whatwg.org/multipage/server-sent-events.html#the-eventsource-interface).

## Security on a home network

- **A token**, at least 128 random bits, sent as `Authorization: Bearer`. Ours has one, shared by all clients and set in the host's configuration
  (`openssl rand -hex 16` makes one). Without one, anybody who reaches the port controls the volume: then listen on `127.0.0.1` only, which is
  the default. Never put a token in an address or a log. If you have several clients, a token for each, with a right to read or to control, is something your LLM can add.
- Plain HTTP can be read by anyone on the same network. At home that is usually accepted. If not, use TLS or a VPN such as WireGuard.
- Refuse any request whose `Host` header is not an IP address, `localhost` or one of the host's own names, and any with an `Origin` header. That keeps web pages, which run in browsers
  inside your network, from driving the amplifier.
- **The host fetches addresses it is given, so limit them**: only `http(s)`, only to origins listed in its configuration (your player), no redirect to
  elsewhere, a size limit, a time limit.
- Allow the port only from the player's address, and never forward it to the internet.
- A host may listen on more than one address and tie each to one output: commands for another output get 403 `forbidden` there. So a firewall can give a player the headphones
  but not the loudspeakers. Reading and `stop` always work.

## Versions

`/v1` is the major version. Additions (a new field in answers, a new optional call) raise the minor number in `api_version` and add a word to
`features`. A client checks `features` before it uses one. A change that breaks a client becomes `/v2`, and a host may serve both.

## Ask your LLM

- "Start the fake host from `host/engine/crates/control/README.md`. Write tests for my player against it: a held session, a takeover, a stale volume slider,
  a load that fails, a host that restarts."
- "Write the host client for my player from `player/control-api.openapi.yaml`: one thread for commands with retries, one for events."
- "Look for a sequence of delayed, repeated or reordered requests that makes this interface play louder than the user asked. Show the steps."
