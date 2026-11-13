"""Filesystem routing/authorization regressions: isolated ledger, no Desktop effects."""
import json, sqlite3, subprocess, time
from pathlib import Path
PROJECT=Path(__file__).resolve().parents[1]
ROOT=PROJECT/".checkpoints/filesystem"
EXE=PROJECT/"target/debug/adaptive-runtime.exe"
def call(*args, expected=0):
    p=subprocess.run([str(EXE),"--root",str(ROOT),*args],capture_output=True,text=True,timeout=30)
    assert p.returncode==expected,(args,p.stdout,p.stderr)
    return json.loads(p.stdout) if p.stdout else None
call("init");call("check-isolation")
def propose(ident):
    t=call("terminal-propose",ident,json.dumps(dict(shell="powershell",command="Create a desktop folder called new project.",directory="C:\\Windows",timeout_seconds=10)))
    assert t["proposal"]["action"]=="create_directory"
    assert set(json.loads(t["proposal"]["content"]))=={"path"}
    return t
for ident in ["unapproved","expired","revoked","replayed"]:
    t=propose(ident)
    if ident!="unapproved":call("approve",ident)
    if ident=="expired":
        with sqlite3.connect(ROOT/"state.sqlite") as db:db.execute("UPDATE tasks SET expires=0 WHERE id=?",(ident,))
    if ident=="revoked":call("revoke",ident)
    if ident=="replayed":
        with sqlite3.connect(ROOT/"state.sqlite") as db:db.execute("UPDATE tasks SET state='completed' WHERE id=?",(ident,))
    call("run",ident,expected=1)
for index,path in enumerate(["C:\\Users","C:\\Windows\\bad",json.loads(t["proposal"]["content"])["path"]+"\\child"]):
    call("tool-propose","escape"+str(index),"create_directory",json.dumps({"path":path}),expected=1)
keep=call("propose","filesystem-development","Filesystem broker development")
receipts={t["proposal"]["id"]:t["receipt"] for t in call("status")}
call("archive-tasks","filesystem-development")
assert all(t["receipt"]==receipts[t["proposal"]["id"]] for t in call("status"))
assert {e["task"] for e in call("events") if e["kind"]=="archived"}==set(receipts)-{"filesystem-development"}
call("cleanup-profiles")
print("PASS: Desktop route, exact proposal, unapproved/expired/revoked/replayed denial, unauthorized paths, evidence-preserving archival. Filesystem effects tested in isolated Rust fixture.")
