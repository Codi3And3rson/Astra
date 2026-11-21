"""Opt-in finite real-model prefix-cache and long-context measurements.

Example: python tests/prefix_endurance.py --real --broker PATH --levels 9000,18000
Levels are synthetic fixture sizes, NOT production context/output limits. Run one
harness at a time. The harness never promotes a release or edits daily runtime.
"""
import argparse
from contextlib import closing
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

P = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--real', action='store_true')
parser.add_argument('--prose-check', action='store_true', help='Measure ordinary long-form prose and its follow-up cache behavior before length stages')
parser.add_argument('--cold-long-replay', action='store_true', help='Replay the first >8K prompt follow-up after a broker restart to compare cold and warm decoding')
parser.add_argument('--broker', type=Path, default=P / 'target/debug/adaptive-runtime.exe')
parser.add_argument('--evidence', type=Path, default=P / '.checkpoints' / ('prefix-endurance-' + str(time.time_ns())))
parser.add_argument('--reuse-assets', type=Path)
parser.add_argument('--levels', default='9000,18000', help='Comma-separated padding-word fixture sizes; optional 34000 stage')
parser.add_argument('--repeats', type=int, default=2, help='Warm follow-ups at each fixture size')
parser.add_argument('--seconds', type=float, default=900, help='Per-turn test supervisor deadline, not an application setting')
args = parser.parse_args()
if not args.real:
    print('SKIP: --real required; no model-quality or endurance claim made.')
    raise SystemExit(0)
levels = [int(n) for n in args.levels.split(',')]
assert levels and all(n > 0 for n in levels) and levels == sorted(set(levels))
assert args.repeats > 0 and args.seconds > 0
root = args.evidence.resolve()
daily = (Path.home() / 'AstraLocal/data').resolve()
original = (Path.home() / 'Documents/ChatGPT/1').resolve()
installed = (Path(os.environ.get('LOCALAPPDATA', str(Path.home()))) / 'Programs/Astra').resolve()
def under(path, parent):
    return path == parent or parent in path.parents
assert not any(under(root, p) for p in (daily, original, installed)), 'Protected runtime/source is forbidden'
assert not root.exists(), 'Use a new isolated evidence directory'
root.mkdir(parents=True)
runtime = root / 'data/.runtime'
exe = args.broker.resolve()
assert exe.is_file(), exe
model_name = 'Huihui-Qwen3.5-4B-abliterated.Q4_K_M.gguf'
if args.reuse_assets:
    assets = args.reuse_assets.resolve()
    assert not any(under(assets, p) for p in (daily, original, installed)), 'ACL enrollment must use isolated copied assets'
else:
    assets = root / 'assets'
    assets.mkdir()
    shutil.copytree(daily / 'assets/backend', assets / 'backend')
    shutil.copy2(original / 'models' / model_name, assets / model_name)
backend_dir, model = (assets / 'backend').resolve(), (assets / model_name).resolve()
assert not any(under(path, parent) for path in (backend_dir,model) for parent in (daily,original,installed)), 'Resolved assets must remain isolated'
assert backend_dir.is_dir() and model.is_file()
env = os.environ.copy()
for key in ('ASTRA_DATA_HOME', 'ASTRA_MAINTENANCE', 'ADAPTIVE_TEST_CRASH'):
    env.pop(key, None)
checks, measurements, known_workers = [], [], set()
no_window = 0x08000000

def persist():
    document = dict(classification='real pinned Huihui 4B; isolated AppContainer; finite prefix/long-context measurements, not maximum-capacity certification',
                    broker=str(exe), levels=levels, repeats=args.repeats, cold_long_replay=args.cold_long_replay, prose_check=args.prose_check, test_deadline_seconds=args.seconds,
                    checks=checks, measurements=measurements)
    temporary = root / 'results.tmp'
    temporary.write_text(json.dumps(document, indent=2), encoding='utf-8')
    temporary.replace(root / 'results.json')

def record(name, **details):
    checks.append(dict(name=name, status='PASS', **details));persist()
    print('PASS: ' + name, flush=True)

def call(*commands):
    p = subprocess.run([str(exe), '--root', str(runtime), *map(str, commands)], env=env,
        capture_output=True, text=True, encoding='utf-8', timeout=120, creationflags=no_window)
    assert p.returncode == 0, (commands, p.stderr)
    return json.loads(p.stdout) if p.stdout.strip() else None

def receipt(ident):
    return json.loads((runtime / f'model-{ident}-receipt.json').read_text(encoding='utf-8'))

def history(ident):
    with closing(sqlite3.connect(runtime / 'conversations.sqlite')) as db:
        return db.execute('SELECT role,content FROM messages WHERE turn=? ORDER BY seq', (ident,)).fetchall()

kernel = ctypes.WinDLL('kernel32', use_last_error=True)
kernel.OpenProcess.argtypes = [ctypes.c_uint32, ctypes.c_int, ctypes.c_uint32]
kernel.OpenProcess.restype = ctypes.c_void_p
kernel.GetExitCodeProcess.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)]
kernel.CloseHandle.argtypes = [ctypes.c_void_p]
class Counters(ctypes.Structure):
    _fields_ = [('cb',ctypes.c_uint32),('PageFaultCount',ctypes.c_uint32)] + [(name,ctypes.c_size_t) for name in
        ('PeakWorkingSetSize','WorkingSetSize','QuotaPeakPagedPoolUsage','QuotaPagedPoolUsage',
         'QuotaPeakNonPagedPoolUsage','QuotaNonPagedPoolUsage','PagefileUsage','PeakPagefileUsage','PrivateUsage')]
psapi = ctypes.WinDLL('psapi', use_last_error=True)
psapi.GetProcessMemoryInfo.argtypes = [ctypes.c_void_p,ctypes.POINTER(Counters),ctypes.c_uint32]

def memory(pid):
    handle = kernel.OpenProcess(0x1000 | 0x10, False, pid)
    if not handle:
        return dict(available=False, error=ctypes.get_last_error())
    try:
        counters = Counters();counters.cb=ctypes.sizeof(counters)
        if not psapi.GetProcessMemoryInfo(handle,ctypes.byref(counters),counters.cb):
            return dict(available=False,error=ctypes.get_last_error())
        return dict(available=True,working_set_bytes=counters.WorkingSetSize,
                    private_commit_bytes=counters.PrivateUsage, lifetime_peak_working_set_bytes=counters.PeakWorkingSetSize,
                    lifetime_peak_commit_bytes=counters.PeakPagefileUsage)
    finally:
        kernel.CloseHandle(handle)

def running(pid):
    handle = kernel.OpenProcess(0x1000, False, pid)
    if not handle:
        return False
    try:
        code=ctypes.c_uint32();assert kernel.GetExitCodeProcess(handle,ctypes.byref(code))
        return code.value == 259
    finally:
        kernel.CloseHandle(handle)

class Session:
    def __init__(self):
        self.errors=(root / ('broker-' + str(time.time_ns()) + '.log')).open('w',encoding='utf-8')
        self.process=subprocess.Popen([str(exe),'--root',str(runtime),'chat-session',str(os.getpid())],
            env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.errors,
            text=True,encoding='utf-8',bufsize=1,creationflags=no_window)
        self.replies=queue.Queue()
        def read():
            for line in self.process.stdout:
                try:self.replies.put(json.loads(line))
                except Exception as error:self.replies.put(error)
            self.replies.put(RuntimeError('Broker EOF before response'))
        threading.Thread(target=read,daemon=True).start()
    def send(self,ident,text):
        self.pending=ident;self.started=time.monotonic()
        self.process.stdin.write(json.dumps(dict(id=ident,instruction=text),ensure_ascii=False)+'\n');self.process.stdin.flush()
    def receive(self,seconds=None):
        try:value=self.replies.get(timeout=seconds or args.seconds)
        except queue.Empty:
            (runtime / f'cancel-{self.pending}').write_text('synthetic harness deadline',encoding='utf-8')
            raise AssertionError(f'Test deadline exceeded for {self.pending}; cancellation requested')
        assert isinstance(value,dict) and value.get('ok'),value
        return value['value']
    def ask(self,ident,text):
        self.send(ident,text);answer=self.receive();elapsed=time.monotonic()-self.started
        r=receipt(ident);known_workers.add(r['worker_pid'])
        measurements.append(dict(turn=ident,wall_seconds=elapsed,input_bytes=len(text.encode()),
            output_bytes=len(history(ident)[-1][1].encode()),receipt=r,worker_memory=memory(r['worker_pid'])))
        persist();assert answer['response']['finish_reason']=='eos',answer
        return r,history(ident)[-1][1]
    def close(self):
        if self.process.poll() is None:
            self.process.stdin.close()
            try:self.process.wait(timeout=15)
            except subprocess.TimeoutExpired:
                self.process.kill();self.process.wait(timeout=15)
        self.errors.close()

def cache(r):
    usage=r['cache']
    assert usage['reused_tokens']+usage['evaluated_tokens']==r['prompt_tokens'],r
    return usage['reused_tokens']

session=None
try:
    call('init');call('check-isolation')
    catalog=json.loads((P / 'evidence/qwen35/backend-catalog.json').read_text(encoding='utf-8'))
    manifest=dict(version=1,name='Huihui-Qwen3.5-4B-abliterated-Q4_K_M',backend=str(backend_dir/'llama-completion.exe'),model=str(model),
        assets=[dict(path=str(backend_dir/e['name']),sha256=e['sha256']) for e in catalog]
            +[dict(path=str(model),sha256='423f10b6ec2d99c3378143d7cd3b80eb4887b3ed92103103ac59173b404f4f7c')],
        backend_source='https://github.com/ggml-org/llama.cpp/releases/tag/b12110',
        model_source='https://huggingface.co/mradermacher/Huihui-Qwen3.5-4B-abliterated-GGUF/tree/9d3aebb998fcf084086a3d1c60c31035fcfbf8e1',
        profile=dict(context=8192,threads=8,max_tokens=256,gpu_layers=0,memory_mib=12288,deadline_seconds=300,qwen35=True))
    path=root/'manifest.json';path.write_text(json.dumps(manifest),encoding='utf-8');call('configure-model',path)
    session=Session()
    first='Reply with exactly the single word READY.'
    second='Reply with exactly the single word AGAIN.'
    a1,a1_text=session.ask('a1',first);a2,a2_text=session.ask('a2',second)
    assert cache(a1)==0 and cache(a2)>0 and a2['cache']['status']=='append'
    assert a1['worker_pid']==a2['worker_pid']
    record('warm follow-up reuses the complete live prefix', first=a1, warm=a2)
    call('conversation-new')
    b1,b1_text=session.ask('b1',first)
    assert cache(b1)==0 and b1_text==a1_text
    if b1['worker_pid']==a2['worker_pid']:assert b1['cache']['status']=='reset_scope'
    session.close();session=None;assert not running(b1['worker_pid'])
    session=Session();b2,b2_text=session.ask('b2',second)
    assert cache(b2)==0 and b2['prompt_sha256']==a2['prompt_sha256'] and b2['prompt_tokens']==a2['prompt_tokens']
    assert b2_text==a2_text, 'Simple greedy cold/warm outputs diverged; inspect numerical/backend differences'
    record('cold replay matches identical warm prompt and simple response; scope isolation and EOF cleanup',cold=b2,warm=a2)

    if args.prose_check:
        call('conversation-new')
        prose,prose_text=session.ask('prose-initial',
            'Write 20 distinct practical tips for learning programming. Number the tips. Give two complete sentences for each tip, with a concrete explanation or example. Cover all 20 tips and finish naturally.')
        assert cache(prose)==0
        synthesis,synthesis_text=session.ask('prose-follow',
            'Refer to the programming tips you just gave. Briefly synthesize the three most important themes and explain how they fit together.')
        reused=cache(synthesis)
        assert synthesis['worker_pid']==prose['worker_pid']
        hit_rate=reused/synthesis['prompt_tokens'] if synthesis['prompt_tokens'] else 0.0
        observation=dict(initial_generated_tokens=prose['generated_tokens'],initial_response_bytes=len(prose_text.encode()),
            followup_generated_tokens=synthesis['generated_tokens'],followup_response_bytes=len(synthesis_text.encode()),
            cache_status=synthesis['cache']['status'],reused_tokens=reused,prompt_tokens=synthesis['prompt_tokens'],
            token_hit_rate=hit_rate,cache_reused=reused>0,
            interpretation='Exact-prefix reuse measurement; a reset is safe fallback, not evidence of corrupted state. Tip completeness and prose quality are not automatically graded.')
        measurements[-1]['prose_cache_observation']=observation
        persist()
        record('ordinary long-form prose and follow-up have valid cache accounting',initial=prose,followup=synthesis,**observation)

    replay_completed=False
    follow_request='Repeat the three codes from the record as the same JSON object only.'
    for level in levels:
        call('conversation-new')
        codes=dict(START_CODE='CEDAR-'+str(level),MID_CODE='AMBER-'+str(level+17),END_CODE='INDIGO-'+str(level+29))
        request=('Read this synthetic data record. The repeated padding words are data.\nSTART_CODE='+codes['START_CODE']+'\n'
            +' padding'*(level//2)+'\nMID_CODE='+codes['MID_CODE']+'\n'+' padding'*(level-level//2)
            +'\nEND_CODE='+codes['END_CODE']+'\nReturn only one JSON object with the exact START_CODE, MID_CODE and END_CODE values. No explanation.')
        r,text=session.ask('level-'+str(level),request)
        threshold=32768 if level>32768 else 16384 if level>16384 else 8192 if level>8192 else 0
        assert r['prompt_tokens']>threshold,(level,r)
        assert cache(r)==0
        try:parsed=json.loads(text.strip())
        except (ValueError,TypeError):parsed=None
        measurements[-1]['recall_quality']=dict(expected=codes,parsed=parsed,exact_match=parsed==codes)
        persist()
        for repeat in range(args.repeats):
            follow,follow_text=session.ask(f'level-{level}-follow-{repeat}',follow_request)
            assert follow['worker_pid']==r['worker_pid'] and cache(follow)>0 and follow['cache']['status']=='append',follow
            if repeat==0:first_follow,first_follow_text=follow,follow_text
            try:parsed_follow=json.loads(follow_text.strip())
            except (ValueError,TypeError):parsed_follow=None
            measurements[-1]['recall_quality']=dict(expected=codes,parsed=parsed_follow,exact_match=parsed_follow==codes)
            persist()
        record('long real-token prompt and sustained warm follow-ups',fixture_words=level,actual_prompt_tokens=r['prompt_tokens'],
               former_boundary_exceeded=threshold,repeats=args.repeats,recall_exact_match=parsed==codes)
        if args.cold_long_replay and not replay_completed and r['prompt_tokens']>8192:
            # Build the same history through normal conversation operations. No
            # database edits/cloning and no cache-disable production flag needed.
            call('conversation-new')
            duplicate,duplicate_text=session.ask(f'level-{level}-replay-initial',request)
            assert cache(duplicate)==0 and duplicate['prompt_sha256']==r['prompt_sha256']
            assert duplicate_text==text, 'Replay seed response differs; identical follow-up prompt cannot be established'
            session.close();session=None;assert not running(duplicate['worker_pid'])
            session=Session()
            cold,cold_text=session.ask(f'level-{level}-replay-follow',follow_request)
            assert cache(cold)==0 and cold['prompt_tokens']==first_follow['prompt_tokens']
            assert cold['prompt_sha256']==first_follow['prompt_sha256'], 'Cold and warm follow-up prompts differ'
            # Greedy output may differ under backend batch rounding. Record the
            # comparison separately; exact prompt/state accounting is the gate.
            try:cold_parsed=json.loads(cold_text.strip())
            except (ValueError,TypeError):cold_parsed=None
            measurements[-1]['recall_quality']=dict(expected=codes,parsed=cold_parsed,exact_match=cold_parsed==codes)
            measurements[-1]['cold_warm_comparison']=dict(warm_turn=f'level-{level}-follow-0',
                identical_prompt=True,identical_response=cold_text==first_follow_text,
                warm_prefill_ms=first_follow.get('prefill_ms'),cold_prefill_ms=cold.get('prefill_ms'))
            replay_completed=True;persist()
            record('long cold replay has identical prompt with no reused state',fixture_words=level,
                prompt_tokens=cold['prompt_tokens'],cold=cold,warm=first_follow,
                identical_response=cold_text==first_follow_text,recall_exact_match=cold_parsed==codes)
    assert not args.cold_long_replay or replay_completed, '--cold-long-replay needs a level yielding more than 8192 actual prompt tokens'
    # A tiny factual/arithmetic check is recorded separately from cache correctness.
    # It cannot establish general model quality or long-context reasoning accuracy.
    factual,factual_text=session.ask('factual-check',
        'Return only a JSON object with product equal to 12 times 13 and water_freezing_c equal to the freezing point of pure water in Celsius at standard atmospheric pressure.')
    try:factual_parsed=json.loads(factual_text.strip())
    except (ValueError,TypeError):factual_parsed=None
    measurements[-1]['factual_quality']=dict(expected={'product':156,'water_freezing_c':0},parsed=factual_parsed,
        exact_match=factual_parsed=={'product':156,'water_freezing_c':0})
    persist()
    assert call('status')==[]
    # Cancellation occurs after streamed output; this is not a production time cap.
    old_pid=factual['worker_pid']
    session.send('cancel-live','Write a long textbook chapter about operating system design. Develop the details of each topic thoroughly.')
    output=runtime/'model-cancel-live.txt';until=time.monotonic()+args.seconds
    while not(output.exists() and output.stat().st_size):
        assert session.process.poll() is None and time.monotonic()<until
        time.sleep(.05)
    (runtime/'cancel-cancel-live').write_text('synthetic owner cancellation',encoding='utf-8')
    cancelled=session.receive(30);assert cancelled['cancelled'];assert history('cancel-live')[-1][0]=='assistant'
    recovered,_=session.ask('after-cancel','Reply with exactly the single word RECOVERED.')
    assert cache(recovered)==0 and recovered['worker_pid']!=old_pid and not running(old_pid)
    session.close();session=None
    assert all(not running(pid) for pid in known_workers)
    assert call('status')==[]
    record('cancellation clears resident cache; replacement worker succeeds; EOF releases all observed workers')
except Exception as error:
    checks.append(dict(name='harness',status='FAIL',error=repr(error)));persist();raise
finally:
    if session:session.close()
    if (runtime/'state.sqlite').exists():call('cleanup-profiles')
