"""Exercise real release switches on synthetic data. Arguments: OLD_ID NEW_ID.

Only Git worktree movement is mocked; broker, AppContainer, DB, snapshots,
release hashes, transition journals and controller locks are real.
"""
import importlib.util
import json
from pathlib import Path
import shutil
import sys
import time
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('workflow', Path(__file__).parents[1] / 'tools/local_workflow.py')
w = importlib.util.module_from_spec(spec)
spec.loader.exec_module(w)
old, new = sys.argv[1:]
home = w.HOME
test = home / 'lifecycle-tests' / str(time.time_ns())
for identifier in (old, new):
    w.verify_release(w.release_path(identifier))
    shutil.copytree(w.release_path(identifier), test / 'releases' / identifier)
w.HOME = test
root = test / 'data/.runtime'
root.mkdir(parents=True)
w.atomic(root / 'managed-runtime.json', {'synthetic': True})
w.atomic(root.parent / 'managed-runtime.json', {'synthetic': True})
w.atomic(test / 'state.json', {'current': old, 'previous': None})
first = w.release_path(old)
second = w.release_path(new)
checks = []

def note(release, ident):
    w.broker(release, root, 'propose', ident, 'Preserve ' + ident)
    w.broker(release, root, 'approve', ident)
    assert w.broker(release, root, 'run', ident)['state'] == 'completed'

actual_run = w.run
def git_only(args, *a, **kw):
    if str(args[0]) == 'git':
        return ''
    return actual_run(args, *a, **kw)

try:
    w.broker(first, root, 'init')
    w.broker(first, root, 'check-isolation')
    note(first, 'before-update')
    w.broker(first, root, 'propose', 'pending', 'Must not replay')
    w.broker(first, root, 'approve', 'pending')
    with patch.object(w, 'run', side_effect=git_only):
        # Real OS lease blocks the switch before any data/state mutation.
        before = (test / 'state.json').read_bytes()
        with w.exclusive(root / 'lifecycle.lock'):
            try:
                w.transition(new)
            except RuntimeError as error:
                assert 'Close it' in str(error)
            else:
                raise AssertionError('Open-runtime promotion accepted')
        assert before == (test / 'state.json').read_bytes()
        checks.append('busy runtime blocks promotion without pointer change')
        # Inject a failed isolation result, then prove launch is blocked and retry is safe.
        actual_broker = w.broker
        def fail_isolation(release, root, *args, **kw):
            if args[0] == 'check-isolation':
                raise RuntimeError('synthetic isolation failure')
            return actual_broker(release, root, *args, **kw)
        with patch.object(w, 'broker', side_effect=fail_isolation):
            try:
                w.transition(new)
            except RuntimeError as error:
                assert 'synthetic isolation failure' in str(error)
            else:
                raise AssertionError('Failed isolation promoted')
        assert before == (test / 'state.json').read_bytes()
        try:
            w.launch()
        except RuntimeError as error:
            assert 'Interrupted transition' in str(error)
        else:
            raise AssertionError('Interrupted transition launched')
        checks.append('failed isolation leaves journal, preserves pointer and prevents launch')
        w.transition(new)
        assert w.read(test / 'state.json')['previous'] == old
        note(second, 'after-update')
        assert w.broker(second, root, 'status', 'pending')['state'] == 'revoked'
        w.transition(old)
        notes = w.broker(first, root, 'recall', 'Preserve')
        assert {n['task'] for n in notes} == {'before-update', 'after-update'}
        assert w.broker(first, root, 'status', 'pending')['state'] == 'revoked'
        w.broker(first, root, 'run', 'pending', expected=1)
        checks.append('rollback preserves notes created before and after update; revoked work cannot replay')
        w.transition(new)
        assert len(w.broker(second, root, 'recall', 'Preserve')) == 2
        checks.append('forward switch after rollback preserves ledger and history')
finally:
    # Remove only synthetic AppContainer profiles, retain synthetic artifacts/evidence.
    w.broker(second, root, 'cleanup-profiles')

w.atomic(test / 'result.json', {'status': 'PASS', 'old': old, 'new': new, 'checks': checks,
                              'limits': 'Synthetic ledger; Git worktree movement mocked here and exercised on daily promotion'})
print(json.dumps({'status': 'PASS', 'checks': checks, 'evidence': str(test / 'result.json')}, indent=2))
