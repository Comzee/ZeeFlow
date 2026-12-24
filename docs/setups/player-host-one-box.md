# Player and host in one box, target apart

```
┌──────────── one computer ────────────┐
│ PLAYER ── loopback ──> HOST (DSP)    │── network ──> TARGET ── USB or I2S ──> DAC
│ web page, library      finished sound│   ZeeFlow
└──────────────────────────────────────┘
```

One PC, Mac or server does everything except the last step. That leaves one box to buy, start and update, and the
small [target](../../target/README.md) beside the DAC keeps the exact timing.

The two jobs are unequal. The player is irregular: page loads, downloads, cover art, a library scan that reads every disk. The
host has to finish a block of DSP before the target runs short. So this page is about **keeping the player's bursts off the host's cores
and memory**, and even that only as far as the target's buffer leaves something to protect.

## How much separation do you need?

| The target | What the PC may do meanwhile | Separation |
| --- | --- | --- |
| [preloads the finished track](../concepts/ram-preload.md) | anything, once the track has arrived: the network is silent | none |
| buffers some seconds | anything that does not freeze the PC for seconds | none, or a lower priority for the player |
| buffers 300 to 400 ms (ours) | normal use; a library scan or a game may cause a gap | the player on other cores, or in a container |
| buffers under 100 ms | nothing heavy | the cores split properly, or two boxes |

**Buffer first, tuning second.** With seconds of finished sound at the target, or the whole track, a stall of the PC shorter than the buffer is not heard. It costs a slower reaction to volume
changes made in the DSP, a short wait at the start, and memory at the target. Do this first if your target has the RAM.

## Two programs, not one

Put player and host in one package if you like, but run them as **two processes**. Then a player that hangs, leaks memory or restarts for an
update does not stop the music, and each can have its own cores, priority and rights.

| Path | Address | Who may reach it |
| --- | --- | --- |
| browser to player | `0.0.0.0:8877` | your home network |
| player to host: commands | `127.0.0.1:18800`, the [control interface](../../player/control-api.md) | only this box |
| host to player: the track | `http://127.0.0.1:8878/t/<id>.flac`; make the player's file listener bind to `127.0.0.1` | only this box |
| host to target: finished sound | outgoing to `192.168.1.50:18900`, [ZeeFlow](../../protocol/README.md) | nothing to open |

- **Loopback** (`127.0.0.1`) never leaves the machine: no firewall rule, no network card, no Wi-Fi.
- Keep HTTP even though both sit on one disk. It costs nothing next to the DSP, and you can move one half to another box later by changing two addresses.
- The host loads the whole compressed track into RAM at the start. From then on the disk and the internet have no deadline.

## Config example

The keys of [our host](../../host/engine/crates/zeeflow-host/README.md#configure); a key it does not know stops it. The player's settings are in [the player's chapter](../../player/linux-and-containers.md).

```toml
[host]
state_file = "/var/lib/zeeflow/state.json"   # filters chosen in the player are kept here

[control]
listen = ["127.0.0.1:18800"]           # commands from the player on this box only

[source]
allow = ["http://127.0.0.1:8878"]      # the host fetches tracks from here and nowhere else
ram_mib = 2560                         # this track and the next, decoded

[threads]                              # Linux, 8 cores: 0-1 for everything else, 2-7 for the host
# realtime = true                      # for the sending thread only; needs CAP_SYS_NICE, which the service below gives
# lock_memory = true                   # never swapped out; needs LimitMEMLOCK=infinity, also in the service below
main_cpu = 2
dsp_cpus = "3-4"                       # one DSP thread for each channel, so two at most
output_cpu = 7                         # the sending thread, alone on its core

[output.dac]
address = "zeeflow:192.168.1.50:18900?pace=16000000"   # the target; 100 ms of 768 kHz sound in about 40 ms
max_rate_hz = 768000                   # what your DAC takes, never more
bits = 24
filter = "deep-linear"
filter_hires = "bell-gentle-linear"
dither = "triangular"
processes = ["limiter-patient"]
volume_start_db = -30
```

## Order: install and start

| Step | Do | Check before you go on |
| --- | --- | --- |
| 1 | the target | the [reference sender](../../protocol/reference/) on this PC plays a tone on it |
| 2 | the host alone | a file served by `python3 -m http.server --bind 127.0.0.1 8878` plays through it |
| 3 | the player | play, pause, next, volume from a phone |
| 4 | start with the machine | restart the PC; without touching it, a phone can start music. Nothing plays by itself |
| 5 | separation | only now, with the underrun counter before and after |

**Start order should not matter.** Write both programs so that each can start first: the host waits for commands, the player shows "host not
reachable" and tries again. The host connects to the target when a track starts, not when the PC does. An order set in the system hides a missing
retry until the day the host restarts alone.

## On Linux

`Status: written from documentation, not yet tried`. The two files pass `systemd-analyze verify`, no more than that. On our virtual machine server we do the same split, one level up: the
system's own services and all other guests on one group of cores, the host's machine on the rest.

A *slice* is systemd's name for a group of services with common limits. This gives the host cores 2 to 7 and keeps everything else on 0 and 1.
On mixed CPUs or with two threads per core, look at `lscpu -e` first and keep both threads of one core on the same side.

`/etc/systemd/system/host.slice`:

```ini
[Unit]
Description=Cores that belong to the host program

[Slice]
AllowedCPUs=2-7
```

`/etc/systemd/system/zeeflow-host.service`:

```ini
[Unit]
Description=ZeeFlow host: DSP and sender
Wants=network-online.target
After=network-online.target

[Service]
Slice=host.slice
User=zeeflow
ExecStart=/opt/zeeflow/zeeflow-host --config /etc/zeeflow/host.toml
AmbientCapabilities=CAP_SYS_NICE CAP_NET_ADMIN
CapabilityBoundingSet=CAP_SYS_NICE CAP_NET_ADMIN
LimitRTPRIO=50
LimitMEMLOCK=infinity
StateDirectory=zeeflow
MemorySwapMax=0
OOMScoreAdjust=-900
Restart=always
RestartSec=1

[Install]
WantedBy=multi-user.target
```

`CAP_SYS_NICE` and `LimitRTPRIO` let the program make its *sending thread* real time (`SCHED_FIFO`). Do not set real time for the whole service: DSP
threads would then shut out everything else on their cores. `CAP_NET_ADMIN` is for the 2 MiB send buffer; without it, raise `net.core.wmem_max`.

Now move the rest away. Without this step the slice only limits the host and protects nothing:

```sh
for unit in system.slice user.slice init.scope; do sudo systemctl set-property $unit AllowedCPUs=0-1; done
sudo systemctl daemon-reload && sudo systemctl enable --now zeeflow-host
systemctl show -p EffectiveCPUs host.slice system.slice
```

`set-property` survives a restart. To undo it: `sudo systemctl revert system.slice user.slice init.scope`.

- **The player** runs as an ordinary service and so lands in `system.slice`, on cores 0 and 1. Add `CPUWeight=50` and `IOWeight=50` to a noisy one.
- **Containers.** Docker with the systemd driver puts containers in `system.slice` too, so they follow. To be explicit:
  [`--cpuset-cpus=0-1`](https://docs.docker.com/engine/containers/resource_constraints/). A container of its own for the host is possible, but adds nothing: it wants
  real-time rights, locked memory and fixed cores, which is what the container would take away. If the player is in a container and the host is not, `127.0.0.1` inside
  the container is the container itself. Use `--network host` for the player, or let the host listen on the bridge's address and allow only that network.
- **Interrupts** still land on all cores. [Isolation and interrupts](../kernel/isolation-and-interrupts.md) has the next step, and systemd 261 adds
  [`CPUSetPartition=isolated`](https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html). Take it only if your counter is not 0.
- **More separation, same box:** the host as a [clean virtual machine](../../host/clean-vm.md) with its own cores, the player outside it.
  That is what we use every day: one server, the host in one guest, the player in a container in another.

## On Windows

`Status: written from documentation, not yet tried`. Details and links: [host on Windows](../../host/windows.md).

| Topic | Do |
| --- | --- |
| Start | two scheduled tasks "at startup"; the host's with `-Priority 4`, the player's left at 7, which is below normal |
| Cores | usually leave them alone. If needed, start the player with `start "" /belownormal /affinity 3 ...`: cores 0 and 1 |
| Firewall | one inbound rule, for the player's web page (8877). Commands and tracks stay on loopback |
| Sleep | the host holds the PC awake while it plays; no restart for updates in the evening |
| Player in Docker Desktop or WSL2 | then it sits in a virtual machine: `127.0.0.1` is not shared by default. WSL's mirrored network mode shares it |

## On macOS

`Status: written from documentation, not yet tried`. Details and links: [host on macOS](../../host/macos.md).

| Topic | Do |
| --- | --- |
| Start | two `launchd` daemons; `ProcessType` is `Interactive` for the host and `Standard` for the player |
| Cores | cannot be assigned. Quality-of-service classes take their place: *user-initiated* for the DSP, *utility* for the player's scans and downloads |
| Permissions | a daemon needs no local network permission; an app or a login agent asks once |
| Sleep | the host holds a power assertion while it plays |

## When to take two boxes

| Situation | Take |
| --- | --- |
| The NAS or server is always on, the strong PC is not | player on the server, host on the PC: [three boxes](README.md) |
| Long filters at 705.6 or 768 kHz use most of the CPU | a host of its own ([sizing](../../host/sizing.md)) |
| Gaps whenever somebody plays a game or renders video, and the target cannot buffer more | a host of its own |
| You want to update or break the player freely | either; two processes already give most of it |
| You want to know what it does for the sound | the target gets the same samples either way. A host of its own adds an even supply of samples under any load; its effect at the DAC's output is not measured yet |

## Check that it worked

| Check | How | Pass |
| --- | --- | --- |
| Gaps under load | play at the highest rate; meanwhile rescan the library, copy a large file, open twenty browser tabs. Read the target's underrun counter | 0 |
| Cores (Linux) | `ps -eLo psr,cls,rtprio,comm --sort psr` during play | on 2-7 only the host's threads, and the kernel's own |
| Nothing swapped | `grep VmSwap /proc/$(pidof zeeflow-host)/status` | 0 kB |
| The halves are independent | restart the player during a track | the music plays on to the end of the track |
| Nothing exposed | from another computer: `nc -zv <the PC> 18800` and `8878` | refused |

## What goes wrong

| You see | Look at |
| --- | --- |
| Gaps during library scans or downloads | the player shares the host's cores, or memory is short: lock the host's memory, give the player a limit (`MemoryMax=`) |
| Gaps at the start of each track only | the host begins to send before enough is finished: a longer lead |
| "Permission denied" for real time | `LimitRTPRIO` or `CAP_SYS_NICE` missing |
| The host stops when you log out | it runs in your session: make it a system service |
| Host says `connect failed` for the track | the player listens on the outside address only, or sits in a container |

## Ask your LLM

- "Read `docs/setups/player-host-one-box.md`. My PC has this layout: (output of `lscpu -e`). Choose the cores for host and rest, and write the slice, the
  service and the commands to undo everything."
- "Read `player/control-api.md` and this page. Build player and host as two services on one Linux PC, talking over loopback, with a test that
  restarts the player during a track."
- "My target has (size) of RAM and my music is upsampled to (rate). Read `docs/concepts/ram-preload.md`: can I skip the core separation?"
