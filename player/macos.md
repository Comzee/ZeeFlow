# The player on macOS

A Mac that is always on, such as a Mac mini, can be the player all day. A laptop sleeps and leaves the house, and the music stops with it. To use the Mac as *host* as well, see
[macOS as host](../host/macos.md).

Status: written from documentation, not yet tried

Our [player](app/README.md) runs on Linux. Nobody has started it on a Mac yet.

| Way | Choose it when |
| --- | --- |
| From source, as a launch **daemon** | the normal choice: starts with the Mac, before anyone logs in |
| From source, as a launch **agent** | the music is on a NAS that the Mac connects when you log in |
| A container (Docker Desktop, Podman) | you use one already; it adds a Linux virtual machine |

`<this repository>` is the address you cloned this guide from. Addresses: player `192.168.1.20`, host `192.168.1.30`.

## What is different on macOS

Little, since macOS is a Unix like Linux:

- Database and cache go to `~/Library/Application Support/zeeflow-player` unless you set the paths, as the daemon below does.
- ffmpeg is not there, and a background program does not search Homebrew's folder: install it, and set `PATH` as below.
- The same accent in a file name can be stored in two ways (one character, or letter plus accent). If a search in your own additions misses such a file, compare names in
  one form: `unicodedata.normalize("NFC", name)`.

## Install from source

With [Homebrew](https://brew.sh):

```sh
brew install uv ffmpeg git
sudo mkdir -p /opt/zeeflow /usr/local/var/zeeflow-player/cache
sudo chown -R "$USER" /opt/zeeflow /usr/local/var/zeeflow-player
git clone <this repository> /opt/zeeflow && cd /opt/zeeflow/player/app
UV_PYTHON_INSTALL_DIR=/opt/zeeflow/python uv sync --frozen --no-dev
```

Try it in Terminal first, with the settings from the [README](README.md#settings-used-in-the-recipes) as `export NAME=value`, then
`.venv/bin/python -m zeeflow_player`. Stop it with Ctrl+C.

For TIDAL: `.venv/bin/zeeflow-player tidal login`, with `DATABASE_URL` set to the same value as in the daemon below.

## As a launch daemon

Save as `/Library/LaunchDaemons/local.zeeflow.player.plist`. Replace `yourname` with your account's short name (`whoami`); the player should not run as root.

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>local.zeeflow.player</string>
  <key>UserName</key><string>yourname</string>
  <key>ProgramArguments</key>
  <array>
    <string>/opt/zeeflow/player/app/.venv/bin/python</string>
    <string>-m</string>
    <string>zeeflow_player</string>
  </array>
  <key>WorkingDirectory</key><string>/opt/zeeflow/player/app</string>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key><string>/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin</string>
    <key>HOST_URL</key><string>http://192.168.1.30:18800</string>
    <key>PLAYER_PASSWORD</key><string>your own</string>
    <key>UI_BIND</key><string>0.0.0.0</string>
    <key>PORT</key><string>8877</string>
    <key>MUSIC_ROOT</key><string>/Users/Shared/Music</string>
    <key>STREAM_BIND</key><string>0.0.0.0</string>
    <key>STREAM_PORT</key><string>8878</string>
    <key>STREAM_BASE_URL</key><string>http://192.168.1.20:8878</string>
    <key>STREAM_ALLOWED_CLIENTS</key><string>192.168.1.30</string>
    <key>STREAM_CACHE_DIR</key><string>/usr/local/var/zeeflow-player/cache</string>
    <key>DATABASE_URL</key><string>sqlite:////usr/local/var/zeeflow-player/player.db</string>
  </dict>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>/usr/local/var/zeeflow-player/player.log</string>
  <key>StandardErrorPath</key><string>/usr/local/var/zeeflow-player/player.log</string>
</dict>
</plist>
```

`KeepAlive` starts it at boot and again after a crash. Homebrew is in `/opt/homebrew` on Apple silicon and in `/usr/local` on Intel Macs; the `PATH` line covers both.

```sh
sudo chown root:wheel /Library/LaunchDaemons/local.zeeflow.player.plist
sudo chmod 600 /Library/LaunchDaemons/local.zeeflow.player.plist
sudo plutil -lint /Library/LaunchDaemons/local.zeeflow.player.plist        # must say OK
sudo launchctl bootstrap system /Library/LaunchDaemons/local.zeeflow.player.plist
sudo launchctl print system/local.zeeflow.player | head -20
```

Restart it with `sudo launchctl kickstart -k system/local.zeeflow.player`, remove it with `sudo launchctl bootout system/local.zeeflow.player`.

## Two macOS permissions that surprise people

**Local network.** Since macOS 15, a program needs permission to connect to devices at home, and the player must reach the host. According to
[Apple](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy) launch *daemons*, programs run as root, and programs started from Terminal are
exempt; launch *agents* are not. So it can work in Terminal and fail as an agent. Then allow it in *System Settings, Privacy & Security, Local Network*. Being called by the
host needs no permission.

**Files.** *Desktop*, *Documents*, *Downloads*, network volumes and removable disks [need consent](https://support.apple.com/guide/security/controlling-app-access-to-files-secddd1d86a6/web), and a
background program may have nobody to ask. Keep the music elsewhere, for example `/Users/Shared/Music`. For an external disk or a NAS, add the real Python
program (`readlink -f /opt/zeeflow/player/app/.venv/bin/python`) under *Privacy & Security, Full Disk Access*, and repeat that when an update brings a new Python. This is a wide permission: give it only
if you need it.

## Music on a NAS

The Mac connects a share under `/Volumes` for the user who is logged in, not at boot. The simple way:

1. In Finder: *Go, Connect to Server*, `smb://nas.local/music`, and save the password.
2. Add the share under *System Settings, General, Login Items*, and let the Mac log in automatically, if you accept that. (Automatic login is not available with FileVault on.)
3. Run the player as an **agent**: save the plist in `~/Library/LaunchAgents/`, owned by you, without the `UserName` lines, and use
   `launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.zeeflow.player.plist`.
4. Set `MUSIC_ROOT` to `/Volumes/music`. If the share was connected twice, it is called `/Volumes/music-1`: check this first when the library is empty.

If that is too fragile, run the player on the NAS itself, [as a container](linux-and-containers.md#docker-or-podman).

## Firewall

If the firewall is on (*System Settings, Network, Firewall*), allow the Python program:

```sh
PY=$(readlink -f /opt/zeeflow/player/app/.venv/bin/python)
sudo /usr/libexec/ApplicationFirewall/socketfilterfw --add "$PY"
sudo /usr/libexec/ApplicationFirewall/socketfilterfw --unblockapp "$PY"
```

This firewall works per program, not per address, so `STREAM_ALLOWED_CLIENTS` is what limits the file port to the host. "Block all incoming connections" must be off.

## Keep it awake

`sudo pmset -c sleep 0` keeps a Mac on mains power awake; the display may still sleep. `sudo pmset -a autorestart 1` starts it again after a power cut, on models that support it. With FileVault on,
somebody must type the password after each restart before anything runs.

## In a container

Use the files as in [Linux and containers](linux-and-containers.md#docker-or-podman). Share the music as `"/Users/Shared/Music:/music:ro"`. Set `STREAM_ALLOWED_CLIENTS: "*"`: the container
sees the virtual machine's address, not the host's. Finding devices by multicast does not work from inside; type the host's address.

## Phone, updates, backup

- Phone: `http://192.168.1.20:8877`. Give the Mac a fixed address in the router. From outside, [use a VPN](linux-and-containers.md#reaching-it-from-a-phone-and-from-outside).
- Update: `git pull`, `uv sync --frozen --no-dev` with the same `UV_PYTHON_INSTALL_DIR`, then `kickstart -k`.
- Backup: Time Machine covers the folders above if you do not exclude them, but a copy of a database in use can be damaged. Make a clean one first:
  `sqlite3 /usr/local/var/zeeflow-player/player.db ".backup '/Users/Shared/player-backup.db'"`. It can hold your logins.

## Check that it worked

1. `curl -s -o /dev/null -w '%{http_code}\n' http://192.168.1.20:8877/api/version` from another computer gives 200.
2. `curl -I http://192.168.1.20:8878/t/1.flac` from the host gives 404: it answers and has no such track.
3. Restart the Mac, do not log in (daemon only), and open the page on your phone.

## What goes wrong

| You see | Cause |
| --- | --- |
| `Bootstrap failed: 5: Input/output error` | plist owner or rights wrong, or it is loaded already: `bootout` first |
| "No route to host" for the host, although `ping` works | the Local Network permission |
| `Operation not permitted` on the music folder | the file permission above |
| Every MP3 fails, FLAC plays | ffmpeg not found: the `PATH` in the plist |

## Ask your LLM

- "Read `player/README.md` and `player/macos.md`. Write the plist with my addresses and folders, then give me the commands one at a time and wait for my output."
- "My player works from Terminal but not from launchd. Here are the log and `launchctl print`. Work through the two permissions in `player/macos.md` first."
