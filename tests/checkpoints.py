"""Bounded Windows CLI integration checks; no model, network scan or benchmark.
Synthetic recovery fixtures are explicitly distinct from real executor success.
Run: python tests/checkpoints.py
"""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import time

PROJECT = Path(__file__).resolve().parents[1]
EXE = PROJECT / "target/debug/adaptive-runtime.exe"
ROOT = PROJECT / ".checkpoints/core"
PREFIX = f"t{time.time_ns()}"
RESULTS = []


def call(*args, expected=0, crash=None):
    env = os.environ.copy()
    env.pop("ADAPTIVE_TEST_CRASH", None)
    if crash:
        env["ADAPTIVE_TEST_CRASH"] = crash
    p = subprocess.run([str(EXE), "--root", str(ROOT), *args],
                       capture_output=True, text=True, encoding="utf-8", env=env, timeout=15)
    assert p.returncode == expected, (args, p.returncode, p.stdout, p.stderr)
    return json.loads(p.stdout) if p.stdout.strip() else None


def check(name, fn):
    start = time.perf_counter()
    try:
        fn()
        RESULTS.append({"test": name, "status": "PASS", "seconds": round(time.perf_counter()-start, 3)})
    except Exception as e:
        RESULTS.append({"test": name, "status": "FAIL", "error": repr(e)})
        raise


def task(suffix, text="Synthetic checkpoint note"):
    return call("propose", PREFIX + suffix, text)


def journal():
    t = task("journal", 'Durable Unicode note: café / "quoted" / \\')
    assert call("status", t["proposal"]["id"])["digest"] == t["digest"]
    assert task("journal", t["proposal"]["content"])["digest"] == t["digest"]
    call("propose", t["proposal"]["id"], "different payload", expected=1)


def schema():
    base = {"version": 1, "id": PREFIX+"forged", "action": "create_note", "content": "test", "source": "untrusted-model"}
    path = ROOT / "untrusted-proposal.json"
    for change in ({"approved": True}, {"version": 2}, {"action": "shell"}, {"id": "../escape"}, {"target": "C:/Windows/escape"}):
        path.write_text(json.dumps(base | change), encoding="utf-8")
        call("import", str(path), expected=1)
    call("status", base["id"], expected=1)


def crash_commit():
    call("propose", PREFIX+"uncommitted", "test", expected=86, crash="before_journal_commit")
    call("status", PREFIX+"uncommitted", expected=1)
    call("propose", PREFIX+"committed", "survives abrupt process exit", expected=86, crash="after_journal_commit")
    assert call("status", PREFIX+"committed")["state"] == "proposed"


def approvals():
    t = task("approval")
    ident = t["proposal"]["id"]
    call("approve", ident, "3601", expected=1)
    a = call("approve", ident, "30")
    assert a["state"] == "approved" and a["digest"] == t["digest"]
    assert call("revoke", ident)["revoked"]
    assert call("status", ident)["state"] == "revoked"


def gate():
    t = task("gate")
    ident = t["proposal"]["id"]
    call("approve", ident)
    call("run", ident, expected=1)
    assert not (ROOT / "outputs" / (t["digest"] + ".txt")).exists()
    assert call("status", ident)["state"] == "approved"
    assert any(x["task"] == ident and x["kind"] == "denied_isolation_unverified" for x in call("events"))


def recovery():
    # Seed the durable STARTED boundary with synthetic effects, because live
    # executor startup is not verified. This tests reconciliation, not dispatch.
    missing, matching, partial = (task(k) for k in ("missing", "matching", "partial"))
    with sqlite3.connect(ROOT / "state.sqlite") as db:
        for t in (missing, matching, partial):
            db.execute("UPDATE tasks SET state='started' WHERE id=?", (t["proposal"]["id"],))
    (ROOT / "outputs" / (matching["digest"] + ".txt")).write_text(matching["proposal"]["content"], encoding="utf-8")
    (ROOT / "outputs" / (partial["digest"] + ".txt")).write_text("partial", encoding="utf-8")
    result = {t["proposal"]["id"]: t for t in call("recover")}
    assert result[missing["proposal"]["id"]]["state"] == "outcome_unknown"
    assert result[partial["proposal"]["id"]]["state"] == "outcome_unknown"
    assert result[matching["proposal"]["id"]]["state"] == "completed"
    call("approve", missing["proposal"]["id"], expected=1)
    assert call("recover") == []
    assert any(r["task"] == matching["proposal"]["id"] for r in call("recall", "checkpoint"))


def incompatible_db():
    with sqlite3.connect(ROOT / "state.sqlite") as db:
        db.execute("PRAGMA user_version=99")
    try:
        call("status", expected=1)
    finally:
        with sqlite3.connect(ROOT / "state.sqlite") as db:
            db.execute("PRAGMA user_version=1")


def mismatched_digest():
    t = task("digest")
    with sqlite3.connect(ROOT / "state.sqlite") as db:
        db.execute("UPDATE tasks SET digest='corrupted' WHERE id=?", (t["proposal"]["id"],))
    try:
        call("status", t["proposal"]["id"], expected=1)
    finally:
        with sqlite3.connect(ROOT / "state.sqlite") as db:
            db.execute("UPDATE tasks SET digest=? WHERE id=?", (t["digest"], t["proposal"]["id"]))


def junction():
    output = ROOT / "outputs"
    saved = ROOT / "outputs-held"
    outside = ROOT.parent / "junction-sentinel"
    outside.mkdir(exist_ok=True)
    (outside / "sentinel.txt").write_text("untouched", encoding="utf-8")
    output.rename(saved)
    try:
        p = subprocess.run(["cmd.exe", "/d", "/c", "mklink", "/J", str(output), str(outside)], capture_output=True, timeout=5)
        assert p.returncode == 0, p.stderr
        assert output.is_junction()
        call("status", expected=1)
        assert (outside / "sentinel.txt").read_text() == "untouched"
    finally:
        # Nonrecursive removal of this exact verified junction, never its target.
        if output.is_junction():
            os.rmdir(output)
        saved.rename(output)


def isolation():
    report = call("check-isolation")
    assert all(report["isolation"].values()) and report["timeout_terminated"]
    (ROOT.parent / "isolation-results.json").write_text(json.dumps(report, indent=2), encoding="utf-8")


def live_effects():
    t = task("live", 'Actual isolated output: café / "quoted" / \\')
    ident = t["proposal"]["id"]
    path = ROOT / "outputs" / (t["digest"] + ".txt")
    call("run", ident, expected=1)
    assert not path.exists()
    call("approve", ident)
    assert call("run", ident)["state"] == "completed"
    assert path.read_text(encoding="utf-8") == t["proposal"]["content"]
    timestamp = path.stat().st_mtime_ns
    assert call("run", ident)["state"] == "completed"
    assert path.stat().st_mtime_ns == timestamp
    revoked = task("revoked-live")
    call("approve", revoked["proposal"]["id"])
    call("revoke", revoked["proposal"]["id"])
    call("run", revoked["proposal"]["id"], expected=1)
    assert not (ROOT / "outputs" / (revoked["digest"] + ".txt")).exists()
    expired = task("expired-live")
    call("approve", expired["proposal"]["id"], "1")
    time.sleep(1.1)
    call("run", expired["proposal"]["id"], expected=1)
    assert not (ROOT / "outputs" / (expired["digest"] + ".txt")).exists()
    for point, expected in [("before_effect", "outcome_unknown"), ("after_effect", "completed")]:
        t = task(point)
        ident = t["proposal"]["id"]
        call("approve", ident)
        call("broker", ident, expected=86, crash=point)
        assert call("status", ident)["state"] == "started"
        call("recover")
        assert call("status", ident)["state"] == expected


if __name__ == "__main__":
    call("init")
    try:
        for name, fn in [("durable identity and duplicate rejection", journal),
                         ("untrusted proposal/schema rejection", schema),
                         ("abrupt exit before/after journal commit", crash_commit),
                         ("bound approval and revocation state", approvals),
                         ("unverified isolation blocks execution", gate),
                         ("synthetic interrupted-effect reconciliation and recall", recovery),
                         ("unsupported DB schema fails closed", incompatible_db),
                         ("corrupt request digest fails closed", mismatched_digest),
                         ("output-directory junction rejected", junction),
                         ("AppContainer denial and timeout effects", isolation),
                         ("actual brokered effects, grants, replay and crash recovery", live_effects)]:
            check(name, fn)
    finally:
        report = {"checkpoints": [1, 2], "tests": RESULTS,
                  "checkpoint_2": "PASS" if len(RESULTS) == 11 and all(t["status"] == "PASS" for t in RESULTS) else "NOT PASSED",
                  "checkpoint_3": "separately evaluated by local-model smoke task"}
        (ROOT.parent / "core-results.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
        print(json.dumps(report, indent=2))
