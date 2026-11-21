//! Conservative CPU admission estimates for the pinned Qwen3.5 hybrid GGUF.
//! These are resource-policy estimates, not claims of measured peak memory.
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};

#[derive(Debug, Clone, Serialize)]
pub struct ModelCost {
    pub native_context: u32,
    pub model_bytes: u64,
    pub cache_bytes_per_token: u64,
    pub recurrent_bytes: u64,
    pub workspace_bytes: u64,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Hardware {
    pub total_physical_bytes: u64,
    pub available_physical_bytes: u64,
    pub available_commit_bytes: u64,
    pub total_disk_bytes: u64,
    pub available_disk_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResourcePlan {
    pub context: u32,
    pub native_context: u32,
    /// Hard job commit protection. Mapped weights still need physical RAM accounting.
    pub memory_bytes: u64,
    pub estimated_bytes: u64,
    pub reserve_bytes: u64,
    pub disk_reserve_bytes: u64,
    pub cache_bytes_per_token: u64,
}

fn mul(a:u64,b:u64)->Result<u64>{a.checked_mul(b).context("Model resource estimate overflow")}
fn add(a:u64,b:u64)->Result<u64>{a.checked_add(b).context("Model resource estimate overflow")}

impl ModelCost {
    pub fn inspect(path:&Path)->Result<Self> {
        let file=File::open(path)?;
        let model_bytes=file.metadata()?.len();
        let mut reader=Header { file:std::io::BufReader::new(file), size:model_bytes, position:0 };
        ensure!(reader.bytes::<4>()?==*b"GGUF" && reader.u32()?==3,"Expected GGUF version 3");
        let tensors=reader.u64()?;
        let count=reader.u64()?;
        ensure!(tensors>0 && count<=model_bytes/12,"Invalid GGUF metadata count");
        let mut values=BTreeMap::new();
        let mut architecture=None;
        for _ in 0..count {
            // Metadata names are bounded parser input, independent of model context.
            let key=reader.string(4096)?;
            let kind=reader.u32()?;
            if key=="general.architecture" {
                ensure!(kind==8 && architecture.is_none(),"Invalid or duplicate GGUF architecture");
                architecture=Some(reader.string(128)?);
            } else if matches!(key.as_str(),"qwen35.context_length"|"qwen35.block_count"|
                "qwen35.full_attention_interval"|"qwen35.attention.head_count_kv"|
                "qwen35.attention.key_length"|"qwen35.attention.value_length"|
                "qwen35.ssm.state_size"|"qwen35.ssm.inner_size"|"qwen35.ssm.conv_kernel") {
                let value=match kind {4=>reader.u32()? as u64,10=>reader.u64()?,_=>bail!("Invalid GGUF dimension type")};
                ensure!(value>0 && values.insert(key,value).is_none(),"Invalid or duplicate GGUF dimension");
            } else {reader.skip_value(kind,0)?;}
        }
        ensure!(architecture.as_deref()==Some("qwen35"),"Hardware estimator requires the Qwen3.5 hybrid architecture");
        Self::dimensions(model_bytes,&values)
    }
    fn dimensions(model_bytes:u64,values:&BTreeMap<String,u64>)->Result<Self> {
        let value=|key:&str|->Result<u64>{values.get(key).copied().with_context(||format!("Missing GGUF dimension {key}"))};
        let native_context=u32::try_from(value("qwen35.context_length")?).context("Context exceeds backend representation")?;
        let blocks=value("qwen35.block_count")?;
        let interval=value("qwen35.full_attention_interval")?;
        ensure!(interval<=blocks && blocks%interval==0,"Unsupported hybrid attention layout");
        let attention=blocks/interval;
        let recurrent=blocks-attention;
        // FP16 K and V for full-attention layers only; recurrent layers have fixed state.
        let kv_dims=add(value("qwen35.attention.key_length")?,value("qwen35.attention.value_length")?)?;
        let cache_bytes_per_token=mul(mul(mul(attention,value("qwen35.attention.head_count_kv")?)?,kv_dims)?,2)?;
        let state_dims=add(value("qwen35.ssm.state_size")?,value("qwen35.ssm.conv_kernel")?)?;
        let recurrent_bytes=mul(mul(mul(recurrent,value("qwen35.ssm.inner_size")?)?,state_dims)?,4)?;
        // Reserve half the quantized file size for compute/repacking workspace. The
        // caller must use a bounded microbatch, measure peak use and fail closed on
        // allocation failure; this estimator cannot predict every backend buffer.
        let workspace_bytes=model_bytes/2;
        ensure!(native_context>1 && cache_bytes_per_token>0 && model_bytes>0,"Invalid model resource dimensions");
        Ok(Self{native_context,model_bytes,cache_bytes_per_token,recurrent_bytes,workspace_bytes})
    }
    pub fn fixed_bytes(&self)->Result<u64>{add(add(self.model_bytes,self.recurrent_bytes)?,self.workspace_bytes)}
}

impl Hardware {
    pub fn sample(directory:&Path)->Result<Self> {
        use windows_sys::Win32::{System::SystemInformation::{GlobalMemoryStatusEx,MEMORYSTATUSEX},Storage::FileSystem::GetDiskFreeSpaceExW};
        use std::os::windows::ffi::OsStrExt;
        let mut memory:MEMORYSTATUSEX=unsafe{std::mem::zeroed()};
        memory.dwLength=std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        ensure!(unsafe{GlobalMemoryStatusEx(&mut memory)}!=0,"Cannot read host memory availability");
        let path:Vec<u16>=directory.as_os_str().encode_wide().chain(Some(0)).collect();
        let (mut available_disk_bytes,mut total_disk_bytes,mut free)=(0,0,0);
        ensure!(unsafe{GetDiskFreeSpaceExW(path.as_ptr(),&mut available_disk_bytes,&mut total_disk_bytes,&mut free)}!=0,"Cannot read response-storage availability");
        Ok(Self{total_physical_bytes:memory.ullTotalPhys,available_physical_bytes:memory.ullAvailPhys,
            available_commit_bytes:memory.ullAvailPageFile,total_disk_bytes,available_disk_bytes})
    }
}

impl ResourcePlan {
    pub fn admit(model:&ModelCost,host:&Hardware)->Result<Self> {
        ensure!(host.total_physical_bytes>0 && host.available_physical_bytes<=host.total_physical_bytes,"Invalid host memory report");
        // Preserve one eighth of OS-visible RAM for host activity; this is an
        // explicit proportional policy margin, not a fixed model-family threshold.
        let reserve_bytes=host.total_physical_bytes/8;
        let memory_bytes=host.available_physical_bytes.min(host.available_commit_bytes)
            .checked_sub(reserve_bytes).context("Insufficient available memory after host reserve")?;
        let fixed=model.fixed_bytes()?;
        let cache_budget=memory_bytes.checked_sub(fixed).context("Insufficient memory for model and workspace")?;
        let context=((cache_budget/model.cache_bytes_per_token).min(model.native_context as u64) as u32 / 256) * 256;
        ensure!(context>=256,"Insufficient memory for a prompt and response");
        let estimated_bytes=add(fixed,mul(context as u64,model.cache_bytes_per_token)?)?;
        // Keep a volume-relative storage margin, capped at the host RAM reserve.
        // It is checked during streaming, not converted to an arbitrary token cap.
        let disk_reserve_bytes=(host.total_disk_bytes/100).min(reserve_bytes);
        let result=Self{context,native_context:model.native_context,memory_bytes,estimated_bytes,
            reserve_bytes,disk_reserve_bytes,cache_bytes_per_token:model.cache_bytes_per_token};
        result.check_pressure(host)?;
        Ok(result)
    }
    pub fn check_pressure(&self,host:&Hardware)->Result<()> {
        ensure!(host.available_physical_bytes>=self.reserve_bytes && host.available_commit_bytes>=self.reserve_bytes,
            "Generation interrupted by host memory pressure; partial response retained");
        ensure!(host.available_disk_bytes>self.disk_reserve_bytes,
            "Generation interrupted by response-storage pressure; partial response retained");
        Ok(())
    }
}

struct Header {file:std::io::BufReader<File>,size:u64,position:u64}
impl Header {
    fn bytes<const N:usize>(&mut self)->Result<[u8;N]>{let mut bytes=[0;N];self.file.read_exact(&mut bytes)?;self.position+=N as u64;Ok(bytes)}
    fn u32(&mut self)->Result<u32>{Ok(u32::from_le_bytes(self.bytes()?))}
    fn u64(&mut self)->Result<u64>{Ok(u64::from_le_bytes(self.bytes()?))}
    fn skip(&mut self,count:u64)->Result<()> {
        let end=self.position.checked_add(count).context("GGUF metadata offset overflow")?;
        ensure!(end<=self.size,"Truncated GGUF metadata");self.file.seek_relative(i64::try_from(count).context("GGUF skip exceeds seek range")?)?;self.position=end;Ok(())
    }
    fn string(&mut self,limit:u64)->Result<String>{
        let len=self.u64()?;ensure!(len<=limit,"GGUF metadata name exceeds parser bound");
        let mut bytes=vec![0;len as usize];self.file.read_exact(&mut bytes)?;self.position+=len;Ok(String::from_utf8(bytes)?)
    }
    fn skip_value(&mut self,kind:u32,depth:u32)->Result<()> {
        ensure!(depth<=4,"GGUF metadata nesting exceeds parser bound");
        match kind {
            8=>{let len=self.u64()?;self.skip(len)},
            9=>{
                let kind=self.u32()?;let count=self.u64()?;
                let width=match kind {0|1|7=>Some(1),2|3=>Some(2),4|5|6=>Some(4),10|11|12=>Some(8),8|9=>None,_=>bail!("Unknown GGUF array type")};
                if let Some(width)=width {self.skip(mul(count,width)?)} else {
                    ensure!(count<=(self.size-self.position)/8,"Truncated GGUF array");
                    for _ in 0..count {self.skip_value(kind,depth+1)?;}Ok(())
                }
            },
            0|1|7=>self.skip(1),2|3=>self.skip(2),4|5|6=>self.skip(4),10|11|12=>self.skip(8),
            _=>bail!("Unknown GGUF metadata type"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn model()->ModelCost {
        let values=[("context_length",262144),("block_count",32),("full_attention_interval",4),
            ("attention.head_count_kv",4),("attention.key_length",256),("attention.value_length",256),
            ("ssm.state_size",128),("ssm.inner_size",4096),("ssm.conv_kernel",4)]
            .into_iter().map(|(k,v)|(format!("qwen35.{k}"),v)).collect();
        ModelCost::dimensions(2707514688,&values).unwrap()
    }
    fn host()->Hardware {Hardware{total_physical_bytes:28<<30,available_physical_bytes:20<<30,
        available_commit_bytes:24<<30,total_disk_bytes:512<<30,available_disk_bytes:100<<30}}
    #[test] fn hybrid_cost_counts_only_attention_kv(){
        let m=model();assert_eq!(m.cache_bytes_per_token,32768);
        assert_eq!(m.recurrent_bytes,24*4096*132*4);
        assert_eq!(ResourcePlan::admit(&m,&host()).unwrap().context,m.native_context);
    }
    #[test] fn reduced_memory_reduces_context_without_fixed_token_ceiling(){
        let m=model();let mut h=host();h.available_physical_bytes=8<<30;
        let p=ResourcePlan::admit(&m,&h).unwrap();assert!(p.context>8192 && p.context<m.native_context);
        assert!(p.estimated_bytes<=p.memory_bytes);
        h.available_commit_bytes=4<<30;assert!(ResourcePlan::admit(&m,&h).is_err());
    }
    #[test] fn live_pressure_is_independent_of_progress(){
        let mut h=host();let p=ResourcePlan::admit(&model(),&h).unwrap();
        h.available_physical_bytes=p.reserve_bytes-1;assert!(p.check_pressure(&h).is_err());
        h=host();h.available_disk_bytes=p.disk_reserve_bytes;assert!(p.check_pressure(&h).is_err());
    }
    #[test] fn malformed_header_fails_before_large_allocation(){
        use std::io::Write;
        let path=std::env::temp_dir().join(format!("astra-resource-{}.gguf",std::process::id()));
        let mut f=File::create(&path).unwrap();f.write_all(b"GGUF").unwrap();f.write_all(&3u32.to_le_bytes()).unwrap();
        f.write_all(&1u64.to_le_bytes()).unwrap();f.write_all(&1u64.to_le_bytes()).unwrap();f.write_all(&u64::MAX.to_le_bytes()).unwrap();drop(f);
        assert!(ModelCost::inspect(&path).is_err());std::fs::remove_file(path).unwrap();
    }
}
