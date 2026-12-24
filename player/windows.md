# The player on Windows

A Windows PC can run the player: it only hands over files ([why](README.md#why-it-may-run-anywhere)). Choose this if
your music or your always-on PC is there. If the PC is often switched off, use a small Linux box or the NAS instead. To run the *host* on Windows too, see
[Windows as host](../host/windows.md).

Status: written from documentation, not yet tried

Our [player](app/README.md) runs on Linux. Its code avoids what is known not to work on Windows, but nobody has started it there yet.

| Way | Choose it when |
| --- | --- |
| From source, as a Windows service with a wrapper (WinSW) | the normal choice: starts with the PC, stops cleanly, restarts after a crash |
| From source, with Task Scheduler | you want nothing extra installed |
| Docker Desktop | you use it already. It adds a Linux virtual machine and starts only after you log in, unless you arrange otherwise |

`<this repository>` is the address you cloned this guide from. Addresses: player `192.168.1.20`, host `192.168.1.30`.

## What is different on Windows

The code takes care of these points. If something fails, look here first:

| Where | On Windows | What the player does |
| --- | --- | --- |
| Default folders | there is no `/var` | database and cache go to `%LOCALAPPDATA%\zeeflow-player`; as a service, set the paths as below |
| Replacing or deleting a cached track | fails while the host is still reading it: Windows [does not let a program remove a file in use](https://docs.python.org/3/library/os.html#os.remove) | leaves the file and tries again later |
| Paths of local tracks | come out with `\` | keeps `/` everywhere inside |
| Stop signal | a service manager sends no `SIGTERM`; the wrapper sends Ctrl+C | handles Ctrl+C and Ctrl+Break, and saves the queue at every change, not at exit |
| ffmpeg | not there | install it as below |

## Install from source

In PowerShell:

```powershell
winget install --id=astral-sh.uv -e
winget install --id=Gyan.FFmpeg -e
winget install --id=Git.Git -e
```

Open a new **administrator** PowerShell, so that the new programs are found:

```powershell
git clone <this repository> C:\zeeflow
cd C:\zeeflow\player\app
$env:UV_PYTHON_INSTALL_DIR = "C:\zeeflow\python"   # otherwise Python lands in your user folder
uv sync --frozen --no-dev
mkdir C:\ProgramData\zeeflow-player\cache
(Get-Command ffmpeg).Source                               # note this folder for the service below
```

Try it in the window first, with the settings from the [README](README.md#settings-used-in-the-recipes) as `$env:NAME = "value"`, then
`.\.venv\Scripts\python.exe -m zeeflow_player`. Stop it with Ctrl+C.

For TIDAL: `.\.venv\Scripts\zeeflow-player.exe tidal login`, with `$env:DATABASE_URL` set to the same value as in the service below.

## As a service, with WinSW

[WinSW](https://github.com/winsw/winsw) (MIT licence) turns any program into a Windows service. Download the stable `WinSW-x64.exe` from its releases page, save it as
`C:\zeeflow\service\zeeflow-player.exe`, and put `zeeflow-player.xml` beside it:

```xml
<service>
  <id>zeeflow-player</id>
  <name>ZeeFlow player</name>
  <description>Music library, queue and web page</description>
  <executable>C:\zeeflow\player\app\.venv\Scripts\python.exe</executable>
  <arguments>-m zeeflow_player</arguments>
  <workingdirectory>C:\zeeflow\player\app</workingdirectory>
  <env name="PATH" value="C:\path\to\ffmpeg\bin;%PATH%"/>
  <env name="HOST_URL" value="http://192.168.1.30:18800"/>
  <env name="PLAYER_PASSWORD" value="your own"/>
  <env name="UI_BIND" value="0.0.0.0"/>
  <env name="PORT" value="8877"/>
  <env name="MUSIC_ROOT" value="D:\Music"/>
  <env name="STREAM_BIND" value="0.0.0.0"/>
  <env name="STREAM_PORT" value="8878"/>
  <env name="STREAM_BASE_URL" value="http://192.168.1.20:8878"/>
  <env name="STREAM_ALLOWED_CLIENTS" value="192.168.1.30"/>
  <env name="STREAM_CACHE_DIR" value="C:\ProgramData\zeeflow-player\cache"/>
  <env name="DATABASE_URL" value="sqlite:///C:/ProgramData/zeeflow-player/player.db"/>
  <onfailure action="restart" delay="5 sec"/>
  <stoptimeout>15 sec</stoptimeout>
  <log mode="roll"/>
</service>
```

```powershell
cd C:\zeeflow\service
.\zeeflow-player.exe install
.\zeeflow-player.exe start
.\zeeflow-player.exe status
```

By default the service runs as LocalSystem, which has more rights than a music player needs. In `services.msc`, open the service, *Log On*, and choose an ordinary
local account made for it. Give that account *Modify* on `C:\ProgramData\zeeflow-player` and *Read* on the music and on `C:\zeeflow`. The XML holds a
password: let only administrators and that account read it.

## Or with Task Scheduler

Put the settings in `C:\zeeflow\run.cmd`:

```bat
@echo off
set HOST_URL=http://192.168.1.30:18800
set PLAYER_PASSWORD=your own
set UI_BIND=0.0.0.0
set PORT=8877
rem ... the other settings, one per line ...
cd /d C:\zeeflow\player\app
.venv\Scripts\python.exe -m zeeflow_player >> C:\ProgramData\zeeflow-player\player.log 2>&1
```

Then, as administrator:

```powershell
$a = New-ScheduledTaskAction -Execute "C:\zeeflow\run.cmd"
$t = New-ScheduledTaskTrigger -AtStartup
$s = New-ScheduledTaskSettingsSet -RestartCount 10 -RestartInterval (New-TimeSpan -Minutes 1) `
     -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
$c = Get-Credential        # the account the player runs as
Register-ScheduledTask -TaskName "ZeeFlow player" -Action $a -Trigger $t -Settings $s `
     -User $c.UserName -Password $c.GetNetworkCredential().Password
Start-ScheduledTask -TaskName "ZeeFlow player"
```

- `-ExecutionTimeLimit` of zero means no limit. Left out, Windows [stops the task after three days](https://learn.microsoft.com/en-us/powershell/module/scheduledtasks/new-scheduledtasksettingsset).
- Do not choose the "do not store password" option if the music is on a NAS: such a task [has no access to the network](https://learn.microsoft.com/en-us/windows/win32/taskschd/principal-logontype).
- Ending the task kills the player without warning. That is safe only if the queue is saved at every change.

## Music on a NAS

- **Use the full address** `\\nas\music`, never a drive letter such as `M:`. Drive letters belong to one login; [a service cannot see
  yours](https://learn.microsoft.com/en-us/windows/win32/services/services-and-redirected-drives).
- The account of the service must be allowed on the NAS. The easy way: the same user name and password on the PC and on the NAS.
- `LocalService` does not work for this; it goes to the network as an anonymous guest.
- Read-only rights are enough.

## Firewall

Windows blocks incoming connections by default. As administrator:

```powershell
Get-NetConnectionProfile      # NetworkCategory must be Private; if it is Public:
Set-NetConnectionProfile -InterfaceAlias "Ethernet" -NetworkCategory Private

New-NetFirewallRule -DisplayName "ZeeFlow player web" -Direction Inbound -Action Allow -Protocol TCP `
  -LocalPort 8877 -Profile Private -RemoteAddress LocalSubnet
New-NetFirewallRule -DisplayName "ZeeFlow player files" -Direction Inbound -Action Allow -Protocol TCP `
  -LocalPort 8878 -Profile Private -RemoteAddress 192.168.1.30
```

If Windows asked about Python at the first start and you clicked *Cancel*, it made a blocking rule, and blocking wins. Delete the Python entries in
*Windows Defender Firewall with Advanced Security*, *Inbound Rules*.

## Keep it awake

A sleeping PC serves no music. When plugged in: `powercfg /change standby-timeout-ac 0`. The screen may still switch off. A Windows update that restarts the PC stops the player for a
few minutes; the service comes back by itself, also when nobody logs in.

## In Docker Desktop

Use the `Dockerfile` and `compose.yaml` as in [Linux and containers](linux-and-containers.md#docker-or-podman), with these differences:

- Music: `"D:/Music:/music:ro"`. A NAS folder is better mounted as a [CIFS volume](https://docs.docker.com/engine/storage/volumes/) than through a drive letter.
- Set `STREAM_ALLOWED_CLIENTS: "*"`, because the container sees Docker's address instead of the host's, and let the firewall rule above do the limiting.
- Docker Desktop needs a paid plan in [larger companies](https://docs.docker.com/desktop/setup/install/windows-install/); private use is free.
- With Docker or the player inside plain WSL 2, other devices cannot reach it until you turn on [mirrored networking](https://learn.microsoft.com/en-us/windows/wsl/networking) or forward the port.

## Phone, updates, backup

- Phone: `http://192.168.1.20:8877`. Give the PC a fixed address in the router. From outside, [use a VPN](linux-and-containers.md#reaching-it-from-a-phone-and-from-outside).
- Update: stop the service first, because Windows cannot replace files in use. Then `git pull`, set `UV_PYTHON_INSTALL_DIR` again, `uv sync --frozen --no-dev`, start.
- Backup: stop the service, copy `C:\ProgramData\zeeflow-player\player.db` and the service's XML. They can hold your logins.

## Check that it worked

```powershell
Test-NetConnection 192.168.1.20 -Port 8877      # from another PC: TcpTestSucceeded : True
```

From the host: `curl -I http://192.168.1.20:8878/t/1.flac`. An answer of 404 is right: it works and has no such track. Then restart the PC, do not log in, and open the page on your phone.

## What goes wrong

| You see | Cause |
| --- | --- |
| Works in the window, not as a service | another account: no access to the folder, the NAS, or ffmpeg (`PATH`) |
| `PermissionError: [WinError 32]` | a cached file is in use: the player tries again later; if it stays, another program holds the file |
| Library empty with a NAS | a drive letter instead of `\\nas\music` |
| Stops after exactly three days | the Task Scheduler limit |
| Phone cannot connect, the PC itself can | network set to *Public*, or a blocking rule for Python |

## Ask your LLM

- "Read `player/README.md` and `player/windows.md`. Guide me through the service on my PC, one command at a time, and wait for my output after each."
- "Run the tests in `player/app` on this Windows PC. For each failure, decide whether the test or the player is wrong on Windows, and fix it without breaking Linux."
- "My player runs in a window but not as a service. Here are the WinSW log and my XML. Find the cause with `player/windows.md`."
