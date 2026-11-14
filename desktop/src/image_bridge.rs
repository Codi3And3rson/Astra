use super::*;

#[tauri::command]
pub async fn image_request(mut request:Value,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let generation=request["operation"]=="generate";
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
