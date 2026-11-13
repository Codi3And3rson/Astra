"""Read-only observer for one owner-operated native cancellation test."""
import ctypes as C,json,sqlite3,time,sys
from ctypes import wintypes as W
from pathlib import Path
P=Path(__file__).resolve().parents[1];r=json.loads((P/'evidence/native-revocation-pending.json').read_text());root=Path(r['runtime']);ident=r['task_id'];desktop=int(sys.argv[1]);out=P/'evidence/native-revocation-observer2.jsonl'
class Entry(C.Structure):
 _fields_=[('size',W.DWORD),('usage',W.DWORD),('pid',W.DWORD),('heap',C.c_size_t),('module',W.DWORD),('threads',W.DWORD),('parent',W.DWORD),('priority',W.LONG),('flags',W.DWORD),('name',W.WCHAR*260)]
k=C.WinDLL('kernel32',use_last_error=True);k.CreateToolhelp32Snapshot.argtypes=[W.DWORD,W.DWORD];k.CreateToolhelp32Snapshot.restype=W.HANDLE
k.Process32FirstW.argtypes=[W.HANDLE,C.POINTER(Entry)];k.Process32NextW.argtypes=[W.HANDLE,C.POINTER(Entry)];k.CloseHandle.argtypes=[W.HANDLE]
def processes():
 h=k.CreateToolhelp32Snapshot(2,0);e=Entry();e.size=C.sizeof(e);d={};ok=k.Process32FirstW(h,C.byref(e))
 while ok:d[e.pid]={'pid':e.pid,'parent':e.parent,'name':e.name};ok=k.Process32NextW(h,C.byref(e))
 k.CloseHandle(h);return d
def log(kind,**values):
 with out.open('a',encoding='utf-8') as f:f.write(json.dumps({'kind':kind,'task':ident,'wall_time':time.time(),'monotonic':time.monotonic(),**values})+'\n')
known={int(x) for x in sys.argv[1:]};tracked={};seen_exit=set();last=None;cancel_seen=False;done=None;start=time.monotonic()
log('observer_started',desktop_pid=desktop,poll_seconds=.05)
while time.monotonic()-start<1800:
 if (P/'evidence/native-revocation-observer-stop').exists():break
 d=processes()
 for _ in range(3):
  for pid,info in d.items():
   if info['parent'] in known and info['name'].lower() in ['adaptive-runtime.exe','cmd.exe','adaptive-worker.exe']:
    known.add(pid)
    if pid not in tracked:tracked[pid]=info;log('process_observed',**info)
 for pid in tracked:
  if pid not in d and pid not in seen_exit:seen_exit.add(pid);log('process_absent',**tracked[pid])
 cancel=root/('cancel-'+ident)
 if cancel.exists() and not cancel_seen:cancel_seen=True;log('cancellation_marker_observed',mtime_ns=cancel.stat().st_mtime_ns)
 try:
  db=sqlite3.connect((root/'state.sqlite').as_uri()+'?mode=ro',uri=True,timeout=.1);row=db.execute('select state,receipt from tasks where id=?',(ident,)).fetchone();db.close()
  if row and row!=last:
   last=row;log('ledger_state',state=row[0],receipt=json.loads(row[1]) if row[1] else None)
   if row[0] in ['cancelled','timed_out','completed','failed','outcome_unknown']:done=time.monotonic()
 except sqlite3.Error:pass
 if done and time.monotonic()-done>4:break
 time.sleep(.05)
log('observer_finished',cancellation_marker_seen=cancel_seen,remaining_tracked_pids=[p for p in tracked if p in processes()])
