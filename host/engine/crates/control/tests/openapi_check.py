#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Hold the server to player/control-api.openapi.yaml, and the page's examples too.

Every request here is checked against the schema before it is sent (or must fail it, where the server must refuse it), and
every answer and event of the running fake host is checked after. Needs PyYAML and jsonschema 4.18 or newer:

    cargo build -p engine-control --features fake --bin fake-host
    python3 crates/control/tests/openapi_check.py target/debug/fake-host
"""
import json, re, subprocess, sys, time, urllib.error, urllib.request
from pathlib import Path

import yaml
from jsonschema import Draft202012Validator

PLAYER = Path(__file__).resolve().parents[5] / "player"
SPEC = yaml.safe_load((PLAYER / "control-api.openapi.yaml").read_text())
TOKEN = "check-check-check-check"


def errors(schema, value):
    v = Draft202012Validator({"$ref": f"#/components/schemas/{schema}", "components": SPEC["components"]})
    return [f"{'/'.join(map(str, e.path))}: {e.message}" for e in v.iter_errors(value)]


def must_fit(schema, value, where):
    found = errors(schema, value)
    assert not found, f"{where}: not a {schema}: {found}\n{json.dumps(value)[:600]}"


def operation(method, path):
    """The operation of the file for a real path, and the schema of its body."""
    for p, item in SPEC["paths"].items():
        if re.fullmatch(re.sub(r"\{\w+\}", "[^/]+", p), path.split("?")[0]) and method.lower() in item:
            op = item[method.lower()]
            body = op.get("requestBody", {}).get("content", {}).get("application/json", {}).get("schema", {}).get("$ref", "")
            return op, body.rsplit("/", 1)[-1] or None
    raise AssertionError(f"{method} {path} is not in the file")


def answer_schema(op):
    ok = op["responses"]["200"]
    if "$ref" in ok:
        return ok["$ref"].rsplit("/", 1)[-1]
    return ok["content"]["application/json"]["schema"]["$ref"].rsplit("/", 1)[-1]


def main(binary):
    # The examples on the page.
    page = (PLAYER / "control-api.md").read_text()
    examples = re.findall(r"^```json (\w+)\n(.*?)^```", page, re.M | re.S)
    assert len(examples) >= 6, "the page has lost its examples"
    for name, text in examples:
        must_fit(name, json.loads(text), f"example in control-api.md ({name})")

    host = subprocess.Popen([binary, "0", TOKEN], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    base = host.stdout.readline().strip()
    used = set()

    def request(method, path, body=None):
        req = urllib.request.Request(base + path, method=method, data=None if body is None else json.dumps(body).encode())
        req.add_header("Authorization", f"Bearer {TOKEN}")
        if body is not None:
            req.add_header("Content-Type", "application/json")
        return req

    def call(method, path, body=None, want=200, code=None, valid=True):
        op, schema = operation(method, path)
        used.add(op["summary"])
        if schema:
            assert bool(errors(schema, body)) != valid, f"{method} {path}: the schema should {'take' if valid else 'refuse'} {body}: {errors(schema, body)}"
        try:
            with urllib.request.urlopen(request(method, path, body)) as r:
                status, got, kind = r.status, json.load(r), r.headers["Content-Type"]
        except urllib.error.HTTPError as e:
            status, got, kind = e.code, json.load(e), e.headers["Content-Type"]
        assert (status, got.get("code")) == (want, code), f"{method} {path} {body}: {status} {got}"
        if status == 200:
            must_fit(answer_schema(op), got, f"{method} {path}")
        else:
            assert kind == "application/problem+json"
            must_fit("Problem", got, f"{method} {path}")
            assert (status == 409) == ("current" in got)
        return got

    n = 0

    def cmd(session, **fields):
        nonlocal n
        n += 1
        return {"session_id": session, "command_id": f"check-{n:04}", **fields}

    try:
        events = urllib.request.urlopen(request("GET", "/events"), timeout=20)
        used.add(operation("GET", "/events")[0]["summary"])
        call("GET", "/info")
        call("GET", "/status")
        s = call("POST", "/session", {"client_name": "check"})["session_id"]
        call("POST", "/session", {"client_name": "other"}, 409, "session_held")
        call("POST", "/session", {"client_name": ""}, 422, "invalid", valid=False)
        track = lambda i, name="t", **more: {"item_id": i, "url": f"http://192.168.1.20:8878/{name}/{i}.flac", **more}
        items = [track("a", duration_s=1.5, trim_db=-2.5, title="One \u266b"), track("b"), track("x", "fail")]
        call("PUT", "/queue", cmd(s, queue_revision=0, items=items, start={"item_id": "a", "play": True}, expect={"output_id": "speakers", "max_level_db": -16}))
        call("PUT", "/queue", cmd(s, queue_revision=0, items=items), 409, "stale_queue")
        call("PUT", "/queue", cmd(s, queue_revision=1, items=[{**items[0], "sha": "x"}]), 422, "unknown_field", valid=False)
        call("PUT", "/queue", cmd(s, queue_revision=1, items=[{**items[0], "trim_db": 1}]), 422, "invalid", valid=False)
        seen = []
        for line in events:  # until the next track has begun by itself
            if line.startswith(b"data: "):
                status = json.loads(line[6:])
                must_fit("Status", status, "event")
                seen.append(status)
                if status["play_serial"] == 2:
                    break
        assert [e["seq"] for e in seen] == sorted({e["seq"] for e in seen}), "seq must go up"
        call("POST", "/transport", cmd(s, action="pause"))
        call("POST", "/transport", cmd(s, action="seek", item_id="b", position_s=60))
        call("POST", "/transport", cmd(s, action="seek", item_id="b"), 422, "invalid", valid=False)
        call("POST", "/transport", cmd(s, action="play", item_id="x"))
        time.sleep(0.4)
        failed = call("GET", "/status")
        assert failed["last_error"]["code"] == "fetch_failed" and failed["state"] == "stopped", failed
        call("PUT", "/outputs/speakers/volume", {"level_db": -40})
        time.sleep(0.2)
        call("PUT", "/outputs/speakers/guard", cmd(s, ceiling_db=-30, generation=1))
        call("PUT", "/outputs/speakers/volume", cmd(s, level_db=-20, from_db=-40, allow_large_step=True), 409, "above_ceiling")
        call("DELETE", "/outputs/speakers/guard?generation=1")
        call("PUT", "/outputs/speakers/guard", cmd(s, ceiling_db=-30, generation=0), 422, "invalid", valid=False)
        call("PUT", "/outputs/speakers/dsp", cmd(s, choose={"shaper": "tpdf"}))  # goes with every format
        for kind in call("GET", "/outputs/speakers/dsp")["kinds"]:
            assert kind["chosen"] in [o["id"] for o in kind["options"]], kind
            for o in kind["options"]:
                refused = o["refused"] is not None
                call("PUT", "/outputs/speakers/dsp", cmd(s, choose={kind["kind"]: o["id"]}), *((409, "option_refused") if refused else ()))
            call("PUT", "/outputs/speakers/dsp", cmd(s, choose={kind["kind"]: kind["chosen"]}, when="now"))
        call("PUT", "/outputs/speakers/dsp", cmd(s, choose={"shaper": "no-such"}), 404, "no_such_option")
        call("PUT", "/outputs/speakers/dsp", cmd(s, choose={"filter": "kaiser"}), 422, "unknown_field", valid=False)
        call("PUT", "/outputs/speakers/dsp", cmd(s, choose={}), 422, "invalid", valid=False)
        call("PUT", "/listening-test", cmd(s, b={}), 409, "out_of_reach")
        call("POST", "/transport", cmd(s, action="play", item_id="b"))
        assert call("GET", "/listening-test")["stage"] == "none"
        call("PUT", "/listening-test", cmd(s, b={"choose": {"shaper": "tpdf"}, "leave_out": ["room"], "limiter": "limiter-quick", "volume_db": -0.5}, length_s=5, check="noise", loud_db_spl=90))
        call("PUT", "/listening-test", cmd(s, b={"volume_db": 3}), 422, "invalid", valid=False)
        while call("GET", "/listening-test")["stage"] == "preparing":
            time.sleep(0.1)
        call("POST", "/listening-test", cmd(s, do="begin", task="abx"), 422, "invalid", valid=False)
        call("POST", "/listening-test", cmd(s, do="listen", button="x"), 409, "no_test")
        call("POST", "/listening-test", cmd(s, do="begin", task="abx", rounds=16))
        call("POST", "/listening-test", cmd(s, do="skip_check"))
        while call("GET", "/listening-test")["stage"] != "over":
            assert call("POST", "/listening-test", cmd(s, do="listen", button="x"))["result"] is None
            call("POST", "/listening-test", cmd(s, do="answer", button="a"))
        call("POST", "/listening-test", cmd(s, do="begin", task="preference", rounds=25))
        call("POST", "/listening-test", cmd(s, do="give_up"))
        call("POST", "/listening-test", cmd(s, do="close"))
        call("PUT", "/active-output", cmd(s, output_id="headphones"))
        call("POST", "/stop")
        call("POST", "/transport", cmd("s-0123456789abcdef", action="play"), 409, "superseded")
        missing = {op["summary"] for item in SPEC["paths"].values() for m, op in item.items() if m != "parameters"} - used
        assert not missing, f"never called: {missing}"
    finally:
        host.stdin.close()
        assert host.wait(timeout=10) == 0
    print(f"ok: {len(examples)} examples, {len(used)} operations, {len(seen)} events and {n} commands fit the file")


main(sys.argv[1])
