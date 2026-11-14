"""Offline boundary regression, using only synthetic data and no model assets."""
import hashlib,json,struct,subprocess,time,zlib
from pathlib import Path
P=Path(__file__).resolve().parents[1]
ROOT=P/'.checkpoints'/('images-'+str(time.time_ns()))
EXE=P/'target/debug/adaptive-runtime.exe'
def call(*args,ok=True):
    p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=40)
    if ok:
        assert p.returncode==0,(args,p.stderr)
        return json.loads(p.stdout) if p.stdout else None
    assert p.returncode!=0,(args,p.stdout)
    return p.stderr
def image(op,ok=True,**kw):return call('images',json.dumps(dict(operation=op,**kw)),ok=ok)
def png():
    def chunk(t,b):return struct.pack('>I',len(b))+t+b+struct.pack('>I',zlib.crc32(t+b))
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',2,2,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(b'\0'+b'\xff\0\0'*2+b'\0'+b'\0\xff\0'*2))+chunk(b'IEND',b'')
try:
    call('init');call('check-isolation');before=call('events');assert image('list')['ready'] is False
    assert image('check-output-isolation')['passed']
    assert 'Set up' in image('generate',ok=False,id='no-model',instruction='A forest')
    assert 'not yet available' in image('generate',ok=False,id='no-alpha',instruction='Create an image with a transparent background')
    assert 'not yet available' in image('generate',ok=False,id='no-upscale',instruction='Upscale this picture')
    image('import',ok=False,inbox='../state.sqlite');image('read',ok=False,id='../state')
    inbox=ROOT/'image-inbox';inbox.mkdir();(inbox/'test').write_bytes(png())
    r=image('import',inbox='test');ident=r['id'];assert r['status']=='reference'
    assert bytes(image('read',id=ident)['bytes'])==png()
    assert image('import',inbox='test')['id']==ident
    image('delete',id=ident);assert image('list')['items'][0]['deleted']
    assert (ROOT/'images'/f'{ident}.png').read_bytes()==png()
    (ROOT/'images'/f'{ident}.png').write_bytes(b'tampered')
    assert 'integrity' in image('read',ok=False,id=ident)
    assert call('events')==before
    print('PASS: missing model fails closed, reference import/read/restart/deduplication, soft deletion preserves originals, traversal rejected, tamper rejected, AEGIS events unchanged')
finally:
    if (ROOT/'state.sqlite').exists():call('cleanup-profiles')
