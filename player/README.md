# The player

`PLAYER -> HOST -> TARGET -> DAC`

The player is the part you see: the library, search, the queue, the play button. It finds a track, makes it available as
a plain file on the network, and tells the **host** "play this address". It never touches the sound: no upsampling, no
volume maths, no sound card.

You want your own player if you want one web page for your files and your streaming service that works from every phone and
computer in the house. If you already like an existing player, read [`other-players.md`](other-players.md) first: many can
be used as they are.

| Page | For |
| --- | --- |
| this page | what a player does, how ours is built, its safety rules |
| [`app/`](app/README.md) | our player's source code: start it, settings, login, tests |
| [`windows.md`](windows.md), [`macos.md`](macos.md), [`linux-and-containers.md`](linux-and-containers.md) | running it as a service on your system |
| [`control-api.md`](control-api.md) | the interface between player and host |
| [`other-players.md`](other-players.md) | using a player somebody else made |

Start with `app/`: one command runs it with a music folder. This page explains the ideas behind it, so that you can change it or build your own. The
recipes for the three systems work for any small Python web app of this shape.

## Why it may run anywhere

The player hands over a file, not a timed stream. The host reads that file faster than it plays, keeps it in RAM, and
does the timing itself. So the player can stutter, restart or run a virus scan and the samples do not change; the worst case is
that a track starts late. That is why a NAS, a busy Windows PC or a container is fine.

Two limits to know:

- **The host must have the track before it needs it.** If the host holds whole tracks in RAM, the player is needed only for the few
  seconds of each transfer. If a host reads as it plays, a player that stops answering stops the music.
- **Same machine, different story.** If the player shares a box with the host, its work (scanning, artwork, transcoding)
  competes with the DSP for the processor. See [player and host in one box](../docs/setups/player-host-one-box.md).

What has to be clean, and when, is explained in [the premise](../docs/concepts/premise.md) and [preloading in
RAM](../docs/concepts/ram-preload.md). The host receives an identical file from any machine and
finishes its work before the music needs it, so the player may live wherever it is handy.

## What it does

| Job | How ours does it |
| --- | --- |
| Library | browses a music folder, reads tags with a library (tinytag), finds artwork |
| Search and browse | asks the streaming service's API, or lists local folders |
| Queue | one ordered list, saved in a database after every change, back after a restart |
| Serving the track | makes one plain FLAC file per track and serves it over HTTP |
| Telling the host | load this address, play, pause, seek, stop, volume; queue the next one |
| Showing state | asks the host what it plays and pushes changes to every open page |

## How ours is built

The backend is Python 3.13 with FastAPI, about 8,000 lines. The web pages are plain HTML, CSS and JavaScript modules with no
framework and no build step: one layout for desktop, one for phones, sharing the same code for data. That choice keeps it easy
for an LLM to read and change.

```
 browser / phone
   |  web page, JSON calls, live status (server-sent events)
   v
 +------------------ player process -------------------+
 | web app (port 8877)                                 |
 |   routes -> player core (one thread owns the state) |--- control ---> HOST
 |                |                                    |<-- status -----
 |                v                                    |
 |   stream store: fetch -> plain FLAC -> cache folder |
 |                |                                    |
 | file listener (port 8878)  /t/<id>.flac             |<-- HTTP GET --- HOST
 +-----------------------------------------------------+
   |                 |                    |
 database       music folder       streaming service
```

| Part | Does | The rule it follows |
| --- | --- | --- |
| Player core | owns the queue, the active track, play/pause state | **one writer**: every button press, timer and host event is a message to one thread; everyone else reads finished snapshots |
| Stream store | makes `<id>.flac` exist | build in a private folder, then rename, so a half-written file is never visible |
| File listener | serves those files to the host | separate port, read-only, never starts a download |
| Host client | sends commands, listens to the host's event stream | one connection for commands, one for events: sharing one made them block each other |
| Status push | sends the page a small status when it changes | the queue has a version number; pages fetch the list again only when the number moves |

The one-writer rule fixed most of our strange bugs. Its companion is a counter that goes up with every user action: a download
that finishes late carries the old number and is ignored.

## How a track gets to the host

1. You press play. The core sets the state to *loading* and starts a worker.
2. The worker gets the audio: copies a local file, or downloads from the service.
3. It looks at the first four bytes. `fLaC` means it is a FLAC file already and it stays as it is. FLAC inside another container is
   rewrapped with `ffmpeg -c:a copy`, which does not change a sample. Anything else is decoded to FLAC. A lossy source stays lossy: the
   page must show that, because the new file claims 24 bits it never had.
4. The file is renamed into the cache folder. The cache holds two tracks: this one and the next.
5. The core gives the host an address such as `http://192.168.1.20:8878/t/4711.flac`.
6. The host fetches it and plays.

What the file listener must do, or a host may refuse the track:

- answer `GET` and `HEAD`, with a correct `Content-Length` and `Accept-Ranges: bytes`;
- answer a `Range` request with `206` and the right `Content-Range`, because many hosts seek by asking again from the middle;
- answer 404 for anything that is not a cached track, and never build a file name from the address without checking it;
- accept only the host's address. Hosts usually cannot log in, so this listener has no password. Keep it off the internet.

Before it reads a local file, the player resolves the path and checks it is still inside the music folder. Before it downloads, it
checks that the server's real address is a public one, so a forged link cannot make it read your router's pages.

The web page answers only the machine it runs on until you open it to your network. It can ask for one password, or leave the login to a reverse proxy: see
[who may use it](app/README.md#who-may-use-it).

## Gapless and the queue

An album that runs without pauses needs the host to know the next track *before* the current one ends.

- While a track plays, the core keeps exactly one more entry on the host: the next in the queue.
- After every change (add, remove, shuffle, repeat, jump) it compares what the host holds with what it should hold, and replaces it.
- When the host moves on by itself, its track counter goes up. The core sees that, moves its own marker, and queues the one after. It
  sends no play command.
- When the host stops, it says why (`stopped_by`). Only `end` moves the queue on. A stop by somebody else stays a stop: never start the next track over it.
- The player may restart while the host plays on. It saves the items it gave the host, finds the one the host's first status names, and goes on from there without sending
  anything for it. The next track stays queued if the host has fetched it already. If the host is stopped or paused then, nothing is taken up.
- Shuffle reorders the queue itself and remembers the old order, so "next" always means the row below.
- Address queue rows by a fixed entry number, not by position. Otherwise a click hits the wrong row when the list has just changed.

A host fault is not a bad track. If the host does not answer, stop and say so; do not mark the track as broken and skip through the whole
album. Ask the host before a new play replaces the queue: if it does not answer, refuse the play and keep the queue. Nor is a login that is not ready yet a reason to mark
the next track: try again later.

## Artwork

For local files: the picture inside the file, else `cover.jpg` or `folder.jpg` beside it. Read only the file headers when listing a
folder; on a network share, reading whole files makes browsing crawl. Serve the image with an `ETag` built from size and date so
phones can cache it. Artwork goes to the browser, never through the host.

## Volume and its safety rules

The host changes the volume, inside its DSP. The player only asks. A power amplifier at full volume can damage speakers and ears, so
these are rules, not preferences. Ours came from use:

1. **Never raise the level on its own.** Starting, reconnecting, switching output or restarting never makes it louder.
2. **A start level per output**, applied by the host when it starts. Ours starts the speakers at -16 dB. 0 dB is only for an
   output with its own volume knob after it, such as a headphone amplifier.
3. **A level belongs to one output.** Never carry it to another. A change names the output it is meant for and is refused if another
   one is active.
4. **A ceiling, held by the host.** A level above it is *refused*, not silently lowered, so nobody believes a wrong number. The host must
   hold it, because a delayed command from a dropped connection can arrive after the player gave up on it.
5. **Set the level before the sound.** For a guarded play: write the level, read it back, then play. No proof, no play.
6. **Stop always works**, from anyone, whatever else is locked.
7. **A mute remembers its level per output**, and does nothing until the page has seen the real level of the current output.

[`control-api.md`](control-api.md) turns these into an interface.

Loudness matching (ReplayGain) makes loud tracks quieter by a tag. Ours sends the host a trim with each track (`trim_db`), never a new volume. The host applies it
exactly at the track change, so gapless keeps working. Switching it on or off is heard from the next track.

## Streaming services

A service that sells you a subscription has not necessarily allowed you to write a player for it. Terms and access differ:

- Some publish an API for search and playlists but allow playing full tracks only through their own player.
- Community libraries fill the gap. Our player plays TIDAL with [`tidalapi`](https://github.com/EbbLabs/python-tidal) (Python, LGPL-3.0-or-later;
  [documentation](https://tidalapi.netlify.app)): you log in on TIDAL's own page (OAuth with PKCE), the player keeps the resulting tokens, and the
  library gives search, playlists and the address of each track's audio. It is not made by TIDAL, so it can stop working after a change on their side.
- Read the terms of your service and decide for yourself. [`other-players.md`](other-players.md) lists what we found for each.

Whatever you build: **no API keys, client secrets, tokens or cookies in the repository**, not even "public" ones copied from an app.
Keep them in the environment or in the database, and never write them, or signed download links, to a log. A backup of the database
contains the login: protect it like a password.

## Settings used in the recipes

| Variable | Meaning | Example |
| --- | --- | --- |
| `HOST_URL`, `HOST_TOKEN` | the host's control address, and its token if it has one | `http://192.168.1.30:18800` |
| `UI_BIND`, `PORT` | where the web page listens; `127.0.0.1` means this machine only | `0.0.0.0`, `8877` |
| `PLAYER_PASSWORD` | the web page asks for it; set it when `UI_BIND` is `0.0.0.0` | your own |
| `MUSIC_ROOT` | the music folder, read-only is enough | `/srv/music` |
| `STREAM_BIND`, `STREAM_PORT` | where the file listener listens | `0.0.0.0`, `8878` |
| `STREAM_BASE_URL` | the address the **host** uses to fetch files: never `127.0.0.1` unless both share a box | `http://192.168.1.20:8878` |
| `STREAM_ALLOWED_CLIENTS` | who may fetch: the host's address | `192.168.1.30` |
| `STREAM_CACHE_DIR` | room for two tracks; allow 2 GB | `/var/cache/zeeflow-player` |
| `DATABASE_URL` | queue, settings, login; a SQLite file unless you say otherwise | `sqlite:////var/lib/zeeflow-player/player.db` |

Every one has a default; the [full list](app/README.md#settings) is with the code. The services below set the paths by hand because a service has no home folder.

## What goes wrong

| You see | Usual cause |
| --- | --- |
| It says playing, there is no sound, then it skips | the host cannot reach `STREAM_BASE_URL`: test that address *from the host* |
| Every track is refused | the host's address is not in `STREAM_ALLOWED_CLIENTS`, or a container hides it |
| A gap between album tracks | the next file was not ready, or the sample rate changed |
| Resume after a long pause dies after seconds | the host's old connection went stale: after 30 seconds of pause, load again and seek |
| A tablet shows old state | the live connection dropped: show a banner and reconnect |

## Ask your LLM

- "Read `player/README.md` and `player/app/README.md`. Add my streaming service to the player beside TIDAL: login, search, playlists, and the address of
  a track's audio. Follow the way `tidal/` is built, and put no key or token in a file."
- "Read 'How a track gets to the host' in `player/README.md`. Write only the file listener, with Range support, and tests for 200, 206, 404 and 416."
- "Check my player against the volume rules in `player/README.md`. For each rule, show the line that holds it or say it is missing."
