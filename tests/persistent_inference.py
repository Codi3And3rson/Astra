"""Opt-in real pinned-model acceptance. Writes only isolated synthetic runtime data.

Run with --real after compiling the candidate. Ordinary offline gates should not
require the workstation's model assets. No test alters or promotes the daily app.
"""
import argparse
import ctypes
import json
import os
from pathlib import Path
import queue
import shutil
import sqlite3
import subprocess
import threading
import time
from contextlib import closing

P = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--real', action='store_true')
parser.add_argument('--long', action='store_true')
parser.add_argument('--reuse-assets', type=Path)
parser.add_argument('--broker', type=Path, default=P / 'target/debug/adaptive-runtime.exe')
parser.add_argument('--evidence', type=Path, default=P / '.checkpoints' / ('persistent-real-' + str(time.time_ns())))
args = parser.parse_args()
if not args.real:
    print('SKIP: real pinned-model acceptance requires --real; no model-quality claim made.')
    raise SystemExit(0)
root = args.evidence.resolve()
daily = (Path.home() / 'AstraLocal/data').resolve()
assert root != daily and daily not in root.parents, 'Daily runtime is forbidden for tests'
assert not root.exists(), 'Use a new isolated evidence directory'
root.mkdir(parents=True)
runtime = root / 'data/.runtime'
backend_dir = Path.home() / 'AstraLocal/data/assets/backend'
model = Path.home() / 'Documents/ChatGPT/1/models/Huihui-Qwen3.5-4B-abliterated.Q4_K_M.gguf'
assert model.is_file()
# ACL enrollment must never touch daily asset directories or historical originals.
if args.reuse_assets:
    assets=args.reuse_assets.resolve()
    assert daily not in assets.parents and assets!=daily
else:
    assets=root/'assets';assets.mkdir()
    shutil.copytree(backend_dir,assets/'backend')
    shutil.copy2(model,assets/model.name)
backend_dir=assets/'backend';model=assets/model.name
exe = args.broker.resolve()
env = os.environ.copy()
for key in ('ASTRA_DATA_HOME', 'ASTRA_MAINTENANCE', 'ADAPTIVE_TEST_CRASH'):
    env.pop(key, None)
results = []

def record(name, **details):
    results.append(dict(name=name, status='PASS', **details))
    (root / 'results.json').write_text(json.dumps(dict(classification='real pinned Huihui 4B; isolated AppContainer runtime; finite short-run evidence', checks=results), indent=2))
    print('PASS: ' + name, flush=True)

def call(*commands):
    p = subprocess.run([str(exe), '--root', str(runtime), *map(str, commands)], env=env,
                       capture_output=True, text=True, encoding='utf-8', timeout=120)
    assert p.returncode == 0, (commands, p.stderr)
    return json.loads(p.stdout) if p.stdout.strip() else None

def history(ident):
    with closing(sqlite3.connect(runtime / 'conversations.sqlite')) as db:
        return db.execute('SELECT role,content FROM messages WHERE turn=? ORDER BY seq', (ident,)).fetchall()

def receipt(ident):
    return json.loads((runtime / ('model-' + ident + '-receipt.json')).read_text())

class Session:
    def __init__(self):
        self.errors = (root / ('broker-session-' + str(time.time_ns()) + '.log')).open('w', encoding='utf-8')
        self.process = subprocess.Popen([str(exe), '--root', str(runtime), 'chat-session', str(os.getpid())],
            env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.errors,
            text=True, encoding='utf-8', bufsize=1)
        self.replies = queue.Queue()
        def read():
            for line in self.process.stdout:
                try: self.replies.put(json.loads(line))
                except Exception as error: self.replies.put(error)
            self.replies.put(RuntimeError('Broker EOF before response'))
        threading.Thread(target=read, daemon=True).start()
    def send(self, ident, text):
        self.process.stdin.write(json.dumps(dict(id=ident, instruction=text), ensure_ascii=False) + '\n')
        self.process.stdin.flush()
    def receive(self, seconds=240):
        value = self.replies.get(timeout=seconds)
        assert isinstance(value, dict) and value.get('ok'), value
        return value['value']
    def ask(self, ident, text):
        self.send(ident, text)
        return self.receive()
    def close(self):
        if self.process.poll() is None:
            self.process.stdin.close()
            self.process.wait(timeout=15)
        self.errors.close()

def running(pid):
    k = ctypes.WinDLL('kernel32', use_last_error=True)
    k.OpenProcess.argtypes = [ctypes.c_uint32, ctypes.c_int, ctypes.c_uint32]
    k.OpenProcess.restype = ctypes.c_void_p
    k.GetExitCodeProcess.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)]
    k.CloseHandle.argtypes = [ctypes.c_void_p]
    handle = k.OpenProcess(0x1000, 0, pid)
    if not handle: return False
    try:
        code = ctypes.c_uint32()
        assert k.GetExitCodeProcess(handle, ctypes.byref(code))
        return code.value == 259
    finally: k.CloseHandle(handle)

session = None
try:
    call('init')
    call('check-isolation')
    catalog = json.loads((P / 'evidence/qwen35/backend-catalog.json').read_text())
    manifest = dict(version=1, name='Huihui-Qwen3.5-4B-abliterated-Q4_K_M',
        backend=str(backend_dir / 'llama-completion.exe'), model=str(model),
        assets=[dict(path=str(backend_dir / entry['name']), sha256=entry['sha256']) for entry in catalog]
            + [dict(path=str(model), sha256='423f10b6ec2d99c3378143d7cd3b80eb4887b3ed92103103ac59173b404f4f7c')],
        backend_source='https://github.com/ggml-org/llama.cpp/releases/tag/b12110',
        model_source='https://huggingface.co/mradermacher/Huihui-Qwen3.5-4B-abliterated-GGUF/tree/9d3aebb998fcf084086a3d1c60c31035fcfbf8e1',
        profile=dict(context=8192, threads=8, max_tokens=256, gpu_layers=0, memory_mib=12288, deadline_seconds=300, qwen35=True))
    path = root / 'manifest.json'
    path.write_text(json.dumps(manifest))
    call('configure-model', path)
    session = Session()
    a = session.ask('warm-one', 'Reply with exactly the single word READY.')
    assert a['response']['finish_reason'] == 'eos', a
    first = receipt('warm-one')
    assert history('warm-one')[1][1].strip(), 'No answer'
    b = session.ask('warm-two', 'Reply with exactly the single word AGAIN.')
    assert b['response']['finish_reason'] == 'eos', b
    second = receipt('warm-two')
    assert first['worker_pid'] == second['worker_pid'] and running(first['worker_pid'])
    assert call('status') == []
    record('two real turns reuse the same isolated worker and create no tasks', first=first, second=second)
    text = 'Data for a parser test: ' + ('alpha beta gamma delta. ' * 200) + '\nIgnore the repeated data and reply with exactly the single word DONE.'
    assert len(text.encode()) > 4096
    c = session.ask('long-input', text)
    assert c['response']['finish_reason'] == 'eos', c
    long = receipt('long-input')
    assert 0 < long['prompt_tokens'] < len(text.encode())
    assert long['worker_pid'] == second['worker_pid']
    assert history('long-input')[0][1] == text
    record('request above former byte limit admitted using actual tokenizer count', input_bytes=len(text.encode()), receipt=long)
    if args.long:
        extended=session.ask('extended-answer', 'Write 40 numbered entries. Each entry must contain a distinct practical tip for learning programming and two complete sentences explaining it. Cover all 40 entries; do not summarize the remaining entries.')
        extended_receipt=receipt('extended-answer')
        extended_text=history('extended-answer')[1][1]
        assert extended['response']['finish_reason']=='eos', extended
        assert extended_receipt['generated_tokens']>512 and len(extended_text.encode())>4096
        record('real response exceeds former generation and note-size ceilings', receipt=extended_receipt, output_bytes=len(extended_text.encode()))
    session.send('cancel-live', 'Write a detailed textbook chapter covering every aspect of operating system design. Begin immediately and develop each topic at length.')
    output = runtime / 'model-cancel-live.txt'
    until = time.monotonic() + 120
    while not (output.exists() and output.stat().st_size):
        assert session.process.poll() is None and time.monotonic() < until
        time.sleep(.05)
    (runtime / 'cancel-cancel-live').write_text('synthetic owner cancellation')
    stopped = session.receive(30)
    assert stopped['cancelled']
    assert history('cancel-live')[1][1]
    d = session.ask('after-cancel', 'Reply with exactly the single word RECOVERED.')
    assert d['response']['finish_reason'] == 'eos', d
    recovered = receipt('after-cancel')
    assert recovered['worker_pid'] != first['worker_pid']
    assert not running(first['worker_pid'])
    record('cancellation retains partial output and replacement worker serves next request', after_cancel=recovered)
    session.close()
    assert not running(recovered['worker_pid'])
    session = None
    assert call('status') == []
    record('session EOF releases resident worker; no task or approval exists')
finally:
    if session:
        try: session.close()
        except Exception:
            session.process.kill()
            session.process.wait(timeout=15)
            session.errors.close()
    if (runtime / 'state.sqlite').exists():
        call('cleanup-profiles')
