"""Prepare/launch/inspect an isolated human walkthrough of a verified candidate."""
import argparse
import os
from pathlib import Path
import subprocess
import time
import local_workflow as w


def location(identifier):
    w.release_path(identifier)  # reject traversal
    return w.HOME / 'acceptance' / identifier


def prepare(identifier, filesystem_only=False):
    release = w.release_path(identifier)
    manifest = w.verify_release(release)
    base = location(identifier)
    base.mkdir(parents=True, exist_ok=False)  # never replace a previous walkthrough
    data = base / 'data'
    root = data / '.runtime'
    root.mkdir(parents=True)
    for path in (data, root):
        w.atomic(path / 'managed-runtime.json', {'format': 1, 'synthetic': True})
    w.atomic(data / 'walkthrough.json', {'candidate': identifier, 'synthetic': True})
    log = base / 'preparation.jsonl'
    w.broker(release, root, 'init', log=log)
    w.broker(release, root, 'check-isolation', log=log)
    fixtures = [
        ('accept-note', 'create_note', 'TEST DATA: acceptance note to save and recall after restart.'),
        ('accept-decline', 'terminal', {'shell': 'powershell', 'command': "Write-Output 'TEST DATA: declined command'", 'directory': 'C:\\Windows', 'timeout_seconds': 10}),
        ('accept-result', 'terminal', {'shell': 'powershell', 'command': "Write-Output 'TEST DATA: accepted result'", 'directory': 'C:\\Windows', 'timeout_seconds': 10}),
        ('accept-stop', 'terminal', {'shell': 'cmd', 'command': 'for /L %i in (1,1,2147483647) do @rem TEST-DATA-STOP', 'directory': 'C:\\Windows', 'timeout_seconds': 60}),
        ('accept-withdraw', 'create_note', 'TEST DATA: withdraw this note; it must never be saved.'),
    ]
    if filesystem_only:
        fixtures = []  # The owner enters the acceptance request; no task-list fixtures.
    import json
    for task, action, content in fixtures:
        w.broker(release, root, 'tool-propose', task, action, content if isinstance(content, str) else json.dumps(content), log=log)
    env = os.environ.copy()
    env['ASTRA_DATA_HOME'] = str(data)
    env.pop('ASTRA_MAINTENANCE', None)
    pair = json.loads(w.run([release / w.EXES[2], '--verify-pair'], env=env, log=base / 'pair.log'))
    if Path(pair['webview']).resolve() != (data / 'webview').resolve() or pair['title'] != 'Astra Acceptance - TEST DATA':
        raise RuntimeError('Packaged desktop did not select isolated WebView/title')
    w.atomic(base / 'acceptance.json', {'candidate': identifier, 'commit': manifest['commit'], 'files': manifest['files'],
        'data': str(data), 'automated': 'verified candidate and synthetic pair probe passed',
        'native_walkthrough': 'NOT TESTED', 'screen_reader': 'NOT TESTED',
        'fixtures': [x[0] for x in fixtures], 'created': time.time()})
    script = Path(__file__).resolve()
    launcher = f"$ErrorActionPreference = 'Stop'\n& python '{script}' launch '{identifier}'\nif ($LASTEXITCODE -ne 0) {{ throw 'Acceptance launcher stopped safely' }}\n"
    (base / 'Walkthrough.ps1').write_text(launcher, encoding='utf-8')
    print(base)


def launch(identifier):
    base = location(identifier)
    report = w.read(base / 'acceptance.json')
    release = w.release_path(identifier)
    manifest = w.verify_release(release)
    if report['files'] != manifest['files'] or report['candidate'] != identifier:
        raise RuntimeError('Walkthrough candidate mismatch')
    data = base / 'data'
    if w.read(data / 'walkthrough.json') != {'candidate': identifier, 'synthetic': True}:
        raise RuntimeError('Missing synthetic walkthrough marker')
    env = os.environ.copy()
    env['ASTRA_DATA_HOME'] = str(data)
    env.pop('ASTRA_MAINTENANCE', None)
    env.pop('ADAPTIVE_TEST_CRASH', None)
    with w.exclusive(base / 'controller.lock'):
        w.broker(release, data / '.runtime', 'recover', log=base / 'launch.jsonl')
        subprocess.run([str(release / w.EXES[2])], env=env, cwd=base, check=True)


def inspect(identifier):
    base = location(identifier)
    release = w.release_path(identifier)
    w.verify_release(release)
    root = base / 'data/.runtime'
    w.atomic(base / 'observations.json', {'tasks': w.broker(release, root, 'status'),
        'notes': w.broker(release, root, 'recall', ''), 'events': w.broker(release, root, 'events'),
        'classification': 'Ledger observations only; human usability and screen-reader acceptance require operator evidence.'})
    print(base / 'observations.json')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(__doc__)
    parser.add_argument('action', choices=['prepare', 'prepare-filesystem', 'launch', 'inspect'])
    parser.add_argument('candidate')
    args = parser.parse_args()
    if args.action == 'prepare-filesystem':
        prepare(args.candidate, filesystem_only=True)
    else:
        globals()[args.action](args.candidate)
