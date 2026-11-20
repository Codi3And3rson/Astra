"""Real AppContainer terminal acceptance; isolated disposable runtime, no model."""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import time

PROJECT = Path(__file__).resolve().parents[1]
ROOT = PROJECT / '.checkpoints' / 'terminal'
EXE = PROJECT / 'target/debug/adaptive-runtime.exe'
PREFIX = f'terminal-{time.time_ns()}'
results = []


def call(*args, expected=0):
    p = subprocess.run([str(EXE), '--root', str(ROOT), *args], capture_output=True,
                       text=True, encoding='utf-8', timeout=20)
    assert p.returncode == expected, (args, p.stdout, p.stderr)
    return json.loads(p.stdout) if p.stdout else None


def propose(suffix, command, timeout=5, **extra):
    request = dict(shell='cmd', command=command, directory='C:\\Windows\\System32', timeout_seconds=timeout)
    request.update(extra)
    return call('terminal-propose', PREFIX + suffix, json.dumps(request))


def execute(suffix, command, timeout=5):
    t = propose(suffix, command, timeout)
    ident = t['proposal']['id']
    call('approve', ident)
    return call('run', ident)


call('init')
assert {c['id'] for c in call('capabilities')} == {'intelligence','notes','terminal','projects','routines','research','services','devices','integrations'}
assert not any(c['available'] for c in call('capabilities'))
call('check-isolation')
assert all(c['available'] for c in call('capabilities'))
t = propose('approval', 'echo terminal-ok & echo error-output 1>&2 & exit /b 7')
ident = t['proposal']['id']
call('run', ident, expected=1)
call('approve', ident)
call('revoke', ident)
call('run', ident, expected=1)
call('approve', ident, expected=1)
# Revocation is final; a new exact proposal needs a new owner decision.
t = propose('fresh-approval', 'echo terminal-ok & echo error-output 1>&2 & exit /b 7')
ident = t['proposal']['id']
call('approve', ident)
r = call('run', ident)
receipt = json.loads(r['receipt'])
assert r['state'] == 'failed' and receipt['exit'] == 7, r
assert 'terminal-ok' in receipt['stdout'] and 'error-output' in receipt['stderr'], receipt
assert receipt['elapsed_ms'] > 0 and receipt['peak_process_memory_bytes'] > 0
call('run', ident, expected=1)
results.append('exact approval, revocation, streams, exit code, duration, no failed-effect retry')

r = execute('once', 'echo once')
assert call('run', r['proposal']['id'])['receipt'] == r['receipt']
assert not any(k['task'].startswith(PREFIX) for k in call('recall', ''))
results.append('idempotent completed dispatch; terminal output excluded from note knowledge')

for extra in [dict(shell='bash'), dict(directory='relative'), dict(timeout_seconds=61), dict(approved=True)]:
    req = dict(shell='cmd', command='echo denied', directory='C:\\Windows', timeout_seconds=5) | extra
    call('terminal-propose', PREFIX+'invalid', json.dumps(req), expected=1)
results.append('unverified shell, unauthorized directory, excess deadline, forged authority denied')

r = execute('timeout', 'for /L %i in (1,0,2) do @rem wait', 1)
assert r['state'] == 'timed_out', r
t = propose('cancel', 'for /L %i in (1,0,2) do @rem wait', 20)
ident = t['proposal']['id']
call('approve', ident)
p = subprocess.Popen([str(EXE), '--root', str(ROOT), 'run', ident], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
deadline = time.monotonic()+10
while call('status', ident)['state'] != 'started':
    assert time.monotonic() < deadline
    time.sleep(.05)
call('cancel-task', ident)
out, err = p.communicate(timeout=10)
assert p.returncode == 0, err
assert json.loads(out)['state'] == 'cancelled', out
results.append('real job timeout and concurrent owner cancellation')

r = execute('bounded', 'for /L %i in (1,1,1000000) do @echo 0123456789012345678901234567890123456789', 10)
receipt = json.loads(r['receipt'])
assert receipt['output_limit'] and len(receipt['stdout'].encode()) <= 65536, receipt
results.append('bounded pipe capture and output-flood termination')

private = ROOT / 'terminal-secret.txt'
private.write_text('private-sentinel', encoding='utf-8')
r = execute('private', f'type "{private}"')
assert 'private-sentinel' not in json.loads(r['receipt'])['stdout'] and r['state'] == 'failed', r
r = execute('child', 'C:\\Windows\\System32\\whoami.exe')
assert r['state'] == 'failed', r
results.append('shell cannot read owner private file or launch child executable')

t = propose('crash', 'echo uncertain')
with sqlite3.connect(ROOT / 'state.sqlite') as db:
    db.execute("UPDATE tasks SET state='started' WHERE id=?", (t['proposal']['id'],))
    (ROOT / 'outputs' / (t['digest'] + '.txt')).write_text(t['proposal']['content'])
call('recover')
assert call('status', t['proposal']['id'])['state'] == 'outcome_unknown'
results.append('interrupted terminal is never reconciled using note output or automatically retried')

# PowerShell errors remain failures even when later statements succeed or exit zero.
for suffix, command in [('invalid-ps', 'NotAnAstraCommand; Write-Output done'),
                        ('nonterminating', "Write-Error 'denied'; exit 0"),
                        ('access-ps', f"Get-Content -LiteralPath '{private}'; Write-Output done")]:
    task = propose(suffix, command, shell='powershell')
    call('approve', task['proposal']['id'])
    result = call('run', task['proposal']['id'])
    receipt = json.loads(result['receipt'])
    assert result['state'] == 'failed' and receipt['exit'] != 0 and not receipt['task_succeeded'], result

# Authorized verification is inside the same sandbox, never an owner-side read.
for suffix, target, expected in [('verify-readable', 'C:\\Windows', 'completed'),
                                  ('verify-private', str(private.parent), 'failed'),
                                  ('verify-missing', 'C:\\Windows\\astra-nonexistent-folder', 'failed')]:
    task = propose(suffix, 'Write-Output done', shell='powershell', verify_directory=target)
    call('approve', task['proposal']['id'])
    result = call('run', task['proposal']['id'])
    assert result['state'] == expected, result
    assert json.loads(result['receipt'])['task_succeeded'] == (expected == 'completed')

# Translation resolves the actual owner Desktop but does not grant it any ACLs.
for text in ['Create a desktop folder called new project.', 'Create a desktop folder called: new project.']:
    task = propose('natural-' + str(time.time_ns()), text, shell='powershell')
    request = json.loads(task['proposal']['content'])
    assert task['proposal']['action'] == 'create_directory', task
    assert request['path'].endswith('new project'), request
    assert task['state'] == 'proposed' and task['approval_expires'] == 0
    # Deliberately do not approve or mutate the real Desktop from a regression.
results.append('natural-language translation; PowerShell errors; sandbox verification; false-success prevention')

(PROJECT / 'evidence/terminal-acceptance.json').write_text(json.dumps({'tests': results, 'status': 'PASS',
    'scope': 'cmd built-ins; PowerShell unavailable; no project directory enrollment', 'root': str(ROOT)}, indent=2))
print(json.dumps(results, indent=2))
