"""Authorized physical test using one interactive SSH login; never store its password."""
import base64,hashlib,json,os,pathlib,queue,sqlite3,subprocess,threading,time,urllib.request
from pi_certificate_timing import certificate_window,wait_for_validity
P=pathlib.Path(__file__).resolve().parents[1]
EXE=P/'.checkpoints/tls-candidate/runtime/adaptive-runtime.exe'
ROOT=P/'.checkpoints'/('pi-https-live-'+str(time.time_ns()))
REPORT=P/'evidence/physical-pi-https.json'
if REPORT.exists():
    previous=REPORT.read_bytes()
    archive=REPORT.with_name('physical-pi-https-'+hashlib.sha256(previous).hexdigest()+'.json')
    if not archive.exists():archive.write_bytes(previous)
EXPECTED='1a1b6c942d9daaea4ac747b809539f815440e00a08bac49343b8d9b22054884c'
report={'status':'PARTIAL','classification':'physical Pi HTTPS through staged Astra broker',
        'root':str(ROOT),'checks':[],'owner_authorized':True,'active_installation_changed':False}
ssh=None;responses=queue.Queue();serial=0;token=None;registered=[];remote_started=False
def save():REPORT.write_text(json.dumps(report,indent=2)+'\n')
def rpc(command,**params):
    ssh.stdin.write(json.dumps(dict(command=command,**params))+'\n');ssh.stdin.flush()
    line=responses.get(timeout=180 if command=='init' else 35)
    if not line:raise RuntimeError('SSH session ended before response')
    data=json.loads(line)
    if not data['ok']:raise RuntimeError(data['error'])
    return data['result']
def read_responses():
    for line in ssh.stdout:responses.put(line)
    responses.put('')
def cli(*args,expected=0,secret=None):
    proc=subprocess.run([str(EXE),'--root',str(ROOT),*args],input=secret,
                        capture_output=True,text=True,encoding='utf-8',timeout=65)
    if proc.returncode!=expected:raise RuntimeError(f'{args[0]} unexpected exit {proc.returncode}: {proc.stderr}')
    return json.loads(proc.stdout) if proc.stdout else proc.stderr
def proposal(action,body,approve=True):
    global serial
    serial+=1;id='physical-https-'+str(serial)
    cli('tool-propose',id,action,json.dumps(body))
    if approve:cli('approve',id)
    return id
def run(label,action,body,approve=True,expected=0):
    id=proposal(action,body,approve)
    result=cli('run',id,expected=expected);task=cli('status',id)
    report['checks'].append({'label':label,'task':task,'error':result if isinstance(result,str) else ''})
    save();return task
def logs():return rpc('logs')['logs']
def starts(rows):return [r for r in rows if r['event']=='request_start']
def call(label,path='/state',method='GET',body='',approve=True,expected=0,endpoint='pi-https-test'):
    return run(label,'endpoint_call',{'endpoint':endpoint,'path':path,'method':method,'body':body},approve,expected)
def state(task):return json.loads(json.loads(task['receipt'])['result']['text'])
def health():
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open('http://192.168.1.105:8765/health.json',timeout=10) as response:
        return response.read(32768)
def register(id,ca=None):
    body={'id':id,'kind':'lan_device','base_url':'https://192.168.1.105:8766','authenticated':True,
          'operations':[{'method':'GET','path':'/state'},{'method':'PUT','path':'/state'},{'method':'GET','path':'/slow-health'}]}
    if ca:body['ca_sha256']=ca
    run('register '+id,'endpoint_register',body);registered.append(id)
try:
    assert hashlib.sha256(EXE.read_bytes()).hexdigest()==EXPECTED,'staged broker identity changed'
    report['broker_sha256']=EXPECTED
    baseline=None
    try:
        baseline=health();report['health_8765_before_sha256']=hashlib.sha256(baseline).hexdigest()
    except Exception as error:report['health_8765_preexisting_unavailable']=str(error)
    cli('init');report['isolation']=cli('check-isolation');save()
    # SSH reads its password from the terminal, not from this JSON stdin pipe.
    encoded=base64.b64encode((P/'tests/pi_https_remote_session.py').read_bytes()).decode()
    remote="python3 -u -c 'import base64;exec(base64.b64decode(\""+encoded+"\"))'"
    ssh=subprocess.Popen(['ssh','-4','-T','-o','StrictHostKeyChecking=yes','-o','ConnectTimeout=10',
                          '-o','NumberOfPasswordPrompts=1','codiejanderson@192.168.1.105',remote],
                         stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding='utf-8',bufsize=1)
    threading.Thread(target=read_responses,daemon=True).start()
    setup=rpc('init',client='192.168.1.68',service=base64.b64encode((P/'tests/pi_https_acceptance_service.py').read_bytes()).decode())
    remote_started=True;token=setup.pop('token');der=base64.b64decode(setup.pop('ca_der'))
    assert hashlib.sha256(der).hexdigest()==setup['ca_sha256']
    ca_file=ROOT/'pi-ca.der';ca_file.write_bytes(der)
    report['remote_setup']=setup;save();print('Pi HTTPS service started; public CA identity verified.',flush=True)
    leaf_file=ROOT/'pi-server.pem';leaf_file.write_text(setup['server_pem'])
    print('Waiting at most 120 seconds for CA and leaf validity on Windows; TLS checks remain enabled.',flush=True)
    report['certificate_timing']=wait_for_validity([certificate_window(ca_file,der=True),certificate_window(leaf_file)])
    save()
    register('pi-no-ca');cli('credential-set','pi-no-ca',secret=token)
    before=len(starts(logs()));untrusted=call('untrusted private CA rejected',expected=1,endpoint='pi-no-ca')
    assert 'unknownissuer' in report['checks'][-1]['error'].lower().replace(' ',''),'TLS failure did not establish unknown issuer rejection'
    assert len(starts(logs()))==before
    report['untrusted_tls_server_handshakes']=len([x for x in logs() if x['event']=='tls_handshake_failed'])
    register('pi-https-test',setup['ca_sha256'])
    before=len(starts(logs()));call('missing bearer credential denied',expected=1)
    cli('credential-set','pi-https-test',secret='invalid-test-token')
    call('missing endpoint CA denied before network',expected=1)
    assert len(starts(logs()))==before
    cli('endpoint-ca-enroll','pi-https-test',str(ca_file))
    call('wrong bearer token denied by Pi',expected=1)
    assert starts(logs())[-1]['authenticated'] is False
    cli('credential-set','pi-https-test',secret=token)
    initial=state(call('authenticated physical state read'))
    assert initial['value']==0 and initial['revision']==0 and 'Raspberry Pi 5' in initial['model']
    nonce=initial['run_nonce'];body=json.dumps({'run_nonce':nonce,'expected_revision':0,'value':1})
    before=len(starts(logs()))
    call('unapproved write denied',method='PUT',body=body,approve=False,expected=1)
    call('unlisted method denied',method='DELETE',expected=1)
    call('unlisted path denied',path='/forbidden',expected=1)
    call('origin escape denied',path='http://127.0.0.1:8766/state',expected=1)
    assert len(starts(logs()))==before
    report['permission_denials_absent_from_server_log']=True
    written=call('approved reversible write',method='PUT',body=body)
    observed=state(call('independent approved readback after write'))
    assert observed['run_nonce']==nonce and observed['value']==1 and observed['revision']==1
    before=len(starts(logs()));cli('run',written['proposal']['id']);assert len(starts(logs()))==before
    call('stale revision write rejected by Pi',method='PUT',body=json.dumps({'run_nonce':nonce,'expected_revision':0,'value':0}),expected=1)
    observed=state(call('state unchanged after stale revision'))
    assert observed['value']==1 and observed['revision']==1
    restored=state(call('approved conditional cleanup to zero',method='PUT',body=json.dumps({'run_nonce':nonce,'expected_revision':1,'value':0})))
    assert restored['value']==0 and restored['revision']==2
    assert state(call('verify restored zero'))['value']==0
    report['reversible_state']='VERIFIED 0/0 -> 1/1 -> 0/2 with readback and stale-write rejection'
    writes=[x for x in logs() if x['event']=='request_start' and x['method']=='PUT']
    assert len(writes)==3,'unexpected write retry or dispatch'
    report['no_automatic_write_retries']=True
    probe=rpc('probe_source')
    assert probe['denied'] and any(x['event']=='connection_denied' and x['peer']=='192.168.1.105' for x in probe['logs'])
    report['other_source_restriction']='VERIFIED Pi-local source refused before TLS; Windows source accepted'
    print('Authenticated read/write, permissions, revisions and zero restoration passed.',flush=True)
    task_id=proposal('endpoint_call',{'endpoint':'pi-https-test','path':'/slow-health'})
    worker=subprocess.Popen([str(EXE),'--root',str(ROOT),'run',task_id],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    deadline=time.monotonic()+7
    while not any(x['event']=='request_start' and x['path']=='/slow-health' for x in logs()):
        if time.monotonic()>deadline:raise TimeoutError('Pi did not log slow request start')
        time.sleep(.1)
    assert cli('status',task_id)['state']=='started'
    begin=time.monotonic();cli('cancel-task',task_id);stdout,stderr=worker.communicate(timeout=8)
    elapsed=time.monotonic()-begin;cancelled=cli('status',task_id)
    assert elapsed<3 and cancelled['state']=='outcome_unknown' and json.loads(cancelled['receipt'])['cancelled']
    report['cancellation']={'status':'VERIFIED','seconds':elapsed,'server_start_observed':True,'task':cancelled}
    time.sleep(10.5)
    slow=[x for x in starts(logs()) if x['path']=='/slow-health'];assert len(slow)==1
    after=state(call('state readable after active cancellation'));assert after['value']==0 and after['revision']==2
    report['pre_outage_logs']=rpc('stop')['logs']
    if baseline is not None:assert health()==baseline
    call('service outage fails safely',expected=1)
    rpc('start');recovered=state(call('fresh read after service restart'))
    assert recovered['run_nonce']!=nonce and recovered['value']==0 and recovered['revision']==0
    report['recovery']={'status':'VERIFIED','new_state':recovered,'old_writes_not_replayed':True}
    print('Active cancellation and physical service stop/restart recovery passed.',flush=True)
    for endpoint in list(registered):
        before=len(starts(logs()));run('revoke '+endpoint,'endpoint_revoke',{'endpoint':endpoint})
        call('revoked access denied '+endpoint,expected=1,endpoint=endpoint)
        assert len(starts(logs()))==before
        registered.remove(endpoint)
    before=cli('status');cli('recover');assert cli('status')==before
    report['durable_tasks']=before;report['events']=cli('events')
    db=sqlite3.connect(f'file:{ROOT.as_posix()}/state.sqlite?mode=ro',uri=True)
    assert db.execute('PRAGMA quick_check').fetchone()[0]=='ok'
    assert db.execute('SELECT count(*) FROM credentials').fetchone()[0]==0
    assert db.execute('SELECT count(*) FROM endpoint_cas').fetchone()[0]==0
    assert db.execute('SELECT count(*) FROM endpoints WHERE active=1').fetchone()[0]==0
    db.close();report['revocation_and_durability']='VERIFIED; inactive endpoint audit rows retained'
    report['status']='VERIFIED_PHYSICAL_HTTPS_SCOPE'
except BaseException as error:
    report['failure']=str(error)
    print('Acceptance incomplete:',str(error),flush=True)
finally:
    for endpoint in registered:
        try:run('finally revoke '+endpoint,'endpoint_revoke',{'endpoint':endpoint})
        except Exception as error:report.setdefault('cleanup_errors',[]).append(str(error))
    if ssh and ssh.poll() is None:
        try:
            report['remote_cleanup']=rpc('cleanup')
            assert report['remote_cleanup']['removed']
            if remote_started:
                final=[x for x in report['remote_cleanup']['logs'] if x['event']=='shutdown_reset']
                assert final and final[-1]['value']==0
        except Exception as error:report.setdefault('cleanup_errors',[]).append(str(error))
        finally:
            try:ssh.stdin.close()
            except (OSError,BrokenPipeError):pass
            try:ssh.wait(timeout=25)
            except subprocess.TimeoutExpired:report.setdefault('cleanup_errors',[]).append('SSH shutdown not confirmed')
    elif remote_started:report.setdefault('cleanup_errors',[]).append('SSH exited; remote cleanup must be independently verified')
    try:
        after=health();report['health_8765_after_sha256']=hashlib.sha256(after).hexdigest()
        if baseline is not None:
            assert after==baseline
            report['health_8765_preserved']=True
        else:report['health_8765_preserved']='Not modified by this test; no successful baseline to compare'
    except Exception as error:
        if baseline is not None:report.setdefault('cleanup_errors',[]).append(str(error))
        else:report['health_8765_still_unavailable']=str(error)
    if report.get('cleanup_errors'):report['status']='PARTIAL'
    token=None;save()
print('Evidence:',REPORT,flush=True)
print('Result:',report['status'],flush=True)
if report['status']!='VERIFIED_PHYSICAL_HTTPS_SCOPE':raise SystemExit(1)
