//! Exact llama.cpp b12110 C ABI, isolated in adaptive-worker only.
//! Header: https://github.com/ggml-org/llama.cpp/blob/b12110/include/llama.h
//! The broker pins and holds DLLs and weights before this code is entered.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{ffi::{c_char,c_void,CString},io::{BufRead,Write},os::windows::ffi::OsStrExt,path::Path,ptr::null_mut,time::Instant};
type Ptr = *mut c_void;
#[link(name="kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name:*const u16,file:Ptr,flags:u32)->Ptr;
    fn GetProcAddress(module:Ptr,name:*const u8)->Ptr;
    fn FreeLibrary(module:Ptr)->i32;
    fn SetDefaultDllDirectories(flags:u32)->i32;
    fn AddDllDirectory(path:*const u16)->Ptr;
    fn RemoveDllDirectory(cookie:Ptr)->i32;
}
#[repr(C)]
struct ModelParams {
    devices:Ptr,tensor_buft_overrides:Ptr,n_gpu_layers:i32,split_mode:i32,load_mode:i32,lazy_mode:i32,main_gpu:i32,
    tensor_split:Ptr,progress_callback:Ptr,progress_callback_user_data:Ptr,kv_overrides:Ptr,
    vocab_only:bool,check_tensors:bool,use_extra_bufts:bool,no_host:bool,no_alloc:bool,load_mtp:bool,
}
#[repr(C)]
struct ContextParams {
    n_ctx:u32,n_batch:u32,n_ubatch:u32,n_seq_max:u32,n_rs_seq:u32,n_outputs_max:u32,n_outputs_max_per_seq:u32,
    n_threads:i32,n_threads_batch:i32,ctx_type:i32,rope_scaling_type:i32,pooling_type:i32,attention_type:i32,flash_attn_type:i32,
    rope_freq_base:f32,rope_freq_scale:f32,yarn_ext_factor:f32,yarn_attn_factor:f32,yarn_beta_fast:f32,yarn_beta_slow:f32,
    yarn_orig_ctx:u32,defrag_thold:f32,cb_eval:Ptr,cb_eval_user_data:Ptr,type_k:i32,type_v:i32,moe_cache_size:usize,
    abort_callback:Ptr,abort_callback_data:Ptr,embeddings:bool,offload_kqv:bool,no_perf:bool,op_offload:bool,swa_full:bool,kv_unified:bool,
    samplers:Ptr,n_samplers:usize,ctx_other:Ptr,
}
#[repr(C)]
struct Batch {n_tokens:i32,token:*mut i32,embd:*mut f32,pos:*mut i32,n_seq_id:*mut i32,seq_id:*mut *mut i32,logits:*mut i8}
struct Library(Ptr);
impl Drop for Library {fn drop(&mut self){unsafe{FreeLibrary(self.0);}}}
impl Library {
    fn open(path:&Path)->Result<Self>{
        let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
        // DLL directory and System32 only, never current directory or PATH.
        let p=unsafe{LoadLibraryExW(wide.as_ptr(),null_mut(),0x100|0x400|0x800)};
        ensure!(!p.is_null(),"Load pinned DLL {}: {}",path.display(),std::io::Error::last_os_error());Ok(Self(p))
    }
    unsafe fn symbol<T:Copy>(&self,name:&[u8])->Result<T>{
        let p=unsafe{GetProcAddress(self.0,name.as_ptr())};
        ensure!(!p.is_null(),"Missing pinned backend API {}",String::from_utf8_lossy(name));
        ensure!(std::mem::size_of::<T>()==std::mem::size_of::<Ptr>(),"Invalid function pointer ABI");
        Ok(unsafe{std::mem::transmute_copy(&p)})
    }
}
struct SearchDirectory(Ptr);
impl Drop for SearchDirectory {fn drop(&mut self){unsafe{RemoveDllDirectory(self.0);}}}
struct Api {
    model_defaults:unsafe extern "C" fn()->ModelParams,
    context_defaults:unsafe extern "C" fn()->ContextParams,
    backend_init:unsafe extern "C" fn(),
    backend_free:unsafe extern "C" fn(),
    model_load:unsafe extern "C" fn(*const c_char,ModelParams)->Ptr,
    model_free:unsafe extern "C" fn(Ptr),
    context_new:unsafe extern "C" fn(Ptr,ContextParams)->Ptr,
    context_free:unsafe extern "C" fn(Ptr),
    vocab:unsafe extern "C" fn(Ptr)->Ptr,
    tokenize:unsafe extern "C" fn(Ptr,*const c_char,i32,*mut i32,i32,bool,bool)->i32,
    piece:unsafe extern "C" fn(Ptr,i32,*mut c_char,i32,i32,bool)->i32,
    eog:unsafe extern "C" fn(Ptr,i32)->bool,
    vocab_size:unsafe extern "C" fn(Ptr)->i32,
    logits:unsafe extern "C" fn(Ptr,i32)->*mut f32,
    decode:unsafe extern "C" fn(Ptr,Batch)->i32,
    get_memory:unsafe extern "C" fn(Ptr)->Ptr,
    clear:unsafe extern "C" fn(Ptr,bool),
    seq_pos_max:unsafe extern "C" fn(Ptr,i32)->i32,
    n_ctx:unsafe extern "C" fn(Ptr)->u32,
    native_ctx:unsafe extern "C" fn(Ptr)->i32,
}
impl Api {
    unsafe fn new(l:&Library)->Result<Self>{unsafe{Ok(Self{
        model_defaults:l.symbol(b"llama_model_default_params\0")?,context_defaults:l.symbol(b"llama_context_default_params\0")?,
        backend_init:l.symbol(b"llama_backend_init\0")?,backend_free:l.symbol(b"llama_backend_free\0")?,
        model_load:l.symbol(b"llama_model_load_from_file\0")?,model_free:l.symbol(b"llama_model_free\0")?,
        context_new:l.symbol(b"llama_init_from_model\0")?,context_free:l.symbol(b"llama_free\0")?,vocab:l.symbol(b"llama_model_get_vocab\0")?,
        tokenize:l.symbol(b"llama_tokenize\0")?,piece:l.symbol(b"llama_token_to_piece\0")?,eog:l.symbol(b"llama_vocab_is_eog\0")?,
        vocab_size:l.symbol(b"llama_vocab_n_tokens\0")?,logits:l.symbol(b"llama_get_logits_ith\0")?,decode:l.symbol(b"llama_decode\0")?,
        get_memory:l.symbol(b"llama_get_memory\0")?,clear:l.symbol(b"llama_memory_clear\0")?,n_ctx:l.symbol(b"llama_n_ctx\0")?,
        native_ctx:l.symbol(b"llama_model_n_ctx_train\0")?,seq_pos_max:l.symbol(b"llama_memory_seq_pos_max\0")?,
    })}}
}
// A hybrid recurrent state describes the entire decoded sequence. A matching
// prefix shorter than that state is not enough: ordinary KV tail removal cannot
// reconstruct the recurrent state at the earlier position. Keep only one live
// sequence and reset both memories whenever that whole sequence is not retained.
// b12110: src/llama-memory-hybrid.cpp and src/llama-memory-recurrent.cpp.
#[derive(Default)]
struct PrefixCache {scope:String,tokens:Vec<i32>,complete:bool}
#[derive(Debug,PartialEq)]
struct CacheDecision {status:&'static str,reused:usize}
impl PrefixCache {
    fn decide(&self,scope:&str,tokens:&[i32],position:i32)->CacheDecision {
        let status=if self.scope.is_empty() {"cold"}
            else if self.scope!=scope {"reset_scope"}
            else if !self.complete || self.tokens.is_empty() {"reset_incomplete"}
            else if !tokens.starts_with(&self.tokens) {"reset_prefix"}
            // Reevaluate identical prompts rather than relying on retained logits.
            else if tokens.len()==self.tokens.len() {"reset_identical"}
            else if self.tokens.len().checked_sub(1).and_then(|v|i32::try_from(v).ok())!=Some(position) {"reset_position"}
            else {"append"};
        CacheDecision{status,reused:if status=="append" {self.tokens.len()} else {0}}
    }
}
struct Model<'a>{api:&'a Api,model:Ptr,context:Ptr,cache:PrefixCache}
impl Drop for Model<'_>{fn drop(&mut self){unsafe{if !self.context.is_null(){(self.api.context_free)(self.context);}if !self.model.is_null(){(self.api.model_free)(self.model);}(self.api.backend_free)();}}}
fn emit(value:Value)->Result<()>{let mut out=std::io::stdout().lock();serde_json::to_writer(&mut out,&value)?;out.write_all(b"\n")?;out.flush()?;Ok(())}
impl Model<'_>{
    fn tokenize(&self,text:&str)->Result<Vec<i32>>{
        let len:i32=text.len().try_into().context("Prompt exceeds tokenizer ABI")?;
        let vocab=unsafe{(self.api.vocab)(self.model)};
        let required=unsafe{(self.api.tokenize)(vocab,text.as_ptr().cast(),len,null_mut(),0,true,true)};
        ensure!(required!=i32::MIN,"Tokenizer size overflow");
        let count=required.unsigned_abs() as usize;
        let mut tokens=vec![0;count];
        let got=unsafe{(self.api.tokenize)(vocab,text.as_ptr().cast(),len,tokens.as_mut_ptr(),count.try_into()?,true,true)};
        ensure!(got>=0 && got as usize<=count,"Tokenizer failed");tokens.truncate(got as usize);Ok(tokens)
    }
    fn decode(&self,tokens:&mut [i32])->Result<()>{
        let batch=Batch{n_tokens:tokens.len().try_into()?,token:tokens.as_mut_ptr(),embd:null_mut(),pos:null_mut(),n_seq_id:null_mut(),seq_id:null_mut(),logits:null_mut()};
        let code=unsafe{(self.api.decode)(self.context,batch)};
        ensure!(code==0,"Backend decode failed ({code})");Ok(())
    }
    fn decode_record(&mut self,tokens:&mut [i32])->Result<()> {
        // The public API can leave processed ubatches behind on fatal failure or
        // abort. Never record a failed batch or continue using that worker.
        self.decode(tokens)?;
        self.cache.tokens.extend_from_slice(tokens);
        Ok(())
    }
    fn generate(&mut self,prompt:&str,scope:&str,batch:usize)->Result<()> {
        ensure!(!scope.is_empty(),"Cache scope is required");
        let started=Instant::now();
        let mut tokens=self.tokenize(prompt)?;
        let tokenize_ms=started.elapsed().as_secs_f64()*1000.0;
        let prompt_tokens=tokens.len();let context=unsafe{(self.api.n_ctx)(self.context)} as usize;
        ensure!(prompt_tokens>0 && prompt_tokens<context,"Prompt has {prompt_tokens} tokens; context is {context}");
        let memory=unsafe{(self.api.get_memory)(self.context)};
        ensure!(!memory.is_null(),"Model has no persistent memory");
        let position=unsafe{(self.api.seq_pos_max)(memory,0)};
        let decision=self.cache.decide(scope,&tokens,position);
        // Invalidate before any mutating work; only a successful EOS enables reuse.
        self.cache.complete=false;
        if decision.reused==0 {
            unsafe{(self.api.clear)(memory,true);}
            self.cache.tokens.clear();
            self.cache.scope=scope.to_owned();
        }
        let evaluated_prompt_tokens=prompt_tokens-decision.reused;
        emit(json!({"type":"cache","status":decision.status,"reused_tokens":decision.reused,"evaluated_tokens":evaluated_prompt_tokens}))?;
        let prefill_started=Instant::now();
        let mut processed=decision.reused;
        for chunk in tokens[decision.reused..].chunks_mut(batch) {
            self.decode_record(chunk)?;processed+=chunk.len();
            emit(json!({"type":"progress","phase":"prefill","processed":processed,"total":prompt_tokens}))?;
        }
        let prefill_ms=prefill_started.elapsed().as_secs_f64()*1000.0;
        let generation_started=Instant::now();
        let vocab=unsafe{(self.api.vocab)(self.model)};let vocab_len=unsafe{(self.api.vocab_size)(vocab)};
        ensure!(vocab_len>0,"Invalid vocabulary");let mut generated=0usize;let mut reason="context_full";
        while prompt_tokens+generated<context {
            let logits=unsafe{(self.api.logits)(self.context,-1)};ensure!(!logits.is_null(),"Missing generation logits");
            let scores=unsafe{std::slice::from_raw_parts(logits,vocab_len as usize)};
            let token=scores.iter().enumerate().filter(|(_,v)|v.is_finite()).max_by(|a,b|a.1.total_cmp(b.1)).context("Non-finite logits")?.0 as i32;
            if unsafe{(self.api.eog)(vocab,token)}{reason="eos";break;}
            let mut bytes=vec![0u8;256];
            let mut n=unsafe{(self.api.piece)(vocab,token,bytes.as_mut_ptr().cast(),bytes.len() as i32,0,false)};
            if n<0 {ensure!(n!=i32::MIN,"Token piece overflow");bytes.resize((-n) as usize,0);n=unsafe{(self.api.piece)(vocab,token,bytes.as_mut_ptr().cast(),bytes.len().try_into()?,0,false)};}
            ensure!(n>=0 && n as usize<=bytes.len(),"Token decoding failed");bytes.truncate(n as usize);
            generated+=1;emit(json!({"type":"piece","bytes":bytes}))?;
            // At context_full the final sampled token was emitted, but not
            // decoded. Such an incomplete state must never become reusable.
            if prompt_tokens+generated<context {self.decode_record(&mut [token])?;}
        }
        let generation_ms=generation_started.elapsed().as_secs_f64()*1000.0;
        if reason=="eos" {
            ensure!(self.cache.tokens.len()==prompt_tokens+generated,"Decoded token accounting mismatch");
            ensure!(unsafe{(self.api.seq_pos_max)(memory,0)}==i32::try_from(self.cache.tokens.len()-1)?,"Backend sequence position mismatch");
            self.cache.complete=true;
        }
        emit(json!({"type":"done","reason":reason,"prompt_tokens":prompt_tokens,"generated_tokens":generated,
            "cache_status":decision.status,"prefix_tokens":decision.reused,"evaluated_prompt_tokens":evaluated_prompt_tokens,
            "prefill_ms":prefill_ms,"generation_ms":generation_ms,"tokenize_ms":tokenize_ms,"total_ms":started.elapsed().as_secs_f64()*1000.0}))
    }
}
/// Called only after adaptive-worker's AppContainer check.
/// args: absolute backend directory, absolute model path, allocated context, CPU threads.
pub fn run(args:&[String])->Result<()>{
    ensure!(args.len()==4,"Worker needs backend directory, model, context and threads");
    let directory=Path::new(&args[0]);let path=Path::new(&args[1]);
    ensure!(directory.is_absolute()&&path.is_absolute(),"Worker assets must be absolute");
    let context:u32=args[2].parse()?;let threads:i32=args[3].parse()?;ensure!(context>0&&threads>0,"Invalid worker sizing");
    let wide:Vec<u16>=directory.as_os_str().encode_wide().chain(Some(0)).collect();
    ensure!(unsafe{SetDefaultDllDirectories(0x400|0x800)}!=0,"Cannot restrict DLL search");
    let cookie=unsafe{AddDllDirectory(wide.as_ptr())};ensure!(!cookie.is_null(),"Cannot enroll DLL directory");let _directory=SearchDirectory(cookie);
    let ggml=Library::open(&directory.join("ggml.dll"))?;
    // Match upstream CPU scoring, but inspect only the broker-pinned catalog.
    // load_all_from_path scans arbitrary directory entries and also honors
    // GGML_BACKEND_PATH; neither is part of this worker's enrolled asset set.
    let catalog:Value=serde_json::from_str(include_str!("../evidence/qwen35/backend-catalog.json"))?;
    let mut best:Option<(i32,String,Library)>=None;
    for entry in catalog.as_array().context("Pinned backend catalog")? {
        let name=entry["name"].as_str().context("Pinned backend name")?;
        if !name.starts_with("ggml-cpu-") || !name.ends_with(".dll") {continue;}
        ensure!(Path::new(name).file_name()==Some(std::ffi::OsStr::new(name)),"Invalid pinned CPU filename");
        let candidate=Library::open(&directory.join(name))?;
        let score:unsafe extern "C" fn()->i32=unsafe{candidate.symbol(b"ggml_backend_score\0")?};
        let score=unsafe{score()};
        if score>best.as_ref().map_or(0,|v|v.0) {best=Some((score,name.to_owned(),candidate));}
    }
    let (_,cpu_backend,_cpu_library)=best.context("No pinned CPU backend supports this processor")?;
    let load:unsafe extern "C" fn(*const c_char)->Ptr=unsafe{ggml.symbol(b"ggml_backend_load\0")?};
    let backend_path=CString::new(directory.join(&cpu_backend).to_str().context("CPU backend path is not UTF-8")?)?;
    ensure!(!unsafe{load(backend_path.as_ptr())}.is_null(),"Cannot register pinned CPU backend");
    let library=Library::open(&directory.join("llama.dll"))?;let api=unsafe{Api::new(&library)?};
    unsafe{(api.backend_init)();}
    let model_path=CString::new(args[1].as_str())?;let mut mp=unsafe{(api.model_defaults)()};mp.n_gpu_layers=0;mp.load_mtp=false;
    let model_ptr=unsafe{(api.model_load)(model_path.as_ptr(),mp)};
    ensure!(!model_ptr.is_null(),"Pinned model could not be loaded");
    let mut model=Model{api:&api,model:model_ptr,context:null_mut(),cache:PrefixCache::default()};
    let native=unsafe{(api.native_ctx)(model_ptr)};
    ensure!(native>0 && context<=native as u32,"Allocated context exceeds native model support");
    let mut cp=unsafe{(api.context_defaults)()};cp.n_ctx=context;cp.n_seq_max=1;cp.n_threads=threads;cp.n_threads_batch=threads;
    cp.n_batch=cp.n_batch.min(context).max(1);cp.n_ubatch=cp.n_ubatch.min(cp.n_batch).max(1);cp.offload_kqv=false;cp.op_offload=false;
    let batch=cp.n_batch as usize;model.context=unsafe{(api.context_new)(model.model,cp)};ensure!(!model.context.is_null(),"Model context allocation failed");
    emit(json!({"type":"ready","worker_pid":std::process::id(),"context":unsafe{(api.n_ctx)(model.context)},"native_context":native,"sampler":"greedy","state_reuse":"exact_append","cpu_backend":cpu_backend}))?;
    let input=std::io::stdin();let mut input=input.lock();let mut line=String::new();
    // An IPC allocation guard, not a generation allowance. Scales with the chosen
    // context; the broker also limits frames independently before sending them.
    let frame_limit=(context as usize).saturating_mul(64).max(65536);
    loop {
        line.clear();let mut bytes=Vec::new();
        let read=std::io::Read::take(&mut input,(frame_limit as u64)+1).read_until(b'\n',&mut bytes)?;
        if read==0 {break;}
        ensure!(read<=frame_limit && bytes.last()==Some(&b'\n'),"IPC request exceeds allocated context transport budget");
        line=String::from_utf8(bytes)?;let request:Value=serde_json::from_str(&line)?;
        match request["op"].as_str(){
            Some("tokenize")=>{let text=request["text"].as_str().context("Tokenization text missing")?;emit(json!({"type":"tokens","count":model.tokenize(text)?.len()}))?;}
            Some("generate")=>model.generate(request["prompt"].as_str().context("Prompt missing")?,request["cache_scope"].as_str().context("Cache scope missing")?,batch)?,
            Some("shutdown")=>break,
            _=>bail!("Unsupported worker request"),
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn cached(tokens:&[i32])->PrefixCache {PrefixCache{scope:"conversation-a".into(),tokens:tokens.to_vec(),complete:true}}
    #[test] fn exact_append_reuses_only_the_entire_live_sequence(){
        let cache=cached(&[1,2,3]);
        assert_eq!(cache.decide("conversation-a",&[1,2,3,4,5],2),CacheDecision{status:"append",reused:3});
        for prompt in [&[1,2,9,4][..],&[1,2][..],&[9,2,3,4][..]] {
            assert_eq!(cache.decide("conversation-a",prompt,2),CacheDecision{status:"reset_prefix",reused:0});
        }
        assert_eq!(cache.decide("conversation-a",&[1,2,3],2),CacheDecision{status:"reset_identical",reused:0});
    }
    #[test] fn cache_cannot_cross_scope_or_reuse_incomplete_or_mismatched_state(){
        let mut cache=cached(&[1,2,3]);
        assert_eq!(cache.decide("conversation-b",&[1,2,3,4],2),CacheDecision{status:"reset_scope",reused:0});
        for position in [-1,0,1,3] {
            assert_eq!(cache.decide("conversation-a",&[1,2,3,4],position),CacheDecision{status:"reset_position",reused:0});
        }
        cache.complete=false;
        assert_eq!(cache.decide("conversation-a",&[1,2,3,4],2),CacheDecision{status:"reset_incomplete",reused:0});
        cache.complete=true;cache.tokens.clear();
        assert_eq!(cache.decide("conversation-a",&[1],-1),CacheDecision{status:"reset_incomplete",reused:0});
        assert_eq!(PrefixCache::default().decide("conversation-a",&[1],-1),CacheDecision{status:"cold",reused:0});
    }
    #[test] fn pinned_windows_x64_abi(){
        assert_eq!(std::mem::size_of::<ModelParams>(),80);
        assert_eq!(std::mem::offset_of!(ModelParams,tensor_split),40);
        assert_eq!(std::mem::size_of::<ContextParams>(),168);
        assert_eq!(std::mem::offset_of!(ContextParams,cb_eval),88);
        assert_eq!(std::mem::offset_of!(ContextParams,samplers),144);
        assert_eq!(std::mem::size_of::<Batch>(),56);
    }
}
