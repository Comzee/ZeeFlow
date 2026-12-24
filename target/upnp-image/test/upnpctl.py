#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""upnpctl.py: a minimal UPnP AV control point, the stand-in for a phone app when a renderer is tested.

Python's standard library only; run it with `python3 -I`. It finds MediaRenderers by SSDP and drives one through the standard
AVTransport:1, RenderingControl:1 and ConnectionManager:1 actions (InstanceID 0), as a control point that hands the renderer one
track URL at a time does. A UPnP error is printed with its errorCode and errorDescription and the exit status is 1.

  upnpctl.py discover [--timeout 4] [--iface-ip 192.168.1.20]
  upnpctl.py (--location URL | --name NAME) [--iface-ip IP] COMMAND
      seturi URL [--title T] [--mime audio/flac]     SetAVTransportURI, with DIDL-Lite metadata
      setnext URL [--title T] [--mime audio/flac]    SetNextAVTransportURI (the gapless hand-over)
      play | stop | pause | seek HH:MM:SS
      state                                          GetTransportInfo, GetPositionInfo, GetMediaInfo: one line each
      getvol | setvol N
      protocolinfo                                   GetProtocolInfo: the sink list
      playwait URL [--seconds N] [--title T] [--mime M]
                                                     seturi, play, wait for PLAYING (15 s at most), then the state every 2 s for N s
"""
import argparse
import socket
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from xml.sax.saxutils import escape

SSDP_ADDR = ("239.255.255.250", 1900)
RENDERER = "urn:schemas-upnp-org:device:MediaRenderer:1"
SERVICES = {
    "AVTransport": "urn:schemas-upnp-org:service:AVTransport:1",
    "RenderingControl": "urn:schemas-upnp-org:service:RenderingControl:1",
    "ConnectionManager": "urn:schemas-upnp-org:service:ConnectionManager:1",
}
MIME_BY_EXT = {
    "flac": "audio/flac", "mp3": "audio/mpeg", "m4a": "audio/mp4", "mp4": "audio/mp4", "aac": "audio/aac", "wav": "audio/wav",
    "aif": "audio/aiff", "aiff": "audio/aiff", "dsf": "audio/x-dsf", "dff": "audio/x-dff", "ogg": "audio/ogg", "opus": "audio/ogg",
    "wv": "audio/x-wavpack",
}


class UpnpError(Exception):
    pass


def local(tag):
    return tag.rsplit("}", 1)[-1]


def child_text(node, name):
    for c in node:
        if local(c.tag) == name:
            return (c.text or "").strip()
    return ""


def describe(location):
    """Fetch a device description: its name, UDN and the control URL of each service we use."""
    with urllib.request.urlopen(urllib.request.Request(location, headers={"User-Agent": "upnpctl/1"}), timeout=5) as r:
        root = ET.fromstring(r.read())
    base = location
    for n in root:
        if local(n.tag) == "URLBase" and (n.text or "").strip():
            base = n.text.strip()
    out = {"location": location, "friendlyName": "", "UDN": "", "deviceType": "", "control": {}}
    for dev in root.iter():
        if local(dev.tag) != "device":
            continue
        if not out["friendlyName"] or child_text(dev, "deviceType") == RENDERER:
            out["friendlyName"] = child_text(dev, "friendlyName") or out["friendlyName"]
            out["UDN"] = child_text(dev, "UDN") or out["UDN"]
            out["deviceType"] = child_text(dev, "deviceType") or out["deviceType"]
        for sl in dev:
            if local(sl.tag) != "serviceList":
                continue
            for svc in sl:
                st = child_text(svc, "serviceType")
                for short, urn in SERVICES.items():
                    if st == urn and short not in out["control"]:
                        out["control"][short] = urllib.parse.urljoin(base, child_text(svc, "controlURL"))
    return out


def discover(timeout, iface_ip):
    """SSDP M-SEARCH for MediaRenderers: the LOCATION of every one that answers."""
    msg = ("M-SEARCH * HTTP/1.1\r\n"
           f"HOST: {SSDP_ADDR[0]}:{SSDP_ADDR[1]}\r\n"
           'MAN: "ssdp:discover"\r\n'
           "MX: 2\r\n"
           f"ST: {RENDERER}\r\n"
           "USER-AGENT: Linux/6 UPnP/1.1 upnpctl/1\r\n\r\n").encode()
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM, socket.IPPROTO_UDP)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_TTL, 2)
    if iface_ip:
        s.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_IF, socket.inet_aton(iface_ip))
        s.bind((iface_ip, 0))
    locations = []
    end = time.monotonic() + timeout
    sent = 0.0
    while True:
        now = time.monotonic()
        if now >= end:
            break
        if now - sent >= 1.0:  # UDP is lossy: ask again every second
            s.sendto(msg, SSDP_ADDR)
            sent = now
        s.settimeout(max(0.05, min(0.5, end - now)))
        try:
            data, _ = s.recvfrom(65535)
        except socket.timeout:
            continue
        head = {}
        for ln in data.decode("utf-8", "replace").split("\r\n")[1:]:
            if ":" in ln:
                k, v = ln.split(":", 1)
                head[k.strip().lower()] = v.strip()
        loc = head.get("location")
        if loc and loc not in locations:
            locations.append(loc)
    s.close()
    return locations


def soap(dev, service, action, args):
    """One SOAP action; the answer's arguments as a dict. A UPnP fault raises UpnpError with its code and text."""
    url = dev["control"].get(service)
    if not url:
        raise UpnpError(f"the device has no {service} service ({dev['location']})")
    urn = SERVICES[service]
    body = "".join(f"<{k}>{escape(str(v))}</{k}>" for k, v in args)
    env = ('<?xml version="1.0" encoding="utf-8"?>'
           '<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/">'
           f'<s:Body><u:{action} xmlns:u="{urn}">{body}</u:{action}></s:Body></s:Envelope>').encode("utf-8")
    req = urllib.request.Request(url, data=env, method="POST", headers={
        "Content-Type": 'text/xml; charset="utf-8"', "SOAPACTION": f'"{urn}#{action}"', "User-Agent": "upnpctl/1", "Connection": "close"})
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            raw = r.read()
    except urllib.error.HTTPError as e:
        raw = e.read()
        code = desc = ""
        try:
            for n in ET.fromstring(raw).iter():
                if local(n.tag) == "errorCode":
                    code = (n.text or "").strip()
                elif local(n.tag) == "errorDescription":
                    desc = (n.text or "").strip()
        except ET.ParseError:
            pass
        if code or desc:
            raise UpnpError(f"{service}#{action}: UPnP error {code or '?'}: {desc or '(no description)'} (HTTP {e.code})") from None
        raise UpnpError(f"{service}#{action}: HTTP {e.code} {e.reason}: {raw[:300].decode('utf-8', 'replace')}") from None
    except (urllib.error.URLError, OSError) as e:
        raise UpnpError(f"{service}#{action}: {url}: {e}") from None
    out = {}
    try:
        for n in ET.fromstring(raw).iter():
            if local(n.tag) == action + "Response":
                for c in n:
                    out[local(c.tag)] = c.text or ""
    except ET.ParseError as e:
        raise UpnpError(f"{service}#{action}: the answer is not XML: {e}") from None
    return out


def didl(url, title, mime):
    return ('<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/" '
            'xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/">'
            '<item id="0" parentID="-1" restricted="1">'
            f"<dc:title>{escape(title)}</dc:title>"
            "<upnp:class>object.item.audioItem.musicTrack</upnp:class>"
            f'<res protocolInfo="http-get:*:{escape(mime)}:*">{escape(url)}</res>'
            "</item></DIDL-Lite>")


def mime_of(url, given):
    if given:
        return given
    ext = urllib.parse.urlparse(url).path.rsplit(".", 1)[-1].lower()
    return MIME_BY_EXT.get(ext, "audio/flac")


def title_of(url, given):
    return given or urllib.parse.unquote(urllib.parse.urlparse(url).path.rsplit("/", 1)[-1]) or "track"


def set_uri(dev, action, url, title, mime):
    m, t = mime_of(url, mime), title_of(url, title)
    key = "NextURI" if action == "SetNextAVTransportURI" else "CurrentURI"
    soap(dev, "AVTransport", action, [("InstanceID", 0), (key, url), (key + "MetaData", didl(url, t, m))])
    print(f"{action}: {url} ({m}, '{t}')")


def state_lines(dev):
    t = soap(dev, "AVTransport", "GetTransportInfo", [("InstanceID", 0)])
    p = soap(dev, "AVTransport", "GetPositionInfo", [("InstanceID", 0)])
    m = soap(dev, "AVTransport", "GetMediaInfo", [("InstanceID", 0)])
    return t, [
        f"transport: {t.get('CurrentTransportState', '?')} status {t.get('CurrentTransportStatus', '?')} speed {t.get('CurrentSpeed', '?')}",
        f"position:  track {p.get('Track', '?')} {p.get('RelTime', '?')} / {p.get('TrackDuration', '?')} uri {p.get('TrackURI', '')}",
        f"media:     tracks {m.get('NrTracks', '?')} duration {m.get('MediaDuration', '?')} current {m.get('CurrentURI', '')} next {m.get('NextURI', '')}",
    ]


def find_device(a):
    if a.location:
        return describe(a.location)
    want = a.name.lower()
    seen = []
    for loc in discover(a.timeout, a.iface_ip):
        try:
            d = describe(loc)
        except (OSError, ET.ParseError):
            continue
        seen.append(d["friendlyName"])
        if d["friendlyName"].lower() == want and "AVTransport" in d["control"]:
            return d
    raise UpnpError(f"no renderer named '{a.name}' answered in {a.timeout} s (seen: {', '.join(seen) or 'none'})")


def main():
    ap = argparse.ArgumentParser(description="a minimal UPnP AV control point", epilog=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--location", help="the renderer's description URL (discover prints it)")
    ap.add_argument("--name", help="the renderer's friendly name, found by SSDP")
    ap.add_argument("--iface-ip", default="", help="this host's address on the renderer's network (the SSDP search goes out there)")
    ap.add_argument("--timeout", type=float, default=4.0, help="seconds an SSDP search listens (default 4)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("discover")
    for name in ("seturi", "setnext", "playwait"):
        p = sub.add_parser(name)
        p.add_argument("url")
        p.add_argument("--title", default="")
        p.add_argument("--mime", default="", help="default: from the URL's extension (audio/flac when unknown)")
        if name == "playwait":
            p.add_argument("--seconds", type=float, default=20.0)
    for name in ("play", "stop", "pause", "state", "getvol", "protocolinfo"):
        sub.add_parser(name)
    sub.add_parser("seek").add_argument("target", help="HH:MM:SS")
    sub.add_parser("setvol").add_argument("volume", type=int)
    a = ap.parse_args()

    try:
        if a.cmd == "discover":
            locs = discover(a.timeout, a.iface_ip)
            if not locs:
                print(f"no MediaRenderer answered in {a.timeout} s", file=sys.stderr)
                return 1
            for loc in locs:
                try:
                    d = describe(loc)
                except (OSError, ET.ParseError) as e:
                    print(f"{loc}: the description could not be read: {e}")
                    continue
                print(f"{d['friendlyName']}\n  UDN      {d['UDN']}\n  LOCATION {d['location']}")
                for short in SERVICES:
                    print(f"  {short:<17} {d['control'].get(short, '(none)')}")
            return 0
        if not a.location and not a.name:
            ap.error("--location URL or --name NAME is needed for this command")
        dev = find_device(a)
        if a.cmd in ("seturi", "setnext"):
            set_uri(dev, "SetAVTransportURI" if a.cmd == "seturi" else "SetNextAVTransportURI", a.url, a.title, a.mime)
        elif a.cmd == "play":
            soap(dev, "AVTransport", "Play", [("InstanceID", 0), ("Speed", 1)])
            print("Play: ok")
        elif a.cmd == "stop":
            soap(dev, "AVTransport", "Stop", [("InstanceID", 0)])
            print("Stop: ok")
        elif a.cmd == "pause":
            soap(dev, "AVTransport", "Pause", [("InstanceID", 0)])
            print("Pause: ok")
        elif a.cmd == "seek":
            soap(dev, "AVTransport", "Seek", [("InstanceID", 0), ("Unit", "REL_TIME"), ("Target", a.target)])
            print(f"Seek: {a.target} ok")
        elif a.cmd == "state":
            print("\n".join(state_lines(dev)[1]))
        elif a.cmd == "getvol":
            v = soap(dev, "RenderingControl", "GetVolume", [("InstanceID", 0), ("Channel", "Master")])
            print(f"volume: {v.get('CurrentVolume', '?')}")
        elif a.cmd == "setvol":
            soap(dev, "RenderingControl", "SetVolume", [("InstanceID", 0), ("Channel", "Master"), ("DesiredVolume", a.volume)])
            v = soap(dev, "RenderingControl", "GetVolume", [("InstanceID", 0), ("Channel", "Master")])
            print(f"SetVolume {a.volume}: reads back {v.get('CurrentVolume', '?')}")
        elif a.cmd == "protocolinfo":
            v = soap(dev, "ConnectionManager", "GetProtocolInfo", [])
            for item in (v.get("Sink") or "").split(","):
                if item:
                    print(item)
        elif a.cmd == "playwait":
            set_uri(dev, "SetAVTransportURI", a.url, a.title, a.mime)
            soap(dev, "AVTransport", "Play", [("InstanceID", 0), ("Speed", 1)])
            print("Play: ok")
            end = time.monotonic() + 15
            st = "?"
            while time.monotonic() < end:
                st = soap(dev, "AVTransport", "GetTransportInfo", [("InstanceID", 0)]).get("CurrentTransportState", "?")
                if st == "PLAYING":
                    break
                time.sleep(0.5)
            if st != "PLAYING":
                print("\n".join(state_lines(dev)[1]))
                raise UpnpError(f"the renderer did not reach PLAYING in 15 s (it reads {st})")
            end = time.monotonic() + a.seconds
            while True:
                t, lines = state_lines(dev)
                print(time.strftime("%H:%M:%S"), " | ".join(lines))
                if t.get("CurrentTransportState") != "PLAYING":
                    raise UpnpError(f"the renderer left PLAYING: {t.get('CurrentTransportState')} ({t.get('CurrentTransportStatus')})")
                if time.monotonic() >= end:
                    break
                time.sleep(2)
        return 0
    except UpnpError as e:
        print(f"upnpctl: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
