use super::*;

fn checkpoint_header(path:&Path)->Result<Value,String>{
    use std::io::Read;
    let mut file=fs::File::open(path).map_err(|e|e.to_string())?;let size=file.metadata().map_err(|e|e.to_string())?.len();
    if size>8*1024*1024*1024{return Err("This checkpoint exceeds the supported image-model size.".into());}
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
fn checkpoint_kind(header:&Value)->Result<&'static str,String>{
    let input=&header["model.diffusion_model.input_blocks.0.0.weight"]["shape"];
    let clip=&header["cond_stage_model.transformer.text_model.embeddings.token_embedding.weight"]["shape"];
    let vae=&header["first_stage_model.decoder.conv_out.weight"]["shape"];
    if header.as_object().is_none_or(|o|o.len()<1000)||clip[0].as_u64()!=Some(49408)||clip[1].as_u64()!=Some(768)||input[0].as_u64()!=Some(320)||vae[0].as_u64()!=Some(3){return Err("Choose a full Stable Diffusion 1.5 compatible checkpoint. Split-component, SDXL and other model families are not supported by this importer. Your current model is unchanged.".into());}
    match input[1].as_u64(){Some(4)=>Ok("sd15"),Some(9)=>Ok("sd15-inpaint"),_=>Err("This checkpoint has an unsupported image input. Your current model is unchanged.".into())}
}

#[tauri::command]
pub fn pick_image_model(window:tauri::WebviewWindow)->Result<Option<String>,String>{
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buffer=vec![0u16;32768];let filter:Vec<u16>="Image model\0*.safetensors\0\0".encode_utf16().collect();
    let mut d:OPENFILENAMEW=unsafe{std::mem::zeroed()};d.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;
    d.hwndOwner=window.hwnd().map_err(|e|e.to_string())?.0 as _;d.lpstrFile=buffer.as_mut_ptr();d.nMaxFile=buffer.len() as u32;d.lpstrFilter=filter.as_ptr();
    d.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_DONTADDTORECENT;
    if unsafe{GetOpenFileNameW(&mut d)}==0{let error=unsafe{CommDlgExtendedError()};if error!=0{return Err(format!("Model picker failed: {error}"));}return Ok(None);}
    let len=buffer.iter().position(|c|*c==0).unwrap_or(buffer.len());Ok(Some(String::from_utf16_lossy(&buffer[..len])))
}

#[tauri::command]
pub async fn import_image_model(path:String,component:Option<String>,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    if state.busy.swap(true,Ordering::SeqCst){return Err("Wait for the active model to finish.".into());}
    let root=state.root.clone();
    let result=tauri::async_runtime::spawn_blocking(move||{
        use std::io::Read;
        let p=PathBuf::from(path);if !p.is_absolute()||!p.extension().is_some_and(|x|x=="safetensors"){return Err("Choose a compatible safetensors image checkpoint.".into());}
        let db=rusqlite::Connection::open_with_flags(root.join(".runtime/state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e|e.to_string())?;
        let raw:String=db.query_row("SELECT value FROM meta WHERE key='local_image_model'",[],|r|r.get(0)).map_err(|_|"Set up DreamShaper 8 in Images before importing another model.")?;
        let mut m:Value=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
        let field=match component.as_deref(){None=>None,Some("control-canny"|"control-pose")=>Some("control_net"),Some("ip-adapter")=>Some("ip_adapter"),Some("clip-vision")=>Some("clip_vision"),_=>return Err("Unsupported image component".into())};
        let header=checkpoint_header(&p)?;let image_kind=if field.is_none(){Some(checkpoint_kind(&header)?)}else{None};
        if field==Some("control_net")&&(!header["input_blocks.0.0.weight"].is_object()||!header["zero_convs.0.0.weight"].is_object()){
            return Err("Choose a stable-diffusion.cpp compatible SD 1.5 ControlNet checkpoint. This file has a different layout; your current component is unchanged.".into());
        }
        let old=if let Some(field)=field{m["components"][field].clone()}else{m["model"].clone()};let mut sha=Sha256::new();let mut f=fs::File::open(&p).map_err(|e|e.to_string())?;let mut buf=[0u8;65536];loop{let n=f.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}sha.update(&buf[..n]);}
        let hash=format!("{:x}",sha.finalize());let assets=m["assets"].as_array_mut().ok_or("Invalid image manifest")?;assets.retain(|a|a["path"]!=old);assets.push(json!({"path":p,"sha256":hash}));
        if let Some(field)=field {
            if !m["components"].is_object(){m["components"]=json!({});}m["components"][field]=json!(p);
            if field=="control_net"{m["components"]["control_kind"]=json!(if component.as_deref()==Some("control-canny"){ "canny" }else{"pose"});}
        }else{m["model"]=json!(p);m["name"]=json!(p.file_stem().unwrap_or_default().to_string_lossy());m["image_kind"]=json!(image_kind);m["model_source"]=json!("Owner-imported SD 1.5 compatible local checkpoint");}
        let manifest=root.join(".runtime/image-import-manifest.json");fs::write(&manifest,serde_json::to_vec(&m).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        cli(&root,&["configure-images",manifest.to_str().ok_or("Invalid manifest path")?])
    }).await.map_err(|e|e.to_string());state.busy.store(false,Ordering::SeqCst);result?
}

#[tauri::command]
pub async fn image_request(mut request:Value,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let generation=request["operation"]=="generate"||request["operation"]=="setup";
    if generation&&state.busy.swap(true,Ordering::SeqCst){return Err("Another model is running. Wait for it to finish or cancel it first.".into());}
    let id=format!("image-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    if generation {request["id"]=json!(id);*state.active.lock().map_err(|e|e.to_string())?=Some(id.clone());}
    let root=state.root.clone();let parent=std::process::id().to_string();
    let result=tauri::async_runtime::spawn_blocking(move||cli(&root,&["images",&request.to_string(),&parent])).await.map_err(|e|e.to_string());
    if generation {*state.active.lock().map_err(|e|e.to_string())?=None;state.busy.store(false,Ordering::SeqCst);}
    result?
}

#[tauri::command]
pub async fn image_upload(bytes:Vec<u8>,original:Vec<u8>,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    if bytes.len()>16*1024*1024||original.len()>16*1024*1024||!bytes.starts_with(b"\x89PNG\r\n\x1a\n"){return Err("Choose an image under 16 MiB.".into());}
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||{
        let dir=root.join(".runtime/image-inbox");fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
        let id=format!("upload-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let path=dir.join(&id);fs::write(&path,&bytes).map_err(|e|e.to_string())?;
        let result=cli(&root,&["images",&json!({"operation":"import","inbox":id}).to_string()]);
        if let Ok(ref r)=result {let originals=root.join(".runtime/images/originals");fs::create_dir_all(&originals).map_err(|e|e.to_string())?;let p=originals.join(format!("{}-{}",r["id"].as_str().ok_or("Invalid reference")?,digest(&original)));if !p.exists(){fs::write(p,original).map_err(|e|e.to_string())?;}}
        let _=fs::remove_file(path);result
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub fn image_progress(state:tauri::State<'_,Bridge>)->Result<Value,String>{
    use std::io::Read;
    let active=state.active.lock().map_err(|e|e.to_string())?;
    let Some(id)=active.as_ref().filter(|id|id.starts_with("image-")) else{return Ok(json!({"active":false}));};
    let path=state.root.join(".runtime/images").join(format!("{id}.log"));
    let mut bytes=Vec::new();if let Ok(mut f)=fs::File::open(path){use std::io::{Seek,SeekFrom};let n=f.metadata().map_err(|e|e.to_string())?.len();let _=f.seek(SeekFrom::Start(n.saturating_sub(4096)));let _=f.take(4096).read_to_end(&mut bytes);}
    Ok(json!({"active":true,"id":id,"log":String::from_utf8_lossy(&bytes),"memory":memory()}))
}

#[cfg(test)]mod tests{
    use super::*;
    fn header(channels:u32)->Value{
        let mut h=json!({"model.diffusion_model.input_blocks.0.0.weight":{"shape":[320,channels,3,3]},"cond_stage_model.transformer.text_model.embeddings.token_embedding.weight":{"shape":[49408,768]},"first_stage_model.decoder.conv_out.weight":{"shape":[3,128,3,3]}});
        for i in 0..1000{h[format!("fixture_{i}")]=json!({});}h
    }
    #[test]fn distinguishes_full_models_and_rejects_foreign_families(){
        assert_eq!(checkpoint_kind(&header(4)).unwrap(),"sd15");assert_eq!(checkpoint_kind(&header(9)).unwrap(),"sd15-inpaint");
        let mut foreign=header(4);foreign["cond_stage_model.transformer.text_model.embeddings.token_embedding.weight"]["shape"]=json!([49408,1024]);assert!(checkpoint_kind(&foreign).is_err());
        assert!(checkpoint_kind(&json!({"lora_unet.weight":{}})).is_err());
    }
}
