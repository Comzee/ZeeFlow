# SPDX-License-Identifier: MIT
"""POST /api/ui-state has no in-memory copy: a write the database drops must not answer ok."""

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zeeflow_player import db, routes_player


def client():
    app = FastAPI()
    app.include_router(routes_player.router)
    return TestClient(app, raise_server_exceptions=False)


def test_ui_state_saved_answers_ok(monkeypatch):
    seen = {}
    monkeypatch.setattr(db, "set_setting", lambda k, v: seen.update({k: v}) or True)
    r = client().post("/api/ui-state", json={"tab": "queue"})
    assert r.status_code == 200
    assert r.json() == {"ok": True}
    assert seen == {"ui_state": '{"tab": "queue"}'}


def test_ui_state_not_persisted_is_a_503(monkeypatch):
    monkeypatch.setattr(db, "set_setting", lambda k, v: False)
    r = client().post("/api/ui-state", json={"tab": "queue"})
    assert r.status_code == 503
    assert "ok" not in r.json()
