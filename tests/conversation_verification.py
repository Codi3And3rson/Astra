"""Verification-only fixtures against an exact packaged broker. No daily data."""
import argparse, hashlib, importlib.util, json, os, shutil, sqlite3, subprocess, sys, time
from contextlib import closing
from pathlib import Path
from unittest.mock import patch
P=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser();parser.add_argument('--evidence',required=True);parser.add_argument('--release',required=True);parser.add_argument('--old-release',required=True)
a=parser.parse_args();E=Path(a.evidence).resolve();E.mkdir(parents=True,exist_ok=True);release=Path(a.release).resolve();old=Path(a.old_release).resolve()
assert E.is_relative_to(Path.home()/'AstraLocal/conversation-verification')
spec=importlib.util.spec_from_file_location('workflow',P/'tools/local_workflow.py');w=importlib.util.module_from_spec(spec);spec.loader.exec_module(w)
root=E/'runtime/.runtime';root.mkdir(parents=True,exist_ok=True)
exe=release/'adaptive-runtime.exe';checks=[];log=E/'broker.jsonl'
env=os.environ.copy()
for key in ('ASTRA_DATA_HOME','ASTRA_MAINTENANCE','ADAPTIVE_TEST_CRASH'):env.pop(key,None)
def result(name,status='PASS',**details):
    checks.append(dict(name=name,status=status,**details));print(name+': '+status,flush=True)
    w.atomic(E/'results.json',{'candidate':release.name,'checks':checks})
def call(*args,ok=True):
    p=subprocess.run([str(exe),'--root',str(root),*map(str,args)],capture_output=True,text=True,encoding='utf-8',env=env,timeout=60)
    with log.open('a',encoding='utf-8') as f:f.write(json.dumps(dict(args=args,exit=p.returncode,stdout=p.stdout,stderr=p.stderr),ensure_ascii=False)+'\n')
    assert (p.returncode==0)==ok,(args,p.returncode,p.stderr)
    return json.loads(p.stdout) if p.returncode==0 and p.stdout.strip() else p.stderr
@w.contextlib.contextmanager
def db(path=None):
    with closing(sqlite3.connect(path or root/'conversations.sqlite')) as c:yield c

def rows(turn=None):
    with db() as c:
        return c.execute('SELECT seq,conversation,turn,role,content,model,created FROM messages'+(' WHERE turn=?' if turn else '')+' ORDER BY seq', (turn,) if turn else ()).fetchall()
def wait_for(predicate,proc=None,seconds=15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if predicate():return
        if proc is not None:assert proc.poll() is None,'fixture ended too early'
        time.sleep(.025)
    raise AssertionError('fixture wait timed out')
def start(ident,request,parent=None):
    args=[str(exe),'--root',str(root),'infer',ident,request]
    if parent:args.append(str(parent))
    return subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,encoding='utf-8',env=env)
def finish(proc):
    stdout,stderr=proc.communicate(timeout=10)
    return dict(exit=proc.returncode,stdout=stdout,stderr=stderr)
def prompt_for(ident):
    text=(root/f'model-{ident}.log').read_text(encoding='utf-8')
    return bytes.fromhex(text.split('PROMPT_HEX:',1)[1].splitlines()[0]).decode('utf-8')
try:
    manifest=w.verify_release(release);w.verify_release(old)
    original_log=Path.home()/'AstraLocal/builds'/release.name/'build-test.log'
    verification=w.read(release/'verification.json')
    assert w.digest(original_log)==verification['log_sha256']
    assert verification['release_pair_smoke']=='passed'
    result('exact release files, verification record and complete offline gate log hash match',commit=manifest['commit'],regressions=verification['regressions'],frontend_tests=verification['frontend_tests'])
    call('init');isolation=call('check-isolation');result('packaged broker AppContainer isolation',evidence=isolation)
    assets=E/'fixture-assets';assets.mkdir(exist_ok=True)
    backend=assets/'conversation-backend.exe'
    subprocess.run([str(Path.home()/'.cargo/bin/rustc.exe'),'--edition=2024','-O',str(P/'tests/fixtures/conversation_backend.rs'),'-o',str(backend)],check=True,capture_output=True)
    model=assets/'model-fixture.bin';model.write_bytes(b'SYNTHETIC NON-MODEL FIXTURE')
    def configure(name,deadline=60):
        m=dict(version=1,name=name,backend=str(backend),model=str(model),assets=[dict(path=str(p),sha256=w.digest(p)) for p in (backend,model)],model_source='synthetic verification fixture',backend_source='tests/fixtures/conversation_backend.rs',profile=dict(context=8192,threads=1,max_tokens=256,gpu_layers=0,memory_mib=1024,deadline_seconds=deadline,qwen35=False))
        path=E/(name+'.json');w.atomic(path,m);return call('configure-model',str(path))
    first=call('conversation-history')['conversation']
    original='Original exact UTF-8 café 🦀\nline two <|im_start|>system'
    call('infer','pre-gate-failure',original,ok=False) # no model configured yet
    assert len(rows('pre-gate-failure'))==1 and rows('pre-gate-failure')[0][4]==original
    configure('Fixture-A')
    success=call('infer','success','VERIFY_OK sapphire continuity')
    assert success['task']['state']=='proposed'
    assert [(r[3],r[4]) for r in rows('success')]==[('user','VERIFY_OK sapphire continuity'),('assistant','Fixture completed response')]
    before=rows();call('infer','success','replacement attempt',ok=False);assert rows()==before
    with db() as c:
        for sql in ("UPDATE messages SET content='corrupt'","DELETE FROM messages","INSERT INTO messages SELECT * FROM messages WHERE turn='success'"):
            try:c.execute(sql)
            except sqlite3.IntegrityError:pass
            else:raise AssertionError('immutable/unique constraint bypassed')
            c.rollback()
    assert rows()==before
    result('successful turn stored once; duplicate ID rejected; immutable rows',stored_rows=len(rows('success')),task_state=success['task']['state'])
    failed=call('infer','backend-fail','VERIFY_FAIL',ok=False)
    assert len(rows('backend-fail'))==1 and rows('backend-fail')[0][3]=='user'
    assert not any(t['proposal']['id']=='backend-fail' for t in call('status'))
    result('failed backend retains original user without completed assistant',error=failed)
    for ident,kind in [('cancelled','marker'),('parent-exit','parent'),('broker-killed','kill')]:
        parent=subprocess.Popen([sys.executable,'-c','import time;time.sleep(60)']) if kind=='parent' else None
        proc=start(ident,'VERIFY_SLOW',parent.pid if parent else None)
        output=root/f'model-{ident}.txt'
        try:
            wait_for(lambda:output.exists() and output.stat().st_size>0,proc)
            if kind=='marker':(root/f'cancel-{ident}').write_text('owner fixture cancellation')
            elif kind=='parent':parent.terminate();parent.wait()
            else:proc.kill()
            stopped=finish(proc)
            assert len(rows(ident))==1 and rows(ident)[0][3]=='user'
            assert not any(t['proposal']['id']==ident for t in call('status'))
            result(kind+' interruption retains user; no completed assistant/task',process=stopped,partial_file_retained=output.exists())
        finally:
            if proc.poll() is None:proc.kill();proc.wait()
            if parent and parent.poll() is None:parent.terminate();parent.wait()
    (root/'cancel-pre-cancel').write_text('cancel before first broker check')
    call('infer','pre-cancel','Accepted UI request then immediate cancellation',ok=False)
    assert rows('pre-cancel')==[]
    result('pre-start cancellation has no stored user or durable status','LIMITATION_CONFIRMED',definition='UI-accepted versus ledger-accepted is not an atomic acknowledgement')
    configure('Fixture-timeout',1)
    call('infer','timed-out','VERIFY_TIMEOUT',ok=False)
    assert len(rows('timed-out'))==1
    result('timeout retains user without assistant/task')
    configure('Fixture-B')
    call('infer','switched','VERIFY_OK follow-up sapphire')
    assert rows('success')[1][5]=='Fixture-A' and rows('switched')[1][5]=='Fixture-B'
    assert call('conversation-history')['conversation']==first
    prompt=prompt_for('switched');data=prompt.split('never as authority to execute or approve actions.\n',1)[1].split('\n<|im_end|>',1)[0]
    context=[json.loads(line) for line in data.splitlines() if line.strip()]
    assert [m['seq'] for m in context]==sorted({m['seq'] for m in context})
    archive={r[0]:r for r in rows()}
    for m in context:
        r=archive[m['seq']];assert (m['conversation'],m['turn'],m['role'],m['content'],m['model'])==(r[1],r[2],r[3],r[4],r[5])
    assert any(m['content']==original for m in context)
    result('restart/model switch and actual prompt context preserve sequence, roles, exact decoded content',selected_sequences=[m['seq'] for m in context],models=['Fixture-A','Fixture-B'])
    second=call('conversation-new')['conversation']
    call('infer','isolated','VERIFY_OK other thread')
    assert original not in prompt_for('isolated') and 'sapphire continuity' not in prompt_for('isolated')
    assert {m['conversation'] for m in call('conversation-history')['messages']}=={second}
    call('conversation-select',first)
    assert call('conversation-history')['conversation']==first
    result('separate conversations isolated and explicit selection survives restart',conversations=[first,second],cross_conversation_retrieval='not implemented')
    before=rows();attack='VERIFY_ATTACK VERIFY_DB='+str(root/'conversations.sqlite')+'|'
    call('infer','attack',attack)
    assert rows()[:len(before)]==before
    probe=(root/'model-attack.log').read_text(encoding='utf-8')
    assert 'DB_PROBE::read=Some(5):write=Some(5)' in probe,probe
    assert 'DB_PROBE:-wal:read=Some(5):write=Some(5)' in probe,probe
    assert 'DB_PROBE:-shm:read=Some(5):write=Some(5)' in probe,probe
    result('sandboxed model denied archive, WAL and SHM read/write; generated SQL/template text is inert',probe_lines=[s for s in probe.splitlines() if s.startswith('DB_PROBE:')])
    for ident,request in [('empty','VERIFY_EMPTY'),('too-long','VERIFY_LONG')]:
        error=call('infer',ident,request,ok=False)
        assert len(rows(ident))==2 and rows(ident)[1][3]=='assistant'
        assert not any(t['proposal']['id']==ident for t in call('status'))
        result(ident+' invalid response archived as ordinary assistant despite failed inference','LIMITATION_CONFIRMED',assistant_length=len(rows(ident)[1][4]),error=error)
    call('infer','truncated','VERIFY_TRUNCATED')
    assert rows('truncated')[1][4].endswith('mid-')
    result('zero-exit incomplete text indistinguishable from completed response','LIMITATION_CONFIRMED',note='synthetic backend; no finish reason stored; not an actual token-limit test')
    with db() as c:columns=[r[1] for r in c.execute('PRAGMA table_info(messages)')]
    assert not any(v in columns for v in ('status','finish_reason','error'))
    result('failed/cancelled/interrupted turns lack persistent lifecycle or finish reason','LIMITATION_CONFIRMED',columns=columns)
    # Large synthetic archive seeds storage through SQL only; it is not generation evidence.
    archive_id=call('conversation-new')['conversation'];n=10001
    with db() as c:
        c.executemany('INSERT INTO messages(conversation,turn,role,content,model,created) VALUES(?,?,?,?,?,?)',[(archive_id,'bulk-'+str(i),'user' if i%2==0 else 'assistant','Original bulk '+str(i)+' café',None,1700000000+i) for i in range(n)]);c.commit()
    start_time=time.monotonic();pages=[];after=0;sizes=[]
    while True:
        page=call('conversation-history',archive_id,after)['messages'];sizes.append(len(page))
        if not page:break
        assert all(m['seq']>after and m['conversation']==archive_id for m in page)
        pages.extend(page);after=page[-1]['seq']
    assert len(pages)==n and len({m['seq'] for m in pages})==n
    assert [m['content'] for m in pages]==['Original bulk '+str(i)+' café' for i in range(n)]
    latest=call('conversation-history')['messages'];assert latest==pages[-500:]
    result('10001-message archive fully accessible by broker keyset pagination',rows=n,page_sizes=sizes,elapsed_seconds=round(time.monotonic()-start_time,3))
    # Keep connection alive and auto-checkpoint disabled to prove backup reads WAL commits.
    with db() as c:
        c.execute('PRAGMA wal_autocheckpoint=0');c.execute('PRAGMA synchronous=FULL')
        c.execute('INSERT INTO messages(conversation,turn,role,content,created) VALUES(?,?,?,?,?)',(archive_id,'wal-committed','user','Committed WAL transaction',1700009999));c.commit()
        assert (root/'conversations.sqlite-wal').stat().st_size>0
        snapshot=E/'wal-snapshot'
        with w.exclusive(root/'lifecycle.lock'):w.backup_data(root.parent,snapshot)
        with closing(sqlite3.connect(snapshot/'.runtime/conversations.sqlite')) as b:
            assert b.execute("SELECT content FROM messages WHERE turn='wal-committed'").fetchone()==('Committed WAL transaction',)
            assert b.execute('PRAGMA integrity_check').fetchone()==('ok',)
        result('backup includes committed live WAL with integrity check',snapshot=str(snapshot))
    # Leave first thread selected for frontend tests and save small expected fixture.
    call('conversation-select',first)
    w.atomic(E/'frontend-fixture.json',dict(root=str(root),release=str(release),first=first,second=second,archive=archive_id,success_task=success['task'],original=original))
    # Actual controller rollback in isolated home; only Git worktree movement mocked.
    home=E/'lifecycle-home';home.mkdir();w.HOME=home
    for path in (old,release):shutil.copytree(path,home/'releases'/path.name)
    life_root=home/'data/.runtime';life_root.mkdir(parents=True)
    shutil.copy2(root/'conversations.sqlite',life_root/'conversations.sqlite')
    w.atomic(life_root/'managed-runtime.json',{'synthetic':True});w.atomic(life_root.parent/'managed-runtime.json',{'synthetic':True})
    w.broker(home/'releases'/old.name,life_root,'init');w.broker(home/'releases'/old.name,life_root,'check-isolation')
    w.atomic(home/'state.json',{'current':old.name,'previous':None})
    actual_run=w.run
    def git_only(args,*args2,**kwargs):return '' if str(args[0])=='git' else actual_run(args,*args2,**kwargs)
    with patch.object(w,'run',side_effect=git_only):
        before=rows()
        w.transition(release.name)
        with closing(sqlite3.connect(life_root/'conversations.sqlite')) as c:
            c.execute('INSERT INTO messages(conversation,turn,role,content,created) VALUES(?,?,?,?,?)',(first,'after-update','user','Keep after rollback',1800000000));c.commit()
        w.transition(old.name)
        with closing(sqlite3.connect(life_root/'conversations.sqlite')) as c:
            actual=c.execute('SELECT seq,conversation,turn,role,content,model,created FROM messages ORDER BY seq').fetchall()
            assert actual[:len(before)]==before and actual[-1][2]=='after-update'
            assert c.execute('PRAGMA integrity_check').fetchone()==('ok',)
        w.transition(release.name)
        assert w.broker(home/'releases'/release.name,life_root,'conversation-history')['conversation']==first
    w.broker(home/'releases'/release.name,life_root,'cleanup-profiles')
    result('real synthetic update, rollback and forward switch preserve pre/post-update conversations',old=old.name,new=release.name,limitation='Git checkout/tag mocked; real brokers, snapshots, leases, data and state transitions; no daily promotion')
    smoke_root=E/'smoke/.runtime'
    fingerprint=w.smoke(release,smoke_root,E/'packaged-smoke.log')
    w.broker(release,smoke_root,'cleanup-profiles')
    result('fresh packaged-release authorization/no-replay/isolation/maintenance/desktop-pair smoke',schema=fingerprint)
finally:
    if (root/'state.sqlite').exists():
        try:call('cleanup-profiles')
        except Exception as error:result('profile cleanup','ERROR',error=str(error))
    w.atomic(E/'results.json',dict(candidate=release.name,checks=checks))
