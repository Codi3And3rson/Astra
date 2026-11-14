//! Bounded image tensor inspection shared by the broker and native importer.
use std::{fs, path::Path};
use serde_json::{Value,json};

pub fn checkpoint_kind(h:&Value)->Result<&'static str,String>{
    let shape=|key:&str| h[key]["shape"].clone();
    let input=shape("model.diffusion_model.input_blocks.0.0.weight");
    let vae=shape("first_stage_model.decoder.conv_out.weight");
    if h.as_object().is_none_or(|o|o.len()<1000)||input[0]!=320||vae[0]!=3{return Err("Choose a complete SD 1.5 or SDXL base checkpoint.".into());}
    if shape("cond_stage_model.transformer.text_model.embeddings.token_embedding.weight")==json!([49408,768]){
        return match input[1].as_u64(){Some(4)=>Ok("sd15"),Some(9)=>Ok("sd15-inpaint"),_=>Err("Unsupported SD input channels".into())};
    }
    if input[1]==4 && shape("conditioner.embedders.0.transformer.text_model.embeddings.token_embedding.weight")==json!([49408,768])
        && shape("conditioner.embedders.1.model.token_embedding.weight")==json!([49408,1280])
        && shape("model.diffusion_model.label_emb.0.0.weight")==json!([1280,2816]){return Ok("sdxl");}
    Err("Unsupported architecture: choose SD 1.5, SDXL base, or FLUX.1 GGUF.".into())
}

// GGUF dimensions are reversed relative to safetensors. Normalize them here.
pub fn gguf(path:&Path)->Result<Value,String>{
    use std::io::{Read,Seek};
    struct Reader{f:fs::File,budget:u64}
    impl Reader{
        fn bytes(&mut self,n:u64)->Result<Vec<u8>,String>{
            if n>self.budget{return Err("GGUF header exceeds 16 MiB".into());}self.budget-=n;
            let mut b=vec![0;n as usize];self.f.read_exact(&mut b).map_err(|e|e.to_string())?;Ok(b)
        }
        fn u32(&mut self)->Result<u32,String>{Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))}
        fn u64(&mut self)->Result<u64,String>{Ok(u64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))}
        fn string(&mut self)->Result<String,String>{let n=self.u64()?;String::from_utf8(self.bytes(n)?).map_err(|e|e.to_string())}
        fn skip(&mut self,t:u32,depth:u32)->Result<(),String>{
            if depth>4{return Err("GGUF metadata nesting exceeds limit".into());}
            match t{8=>{self.string()?;},9=>{let ty=self.u32()?;let n=self.u64()?;if n>1000000{return Err("GGUF array exceeds limit".into());}for _ in 0..n{self.skip(ty,depth+1)?;}},
                _=>{let n=match t{0|1|7=>1,2|3=>2,4|5|6=>4,10|11|12=>8,_=>return Err("Unknown GGUF metadata type".into())};self.bytes(n)?;}}
            Ok(())
        }
    }
    let f=fs::File::open(path).map_err(|e|e.to_string())?;let size=f.metadata().map_err(|e|e.to_string())?.len();
    if size>16*1024*1024*1024{return Err("GGUF exceeds 16 GiB".into());}
    let mut r=Reader{f,budget:16*1024*1024};
    if r.bytes(4)?!=b"GGUF"||r.u32()?!=3{return Err("Expected GGUF version 3".into());}
    let count=r.u64()?;let metadata=r.u64()?;
    if count==0||count>100000||metadata>10000{return Err("Invalid GGUF counts".into());}
    let mut alignment=32u64;
    for _ in 0..metadata{let key=r.string()?;let ty=r.u32()?;if key=="general.alignment"{if ty!=4{return Err("Invalid GGUF alignment type".into());}alignment=r.u32()? as u64;}else{r.skip(ty,0)?;}}
    if alignment==0||alignment>4096||!alignment.is_power_of_two(){return Err("Invalid GGUF alignment".into());}
    let mut h=json!({});let mut ranges=Vec::new();
    for _ in 0..count{
        let name=r.string()?;if h.get(&name).is_some(){return Err("Duplicate GGUF tensor".into());}
        let n=r.u32()?;if !(1..=4).contains(&n){return Err("Invalid GGUF dimensions".into());}
        let mut dims=Vec::new();let mut elements=1u64;
        for _ in 0..n{let d=r.u64()?;if d==0{return Err("Empty GGUF tensor".into());}elements=elements.checked_mul(d).ok_or("GGUF size overflow")?;dims.push(d);}
        let ty=r.u32()?;let offset=r.u64()?;
        let (block,bytes)=match ty{0=>(1,4),1|30=>(1,2),2=>(32,18),3=>(32,20),6=>(32,22),7=>(32,24),8=>(32,34),10=>(256,84),11=>(256,110),12=>(256,144),13=>(256,176),14=>(256,210),15=>(256,292),_=>return Err(format!("Unsupported GGUF tensor type {ty}"))};
        if dims[0]%block!=0||offset%alignment!=0{return Err("Invalid GGUF block alignment".into());}
        let len=(elements/block).checked_mul(bytes).ok_or("GGUF size overflow")?;
        ranges.push((offset,offset.checked_add(len).ok_or("GGUF offset overflow")?));dims.reverse();
        h[&name]=json!({"shape":dims,"ggml_type":ty});
    }
    let position=r.f.stream_position().map_err(|e|e.to_string())?;let start=position.div_ceil(alignment)*alignment;
    ranges.sort();let mut end=0;
    for (a,b) in ranges{if a<end||b>size.saturating_sub(start){return Err("GGUF tensor data overlaps or is truncated".into());}end=b;}
    Ok(h)
}

pub fn inspect(path:&Path)->Result<Value,String>{
    if path.extension().is_some_and(|x|x=="gguf"){gguf(path)}else{safetensors(path)}
}

pub fn flux_kind(h:&Value)->Result<&'static str,String>{
    let s=|key:&str|h[key]["shape"].clone();
    if s("img_in.weight")!=json!([3072,64])||s("txt_in.weight")!=json!([3072,4096])
        ||s("double_blocks.18.img_attn.qkv.weight")!=json!([9216,3072])
        ||s("single_blocks.37.linear1.weight")!=json!([21504,3072])
        ||s("final_layer.linear.weight")!=json!([64,3072]){return Err("Expected a complete FLUX.1 diffusion GGUF".into());}
    if h.as_object().is_none_or(|o|o.len()<776){return Err("FLUX checkpoint is incomplete".into());}
    for i in 0..19{for stream in ["img","txt"]{if s(&format!("double_blocks.{i}.{stream}_attn.qkv.weight"))!=json!([9216,3072])||s(&format!("double_blocks.{i}.{stream}_mlp.0.weight"))!=json!([12288,3072]){return Err("FLUX double blocks are incomplete or incompatible".into());}}}
    for i in 0..38{if s(&format!("single_blocks.{i}.linear1.weight"))!=json!([21504,3072])||s(&format!("single_blocks.{i}.linear2.weight"))!=json!([3072,15360]){return Err("FLUX single blocks are incomplete or incompatible".into());}}
    if h.get("guidance_in.in_layer.weight").is_some(){if s("guidance_in.in_layer.weight")!=json!([3072,256])||s("guidance_in.out_layer.weight")!=json!([3072,3072]){return Err("FLUX guidance embedding is incomplete".into());}Ok("flux-dev")}else{Ok("flux-schnell")}
}

pub fn component(h:&Value,role:&str)->Result<(),String>{
    let has=|names:&[&str],shape:Value|names.iter().any(|k|h[*k]["shape"]==shape);
    let valid=match role{
        "clip_l"=>has(&["text_model.embeddings.token_embedding.weight","transformer.text_model.embeddings.token_embedding.weight"],json!([49408,768])),
        "t5xxl"=>has(&["shared.weight","token_embd.weight","encoder.embed_tokens.weight"],json!([32128,4096])),
        "vae"=>has(&["decoder.conv_in.weight"],json!([512,16,3,3]))&&has(&["decoder.conv_out.weight"],json!([3,128,3,3])),
        _=>false,
    };
    let minimum=match role{"clip_l"=>190,"t5xxl"=>219,"vae"=>240,_=>usize::MAX};
    if valid&&h.as_object().is_some_and(|o|o.len()>=minimum){Ok(())}else{Err(format!("This file is not a compatible FLUX {role} component"))}
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]#[ignore="Requires separately acquired real acceptance assets"]
    fn acquired_architecture_assets(){
        let dir=std::path::PathBuf::from(std::env::var_os("ASTRA_IMAGE_TEST_ASSETS").expect("explicit asset directory required"));
        for (name,kind) in [("schnell.gguf","flux-schnell"),("dev-Q4_K_M.gguf","flux-dev"),("sdxl.safetensors","sdxl")]{let h=inspect(&dir.join(name)).unwrap();assert_eq!(if kind=="sdxl"{checkpoint_kind(&h)}else{flux_kind(&h)}.unwrap(),kind);}
        for (name,role) in [("t5-Q4_K_M.gguf","t5xxl"),("clip_l.safetensors","clip_l"),("ae.safetensors","vae")]{component(&inspect(&dir.join(name)).unwrap(),role).unwrap();}
    }
    #[test]fn architecture_is_tensor_based(){
        let mut h=json!({"img_in.weight":{"shape":[3072,64]},"txt_in.weight":{"shape":[3072,4096]},"double_blocks.18.img_attn.qkv.weight":{"shape":[9216,3072]},"single_blocks.37.linear1.weight":{"shape":[21504,3072]},"final_layer.linear.weight":{"shape":[64,3072]}});
        assert!(flux_kind(&h).is_err());
        for i in 0..19{for stream in ["img","txt"]{h[format!("double_blocks.{i}.{stream}_attn.qkv.weight")]=json!({"shape":[9216,3072]});h[format!("double_blocks.{i}.{stream}_mlp.0.weight")]=json!({"shape":[12288,3072]});}}
        for i in 0..38{h[format!("single_blocks.{i}.linear1.weight")]=json!({"shape":[21504,3072]});h[format!("single_blocks.{i}.linear2.weight")]=json!({"shape":[3072,15360]});}
        for i in 0..776{h[format!("fixture{i}")]=json!({});}
        assert_eq!(flux_kind(&h).unwrap(),"flux-schnell");
        h["guidance_in.in_layer.weight"]=json!({"shape":[3072,256]});h["guidance_in.out_layer.weight"]=json!({"shape":[3072,3072]});assert_eq!(flux_kind(&h).unwrap(),"flux-dev");
        h["img_in.weight"]["shape"]=json!([3072,128]);assert!(flux_kind(&h).is_err());
        assert!(component(&json!({"shared.weight":{"shape":[32128,768]}}),"t5xxl").is_err());
        assert!(component(&json!({"shared.weight":{"shape":[32128,4096]}}),"t5xxl").is_err());
    }
    #[test]fn sdxl_requires_both_encoders_and_adm(){
        let mut h=json!({"model.diffusion_model.input_blocks.0.0.weight":{"shape":[320,4,3,3]},"first_stage_model.decoder.conv_out.weight":{"shape":[3,128,3,3]},"conditioner.embedders.0.transformer.text_model.embeddings.token_embedding.weight":{"shape":[49408,768]},"conditioner.embedders.1.model.token_embedding.weight":{"shape":[49408,1280]},"model.diffusion_model.label_emb.0.0.weight":{"shape":[1280,2816]}});
        for i in 0..1000{h[format!("fixture{i}")]=json!({});}
        assert_eq!(checkpoint_kind(&h).unwrap(),"sdxl");h.as_object_mut().unwrap().remove("conditioner.embedders.1.model.token_embedding.weight");assert!(checkpoint_kind(&h).is_err());
    }
    #[test]fn truncated_and_overflowing_gguf_fail_closed(){
        let path=std::env::temp_dir().join(format!("astra-gguf-test-{}-{}.gguf",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut b=b"GGUF".to_vec();b.extend(3u32.to_le_bytes());b.extend(1u64.to_le_bytes());b.extend(0u64.to_le_bytes());
        b.extend(1u64.to_le_bytes());b.push(b'x');b.extend(1u32.to_le_bytes());b.extend(32u64.to_le_bytes());b.extend(12u32.to_le_bytes());b.extend(0u64.to_le_bytes());
        fs::write(&path,&b).unwrap();assert!(gguf(&path).is_err());
        b[8..16].copy_from_slice(&u64::MAX.to_le_bytes());fs::write(&path,b).unwrap();assert!(gguf(&path).is_err());fs::remove_file(path).unwrap();
    }
}
pub fn safetensors(path:&Path)->Result<Value,String>{
    use std::io::Read;
    let mut file=fs::File::open(path).map_err(|e|e.to_string())?;let size=file.metadata().map_err(|e|e.to_string())?.len();
    if size>16*1024*1024*1024{return Err("This checkpoint exceeds the supported image-model size.".into());}
    let mut length=[0u8;8];file.read_exact(&mut length).map_err(|_|"This file is not a complete safetensors model.")?;let n=u64::from_le_bytes(length);
    if !(2..=16*1024*1024).contains(&n)||n+8>size{return Err("This file is not a supported safetensors model.".into());}
    let mut bytes=vec![0u8;n as usize];file.read_exact(&mut bytes).map_err(|e|e.to_string())?;let header:Value=serde_json::from_slice(&bytes).map_err(|_|"The model header is damaged.")?;
    let mut ranges=Vec::new();for (name,t) in header.as_object().ok_or("Invalid model header")?{
        if name=="__metadata__"{continue;}
        let units=match t["dtype"].as_str(){Some("F32"|"I32"|"U32")=>4,Some("F16"|"BF16"|"I16"|"U16")=>2,Some("I64"|"F64"|"U64")=>8,Some("I8"|"U8"|"BOOL"|"F8_E4M3"|"F8_E5M2")=>1,_=>return Err("The model uses an unsupported tensor format.".into())};
        let mut count=1u64;for dim in t["shape"].as_array().ok_or("Model tensor shape is missing")?{count=count.checked_mul(dim.as_u64().ok_or("Invalid tensor dimension")?).ok_or("Tensor size overflow")?;}
        let offsets=t["data_offsets"].as_array().ok_or("Model tensor offsets are missing")?;if offsets.len()!=2{return Err("Invalid model tensor offsets.".into());}
        let start=offsets[0].as_u64().ok_or("Invalid tensor offset")?;let end=offsets[1].as_u64().ok_or("Invalid tensor offset")?;
        if end<start||end>size-n-8||count.checked_mul(units)!=Some(end-start){return Err("This model is incomplete or has invalid tensor data.".into());}ranges.push((start,end));
    }
    ranges.sort();let mut end=0;for (start,next) in ranges{if start!=end{return Err("Model tensor data overlaps or is incomplete.".into());}end=next;}if end!=size-n-8{return Err("Model tensor data is incomplete.".into());}Ok(header)
}
