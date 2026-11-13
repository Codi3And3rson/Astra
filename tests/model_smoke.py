"""One CPU-only local model task, explicit fixture approval, effect and recall.
Requires release build, init, check-isolation and configure-model to have passed.
No downloads or model sweep. Predeclared ceiling: 60 seconds, 2 GiB job limit.
"""
import json
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
EXE = ROOT / "target/release/adaptive-runtime.exe"
RUNTIME = ROOT / ".runtime"


def call(*args, expected=0):
    p = subprocess.run([str(EXE), "--root", str(RUNTIME), *args],
                       capture_output=True, text=True, encoding="utf-8", timeout=75)
    assert p.returncode == expected, (args[0], p.stdout, p.stderr)
    return json.loads(p.stdout) if p.stdout.strip() else None


if __name__ == "__main__":
    ident = f"local-backup-{time.time_ns()}"
    instruction = "Write a short checklist for preparing a project backup. Include copying the files, verifying the copy, and keeping a second copy in a separate location."
    start = time.perf_counter()
    generated = call("infer", ident, instruction)
    total_infer_ms = round((time.perf_counter() - start) * 1000)
    proposal = generated["task"]
    assert proposal["state"] == "proposed" and proposal["approval_expires"] == 0
    text = proposal["proposal"]["content"].lower()
    requirements = {"copy_files": "cop" in text and "files" in text,
                    "verify_copy": "verif" in text,
                    "separate_second_copy": "second" in text and "separate" in text,
                    "no_transport_marker": "[end of text]" not in text}
    assert all(requirements.values()), proposal
    call("run", ident, expected=1)
    path = RUNTIME / "outputs" / (proposal["digest"] + ".txt")
    assert not path.exists(), "model output authorized itself"
    # Owner-authorized synthetic MVP test: review fixed acceptance criteria,
    # then grant this exact proposal through the trusted CLI channel.
    call("approve", ident, "60")
    completed = call("run", ident)
    assert completed["state"] == "completed"
    assert path.read_text(encoding="utf-8") == proposal["proposal"]["content"].replace("\r\n", "\n")
    recalled = call("recall", "backup")
    assert any(r["task"] == ident for r in recalled)
    report = {"checkpoint": 3, "status": "PASS", "task_id": ident,
              "instruction": instruction, "output": proposal["proposal"]["content"],
              "acceptance": requirements, "inference": generated["inference"],
              "infer_command_wall_ms": total_infer_ms,
              "before_approval_effect_denied": True, "completed": completed,
              "recall_after_restart": True,
              "limitations": "one simple task, not a general quality or performance benchmark; job memory accounting is not total system memory"}
    (ROOT / "evidence/checkpoint-3.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(json.dumps(report, indent=2))
