"""Verify the changed launcher with the pinned primary model in a separate runtime."""
import json
import os
from pathlib import Path
import subprocess
import time

PROJECT = Path(__file__).resolve().parents[1]
ROOT = PROJECT / '.checkpoints' / 'terminal-model'
EXE = PROJECT / '.checkpoints/build/release/adaptive-runtime.exe'


def call(*args):
    p = subprocess.run([str(EXE), '--root', str(ROOT), *args], capture_output=True,
                       text=True, encoding='utf-8', timeout=330)
    assert p.returncode == 0, p.stderr
    return json.loads(p.stdout)


call('init')
call('check-isolation')
call('configure-model', str(PROJECT / 'evidence/qwen35/manifest-cpu.json'))
ident = f'cancel-{time.time_ns()}'
p = subprocess.Popen([str(EXE), '--root', str(ROOT), 'infer', ident,
                      'Write a long list of project ideas.', str(os.getpid())],
                     stdout=subprocess.PIPE, stderr=subprocess.PIPE)
deadline = time.monotonic()+180
while not (ROOT / f'model-{ident}.txt').exists():
    assert p.poll() is None and time.monotonic() < deadline
    time.sleep(.025)
start = time.monotonic()
(ROOT / f'cancel-{ident}').write_text('owner cancellation')
p.communicate(timeout=5)
latency = time.monotonic()-start
assert latency < 2
assert not any(t['proposal']['id'] == ident for t in call('status'))
result = call('infer', f'recovery-{time.time_ns()}', 'Write one short sentence about checking a backup.')
assert result['task']['state'] == 'proposed' and result['task']['proposal']['content'].strip()
assert result['task']['approval_expires'] == 0
planned = call('plan-tool', f'plan-{time.time_ns()}', 'terminal', "Draft an exact terminal request. shell must be powershell. command must be Write-Output 'ASTRA-PLAN-OK'. directory must be C:\\Windows. timeout_seconds must be 10. Return only the JSON object.")
task = planned['task']
assert task['state'] == 'proposed' and task['approval_expires'] == 0 and task['proposal']['action'] == 'terminal'
request = json.loads(task['proposal']['content'])
assert request['shell'] == 'powershell' and request['command'] == "Write-Output 'ASTRA-PLAN-OK'", request
call('approve', task['proposal']['id'])
executed = call('run', task['proposal']['id'])
assert executed['state'] == 'completed' and 'ASTRA-PLAN-OK' in executed['receipt']
report = {'status': 'PASS', 'model': 'Qwen3.5-9B Q4_K_M CPU', 'cancel_seconds': latency,
          'model_planned_terminal': 'validated unapproved proposal; explicitly approved execution verified', 'cancelled_task_not_proposed': True, 'subsequent_inference': 'unapproved proposal',
          'isolation': 'separate runtime; existing model settings unchanged'}
(PROJECT / 'evidence/terminal-model-regression.json').write_text(json.dumps(report, indent=2))
print(json.dumps(report, indent=2))
