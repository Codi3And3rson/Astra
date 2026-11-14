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
image_checks = w.read(second / 'verification.json').get('image_manifest_version', 0) >= 3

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
    if image_checks:
        # Model enrollment/isolation only: this fixture never pretends to generate.
        w.broker(second, root, 'init')
        w.broker(second, root, 'check-isolation')
        assets = test / 'assets/image-fixture'
        assets.mkdir(parents=True)
        backend = assets / 'fixture-worker.exe'
        shutil.copy2(root / 'bin/adaptive-worker.exe', backend)
        model = assets / 'synthetic-model.bin'
        model.write_bytes(b'TEST DATA: image enrollment, not real model weights')
        image_manifest = {'version': 1, 'name': 'TEST DATA image enrollment', 'backend': str(backend),
            'model': str(model), 'assets': [{'path': str(p), 'sha256': w.digest(p)} for p in (backend, model)],
            'backend_source': 'synthetic worker isolation fixture', 'model_source': 'synthetic fixture',
            'image_kind': 'sd15', 'profile': {'context': 2048, 'threads': 4, 'max_tokens': 128,
                'gpu_layers': 0, 'memory_mib': 2048, 'deadline_seconds': 60, 'qwen35': False}}
        w.atomic(test / 'image-fixture.json', image_manifest)
        w.broker(second, root, 'configure-images', str(test / 'image-fixture.json'))
        image_config = None
        with w.database(root / 'state.sqlite') as db:
            image_config = db.execute("SELECT value FROM meta WHERE key='local_image_model'").fetchone()[0]
        images = root / 'images'
        images.mkdir(exist_ok=True)
        import struct, zlib
        def chunk(kind, payload):
            return struct.pack('>I', len(payload)) + kind + payload + struct.pack('>I', zlib.crc32(kind + payload))
        png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 1, 1, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(b'\0\0\xff\0')) + chunk(b'IEND', b'')
        (images / 'image-preserve.png').write_bytes(png)
        w.atomic(images / 'image-preserve.json', {'id': 'image-preserve', 'status': 'complete',
            'created': 1, 'sha256': w.digest(images / 'image-preserve.png'), 'instruction': 'TEST DATA history preservation'})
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
        if image_checks:
            assert w.broker(second, root, 'images', json.dumps({'operation': 'list'}))['ready']
            assert (images / 'image-preserve.png').read_bytes() == png
        assert w.read(test / 'state.json')['previous'] == old
        note(second, 'after-update')
        assert w.broker(second, root, 'status', 'pending')['state'] == 'revoked'
        w.transition(old)
        if image_checks:
            with w.database(root / 'state.sqlite') as db:
                assert db.execute("SELECT value FROM meta WHERE key='local_image_model'").fetchone()[0] == image_config
            assert (images / 'image-preserve.png').read_bytes() == png
            old_verification = w.read(first / 'verification.json')
            old_format = old_verification.get('image_manifest_version', 1 if 'images' in old_verification.get('regressions', []) else 0)
            if old_format:
                assert w.broker(first, root, 'images', json.dumps({'operation': 'list'}))['ready'] == (old_format >= 3)
        notes = w.broker(first, root, 'recall', 'Preserve')
        assert {n['task'] for n in notes} == {'before-update', 'after-update'}
        assert w.broker(first, root, 'status', 'pending')['state'] == 'revoked'
        w.broker(first, root, 'run', 'pending', expected=1)
        checks.append('rollback preserves notes created before and after update; revoked work cannot replay')
        w.transition(new)
        if image_checks:
            assert w.broker(second, root, 'images', json.dumps({'operation': 'list'}))['ready']
            assert (images / 'image-preserve.png').read_bytes() == png
        if image_checks:
            checks.append('image enrollment and PNG history survive switches; current image format is reverified and legacy verification is not reused')
        assert len(w.broker(second, root, 'recall', 'Preserve')) == 2
        checks.append('forward switch after rollback preserves ledger and history')
finally:
    # Remove only synthetic AppContainer profiles, retain synthetic artifacts/evidence.
    w.broker(second, root, 'cleanup-profiles')

w.atomic(test / 'result.json', {'status': 'PASS', 'old': old, 'new': new, 'checks': checks,
                              'limits': 'Synthetic ledger; Git worktree movement mocked here and exercised on daily promotion'})
print(json.dumps({'status': 'PASS', 'checks': checks, 'evidence': str(test / 'result.json')}, indent=2))
