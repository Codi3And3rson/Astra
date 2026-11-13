"""Local TLS sockets and actual CLI enrollment tests; never a Pi/physical pass."""
import hashlib,http.server,json,os,sqlite3,ssl,subprocess,threading,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];BASE=P/'.checkpoints'/('tls-'+str(time.time_ns()));BASE.mkdir()
OPENSSL=Path('C:/Program Files/Git/usr/bin/openssl.exe');CARGO=Path.home()/'.cargo/bin/cargo.exe'
EXE=Path(os.environ.get('ASTRA_TEST_EXE',str(P/'target/debug/adaptive-runtime.exe')))
ROOT=BASE/'runtime';servers=[]
def openssl(*args):
 p=subprocess.run([str(OPENSSL),*map(str,args)],cwd=BASE,capture_output=True,text=True)
 assert p.returncode==0,(args,p.stderr)
(BASE/'req.cnf').write_text('[req]\ndistinguished_name=dn\n[dn]\n')
def key_request(name):
 openssl('req','-new','-newkey','rsa:2048','-nodes','-config','req.cnf','-subj','/CN='+name,'-keyout',name+'.key','-out',name+'.csr')
for name in ['ca','other']:
 openssl('req','-new','-x509','-newkey','rsa:2048','-nodes','-config','req.cnf','-subj','/CN='+name,'-days','2','-addext','basicConstraints=critical,CA:TRUE','-addext','keyUsage=critical,keyCertSign,cRLSign','-keyout',name+'.key','-out',name+'.pem')
(BASE/'index').write_text('');(BASE/'serial').write_text('1000\n')
(BASE/'sign.cnf').write_text('''[ca]
default_ca=sign
[sign]
database=index
serial=serial
new_certs_dir=.
certificate=ca.pem
private_key=ca.key
default_md=sha256
default_days=1
policy=policy
unique_subject=no
x509_extensions=leaf
[policy]
commonName=supplied
[leaf]
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
subjectAltName=IP:127.0.0.1
[root]
basicConstraints=critical,CA:TRUE
keyUsage=critical,keyCertSign,cRLSign
''')
for name in ['valid','wrong_san','expired','future','wrong_issuer','expired_ca','future_ca']:
 key_request(name)
 if name in ['expired','future','expired_ca','future_ca']:
  future=name.startswith('future');start='400101000000Z' if future else '200101000000Z';end='410101000000Z' if future else '210101000000Z'
  openssl('ca','-batch','-config','sign.cnf','-extensions','root' if name.endswith('_ca') else 'leaf','-startdate',start,'-enddate',end,'-in',name+'.csr','-out',name+'.pem','-notext')
 else:
  (BASE/'leaf.ext').write_text('basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=IP:'+('127.0.0.2' if name=='wrong_san' else '127.0.0.1')+'\n')
  issuer='other' if name=='wrong_issuer' else 'ca'
  openssl('x509','-req','-in',name+'.csr','-CA',issuer+'.pem','-CAkey',issuer+'.key','-CAcreateserial','-days','1','-extfile','leaf.ext','-out',name+'.pem')
for name in ['ca','other','valid','expired_ca','future_ca']:
 openssl('x509','-in',name+'.pem','-outform','DER','-out',name+'.der')
class Handler(http.server.BaseHTTPRequestHandler):
 def do_GET(self):
  self.send_response(302 if self.path=='/redirect' else 200)
  if self.path=='/redirect':self.send_header('Location','https://127.0.0.2:1/unapproved')
  self.end_headers();self.wfile.write(b'local TLS fixture')
 def log_message(self,*args):pass
fixture={name:str(BASE/(name+'.der')) for name in ['ca','expired_ca','future_ca']};fixture['leaf_der']=str(BASE/'valid.der')
try:
 for name in ['valid','wrong_san','expired','future','wrong_issuer']:
  server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler)
  context=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);context.load_cert_chain(BASE/(name+'.pem'),BASE/(name+'.key'))
  server.socket=context.wrap_socket(server.socket,server_side=True);servers.append(server)
  threading.Thread(target=server.serve_forever,daemon=True).start();fixture[name]=f'https://127.0.0.1:{server.server_port}/'
 (BASE/'fixtures.json').write_text(json.dumps(fixture));env=os.environ.copy();env['ASTRA_TLS_FIXTURES']=str(BASE/'fixtures.json')
 result=subprocess.run([str(CARGO),'test','--locked','--offline','local_tls_validation_and_client_isolation','--','--ignored','--nocapture'],cwd=P,env=env,capture_output=True,text=True,timeout=180)
 (P/'evidence/endpoint-tls-rust-tests.log').write_text(result.stdout+result.stderr)
 assert result.returncode==0,result.stdout+result.stderr
 def call(*args,expected=0,secret=None):
  p=subprocess.run([str(EXE),'--root',str(ROOT),*args],input=secret,capture_output=True,text=True,timeout=30)
  assert p.returncode==expected,(args,p.stdout,p.stderr)
  return json.loads(p.stdout) if p.stdout else p.stderr
 call('init');call('check-isolation')
 fingerprint=hashlib.sha256((BASE/'ca.der').read_bytes()).hexdigest()
 definition={'id':'pi-ca','kind':'lan_device','base_url':'https://192.168.1.105:8766','authenticated':True,'ca_sha256':fingerprint,'operations':[{'method':'GET','path':'/state'}]}
 for i,change in enumerate([{'base_url':'https://192.168.1.106:8766'},{'base_url':'https://192.168.1.105:8767'},{'base_url':'http://192.168.1.105:8766'},{'kind':'integration'},{'base_url':'https://192.168.1.105:8766/subpath'},{'ca_sha256':'bad'}]):
  call('tool-propose','invalid'+str(i),'endpoint_register',json.dumps(definition|change),expected=1)
 call('tool-propose','register','endpoint_register',json.dumps(definition))
 call('endpoint-ca-enroll','pi-ca',str(BASE/'ca.der'),expected=1) # Not registered/approved yet.
 call('approve','register');call('run','register')
 call('endpoint-ca-enroll','pi-ca',str(BASE/'other.der'),expected=1)
 (BASE/'source-copy.der').write_bytes((BASE/'ca.der').read_bytes())
 call('endpoint-ca-enroll','pi-ca',str(BASE/'source-copy.der'));call('endpoint-ca-enroll','pi-ca',str(BASE/'ca.der'))
 call('credential-set','pi-ca',secret='temporary-test-token')
 # Trust bytes persist independently of source file and cannot be replaced.
 (BASE/'source-copy.der').unlink()
 changed=definition|{'ca_sha256':hashlib.sha256((BASE/'other.der').read_bytes()).hexdigest()}
 call('tool-propose','change-ca','endpoint_register',json.dumps(changed));call('approve','change-ca')
 assert 'endpoint ID immutable' in call('run','change-ca',expected=1)
 call('endpoint-ca-enroll','pi-ca',str(BASE/'other.der'),expected=1)
 db=sqlite3.connect(ROOT/'state.sqlite');assert db.execute('SELECT der FROM endpoint_cas').fetchone()[0]==(BASE/'ca.der').read_bytes()
 # Controlled local DB corruption must fail before any Pi connection.
 db.execute('UPDATE endpoint_cas SET der=?',(b'corrupt',));db.commit()
 call('tool-propose','tampered','endpoint_call',json.dumps({'endpoint':'pi-ca','path':'/state'}));call('approve','tampered')
 assert 'enrolled CA integrity mismatch' in call('run','tampered',expected=1)
 db.execute('UPDATE endpoint_cas SET der=?',((BASE/'ca.der').read_bytes(),));db.commit();db.close()
 call('tool-propose','revoke','endpoint_revoke',json.dumps({'endpoint':'pi-ca'}));call('approve','revoke');call('run','revoke')
 call('endpoint-ca-enroll','pi-ca',str(BASE/'ca.der'),expected=1)
 db=sqlite3.connect(ROOT/'state.sqlite');assert db.execute('SELECT count(*) FROM endpoint_cas').fetchone()[0]==0;assert db.execute('SELECT count(*) FROM credentials').fetchone()[0]==0
 assert db.execute('SELECT count(*) FROM events').fetchone()[0]>0;db.close()
 report={'status':'PASS_LOCAL_ONLY','classification':'Local TLS socket tests and isolated CLI enrollment; no Pi requests, OS trust changes or physical acceptance',
 'tests':['valid chain accepted only by scoped client','wrong IP SAN rejected','expired and future leaf rejected','wrong issuer rejected','default unrelated clients reject private CA before and after custom use','redirect not followed','expired/future/non-CA enrollment cert rejected','malformed/trailing DER rejected','scope limited to exact Pi IP/port/HTTPS/kind','unregistered enrollment denied','mismatched fingerprint denied','immutable enrollment','CA tampering fails before network','revocation deletes credential and CA; history retained'],
 'root':str(ROOT),'broker_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest()}
 (P/'evidence/endpoint-tls.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report,indent=2))
finally:
 for server in servers:server.shutdown();server.server_close()
