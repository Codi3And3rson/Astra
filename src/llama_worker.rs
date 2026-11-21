//! Exact llama.cpp b12110 C ABI, isolated in adaptive-worker only.
//! Header: https://github.com/ggml-org/llama.cpp/blob/b12110/include/llama.h
//! The broker pins and holds DLLs and weights before this code is entered.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{ffi::{c_char,c_void,CString},io::{BufRead,Write},os::windows::ffi::OsStrExt,path::Path,ptr::null_mut};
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
        native_ctx:l.symbol(b"llama_model_n_ctx_train\0")?,
    })}}
}
struct Model<'a>{api:&'a Api,model:Ptr,context:Ptr}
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
    fn generate(&self,prompt:&str,batch:usize)->Result<()>{
        let mut tokens=self.tokenize(prompt)?;let prompt_tokens=tokens.len();let context=unsafe{(self.api.n_ctx)(self.context)} as usize;
        ensure!(prompt_tokens>0 && prompt_tokens<context,"Prompt has {prompt_tokens} tokens; context is {context}");
        unsafe{(self.api.clear)((self.api.get_memory)(self.context),true);}
        let mut processed=0;
        for chunk in tokens.chunks_mut(batch){self.decode(chunk)?;processed+=chunk.len();emit(json!({"type":"progress","phase":"prefill","processed":processed,"total":prompt_tokens}))?;}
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
            // The final sampled token need not be decoded if it fills the window.
            if prompt_tokens+generated<context {self.decode(&mut [token])?;}
        }
        emit(json!({"type":"done","reason":reason,"prompt_tokens":prompt_tokens,"generated_tokens":generated}))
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
    let load:unsafe extern "C" fn(*const c_char)=unsafe{ggml.symbol(b"ggml_backend_load_all_from_path\0")?};
    let backend_path=CString::new(args[0].as_str())?;unsafe{load(backend_path.as_ptr());}
    let library=Library::open(&directory.join("llama.dll"))?;let api=unsafe{Api::new(&library)?};
    unsafe{(api.backend_init)();}
    let model_path=CString::new(args[1].as_str())?;let mut mp=unsafe{(api.model_defaults)()};mp.n_gpu_layers=0;mp.load_mtp=false;
    let model_ptr=unsafe{(api.model_load)(model_path.as_ptr(),mp)};
    ensure!(!model_ptr.is_null(),"Pinned model could not be loaded");
    let mut model=Model{api:&api,model:model_ptr,context:null_mut()};
    let native=unsafe{(api.native_ctx)(model_ptr)};
    ensure!(native>0 && context<=native as u32,"Allocated context exceeds native model support");
    let mut cp=unsafe{(api.context_defaults)()};cp.n_ctx=context;cp.n_seq_max=1;cp.n_threads=threads;cp.n_threads_batch=threads;
    cp.n_batch=cp.n_batch.min(context).max(1);cp.n_ubatch=cp.n_ubatch.min(cp.n_batch).max(1);cp.offload_kqv=false;cp.op_offload=false;
    let batch=cp.n_batch as usize;model.context=unsafe{(api.context_new)(model.model,cp)};ensure!(!model.context.is_null(),"Model context allocation failed");
    emit(json!({"type":"ready","worker_pid":std::process::id(),"context":unsafe{(api.n_ctx)(model.context)},"native_context":native,"sampler":"greedy","state_reuse":"weights_only"}))?;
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
            Some("generate")=>model.generate(request["prompt"].as_str().context("Prompt missing")?,batch)?,
            Some("shutdown")=>break,
            _=>bail!("Unsupported worker request"),
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pinned_windows_x64_abi(){
        assert_eq!(std::mem::size_of::<ModelParams>(),80);
        assert_eq!(std::mem::offset_of!(ModelParams,tensor_split),40);
        assert_eq!(std::mem::size_of::<ContextParams>(),168);
        assert_eq!(std::mem::offset_of!(ContextParams,cb_eval),88);
        assert_eq!(std::mem::offset_of!(ContextParams,samplers),144);
        assert_eq!(std::mem::size_of::<Batch>(),56);
    }
}
