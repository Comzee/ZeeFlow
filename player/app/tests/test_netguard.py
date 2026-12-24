# SPDX-License-Identifier: MIT
"""netguard.py: outbound media fetches refuse private and special-use addresses on the connected
peer, redirects included."""

import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest
import requests

from zeeflow_player import netguard, streamstore


@pytest.mark.parametrize(
    "addr",
    [
        "10.0.0.5",
        "127.0.0.1",
        "169.254.169.254",
        "172.16.5.4",
        "192.168.0.10",
        "100.64.1.1",
        "0.0.0.0",
        "224.0.0.1",
        "255.255.255.255",
        "::1",
        "fe80::1",
        "fd00::1",
        "::ffff:10.0.0.1",
        "not-an-address",
    ],
)
def test_private_and_special_addresses_are_blocked(addr):
    assert netguard.blocked(addr)


@pytest.mark.parametrize("addr", ["1.1.1.1", "151.101.1.1", "2606:4700::1111"])
def test_public_addresses_pass(addr):
    assert not netguard.blocked(addr)


class _Flac(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"fLaC")

    def log_message(self, *a):
        pass


def serve(handler, host="127.0.0.1"):
    srv = ThreadingHTTPServer((host, 0), handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv


def test_a_loopback_fetch_is_refused_before_any_byte(tmp_path):
    srv = serve(_Flac)
    try:
        with (
            (tmp_path / "x").open("wb") as out,
            pytest.raises(requests.ConnectionError, match="private or special-use"),
        ):
            streamstore._HttpFetcher()(f"http://127.0.0.1:{srv.server_address[1]}/t", out)
        assert (tmp_path / "x").read_bytes() == b""
    finally:
        srv.shutdown()


def test_a_redirect_to_a_refused_address_is_refused(tmp_path, monkeypatch):
    """127.0.0.1 stands in for a public CDN host, 127.0.0.2 for a LAN address it redirects to."""
    target = serve(_Flac, "127.0.0.2")

    class Redirect(BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(302)
            self.send_header("Location", f"http://127.0.0.2:{target.server_address[1]}/t")
            self.end_headers()

        def log_message(self, *a):
            pass

    first = serve(Redirect)
    monkeypatch.setattr(netguard, "blocked", lambda addr: addr == "127.0.0.2")
    try:
        with (
            (tmp_path / "x").open("wb") as out,
            pytest.raises(requests.ConnectionError, match="private or special-use"),
        ):
            streamstore._HttpFetcher()(f"http://127.0.0.1:{first.server_address[1]}/t", out)
        assert (tmp_path / "x").read_bytes() == b""
    finally:
        first.shutdown()
        target.shutdown()


def test_the_session_takes_no_proxy_from_the_environment():
    session = netguard.guarded_session()
    assert session.trust_env is False
    for scheme in ("http://", "https://"):
        assert isinstance(session.get_adapter(scheme + "example.net"), netguard.GuardedAdapter)
