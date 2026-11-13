"""Private stdin/stdout RPC over the owner's authenticated SSH session, not HTTP."""
import base64,hashlib,json,os,pathlib,shutil,signal,socket,ssl,subprocess,tempfile,time

root=None;process=None;session=0;output=None
def logs():
    result=[]
    if root:
        for path in sorted(root.glob('session-*.jsonl')):
            for line in path.read_text().splitlines():
                try:result.append(json.loads(line))
                except ValueError:pass
    return result
def stop():
    global process,output
    if process and process.poll() is None:
        process.send_signal(signal.SIGTERM)
        process.wait(timeout=20)
    if output:output.close();output=None
    process=None
    return {'logs':logs()}
def start():
    global process,session,output
    if process and process.poll() is None:raise ValueError('already running')
    session+=1;output=(root/f'session-{session}.jsonl').open('w')
    process=subprocess.Popen(['python3','-u',str(root/'service.py'),'--bind','192.168.1.105',
        '--client',client,'--port','8766','--cert',str(root/'server.pem'),'--key',str(root/'server.key'),
        '--token-file',str(root/'token.txt')],cwd=root,stdout=output,stderr=output,start_new_session=True)
    for _ in range(50):
        if process.poll() is not None:raise RuntimeError('test service exited; inspect session log')
        rows=logs()
        if len([r for r in rows if r.get('event')=='service_start'])==session:
            return {'pid':process.pid,'session':session,'logs':rows}
        time.sleep(.1)
    raise TimeoutError('test service did not start')
def openssl(*args):
    p=subprocess.run(['openssl',*args],cwd=root,capture_output=True,text=True,timeout=30)
    if p.returncode:raise RuntimeError('openssl failed: '+p.stderr[-2000:])
def initialize(params):
    global root,client
    if root is not None:raise ValueError('already initialized')
    model=pathlib.Path('/proc/device-tree/model').read_text().strip('\0\n')
    if 'Raspberry Pi 5' not in model:raise ValueError('not a Raspberry Pi 5')
    client=params['client']
    if client!=os.environ.get('SSH_CONNECTION','').split()[0]:raise ValueError('SSH peer differs from approved Windows IPv4')
    with socket.socket() as probe:probe.bind(('192.168.1.105',8766))
    os.umask(0o077)
    root=pathlib.Path(tempfile.mkdtemp(prefix='astra-https-',dir='/tmp'))
    (root/'service.py').write_bytes(base64.b64decode(params['service']))
    (root/'ca.cnf').write_text('''[req]
prompt=no
distinguished_name=dn
x509_extensions=ext
[dn]
CN=Astra temporary physical acceptance CA
[ext]
basicConstraints=critical,CA:TRUE,pathlen:0
keyUsage=critical,keyCertSign,cRLSign
subjectKeyIdentifier=hash
''')
    (root/'server.cnf').write_text('''[req]
prompt=no
distinguished_name=dn
req_extensions=ext
[dn]
CN=Astra temporary Pi acceptance
[ext]
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
subjectAltName=IP:192.168.1.105
''')
    openssl('req','-x509','-newkey','rsa:3072','-nodes','-sha256','-days','2','-config','ca.cnf','-keyout','ca.key','-out','ca.pem')
    openssl('req','-new','-newkey','rsa:3072','-nodes','-sha256','-config','server.cnf','-keyout','server.key','-out','server.csr')
    openssl('x509','-req','-in','server.csr','-CA','ca.pem','-CAkey','ca.key','-CAcreateserial','-days','1','-sha256','-extfile','server.cnf','-extensions','ext','-out','server.pem')
    openssl('verify','-CAfile','ca.pem','-purpose','sslserver','-verify_ip','192.168.1.105','server.pem')
    openssl('x509','-in','ca.pem','-outform','DER','-out','ca.cer')
    token=os.urandom(32).hex();(root/'token.txt').write_text(token)
    result=start();der=(root/'ca.cer').read_bytes()
    result.update(model=model,directory=str(root),ca_der=base64.b64encode(der).decode(),
        ca_sha256=hashlib.sha256(der).hexdigest(),server_pem=(root/'server.pem').read_text(),
        token=token,service_sha256=hashlib.sha256((root/'service.py').read_bytes()).hexdigest())
    return result
def cleanup():
    global root
    if not root:return {'removed':True,'logs':[]}
    result=stop();target=root.resolve()
    if target.parent!=pathlib.Path('/tmp') or not target.name.startswith('astra-https-'):raise ValueError('cleanup path check failed')
    # Only this freshly created directory, no recursion or unrelated files.
    for file in target.iterdir():
        if not file.is_file() and not file.is_symlink():raise ValueError('unexpected cleanup subdirectory')
        file.unlink()
    target.rmdir();root=None
    result.update(removed=True,directory=str(target));return result
def probe_source():
    context=ssl.create_default_context(cafile=str(root/'ca.pem'))
    try:
        with socket.create_connection(('192.168.1.105',8766),timeout=5) as sock:
            with context.wrap_socket(sock,server_hostname='192.168.1.105'):pass
        return {'denied':False,'logs':logs()}
    except (OSError,ssl.SSLError):
        time.sleep(.1);return {'denied':True,'logs':logs()}
try:
    import sys
    for line in sys.stdin:
        try:
            msg=json.loads(line);command=msg['command']
            if command=='init':result=initialize(msg)
            elif command=='logs':result={'logs':logs()}
            elif command=='stop':result=stop()
            elif command=='start':result=start()
            elif command=='probe_source':result=probe_source()
            elif command=='cleanup':result=cleanup()
            else:raise ValueError('unsupported RPC')
            print(json.dumps({'ok':True,'result':result}),flush=True)
            if command=='cleanup':break
        except Exception as error:
            print(json.dumps({'ok':False,'error':str(error)}),flush=True)
finally:
    cleanup()  # Also stop/reset/remove this test service if SSH input closes.
