<!-- SPDX-License-Identifier: MIT -->
# The player's program

Status: built by us, not measured

The server and the web pages of the [player](../README.md): your music folder, TIDAL, a queue, and a page for phone and computer. It hands files to the
[host](../../host/README.md) over the [control API](../control-api.md). Our own player, in daily use, is the base; the part that talks to the host is new. It has run
with the real host on [one Linux PC](../../docs/setups/try-on-one-pc.md) and in a container with a fake one, not yet with a DAC behind it, and not on Windows or macOS.

<img src="../../docs/assets/player-phone.png" width="260" alt="The page on a phone: now playing">

## Start it

You need [uv](https://docs.astral.sh/uv/getting-started/installation/), which fetches Python and the packages, and `ffmpeg` in the `PATH`.

```sh
cd player/app
MUSIC_ROOT=~/Music HOST_URL=http://192.168.1.30:18800 uv run zeeflow-player     # then open http://127.0.0.1:8877
```

PowerShell: `$env:MUSIC_ROOT = "D:\Music"; $env:HOST_URL = "http://192.168.1.30:18800"; uv run zeeflow-player`. With pip: `pip install .`, then `zeeflow-player`.
In a container: [`compose.yaml`](compose.yaml). As a service: [Linux](../linux-and-containers.md), [Windows](../windows.md), [macOS](../macos.md).

**No host yet?** `uv run python tests/fake_host.py` plays nothing but fetches every track and lets the time pass. Use `HOST_URL=http://127.0.0.1:18800`.

On the host, allow this player's file address, for example `http://192.168.1.20:8878`, as a place to fetch from.

## TIDAL

Local files need no account. For TIDAL, log in with your own:

```sh
uv run zeeflow-player tidal login      # open the printed address, log in there, paste the address you land on
uv run zeeflow-player tidal check
```

Use the same `DATA_DIR` or `DATABASE_URL` as the player. It notices the login within half a minute; in a container: `docker compose exec player zeeflow-player tidal login`.
This works through [tidalapi](https://github.com/EbbLabs/python-tidal) (LGPL-3.0-or-later) with that library's own defaults: there is no client ID, secret or key in our
files. It is not made by TIDAL. Read their terms and decide for yourself. The login is stored in the database: protect that file, and its backups, like a password.

YouTube links pasted into the search only look for the same song on TIDAL; nothing is downloaded from YouTube.

## Settings

Environment variables, all optional. [`config.py`](src/zeeflow_player/config.py) has the full list.

| Variable | Default | |
| --- | --- | --- |
| `HOST_URL`, `HOST_TOKEN` | none | the host's control address and its token |
| `MUSIC_ROOT` | `~/Music` | reading is enough |
| `UI_BIND`, `PORT` | `127.0.0.1`, `8877` | the web page; `0.0.0.0` opens it to your network |
| `PLAYER_PASSWORD` | none | asks for this password |
| `PUBLIC_ORIGIN`, `ALLOWED_HOSTS` | none | behind a proxy, see below |
| `STREAM_BIND`, `STREAM_PORT` | set from `HOST_URL`, `8878` | the file listener |
| `STREAM_BASE_URL` | this machine's address on the way to the host | what the host fetches from: `http://`, an IP address and the port, no name. **Set it in a container** |
| `STREAM_ALLOWED_CLIENTS` | the host | who may fetch |
| `DATA_DIR`, `STREAM_CACHE_DIR` | the system's usual folder, a folder in it | database; room for two tracks |
| `DATABASE_URL` | SQLite in `DATA_DIR` | or `postgresql://...`, after `uv sync --extra postgres` |

## Who may use it

- **As it starts**, only this machine.
- **With `UI_BIND=0.0.0.0`** everybody in your network controls the music, unless you set `PLAYER_PASSWORD`. A browser then gets a cookie for a year; a new password logs
  everybody out. A program sends `Authorization: Bearer <password>`. Plain HTTP can be read on the network, so choose a password you use nowhere else.
- **Behind a reverse proxy** (nginx, Caddy, Traefik) with HTTPS: keep `UI_BIND=127.0.0.1` if the proxy is on the same machine, set
  `PUBLIC_ORIGIN=https://music.example.org`, and turn off response buffering for `/api/player/events`. A login in the proxy (Authelia, or plain basic auth) can take the
  place of `PLAYER_PASSWORD`. Then nobody may reach port 8877 past the proxy. The player does not read a user name from the proxy's headers.
- Always on: the page answers only to addresses, local names, and names from the settings; it refuses writes that come from another web site.
- The file listener (port 8878) has no password, because a host cannot log in. It listens on this machine only, or on all its addresses once `HOST_URL` is another machine;
  it answers the host's address only. Never open it to the internet.

## Files

| File | What |
| --- | --- |
| [`player.py`](src/zeeflow_player/player.py) | the core: **one thread owns the queue and the state**; every button and every host event is a message to it |
| [`host.py`](src/zeeflow_player/host.py) | client of the control API: session, retries, event stream |
| [`streamstore.py`](src/zeeflow_player/streamstore.py), [`streamhttp.py`](src/zeeflow_player/streamhttp.py) | make one FLAC file per track; serve it to the host |
| [`netguard.py`](src/zeeflow_player/netguard.py) | downloads never reach a private address |
| [`app.py`](src/zeeflow_player/app.py), `routes_*.py` | start, stop, and the API for the pages |
| [`web.py`](src/zeeflow_player/web.py), [`login.py`](src/zeeflow_player/login.py) | log, request ids, who may call, the password |
| [`tidal/`](src/zeeflow_player/tidal), [`auth_tidal.py`](src/zeeflow_player/auth_tidal.py) | everything about TIDAL |
| [`db.py`](src/zeeflow_player/db.py), [`models.py`](src/zeeflow_player/models.py) | three tables: queue, settings, login. A new version adds missing tables; a changed column is your job |
| [`static/`](src/zeeflow_player/static/README.md) | the web pages |

## Test

```sh
uv run pytest                                  # no sound, no TIDAL, no network but loopback
uv run ruff check src tests && uv run pyright
```

Tests of the pages need `node`. `TEST_DATABASE_URL=postgresql://...` runs the database tests on PostgreSQL too; it **empties** that database.
The [host's own fake](../../host/engine/crates/control/README.md) is the stricter partner for a trial.

## When it does not play

The banner on the page names the reason. The usual ones: the host cannot reach `STREAM_BASE_URL`, or does not allow it; a firewall blocks port 8878; another player
holds the host (the page asks before it takes over); or the target [plays from its own memory](../control-api.md#an-output-that-plays-from-memory) and cannot be reached. `LOG_LEVEL=debug` shows each fetch.

## Ask your LLM

- "Read `player/app/README.md`. My player runs on <system>, my host at <address>. Give me the settings and the service, one step at a time, and wait for my output."
- "Read `player.py` and `routes_player.py`. Add a sleep timer: a route, a command in the core, a test with the fake host, and a button in `static/`. Keep the rule that one
  thread owns the state."
