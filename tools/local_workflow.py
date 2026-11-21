"""Offline Windows release controller. No installer, dependency downloads or data rollback."""
from __future__ import annotations
import argparse
import contextlib
import ctypes
from ctypes import wintypes
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tarfile
import time

HOME = Path(os.environ.get('ASTRA_LOCAL_HOME', str(Path.home() / 'AstraLocal'))).resolve()
SOURCE = Path(__file__).resolve().parents[1]
CARGO = Path.home() / '.cargo/bin/cargo.exe'
FRONTEND_TESTS = ('desktop_controls', 'usability_v3_ui', 'usability_v3_guided', 'usability_v3_finish', 'usability_v3_accessibility', 'images_ui', 'conversation_ui_verification')
EXES = ('adaptive-runtime.exe', 'adaptive-worker.exe', 'adaptive-desktop.exe')
REGRESSIONS = ('intelligence', 'controlnet_layout', 'images', 'desktop_records', 'conversations', 'conversation_acceptance', 'chat_acceptance', 'checkpoints', 'runtime_paths', 'terminal', 'filesystem', 'projects', 'routines',
               'network', 'devices', 'workflows',
               'capability_security', 'capability_recovery', 'endpoint_tls')

@contextlib.contextmanager
def database(path, **kwargs):
    with contextlib.closing(sqlite3.connect(path, **kwargs)) as db:
        with db:
            yield db

def digest(path):
    with Path(path).open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()

def atomic(path, value):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + '.tmp')
    with tmp.open('w', encoding='utf-8') as f:
        json.dump(value, f, indent=2)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, path)

def read(path):
    return json.loads(Path(path).read_text(encoding='utf-8-sig'))

def run(args, cwd=None, env=None, log=None, timeout=1800):
    result = subprocess.run([str(a) for a in args], cwd=cwd, env=env,
                            capture_output=True, text=True, encoding='utf-8',
                            errors='replace', timeout=timeout)
    if log:
        with Path(log).open('a', encoding='utf-8') as f:
            f.write('\n$ ' + ' '.join(map(str, args)) + '\n' + result.stdout + result.stderr)
    if result.returncode:
        raise RuntimeError(f'{args[0]} failed ({result.returncode}); {log or ""}\n'
                           + (result.stderr or result.stdout)[-2500:])
    return result.stdout

@contextlib.contextmanager
def exclusive(path):
    """An OS lifetime lock, also incompatible with desktop/broker shared leases."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD,
                                  ctypes.c_void_p, wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
    kernel.CreateFileW.restype = wintypes.HANDLE
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    handle = kernel.CreateFileW(str(path), 0xC0000000, 0, None, 4, 0x80, None)
    if handle == ctypes.c_void_p(-1).value:
        raise RuntimeError(f'Astra is open or maintenance is active. Close it and retry: {path}')
    try:
        yield
    finally:
        kernel.CloseHandle(handle)

def broker(release, root, *args, maintenance=False, log=None, expected=0):
    env = os.environ.copy()
    env.pop('ADAPTIVE_TEST_CRASH', None)
    env.pop('ASTRA_MAINTENANCE', None)
    if maintenance:
        env['ASTRA_MAINTENANCE'] = '1'
    p = subprocess.run([str(Path(release) / EXES[0]), '--root', str(root), *args],
                       env=env, capture_output=True, text=True, encoding='utf-8', timeout=360)
    if log:
        with Path(log).open('a', encoding='utf-8') as f:
            f.write(json.dumps({'command': args[0], 'exit': p.returncode,
                                'stdout': p.stdout, 'stderr': p.stderr}) + '\n')
    if p.returncode != expected:
        raise RuntimeError(f'Broker {args[0]} returned {p.returncode}: {p.stderr}')
    return json.loads(p.stdout) if p.stdout.strip() else None

def schema(root):
    with database(Path(root) / 'state.sqlite') as db:
        rows = db.execute("SELECT type,name,sql FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type,name").fetchall()
        return {'version': db.execute('PRAGMA user_version').fetchone()[0],
                'sha256': hashlib.sha256(json.dumps(rows).encode()).hexdigest()}

def backup_data(source, destination):
    """Call with lifetime lease held; backup SQLite including its committed WAL."""
    source, destination = Path(source), Path(destination)
    shutil.copytree(source, destination, ignore=shutil.ignore_patterns(
        '*.sqlite', '*.sqlite-wal', '*.sqlite-shm', '*.lock', 'assets'))
    for path in source.rglob('*.sqlite'):
        out = destination / path.relative_to(source)
        out.parent.mkdir(parents=True, exist_ok=True)
        with database(path.as_uri() + '?mode=ro', uri=True) as a, database(out) as b:
            a.backup(b)
            if b.execute('PRAGMA integrity_check').fetchone() != ('ok',):
                raise RuntimeError('Snapshot integrity check failed')

def verify_release(release):
    release = Path(release).resolve()
    m = read(release / 'release.json')
    if m.get('status') != 'verified' or m.get('format') != 1:
        raise RuntimeError('Release lacks successful verification')
    if set(m['files']) != set(EXES):
        raise RuntimeError('Incomplete frontend/backend/worker pair')
    for name, sha in m['files'].items():
        if digest(release / name) != sha:
            raise RuntimeError('Release file changed: ' + name)
    evidence = release / 'verification.json'
    if digest(evidence) != m['verification_sha256']:
        raise RuntimeError('Verification evidence changed')
    v = read(evidence)
    if v['commit'] != m['commit'] or v['files'] != m['files'] or v['schema'] != m['schema']:
        raise RuntimeError('Verification does not match paired build')
    return m

def release_path(identifier):
    if not identifier or any(c not in 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_' for c in identifier):
        raise RuntimeError('Invalid release ID')
    return HOME / 'releases' / identifier

def smoke(release, root, log):
    root.mkdir(parents=True, exist_ok=True)
    atomic(root / 'managed-runtime.json', {'format': 1, 'synthetic': True})
    atomic(root.parent / 'managed-runtime.json', {'format': 1, 'synthetic': True})
    broker(release, root, 'init', log=log)
    broker(release, root, 'check-isolation', log=log)
    assert {c['id'] for c in broker(release, root, 'capabilities')} == {
        'intelligence', 'notes', 'terminal', 'projects', 'routines',
        'research', 'services', 'devices', 'integrations'}
    broker(release, root, 'propose', 'release-note', 'Release regression retained note')
    broker(release, root, 'run', 'release-note', expected=1)
    broker(release, root, 'approve', 'release-note')
    assert broker(release, root, 'run', 'release-note')['state'] == 'completed'
    before = broker(release, root, 'status', 'release-note')
    broker(release, root, 'propose', 'held-approval', 'Never replay this')
    broker(release, root, 'approve', 'held-approval')
    routine = {'id': 'release-routine', 'first_run': int(time.time()), 'interval_seconds': 60,
               'steps': [{'action': 'create_note', 'content': 'Must not dispatch after an update'}]}
    broker(release, root, 'tool-propose', 'scheduled-definition', 'routine_save', json.dumps(routine))
    broker(release, root, 'approve', 'scheduled-definition')
    broker(release, root, 'run', 'scheduled-definition')
    # Simulate an uncertain effect without dispatching any effect.
    broker(release, root, 'propose', 'uncertain-effect', 'Uncertain synthetic operation')
    with database(root / 'state.sqlite') as db:
        db.execute("UPDATE tasks SET state='started' WHERE id='uncertain-effect'")
    broker(release, root, 'hold-for-update', log=log)
    assert broker(release, root, 'status', 'held-approval')['state'] == 'revoked'
    assert broker(release, root, 'status', 'uncertain-effect')['state'] == 'outcome_unknown'
    broker(release, root, 'check-isolation', log=log)
    broker(release, root, 'run', 'held-approval', expected=1)
    broker(release, root, 'run', 'uncertain-effect', expected=1)
    count = len(broker(release, root, 'status'))
    broker(release, root, 'routine-tick')
    assert len(broker(release, root, 'status')) == count
    assert all(not r['active'] for r in broker(release, root, 'routines')['routines'])
    assert broker(release, root, 'status', 'release-note') == before
    assert broker(release, root, 'recall', 'retained')
    env = os.environ.copy()
    env['ASTRA_DATA_HOME'] = str(root.parent)
    env.pop('ASTRA_MAINTENANCE', None)
    pair = json.loads(run([release / EXES[2], '--verify-pair'], env=env, log=log, timeout=60))
    assert pair['paired'] and Path(pair['broker']).resolve() == (release / EXES[0]).resolve()
    with exclusive(root / 'lifecycle.lock'):
        broker(release, root, 'status', expected=1)
        try:
            run([release / EXES[2], '--verify-pair'], env=env, timeout=30)
        except RuntimeError:
            pass
        else:
            raise RuntimeError('Desktop ignored exclusive maintenance lease')
    return schema(root)

def build():
    if run(['git', 'status', '--porcelain'], SOURCE).strip():
        raise RuntimeError('Commit source changes first; builds use a clean committed snapshot')
    commit = run(['git', 'rev-parse', 'HEAD'], SOURCE).strip()
    identifier = commit[:12] + '-' + str(time.time_ns())
    job = HOME / 'builds' / identifier
    source = job / 'source'
    source.mkdir(parents=True)
    archive = subprocess.check_output(['git', 'archive', commit], cwd=SOURCE)
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(source, filter='data')
    (source / 'evidence').mkdir(exist_ok=True)
    (source / '.checkpoints').mkdir(exist_ok=True)
    log = job / 'build-test.log'
    env = os.environ.copy()
    env['CARGO_TARGET_DIR'] = str(HOME / 'cache/runtime')
    env['ASTRA_OFFLINE_REGRESSION'] = '1'
    env['ASTRA_UI_TEST_TOOLS'] = str(HOME / 'cache/ui-test-tools')
    env.pop('ASTRA_DATA_HOME', None)
    env.pop('ASTRA_MAINTENANCE', None)
    env.pop('ADAPTIVE_TEST_CRASH', None)
    for manifest in ('Cargo.toml', 'desktop/Cargo.toml'):
        cache = HOME / ('cache/desktop' if manifest.startswith('desktop/') else 'cache/runtime')
        for action, extra in [('build', []), ('test', []), ('build', ['--release'])]:
            print(f'{action} {manifest} {extra}', flush=True)
            run([CARGO, action, '--manifest-path', manifest, '--target-dir', cache, '--locked', '--offline', *extra],
                source, env, log)
        # Existing regression scripts expect these paths. Copy only executable artifacts;
        # dependencies stay in a separate cache and are never a runnable release.
        destination = source / ('desktop/target' if manifest.startswith('desktop/') else 'target')
        for profile in ('debug', 'release'):
            (destination / profile).mkdir(parents=True, exist_ok=True)
            names = (EXES[2],) if manifest.startswith('desktop/') else EXES[:2]
            for name in names:
                shutil.copy2(cache / profile / name, destination / profile / name)
    run([sys.executable, 'tests/local_workflow_test.py'], source, env, log)
    for test in REGRESSIONS:
        print('Regression: ' + test, flush=True)
        run([sys.executable, 'tests/' + test + '.py'], source, env, log, timeout=600)
    accessibility_root = source / '.checkpoints/accessibility/.runtime'
    broker(source / 'target/release', accessibility_root, 'init', log=log)
    try:
        broker(source / 'target/release', accessibility_root, 'check-isolation', log=log)
        atomic(source / 'evidence/usability-v3-capabilities.json', broker(source / 'target/release', accessibility_root, 'capabilities'))
    finally:
        broker(source / 'target/release', accessibility_root, 'cleanup-profiles', log=log)
    for test in FRONTEND_TESTS:
        print('Frontend: ' + test, flush=True)
        run(['node', 'tests/' + test + '.mjs'], source, env, log, timeout=120)
    release = HOME / 'releases' / identifier
    release.mkdir(parents=True)
    for name in EXES:
        base = source / ('desktop/target/release' if name == EXES[2] else 'target/release')
        shutil.copy2(base / name, release / name)
    # Marker required by managed frontend. Unverified candidates cannot be launched.
    atomic(release / 'release.json', {'format': 1, 'status': 'testing'})
    root = job / 'release-data/.runtime'
    try:
        fingerprint = smoke(release, root, log)
    finally:
        if (root / 'state.sqlite').exists():
            broker(release, root, 'cleanup-profiles', log=log)
    files = {name: digest(release / name) for name in EXES}
    evidence = {'commit': commit, 'files': files, 'schema': fingerprint,
                'image_manifest_version': 4,
                'regressions': list(REGRESSIONS), 'frontend_tests': list(FRONTEND_TESTS),
                'release_pair_smoke': 'passed', 'log_sha256': digest(log),
                'limits': ['bounded Windows fixtures; prior physical device/model/native UI acceptance remains historical']}
    atomic(release / 'verification.json', evidence)
    atomic(release / 'release.json', {'format': 1, 'status': 'verified', 'id': identifier,
           'commit': commit, 'files': files, 'schema': fingerprint,
           'verification_sha256': digest(release / 'verification.json')})
    verify_release(release)
    print('Verified candidate: ' + identifier)

def transition(identifier):
    target = release_path(identifier)
    candidate = verify_release(target)
    state_path = HOME / 'state.json'
    state = read(state_path) if state_path.exists() else {'current': None, 'previous': None}
    journal_path = HOME / 'transition.json'
    journal = read(journal_path) if journal_path.exists() else None
    if journal and journal['to'] != identifier:
        raise RuntimeError('Finish the interrupted transition to ' + journal['to'] + ' before selecting another release')
    previous = journal['from'] if journal else state.get('current')
    data = HOME / 'data'
    root = data / '.runtime'
    if state.get('current') == identifier and not (HOME / 'transition.json').exists():
        return
    with exclusive(root / 'lifecycle.lock'):
        if state.get('current'):
            current = verify_release(release_path(state['current']))
            if current['schema'] != candidate['schema'] or schema(root) != candidate['schema']:
                raise RuntimeError('Schema incompatible: explicit reviewed migration required; no switch performed')
        stamp = str(time.time_ns())
        backup_data(data, HOME / 'snapshots' / stamp)
        # Durable journal means an interrupted switch never silently launches old code.
        atomic(HOME / 'transition.json', {'from': previous, 'to': identifier, 'snapshot': stamp,
               'original_snapshot': journal.get('original_snapshot', journal['snapshot']) if journal else stamp})
        log = HOME / 'snapshots' / stamp / 'transition.log'
        broker(target, root, 'init', maintenance=True, log=log)
        if schema(root) != candidate['schema']:
            raise RuntimeError('Runtime schema differs; transition remains blocked for review')
        broker(target, root, 'hold-for-update', maintenance=True, log=log)
        broker(target, root, 'check-isolation', maintenance=True, log=log)
        with database(root / 'state.sqlite') as db:
            row = db.execute("SELECT value FROM meta WHERE key='local_model'").fetchone()
        if row:
            manifest = root / 'managed-model.json'
            atomic(manifest, json.loads(row[0]))
            broker(target, root, 'configure-model', str(manifest), maintenance=True, log=log)
        with database(root / 'state.sqlite') as db:
            image = db.execute("SELECT value FROM meta WHERE key='local_image_model'").fetchone()
        if image:
            value = json.loads(image[0])
            verification = read(target / 'verification.json')
            supported = verification.get('image_manifest_version', 1 if 'images' in verification.get('regressions', []) else 0)
            required = 4 if value.get('image_kind') in ('sdxl', 'flux-dev', 'flux-schnell') else 3 if value.get('image_kind') else 2 if value.get('components') is not None else 1
            if supported >= required:
                manifest = root / 'managed-image-model.json'
                atomic(manifest, value)
                broker(target, root, 'configure-images', str(manifest), maintenance=True, log=log)
            else:
                # Preserve the exact enrollment/history for a later forward switch.
                # An older broker must not inherit a newer format's verification.
                with database(root / 'state.sqlite') as db:
                    db.execute("DELETE FROM meta WHERE key='image_isolation_verified'")
        # Keep verified source aligned with the version being selected. Refuse dirty edits.
        verified = HOME / 'verified'
        if run(['git', 'status', '--porcelain'], verified).strip():
            raise RuntimeError('Verified worktree was edited; preserve/commit changes before switching')
        run(['git', 'checkout', '--detach', candidate['commit']], verified)
        tag = 'verified/' + identifier
        if not run(['git', 'tag', '--list', tag], verified).strip():
            run(['git', 'tag', tag, candidate['commit']], verified)
        atomic(state_path, {'current': identifier, 'previous': previous, 'snapshot': stamp})
        (HOME / 'transition.json').unlink()
        print('Selected at closed-app boundary: ' + identifier)

def launch():
    if (HOME / 'transition.json').exists():
        raise RuntimeError('Interrupted transition: inspect transition.json and retry promote with its target; no automatic recovery')
    state = read(HOME / 'state.json')
    release = release_path(state['current'])
    verify_release(release)
    env = os.environ.copy()
    env['ASTRA_DATA_HOME'] = str(HOME / 'data')
    env.pop('ASTRA_MAINTENANCE', None)
    env.pop('ADAPTIVE_TEST_CRASH', None)
    subprocess.run([str(release / EXES[2])], cwd=HOME / 'data', env=env, check=True)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['build', 'promote', 'rollback', 'launch', 'status', 'backup-git'])
    parser.add_argument('release', nargs='?')
    args = parser.parse_args()
    if args.action == 'build':
        with exclusive(HOME / 'build.lock'):
            build()
    elif args.action == 'status':
        print(json.dumps(read(HOME / 'state.json') if (HOME / 'state.json').exists() else {'current': None}, indent=2))
    elif args.action == 'backup-git':
        run(['git', 'push', 'local-backup', '--all'], SOURCE)
        run(['git', 'push', 'local-backup', '--tags'], SOURCE)
    else:
        with exclusive(HOME / 'controller.lock'):
            if args.action == 'launch':
                launch()
            elif args.action == 'rollback':
                previous = read(HOME / 'state.json').get('previous')
                if not previous:
                    raise RuntimeError('No previous verified managed release; installed Astra remains untouched')
                transition(previous)
            else:
                transition(args.release)

if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print(str(error), file=sys.stderr)
        sys.exit(1)
