# SPDX-License-Identifier: MIT
"""The player's own optional login: one password for the household (PLAYER_PASSWORD).

A browser logs in on /login and gets a cookie: an end date signed with a secret from the database
and the password, so nothing is stored per browser, and a new password logs everybody out. A
program sends the password as `Authorization: Bearer <password>`. Wrong guesses are answered one
per second. On plain HTTP the password can be read on the network: from outside use a VPN or HTTPS.
"""

from __future__ import annotations

import asyncio
import hashlib
import hmac
import secrets
import time
from collections.abc import Callable

from starlette.datastructures import Headers
from starlette.requests import cookie_parser

COOKIE = "zeeflow_login"
VALID_S = 365 * 24 * 3600
WRONG_GUESS_S = 1.0


class Login:
    def __init__(self, password: str | None, secret: Callable[[], str]) -> None:
        """`secret` is asked at the first use (the database is open by then)."""
        self.password = password
        self._load_secret = secret
        self._key: bytes | None = None
        self._slow = asyncio.Lock()

    @property
    def on(self) -> bool:
        return self.password is not None

    def _sign(self, end: str) -> str:
        if self._key is None:
            self._key = f"{self._load_secret()}\n{self.password}".encode()
        return hmac.new(self._key, end.encode(), hashlib.sha256).hexdigest()

    def new_cookie(self) -> str:
        end = str(int(time.time()) + VALID_S)
        return f"{end}.{self._sign(end)}"

    def cookie_ok(self, value: str) -> bool:
        end, _, signature = value.partition(".")
        if not end.isascii() or not end.isdigit() or int(end) < time.time():
            return False
        return hmac.compare_digest(signature.encode(), self._sign(end).encode())

    async def password_ok(self, given: str) -> bool:
        if hmac.compare_digest(given.encode(), (self.password or "").encode()):
            return True
        async with self._slow:  # one after the other, however many ask at once
            await asyncio.sleep(WRONG_GUESS_S)
        return False

    async def allows(self, headers: Headers) -> bool:
        if not self.on:
            return True
        cookie = cookie_parser(headers.get("cookie", "")).get(COOKIE)
        if cookie and self.cookie_ok(cookie):
            return True
        kind, _, given = headers.get("authorization", "").partition(" ")
        return kind.lower() == "bearer" and bool(given) and await self.password_ok(given.strip())


def new_secret() -> str:
    return secrets.token_hex(32)


PAGE = """<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>ZeeFlow player</title>
<style>
body{margin:0;min-height:100vh;display:grid;place-items:center;background:#14161a;color:#e8e6e1;
font:16px system-ui,sans-serif}
form{display:grid;gap:12px;width:min(300px,80vw)}
input,button{font:inherit;padding:12px;border-radius:8px;border:1px solid #444;
background:#1e2127;color:inherit}
button{background:#e8e6e1;color:#14161a;cursor:pointer}p{min-height:1.4em;margin:0;color:#f0a088}
</style></head><body><form>
<label for="p">Password</label>
<input id="p" type="password" autocomplete="current-password" autofocus required>
<button>Log in</button><p role="alert"></p></form>
<script>
const f=document.querySelector('form'),m=document.querySelector('p');
f.addEventListener('submit',async e=>{e.preventDefault();m.textContent='';
try{const r=await fetch('/login',{method:'POST',headers:{'Content-Type':'application/json'},
body:JSON.stringify({password:document.getElementById('p').value})});
if(r.ok)location.href='/';else m.textContent=(await r.json()).detail;}
catch{m.textContent='The player does not answer';}});
</script></body></html>"""
