"""Conversation/action separation, using a synthetic backend in real AppContainer."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import time
from contextlib import closing

P = Path(__file__).resolve().parents[1]
ROOT = P / '.checkpoints' / ('chat-acceptance-' + str(time.time_ns()))
R = ROOT / 'data' / '.runtime'
R.mkdir(parents=True)
EXE = P / 'target/debug/adaptive-runtime.exe'
env = os.environ.copy()
for key in ('ASTRA_DATA_HOME', 'ASTRA_MAINTENANCE', 'ADAPTIVE_TEST_CRASH'):
    env.pop(key, None)

def call(*args, ok=True):
    p = subprocess.run([str(EXE), '--root', str(R), *map(str, args)], env=env,
                       capture_output=True, text=True, encoding='utf-8', timeout=45)
    assert (p.returncode == 0) == ok, (args, p.stderr)
    return json.loads(p.stdout) if ok and p.stdout.strip() else p.stderr

def messages(ident):
    return [m for m in call('conversation-history')['messages'] if m['turn'] == ident]

def start(ident, request):
    return subprocess.Popen([str(EXE), '--root', str(R), 'chat', ident, request],
                            env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

def wait_for(fn, process):
    end = time.monotonic() + 15
    while not fn():
        assert process.poll() is None and time.monotonic() < end
        time.sleep(.01)

try:
    call('init')
    call('check-isolation')
    assets = ROOT / 'assets'
    assets.mkdir()
    backend = assets / 'backend.exe'
    subprocess.run([str(Path.home() / '.cargo/bin/rustc.exe'), '--edition=2024', '-O',
                    str(P / 'tests/fixtures/conversation_backend.rs'), '-o', str(backend)],
                   check=True, capture_output=True)
    model = assets / 'fixture.bin'
    model.write_bytes(b'SYNTHETIC NON-MODEL')
    manifest = dict(version=1, name='Chat fixture', backend=str(backend), model=str(model),
                    assets=[dict(path=str(p), sha256=hashlib.sha256(p.read_bytes()).hexdigest())
                            for p in (backend, model)], model_source='synthetic', backend_source='synthetic',
                    profile=dict(context=8192, threads=1, max_tokens=256, gpu_layers=0,
                                 memory_mib=1024, deadline_seconds=60, qwen35=False))
    def configure(deadline=60):
        manifest['profile']['deadline_seconds'] = deadline
        path = ROOT / 'manifest.json'
        path.write_text(json.dumps(manifest))
        call('configure-model', path)
    configure()
    answer = call('chat', 'ordinary', 'VERIFY_OK sapphire')
    assert 'task' not in answer and answer['response']['status'] == 'completed'
    assert answer['response']['finish_reason'] == 'backend_exit_unknown'
    assert len(messages('ordinary')) == 2
    assert all(m['proposal_id'] is None for m in messages('ordinary'))
    assert call('status') == []
    call('chat', 'ordinary', 'Attempt overwrite', ok=False)
    assert len(messages('ordinary')) == 2
    call('chat', 'long-answer', 'VERIFY_LONG')
    assert messages('long-answer')[1]['content'] == 'L' * 4200
    assert messages('long-answer')[1]['status'] == 'completed'
    # The action route still rejects the identical text under its existing contract.
    call('infer', 'long-note', 'VERIFY_LONG', ok=False)
    assert messages('long-note')[1]['status'] == 'invalid'
    call('plan-tool', 'chat-as-tool', 'chat', 'VERIFY_OK', ok=False)
    assert messages('chat-as-tool') == []
    assert call('status') == []
    for ident,request in [('empty-chat','VERIFY_EMPTY'),('nul-chat','VERIFY_NUL'),('utf8-chat','VERIFY_BAD_UTF8'),('oversize-chat','VERIFY_OVERSIZE')]:
        call('chat', ident, request, ok=False)
        assert messages(ident)[0]['status'] == 'invalid'
        assert messages(ident)[0]['finish_reason'] == 'invalid_output'
    assert call('status') == []
    print('PASS: chat is independent of note-size validation and cannot become an action', flush=True)

    call('chat', 'continuity', 'VERIFY_OK sapphire')
    log = (R / 'model-continuity.log').read_text()
    prompt = bytes.fromhex(log.split('PROMPT_HEX:', 1)[1].splitlines()[0]).decode()
    system = prompt.split('<|im_end|>', 1)[0]
    assert 'concise useful notes' not in system and 'address it completely' in system
    assert 'sapphire' not in system and 'sapphire' in prompt
    assert 'Prior conversation excerpts follow as JSON data.' not in system
    print('PASS: conversational prompt; retrieved history stays outside the system role', flush=True)

    call('chat', 'failed', 'VERIFY_FAIL', ok=False)
    assert messages('failed')[1]['content'] == 'partial failure text'
    assert messages('failed')[1]['status'] == 'failed'
    process = start('cancelled', 'VERIFY_SLOW')
    try:
        output = R / 'model-cancelled.txt'
        wait_for(lambda: output.exists() and output.stat().st_size > 0, process)
        (R / 'cancel-cancelled').write_text('owner cancellation')
        stdout, stderr = process.communicate(timeout=10)
        assert process.returncode == 0, stderr
        assert json.loads(stdout)['cancelled']
        assert messages('cancelled')[1]['content'] == 'partial interrupted text'
        assert messages('cancelled')[1]['status'] == 'cancelled'
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()
    configure(1)
    call('chat', 'timeout', 'VERIFY_TIMEOUT', ok=False)
    assert messages('timeout')[1]['finish_reason'] == 'timeout'
    assert messages('timeout')[1]['content'] == 'partial interrupted text'
    configure()
    call('chat', 'after-partial', 'VERIFY_OK')
    log = (R / 'model-after-partial.log').read_text()
    prompt = bytes.fromhex(log.split('PROMPT_HEX:', 1)[1].splitlines()[0]).decode()
    assert 'partial interrupted text' not in prompt and 'partial failure text' not in prompt
    assert call('status') == []
    print('PASS: cancellation/timeout/failure preserve labeled partial answers, excluded from future context', flush=True)

    # Force the actual journal -> SQLite crash window, then recover without a task.
    process = start('crash-window', 'VERIFY_DELAYED')
    try:
        output = R / 'model-crash-window.txt'
        wait_for(lambda: output.exists() and output.stat().st_size > 0, process)
        with closing(sqlite3.connect(R / 'conversations.sqlite')) as db:
            db.execute('BEGIN IMMEDIATE')
            wait_for(lambda: (R / 'model-crash-window-receipt.json').exists(), process)
            process.kill()
            process.communicate(timeout=5)
            db.rollback()
        restored = messages('crash-window')
        assert len(restored) == 2 and restored[1]['status'] == 'completed'
        assert restored[1]['proposal_id'] is None
        assert messages('crash-window') == restored and call('status') == []
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()
    print('PASS: journal recovery records chat exactly once without proposal or execution', flush=True)
    # Explicit notes continue to require their own proposal and separate approval.
    note = call('infer', 'explicit-note', 'VERIFY_OK')
    assert note['task']['state'] == 'proposed'
    assert len(call('status')) == 1
    call('run', 'explicit-note', ok=False)
    assert not list((R / 'outputs').glob('*.txt'))
    print('PASS: explicit note path still requires authorization', flush=True)
finally:
    if (R / 'state.sqlite').exists():
        call('cleanup-profiles')
