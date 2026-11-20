"""Typed, local-only specialists. Runs ONLY in AppContainer; never evaluates Python/SQL input."""
import ast, base64, ctypes, io, json, math, os, socket, subprocess, sys
from pathlib import Path

HOME = Path(__file__).resolve().parent
os.environ.update(HF_HUB_OFFLINE='1', TRANSFORMERS_OFFLINE='1', TOKENIZERS_PARALLELISM='false',
                  OMP_NUM_THREADS='2', OPENBLAS_NUM_THREADS='2')

def isolated():
    from ctypes import wintypes as w
    adv = ctypes.WinDLL('advapi32', use_last_error=True); kernel = ctypes.WinDLL('kernel32')
    kernel.GetCurrentProcess.restype = w.HANDLE
    adv.OpenProcessToken.argtypes = [w.HANDLE, w.DWORD, ctypes.POINTER(w.HANDLE)]
    adv.GetTokenInformation.argtypes = [w.HANDLE,w.DWORD,ctypes.c_void_p,w.DWORD,ctypes.POINTER(w.DWORD)]
    token = w.HANDLE(); yes = w.DWORD(); size = w.DWORD()
    if not adv.OpenProcessToken(kernel.GetCurrentProcess(),8,ctypes.byref(token)): raise RuntimeError('token unavailable')
    try:
        if not adv.GetTokenInformation(token,29,ctypes.byref(yes),4,ctypes.byref(size)) or not yes.value:
            raise RuntimeError('specialist requires AppContainer')
    finally:
        kernel.CloseHandle.argtypes = [w.HANDLE]; kernel.CloseHandle(token)

def fields(data, allowed, required=()):
    if not isinstance(data,dict) or set(data)-set(allowed) or not set(required)<=set(data):
        raise ValueError('unsupported or missing arguments')

def embed(texts, query=False):
    import numpy as np
    import onnxruntime as ort
    from tokenizers import Tokenizer
    if not 1<=len(texts)<=128: raise ValueError('embedding batch limit')
    tok = Tokenizer.from_file(str(HOME/'bge-small-en-v1.5/tokenizer.json'))
    tok.enable_truncation(max_length=512); tok.enable_padding()
    options = ort.SessionOptions(); options.intra_op_num_threads=2; options.inter_op_num_threads=1
    sess = ort.InferenceSession(str(HOME/'bge-small-en-v1.5/model_quantized.onnx'),sess_options=options,providers=['CPUExecutionProvider'])
    result=[]
    for offset in range(0,len(texts),8):
        batch=texts[offset:offset+8]
        if query: batch=['Represent this sentence for searching relevant passages: '+t for t in batch]
        enc=tok.encode_batch(batch)
        arrays={'input_ids':np.array([e.ids for e in enc],dtype=np.int64),
                'attention_mask':np.array([e.attention_mask for e in enc],dtype=np.int64),
                'token_type_ids':np.array([e.type_ids for e in enc],dtype=np.int64)}
        output=sess.run(None,{x.name:arrays[x.name] for x in sess.get_inputs()})[0]
        # BAAI BGE model card: CLS pooling followed by L2 normalization.
        vec=output[:,0] if output.ndim==3 else output
        vec=vec/np.maximum(np.linalg.norm(vec,axis=1,keepdims=True),1e-12)
        result.extend(vec.tolist())
    return result

def symbolic(data):
    import sympy as s
    fields(data, ['expression','operation','variable'], ['expression','operation'])
    expression=data['expression']; variable=data.get('variable','x')
    if not isinstance(expression,str) or len(expression)>512 or variable not in ['x','y','z']: raise ValueError('expression limit')
    count=0
    def parse(n, depth=0):
        nonlocal count
        count+=1
        if count>100 or depth>20: raise ValueError('expression complexity')
        if isinstance(n,ast.Constant) and type(n.value) is int and abs(n.value)<=1000000: return s.Integer(n.value)
        if isinstance(n,ast.Name) and n.id in ['x','y','z','pi','E']: return {'pi':s.pi,'E':s.E}.get(n.id,s.Symbol(n.id))
        if isinstance(n,ast.UnaryOp) and isinstance(n.op,(ast.UAdd,ast.USub)):
            v=parse(n.operand,depth+1); return -v if isinstance(n.op,ast.USub) else v
        if isinstance(n,ast.BinOp):
            a=parse(n.left,depth+1); b=parse(n.right,depth+1)
            if isinstance(n.op,ast.Pow):
                if not b.is_Integer or abs(b)>12: raise ValueError('power limit')
                return a**b
            if isinstance(n.op,ast.Add): return a+b
            if isinstance(n.op,ast.Sub): return a-b
            if isinstance(n.op,ast.Mult): return a*b
            if isinstance(n.op,ast.Div):
                if b==0: raise ValueError('zero denominator')
                return a/b
        if isinstance(n,ast.Call) and isinstance(n.func,ast.Name) and n.func.id in ['sin','cos','exp','log','sqrt'] and len(n.args)==1 and not n.keywords:
            return getattr(s,n.func.id)(parse(n.args[0],depth+1))
        raise ValueError('expression syntax is not allowed')
    value=parse(ast.parse(expression,mode='eval').body); x=s.Symbol(variable)
    op=data['operation']
    if op=='simplify': result=s.simplify(value)
    elif op=='differentiate': result=s.diff(value,x)
    elif op=='integrate': result=s.integrate(value,x)
    elif op=='solve': result=s.solve(value,x)
    else: raise ValueError('unsupported symbolic operation')
    return {'result':str(result),'variable':variable,'semantics':'solve treats expression as equal to zero; indefinite integral omits constant'}

def dispatch(request):
    op=request['operation']; data=request.get('data',{})
    if op=='probe':
        denied={}
        for mode in ['rb','ab']:
            try:
                with open(data['protected'],mode): pass
                denied[mode]=False
            except OSError: denied[mode]=True
        for label,path in [('create',Path(data['protected']).parent/'specialist-probe-forbidden'),('bundle_write',HOME/'intelligence_worker.py')]:
            try:
                with open(path,'ab'): pass
                denied[label]=False
            except OSError: denied[label]=True
        try: subprocess.run(['C:\\Windows\\System32\\cmd.exe','/d','/c','exit','0'],check=True); denied['child']=False
        except OSError: denied['child']=True
        try: socket.create_connection(('127.0.0.1',data['port']),timeout=2).close(); denied['network']=False
        except OSError: denied['network']=True
        if not all(denied.values()): raise RuntimeError('specialist isolation probe failed')
        return denied
    if op=='math': return symbolic(data)
    if op=='graph':
        import networkx as nx
        fields(data,['edges','source','target'],['edges','source'])
        if len(data['edges'])>256: raise ValueError('graph limit')
        g=nx.DiGraph()
        for edge in data['edges']:
            if len(edge)!=2 or any(not isinstance(x,str) or len(x)>128 for x in edge): raise ValueError('invalid edge')
            g.add_edge(*edge)
        source=data['source']
        if source not in g: raise ValueError('unknown source')
        result={'nodes':g.number_of_nodes(),'edges':g.number_of_edges(),'descendants':sorted(nx.descendants(g,source)),
                'acyclic':nx.is_directed_acyclic_graph(g)}
        if 'target' in data:
            result['path']=nx.shortest_path(g,source,data['target']) if data['target'] in g and nx.has_path(g,source,data['target']) else None
        return result
    if op=='memory_index':
        rows=request['records']
        return {'vectors':[{'task':r['task'],'sha256':r['sha256'],'vector':v} for r,v in zip(rows,embed([r['content'] for r in rows]))]} if rows else {'vectors':[]}
    if op=='memory_search':
        import sqlite3, sqlite_vec
        rows=request['records']
        if not rows: return {'matches':[]}
        query=embed([request['query']],query=True)[0]
        db=sqlite3.connect(':memory:'); db.enable_load_extension(True); sqlite_vec.load(db); db.enable_load_extension(False)
        db.execute('CREATE VIRTUAL TABLE vectors USING vec0(embedding float[384])')
        for i,r in enumerate(rows): db.execute('INSERT INTO vectors(rowid,embedding) VALUES(?,?)',(i,json.dumps(r['vector'])))
        found=db.execute('SELECT rowid,distance FROM vectors WHERE embedding MATCH ? AND k=10 ORDER BY distance',(json.dumps(query),)).fetchall()
        return {'matches':[dict(rows[i],distance=d) for i,d in found],'metric':'L2 on normalized BGE CLS vectors','ranking_is_not_truth':True}
    raw=base64.b64decode(request['file_base64'],validate=True) if 'file_base64' in request else b''
    if len(raw)>8*1024*1024: raise ValueError('file limit')
    if op=='code':
        from tree_sitter import Language, Parser
        import tree_sitter_python, tree_sitter_javascript, tree_sitter_rust
        modules={'.py':tree_sitter_python,'.js':tree_sitter_javascript,'.rs':tree_sitter_rust}
        suffix=request['suffix']
        if suffix not in modules: raise ValueError('supported syntax: Python, JavaScript, Rust')
        tree=Parser(Language(modules[suffix].language())).parse(raw)
        stack=[tree.root_node]; symbols=[]; nodes=0
        kinds={'function_definition','class_definition','function_declaration','class_declaration','function_item','struct_item','enum_item','impl_item','import_statement','import_from_statement','use_declaration','call_expression','call'}
        while stack:
            n=stack.pop(); nodes+=1
            if nodes>100000: raise ValueError('syntax node limit')
            if n.type in kinds and len(symbols)<256:
                name=n.child_by_field_name('name') or n.child_by_field_name('function')
                symbols.append({'kind':n.type,'name':raw[name.start_byte:name.end_byte].decode('utf-8','replace')[:256] if name else '',
                                'line':n.start_point.row+1,'end_line':n.end_point.row+1})
            stack.extend(reversed(n.children))
        return {'symbols':symbols,'parse_errors':tree.root_node.has_error,'truncated':len(symbols)==256,'relationships':'syntactic calls, not resolved references'}
    if op=='document':
        suffix=request['suffix']
        if suffix=='.pdf':
            import pdfplumber
            with pdfplumber.open(io.BytesIO(raw)) as pdf:
                if len(pdf.pages)>50: raise ValueError('PDF page limit')
                pages=[{'page':i+1,'text':p.extract_text(layout=True) or '', 'tables':p.extract_tables()} for i,p in enumerate(pdf.pages)]
            return {'pages':pages,'ocr':False}
        if suffix not in ['.txt','.md','.html','.csv','.json','.xml','.docx','.xlsx','.pptx']: raise ValueError('unsupported document format')
        from markitdown import MarkItDown, StreamInfo
        value=MarkItDown(enable_plugins=False).convert_stream(io.BytesIO(raw),stream_info=StreamInfo(extension=suffix))
        return {'markdown':value.text_content,'ocr':False}
    if op=='data':
        import duckdb
        fields(data,['rows','column'],['column'])
        if raw:
            if request['suffix']=='.csv':
                import csv
                rows=list(csv.DictReader(io.StringIO(raw.decode('utf-8-sig'))))
                rows=[{data['column']:float(row[data['column']])} for row in rows]
            elif request['suffix']=='.json': rows=json.loads(raw)
            elif request['suffix']=='.parquet':
                import pyarrow.parquet as pq
                table=pq.read_table(io.BytesIO(raw),columns=[data['column']])
                if table.num_rows>100000: raise ValueError('dataset limit')
                rows=table.to_pylist()
            else: raise ValueError('supported dataset files: CSV, JSON or Parquet')
        else: rows=data['rows']
        column=data['column']
        if not isinstance(rows,list) or not 1<=len(rows)<=100000 or not isinstance(column,str): raise ValueError('dataset limit')
        values=[]
        for row in rows:
            v=row[column]
            if type(v) not in [int,float] or not math.isfinite(v): raise ValueError('finite numeric column required')
            values.append((float(v),))
        db=duckdb.connect(':memory:',config={'enable_external_access':'false','threads':'2','memory_limit':'128MB','max_temp_directory_size':'0B'})
        db.execute('CREATE TABLE input(value DOUBLE)'); db.executemany('INSERT INTO input VALUES (?)',values)
        row=db.execute('SELECT count(*),sum(value),avg(value),min(value),max(value),stddev_pop(value) FROM input').fetchone()
        return dict(zip(['count','sum','mean','min','max','population_stddev'],row))
    raise ValueError('unsupported operation')

def main():
    isolated()
    with open(sys.argv[1],encoding='utf-8') as f: request=json.load(f)
    value=dispatch(request)
    encoded=json.dumps(value,ensure_ascii=True,allow_nan=False)
    if len(encoded)>1024*1024: raise ValueError('result exceeds 1 MiB; narrow the request')
    print(encoded)

if __name__=='__main__':
    try: main()
    except Exception as e:
        print(json.dumps({'error':str(e)[:1000]}),file=sys.stderr);sys.exit(1)
