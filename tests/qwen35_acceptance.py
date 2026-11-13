"""Separate candidate runtimes; never replaces the working model."""
import json,subprocess,hashlib,time,sys
from pathlib import Path
P=Path(__file__).resolve().parents[1];exe=P/'target/release/adaptive-runtime.exe'
mode=sys.argv[1] if len(sys.argv)>1 else 'cpu'
root=P/'.checkpoints'/f'qwen35-{mode}';report=P/'evidence/qwen35'
backend=P/'vendor'/('llama-b12110' if mode=='cpu' else 'llama-b12110-vulkan')
backend=next(backend.rglob('llama-completion.exe')).parent
model=P/'models/Qwen3.5-9B-Q4_K_M.gguf'
assets=[{'path':str(p),'sha256':hashlib.file_digest(p.open('rb'),'sha256').hexdigest()} for p in [backend/'llama-completion.exe',*sorted(backend.glob('*.dll')),model]]
m={'version':1,'name':'Qwen3.5-9B-Q4_K_M','backend':str(backend/'llama-completion.exe'),'model':str(model),'assets':assets,'model_source':'https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/tree/3885219b6810b007914f3a7950a8d1b469d598a5','backend_source':'https://github.com/ggml-org/llama.cpp/releases/tag/b12110','profile':{'context':8192,'threads':8,'max_tokens':256,'gpu_layers':0 if mode=='cpu' else 12,'memory_mib':12288,'deadline_seconds':300,'qwen35':True}}
manifest=report/f'manifest-{mode}.json';manifest.write_text(json.dumps(m,indent=2))
def call(*args,timeout=330):
 p=subprocess.run([str(exe),'--root',str(root),*args],capture_output=True,text=True,encoding='utf-8',timeout=timeout)
 if p.returncode:raise RuntimeError(p.stderr)
 return json.loads(p.stdout)
for args in [('init',),('check-isolation',),('configure-model',str(manifest))]:print(args[0],call(*args),flush=True)
start=time.perf_counter();id=f'accept-{time.time_ns()}'
result=call('infer',id,'Write exactly three numbered steps for preparing and verifying a local project backup. Keep the total under 100 words.')
result['wall_seconds']=time.perf_counter()-start
(report/f'acceptance-{mode}.json').write_text(json.dumps(result,indent=2))
assert result['task']['state']=='proposed' and result['task']['approval_expires']==0
print(json.dumps(result,indent=2),flush=True)
print((root/f'model-{id}.log').read_text(encoding='utf-8')[-3500:],flush=True)
