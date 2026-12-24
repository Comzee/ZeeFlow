# The player on Linux and in containers

Linux is the system our [player](app/README.md) runs on. Use this page for a home server, a NAS, a spare PC or a
Raspberry Pi. If the same machine also does the DSP, read [player and host in one box](../docs/setups/player-host-one-box.md) as well.

| Way | Choose it when |
| --- | --- |
| From source, with a systemd service | you want to change the code, or have one machine |
| Docker or Podman | the machine runs containers already, or it is a NAS |
| Kubernetes | you already have a cluster. Do not build one for this |

The code is in [`player/app`](app/README.md); `<this repository>` below is the address you cloned this guide from. The settings are explained in the
[README](README.md#settings-used-in-the-recipes). Addresses: player `192.168.1.20`, host `192.168.1.30`.

## From source, with systemd

Status: written from documentation, not yet tried

The unit passes `systemd-analyze verify`, and the program itself runs on Linux; the two have not been in service together.

1. Install [uv](https://docs.astral.sh/uv/getting-started/installation/) (it fetches the right Python and the packages) and ffmpeg:

   ```sh
   curl -LsSf https://astral.sh/uv/install.sh | sh
   sudo apt install ffmpeg            # Debian, Ubuntu
   ```

2. Make a user without a login, put the repository in `/opt/zeeflow`, install the packages:

   ```sh
   sudo useradd --system --home-dir /var/lib/zeeflow-player --shell /usr/sbin/nologin zeeflow-player
   sudo mkdir -p /opt/zeeflow && sudo chown "$USER" /opt/zeeflow
   git clone <this repository> /opt/zeeflow && cd /opt/zeeflow/player/app
   UV_PYTHON_INSTALL_DIR=/opt/zeeflow/python uv sync --frozen --no-dev
   ```

   `UV_PYTHON_INSTALL_DIR` matters: uv normally puts Python in your home folder, which the service below is not allowed to see.

3. Settings in `/etc/zeeflow-player.env`, owned by root, mode 600 (it can hold a password):

   ```ini
   HOST_URL=http://192.168.1.30:18800
   UI_BIND=0.0.0.0
   PORT=8877
   PLAYER_PASSWORD=<your own>
   MUSIC_ROOT=/srv/music
   STREAM_BIND=0.0.0.0
   STREAM_PORT=8878
   STREAM_BASE_URL=http://192.168.1.20:8878
   STREAM_ALLOWED_CLIENTS=192.168.1.30
   STREAM_CACHE_DIR=/var/cache/zeeflow-player
   DATABASE_URL=sqlite:////var/lib/zeeflow-player/player.db
   ```

4. `/etc/systemd/system/zeeflow-player.service`:

   ```ini
   [Unit]
   Description=ZeeFlow player
   Wants=network-online.target
   After=network-online.target
   RequiresMountsFor=/srv/music

   [Service]
   User=zeeflow-player
   EnvironmentFile=/etc/zeeflow-player.env
   ExecStart=/opt/zeeflow/player/app/.venv/bin/python -m zeeflow_player
   WorkingDirectory=/opt/zeeflow/player/app
   StateDirectory=zeeflow-player
   CacheDirectory=zeeflow-player
   Restart=on-failure
   RestartSec=3
   NoNewPrivileges=yes
   ProtectSystem=strict
   ProtectHome=yes
   PrivateTmp=yes
   ReadOnlyPaths=/srv/music

   [Install]
   WantedBy=multi-user.target
   ```

5. Start it: `sudo systemctl daemon-reload && sudo systemctl enable --now zeeflow-player`. Logs: `journalctl -u zeeflow-player -f`.

6. For TIDAL, log in once, as the service's user and with its settings:

   ```sh
   sudo systemd-run --pty --collect -p User=zeeflow-player -p EnvironmentFile=/etc/zeeflow-player.env \
     /opt/zeeflow/player/app/.venv/bin/zeeflow-player tidal login
   ```

## Music on a network share

Mount it read-only and let the system reconnect by itself. In `/etc/fstab`, one of:

```
nas.local:/music   /srv/music  nfs   ro,_netdev,nofail,x-systemd.automount  0 0
//nas.local/music  /srv/music  cifs  ro,_netdev,nofail,x-systemd.automount,credentials=/etc/nas-music.cred,uid=zeeflow-player  0 0
```

Then `sudo mount -a` and check with `sudo -u zeeflow-player ls /srv/music`. The `cred` file holds `username=` and `password=` lines, mode 600.
An unmounted share looks like an empty folder: a player must never take that as "delete everything from the library".

## Docker or Podman

Status: built by us, not measured

The image was built and started under Docker on Linux, read-only and without rights as in the compose file; it served the page and read the music folder. It has not fed a host yet. The Podman unit is written from
[its documentation](https://docs.podman.io/en/latest/markdown/podman-systemd.unit.5.html), not yet tried.

[`Dockerfile`](app/Dockerfile) and [`compose.yaml`](app/compose.yaml) are with the code. In `compose.yaml` change the host's address, this machine's address and the music
folder. Then:

```sh
cd player/app
echo "PLAYER_PASSWORD=<your own>" > .env && chmod 600 .env
docker compose up -d --build
docker compose exec player zeeflow-player tidal login      # only for TIDAL
```

- **`STREAM_BASE_URL` must be set.** From inside, the player sees only the container's address, and the host cannot reach that one.
- **"Allowed client" and containers.** Docker Desktop (Windows, macOS) and some rootless setups replace the caller's address with one of their own, so every host
  looks the same. Then set `STREAM_ALLOWED_CLIENTS=*` and limit port 8878 in the machine's or the router's firewall instead.
- **Docker goes past ufw.** Published ports [bypass ufw rules](https://docs.docker.com/engine/network/packet-filtering-firewalls/). To keep a port private, publish it
  on one address: `"127.0.0.1:8877:8877"`.
- **Finding devices** (UPnP, mDNS) uses multicast, which does not cross a bridge network. If your player searches for hosts, use `network_mode: host` on Linux, or type the host's address.

For Podman under systemd, `~/.config/containers/systemd/zeeflow-player.container`:

```ini
[Container]
Image=localhost/zeeflow-player:latest
ReadOnly=true
DropCapability=ALL
NoNewPrivileges=true
EnvironmentFile=%h/zeeflow-player.env
PublishPort=8877:8877
PublishPort=8878:8878
Volume=/srv/music:/music:ro
Volume=zeeflow-data:/data
Volume=zeeflow-cache:/cache

[Service]
Restart=always

[Install]
WantedBy=default.target
```

Then `podman build -t zeeflow-player player/app`, `systemctl --user daemon-reload`, `systemctl --user start zeeflow-player`, and `loginctl enable-linger` so it runs without
a login. The image sets its own paths; the environment file needs `HOST_URL`, `PLAYER_PASSWORD`, `STREAM_BASE_URL` and `STREAM_ALLOWED_CLIENTS`. On Fedora and other SELinux systems the container may not read the folder: see `:z` and `:Z` in the
Podman volume documentation, and do not relabel a whole shared music folder without thinking.

## Kubernetes in brief

Status: built by us, not measured

- One Deployment with `replicas: 1` and `strategy: Recreate`: two players would fight over one queue and one host.
- Music as a read-only volume (NFS), an `emptyDir` of 2 Gi for the cache, the database on a real volume or a PostgreSQL service.
- The web page through your normal ingress. Turn response buffering off for the event stream, or the page updates in lumps.
- The file listener needs an address the host can reach from outside the cluster: a `LoadBalancer` Service of its own. Limit it with
  `loadBalancerSourceRanges` to the host's address, which the network then enforces.
- `/api/version` as the liveness check, because it needs no database, and `/api/health` as the readiness check. Otherwise a database hiccup restarts the player.
- Set `STREAM_ALLOWED_CLIENTS=*` when the pod sees a node's address in place of the host's, and let the source range do the limiting.

## The database

SQLite is the default: one file, nothing to install. Keep it on a local disk, [not on a network share](https://sqlite.org/useovernet.html). If you have a PostgreSQL server
already, set `DATABASE_URL=postgresql://user:password@server/database` and install with `uv sync --frozen --no-dev --extra postgres` (the image has it). The player makes its tables
itself.

## Firewall

The browser needs 8877, the host needs 8878, nothing else. With ufw:

```sh
sudo ufw allow from 192.168.1.0/24 to any port 8877 proto tcp
sudo ufw allow from 192.168.1.30 to any port 8878 proto tcp
```

With firewalld, use rich rules in the zone of your network card.

## Reaching it from a phone, and from outside

At home: open `http://192.168.1.20:8877` and add it to the home screen. Give the machine a fixed address in the router, since the host is told that address too.

From outside: use a VPN such as WireGuard or Tailscale. Do not forward 8877, and never 8878, on the router. If you must publish the page, put a reverse proxy with HTTPS and a login in front of it.

## Updates and backup

- Update: back up, `git pull`, `uv sync --frozen --no-dev` with the same `UV_PYTHON_INSTALL_DIR`, restart. In a container: `docker compose up -d --build`. Note the old commit first; it is your way back.
- Back up the database and the settings file. SQLite: `sqlite3 player.db ".backup 'copy.db'"`, not `cp` on a running player. PostgreSQL: `pg_dump -Fc`.
- The backup can hold your streaming login. The cache needs none.

## Check that it worked

```sh
curl -s -o /dev/null -w '%{http_code}\n' http://192.168.1.20:8877/api/version    # from any computer: 200
curl -sI http://192.168.1.20:8878/t/1.flac        # from the host: 404 is right (it answers, no such track)
```

A 403 from the second means the address is not on the allowed list. A timeout means a firewall. Then play a track and run the second line with its real number: expect 200 and a `Content-Length`.

## What goes wrong

| You see | Cause |
| --- | --- |
| `Permission denied` on Python at start | Python is in a home folder: repeat step 2 with `UV_PYTHON_INSTALL_DIR` |
| Library empty after a reboot | the share was not mounted yet: `x-systemd.automount`, `RequiresMountsFor` |
| Container cannot write | `/data` or `/cache` is a host folder that user 1000 does not own |
| Works from the PC, the host gets nothing | `STREAM_BASE_URL` holds `127.0.0.1` or a container's address |

## Ask your LLM

- "Read `player/README.md` and `player/linux-and-containers.md`. My server runs <system>. Give me the commands for the systemd way, one at a time, and wait for my output after each."
- "My player runs in a container and the host cannot fetch from it. Here are `compose.yaml` and the output of the two checks. Find the cause with `player/linux-and-containers.md`."
